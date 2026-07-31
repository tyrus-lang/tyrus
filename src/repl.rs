use std::borrow::Cow;
use std::fs;
use std::io::{IsTerminal, Write};
use std::ops::Range;
use std::path::PathBuf;
use std::process;
use std::sync::{Arc, Mutex};

use nu_ansi_term::{Color, Style};
use reedline::{
    Completer, FileBackedHistory, Highlighter, History, Prompt, PromptEditMode,
    PromptHistorySearch, Reedline, Signal, Span, StyledText, Suggestion,
};
use tempfile::TempDir;

use tyrus_codegen::ReplJitSession;
use tyrus_core::analysis;
use tyrus_core::keywords::{
    is_reserved_future, ACTIVE_KEYWORDS, LITERAL_KEYWORDS, PRIMITIVE_TYPES,
};
use tyrus_core::lexer::{lex_spanned, Token};
use tyrus_core::module_loader;
use tyrus_core::parser::Parser;

use crate::compile::ReplCompiler;
use crate::repl_transform;

const COMMANDS: &[&str] = &[
    "help", "clear", "doc", "load", "type", "edit", "save", "restore", "reset", "exit", "quit", "q",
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

// The palette mirrors the editor default dark theme (VS Code Dark+): control
// keywords purple, strings orange, numbers green, storage keywords/types blue,
// identifiers light cyan, operators light gray, comments olive and function
// calls yellow. Named ANSI colors keep the highlight readable on any terminal.
const CONTROL_KEYWORD_COLOR: Color = Color::LightPurple;
const KEYWORD_COLOR: Color = Color::LightBlue;
const STRING_COLOR: Color = Color::LightYellow;
const REGEX_COLOR: Color = Color::LightYellow;
const NUMBER_COLOR: Color = Color::LightGreen;
const FUNCTION_COLOR: Color = Color::Yellow;
const IDENTIFIER_COLOR: Color = Color::LightCyan;
const OPERATOR_COLOR: Color = Color::White;
const COMMENT_COLOR: Color = Color::DarkGray;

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
    let mut styled = StyledText::new();
    let mut cursor = 0;
    for (index, (token, range)) in tokens.iter().enumerate() {
        if range.start > cursor {
            style_gap(line, cursor..range.start, &mut styled);
        }
        styled.push((
            token_style(token, index, tokens),
            line[range.clone()].to_string(),
        ));
        cursor = range.end;
    }
    if cursor < line.len() {
        style_gap(line, cursor..line.len(), &mut styled);
    }
    styled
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

fn token_style(token: &Token, index: usize, tokens: &[(Token, Range<usize>)]) -> Style {
    match token {
        Token::True | Token::False | Token::Null => Style::new().fg(KEYWORD_COLOR),
        Token::IntLit(_)
        | Token::IntOverflowLit(_)
        | Token::FloatLit(_)
        | Token::FloatOverflowLit => Style::new().fg(NUMBER_COLOR),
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
        | Token::For
        | Token::Of
        | Token::In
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
        | Token::Match
        | Token::Import
        | Token::Export
        | Token::From
        | Token::As
        | Token::Function
        | Token::Async => Style::new().fg(CONTROL_KEYWORD_COLOR),
        // Declaration and storage keywords (`storage.type`, `storage.modifier`,
        // `keyword.other`, `keyword.operator.expression` in the grammar)
        Token::Const
        | Token::Let
        | Token::Interface
        | Token::Enum
        | Token::Type
        | Token::Typeof
        | Token::Await
        | Token::New
        | Token::Extends
        | Token::Readonly => Style::new().fg(KEYWORD_COLOR),
        // Operators, including the `and`/`or`/`not` word operators
        Token::EqEqEq
        | Token::NotEqEq
        | Token::Arrow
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
        // Plain punctuation
        Token::Dot
        | Token::Colon
        | Token::Comma
        | Token::Semicolon
        | Token::LParen
        | Token::RParen
        | Token::LBrace
        | Token::RBrace
        | Token::LBracket
        | Token::RBracket
        | Token::AtSign => Style::new(),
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
    // Words reserved for future features are colored as keywords unless they
    // appear as a member after `.` (mirroring the TextMate grammar's reserved
    // rule, which also skips member access).
    if is_reserved_future(name) && !previous_is_dot {
        return Style::new().fg(KEYWORD_COLOR);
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
            styled.push((Style::new().fg(STRING_COLOR), line[start..i].to_string()));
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

        styled.push((Style::new(), chars[i].to_string()));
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

impl Completer for ReplCompleter {
    fn complete(&mut self, line: &str, pos: usize) -> Vec<Suggestion> {
        let line_before = &line[..pos];
        let trimmed = line_before.trim_start();

        // If the line (before cursor) starts with ':', complete as a command
        if let Some(cmd_line) = trimmed.strip_prefix(':') {
            let leading = line_before.len() - trimmed.len();
            let cmd_word = cmd_line.split_whitespace().next().unwrap_or("");
            let after_cmd = cmd_line.trim_start_matches(cmd_word).trim_start();

            // If there's already a token after the command word → file-path completion
            if !cmd_word.is_empty() && !after_cmd.is_empty() {
                let file_cmds = ["load", "save", "restore"];
                if file_cmds.contains(&cmd_word) {
                    return complete_path(after_cmd, pos);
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
        })
        .collect();

    if "console.log".starts_with(partial) {
        suggestions.push(Suggestion {
            value: "console.log(".to_string(),
            description: Some("keyword".to_string()),
            extra: None,
            style: None,
            span: Span::new(word_abs_start, pos),
            append_whitespace: false,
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
            }
        })
        .collect()
}

const PROMPT_MAIN: &str = "tyrus> ";
const PROMPT_CONT: &str = ".... ";
const HISTORY_SIZE: usize = 5000;

struct ReplPrompt {
    continuation: bool,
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
fn eof_error(message: &str) -> bool {
    message.contains("found EOF") || message.contains("found None") || message.contains(": None)")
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
        Err(error) if eof_error(&error.message) => InputStatus::Incomplete,
        Err(error) => InputStatus::Error(error.message),
    }
}

fn history_path() -> PathBuf {
    directories::BaseDirs::new()
        .map(|d| d.home_dir().join(".tyrus_repl_history"))
        .unwrap_or_else(|| PathBuf::from(".tyrus_repl_history"))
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
            let step_name = repl_transform::step_name(self.units.len());
            repl.add_and_run(&program, "__repl__", &step_name)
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
                    println!("  @param {} — {}", name, desc);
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

    fn save(&self, path: &str) {
        match fs::write(path, &self.buffer) {
            Ok(_) => println!("Session saved to `{path}` ({} bytes).", self.buffer.len()),
            Err(e) => eprintln!("error: failed to save to `{path}`: {e}"),
        }
    }

    fn restore(&mut self, path: &str) {
        let content = match fs::read_to_string(path) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("error: cannot read `{path}`: {e}");
                return;
            }
        };

        let saved = self.snapshot();
        self.buffer = content;
        self.units = vec![self.buffer.clone()];
        self.sync_buffer();
        self.reset_jit();
        // Validate by recompiling the full buffer.
        match self.compile_incremental() {
            Ok(stdout) => {
                let line_count = self.buffer.lines().count();
                println!("Restored {line_count} lines from `{path}`.");
                if !stdout.is_empty() {
                    print!("{}", stdout);
                }
            }
            Err(stderr) => {
                self.restore_snapshot(saved);
                self.reset_jit();
                eprint!("{}", stderr);
                eprintln!("error: `{path}` contains invalid tyrus code; session unchanged.");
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
        self.buffer.push_str(&content);
        if !content.ends_with('\n') {
            self.buffer.push('\n');
        }
        self.units.push(content.clone());
        self.sync_buffer();

        match self.compile_incremental() {
            Ok(stdout) => {
                let line_count = content.lines().count();
                println!("Loaded {line_count} lines from `{path}`.");
                if !stdout.is_empty() {
                    print!("{}", stdout);
                }
            }
            Err(stderr) => {
                self.restore_snapshot(saved);
                // Matches `restore`/`edit`: a failed compile may have run
                // through the persistent JIT session before failing, so the
                // next evaluation must re-register every unit from scratch
                // rather than reuse a session that saw a rejected module.
                self.reset_jit();
                eprint!("{}", stderr);
            }
        }
    }
}

fn cmd_help() {
    println!("Commands (prefix with :):");
    println!("  :help          Show this help");
    println!("  :clear         Clear screen and session buffer");
    println!("  :load <file>   Load and evaluate a .tyr file");
    println!("  :type <expr>   Show the inferred type of an expression");
    println!("  :doc <symbol>  Show documentation for a symbol");
    println!("  :edit          Edit session buffer in external editor ($EDITOR)");
    println!("  :save <file>   Save session buffer to a file");
    println!("  :restore <file> Restore session buffer from a file (validates code)");
    println!("  :reset         Reset the entire session");
    println!("  :exit          Exit the REPL");
    println!("  :quit          Alias for :exit");
    println!("  :q             Alias for :exit");
    println!();
    println!("Multi-line input is auto-detected by bracket matching.");
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn completer_offers_all_commands_on_colon() {
        let mut c = make_completer();
        let suggestions = c.complete(":", 1);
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
        let suggestions = c.complete(":sa", 3);
        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].value, ":save ");
    }

    #[test]
    fn completer_offers_doc() {
        let mut c = make_completer();
        let suggestions = c.complete(":do", 3);
        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].value, ":doc ");
    }

    #[test]
    fn completer_offers_help() {
        let mut c = make_completer();
        let suggestions = c.complete(":he", 3);
        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].value, ":help ");
    }

    #[test]
    fn completer_no_match_returns_empty() {
        let mut c = make_completer();
        let suggestions = c.complete(":zzz", 4);
        assert!(suggestions.is_empty());
    }

    #[test]
    fn completer_span_covers_colon_prefix() {
        let mut c = make_completer();
        let suggestions = c.complete("  :he", 5);
        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].span.start, 2); // ':' position
        assert_eq!(suggestions[0].span.end, 5); // cursor position
    }

    #[test]
    fn completer_suggests_keywords() {
        let mut c = make_completer();
        let suggestions = c.complete("con", 3);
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
        let suggestions = c.complete("st", 2);
        assert!(
            suggestions.iter().any(|s| s.value.starts_with("string")),
            "expected `string` in results"
        );
    }

    #[test]
    fn completer_suggests_console_members_after_dot() {
        let mut c = make_completer();
        let suggestions = c.complete("console.l", 9);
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
        let suggestions = c.complete("console.", 8);
        let values: Vec<&str> = suggestions.iter().map(|s| s.value.as_str()).collect();
        assert_eq!(values, vec!["log(", "error(", "warn("]);
    }

    #[test]
    fn completer_suggests_console_members_with_optional_chain() {
        let mut c = make_completer();
        let suggestions = c.complete("console?.e", 10);
        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].value, "error(");
    }

    #[test]
    fn completer_does_not_offer_keywords_inside_member_context() {
        let mut c = make_completer();
        // Inside `console.` only members are suggested — no `let`/`lo*` keywords.
        let suggestions = c.complete("console.l", 9);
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
        let suggestions = c.complete("Status.N", 8);
        assert_eq!(suggestions.len(), 1, "got: {suggestions:?}");
        assert_eq!(suggestions[0].value, "NotFound");
        assert_eq!(
            suggestions[0].description.as_deref(),
            Some("(Status) NotFound")
        );
        let suggestions = c.complete("Status.", 7);
        let values: Vec<&str> = suggestions.iter().map(|s| s.value.as_str()).collect();
        assert_eq!(values, vec!["Ok", "NotFound", "InternalError"]);
    }

    #[test]
    fn completer_suggests_native_enum_members_from_import() {
        let buf = Arc::new(Mutex::new(
            "import { HttpStatus } from \"tyrus:http\";\n".to_string(),
        ));
        let mut c = ReplCompleter::new(buf);
        let suggestions = c.complete("HttpStatus.N", 12);
        assert!(
            suggestions.iter().any(|s| s.value == "NotFound"),
            "expected native enum member `NotFound`, got: {suggestions:?}"
        );
    }

    #[test]
    fn completer_unknown_receiver_offers_no_members() {
        let mut c = make_completer();
        let suggestions = c.complete("unknownThing.", 13);
        assert!(suggestions.is_empty());
    }

    #[test]
    fn completer_suggests_buffer_symbols() {
        let buf = Arc::new(Mutex::new("const myVar: i32 = 42;\n".to_string()));
        let mut c = ReplCompleter::new(buf);
        let suggestions = c.complete("my", 2);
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
        let suggestions = c.complete("__", 2);
        // __tyrus_ symbols should be filtered out
        assert!(
            !suggestions.iter().any(|s| s.value.starts_with("__tyrus")),
            "internal symbols should not appear in completions",
        );
    }

    #[test]
    fn completer_empty_buffer_returns_keywords() {
        let mut c = make_completer();
        let suggestions = c.complete("co", 2);
        assert!(!suggestions.is_empty(), "expected keyword completions");
        assert!(
            suggestions.iter().any(|s| s.value.starts_with("const")),
            "expected `const` keyword"
        );
    }

    #[test]
    fn completer_load_save_restore_have_path_completion() {
        let mut c = make_completer();
        let suggestions = c.complete(":load ", 6);
        assert!(
            !suggestions.is_empty(),
            "expected path completions for :load "
        );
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
        // Control keywords render purple, matching the editor's `keyword.control`.
        let styled = highlight_line("catch (error: unknown) {");
        assert_eq!(fg_color(&styled, "catch"), Some(Color::LightPurple));
        // Storage/declaration keywords and primitives render light blue,
        // matching the editor's `storage.type`.
        assert_eq!(fg_color(&styled, "unknown"), Some(Color::LightBlue));
        assert_eq!(
            fg_color(&highlight_line("try { } finally { }"), "finally"),
            Some(Color::LightPurple)
        );
        assert_eq!(
            fg_color(&highlight_line("for (const x of xs)"), "of"),
            Some(Color::LightPurple)
        );
        assert_eq!(
            fg_color(&highlight_line("const x = 1;"), "const"),
            Some(Color::LightBlue)
        );
        assert_eq!(
            fg_color(&highlight_line("import { x } from \"mod\";"), "from"),
            Some(Color::LightPurple)
        );
        // `when` lexes as an identifier but is a match-arm control keyword.
        assert_eq!(
            fg_color(&highlight_line("match (v) { when 1 => ok, }"), "when"),
            Some(Color::LightPurple)
        );
    }

    #[test]
    fn highlighter_colors_primitive_types() {
        let styled = highlight_line("const x: i32 = 1;");
        assert_eq!(fg_color(&styled, "i32"), Some(Color::LightBlue));
    }

    #[test]
    fn highlighter_colors_strings_templates_and_regex() {
        assert_eq!(
            fg_color(&highlight_line(r#"const s = "hi";"#), r#""hi""#),
            Some(Color::LightYellow)
        );
        assert_eq!(
            fg_color(&highlight_line("const c = 'x';"), "'x'"),
            Some(Color::LightYellow)
        );
        assert_eq!(
            fg_color(&highlight_line("const t = `hi ${name}`;"), "`hi ${name}`"),
            Some(Color::LightYellow)
        );
        assert_eq!(
            fg_color(&highlight_line("const r = /ab+c/;"), "/ab+c/"),
            Some(Color::LightYellow)
        );
        // A comment marker inside a string is not a comment.
        let styled = highlight_line(r#"console.log("// not a comment");"#);
        assert_eq!(
            fg_color(&styled, r#""// not a comment""#),
            Some(Color::LightYellow)
        );
        assert!(styled
            .buffer
            .iter()
            .all(|(_, segment)| segment != "// not a comment"));
    }

    #[test]
    fn highlighter_colors_numbers_and_literals() {
        assert_eq!(
            fg_color(&highlight_line("const n = 42;"), "42"),
            Some(Color::LightGreen)
        );
        assert_eq!(
            fg_color(&highlight_line("const f = 3.14;"), "3.14"),
            Some(Color::LightGreen)
        );
        assert_eq!(
            fg_color(&highlight_line("const h = 0xFF;"), "0xFF"),
            Some(Color::LightGreen)
        );
        let styled = highlight_line("const ok = true;");
        assert_eq!(fg_color(&styled, "true"), Some(Color::LightBlue));
        assert_eq!(
            fg_color(&highlight_line("const missing = null;"), "null"),
            Some(Color::LightBlue)
        );
    }

    #[test]
    fn highlighter_colors_comments() {
        let styled = highlight_line("const x = 1; // note");
        assert_eq!(fg_color(&styled, "// note"), Some(Color::DarkGray));
        let styled = highlight_line("/* doc */ const x = 1;");
        assert_eq!(fg_color(&styled, "/* doc */"), Some(Color::DarkGray));
        let styled = highlight_line("const x = 1; /* a */ // b");
        assert_eq!(fg_color(&styled, "/* a */"), Some(Color::DarkGray));
        assert_eq!(fg_color(&styled, "// b"), Some(Color::DarkGray));
    }

    #[test]
    fn highlighter_colors_functions_and_operators() {
        let styled = highlight_line("const y = add(1, 2) + 3;");
        assert_eq!(fg_color(&styled, "add"), Some(Color::Yellow));
        assert_eq!(fg_color(&styled, "+"), Some(Color::White));
        let styled = highlight_line("console.log(x);");
        assert_eq!(fg_color(&styled, "log"), Some(Color::Yellow));
        assert_eq!(fg_color(&styled, "console"), Some(Color::LightCyan));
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
        assert_eq!(fg_color(&styled, "class"), Some(Color::LightBlue));
        // Reserved words used as members render as plain identifiers
        // (mirroring the TextMate grammar's `(?<!\.)` skip), even when the
        // member is a function call.
        let styled = highlight_line("settings.delete");
        assert_eq!(fg_color(&styled, "delete"), Some(Color::LightCyan));
    }

    #[test]
    fn highlighter_fallback_colors_unterminated_string() {
        let styled = highlight_line(r#"const s = "abc"#);
        assert_eq!(fg_color(&styled, r#""abc"#), Some(Color::LightYellow));
        assert_eq!(fg_color(&styled, "const"), Some(Color::LightBlue));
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
        match input_status("console.log(numbers[1];") {
            InputStatus::Error(message) => {
                assert!(
                    !message.contains("found EOF"),
                    "a stray `;` must be a real error, got an EOF-style message: {message}"
                );
            }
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
                let step_name = repl_transform::step_name(units.len());
                session.add_and_run(&program, "__repl__", &step_name)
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
                let step_name = repl_transform::step_name(units.len());
                session.add_and_run(&program, "__repl__", &step_name)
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
    /// moved exactly once there, like in a file — and a genuine post-move use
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
                let step_name = repl_transform::step_name(units.len());
                session.add_and_run(&program, "__repl__", &step_name)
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
    /// reassignment through the real incremental JIT path — not just `i32`,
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
        let save_path = save_dir.path().join("session.tyr");
        let save_str = save_path.to_str().unwrap().to_string();

        for i in 0..200 {
            let mut session = Session::new();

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

            // eval: reassignment of an owned module-scope global — the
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
            session.save(&save_str);
            session.restore(&save_str);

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

pub fn run() {
    if !std::io::stdin().is_terminal() {
        eprintln!("error: tyrus repl requires an interactive terminal");
        process::exit(1);
    }

    let mut session = Session::new();

    let hist_path = history_path();
    let history: Option<Box<dyn History>> = FileBackedHistory::with_file(HISTORY_SIZE, hist_path)
        .ok()
        .map(|h| Box::new(h) as Box<dyn History>);
    let input_buffer = session.buffer_arc.clone();
    let mut editor = Reedline::create()
        .with_completer(Box::new(ReplCompleter::new(input_buffer)))
        .with_highlighter(Box::new(TyrusHighlighter));
    if let Some(h) = history {
        editor = editor.with_history(h);
    }

    let mut prompt = ReplPrompt {
        continuation: false,
    };

    print_banner();
    eprintln!("Type :help for available commands.");

    loop {
        prompt.continuation = false;
        let mut multi = String::new();

        loop {
            let sig = editor.read_line(&prompt);

            match sig {
                Ok(Signal::CtrlC) => {
                    multi.clear();
                    break;
                }
                Ok(Signal::CtrlD) => return,
                Ok(Signal::Success(line)) => {
                    let trimmed = line.trim();

                    if trimmed.starts_with(':') {
                        if !multi.is_empty() {
                            multi.clear();
                        }
                        let parts: Vec<&str> =
                            trimmed[1..].splitn(2, char::is_whitespace).collect();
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
                            "edit" => session.edit(),
                            "save" => {
                                if let Some(path) = parts.get(1) {
                                    session.save(path);
                                } else {
                                    eprintln!("error: usage: :save <file>");
                                }
                            }
                            "restore" => {
                                if let Some(path) = parts.get(1) {
                                    session.restore(path);
                                } else {
                                    eprintln!("error: usage: :restore <file>");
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
                Err(e) => {
                    eprintln!("error reading input: {e}");
                    break;
                }
            }
        }
    }
}
