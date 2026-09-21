use std::borrow::Cow;
use std::fs;
use std::io::{BufRead, IsTerminal, Write};
use std::ops::Range;
#[cfg(unix)]
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use crossterm::event::{Event, KeyEvent};
use crossterm::terminal;
use nu_ansi_term::{Color, Style};
use reedline::{
    default_emacs_keybindings, ColumnarMenu, Completer, CompletionResult, EditCommand, EditMode,
    Emacs, FileBackedHistory, Highlighter, History, KeyCode, KeyModifiers, MenuBuilder, Prompt,
    PromptEditMode, PromptHistorySearch, Reedline, ReedlineEvent, ReedlineMenu, ReedlineRawEvent,
    Signal, Span, StyledText, Suggestion,
};
use tempfile::TempDir;

use tyrus_codegen::ReplJitSession;
use tyrus_core::analysis;
use tyrus_core::ast::Type;
use tyrus_core::keywords::{
    is_reserved_future, ACTIVE_KEYWORDS, LITERAL_KEYWORDS, PRIMITIVE_TYPES,
};
use tyrus_core::lexer::{lex_spanned, Token};
use tyrus_core::module_loader;
use tyrus_core::parser::{ParseError, Parser};

use crate::compile::ReplCompiler;
use crate::repl_transform;

const COMMANDS: &[&str] = &[
    "help", "clear", "doc", "load", "list", "type", "edit", "save", "restore", "delete", "reset",
    "exit", "quit", "q",
];

/// The control keywords of the language. Every token-style match in this list
/// is a dedicated lexer token except `when`, which is a match-arm keyword that
/// lexes as an identifier and is colored in [`ident_style`].
const CONTROL_KEYWORDS: &[&str] = &[
    "as", "async", "break", "case", "catch", "continue", "default", "do", "else", "export",
    "finally", "for", "from", "function", "if", "import", "in", "match", "of", "return", "switch",
    "throw", "throws", "try", "when", "while",
];

fn is_control_keyword(word: &str) -> bool {
    CONTROL_KEYWORDS.contains(&word)
}

// The palette is the exact 24-bit RGB of the classic Monokai color scheme
// (as shipped by VS Code's "Monokai" theme), not an approximation from the
// 16-color ANSI palette: truecolor is effectively universal in terminals
// today (iTerm2, Windows Terminal, GNOME Terminal, Alacritty, kitty, VS
// Code's own integrated terminal, ...), so matching the editor exactly costs
// nothing in practice.
// Monokai has no fine-grained sub-rule for `keyword.control.*`,
// `keyword.operator.*`, `keyword.other.*` or `storage.modifier.*`: they all
// fall back to its single generic `keyword`/`storage` rule, which is this
// same pink/red. Only `storage.type.*` gets its own (cyan) rule.
const CONTROL_KEYWORD_COLOR: Color = Color::Rgb(0xF9, 0x26, 0x72); // keyword.* / storage.modifier.* (pink/red)
const KEYWORD_COLOR: Color = Color::Rgb(0x66, 0xD9, 0xEF); // storage.type.* (cyan)
const STRING_COLOR: Color = Color::Rgb(0xE6, 0xDB, 0x74); // string (yellow)
const REGEX_COLOR: Color = STRING_COLOR; // string.regexp (Monokai does not special-case regex)
const NUMBER_COLOR: Color = Color::Rgb(0xAE, 0x81, 0xFF); // constant.numeric / constant.language (purple)
const FUNCTION_COLOR: Color = Color::Rgb(0xA6, 0xE2, 0x2E); // entity.name.function (green)
const IDENTIFIER_COLOR: Color = Color::Rgb(0xF8, 0xF8, 0xF2); // variable (off-white)
const OPERATOR_COLOR: Color = CONTROL_KEYWORD_COLOR; // keyword.operator.* (same pink/red as control keywords)
const COMMENT_COLOR: Color = Color::Rgb(0x88, 0x84, 0x6F); // comment (gray)
/// VS Code's default bracket-pair-colorization cycle
/// (`editorBracketHighlight.foreground1/2/3`). This is a core editor
/// feature independent of the color theme, so it stays the same under
/// Monokai as under any other theme. Indexed by nesting depth modulo 3,
/// matching the editor's own cycling behavior for deeply nested brackets.
const BRACKET_COLORS: [Color; 3] = [
    Color::Rgb(0xFF, 0xD7, 0x00), // gold
    Color::Rgb(0xDA, 0x70, 0xD6), // orchid
    Color::Rgb(0x17, 0x9F, 0xFF), // blue
];
/// Template interpolation marker (`${` / `}`), matching the editor's
/// `punctuation.section.embedded` (same pink/red as `keyword.*`).
const INTERPOLATION_COLOR: Color = CONTROL_KEYWORD_COLOR;

/// The bracket color for a given nesting depth (1 = outermost), cycling
/// through [`BRACKET_COLORS`] the way VS Code's bracket-pair-colorization
/// does for deeply nested brackets.
fn bracket_color(depth: usize) -> Color {
    BRACKET_COLORS[depth.saturating_sub(1) % BRACKET_COLORS.len()]
}

struct TyrusHighlighter;

impl Highlighter for TyrusHighlighter {
    fn highlight(&self, line: &str, _cursor: usize) -> StyledText {
        // A line that opens with `:name` is a REPL meta-command, not code.
        if line.trim_start().starts_with(':') {
            return command_highlight(line);
        }
        match lex_spanned(line) {
            Ok(tokens) => lexed_highlight(line, &tokens),
            // The line is not finished code yet (an unterminated string or
            // template, for example): fall back to a lenient character scan so
            // partial input keeps its colors while being typed.
            Err(_) => fallback_highlight(line),
        }
    }
}

fn command_highlight(line: &str) -> StyledText {
    let mut styled = StyledText::new();
    let leading = line.len() - line.trim_start().len();
    if leading > 0 {
        styled.push((Style::new(), line[..leading].to_string()));
    }
    let rest = &line[leading..];
    let name_len = rest[1..]
        .chars()
        .take_while(|character| character.is_alphanumeric() || *character == '_')
        .fold(0, |length, character| length + character.len_utf8());
    let word_len = 1 + name_len;
    styled.push((
        Style::new().fg(Color::Cyan).bold(),
        rest[..word_len].to_string(),
    ));
    if word_len < rest.len() {
        styled.push((Style::new(), rest[word_len..].to_string()));
    }
    styled
}

/// Highlights `line` from its lexer tokens. The lexer skips whitespace and
/// comments, so every range the tokens do not cover is a comment gap (or plain
/// whitespace) and is styled as such.
fn lexed_highlight(line: &str, tokens: &[(Token, Range<usize>)]) -> StyledText {
    let depths = bracket_depths(tokens);
    let mut styled = StyledText::new();
    let mut cursor = 0;
    for (index, (token, range)) in tokens.iter().enumerate() {
        if range.start > cursor {
            style_gap(line, cursor..range.start, &mut styled);
        }
        push_token(
            line,
            token,
            index,
            tokens,
            depths[index],
            range,
            &mut styled,
        );
        cursor = range.end;
    }
    if cursor < line.len() {
        style_gap(line, cursor..line.len(), &mut styled);
    }
    styled
}

/// Nesting depth (1-based) of each bracket token, so brackets can cycle
/// through [`BRACKET_COLORS`] by depth. Non-bracket tokens get depth 0.
fn bracket_depths(tokens: &[(Token, Range<usize>)]) -> Vec<usize> {
    let mut depths = vec![0; tokens.len()];
    let mut depth = 0usize;
    for (index, (token, _)) in tokens.iter().enumerate() {
        match token {
            Token::LParen | Token::LBracket | Token::LBrace => {
                depth += 1;
                depths[index] = depth;
            }
            Token::RParen | Token::RBracket | Token::RBrace => {
                depths[index] = depth.max(1);
                depth = depth.saturating_sub(1);
            }
            _ => {}
        }
    }
    depths
}

/// Pushes the styled segment for one token, splitting template literals so the
/// `${` interpolation marker renders red, and typed numeric literals so the
/// type suffix renders like a type keyword.
fn push_token(
    line: &str,
    token: &Token,
    index: usize,
    tokens: &[(Token, Range<usize>)],
    depth: usize,
    range: &Range<usize>,
    styled: &mut StyledText,
) {
    match token {
        Token::TemplateLit(_) => push_template(line, range, styled),
        Token::TypedUIntLit((_, ty))
        | Token::TypedIntLit((_, ty))
        | Token::TypedFloatLit((_, ty)) => {
            push_typed_numeric(line, range, numeric_type_suffix_len(ty), styled)
        }
        // `DecimalLit` is only ever lexed with its one-character `d`/`D`
        // suffix (see `crates/tyrus-core/src/lexer/lexer.rs`'s `DecimalLit` regex).
        Token::DecimalLit(_) => push_typed_numeric(line, range, 1, styled),
        _ => styled.push((
            token_style(token, index, tokens, depth),
            line[range.clone()].to_string(),
        )),
    }
}

/// Byte length of the type suffix the lexer requires for a typed
/// integer/float literal (`5u32`, `3.14f64`, ...), mirroring
/// `numeric_suffix` in `crates/tyrus-core/src/lexer/lexer.rs`.
fn numeric_type_suffix_len(ty: &Type) -> usize {
    match ty {
        Type::U8 | Type::I8 => 2,
        Type::U16
        | Type::I16
        | Type::U32
        | Type::I32
        | Type::U64
        | Type::I64
        | Type::F32
        | Type::F64 => 3,
        Type::U128 | Type::I128 | Type::F128 => 4,
        Type::Usize | Type::Isize => 5,
        _ => 0,
    }
}

/// Splits a typed numeric literal into digits and type suffix, matching the
/// grammar's two-scope capture (`constant.numeric.*` for the digits,
/// `storage.type` for the suffix): the digits render like plain numbers
/// (purple), the suffix renders like a type keyword (cyan).
fn push_typed_numeric(
    line: &str,
    range: &Range<usize>,
    suffix_len: usize,
    styled: &mut StyledText,
) {
    let text = &line[range.clone()];
    let split = text.len() - suffix_len;
    styled.push((Style::new().fg(NUMBER_COLOR), text[..split].to_string()));
    if suffix_len > 0 {
        styled.push((Style::new().fg(KEYWORD_COLOR), text[split..].to_string()));
    }
}

/// Splits a template literal on `${...}` interpolations: the `${`/`}`
/// markers render in `INTERPOLATION_COLOR`, the surrounding text stays a
/// string color, and the interpolated expression itself is re-lexed and
/// highlighted as real code (mirroring `Parser::parse_template_literal` in
/// `crates/tyrus-core/src/parser/parser.rs`, including its brace-depth and
/// quote-aware scan for the matching `}` and its `\` escape handling).
fn push_template(line: &str, range: &Range<usize>, styled: &mut StyledText) {
    let text = &line[range.clone()];
    let bytes = text.as_bytes();
    let mut cursor = 0usize;
    let mut i = 0usize;
    while i + 1 < bytes.len() {
        if bytes[i] == b'\\' {
            i += 2;
            continue;
        }
        if bytes[i] != b'$' || bytes[i + 1] != b'{' {
            i += 1;
            continue;
        }
        if cursor < i {
            styled.push((Style::new().fg(STRING_COLOR), text[cursor..i].to_string()));
        }
        styled.push((Style::new().fg(INTERPOLATION_COLOR), "${".to_string()));

        let expr_start = i + 2;
        let mut depth = 1usize;
        let mut j = expr_start;
        while j < bytes.len() && depth > 0 {
            match bytes[j] {
                b'{' => depth += 1,
                b'}' => depth -= 1,
                b'"' | b'\'' => {
                    let quote = bytes[j];
                    j += 1;
                    while j < bytes.len() && bytes[j] != quote {
                        j += if bytes[j] == b'\\' { 2 } else { 1 };
                    }
                }
                _ => {}
            }
            j += 1;
        }
        let closed = depth == 0;
        let expr_end = if closed { j - 1 } else { j };
        push_interpolation_body(&text[expr_start..expr_end], styled);
        if closed {
            styled.push((Style::new().fg(INTERPOLATION_COLOR), "}".to_string()));
        }
        cursor = j;
        i = j;
    }
    if cursor < text.len() {
        styled.push((Style::new().fg(STRING_COLOR), text[cursor..].to_string()));
    }
}

/// Highlights the source inside a `${...}` interpolation as real code,
/// falling back to a plain string color if it does not lex cleanly yet
/// (e.g. while it is still being typed).
fn push_interpolation_body(body: &str, styled: &mut StyledText) {
    match lex_spanned(body) {
        Ok(tokens) => styled.buffer.extend(lexed_highlight(body, &tokens).buffer),
        Err(_) => styled.push((Style::new().fg(STRING_COLOR), body.to_string())),
    }
}

/// Styles the part of the line the lexer skipped: whitespace and comments.
fn style_gap(line: &str, range: Range<usize>, styled: &mut StyledText) {
    let gap = &line[range];
    let mut start = 0;
    loop {
        let rest = &gap[start..];
        let line_comment = rest.find("//");
        let block_comment = rest.find("/*");
        let line_first = match (line_comment, block_comment) {
            (Some(line_start), Some(block_start)) => line_start < block_start,
            (Some(_), None) => true,
            (None, _) => false,
        };
        if line_first {
            // A line comment runs to the end of the line.
            let line_start = line_comment.expect("line_first implies a line comment");
            if line_start > 0 {
                styled.push((Style::new(), rest[..line_start].to_string()));
            }
            styled.push((comment_style(), rest[line_start..].to_string()));
            return;
        }
        if let Some(block_start) = block_comment {
            if block_start > 0 {
                styled.push((Style::new(), rest[..block_start].to_string()));
            }
            match rest[block_start + 2..].find("*/") {
                Some(close) => {
                    let end = block_start + 2 + close + 2;
                    styled.push((comment_style(), rest[block_start..end].to_string()));
                    start += end;
                    continue;
                }
                None => {
                    styled.push((comment_style(), rest[block_start..].to_string()));
                    return;
                }
            }
        }
        styled.push((Style::new(), rest.to_string()));
        return;
    }
}

fn comment_style() -> Style {
    Style::new().fg(COMMENT_COLOR)
}

fn token_style(
    token: &Token,
    index: usize,
    tokens: &[(Token, Range<usize>)],
    depth: usize,
) -> Style {
    match token {
        // `true`/`false`/`null` are `constant.numeric.boolean`/`.null` in the
        // grammar, matched by the theme's generic `constant.numeric` rule.
        Token::True | Token::False | Token::Null => Style::new().fg(NUMBER_COLOR),
        // `None` has no dedicated grammar rule yet, so the editor renders it
        // as a plain identifier.
        Token::None => Style::new().fg(IDENTIFIER_COLOR),
        // `DecimalLit`/`TypedUIntLit`/`TypedIntLit`/`TypedFloatLit` are
        // intercepted by `push_token` before reaching here, since their type
        // suffix needs its own (cyan) color.
        Token::IntLit(_)
        | Token::IntOverflowLit(_)
        | Token::FloatLit(_)
        | Token::SpecialFloatLit(_)
        | Token::FloatOverflowLit => Style::new().fg(NUMBER_COLOR),
        Token::DecimalLit(_)
        | Token::TypedUIntLit(_)
        | Token::TypedIntLit(_)
        | Token::TypedFloatLit(_) => Style::new().fg(NUMBER_COLOR),
        Token::StringLit(_) | Token::TemplateLit(_) => Style::new().fg(STRING_COLOR),
        Token::RegexLit(_) => Style::new().fg(REGEX_COLOR),
        // Primitive types (`storage.type` in the TextMate grammar)
        Token::TyI8
        | Token::TyI16
        | Token::TyI32
        | Token::TyI64
        | Token::TyI128
        | Token::TyIsize
        | Token::TyU8
        | Token::TyU16
        | Token::TyU32
        | Token::TyU64
        | Token::TyU128
        | Token::TyUsize
        | Token::TyF32
        | Token::TyF64
        | Token::TyF128
        | Token::TyDecimal
        | Token::TyChar
        | Token::TyBool
        | Token::TyString
        | Token::TyVoid
        | Token::TyUnknown
        | Token::TyNever => Style::new().fg(KEYWORD_COLOR),
        // Control keywords (`keyword.control.*` in the grammar), including the
        // `import`/`export` family and `function`/`async`
        Token::If
        | Token::Else
        | Token::Return
        | Token::While
        | Token::Loop
        | Token::For
        | Token::Of
        | Token::OnFail
        | Token::In
        | Token::Is
        | Token::Break
        | Token::Continue
        | Token::Do
        | Token::Switch
        | Token::Case
        | Token::Default
        | Token::Throw
        | Token::Throws
        | Token::Try
        | Token::Catch
        | Token::Finally
        | Token::Defer
        | Token::ErrDefer
        | Token::Match
        | Token::Import
        | Token::Export
        | Token::From
        | Token::As
        | Token::Function
        | Token::Comptime
        | Token::Async => Style::new().fg(CONTROL_KEYWORD_COLOR),
        // Declaration/storage keywords and the arrow (`storage.type.*` /
        // `storage.type.function.arrow` in the grammar)
        Token::Const | Token::Let | Token::Interface | Token::Enum | Token::Type | Token::Arrow => {
            Style::new().fg(KEYWORD_COLOR)
        }
        // `at`/`typeof`/`await` fall through to the grammar's generic
        // `keyword.other`/`keyword.operator.expression` rule, and
        // `extends`/`readonly` are `storage.modifier`, both resolve to the
        // theme's generic (pink) rule, same as control keywords.
        Token::At | Token::Typeof | Token::Await | Token::Extends | Token::Readonly => {
            Style::new().fg(CONTROL_KEYWORD_COLOR)
        }
        // Operators, including the `and`/`or`/`not` word operators
        Token::EqEqEq
        | Token::NotEqEq
        | Token::Eq
        | Token::PlusEq
        | Token::MinusEq
        | Token::StarEq
        | Token::SlashEq
        | Token::PercentEq
        | Token::PowerEq
        | Token::AndEq
        | Token::OrEq
        | Token::NullCoalesceEq
        | Token::AmpersandEq
        | Token::PipeEq
        | Token::CaretEq
        | Token::ShlEq
        | Token::ShrEq
        | Token::UShrEq
        | Token::PipeOperator
        | Token::Power
        | Token::PlusPlus
        | Token::MinusMinus
        | Token::Plus
        | Token::Minus
        | Token::Star
        | Token::Slash
        | Token::Percent
        | Token::Gte
        | Token::Lte
        | Token::Gt
        | Token::Lt
        | Token::And
        | Token::Or
        | Token::Bang
        | Token::Ampersand
        | Token::Pipe
        | Token::Caret
        | Token::Tilde
        | Token::Shl
        | Token::Shr
        | Token::UShr
        | Token::NullCoalesce
        | Token::OptChain
        | Token::Question
        | Token::Ellipsis
        | Token::DotDotEq
        | Token::DotDot => Style::new().fg(OPERATOR_COLOR),
        // Brackets cycle through VS Code's bracket-pair-colorization palette.
        Token::LParen
        | Token::RParen
        | Token::LBrace
        | Token::RBrace
        | Token::LBracket
        | Token::RBracket => Style::new().fg(bracket_color(depth)),
        // `:` matches the grammar's `keyword.control.type.annotation` /
        // generic operator rule (pink), unlike the other plain punctuation
        // below which has no grammar rule and stays the default foreground.
        Token::Colon => Style::new().fg(CONTROL_KEYWORD_COLOR),
        // Plain punctuation
        Token::Dot | Token::Comma | Token::Semicolon | Token::AtSign => Style::new(),
        Token::Ident(name) => ident_style(name, index, tokens),
        // Skipped by the lexer (never produced by `lex_spanned`), present only
        // to keep the match exhaustive.
        Token::LineComment | Token::BlockComment | Token::Whitespace => Style::new(),
    }
}

fn ident_style(name: &str, index: usize, tokens: &[(Token, Range<usize>)]) -> Style {
    // `when` lexes as an identifier but is a match-arm control keyword.
    if is_control_keyword(name) {
        return Style::new().fg(CONTROL_KEYWORD_COLOR);
    }
    let previous_is_dot = matches!(tokens.get(index.wrapping_sub(1)), Some((Token::Dot, _)));
    // Words reserved for future features are `keyword.other.reserved` in the
    // grammar (the theme's generic, pink `keyword` rule), unless they appear
    // as a member after `.` (mirroring the grammar's reserved rule, which
    // also skips member access).
    if is_reserved_future(name) && !previous_is_dot {
        return Style::new().fg(CONTROL_KEYWORD_COLOR);
    }
    let is_builtin_member = previous_is_dot && matches!(name, "log" | "error" | "warn");
    let is_function_call = matches!(tokens.get(index + 1), Some((Token::LParen, _)));
    if is_function_call || is_builtin_member {
        Style::new().fg(FUNCTION_COLOR)
    } else {
        Style::new().fg(IDENTIFIER_COLOR)
    }
}

/// Lenient character scanner used while the line is still incomplete code.
fn fallback_highlight(line: &str) -> StyledText {
    let mut styled = StyledText::new();
    let chars: Vec<char> = line.chars().collect();
    let len = chars.len();
    let mut i = 0;
    let mut depth = 0usize;

    while i < len {
        if i + 1 < len && chars[i] == '/' && chars[i + 1] == '/' {
            styled.push((comment_style(), line[i..].to_string()));
            break;
        }

        if i + 1 < len && chars[i] == '/' && chars[i + 1] == '*' {
            let start = i;
            i += 2;
            while i + 1 < len && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i = (i + 2).min(len);
            styled.push((comment_style(), line[start..i].to_string()));
            continue;
        }

        if chars[i] == '"' || chars[i] == '\'' || chars[i] == '`' {
            let quote = chars[i];
            let start = i;
            i += 1;
            while i < len && chars[i] != quote {
                if chars[i] == '\\' {
                    i += 1;
                    if i < len {
                        i += 1;
                    }
                    continue;
                }
                i += 1;
            }
            if i < len {
                i += 1;
            }
            if quote == '`' {
                push_template(line, &(start..i), &mut styled);
            } else {
                styled.push((Style::new().fg(STRING_COLOR), line[start..i].to_string()));
            }
            continue;
        }

        if chars[i].is_ascii_digit() {
            let start = i;
            while i < len && (chars[i].is_alphanumeric() || chars[i] == '.') {
                i += 1;
            }
            styled.push((Style::new().fg(NUMBER_COLOR), line[start..i].to_string()));
            continue;
        }

        if chars[i].is_alphabetic() || chars[i] == '_' {
            let start = i;
            while i < len && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word = &line[start..i];
            let style = if matches!(word, "and" | "or" | "not") {
                Style::new().fg(OPERATOR_COLOR)
            } else if is_control_keyword(word) {
                Style::new().fg(CONTROL_KEYWORD_COLOR)
            } else if PRIMITIVE_TYPES.contains(&word)
                || LITERAL_KEYWORDS.contains(&word)
                || ACTIVE_KEYWORDS.contains(&word)
                || is_reserved_future(word)
            {
                Style::new().fg(KEYWORD_COLOR)
            } else {
                Style::new()
            };
            styled.push((style, word.to_string()));
            continue;
        }

        let style = match chars[i] {
            '(' | '[' | '{' => {
                depth += 1;
                Style::new().fg(bracket_color(depth))
            }
            ')' | ']' | '}' => {
                let color = bracket_color(depth);
                depth = depth.saturating_sub(1);
                Style::new().fg(color)
            }
            '=' | '+' | '-' | '*' | '/' | '%' | '<' | '>' | '&' | '|' | '!' | '^' | '~' | '?' => {
                Style::new().fg(OPERATOR_COLOR)
            }
            _ => Style::new(),
        };
        styled.push((style, chars[i].to_string()));
        i += 1;
    }

    styled
}

struct ReplCompleter {
    buffer: Arc<Mutex<String>>,
}

impl ReplCompleter {
    fn new(buffer: Arc<Mutex<String>>) -> Self {
        Self { buffer }
    }

    /// Analyzes the session buffer, if it already holds any code.
    fn buffer_analysis(&self) -> Option<analysis::DocumentAnalysis> {
        let locked = self.buffer.lock().ok()?;
        if locked.is_empty() {
            return None;
        }
        Some(analysis::analyze(&locked))
    }
}

impl ReplCompleter {
    /// The suggestions themselves, separate from the trait method that hands
    /// them to the line editor.
    ///
    /// `Completer::complete` answers with a `CompletionResult`, which also
    /// carries whether the set is final and what prefix it was computed
    /// against, reedline can now ask for completions without blocking. None of
    /// that concerns the tyrus side, which computes synchronously and always
    /// has a final answer, and the tests want the suggestions rather than the
    /// wrapper. So the work stays here and the trait impl is the adapter.
    pub(crate) fn suggestions_for(&mut self, line: &str, pos: usize) -> Vec<Suggestion> {
        let line_before = &line[..pos];
        let trimmed = line_before.trim_start();

        // If the line (before cursor) starts with ':', complete as a command
        if let Some(cmd_line) = trimmed.strip_prefix(':') {
            let leading = line_before.len() - trimmed.len();
            let cmd_word = cmd_line.split_whitespace().next().unwrap_or("");
            let after_cmd = cmd_line.trim_start_matches(cmd_word).trim_start();

            // If there's already a token after the command word → file-path completion
            if !cmd_word.is_empty() && !after_cmd.is_empty() {
                // `:load` takes a project file; `:save` takes a bare session
                // name; `:restore` a session name or a file path; `:delete` a
                // bare session name.
                let file_cmds = ["load", "restore"];
                let session_cmds = ["restore", "delete"];
                if file_cmds.contains(&cmd_word) || session_cmds.contains(&cmd_word) {
                    let mut suggestions = Vec::new();
                    if file_cmds.contains(&cmd_word) {
                        suggestions.extend(complete_path(after_cmd, pos));
                    }
                    // `:restore`/`:delete` also complete the names of saved sessions.
                    if session_cmds.contains(&cmd_word) {
                        suggestions.extend(complete_saved_sessions(
                            after_cmd,
                            pos,
                            &sessions_dir(),
                        ));
                    }
                    return suggestions;
                }
                return vec![];
            }

            // Complete the command name itself
            let prefix = cmd_word;
            let span_start = leading;
            return COMMANDS
                .iter()
                .filter(|c| c.starts_with(prefix))
                .map(|c| Suggestion {
                    value: format!(":{c} "),
                    description: None,
                    style: None,
                    extra: None,
                    span: Span::new(span_start, pos),
                    append_whitespace: false,
                    display_override: None,
                    match_indices: None,
                })
                .collect();
        }

        // Inside `receiver.` complete the receiver's members (console methods,
        // session enums, imported native enums); otherwise suggest keywords,
        // types, and symbols from the buffer.
        if let Some((receiver, partial)) = member_context(trimmed) {
            let analysis = self.buffer_analysis();
            return member_completions(receiver, partial, analysis.as_ref(), pos);
        }

        // Code context: suggest keywords, types, and symbols from the buffer
        let mut suggestions = code_completions(trimmed, pos);

        // Add symbols from the session buffer if we have enough context
        if trimmed.len() >= 2 {
            if let Ok(locked) = self.buffer.lock() {
                if !locked.is_empty() {
                    let analysis = analysis::analyze(&locked);
                    add_symbol_completions(&mut suggestions, &analysis, trimmed, pos);
                }
            }
        }

        suggestions
    }
}

impl Completer for ReplCompleter {
    fn complete(&mut self, line: &str, pos: usize) -> CompletionResult {
        CompletionResult::fresh(self.suggestions_for(line, pos))
    }
}

/// Splits a member-access suffix (`console.`, `console.l`, `enum?.m`) into the
/// receiver and the member prefix being typed. Returns `None` when the input is
/// not in member-access context.
fn member_context(trimmed: &str) -> Option<(&str, &str)> {
    let bytes = trimmed.as_bytes();
    let mut end = bytes.len();
    while end > 0 {
        let character = bytes[end - 1] as char;
        if character.is_ascii_alphanumeric() || character == '_' {
            end -= 1;
        } else {
            break;
        }
    }
    let partial = &trimmed[end..];
    let before = trimmed[..end]
        .strip_suffix("?.")
        .or_else(|| trimmed[..end].strip_suffix('.'))?;
    if before.is_empty() {
        return None;
    }
    let start = before
        .rfind(|character: char| !(character.is_ascii_alphanumeric() || character == '_'))
        .map(|index| index + 1)
        .unwrap_or(0);
    let receiver = &before[start..];
    if receiver.is_empty() {
        return None;
    }
    Some((receiver, partial))
}

/// Completes the members of `receiver` filtered by the `partial` prefix.
fn member_completions(
    receiver: &str,
    partial: &str,
    analysis: Option<&analysis::DocumentAnalysis>,
    pos: usize,
) -> Vec<Suggestion> {
    let span = Span::new(pos - partial.len(), pos);
    let mut suggestions = Vec::new();
    let push = |suggestions: &mut Vec<Suggestion>, value: String, description: String| {
        suggestions.push(Suggestion {
            value,
            description: Some(description),
            extra: None,
            style: None,
            span,
            append_whitespace: false,
            display_override: None,
            match_indices: None,
        });
    };

    if receiver == "console" {
        for member in tyrus_core::completion_common::CONSOLE_MEMBERS {
            if member.name.starts_with(partial) {
                push(
                    &mut suggestions,
                    format!("{}(", member.name),
                    member.description.to_string(),
                );
            }
        }
        return suggestions;
    }

    let Some(analysis) = analysis else {
        return suggestions;
    };
    let is_session_enum = analysis
        .symbols
        .iter()
        .any(|symbol| symbol.kind == analysis::SymbolKind::Enum && symbol.name == receiver);
    if is_session_enum {
        let enum_prefix = format!("({receiver}) ");
        for symbol in &analysis.symbols {
            if symbol.kind == analysis::SymbolKind::EnumMember
                && symbol.ty.starts_with(&enum_prefix)
                && symbol.name.starts_with(partial)
            {
                push(
                    &mut suggestions,
                    symbol.name.clone(),
                    format!("({receiver}) {}", symbol.name),
                );
            }
        }
        return suggestions;
    }

    if let Some(symbol) = analysis
        .symbols
        .iter()
        .find(|symbol| symbol.kind == analysis::SymbolKind::Import && symbol.name == receiver)
    {
        if let (Some(source), Some(imported)) = (
            symbol.import_source.as_deref(),
            symbol.imported_name.as_deref(),
        ) {
            if let Some(resolved) = module_loader::native_export_enum(source, imported) {
                for (name, _) in resolved.members {
                    if name.starts_with(partial) {
                        push(
                            &mut suggestions,
                            name.clone(),
                            format!("({receiver}) {name}"),
                        );
                    }
                }
            }
        }
    }
    suggestions
}

fn add_symbol_completions(
    suggestions: &mut Vec<Suggestion>,
    analysis: &analysis::DocumentAnalysis,
    trimmed: &str,
    pos: usize,
) {
    // Find the partial word the cursor is on
    let word_start = trimmed
        .rfind(|c: char| !c.is_alphanumeric() && c != '_')
        .map(|i| i + 1)
        .unwrap_or(0);
    let partial = &trimmed[word_start..];
    if partial.is_empty() {
        return;
    }

    let word_abs_start = pos - trimmed.len() + word_start;

    for symbol in &analysis.symbols {
        if symbol.name.starts_with(partial)
            && !symbol.name.starts_with("__tyrus")
            && !suggestions.iter().any(|s| s.value == symbol.name)
        {
            let kind_str = match symbol.kind {
                analysis::SymbolKind::Function => "fn",
                analysis::SymbolKind::Variable => "var",
                analysis::SymbolKind::Parameter => "param",
                analysis::SymbolKind::Import => "import",
                analysis::SymbolKind::Interface => "interface",
                analysis::SymbolKind::TypeAlias => "type",
                analysis::SymbolKind::Property => "prop",
                analysis::SymbolKind::Enum => "enum",
                analysis::SymbolKind::EnumMember => "member",
            };
            suggestions.push(Suggestion {
                value: symbol.name.clone(),
                description: Some(format!("{kind_str} ({})", symbol.ty)),
                extra: None,
                style: None,
                span: Span::new(word_abs_start, pos),
                append_whitespace: false,
                display_override: None,
                match_indices: None,
            });
        }
    }
}

fn code_completions(trimmed: &str, pos: usize) -> Vec<Suggestion> {
    if trimmed.is_empty() {
        return vec![];
    }

    // Find the partial word the cursor is on
    let word_start = trimmed
        .rfind(|c: char| !c.is_alphanumeric() && c != '_')
        .map(|i| i + 1)
        .unwrap_or(0);
    let partial = &trimmed[word_start..];
    if partial.is_empty() {
        return vec![];
    }

    let word_abs_start = pos - trimmed.len() + word_start;

    // Active keywords, primitive types, and literal keywords come from
    // `tyrus_core::keywords` (the single source also used for the editor
    // artifacts), so the REPL never drifts from the language.
    let mut suggestions: Vec<Suggestion> = ACTIVE_KEYWORDS
        .iter()
        .filter(|k| !PRIMITIVE_TYPES.contains(k) && !LITERAL_KEYWORDS.contains(k))
        .chain(PRIMITIVE_TYPES.iter())
        .chain(LITERAL_KEYWORDS.iter())
        .filter(|k| k.starts_with(partial))
        .map(|k| Suggestion {
            value: format!("{k} "),
            description: Some("keyword".to_string()),
            extra: None,
            style: None,
            span: Span::new(word_abs_start, pos),
            append_whitespace: false,
            display_override: None,
            match_indices: None,
        })
        .collect();

    for function in tyrus_core::completion_common::PRINT_FUNCTIONS {
        if function.name.starts_with(partial) {
            suggestions.push(Suggestion {
                value: format!("{}(", function.name),
                description: Some(function.description.to_string()),
                extra: None,
                style: None,
                span: Span::new(word_abs_start, pos),
                append_whitespace: false,
                display_override: None,
                match_indices: None,
            });
        }
    }

    if "console.log".starts_with(partial) {
        suggestions.push(Suggestion {
            value: "console.log(".to_string(),
            description: Some("write to stdout".to_string()),
            extra: None,
            style: None,
            span: Span::new(word_abs_start, pos),
            append_whitespace: false,
            display_override: None,
            match_indices: None,
        });
    }

    suggestions
}

fn complete_path(partial: &str, pos: usize) -> Vec<Suggestion> {
    let path_start = pos - partial.len();

    // Use the directory part of partial for listing, the file part for filtering
    let (dir_part, file_prefix) = match std::path::Path::new(partial).parent() {
        Some(p) if !p.as_os_str().is_empty() => {
            let dir = p.to_string_lossy().to_string();
            let file = std::path::Path::new(partial)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            (dir, file)
        }
        _ => (".".to_string(), partial.to_string()),
    };

    let entries = match fs::read_dir(&dir_part) {
        Ok(entries) => entries,
        Err(_) => return vec![],
    };

    entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(&file_prefix))
        })
        .map(|p| {
            let display = p.to_string_lossy().to_string();
            let is_dir = p.is_dir();
            let value = if is_dir {
                format!("{}/", display)
            } else {
                display
            };
            Suggestion {
                value,
                description: if is_dir {
                    Some("directory".to_string())
                } else {
                    None
                },
                style: None,
                extra: None,
                span: Span::new(path_start, pos),
                append_whitespace: !is_dir,
                display_override: None,
                match_indices: None,
            }
        })
        .collect()
}

/// Completions for the names of saved sessions (`.tyr` files in the sessions
/// directory), used by `:restore`.
fn complete_saved_sessions(partial: &str, pos: usize, dir: &Path) -> Vec<Suggestion> {
    let span_start = pos - partial.len();
    let Ok(entries) = fs::read_dir(dir) else {
        return vec![];
    };
    entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "tyr"))
        .filter_map(|path| {
            let name = path.file_name()?.to_string_lossy().into_owned();
            name.starts_with(partial).then_some((name, path))
        })
        .map(|(name, path)| Suggestion {
            value: name,
            description: Some(path.display().to_string()),
            style: None,
            extra: None,
            span: Span::new(span_start, pos),
            append_whitespace: false,
            display_override: None,
            match_indices: None,
        })
        .collect()
}

const PROMPT_MAIN: &str = "tyrus> ";
const PROMPT_CONT: &str = ".... ";
const HISTORY_SIZE: usize = 5000;

struct ReplPrompt {
    continuation: bool,
}

/// Keeps input in the same raw, LF-to-CR-normalizing mode between line reads.
/// Reedline otherwise restores canonical mode while the host evaluates a line,
/// allowing input received in that interval to be converted and later batched
/// as Ctrl+J submissions. The original attributes are restored on every exit.
#[cfg(unix)]
struct ReplTerminalMode {
    fd: std::os::fd::RawFd,
    original: libc::termios,
}

#[cfg(unix)]
impl ReplTerminalMode {
    fn enter() -> std::io::Result<Self> {
        let fd = std::io::stdin().as_raw_fd();
        let mut original = std::mem::MaybeUninit::<libc::termios>::uninit();
        if unsafe { libc::tcgetattr(fd, original.as_mut_ptr()) } == -1 {
            return Err(std::io::Error::last_os_error());
        }
        let original = unsafe { original.assume_init() };
        let active = raw_input_attributes(original);
        if unsafe { libc::tcsetattr(fd, libc::TCSANOW, &active) } == -1 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(Self { fd, original })
    }
}

/// Enables raw input without changing terminal output processing.
///
/// `cfmakeraw` clears `c_oflag`, including `OPOST`. That makes a newline move
/// down without returning to column zero, which garbles the multi-line banner
/// and every subsequent REPL message. The REPL needs raw input only, so retain
/// the terminal's existing output flags.
#[cfg(unix)]
fn raw_input_attributes(original: libc::termios) -> libc::termios {
    let mut active = original;
    unsafe { libc::cfmakeraw(&mut active) };
    active.c_iflag |= libc::INLCR;
    active.c_oflag = original.c_oflag;
    active
}

#[cfg(unix)]
impl Drop for ReplTerminalMode {
    fn drop(&mut self) {
        let _ = unsafe { libc::tcsetattr(self.fd, libc::TCSANOW, &self.original) };
    }
}

#[cfg(not(unix))]
struct ReplTerminalMode;

#[cfg(not(unix))]
impl ReplTerminalMode {
    fn enter() -> std::io::Result<Self> {
        Ok(Self)
    }
}

/// Reads one line without letting reedline collapse a raw LF-delimited burst.
///
/// In raw mode crossterm exposes LF as Ctrl+J. Reedline's Emacs mode maps that
/// key to Submit, but its input batcher only stops collecting at a CR-derived
/// Enter event. A burst containing several LF-delimited lines is consequently
/// parsed as one batch, and processing the first Submit drops the rest. Enabling
/// the terminal's NL-to-CR input mapping makes both submission paths reach the
/// batcher as Enter without changing interactive Ctrl+J behavior.
///
/// # This is one of two halves, and neither covers the other
///
/// This one handles input that is *already* LF: a paste into a terminal without
/// bracketed-paste support. [`ReplTerminalMode`] handles input that only
/// becomes LF on the way in, while a line is being evaluated, reedline has
/// restored canonical mode, where `ICRNL` is on by default and rewrites every
/// arriving CR into LF. Anything typed during an evaluation therefore reaches
/// the next read as Ctrl+J and hits the same batcher defect, even though the
/// terminal sent CR. Holding the mode across evaluations is what stops that.
///
/// The two are easy to mistake for one because they end at the same symptom.
/// Removing this call leaves a burst of LF lines broken; removing
/// [`ReplTerminalMode`] leaves ordinary typing during an evaluation broken, and
/// that one only shows up when an evaluation is slow enough for a key to land
/// inside it, a loaded machine is enough. Both were verified by reverting each
/// on its own: without this call one test fails and the other forty-three pass;
/// the ICRNL rewrite was confirmed by reading the flag back from a fresh pty.
fn read_repl_line(editor: &mut Reedline, prompt: &dyn Prompt) -> std::io::Result<Signal> {
    terminal::enable_raw_mode()?;
    if let Err(error) = map_line_feed_to_carriage_return() {
        let _ = terminal::disable_raw_mode();
        return Err(error);
    }
    editor.read_line(prompt)
}

#[cfg(unix)]
fn map_line_feed_to_carriage_return() -> std::io::Result<()> {
    let fd = std::io::stdin().as_raw_fd();
    let mut attributes = std::mem::MaybeUninit::<libc::termios>::uninit();
    if unsafe { libc::tcgetattr(fd, attributes.as_mut_ptr()) } == -1 {
        return Err(std::io::Error::last_os_error());
    }
    let mut attributes = unsafe { attributes.assume_init() };
    attributes.c_iflag |= libc::INLCR;
    if unsafe { libc::tcsetattr(fd, libc::TCSANOW, &attributes) } == -1 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(not(unix))]
fn map_line_feed_to_carriage_return() -> std::io::Result<()> {
    Ok(())
}

impl Prompt for ReplPrompt {
    fn render_prompt_left(&self) -> Cow<'_, str> {
        if self.continuation {
            PROMPT_CONT.into()
        } else {
            PROMPT_MAIN.into()
        }
    }

    fn render_prompt_right(&self) -> Cow<'_, str> {
        Cow::Borrowed("")
    }

    fn render_prompt_indicator(&self, _: PromptEditMode) -> Cow<'_, str> {
        Cow::Borrowed("")
    }

    fn render_prompt_multiline_indicator(&self) -> Cow<'_, str> {
        Cow::Borrowed("")
    }

    fn render_prompt_history_search_indicator(&self, _: PromptHistorySearch) -> Cow<'_, str> {
        Cow::Borrowed("")
    }
}

/// The outcome of previewing the accumulated REPL input with the real parser.
#[derive(Debug)]
enum InputStatus {
    /// The input parses as a complete program and can be evaluated.
    Ready,
    /// The input is an incomplete prefix that more lines may complete.
    Incomplete,
    /// The input has a genuine parse error that more input cannot fix.
    Error(String),
}

/// Whether a parse error happened because the input ran out mid-construct (an
/// incomplete prefix) rather than because of a wrong token.
///
/// The parser answers this structurally, in `ParseError::at_end_of_input`. It
/// used to be answered here by searching the message for `found EOF`, which
/// made diagnostic wording load bearing without saying so anywhere: renaming
/// that message to `found end of file` turned every continuation prompt in the
/// REPL into an error, and only the test suite noticed.
fn eof_error(error: &ParseError) -> bool {
    error.at_end_of_input
}

/// Previews the accumulated input with the real parser, so a genuine parse
/// error (for example a stray `;` inside an unclosed call) is reported
/// immediately instead of leaving the prompt waiting on a continuation line.
fn input_status(source: &str) -> InputStatus {
    // The parser only sees well-formed tokens; a lexer failure means the input
    // is still open (an unterminated string, template or comment).
    let Ok(parser) = Parser::from_source(source) else {
        return InputStatus::Incomplete;
    };
    let mut parser = parser;
    match parser.parse_program() {
        Ok(_) => InputStatus::Ready,
        Err(error) if eof_error(&error) => InputStatus::Incomplete,
        Err(error) => InputStatus::Error(error.message),
    }
}

fn history_path() -> PathBuf {
    directories::BaseDirs::new()
        .map(|d| d.home_dir().join(".tyrus_repl_history"))
        .unwrap_or_else(|| PathBuf::from(".tyrus_repl_history"))
}

/// Directory where `:save` stores session files, one `.tyr` file per session.
/// It lives in the user's config directory so sessions survive across REPL
/// invocations and are independent of the current working directory.
fn sessions_dir() -> PathBuf {
    directories::BaseDirs::new()
        .map(|d| d.home_dir().join(".tyrus").join("repl"))
        .unwrap_or_else(|| PathBuf::from(".tyrus/repl"))
}

/// One saved session, described by a `.tyr` file in the sessions directory.
struct SavedSession {
    name: String,
    path: PathBuf,
    lines: usize,
    bytes: usize,
    modified: u64,
}

/// Validates a `:save` argument and returns the target file. Sessions are
/// stored as `.tyr` files named by the developer in the sessions directory.
fn session_dest(dir: &Path, name: &str) -> Result<PathBuf, String> {
    if !name.ends_with(".tyr") {
        return Err(":save requires a `.tyr` extension (e.g. `:save session.tyr`)".to_string());
    }
    if name.contains('/') || name.contains('\\') {
        return Err(format!(
            ":save stores sessions in `{}`; use a bare name like `:save session.tyr`",
            dir.display()
        ));
    }
    Ok(dir.join(name))
}

/// Resolves a `:restore` argument to a session file in the sessions directory,
/// appending `.tyr` when the name has no extension.
fn session_file(dir: &Path, arg: &str) -> PathBuf {
    let name = if arg.ends_with(".tyr") {
        arg.to_string()
    } else {
        format!("{arg}.tyr")
    };
    dir.join(name)
}

/// Human-friendly age of a file, e.g. `just now`, `5m ago`, `3h ago`, `2d ago`.
fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn relative_time(now: u64, epoch_secs: u64) -> String {
    let delta = now.saturating_sub(epoch_secs);
    if delta < 60 {
        "just now".to_string()
    } else if delta < 3600 {
        format!("{}m ago", delta / 60)
    } else if delta < 86_400 {
        format!("{}h ago", delta / 3600)
    } else {
        format!("{}d ago", delta / 86_400)
    }
}

/// Renders the `:list` output from the `.tyr` files in the sessions directory,
/// newest first.
fn display_sessions(dir: &Path) -> String {
    let mut sessions: Vec<SavedSession> = match fs::read_dir(dir) {
        Ok(entries) => entries
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|ext| ext == "tyr"))
            .filter_map(|path| {
                // Only the byte size and line count are needed, so stream the
                // file instead of reading it whole: `:list` should stay cheap
                // even with many large saved sessions.
                let metadata = fs::metadata(&path).ok()?;
                let file = fs::File::open(&path).ok()?;
                let lines = std::io::BufReader::new(file).lines().count();
                let modified = metadata
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                Some(SavedSession {
                    name: path.file_name()?.to_string_lossy().into_owned(),
                    path,
                    lines,
                    bytes: metadata.len() as usize,
                    modified,
                })
            })
            .collect(),
        Err(_) => vec![],
    };
    sessions.sort_by_key(|s| s.modified);
    sessions.reverse();
    if sessions.is_empty() {
        return "No saved sessions yet. Use :save <name.tyr> to save the session buffer."
            .to_string();
    }
    let mut out = String::from("Saved sessions:\n");
    for session in sessions {
        out.push_str(&format!(
            "  {:<16} {:>5} lines {:>6} B  {:<10} {}\n",
            session.name,
            session.lines,
            session.bytes,
            relative_time(now_secs(), session.modified),
            session.path.display(),
        ));
    }
    out
}

/// Names of top-level variables, functions, and types declared in `source`,
/// used by `:restore --merge` to detect conflicts with the current session
/// before executing anything.
fn declared_names(source: &str) -> std::collections::HashSet<String> {
    analysis::analyze(source)
        .symbols
        .into_iter()
        .filter(|symbol| {
            matches!(
                symbol.kind,
                analysis::SymbolKind::Variable
                    | analysis::SymbolKind::Function
                    | analysis::SymbolKind::Interface
                    | analysis::SymbolKind::TypeAlias
                    | analysis::SymbolKind::Enum
            )
        })
        .map(|symbol| symbol.name)
        .collect()
}

/// Wraps the session buffer in a `const main = (): void => { ... };` module.
fn wrap_buffer(buffer: &str) -> String {
    let mut code = String::new();
    code.push_str("const main = (): void => {\n");
    for line in buffer.lines() {
        code.push_str("    ");
        code.push_str(line);
        code.push('\n');
    }
    code.push_str("};\n");
    code
}

struct Session {
    buffer: String,
    buffer_arc: Arc<Mutex<String>>,
    temp_dir: TempDir,
    temp_path: PathBuf,
    compiler: ReplCompiler,
    /// The accumulated inputs, one per evaluation. The buffer keeps its text
    /// form for display/save/restore; the units drive the incremental compile.
    units: Vec<String>,
    /// Where `:save` stores session `.tyr` files (`~/.tyrus/repl` by default).
    /// Kept on the session so tests can redirect it away from the user's home
    /// directory.
    sessions_dir: PathBuf,
    /// The persistent JIT engine. `None` when it could not be created, in
    /// which case evaluations fall back to whole-buffer compilation.
    repl: Option<ReplJitSession>,
}

/// The session state rolled back when an evaluation fails.
struct Snapshot {
    buffer: String,
    units: Vec<String>,
}

impl Session {
    fn new() -> Self {
        let temp_dir = TempDir::new().expect("failed to create temp directory");
        let temp_path = temp_dir.path().to_path_buf();
        let buffer_arc = Arc::new(Mutex::new(String::new()));
        Self {
            buffer: String::new(),
            buffer_arc,
            temp_dir,
            temp_path,
            compiler: ReplCompiler::new(),
            units: Vec::new(),
            sessions_dir: sessions_dir(),
            repl: ReplJitSession::new().ok(),
        }
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            buffer: self.buffer.clone(),
            units: self.units.clone(),
        }
    }

    fn restore_snapshot(&mut self, snapshot: Snapshot) {
        self.buffer = snapshot.buffer;
        self.units = snapshot.units;
        self.sync_buffer();
    }

    fn sync_buffer(&self) {
        if let Ok(mut locked) = self.buffer_arc.lock() {
            *locked = self.buffer.clone();
        }
    }

    fn reset(&mut self) {
        self.buffer.clear();
        self.units.clear();
        self.sync_buffer();
        self.temp_dir = TempDir::new().expect("failed to create temp directory");
        self.temp_path = self.temp_dir.path().to_path_buf();
        // A fresh session must start from a fresh JIT: the step and symbol
        // names would otherwise collide with the previous session's modules.
        self.repl = ReplJitSession::new().ok();
    }

    /// Write the transformed source as the entry file, returning its path.
    fn write_entry(&self, source: &str) -> Result<PathBuf, String> {
        let src_dir = self.temp_path.join("src");
        fs::create_dir_all(&src_dir).map_err(|e| format!("failed to create src/: {e}"))?;
        let entry = src_dir.join("main.tyr");
        fs::write(&entry, source).map_err(|e| format!("failed to write main.tyr: {e}"))?;
        Ok(entry)
    }

    /// Compile the accumulated units once and run the latest step through the
    /// persistent JIT engine. Declaration-only evaluations are still compiled
    /// (so invalid code is rejected and symbols are registered) but run nothing.
    fn compile_incremental(&mut self) -> Result<String, String> {
        // Module-scope declarations are rewritten bare (`let x: <type>;`) and
        // their initializer runs only in the step; declarations without an
        // annotation resolve their type from the initializer in the session
        // context so the emitted module compiles.
        let transform = repl_transform::transform_units(&self.units, |_name, initializer| {
            self.cmd_type(initializer).ok()
        });
        let entry = self.write_entry(&transform.source)?;
        let program =
            module_loader::load_program(&entry, None).map_err(|e| format!("error: {e}"))?;
        let repl = self
            .repl
            .as_mut()
            .ok_or("internal: incremental JIT session is missing")?;
        if transform.last_has_step {
            let step_symbol = repl_transform::step_symbol(self.units.len());
            repl.add_and_run(&program, "__repl__", &step_symbol)
        } else {
            repl.add_module(&program, "__repl__")?;
            Ok(String::new())
        }
    }

    /// Compile and run the current buffer as a whole (used when the persistent
    /// JIT engine is unavailable).
    fn compile_whole_buffer(&self) -> Result<String, String> {
        let source = wrap_buffer(&self.buffer);
        self.compiler.compile_and_run(&source, &self.temp_path)
    }

    /// Reset the JIT engine so the next evaluation registers the accumulated
    /// units again from scratch. Used after a JIT-level failure or when the
    /// buffer was replaced wholesale.
    fn reset_jit(&mut self) {
        self.repl = ReplJitSession::new().ok();
    }

    fn eval(&mut self, code: &str) -> Result<(), String> {
        let saved = self.snapshot();
        self.buffer.push_str(code);
        self.buffer.push('\n');
        self.units.push(code.to_string());
        self.sync_buffer();

        let result = if self.repl.is_some() {
            self.compile_incremental()
        } else {
            self.compile_whole_buffer()
        };

        match result {
            Ok(stdout) => {
                if !stdout.is_empty() {
                    print!("{}", stdout);
                }
                Ok(())
            }
            Err(stderr) => {
                self.restore_snapshot(saved);
                if stderr.starts_with("error[jit]") {
                    // The JIT may have partially absorbed the failed module;
                    // the next evaluation re-registers every unit from scratch.
                    self.reset_jit();
                }
                Err(stderr)
            }
        }
    }

    fn cmd_doc(&self, symbol: &str) {
        let analysis = analysis::analyze(&self.buffer);
        if let Some(sym) = analysis.symbol_named(symbol) {
            println!("symbol: {}", sym.name);
            println!("type:   {}", sym.ty);
            if !sym.parameters.is_empty() {
                let params: Vec<String> = sym
                    .parameters
                    .iter()
                    .map(|p| {
                        let name = match &p.pattern {
                            tyrus_core::ast::ParamPattern::Name(n) => n.clone(),
                            _ => "[destructured]".to_string(),
                        };
                        format!("{}: {}", name, p.ty)
                    })
                    .collect();
                println!("params: {}", params.join(", "));
            }
            if let Some(doc) = &sym.documentation {
                if !doc.summary.is_empty() {
                    println!("\n{}", doc.summary);
                }
                if !doc.description.is_empty() && doc.description != doc.summary {
                    println!("{}", doc.description);
                }
                for (name, desc) in &doc.params {
                    println!("  @param {}, {}", name, desc);
                }
                if let Some(ret) = &doc.returns {
                    println!("  @returns {}", ret);
                }
                if let Some(msg) = &doc.deprecated {
                    println!("  @deprecated {}", msg);
                }
                for example in &doc.examples {
                    println!("\n```\n{}\n```", example);
                }
            }
        } else {
            eprintln!("error: symbol `{symbol}` not found");
        }
    }

    fn cmd_type(&self, expr: &str) -> Result<String, String> {
        // Analyze the expression in the context of the session buffer so that
        // symbols declared by earlier evaluations resolve (analyzing the bare
        // expression leaves every reference `unknown`).
        let mut source = self.buffer.clone();
        source.push('\n');
        source.push_str(&format!("const __tyrus_type_result = {};\n", expr));
        let analysis = analysis::analyze(&source);
        if let Some(sym) = analysis.symbol_named("__tyrus_type_result") {
            if sym.ty != "unknown" {
                return Ok(sym.ty.to_string());
            }
        }
        // The type could not be determined (`unknown`): report diagnostics
        // inside the wrapped expression, not stale ones from the session
        // buffer.
        let mut msgs = Vec::new();
        let expr_offset = self.buffer.len() + 1;
        for d in &analysis.diagnostics {
            if d.range.start >= expr_offset {
                msgs.push(d.message.clone());
            }
        }
        if msgs.is_empty() {
            Err("error: could not determine type of expression".to_string())
        } else {
            Err(format!("error: {}", msgs.join("\nerror: ")))
        }
    }

    fn save(&self, name: &str) {
        let dest = match session_dest(&self.sessions_dir, name) {
            Ok(dest) => dest,
            Err(message) => {
                eprintln!("error: {message}");
                return;
            }
        };
        if let Err(e) = fs::create_dir_all(&self.sessions_dir) {
            eprintln!(
                "error: failed to create `{}`: {e}",
                self.sessions_dir.display()
            );
            return;
        }
        match fs::write(&dest, &self.buffer) {
            Ok(_) => println!(
                "Session saved to `{}` ({} bytes).",
                dest.display(),
                self.buffer.len()
            ),
            Err(e) => eprintln!("error: failed to save to `{}`: {e}", dest.display()),
        }
    }

    /// Renders the list of sessions saved via `:save`, newest first.
    fn list(&self) -> String {
        display_sessions(&self.sessions_dir)
    }

    /// Removes a saved session file from the sessions directory. Only bare
    /// names are accepted so `:delete` can never reach a file outside it.
    fn delete(&self, name: &str) {
        if name.contains('/') || name.contains('\\') {
            eprintln!(
                "error: :delete only removes sessions from `{}`; use a bare name like `:delete session.tyr`",
                self.sessions_dir.display()
            );
            return;
        }
        let path = session_file(&self.sessions_dir, name);
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| name.to_string());
        match fs::remove_file(&path) {
            Ok(_) => println!("File {file_name} deleted successfully."),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                eprintln!("error: File {file_name} not found.\nRun :list to see saved sessions.");
            }
            Err(e) => eprintln!("error: failed to delete `{}`: {e}", path.display()),
        }
    }

    /// Restores a saved session or file. By default this resets the
    /// environment first, so the restored code always runs the way it did at
    /// `:save` time. With `merge`, the current environment is kept and the
    /// restored code is merged into it; a name already defined in either side
    /// aborts the whole operation before anything is executed, leaving the
    /// session unchanged.
    fn restore(&mut self, arg: &str, merge: bool) {
        // An existing literal path wins (loading a project `.tyr` file);
        // otherwise the argument names a saved session in the sessions
        // directory, and `.tyr` is appended when the name has no extension.
        let path = if fs::metadata(arg).is_ok() {
            Cow::Borrowed(arg)
        } else {
            Cow::Owned(session_file(&self.sessions_dir, arg).display().to_string())
        };

        let content = match fs::read_to_string(&*path) {
            Ok(c) => c,
            Err(e) => {
                let hint = if arg.contains('/') || arg.contains('\\') {
                    ""
                } else {
                    "\nRun :list to see saved sessions."
                };
                eprintln!("error: cannot read `{arg}`: {e}{hint}");
                return;
            }
        };

        if merge {
            let mut conflicts: Vec<String> = declared_names(&self.buffer)
                .intersection(&declared_names(&content))
                .cloned()
                .collect();
            if !conflicts.is_empty() {
                conflicts.sort();
                eprintln!(
                    "error: cannot merge `{path}`: already defined in the current session: {}\nUse :reset to clear the current session, or drop --merge to reset before restoring.",
                    conflicts.join(", ")
                );
                return;
            }
        } else {
            self.reset();
        }

        let saved = self.snapshot();
        let line_count = content.lines().count();
        eprintln!("Restored {line_count} lines from `{path}`:");
        self.replay_source(path.as_ref(), &content, saved);
    }

    /// Replays `content` (read from `path`) the way it was typed: splits it
    /// into units with the same completeness detection the run loop uses,
    /// echoes each unit as a `tyrus> ` transcript with syntax highlighting,
    /// and runs it, so every program output appears right below the line
    /// that produced it. Used by `:restore` and `:load` alike. On any
    /// failure, rolls back to `saved` and reports the error, leaving the
    /// session unchanged.
    fn replay_source(&mut self, path: &str, content: &str, saved: Snapshot) {
        let mut pending = String::new();
        let mut pending_lines: Vec<&str> = Vec::new();
        let mut failed = None;
        for line in content.lines() {
            pending.push_str(line);
            pending.push('\n');
            pending_lines.push(line);
            match input_status(&pending) {
                InputStatus::Ready => {
                    if !self.replay_unit(pending.trim_end(), &pending_lines) {
                        failed = Some(format!("`{path}` contains invalid tyrus code"));
                        break;
                    }
                    pending.clear();
                    pending_lines.clear();
                }
                InputStatus::Incomplete => {}
                InputStatus::Error(message) => {
                    failed = Some(message);
                    break;
                }
            }
        }
        if failed.is_none() && !pending_lines.is_empty() {
            failed = Some(format!("`{path}` ends with incomplete code"));
        }
        if let Some(message) = failed {
            self.restore_snapshot(saved);
            self.reset_jit();
            eprintln!("error: {message}; session unchanged.");
        }
    }

    /// Echoes one restored unit the way it was typed (main prompt on the first
    /// line, continuation prompt on the rest, syntax-highlighted) and evaluates
    /// it, returning whether it succeeded.
    fn replay_unit(&mut self, code: &str, lines: &[&str]) -> bool {
        for (index, line) in lines.iter().enumerate() {
            let prompt = if index == 0 { PROMPT_MAIN } else { PROMPT_CONT };
            let styled = TyrusHighlighter.highlight(line, line.len()).render_simple();
            eprintln!("{prompt}{styled}");
        }
        match self.eval(code) {
            Ok(()) => true,
            Err(stderr) => {
                eprint!("{}", stderr);
                false
            }
        }
    }

    fn edit(&mut self) {
        if self.buffer.is_empty() {
            eprintln!("error: nothing to edit (buffer is empty)");
            return;
        }
        let editor = std::env::var("EDITOR")
            .or_else(|_| std::env::var("VISUAL"))
            .unwrap_or_else(|_| "nano".to_string());

        let edit_path = self.temp_path.join("_repl_edit.tyr");
        if fs::write(&edit_path, &self.buffer).is_err() {
            eprintln!("error: failed to write temporary file for editing");
            return;
        }

        let launched = process::Command::new(&editor).arg(&edit_path).status();

        match launched {
            Ok(_) => {
                let new_content = match fs::read_to_string(&edit_path) {
                    Ok(c) => c,
                    Err(e) => {
                        eprintln!("error: could not read edited file: {e}");
                        return;
                    }
                };
                if new_content == self.buffer {
                    println!("(unchanged)");
                    return;
                }
                let saved = self.snapshot();
                self.buffer = new_content;
                self.units = vec![self.buffer.clone()];
                self.sync_buffer();
                self.reset_jit();
                match self.compile_incremental() {
                    Ok(stdout) => {
                        println!("Buffer updated from editor.");
                        if !stdout.is_empty() {
                            print!("{}", stdout);
                        }
                    }
                    Err(stderr) => {
                        self.restore_snapshot(saved);
                        self.reset_jit();
                        eprint!("{}", stderr);
                        eprintln!("error: edited code has errors; session unchanged.");
                    }
                }
            }
            Err(e) => eprintln!("error: failed to launch editor `{editor}`: {e}"),
        }
    }

    fn load_file(&mut self, path: &str) {
        let content = match fs::read_to_string(path) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("error: file `{path}` not found: {e}");
                return;
            }
        };

        let saved = self.snapshot();
        let line_count = content.lines().count();
        eprintln!("Loaded {line_count} lines from `{path}`:");
        self.replay_source(path, &content, saved);
    }
}

/// The `:help` command list. Descriptions are aligned to the longest command
/// (`:restore <name|file> [--merge|-m]`), so every description starts at the
/// same column.
fn help_lines() -> Vec<String> {
    let commands = [
        (":help", "Show this help"),
        (":clear", "Clear screen and session buffer"),
        (":load <file>", "Load and evaluate a .tyr file"),
        (":type <expr>", "Show the inferred type of an expression"),
        (":doc <symbol>", "Show documentation for a symbol"),
        (":edit", "Edit session buffer in external editor ($EDITOR)"),
        (
            ":save <name.tyr>",
            "Save session buffer to ~/.tyrus/repl/<name>.tyr",
        ),
        (
            ":restore <name|file> [--merge|-m]",
            "Restore a saved session (resets first; --merge keeps the current buffer)",
        ),
        (
            ":delete <name>",
            "Delete a saved session from ~/.tyrus/repl",
        ),
        (":list", "List sessions saved via :save (~/.tyrus/repl)"),
        (":reset", "Reset the entire session"),
        (":exit", "Exit the REPL"),
        (":quit", "Alias for :exit"),
        (":q", "Alias for :exit"),
    ];
    let width = commands.iter().map(|(cmd, _)| cmd.len()).max().unwrap_or(0);
    commands
        .iter()
        .map(|(cmd, desc)| format!("  {cmd:<width$}  {desc}"))
        .collect()
}

fn cmd_help() {
    println!("Commands (prefix with :):");
    for line in help_lines() {
        println!("{line}");
    }
    println!();
    println!("Multi-line input is auto-detected by bracket matching.");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// Resolve module-scope declaration types from the analysis of the
    /// accumulated units, mirroring `Session::cmd_type` for the transform's
    /// bare declarations. Test units only use unique global names, so a name
    /// lookup cannot collide with shadowed locals.
    fn test_type_resolver(units: &[String]) -> impl FnMut(&str, &str) -> Option<String> + '_ {
        let analysis = analysis::analyze(&units.join("\n"));
        move |name, _initializer| {
            analysis
                .symbols
                .iter()
                .find(|symbol| symbol.name == name)
                .filter(|symbol| symbol.ty != "unknown")
                .map(|symbol| symbol.ty.clone())
        }
    }

    fn make_completer() -> ReplCompleter {
        ReplCompleter::new(Arc::new(Mutex::new(String::new())))
    }

    #[test]
    fn banner_text_renders_a_multiline_figlet_art() {
        let text = banner_text();
        assert!(
            text.lines().count() > 1,
            "expected multi-line FIGlet art, got: {text:?}"
        );
        assert!(text.chars().all(|character| character != '\t'));
    }

    #[cfg(unix)]
    #[test]
    fn raw_input_attributes_preserve_terminal_output_processing() {
        let mut original: libc::termios = unsafe { std::mem::zeroed() };
        original.c_oflag = libc::OPOST;

        let active = raw_input_attributes(original);

        assert_eq!(active.c_oflag, original.c_oflag);
        assert_ne!(active.c_iflag & libc::INLCR, 0);
    }

    #[test]
    fn completer_offers_all_commands_on_colon() {
        let mut c = make_completer();
        let suggestions = c.suggestions_for(":", 1);
        assert_eq!(suggestions.len(), COMMANDS.len());
        for cmd in COMMANDS {
            assert!(
                suggestions.iter().any(|s| s.value == format!(":{cmd} ")),
                "missing suggestion for :{cmd}",
            );
        }
    }

    #[test]
    fn completer_filters_by_prefix() {
        let mut c = make_completer();
        let suggestions = c.suggestions_for(":sa", 3);
        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].value, ":save ");
    }

    #[test]
    fn completer_offers_doc() {
        let mut c = make_completer();
        let suggestions = c.suggestions_for(":do", 3);
        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].value, ":doc ");
    }

    #[test]
    fn completer_offers_help() {
        let mut c = make_completer();
        let suggestions = c.suggestions_for(":he", 3);
        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].value, ":help ");
    }

    #[test]
    fn completer_no_match_returns_empty() {
        let mut c = make_completer();
        let suggestions = c.suggestions_for(":zzz", 4);
        assert!(suggestions.is_empty());
    }

    #[test]
    fn completer_span_covers_colon_prefix() {
        let mut c = make_completer();
        let suggestions = c.suggestions_for("  :he", 5);
        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].span.start, 2); // ':' position
        assert_eq!(suggestions[0].span.end, 5); // cursor position
    }

    #[test]
    fn completer_suggests_keywords() {
        let mut c = make_completer();
        let suggestions = c.suggestions_for("con", 3);
        assert!(
            !suggestions.is_empty(),
            "expected keyword completions for `con`"
        );
        assert!(
            suggestions.iter().any(|s| s.value.starts_with("const")),
            "expected `const` in results"
        );
    }

    #[test]
    fn completer_suggests_primitives() {
        let mut c = make_completer();
        let suggestions = c.suggestions_for("st", 2);
        assert!(
            suggestions.iter().any(|s| s.value.starts_with("string")),
            "expected `string` in results"
        );
    }

    #[test]
    fn completer_suggests_print_builtins() {
        let mut c = make_completer();
        let suggestions = c.suggestions_for("pri", 3);
        let values: Vec<&str> = suggestions
            .iter()
            .map(|suggestion| suggestion.value.as_str())
            .collect();
        assert_eq!(
            values,
            vec![
                "print(",
                "printError(",
                "printWarn(",
                "printRaw(",
                "printCR("
            ]
        );
    }

    #[test]
    fn completer_suggests_console_members_after_dot() {
        let mut c = make_completer();
        let suggestions = c.suggestions_for("console.l", 9);
        assert_eq!(suggestions.len(), 1, "got: {suggestions:?}");
        assert_eq!(suggestions[0].value, "log(");
        assert_eq!(
            suggestions[0].description.as_deref(),
            Some("write to stdout")
        );
        // The span covers only the member prefix, not the `console.` receiver.
        assert_eq!(suggestions[0].span.start, 8);
        assert_eq!(suggestions[0].span.end, 9);
    }

    #[test]
    fn completer_suggests_all_console_members_after_dot() {
        let mut c = make_completer();
        let suggestions = c.suggestions_for("console.", 8);
        let values: Vec<&str> = suggestions.iter().map(|s| s.value.as_str()).collect();
        assert_eq!(values, vec!["log(", "error(", "warn("]);
    }

    #[test]
    fn completer_suggests_console_members_with_optional_chain() {
        let mut c = make_completer();
        let suggestions = c.suggestions_for("console?.e", 10);
        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].value, "error(");
    }

    #[test]
    fn completer_does_not_offer_keywords_inside_member_context() {
        let mut c = make_completer();
        // Inside `console.` only members are suggested, no `let`/`lo*` keywords.
        let suggestions = c.suggestions_for("console.l", 9);
        assert!(
            suggestions.iter().all(|s| s.value != "let "),
            "keyword `let` leaked into member completion: {suggestions:?}"
        );
    }

    #[test]
    fn completer_suggests_enum_members_from_buffer() {
        let buf = Arc::new(Mutex::new(
            "enum Status { Ok, NotFound, InternalError }\n".to_string(),
        ));
        let mut c = ReplCompleter::new(buf);
        let suggestions = c.suggestions_for("Status.N", 8);
        assert_eq!(suggestions.len(), 1, "got: {suggestions:?}");
        assert_eq!(suggestions[0].value, "NotFound");
        assert_eq!(
            suggestions[0].description.as_deref(),
            Some("(Status) NotFound")
        );
        let suggestions = c.suggestions_for("Status.", 7);
        let values: Vec<&str> = suggestions.iter().map(|s| s.value.as_str()).collect();
        assert_eq!(values, vec!["Ok", "NotFound", "InternalError"]);
    }

    #[test]
    fn completer_suggests_native_enum_members_from_import() {
        let buf = Arc::new(Mutex::new(
            "import { HttpStatus } from \"tyrus:http\";\n".to_string(),
        ));
        let mut c = ReplCompleter::new(buf);
        let suggestions = c.suggestions_for("HttpStatus.N", 12);
        assert!(
            suggestions.iter().any(|s| s.value == "NotFound"),
            "expected native enum member `NotFound`, got: {suggestions:?}"
        );
    }

    #[test]
    fn completer_unknown_receiver_offers_no_members() {
        let mut c = make_completer();
        let suggestions = c.suggestions_for("unknownThing.", 13);
        assert!(suggestions.is_empty());
    }

    #[test]
    fn completer_suggests_buffer_symbols() {
        let buf = Arc::new(Mutex::new("const myVar: i32 = 42;\n".to_string()));
        let mut c = ReplCompleter::new(buf);
        let suggestions = c.suggestions_for("my", 2);
        assert!(
            suggestions.iter().any(|s| s.value == "myVar"),
            "expected `myVar` in symbol completions, got: {:?}",
            suggestions,
        );
    }

    #[test]
    fn completer_skips_internal_symbols() {
        let buf = Arc::new(Mutex::new(
            "const __tyrus_internal: i32 = 0;\nconst userVar: string = \"hi\";\n".to_string(),
        ));
        let mut c = ReplCompleter::new(buf);
        let suggestions = c.suggestions_for("__", 2);
        // __tyrus_ symbols should be filtered out
        assert!(
            !suggestions.iter().any(|s| s.value.starts_with("__tyrus")),
            "internal symbols should not appear in completions",
        );
    }

    #[test]
    fn completer_empty_buffer_returns_keywords() {
        let mut c = make_completer();
        let suggestions = c.suggestions_for("co", 2);
        assert!(!suggestions.is_empty(), "expected keyword completions");
        assert!(
            suggestions.iter().any(|s| s.value.starts_with("const")),
            "expected `const` keyword"
        );
    }

    #[test]
    fn completer_load_save_restore_have_path_completion() {
        let mut c = make_completer();
        let suggestions = c.suggestions_for(":load ", 6);
        assert!(
            !suggestions.is_empty(),
            "expected path completions for :load "
        );
    }

    #[test]
    fn completer_restore_offers_saved_session_names() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("alpha.tyr"), "let a = 1;").unwrap();
        fs::write(dir.path().join("beta.tyr"), "let b = 2;").unwrap();
        fs::write(dir.path().join("ignore.txt"), "not a session").unwrap();
        let suggestions = complete_saved_sessions("al", 3, dir.path());
        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].value, "alpha.tyr");
        assert_eq!(suggestions[0].span.start, 1);
        assert_eq!(suggestions[0].span.end, 3);
    }

    #[test]
    fn session_dest_requires_tyr_and_bare_name() {
        let dir = PathBuf::from("/home/user/.tyrus/repl");
        assert_eq!(
            session_dest(&dir, "session.tyr"),
            Ok(dir.join("session.tyr"))
        );
        assert!(session_dest(&dir, "session").is_err());
        assert!(session_dest(&dir, "session.txt").is_err());
        assert!(session_dest(&dir, "../session.tyr").is_err());
        assert!(session_dest(&dir, "/tmp/session.tyr").is_err());
    }

    #[test]
    fn session_file_appends_tyr_when_missing() {
        let dir = PathBuf::from("/home/user/.tyrus/repl");
        assert_eq!(session_file(&dir, "foo"), dir.join("foo.tyr"));
        assert_eq!(session_file(&dir, "foo.tyr"), dir.join("foo.tyr"));
        assert_eq!(session_file(&dir, "bar.txt"), dir.join("bar.txt.tyr"));
    }

    #[test]
    fn relative_time_covers_units() {
        let now = 1_000_000;
        assert_eq!(relative_time(now, now), "just now");
        assert_eq!(relative_time(now, now - 59), "just now");
        assert_eq!(relative_time(now, now - 120), "2m ago");
        assert_eq!(relative_time(now, now - 5_000), "1h ago");
        assert_eq!(relative_time(now, now - 100_000), "1d ago");
    }

    #[test]
    fn display_sessions_lists_tyr_files_newest_first() {
        let dir = TempDir::new().unwrap();
        let old = dir.path().join("old.tyr");
        let new = dir.path().join("new.tyr");
        fs::write(&old, "let a = 1;\n").unwrap();
        fs::write(&new, "let b = 2;\nlet c = 3;\n").unwrap();
        let times_old = fs::FileTimes::new().set_modified(UNIX_EPOCH + Duration::from_secs(1_000));
        let times_new = fs::FileTimes::new().set_modified(UNIX_EPOCH + Duration::from_secs(2_000));
        fs::File::open(&old).unwrap().set_times(times_old).unwrap();
        fs::File::open(&new).unwrap().set_times(times_new).unwrap();
        fs::write(dir.path().join("notes.txt"), "not a session").unwrap();

        let out = display_sessions(dir.path());
        assert!(out.starts_with("Saved sessions:\n"), "got: {out}");
        assert!(
            out.find("new.tyr").unwrap() < out.find("old.tyr").unwrap(),
            "newest session should come first: {out}"
        );
        assert!(
            out.contains("2 lines"),
            "line counts should be shown: {out}"
        );
        assert!(
            !out.contains("notes.txt"),
            "non-.tyr files should be ignored: {out}"
        );
    }
    #[test]
    fn display_sessions_empty_has_guidance() {
        let dir = TempDir::new().unwrap();
        let expected = "No saved sessions yet. Use :save <name.tyr> to save the session buffer.";
        assert_eq!(display_sessions(dir.path()), expected);
        assert_eq!(display_sessions(&dir.path().join("missing")), expected);
    }

    #[test]
    fn help_aligns_descriptions_to_longest_command() {
        let lines = help_lines();
        let columns: Vec<usize> = lines
            .iter()
            .map(|line| line.find("  ").unwrap_or(line.len()) + 2)
            .collect();
        // Every description starts at the same column...
        assert!(columns.iter().all(|c| *c == columns[0]), "{lines:?}");
        // ...set by the longest command, `:restore <name|file>`.
        assert!(lines
            .iter()
            .any(|l| l.trim_start().starts_with(":restore <name|file>")));
    }

    #[test]
    fn delete_removes_saved_session_file() {
        // A `Session` evaluates through the shared JIT engine, which is not
        // thread-safe: take the same lock every other test that runs code takes.
        let _guard = crate::compile::acquire_jit_lock();
        let mut session = Session::new();
        let dir = TempDir::new().unwrap();
        session.sessions_dir = dir.path().to_path_buf();
        fs::write(dir.path().join("session.tyr"), "let a = 1;").unwrap();
        session.delete("session.tyr");
        assert!(!dir.path().join("session.tyr").exists());
        // Deleting a missing session reports the error and does not panic.
        session.delete("session.tyr");
        // A bare name resolves with the `.tyr` extension appended.
        fs::write(dir.path().join("other.tyr"), "let b = 2;").unwrap();
        session.delete("other");
        assert!(!dir.path().join("other.tyr").exists());
    }

    #[test]
    fn restore_without_merge_resets_before_loading() {
        let _guard = crate::compile::acquire_jit_lock();
        let mut session = Session::new();
        let dir = TempDir::new().unwrap();
        session.sessions_dir = dir.path().to_path_buf();
        session.eval("let x: i32 = 10;").unwrap();
        session.save("state1.tyr");
        session.eval("let y: i32 = 20;").unwrap();

        session.restore("state1", false);

        // `y` was declared after the save, so the implicit reset dropped it;
        // only the restored `x` survives.
        assert!(session.buffer.contains("let x: i32 = 10;"));
        assert!(!session.buffer.contains("let y: i32 = 20;"));
    }

    #[test]
    fn restore_merge_rejects_conflicting_names_without_changing_the_session() {
        let _guard = crate::compile::acquire_jit_lock();
        let mut session = Session::new();
        let dir = TempDir::new().unwrap();
        session.sessions_dir = dir.path().to_path_buf();
        session.eval("let x: i32 = 10;").unwrap();
        session.save("state1.tyr");
        session.eval("let y: i32 = 20;").unwrap();
        let buffer_before = session.buffer.clone();

        session.restore("state1", true);

        // `x` is defined both in the saved session and the current buffer:
        // the merge is rejected and the session is left untouched.
        assert_eq!(session.buffer, buffer_before);
    }

    #[test]
    fn restore_merge_loads_without_conflict() {
        let _guard = crate::compile::acquire_jit_lock();
        let mut session = Session::new();
        let dir = TempDir::new().unwrap();
        session.sessions_dir = dir.path().to_path_buf();
        session.eval("let a: i32 = 1;").unwrap();
        session.save("session_a.tyr");
        session.reset();
        session.eval("let b: i32 = 2;").unwrap();

        session.restore("session_a", true);

        assert!(session.buffer.contains("let a: i32 = 1;"));
        assert!(session.buffer.contains("let b: i32 = 2;"));
    }

    #[test]
    fn load_file_replays_each_statement_as_a_separate_unit() {
        let _guard = crate::compile::acquire_jit_lock();
        let mut session = Session::new();
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("file.tyr");
        fs::write(
            &path,
            "const message: string = \"Hello World\";\nconsole.log(message);\n",
        )
        .unwrap();

        session.load_file(path.to_str().unwrap());

        assert!(session
            .buffer
            .contains("const message: string = \"Hello World\";"));
        assert!(session.buffer.contains("console.log(message);"));
        // Each statement replays as its own unit, matching `:restore`, rather
        // than the whole file being pushed as a single incremental step.
        assert_eq!(session.units.len(), 2);
    }

    #[test]
    fn load_file_rolls_back_on_invalid_code() {
        let _guard = crate::compile::acquire_jit_lock();
        let mut session = Session::new();
        session.eval("let x: i32 = 1;").unwrap();
        let buffer_before = session.buffer.clone();

        let dir = TempDir::new().unwrap();
        let path = dir.path().join("broken.tyr");
        fs::write(&path, "let z: i32 = \n").unwrap();

        session.load_file(path.to_str().unwrap());

        assert_eq!(session.buffer, buffer_before);
    }

    fn highlight_line(line: &str) -> StyledText {
        TyrusHighlighter.highlight(line, line.len())
    }

    fn style_of(styled: &StyledText, text: &str) -> Style {
        styled
            .buffer
            .iter()
            .find(|(_, segment)| segment == text)
            .unwrap_or_else(|| panic!("no highlighted segment `{text}` in {:?}", styled.buffer))
            .0
    }

    fn fg_color(styled: &StyledText, text: &str) -> Option<Color> {
        style_of(styled, text).foreground
    }

    #[test]
    fn highlighter_colors_keywords() {
        // Control keywords render pink/red, matching the editor's `keyword.control`.
        let styled = highlight_line("catch (error: unknown) {");
        assert_eq!(fg_color(&styled, "catch"), Some(CONTROL_KEYWORD_COLOR));
        // Storage/declaration keywords and primitives render cyan, matching
        // the editor's `storage.type`.
        assert_eq!(fg_color(&styled, "unknown"), Some(KEYWORD_COLOR));
        assert_eq!(
            fg_color(&highlight_line("try { } finally { }"), "finally"),
            Some(CONTROL_KEYWORD_COLOR)
        );
        assert_eq!(
            fg_color(&highlight_line("for (const x of xs)"), "of"),
            Some(CONTROL_KEYWORD_COLOR)
        );
        assert_eq!(
            fg_color(&highlight_line("const x = 1;"), "const"),
            Some(KEYWORD_COLOR)
        );
        assert_eq!(
            fg_color(&highlight_line("import { x } from \"mod\";"), "from"),
            Some(CONTROL_KEYWORD_COLOR)
        );
        // `when` lexes as an identifier but is a match-arm control keyword.
        assert_eq!(
            fg_color(&highlight_line("match (v) { when 1 => ok, }"), "when"),
            Some(CONTROL_KEYWORD_COLOR)
        );
        // `:` is `keyword.control.type.annotation`/the generic operator rule
        // in the grammar, so it renders pink, not as plain punctuation.
        assert_eq!(fg_color(&styled, ":"), Some(CONTROL_KEYWORD_COLOR));
    }

    #[test]
    fn highlighter_colors_keyword_family_edge_cases() {
        // `=>` is `storage.type.function.arrow` in the grammar (cyan, like
        // other `storage.type.*`), not an operator.
        assert_eq!(
            fg_color(&highlight_line("const f = () => 1;"), "=>"),
            Some(KEYWORD_COLOR)
        );
        // `typeof`/`at`/`await`/`extends`/`readonly` fall back to the
        // grammar's generic `keyword`/`storage.modifier` rule (pink), unlike
        // `const`/`let`/`interface`/`enum`/`type` which get the more
        // specific (cyan) `storage.type` rule.
        assert_eq!(
            fg_color(&highlight_line("const t = typeof x;"), "typeof"),
            Some(CONTROL_KEYWORD_COLOR)
        );
        assert_eq!(
            fg_color(&highlight_line("@decorator at x"), "at"),
            Some(CONTROL_KEYWORD_COLOR)
        );
        assert_eq!(
            fg_color(&highlight_line("const v = await p;"), "await"),
            Some(CONTROL_KEYWORD_COLOR)
        );
        assert_eq!(
            fg_color(&highlight_line("interface A extends B {}"), "extends"),
            Some(CONTROL_KEYWORD_COLOR)
        );
        assert_eq!(
            fg_color(
                &highlight_line("interface A { readonly x: i32 }"),
                "readonly"
            ),
            Some(CONTROL_KEYWORD_COLOR)
        );
        // `None` has no dedicated grammar rule, so it renders as a plain
        // identifier, unlike `true`/`false`/`null`.
        assert_eq!(
            fg_color(&highlight_line("const n = None;"), "None"),
            Some(IDENTIFIER_COLOR)
        );
    }

    #[test]
    fn highlighter_colors_primitive_types() {
        let styled = highlight_line("const x: i32 = 1;");
        assert_eq!(fg_color(&styled, "i32"), Some(KEYWORD_COLOR));
    }

    #[test]
    fn highlighter_colors_strings_templates_and_regex() {
        assert_eq!(
            fg_color(&highlight_line(r#"const s = "hi";"#), r#""hi""#),
            Some(STRING_COLOR)
        );
        assert_eq!(
            fg_color(&highlight_line("const c = 'x';"), "'x'"),
            Some(STRING_COLOR)
        );
        // Template interpolation markers render in the interpolation color,
        // the interpolated expression is highlighted as real code, and the
        // surrounding text stays a string.
        let styled = highlight_line("const t = `hi ${name}`;");
        assert_eq!(fg_color(&styled, "`hi "), Some(STRING_COLOR));
        assert_eq!(fg_color(&styled, "${"), Some(INTERPOLATION_COLOR));
        assert_eq!(fg_color(&styled, "name"), Some(IDENTIFIER_COLOR));
        assert_eq!(fg_color(&styled, "}"), Some(INTERPOLATION_COLOR));
        assert_eq!(fg_color(&styled, "`"), Some(STRING_COLOR));
        assert_eq!(
            fg_color(&highlight_line("const r = /ab+c/;"), "/ab+c/"),
            Some(REGEX_COLOR)
        );
        // A comment marker inside a string is not a comment.
        let styled = highlight_line(r#"console.log("// not a comment");"#);
        assert_eq!(
            fg_color(&styled, r#""// not a comment""#),
            Some(STRING_COLOR)
        );
        assert!(styled
            .buffer
            .iter()
            .all(|(_, segment)| segment != "// not a comment"));
    }

    #[test]
    fn highlighter_colors_template_interpolation() {
        // `${`/`}` are `punctuation.section.embedded.begin/end` in the
        // grammar, so both markers use the same interpolation color, not
        // just the opening one.
        let styled = highlight_line(r#"console.log(`PI = ${y}`);"#);
        assert_eq!(fg_color(&styled, "${"), Some(INTERPOLATION_COLOR));
        assert_eq!(fg_color(&styled, "}"), Some(INTERPOLATION_COLOR));
        assert_eq!(fg_color(&styled, "y"), Some(IDENTIFIER_COLOR));

        // The interpolated expression is real code: calls, numbers, strings
        // and nested braces inside it all get their normal colors, not the
        // surrounding string color.
        let styled = highlight_line(r#"`${add(1, "x")}`"#);
        assert_eq!(fg_color(&styled, "add"), Some(FUNCTION_COLOR));
        assert_eq!(fg_color(&styled, "1"), Some(NUMBER_COLOR));
        assert_eq!(fg_color(&styled, r#""x""#), Some(STRING_COLOR));

        // A `}` that closes a nested object literal inside the interpolation
        // does not end the interpolation early (it cycles the normal bracket
        // colors, like any other brace in code); only the matching outer `}`
        // ends it, rendering as the interpolation color.
        let styled = highlight_line(r#"`${f({ a: 1 })}`"#);
        let close_brace_colors: Vec<Color> = styled
            .buffer
            .iter()
            .filter(|(_, segment)| segment == "}")
            .filter_map(|(style, _)| style.foreground)
            .collect();
        assert_eq!(
            close_brace_colors,
            vec![BRACKET_COLORS[1], INTERPOLATION_COLOR]
        );

        // An escaped `\${` is not an interpolation marker.
        let styled = highlight_line(r#"`price: \${amount}`"#);
        assert!(styled.buffer.iter().all(|(_, segment)| segment != "${"));
    }

    #[test]
    fn highlighter_colors_numbers_and_literals() {
        assert_eq!(
            fg_color(&highlight_line("const n = 42;"), "42"),
            Some(NUMBER_COLOR)
        );
        assert_eq!(
            fg_color(&highlight_line("const f = 3.14;"), "3.14"),
            Some(NUMBER_COLOR)
        );
        assert_eq!(
            fg_color(&highlight_line("const h = 0xFF;"), "0xFF"),
            Some(NUMBER_COLOR)
        );
        // `true`/`false`/`null` are `constant.numeric.boolean`/`.null` in the
        // grammar, so they render like numbers, not like keywords.
        let styled = highlight_line("const ok = true;");
        assert_eq!(fg_color(&styled, "true"), Some(NUMBER_COLOR));
        assert_eq!(
            fg_color(&highlight_line("const missing = null;"), "null"),
            Some(NUMBER_COLOR)
        );
    }

    #[test]
    fn highlighter_colors_typed_numeric_suffix() {
        // The type suffix of a typed numeric literal is a separate
        // `storage.type` capture in the grammar (cyan), distinct from the
        // digits (`constant.numeric.*`, purple).
        let styled = highlight_line("const x = 5u32;");
        assert_eq!(fg_color(&styled, "5"), Some(NUMBER_COLOR));
        assert_eq!(fg_color(&styled, "u32"), Some(KEYWORD_COLOR));

        let styled = highlight_line("const x = 5i64;");
        assert_eq!(fg_color(&styled, "5"), Some(NUMBER_COLOR));
        assert_eq!(fg_color(&styled, "i64"), Some(KEYWORD_COLOR));

        let styled = highlight_line("const x = 3.14f64;");
        assert_eq!(fg_color(&styled, "3.14"), Some(NUMBER_COLOR));
        assert_eq!(fg_color(&styled, "f64"), Some(KEYWORD_COLOR));

        let styled = highlight_line("const x = 9usize;");
        assert_eq!(fg_color(&styled, "9"), Some(NUMBER_COLOR));
        assert_eq!(fg_color(&styled, "usize"), Some(KEYWORD_COLOR));

        let styled = highlight_line("const x = 2d;");
        assert_eq!(fg_color(&styled, "2"), Some(NUMBER_COLOR));
        assert_eq!(fg_color(&styled, "d"), Some(KEYWORD_COLOR));

        // A hex literal's `f`/`d`-looking digits must not be mistaken for a
        // type suffix: the whole thing is `constant.numeric`.
        let styled = highlight_line("const x = 0xdeadu32;");
        assert_eq!(fg_color(&styled, "0xdead"), Some(NUMBER_COLOR));
        assert_eq!(fg_color(&styled, "u32"), Some(KEYWORD_COLOR));
    }

    #[test]
    fn highlighter_colors_comments() {
        let styled = highlight_line("const x = 1; // note");
        assert_eq!(fg_color(&styled, "// note"), Some(COMMENT_COLOR));
        let styled = highlight_line("/* doc */ const x = 1;");
        assert_eq!(fg_color(&styled, "/* doc */"), Some(COMMENT_COLOR));
        let styled = highlight_line("const x = 1; /* a */ // b");
        assert_eq!(fg_color(&styled, "/* a */"), Some(COMMENT_COLOR));
        assert_eq!(fg_color(&styled, "// b"), Some(COMMENT_COLOR));
    }

    #[test]
    fn highlighter_colors_functions_and_operators() {
        let styled = highlight_line("const y = add(1, 2) + 3;");
        assert_eq!(fg_color(&styled, "add"), Some(FUNCTION_COLOR));
        assert_eq!(fg_color(&styled, "+"), Some(OPERATOR_COLOR));
        let styled = highlight_line("console.log(x);");
        assert_eq!(fg_color(&styled, "log"), Some(FUNCTION_COLOR));
        assert_eq!(fg_color(&styled, "console"), Some(IDENTIFIER_COLOR));
    }

    #[test]
    fn highlighter_colors_identifiers() {
        let styled = highlight_line("let name = 1;");
        assert_eq!(fg_color(&styled, "let"), Some(KEYWORD_COLOR));
        assert_eq!(fg_color(&styled, "name"), Some(IDENTIFIER_COLOR));
        assert_eq!(fg_color(&styled, "="), Some(OPERATOR_COLOR));
    }

    #[test]
    fn highlighter_colors_brackets_and_interpolation() {
        // Brackets cycle through VS Code's bracket-pair-colorization palette
        // by nesting depth.
        let styled = highlight_line("f(x[y]) { }");
        assert_eq!(fg_color(&styled, "("), Some(BRACKET_COLORS[0]));
        assert_eq!(fg_color(&styled, "["), Some(BRACKET_COLORS[1]));
        assert_eq!(fg_color(&styled, "]"), Some(BRACKET_COLORS[1]));
        assert_eq!(fg_color(&styled, ")"), Some(BRACKET_COLORS[0]));
        assert_eq!(fg_color(&styled, "{"), Some(BRACKET_COLORS[0]));
        assert_eq!(fg_color(&styled, "}"), Some(BRACKET_COLORS[0]));
        // Nested brackets cycle to the next color in the palette.
        let styled = highlight_line("a((b))");
        let lparen_colors: Vec<Color> = styled
            .buffer
            .iter()
            .filter(|(_, segment)| segment == "(")
            .filter_map(|(style, _)| style.foreground)
            .collect();
        assert_eq!(lparen_colors, vec![BRACKET_COLORS[0], BRACKET_COLORS[1]]);
    }

    #[test]
    fn highlighter_colors_commands() {
        let styled = highlight_line(":load foo.tyr");
        assert_eq!(fg_color(&styled, ":load"), Some(Color::Cyan));
        assert!(style_of(&styled, ":load").is_bold);
    }

    #[test]
    fn highlighter_colors_reserved_future_keywords() {
        let styled = highlight_line("const class = 1;");
        assert_eq!(fg_color(&styled, "class"), Some(CONTROL_KEYWORD_COLOR));
        // Reserved words used as members render as plain identifiers
        // (mirroring the TextMate grammar's `(?<!\.)` skip), even when the
        // member is a function call.
        let styled = highlight_line("settings.delete");
        assert_eq!(fg_color(&styled, "delete"), Some(IDENTIFIER_COLOR));
    }

    #[test]
    fn highlighter_fallback_colors_unterminated_string() {
        let styled = highlight_line(r#"const s = "abc"#);
        assert_eq!(fg_color(&styled, r#""abc"#), Some(STRING_COLOR));
        assert_eq!(fg_color(&styled, "const"), Some(KEYWORD_COLOR));
    }

    #[test]
    fn highlighter_fallback_colors_brackets_and_interpolation() {
        // Unterminated templates still split `${` markers in the
        // interpolation color and highlight the (incomplete) expression as
        // code, even with no closing `}` yet.
        let styled = highlight_line(r#"const t = `hi ${na"#);
        assert_eq!(fg_color(&styled, "`hi "), Some(STRING_COLOR));
        assert_eq!(fg_color(&styled, "${"), Some(INTERPOLATION_COLOR));
        assert_eq!(fg_color(&styled, "na"), Some(IDENTIFIER_COLOR));
        // Brackets still cycle colors while typing an unterminated string
        // (which forces the fallback scanner).
        let styled = highlight_line(r#"f((x); "oops"#);
        let lparen_colors: Vec<Color> = styled
            .buffer
            .iter()
            .filter(|(_, segment)| segment == "(")
            .filter_map(|(style, _)| style.foreground)
            .collect();
        assert_eq!(lparen_colors, vec![BRACKET_COLORS[0], BRACKET_COLORS[1]]);
        assert_eq!(fg_color(&styled, r#""oops"#), Some(STRING_COLOR));
    }

    #[test]
    fn input_status_ready_for_complete_input() {
        assert!(matches!(input_status("let x = 1;"), InputStatus::Ready));
        assert!(matches!(
            input_status("console.log(numbers[1]);"),
            InputStatus::Ready
        ));
        // Closing delimiters inside string literals do not confuse the parser.
        assert!(matches!(
            input_status(r#"console.log(")");"#),
            InputStatus::Ready
        ));
        assert!(matches!(
            input_status("function add(a: i32, b: i32): i32 { return a + b; }"),
            InputStatus::Ready
        ));
    }

    #[test]
    fn input_status_incomplete_for_unclosed_constructs() {
        assert!(matches!(
            input_status("console.log(numbers[1]"),
            InputStatus::Incomplete
        ));
        assert!(matches!(
            input_status("function add(a: i32, b: i32): i32 {"),
            InputStatus::Incomplete
        ));
        assert!(matches!(
            input_status("let s = \"abc"),
            InputStatus::Incomplete
        ));
    }

    #[test]
    fn input_status_errors_on_stray_tokens() {
        // The `;` arrives before the input runs out, so the parser trips on a
        // token rather than on the end, `Error`, not `Incomplete`. Reaching
        // `Error` at all is the assertion now: the classification moved into
        // `ParseError::at_end_of_input`, so there is no message to re-inspect.
        match input_status("console.log(numbers[1];") {
            InputStatus::Error(_) => {}
            other => panic!("expected Error, got {other:?}"),
        }
        assert!(matches!(input_status(")"), InputStatus::Error(_)));
        assert!(matches!(
            input_status("console.log(;"),
            InputStatus::Error(_)
        ));
    }

    /// REPL incremental semantics regression: every evaluation must print only
    /// its own output (the old REPL re-ran the whole buffer, so a later
    /// `console.log` reprinted everything typed before it), declarations must
    /// persist across evaluations, and a failed evaluation must not corrupt
    /// the session.
    #[test]
    fn repl_incremental_eval_semantics() {
        let _guard = crate::compile::acquire_jit_lock();
        let mut session = ReplJitSession::new().unwrap();
        let dir = tempfile::TempDir::new().unwrap();
        let mut units: Vec<String> = Vec::new();

        fn run_step(
            session: &mut ReplJitSession,
            dir: &tempfile::TempDir,
            units: &mut Vec<String>,
            code: &str,
        ) -> Result<String, String> {
            units.push(code.to_string());
            let transform = repl_transform::transform_units(units, test_type_resolver(units));
            let src = dir.path().join("src");
            fs::create_dir_all(&src).unwrap();
            let entry = src.join("main.tyr");
            fs::write(&entry, &transform.source).unwrap();
            let program =
                module_loader::load_program(&entry, None).map_err(|e| format!("error: {e}"))?;
            if transform.last_has_step {
                let step_symbol = repl_transform::step_symbol(units.len());
                session.add_and_run(&program, "__repl__", &step_symbol)
            } else {
                // A declaration-only unit contributes no output, matching
                // `Session::compile_incremental`.
                session.add_module(&program, "__repl__")?;
                Ok(String::new())
            }
        }

        // Each evaluation prints exactly its own output.
        assert_eq!(
            run_step(&mut session, &dir, &mut units, "console.log(1);")
                .unwrap()
                .trim(),
            "1"
        );
        assert_eq!(
            run_step(&mut session, &dir, &mut units, "console.log(2);")
                .unwrap()
                .trim(),
            "2"
        );
        assert_eq!(
            run_step(&mut session, &dir, &mut units, "console.log(3);")
                .unwrap()
                .trim(),
            "3"
        );

        // Declarations persist across evaluations.
        assert_eq!(
            run_step(
                &mut session,
                &dir,
                &mut units,
                "const add = (a: i32, b: i32): i32 => a + b;"
            )
            .unwrap()
            .trim(),
            ""
        );
        assert_eq!(
            run_step(&mut session, &dir, &mut units, "console.log(add(1, 2));")
                .unwrap()
                .trim(),
            "3"
        );

        // A `let` binding is mutable across evaluations.
        run_step(&mut session, &dir, &mut units, "let x: i32 = 5;").unwrap();
        run_step(&mut session, &dir, &mut units, "x = x + 10;").unwrap();
        assert_eq!(
            run_step(&mut session, &dir, &mut units, "console.log(x);")
                .unwrap()
                .trim(),
            "15"
        );

        // A failed evaluation rolls back; the session keeps working.
        let err = run_step(&mut session, &dir, &mut units, "let bad: i32 = ;");
        assert!(err.is_err(), "broken input should be rejected");
        units.pop();
        assert_eq!(
            run_step(&mut session, &dir, &mut units, "console.log(9);")
                .unwrap()
                .trim(),
            "9"
        );
    }

    /// `:type` regression: an expression that references symbols declared in
    /// the session must resolve in the context of the session buffer, not in
    /// isolation.
    #[test]
    fn cmd_type_resolves_session_symbols() {
        let _guard = crate::compile::acquire_jit_lock();
        let mut session = Session::new();
        session.eval("let x: i32 = 5;").unwrap();
        session
            .eval("const add = (a: i32, b: i32): i32 => a + b;")
            .unwrap();

        assert_eq!(session.cmd_type("42").unwrap(), "i32");
        assert_eq!(session.cmd_type("x").unwrap(), "i32");
        assert_eq!(session.cmd_type("x + 10").unwrap(), "i32");
        assert_eq!(session.cmd_type("add(1, 2)").unwrap(), "i32");

        // An unresolved reference reports an error scoped to the expression,
        // not diagnostics from the session buffer.
        let err = session.cmd_type("missing").unwrap_err();
        assert!(
            err.contains("missing"),
            "error should mention the unresolved symbol, got: {err}"
        );
    }

    /// A contained array declared on one REPL line and read on the next.
    ///
    /// The escape analysis promotes an array literal to a stack slot when
    /// nothing in the body it can see carries the array out of scope. A REPL
    /// line is its own compilation unit, so "the body it can see" is one line,
    /// and the binding has to outlive that line. If the promotion applies here,
    /// the second line reads a frame that is already gone: a use-after-return
    /// that no leak check can catch, because stack memory does not leak.
    #[test]
    fn repl_array_declared_on_one_line_survives_the_next() {
        let _guard = crate::compile::acquire_jit_lock();
        let mut session = ReplJitSession::new().unwrap();
        let dir = tempfile::TempDir::new().unwrap();
        let mut units: Vec<String> = Vec::new();

        fn run_step(
            session: &mut ReplJitSession,
            dir: &tempfile::TempDir,
            units: &mut Vec<String>,
            code: &str,
        ) -> Result<String, String> {
            units.push(code.to_string());
            let transform = repl_transform::transform_units(units, test_type_resolver(units));
            let src = dir.path().join("src");
            fs::create_dir_all(&src).unwrap();
            let entry = src.join("main.tyr");
            fs::write(&entry, &transform.source).unwrap();
            let program =
                module_loader::load_program(&entry, None).map_err(|e| format!("error: {e}"))?;
            if transform.last_has_step {
                // The JIT resolves the *mangled* symbol: a step is an ordinary
                // top-level declaration of the entry file and goes through the
                // same mangling as any other one.
                let step_symbol = repl_transform::step_symbol(units.len());
                session.add_and_run(&program, "__repl__", &step_symbol)
            } else {
                session.add_module(&program, "__repl__")?;
                Ok(String::new())
            }
        }

        assert_eq!(
            run_step(
                &mut session,
                &dir,
                &mut units,
                r#"const numbers: i32[] = [11, 22, 33];"#
            )
            .unwrap(),
            ""
        );
        assert_eq!(
            run_step(
                &mut session,
                &dir,
                &mut units,
                r#"console.log(numbers[0]);"#
            )
            .unwrap(),
            "11\n"
        );
        assert_eq!(
            run_step(
                &mut session,
                &dir,
                &mut units,
                r#"console.log(numbers[0] + numbers[1] + numbers[2]);"#
            )
            .unwrap(),
            "66\n"
        );
    }

    #[test]
    fn repl_template_string_globals_survive_steps() {
        let _guard = crate::compile::acquire_jit_lock();
        let mut session = ReplJitSession::new().unwrap();
        let dir = tempfile::TempDir::new().unwrap();
        let mut units: Vec<String> = Vec::new();

        fn run_step(
            session: &mut ReplJitSession,
            dir: &tempfile::TempDir,
            units: &mut Vec<String>,
            code: &str,
        ) -> Result<String, String> {
            units.push(code.to_string());
            let transform = repl_transform::transform_units(units, test_type_resolver(units));
            let src = dir.path().join("src");
            fs::create_dir_all(&src).unwrap();
            let entry = src.join("main.tyr");
            fs::write(&entry, &transform.source).unwrap();
            let program =
                module_loader::load_program(&entry, None).map_err(|e| format!("error: {e}"))?;
            if transform.last_has_step {
                let step_symbol = repl_transform::step_symbol(units.len());
                session.add_and_run(&program, "__repl__", &step_symbol)
            } else {
                session.add_module(&program, "__repl__")?;
                Ok(String::new())
            }
        }

        assert_eq!(
            run_step(&mut session, &dir, &mut units, r#"let name = "Thomas";"#).unwrap(),
            ""
        );
        assert_eq!(
            run_step(
                &mut session,
                &dir,
                &mut units,
                r#"let surname = "Anderson";"#
            )
            .unwrap(),
            ""
        );
        assert_eq!(
            run_step(
                &mut session,
                &dir,
                &mut units,
                r#"let completeName = `${name} ${surname}`;"#
            )
            .unwrap(),
            ""
        );
        assert_eq!(
            run_step(&mut session, &dir, &mut units, r#"console.log(name);"#).unwrap(),
            "Thomas\n"
        );
        assert_eq!(
            run_step(
                &mut session,
                &dir,
                &mut units,
                r#"console.log(completeName);"#
            )
            .unwrap(),
            "Thomas Anderson\n"
        );
    }

    /// Phantom-move regression: `let newName = name;` must not report
    /// `E0382 use of moved value: name`. The transform declares module-scope
    /// globals bare and runs the initializer only in the step, so `name` is
    /// moved exactly once there, like in a file, and a genuine post-move use
    /// still errors, keeping the move semantics of a .tyr file.
    #[test]
    fn repl_declaration_referencing_global_is_not_a_phantom_move() {
        let _guard = crate::compile::acquire_jit_lock();
        let mut session = ReplJitSession::new().unwrap();
        let dir = tempfile::TempDir::new().unwrap();
        let mut units: Vec<String> = Vec::new();

        fn run_step(
            session: &mut ReplJitSession,
            dir: &tempfile::TempDir,
            units: &mut Vec<String>,
            code: &str,
        ) -> Result<String, String> {
            units.push(code.to_string());
            let transform = repl_transform::transform_units(units, test_type_resolver(units));
            let src = dir.path().join("src");
            fs::create_dir_all(&src).unwrap();
            let entry = src.join("main.tyr");
            fs::write(&entry, &transform.source).unwrap();
            let program =
                module_loader::load_program(&entry, None).map_err(|e| format!("error: {e}"))?;
            if transform.last_has_step {
                let step_symbol = repl_transform::step_symbol(units.len());
                session.add_and_run(&program, "__repl__", &step_symbol)
            } else {
                session.add_module(&program, "__repl__")?;
                Ok(String::new())
            }
        }

        run_step(&mut session, &dir, &mut units, r#"let name = "Thomas";"#).unwrap();
        run_step(
            &mut session,
            &dir,
            &mut units,
            r#"let surname = "Anderson";"#,
        )
        .unwrap();
        run_step(
            &mut session,
            &dir,
            &mut units,
            r#"let completeName = `${name} ${surname}`;"#,
        )
        .unwrap();
        assert_eq!(
            run_step(&mut session, &dir, &mut units, r#"console.log(name);"#).unwrap(),
            "Thomas\n"
        );
        assert_eq!(
            run_step(&mut session, &dir, &mut units, r#"console.log(surname);"#).unwrap(),
            "Anderson\n"
        );
        assert_eq!(
            run_step(
                &mut session,
                &dir,
                &mut units,
                r#"console.log(completeName);"#
            )
            .unwrap(),
            "Thomas Anderson\n"
        );

        // The regression itself: declaring from a module global used to
        // report a phantom E0382 because the module-scope declaration and the
        // step both read `name`.
        run_step(&mut session, &dir, &mut units, r#"let newName = name;"#).unwrap();
        assert_eq!(
            run_step(&mut session, &dir, &mut units, r#"console.log(newName);"#).unwrap(),
            "Thomas\n"
        );

        // The move is real, exactly like in a file: using `name` after moving
        // it into `newName` errors, and the failed evaluation does not corrupt
        // the session.
        let err = run_step(&mut session, &dir, &mut units, r#"console.log(name);"#).unwrap_err();
        assert!(
            err.contains("E0382"),
            "a genuine post-move use must still report E0382, got: {err}"
        );
        units.pop();
        assert_eq!(
            run_step(&mut session, &dir, &mut units, r#"console.log(newName);"#).unwrap(),
            "Thomas\n"
        );
    }

    /// The same scenario through `Session::eval`, which resolves declaration
    /// types with `cmd_type` (in the session buffer context) instead of the
    /// test's analysis lookup.
    #[test]
    fn repl_session_declaration_from_global_compiles() {
        let _guard = crate::compile::acquire_jit_lock();
        let mut session = Session::new();
        session.eval(r#"let name = "Thomas";"#).unwrap();
        session.eval(r#"let surname = "Anderson";"#).unwrap();
        session
            .eval(r#"let completeName = `${name} ${surname}`;"#)
            .unwrap();
        session.eval(r#"console.log(name);"#).unwrap();
        session.eval(r#"console.log(completeName);"#).unwrap();
        session.eval(r#"let newName = name;"#).unwrap();
        session.eval(r#"console.log(newName);"#).unwrap();
    }

    /// REPL memory leak regression: exercise Session methods (eval, load_file,
    /// reset, save, restore) 200 times under valgrind, including an owned
    /// (heap-allocated) `string` module-scope declaration, use, and
    /// reassignment through the real incremental JIT path, not just `i32`,
    /// a `Copy` type that never exercises string ownership. Run via:
    ///   cargo test --bin tyrus --no-run -- -- repl_leak_loop
    ///   valgrind --leak-check=summary <test-binary> repl_leak_loop --nocapture
    #[test]
    fn repl_leak_loop() {
        // Share the JIT lock: the JIT execution engine is not thread-safe and
        // cannot run concurrently with the JIT tests in compile::tests.
        let _guard = crate::compile::acquire_jit_lock();

        let load_dir = TempDir::new().unwrap();
        let load_path = load_dir.path().join("test.tyr");
        fs::write(
            &load_path,
            "const loaded: i32 = 99;\nconst loadedName: string = \"loaded\";\n",
        )
        .unwrap();
        let load_str = load_path.to_str().unwrap().to_string();

        let save_dir = TempDir::new().unwrap();
        let sessions_dir = save_dir.path().join("sessions");

        for i in 0..200 {
            let mut session = Session::new();
            session.sessions_dir = sessions_dir.clone();

            // eval: statement
            session
                .eval("let x: i32 = 10;")
                .unwrap_or_else(|e| panic!("iteration {i}: eval statement failed: {e}"));

            // eval: bare expression statement
            session
                .eval("x")
                .unwrap_or_else(|e| panic!("iteration {i}: eval expression failed: {e}"));

            // eval: owned (heap-allocated) module-scope declaration, through
            // the same repl_transform rewrite (`let name: string;` at module
            // scope, assigned only in its step) and persistent JIT session
            // as an `i32`, which never exercises string ownership at all.
            session
                .eval(r#"let name: string = "hello world";"#)
                .unwrap_or_else(|e| panic!("iteration {i}: eval string decl failed: {e}"));
            session
                .eval("console.log(name);")
                .unwrap_or_else(|e| panic!("iteration {i}: eval string use failed: {e}"));

            // eval: reassignment of an owned module-scope global, the
            // previous value must be dropped by each step that reassigns it.
            session
                .eval(r#"let mutableName: string = "first";"#)
                .unwrap_or_else(|e| panic!("iteration {i}: eval mutable decl failed: {e}"));
            session
                .eval(r#"mutableName = "second";"#)
                .unwrap_or_else(|e| panic!("iteration {i}: eval reassign failed: {e}"));

            // Error recovery: invalid code is rejected, buffer reverted
            let _ = session.eval("let z: i32 = ");

            // load_file: reads a .tyr file and appends to buffer
            session.load_file(&load_str);

            // save + restore: persist and reload session buffer
            session.save("session.tyr");
            session.restore("session.tyr", false);

            // reset: clears buffer, creates new TempDir
            session.reset();
        }
    }
}

/// The FIGlet "Tyrus REPL" banner rendered with the `slant` font, falling back
/// to the plain text when the font cannot render.
fn banner_text() -> String {
    figlet_rs::FIGlet::slant()
        .ok()
        .and_then(|font| font.convert("Tyrus REPL").map(|figure| figure.to_string()))
        .unwrap_or_else(|| "Tyrus REPL".to_string())
}

/// Prints the startup banner colored cyan, matching the documented `figlet` +
/// `styleText` appearance.
fn print_banner() {
    eprintln!("{}", Style::new().fg(Color::Cyan).paint(banner_text()));
}

/// A `(open, close)` delimiter pair that the REPL auto-closes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Delimiter {
    open: char,
    close: char,
}

impl Delimiter {
    fn open(self) -> char {
        self.open
    }

    fn close(self) -> char {
        self.close
    }

    fn is_quote(self) -> bool {
        matches!(
            self,
            Delimiter::PUNCT | Delimiter::SINGLE_QUOTE | Delimiter::BACKTICK
        )
    }

    /// Whether the opener and the closer are the same character (quotes and
    /// backticks). For these the same key both opens and closes the pair, so
    /// opener/closer classification must consider the pending pair, not just
    /// the character.
    fn is_symmetric(self) -> bool {
        self.open == self.close
    }
}

impl Delimiter {
    const PAREN: Delimiter = Delimiter {
        open: '(',
        close: ')',
    };
    const BRACKET: Delimiter = Delimiter {
        open: '[',
        close: ']',
    };
    const BRACE: Delimiter = Delimiter {
        open: '{',
        close: '}',
    };
    const PUNCT: Delimiter = Delimiter {
        open: '"',
        close: '"',
    };
    const SINGLE_QUOTE: Delimiter = Delimiter {
        open: '\'',
        close: '\'',
    };
    const BACKTICK: Delimiter = Delimiter {
        open: '`',
        close: '`',
    };
}

/// Returns the auto-close pair a printable character belongs to, matching both
/// the opener and the closer of each pair.
fn delimiter_of(c: char) -> Option<Delimiter> {
    match c {
        '(' | ')' => Some(Delimiter::PAREN),
        '[' | ']' => Some(Delimiter::BRACKET),
        '{' | '}' => Some(Delimiter::BRACE),
        '"' => Some(Delimiter::PUNCT),
        '\'' => Some(Delimiter::SINGLE_QUOTE),
        '`' => Some(Delimiter::BACKTICK),
        _ => None,
    }
}

/// Returns true for modifier states that produce a printable character. Shift
/// alone is typing (uppercase, `)` etc.); control/alt-key chords are navigation
/// and must not be treated as buffer content.
fn is_typing_modifier(modifiers: KeyModifiers) -> bool {
    modifiers == KeyModifiers::NONE || modifiers == KeyModifiers::SHIFT
}

/// Edit mode that adds smart auto-closing of delimiter pairs on top of the
/// default emacs bindings. It intercepts key events before the inner emacs
/// mode, tracking which pairs it inserted, so it can:
///
/// - skip a typing closer that matches the pending auto-inserted one
///   (`(` + `)` yields `()` instead of `())`),
/// - remove the pending closer on Enter so an empty open like `{` can
///   continue on the next line as an incomplete buffer,
/// - undo an empty pair on backspace, and
/// - leave delimiters typed inside strings alone.
///
/// The inner `Emacs` still owns the keybindings (including the completion-menu
/// Tab), so key handling stays in the editor library.
struct AutoCloseEmacs {
    inner: Emacs,
    /// Pending auto-inserted delimiters, innermost last. `(`, `[`, `{` push
    /// their pair; typing the matching closer pops it (skip) and typing a
    /// printable character between a skip moves the pair to the top.
    stack: Vec<Delimiter>,
    /// Depth of ordinary characters typed inside the current innermost pair,
    /// used to decide whether backspace undoes the whole pair or just content.
    depths: Vec<usize>,
    /// Whether the cursor is right before an auto-inserted closer. Reset on
    /// any non-typing event (navigation, Tab, history) to avoid skipping a
    /// closer the user actually navigated away from and came back to.
    cursor_before_closer: bool,
}

impl AutoCloseEmacs {
    fn new(inner: Emacs) -> Self {
        Self {
            inner,
            stack: Vec::new(),
            depths: Vec::new(),
            cursor_before_closer: false,
        }
    }

    fn reset(&mut self) {
        self.stack.clear();
        self.depths.clear();
        self.cursor_before_closer = false;
    }

    /// Whether the pending auto-inserted closer sits right after the cursor.
    fn cursor_before_closer(&self) -> bool {
        self.cursor_before_closer
    }

    fn on_typing_char(&mut self, c: char) -> Option<ReedlineEvent> {
        match delimiter_of(c) {
            Some(delim) if delim.is_symmetric() => {
                // Quotes and backticks: the same key closes the pending pair
                // only when that exact pair is pending; otherwise it opens a
                // new one (so `"` after `(` nests instead of ending the call).
                if self.cursor_before_closer() && self.stack.last() == Some(&delim) {
                    self.on_closer(delim)
                } else {
                    self.on_opener(delim)
                }
            }
            Some(delim) if c == delim.close() => self.on_closer(delim),
            Some(delim) => self.on_opener(delim),
            None => {
                if self.cursor_before_closer() {
                    if let Some(depth) = self.depths.last_mut() {
                        *depth += 1;
                    }
                }
                None
            }
        }
    }

    /// An opener (`(`, `[`, `{`, `"`, `'`, `` ` ``) inserts its pair, unless it
    /// is content inside a string that is currently auto-closed.
    fn on_opener(&mut self, delim: Delimiter) -> Option<ReedlineEvent> {
        if self.cursor_before_closer() {
            if let Some(top) = self.stack.last().copied() {
                if top.is_quote() {
                    // Inside a string the delimiters are content; never
                    // auto-close there.
                    self.bump_depth();
                    return None;
                }
                // An opener typed right after the pending closer opens a new
                // pair nested inside the previous one.
                self.stack.push(delim);
                self.depths.push(0);
                return Some(self.auto_close(delim));
            }
        }
        self.stack.push(delim);
        self.depths.push(0);
        self.cursor_before_closer = true;
        Some(self.auto_close(delim))
    }

    /// A closer (`)`, `]`, `}`, or a closing quote) skips over the matching
    /// auto-inserted closer when the cursor sits right before it; otherwise it
    /// is inserted literally.
    fn on_closer(&mut self, delim: Delimiter) -> Option<ReedlineEvent> {
        if self.cursor_before_closer() {
            if let Some(top) = self.stack.last().copied() {
                if top == delim {
                    // Typing the matching closer skips over the auto-inserted
                    // one instead of doubling it.
                    self.stack.pop();
                    self.depths.pop();
                    self.cursor_before_closer = !self.stack.is_empty();
                    return Some(ReedlineEvent::Edit(vec![EditCommand::MoveRight {
                        select: false,
                    }]));
                }
                if top.is_quote() {
                    // Inside a string the closer is content.
                    self.bump_depth();
                    return None;
                }
                // A mismatched closer ends the auto-closed pair: drop the
                // pending closer and insert the typed one in its place.
                self.stack.pop();
                self.depths.pop();
                self.cursor_before_closer = !self.stack.is_empty();
                return Some(ReedlineEvent::Edit(vec![
                    EditCommand::Delete,
                    EditCommand::InsertChar(delim.close()),
                ]));
            }
        }
        None
    }

    fn bump_depth(&mut self) {
        if let Some(depth) = self.depths.last_mut() {
            *depth += 1;
        }
    }

    /// Auto-close a pair, leaving the cursor between the two characters.
    fn auto_close(&self, delim: Delimiter) -> ReedlineEvent {
        ReedlineEvent::Edit(vec![
            EditCommand::InsertString(format!("{}{}", delim.open(), delim.close())),
            EditCommand::MoveLeft { select: false },
        ])
    }

    fn on_backspace(&mut self) -> Option<ReedlineEvent> {
        if self.cursor_before_closer() {
            if let Some(depth) = self.depths.last().copied() {
                if depth > 0 {
                    // Backspace consumed content inside the pair.
                    let stack_len = self.stack.len();
                    self.depths[stack_len - 1] -= 1;
                    return None;
                }
                // The pair is empty: undo the auto-close entirely.
                self.stack.pop();
                self.depths.pop();
                self.cursor_before_closer = !self.stack.is_empty();
                return Some(ReedlineEvent::Edit(vec![
                    EditCommand::Backspace,
                    EditCommand::Delete,
                ]));
            }
        }
        None
    }

    fn on_delete(&mut self) -> Option<ReedlineEvent> {
        self.reset();
        None
    }

    fn on_enter(&mut self) -> Option<ReedlineEvent> {
        if self.cursor_before_closer() {
            // Enter must submit the buffer as typed: drop every pending
            // auto-inserted closer first so an unclosed opener like `{`
            // stays incomplete and continues on the next line.
            let pending = self.stack.len();
            let mut commands = Vec::with_capacity(pending + 1);
            for _ in 0..pending {
                commands.push(ReedlineEvent::Edit(vec![EditCommand::Delete]));
            }
            self.reset();
            commands.push(ReedlineEvent::Enter);
            return Some(ReedlineEvent::Multiple(commands));
        }
        None
    }
}

impl EditMode for AutoCloseEmacs {
    fn edit_mode(&self) -> PromptEditMode {
        self.inner.edit_mode()
    }

    fn parse_event(&mut self, raw: ReedlineRawEvent) -> ReedlineEvent {
        let event = Event::from(raw);
        let handled = match &event {
            Event::Key(KeyEvent {
                code, modifiers, ..
            }) => match (*modifiers, *code) {
                (m, KeyCode::Char(c)) if is_typing_modifier(m) => self.on_typing_char(c),
                (KeyModifiers::NONE, KeyCode::Backspace) => self.on_backspace(),
                (KeyModifiers::NONE, KeyCode::Delete) => self.on_delete(),
                (KeyModifiers::NONE, KeyCode::Enter) => self.on_enter(),
                _ => {
                    // Navigation (arrows, Tab, history, Ctrl-/Alt- chords)
                    // invalidates the pending-pair tracking.
                    self.reset();
                    None
                }
            },
            Event::Paste(_) => {
                // A bracketed paste inserts the whole body as one literal
                // chunk; it never auto-closes and invalidates tracking.
                self.reset();
                None
            }
            Event::Mouse(_) | Event::Resize(_, _) | Event::FocusGained | Event::FocusLost => None,
        };
        match handled {
            Some(event) => event,
            None => {
                let raw = ReedlineRawEvent::try_from(event).expect(
                    "the engine only feeds parse_event events it already normalized \
                     (no key releases)",
                );
                self.inner.parse_event(raw)
            }
        }
    }
}

pub fn run() {
    if !std::io::stdin().is_terminal() {
        eprintln!("error: tyrus repl requires an interactive terminal");
        process::exit(1);
    }

    let _terminal_mode = match ReplTerminalMode::enter() {
        Ok(mode) => mode,
        Err(error) => {
            eprintln!("error: failed to configure terminal input: {error}");
            return;
        }
    };

    let mut session = Session::new();

    let hist_path = history_path();
    let history: Option<Box<dyn History>> = FileBackedHistory::with_file(HISTORY_SIZE, hist_path)
        .ok()
        .map(|h| Box::new(h) as Box<dyn History>);
    let input_buffer = session.buffer_arc.clone();
    // An interactive completion menu shown on Tab, driven by the completer
    // (`with_menu` is what makes suggestions appear at all: without a menu,
    // reedline's Tab completion is a no-op).
    let completion_menu = Box::new(ColumnarMenu::default().with_name("completion_menu"));
    // Default emacs bindings extended with a completion-menu Tab; smart
    // auto-closing of pairs (`()`, `[]`, `{}`, `""`, `''`, backticks) lives in
    // the AutoCloseEmacs edit mode, which wraps these bindings and intercepts
    // the key stream (see its doc comment for the exact behavior).
    let mut keybindings = default_emacs_keybindings();
    keybindings.add_binding(
        KeyModifiers::NONE,
        KeyCode::Tab,
        ReedlineEvent::UntilFound(vec![
            ReedlineEvent::Menu("completion_menu".to_string()),
            ReedlineEvent::MenuNext,
        ]),
    );
    let mut editor = Reedline::create()
        .with_completer(Box::new(ReplCompleter::new(input_buffer)))
        .with_highlighter(Box::new(TyrusHighlighter))
        .with_menu(ReedlineMenu::EngineCompleter(completion_menu))
        .with_edit_mode(Box::new(AutoCloseEmacs::new(Emacs::new(keybindings))));
    if let Some(h) = history {
        editor = editor.with_history(h);
    }

    let mut prompt = ReplPrompt {
        continuation: false,
    };

    print_banner();
    eprintln!("Type :help for available commands.");
    eprintln!();

    loop {
        prompt.continuation = false;
        let mut multi = String::new();

        loop {
            let sig = read_repl_line(&mut editor, &prompt);

            match sig {
                Ok(Signal::CtrlC) => {
                    multi.clear();
                    break;
                }
                Ok(Signal::CtrlD) => return,
                // Neither can reach this REPL: `HostCommand` is only produced
                // by `ReedlineEvent::ExecuteHostCommand`, which nothing here
                // binds, and `ExternalBreak` by an external interrupt this
                // session never installs. Named anyway, so the reason they are
                // ignored is written down rather than inferred from a silence.
                Ok(Signal::HostCommand(_)) | Ok(Signal::ExternalBreak(_)) => continue,
                Ok(Signal::Success(line)) => {
                    let trimmed = line.trim();

                    if let Some(command) = trimmed.strip_prefix(':') {
                        if !multi.is_empty() {
                            multi.clear();
                        }
                        let parts: Vec<&str> = command.splitn(2, char::is_whitespace).collect();
                        match parts[0] {
                            "help" => cmd_help(),
                            "clear" => {
                                session.buffer.clear();
                                session.sync_buffer();
                                print!("\x1b[2J\x1b[H");
                                let _ = std::io::stdout().flush();
                            }
                            "doc" => {
                                if let Some(symbol) = parts.get(1) {
                                    session.cmd_doc(symbol);
                                } else {
                                    eprintln!("error: usage: :doc <symbol>");
                                }
                            }
                            "type" => {
                                if let Some(expr) = parts.get(1) {
                                    match session.cmd_type(expr) {
                                        Ok(ty) => println!("{ty}"),
                                        Err(message) => eprintln!("{message}"),
                                    }
                                } else {
                                    eprintln!("error: usage: :type <expression>");
                                }
                            }
                            "load" => {
                                if let Some(path) = parts.get(1) {
                                    session.load_file(path);
                                } else {
                                    eprintln!("error: usage: :load <file>");
                                }
                            }
                            "list" => print!("{}", session.list()),
                            "edit" => session.edit(),
                            "save" => {
                                if let Some(name) = parts.get(1) {
                                    session.save(name);
                                } else {
                                    eprintln!("error: usage: :save <name.tyr>");
                                }
                            }
                            "restore" => {
                                if let Some(raw) = parts.get(1) {
                                    let mut merge = false;
                                    let mut name_tokens: Vec<&str> = Vec::new();
                                    for token in raw.split_whitespace() {
                                        if token == "--merge" || token == "-m" {
                                            merge = true;
                                        } else {
                                            name_tokens.push(token);
                                        }
                                    }
                                    if name_tokens.is_empty() {
                                        eprintln!(
                                            "error: usage: :restore <name|file> [--merge|-m]"
                                        );
                                    } else {
                                        session.restore(&name_tokens.join(" "), merge);
                                    }
                                } else {
                                    eprintln!("error: usage: :restore <name|file> [--merge|-m]");
                                }
                            }
                            "delete" => {
                                if let Some(name) = parts.get(1) {
                                    session.delete(name);
                                } else {
                                    eprintln!("error: usage: :delete <name>");
                                }
                            }
                            "reset" => {
                                session.reset();
                                println!("Session reset.");
                            }
                            "exit" | "quit" | "q" => return,
                            _ => eprintln!("error: unknown command `:{cmd}`\nRun :help for available commands.", cmd = parts[0]),
                        }
                        break;
                    }

                    if trimmed.is_empty() && !multi.is_empty() {
                        if let Err(stderr) = session.eval(multi.trim_end()) {
                            eprint!("{}", stderr);
                        }
                        break;
                    }

                    if trimmed.is_empty() {
                        break;
                    }

                    multi.push_str(&line);
                    multi.push('\n');

                    match input_status(&multi) {
                        InputStatus::Ready => {
                            if let Err(stderr) = session.eval(multi.trim_end()) {
                                eprint!("{}", stderr);
                            }
                            break;
                        }
                        InputStatus::Incomplete => prompt.continuation = true,
                        InputStatus::Error(message) => {
                            eprintln!("error: {message}");
                            break;
                        }
                    }
                }
                // `Signal` is `#[non_exhaustive]`, so this arm is required
                // whatever is named above, and a variant added upstream lands
                // here without breaking the build. That is a real gap rather
                // than a decision: a future signal this REPL ought to handle
                // would be ignored in silence, and only a review at the next
                // reedline upgrade would notice. It sits last so it cannot
                // shadow a real arm, placed before `Success` it swallowed
                // every line the user typed, and the REPL answered nothing.
                Ok(_) => continue,
                Err(e) => {
                    eprintln!("error reading input: {e}");
                    break;
                }
            }
        }
    }
}
