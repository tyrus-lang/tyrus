use crate::ast::*;
use crate::lexer::Token;
use crate::span::Span;
use std::collections::HashSet;
use std::ops::Range;

type ParsedFunctionParts = (Vec<TypeParam>, Vec<Param>, Type, Vec<Type>, Vec<Stmt>);

/// A structured parser error.
///
/// Most parser paths still produce a plain message and convert to this type
/// through [`From<String>`], leaving `code`, `span` and `help` empty; the
/// analyzer then falls back to its generic parse-error diagnostic. Paths that
/// need a stable, precise diagnostic (for example a reserved keyword used as an
/// identifier, reported under `E0003`) populate those fields so the analyzer can
/// surface the exact code, range and help instead of the generic fallback.
#[derive(Debug, Clone)]
pub struct ParseError {
    pub message: String,
    pub code: Option<&'static str>,
    pub span: Option<Range<usize>>,
    pub help: Vec<String>,
    /// Whether the parse ran out of input rather than tripping on a wrong
    /// token — an incomplete prefix that more text could still complete.
    ///
    /// This exists for the REPL, which must tell `let x = (` (keep prompting)
    /// from `console.log(x];` (report now). It used to answer that by searching
    /// the message for `found EOF`, so the wording of a diagnostic was load
    /// bearing: rewording it turned every continuation prompt into an error.
    /// The parser knows the answer structurally — it is whether the cursor sat
    /// past the last token — so it states it here instead of encoding it in
    /// prose that reads as free to edit.
    pub at_end_of_input: bool,
}

impl ParseError {
    /// Creates a plain error carrying only a message.
    pub fn new(message: impl Into<String>) -> Self {
        ParseError {
            message: message.into(),
            code: None,
            span: None,
            help: Vec::new(),
            at_end_of_input: false,
        }
    }
}

impl From<String> for ParseError {
    fn from(message: String) -> Self {
        ParseError::new(message)
    }
}

impl From<&str> for ParseError {
    fn from(message: &str) -> Self {
        ParseError::new(message)
    }
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

/// How the token a parse error tripped on reads in the message.
///
/// The call sites all held an `Option<Token>` and formatted it with `{:?}`, so
/// the reader was shown `Some(Semicolon)` — the parser's own `Option` wrapper,
/// and the variant name behind it. The wrapper says nothing to anyone outside
/// this file, and `None` printed as `None` rather than saying what it means.
/// The variant name stays: it is the closest thing to a lexeme available here,
/// and the code frame under the message shows the real text anyway.
fn found<T: std::fmt::Debug>(token: &Option<T>) -> String {
    match token {
        Some(token) => format!("{token:?}"),
        None => "end of file".to_string(),
    }
}

/// A saved parser position used to backtrack speculative parses. It captures
/// `pending_error` alongside `pos` so a reserved-keyword diagnostic stashed
/// inside an abandoned branch does not leak into a later, unrelated error.
struct Mark {
    pos: usize,
    pending_error: Option<ParseError>,
}

/// A `readonly const` binding is deeply immutable *and* never rebound, so the
/// `readonly` half is meaningless on a `let`.
const READONLY_LET_MESSAGE: &str = "`readonly` qualifies `const`, not `let`: write `readonly const <name>` (a `let` can be rebound, so it cannot be readonly)";

const READONLY_ORDER_MESSAGE: &str =
    "`readonly` goes before `const`: write `readonly const <name>`, not `const readonly <name>`";

const READONLY_DESTRUCTURE_MESSAGE: &str = "`readonly const` cannot destructure: name the binding (`readonly const <name> = ...`) and read its parts through it";

const READONLY_FUNCTION_MESSAGE: &str =
    "`readonly const` declares a value, not a function: drop `readonly` from this declaration";

const READONLY_ANNOTATION_MESSAGE: &str =
    "`readonly const` requires a type annotation: write `readonly const <name>: <type> = ...`";

/// The declared type of a `readonly const`: the annotation wrapped once, so the
/// deep-readonly machinery the checker already has does the rest.
///
/// The annotation is required. Without one the parser has nothing but
/// `Type::Infer` to wrap, and a `readonly <inferred>` placeholder would reach
/// code generation and formatting, which only understand the bare `Type::Infer`.
fn readonly_binding_type(ty: Type) -> Result<Type, String> {
    match ty {
        Type::Infer => Err(READONLY_ANNOTATION_MESSAGE.to_string()),
        Type::Readonly(_) => Ok(ty),
        _ => Ok(Type::Readonly(Box::new(ty))),
    }
}

pub struct Parser {
    tokens: Vec<Token>,
    token_ranges: Vec<Range<usize>>,
    pos: usize,
    type_parameter_scopes: Vec<HashSet<String>>,
    /// A structured error stashed by a binding helper (for example a reserved
    /// keyword, `E0003`). Internal parse helpers return plain `String` errors, so
    /// the structured diagnostic is kept here and preferred by `parse_program`
    /// over the generic message when the parse fails.
    pending_error: Option<ParseError>,
    /// Current nesting depth of the recursive-descent parser. Bounded by
    /// `MAX_RECURSION_DEPTH` so adversarial deeply-nested input fails with a
    /// clean error instead of overflowing the stack (a DoS vector).
    depth: usize,
}

/// Maximum nesting depth for expressions, blocks and types. Each level costs a
/// full precedence-ladder of large stack frames, so a 2 MB thread stack (the LSP
/// runs on tokio workers) overflows around ~40 levels; this fires a clean error
/// well before that. Real code nests far shallower than this.
const MAX_RECURSION_DEPTH: usize = 32;

/// Maximum number of tokens the parser accepts, bounding total work and AST
/// size for a single compilation unit. Generous — a real source file is orders
/// of magnitude smaller — but finite, so a giant crafted input fails cleanly.
pub const MAX_TOKENS: usize = 2_000_000;

/// The kind of declaration whose name is being parsed. Used to word the generic
/// "expected <kind> name" error; reserved-keyword diagnostics do not depend on
/// it.
#[derive(Debug, Clone, Copy)]
pub(crate) enum BindingKind {
    Variable,
    Parameter,
    Function,
    Type,
    Enum,
    Import,
    Catch,
}

impl BindingKind {
    fn label(self) -> &'static str {
        match self {
            BindingKind::Variable => "variable",
            BindingKind::Parameter => "parameter",
            BindingKind::Function => "function",
            BindingKind::Type => "type",
            BindingKind::Enum => "enum",
            BindingKind::Import => "import",
            BindingKind::Catch => "catch binding",
        }
    }
}

fn is_i128_min_magnitude(value: &str) -> bool {
    value
        .parse::<u128>()
        .is_ok_and(|magnitude| magnitude == i128::MAX as u128 + 1)
}

/// `.slice(start, end)` has an exclusive end, so an inclusive slice bound
/// (`arr[a..=b]`) needs `end + 1` — synthesized here since there is no source
/// token for it. A literal end is folded directly (`3` becomes `4`) rather
/// than wrapped in a `BinOp::Add`: two untyped integer literals added
/// together commit early to `i32` (`numeric_result`'s rule for
/// `IntegerLiteral op IntegerLiteral`), which would reject `.slice`'s
/// `usize` parameter — folding keeps the same untyped-literal flexibility a
/// bare `4` written by hand would have.
fn slice_end(end: Expr, inclusive: bool) -> Expr {
    if !inclusive {
        return end;
    }
    match end.kind() {
        ExprKind::IntLit(value) => {
            return Expr::synthetic(ExprKind::IntLit(value.saturating_add(1)));
        }
        ExprKind::UIntLit(value) => {
            return Expr::synthetic(ExprKind::UIntLit(value.saturating_add(1)));
        }
        _ => {}
    }
    Expr::synthetic(ExprKind::BinOp {
        op: BinOp::Add,
        left: Box::new(end),
        right: Box::new(Expr::synthetic(ExprKind::IntLit(1))),
    })
}

/// A reserved word usable as an object-literal property name. TypeScript allows
/// any keyword there (`{ default: 1, type: "x" }`); this maps the keyword token
/// back to its lexeme so such names parse.
pub(crate) fn keyword_as_name(token: &Token) -> Option<&'static str> {
    Some(match token {
        Token::Const => "const",
        Token::Comptime => "comptime",
        Token::Let => "let",
        Token::If => "if",
        Token::Else => "else",
        Token::Return => "return",
        Token::While => "while",
        Token::Loop => "loop",
        Token::For => "for",
        Token::Of => "of",
        Token::OnFail => "onfail",
        Token::In => "in",
        Token::Break => "break",
        Token::Continue => "continue",
        Token::Defer => "defer",
        Token::ErrDefer => "errdefer",
        Token::Do => "do",
        Token::Switch => "switch",
        Token::Throw => "throw",
        Token::Throws => "throws",
        Token::Try => "try",
        Token::Catch => "catch",
        Token::Finally => "finally",
        Token::Function => "function",
        Token::Async => "async",
        Token::Typeof => "typeof",
        Token::Case => "case",
        Token::Default => "default",
        Token::Match => "match",
        Token::Import => "import",
        Token::Export => "export",
        Token::Interface => "interface",
        Token::At => "at",
        Token::Enum => "enum",
        Token::Type => "type",
        Token::From => "from",
        Token::As => "as",
        Token::Extends => "extends",
        Token::Null => "null",
        Token::None => "None",
        Token::TyI8 => "i8",
        Token::TyI16 => "i16",
        Token::TyI32 => "i32",
        Token::TyI64 => "i64",
        Token::TyI128 => "i128",
        Token::TyIsize => "isize",
        Token::TyU8 => "u8",
        Token::TyU16 => "u16",
        Token::TyU32 => "u32",
        Token::TyU64 => "u64",
        Token::TyU128 => "u128",
        Token::TyUsize => "usize",
        Token::TyF32 => "f32",
        Token::TyF64 => "f64",
        Token::TyF128 => "f128",
        Token::TyDecimal => "decimal",
        Token::TyChar => "char",
        Token::TyBool => "boolean",
        Token::TyString => "string",
        Token::TyVoid => "void",
        Token::TyUnknown => "unknown",
        Token::TyNever => "never",
        Token::Readonly => "readonly",
        Token::True => "true",
        Token::False => "false",
        Token::And => "and",
        Token::Or => "or",
        // `!` never reaches this position (it is not a valid start of a
        // declaration name), so `not` is the only spelling of `Bang` that can
        // actually land here.
        Token::Bang => "not",
        _ => return None,
    })
}

impl Parser {
    /// Parses tokens that carry no position. Every span this parser produces is
    /// [`Span::DUMMY`], so a diagnostic built from it has nothing to anchor on.
    /// Use it only when the AST shape is all that matters and the source text is
    /// not at hand; prefer [`Parser::from_source`] everywhere else.
    ///
    /// The ranges used to be `index..index`, the token's position in the vector
    /// rather than its position in the file, which reads like a real byte offset
    /// and is not one. A dummy span at least admits that it points nowhere.
    pub fn new(tokens: Vec<Token>) -> Self {
        let token_ranges = vec![Span::DUMMY.to_range(); tokens.len()];
        Self::new_with_ranges(tokens, token_ranges)
    }

    /// Lexes `source` and keeps every token's byte range, so the spans this
    /// parser produces point at the real text. This is the constructor a
    /// diagnostic can be anchored on.
    pub fn from_source(source: &str) -> Result<Self, crate::lexer::LexError> {
        let spanned = crate::lexer::lex_spanned(source)?;
        let (tokens, ranges) = spanned.into_iter().unzip();
        Ok(Self::new_with_ranges(tokens, ranges))
    }

    pub fn new_with_ranges(tokens: Vec<Token>, token_ranges: Vec<Range<usize>>) -> Self {
        Self {
            tokens,
            token_ranges,
            pos: 0,
            type_parameter_scopes: Vec::new(),
            pending_error: None,
            depth: 0,
        }
    }

    /// The span of the token about to be consumed, or a dummy span at the end of
    /// input.
    // Wired into the AST nodes when `Expr` and `Stmt` start carrying a span.
    #[allow(dead_code)]
    pub(crate) fn current_span(&self) -> Span {
        self.token_ranges
            .get(self.pos)
            .cloned()
            .map_or(Span::DUMMY, Span::from)
    }

    /// The range of the token the parser is sitting on, or `None` when there is
    /// nothing real to point at.
    ///
    /// `None` covers end of input and a parser built by [`Parser::new`], whose
    /// ranges are all dummy: a caret at byte zero is worse than no caret,
    /// because it points confidently at the wrong place.
    fn failure_span(&self) -> Option<Range<usize>> {
        let range = self.token_ranges.get(self.pos)?;
        (!Span::from(range.clone()).is_dummy()).then(|| range.clone())
    }

    /// Records a plain parse error together with the token it tripped on, and
    /// returns the message so the caller can keep returning `Err(String)`.
    ///
    /// The span has to be taken *here*, where the error is born, and not later
    /// where it surfaces. Anchoring centrally on wherever the parser happened
    /// to stop was tried first and produced a caret that disagreed with its own
    /// message: `const p = { a: 1, : 2 };` reported `found Colon` with the
    /// caret under the `2`, because a speculative branch had already moved past
    /// the colon by the time the error reached the top. A caret that contradicts
    /// the sentence above it is worse than no caret — the reader trusts the
    /// caret.
    ///
    /// Stashing in `pending_error` also gets backtracking right for free: a
    /// `Mark` restores this field, so an error from a branch the parser
    /// abandoned cannot survive to describe a later, unrelated failure.
    /// The *first* error of a failing parse wins, which is what keeps the span
    /// and the message describing the same token. The `String` that reaches the
    /// top is the one propagated by `?` from the innermost failure; a later
    /// `fail` on the way out would overwrite the span while leaving that message
    /// untouched, and the caret would then point somewhere the sentence never
    /// mentioned. Errors from branches the parser abandons do not linger here:
    /// a `Mark` restores this field on rollback.
    fn fail(&mut self, message: String) -> String {
        let span = self.failure_span();
        self.stash_plain(message, span)
    }

    /// [`Parser::fail`] for a helper that matched on `advance()` rather than
    /// `peek()`: the offending token is already consumed, so the anchor is the
    /// token behind the cursor, not the one under it. Getting this wrong is not
    /// cosmetic — it moves the caret one token to the right of what the message
    /// names.
    fn fail_consumed(&mut self, message: String) -> String {
        let span = self.previous_span();
        let span = (!span.is_dummy()).then(|| span.to_range());
        self.stash_plain(message, span)
    }

    fn stash_plain(&mut self, message: String, span: Option<Range<usize>>) -> String {
        if self.pending_error.is_none() {
            self.pending_error = Some(ParseError {
                message: message.clone(),
                code: None,
                span,
                help: Vec::new(),
                at_end_of_input: self.at_end_of_input(),
            });
        }
        message
    }

    fn stash_array_pattern_error(
        &mut self,
        code: &'static str,
        message: impl Into<String>,
        span: Span,
        help: impl Into<String>,
    ) -> String {
        let message = message.into();
        self.pending_error = Some(ParseError {
            message: message.clone(),
            code: Some(code),
            span: (!span.is_dummy()).then(|| span.to_range()),
            help: vec![help.into()],
            at_end_of_input: false,
        });
        message
    }

    /// Whether the cursor has run past the last token, which is what "the input
    /// is an incomplete prefix" means structurally.
    fn at_end_of_input(&self) -> bool {
        self.pos >= self.tokens.len()
    }

    /// The span of the token just consumed. A node that ends on the token the
    /// parser has already moved past closes its span here.
    #[allow(dead_code)]
    pub(crate) fn previous_span(&self) -> Span {
        self.pos
            .checked_sub(1)
            .and_then(|index| self.token_ranges.get(index))
            .cloned()
            .map_or(Span::DUMMY, Span::from)
    }

    /// Opens a span at the current token. Pair it with [`Parser::finish_span`],
    /// which closes it on the last token the node consumed, so the node covers
    /// exactly the text it was built from.
    #[allow(dead_code)]
    pub(crate) fn start_span(&self) -> Span {
        self.current_span()
    }

    /// Closes a span opened by [`Parser::start_span`], covering every token the
    /// node consumed.
    #[allow(dead_code)]
    pub(crate) fn finish_span(&self, start: Span) -> Span {
        start.join(self.previous_span())
    }

    /// Builds an expression node whose span runs from `start`, the node's first
    /// token, to the last token the parser consumed for it.
    fn spanned(&self, kind: ExprKind, start: Span) -> Expr {
        Expr::new(kind, self.finish_span(start))
    }

    /// Increments the recursion depth, returning an error when it exceeds
    /// `MAX_RECURSION_DEPTH`. Callers pair this with a matching `self.depth -= 1`
    /// on the success path; error paths abort the whole parse, so the counter is
    /// not restored there.
    fn enter_recursion(&mut self, what: &str) -> Result<(), String> {
        self.depth += 1;
        if self.depth > MAX_RECURSION_DEPTH {
            return Err(format!("{what} is nested too deeply"));
        }
        Ok(())
    }

    /// Reads the name of a declaration, rejecting reserved keywords.
    ///
    /// A reserved word in identifier position (an active keyword such as
    /// `interface`, or a word reserved for a future feature such as `and`)
    /// produces an `E0003` diagnostic pointing at the offending token. The
    /// structured diagnostic is stashed in `pending_error`; the returned `Err`
    /// carries the same message so the normal `?` propagation still works.
    fn expect_binding_ident(&mut self, kind: BindingKind) -> Result<String, String> {
        let span = self.token_ranges.get(self.pos).cloned();
        match self.peek().cloned() {
            Some(Token::Ident(name)) if crate::keywords::is_reserved_future(&name) => {
                self.advance();
                Err(self.stash_reserved_error(&name, crate::keywords::ReservedKind::Future, span))
            }
            Some(Token::Ident(name)) if crate::keywords::is_ambient_builtin(&name) => {
                self.advance();
                Err(self.stash_reserved_error(&name, crate::keywords::ReservedKind::Builtin, span))
            }
            Some(Token::Ident(name)) => {
                self.advance();
                Ok(name)
            }
            // `at` is a contextual keyword: it introduces behavior-interface
            // targets, but remains available as an ordinary binding name.
            Some(Token::At) => {
                self.advance();
                Ok("at".to_string())
            }
            Some(ref token) if keyword_as_name(token).is_some() => {
                let name = keyword_as_name(token).unwrap().to_string();
                self.advance();
                Err(self.stash_reserved_error(&name, crate::keywords::ReservedKind::Active, span))
            }
            other => {
                self.advance();
                Err(format!(
                    "Expected {} name, found {}",
                    kind.label(),
                    found(&other)
                ))
            }
        }
    }

    /// Records a reserved-keyword diagnostic (`E0003`) in `pending_error` and
    /// returns its message for plain-`String` propagation.
    fn stash_reserved_error(
        &mut self,
        name: &str,
        kind: crate::keywords::ReservedKind,
        span: Option<Range<usize>>,
    ) -> String {
        let message = match kind {
            crate::keywords::ReservedKind::Active => format!(
                "`{name}` is a reserved keyword in tyrus and cannot be used as an identifier"
            ),
            crate::keywords::ReservedKind::Future => format!(
                "`{name}` is reserved for future use in tyrus and cannot be used as an identifier"
            ),
            crate::keywords::ReservedKind::Builtin => {
                format!("`{name}` is an ambient builtin in tyrus and cannot be redeclared")
            }
        };
        let help = match crate::keywords::reserved_kind(name) {
            Some(crate::keywords::ReservedKind::Builtin) => format!(
                "rename `{name}` to an identifier that does not collide with a builtin function"
            ),
            _ => format!("rename `{name}` to an identifier that is not a reserved keyword"),
        };
        self.pending_error = Some(ParseError {
            message: message.clone(),
            code: Some("E0003"),
            span,
            help: vec![help],
            at_end_of_input: false,
        });
        message
    }

    /// Rejects a name already consumed as an `Ident` when it is reserved for a
    /// future feature or is an ambient builtin. Active keywords never reach
    /// here (they do not lex as `Ident`).
    fn reject_reserved_name(
        &mut self,
        name: &str,
        span: Option<Range<usize>>,
    ) -> Result<(), String> {
        if crate::keywords::is_reserved_future(name) {
            return Err(self.stash_reserved_error(
                name,
                crate::keywords::ReservedKind::Future,
                span,
            ));
        }
        if crate::keywords::is_ambient_builtin(name) {
            return Err(self.stash_reserved_error(
                name,
                crate::keywords::ReservedKind::Builtin,
                span,
            ));
        }
        Ok(())
    }

    fn stash_await_missing_expression_error(&mut self, span: Option<Range<usize>>) -> String {
        let message = "`await` must be followed by an expression".to_string();
        self.pending_error = Some(ParseError {
            message: message.clone(),
            code: Some("async-await-missing-expression"),
            span,
            help: vec!["write an expression after `await` or remove `await`".to_string()],
            // A trailing `await` at the very end of a REPL line is an
            // incomplete prefix, not a mistake: the next line may complete it.
            at_end_of_input: self.at_end_of_input(),
        });
        message
    }

    fn can_start_unary_expression(token: &Token) -> bool {
        matches!(
            token,
            Token::PlusPlus
                | Token::MinusMinus
                | Token::Bang
                | Token::Minus
                | Token::Plus
                | Token::Tilde
                | Token::Await
                | Token::Ampersand
                | Token::StringLit(_)
                | Token::RegexLit(_)
                | Token::TemplateLit(_)
                | Token::IntLit(_)
                | Token::IntOverflowLit(_)
                | Token::FloatLit(_)
                | Token::SpecialFloatLit(_)
                | Token::FloatOverflowLit
                | Token::True
                | Token::False
                | Token::Null
                | Token::None
                | Token::Percent
                | Token::Typeof
                | Token::Function
                | Token::Async
                | Token::Comptime
                | Token::LBrace
                | Token::LBracket
                | Token::LParen
                | Token::Ident(_)
                | Token::TyI8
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
                | Token::If
        )
    }

    pub fn position(&self) -> usize {
        self.pos.min(self.tokens.len().saturating_sub(1))
    }

    /// Snapshots the current position for a speculative parse.
    fn mark(&self) -> Mark {
        Mark {
            pos: self.pos,
            pending_error: self.pending_error.clone(),
        }
    }

    /// Restores a snapshot, discarding any error stashed during the abandoned
    /// speculative branch.
    fn reset(&mut self, mark: Mark) {
        self.pos = mark.pos;
        self.pending_error = mark.pending_error;
    }

    // ── Helpers ──────────────────────────────────────────────────────────────

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    pub(crate) fn is_at_end(&self) -> bool {
        self.pos >= self.tokens.len()
    }

    fn peek2(&self) -> Option<&Token> {
        self.tokens.get(self.pos + 1)
    }

    /// Whether the `(` or `<` that follows the `=` of a binding opens an arrow
    /// signature rather than a parenthesized value. Both start the same way, and
    /// only the token after the matching `)` tells them apart: `=>`, or the `:` of
    /// a return type. Deciding by attempting the parse instead would either reject
    /// `const v = (1 + 2);` or, on backtracking, discard the diagnostics a real
    /// arrow body produced.
    fn arrow_signature_follows_eq(&self) -> bool {
        self.arrow_signature_at(self.pos + 1)
    }

    /// Whether an arrow-function signature starts at `index`. `export default`
    /// needs this at the current token, where there is no preceding `=`.
    fn arrow_signature_at(&self, start: usize) -> bool {
        let mut index = start;
        match self.tokens.get(index) {
            Some(Token::Lt) => return true,
            Some(Token::LParen) => {}
            _ => return false,
        }
        let mut depth = 0usize;
        while let Some(token) = self.tokens.get(index) {
            match token {
                Token::LParen => depth += 1,
                Token::RParen => {
                    depth -= 1;
                    if depth == 0 {
                        return matches!(
                            self.tokens.get(index + 1),
                            Some(Token::Arrow) | Some(Token::Colon)
                        );
                    }
                }
                _ => {}
            }
            index += 1;
        }
        false
    }

    fn advance(&mut self) -> Option<&Token> {
        let t = self.tokens.get(self.pos);
        self.pos += 1;
        t
    }

    fn token_start(&self, index: usize) -> usize {
        self.token_ranges
            .get(index)
            .map(|range| range.start)
            .unwrap_or(index)
    }

    fn token_end(&self, index: usize) -> usize {
        self.token_ranges
            .get(index)
            .map(|range| range.end)
            .unwrap_or(index)
    }

    fn previous_token_end(&self) -> usize {
        self.pos
            .checked_sub(1)
            .map(|index| self.token_end(index))
            .unwrap_or(0)
    }

    fn expect(&mut self, expected: &Token) -> Result<(), String> {
        match self.peek() {
            Some(t) if t == expected => {
                self.advance();
                Ok(())
            }
            Some(t) => {
                let message = format!("Expected {expected:?}, found {t:?}");
                Err(self.fail(message))
            }
            None => {
                let message = format!("Expected {expected:?}, found end of file");
                Err(self.fail(message))
            }
        }
    }

    fn skip_semicolon(&mut self) {
        if matches!(self.peek(), Some(Token::Semicolon)) {
            self.advance();
        }
    }

    // ── Type parsing ─────────────────────────────────────────────────────────

    fn parse_type(&mut self) -> Result<Type, String> {
        self.enter_recursion("type")?;
        let result = self.parse_type_flagged(true);
        self.depth -= 1;
        result
    }

    /// `allow_optional` is false only while parsing a conditional type's
    /// `extends` clause, where a trailing `?` opens the conditional's true branch
    /// instead of marking the bound type optional.
    fn parse_type_flagged(&mut self, allow_optional: bool) -> Result<Type, String> {
        if matches!(self.peek(), Some(Token::Readonly)) {
            self.advance();
            let inner = self.parse_type()?;
            return Ok(Type::Readonly(Box::new(inner)));
        }

        // keyof T — the union of a type's property-name literals.
        if matches!(self.peek(), Some(Token::Ident(name)) if name == "keyof") {
            self.advance();
            let inner = self.parse_type()?;
            return Ok(Type::KeyOf(Box::new(inner)));
        }

        // infer R — an inference variable inside a conditional's extends clause.
        if matches!(self.peek(), Some(Token::Ident(name)) if name == "infer") {
            self.advance();
            let name = match self.advance() {
                Some(Token::Ident(variable)) => variable.clone(),
                other => {
                    return Err(format!(
                        "expected an inference variable name after `infer`, found {}",
                        found(&other)
                    ));
                }
            };
            return Ok(Type::InferVar(name));
        }

        // (T1, T2) => Ret — parameters may be named (`(x: i32) => i32`), matching
        // TypeScript; the names are documentary and only the types are kept.
        if matches!(self.peek(), Some(Token::LParen)) {
            self.advance();
            let mut params = Vec::new();
            // Whether anything in the parentheses could only belong to a
            // parameter list — a name or a rest marker. `(T)` without either is
            // ambiguous until the token after `)` decides it.
            let mut parameter_list_only = false;
            while !matches!(self.peek(), Some(Token::RParen) | None) {
                // Optional rest marker: `(...args: i32[]) => void`.
                if matches!(self.peek(), Some(Token::Ellipsis)) {
                    self.advance();
                    parameter_list_only = true;
                }
                // Optional parameter name: `name:` or `name?:`. Requires the
                // colon so an optional type name like `(Foo?) => R` is not
                // mistaken for a named parameter.
                let named = matches!(self.peek(), Some(Token::Ident(_)))
                    && (matches!(self.peek2(), Some(Token::Colon))
                        || (matches!(self.peek2(), Some(Token::Question))
                            && matches!(self.tokens.get(self.pos + 2), Some(Token::Colon))));
                if named {
                    parameter_list_only = true;
                    self.advance(); // parameter name
                    if matches!(self.peek(), Some(Token::Question)) {
                        self.advance();
                    }
                    self.expect(&Token::Colon)?;
                }
                params.push(self.parse_type()?);
                if matches!(self.peek(), Some(Token::Comma)) {
                    self.advance();
                } else {
                    break;
                }
            }
            self.expect(&Token::RParen)?;
            // No arrow after `)`: the parentheses were grouping a type, not
            // listing parameters. `((n: i32) => i32)[]` is the shape that
            // needs this — the grammar saw `)` followed by `[` and demanded the
            // arrow of a function type, so an array of function type could only
            // be written through an alias. One unnamed entry and no rest marker
            // is what makes the group unambiguous.
            if !matches!(self.peek(), Some(Token::Arrow))
                && params.len() == 1
                && !parameter_list_only
            {
                let mut grouped = params.pop().expect("length checked above");
                let mut array_depth = 0;
                while matches!(self.peek(), Some(Token::LBracket)) {
                    array_depth += 1;
                    if array_depth > MAX_RECURSION_DEPTH {
                        return Err("type is nested too deeply".to_string());
                    }
                    self.advance();
                    self.expect(&Token::RBracket)?;
                    grouped = Type::Array(Box::new(grouped));
                }
                if allow_optional && matches!(self.peek(), Some(Token::Question)) {
                    self.advance();
                    grouped = Type::Optional(Box::new(grouped));
                }
                return Ok(grouped);
            }
            self.expect(&Token::Arrow)?;
            let ret = self.parse_type()?;
            let function = Type::Function {
                params,
                ret: Box::new(ret),
            };
            // `(path: string) => string throws FsError`: what the function may
            // throw is part of its type, the way it is part of a declaration.
            if matches!(self.peek(), Some(Token::Throws)) {
                self.advance();
                let effects = match self.parse_type()? {
                    Type::Union(effects) => effects,
                    effect => vec![effect],
                };
                return Ok(Type::Throws {
                    function: Box::new(function),
                    effects,
                });
            }
            return Ok(function);
        }

        // &mut T or &T
        if matches!(self.peek(), Some(Token::Ampersand)) {
            self.advance();
            if matches!(self.peek(), Some(Token::Ident(s)) if s == "mut") {
                self.advance();
                let inner = self.parse_type()?;
                return Ok(Type::MutRef(Box::new(inner)));
            }
            let inner = self.parse_type()?;
            return Ok(Type::Ref(Box::new(inner)));
        }

        let mut base = if matches!(self.peek(), Some(Token::LBrace)) {
            self.parse_inline_object_type()?
        } else if matches!(self.peek(), Some(Token::LBracket)) {
            self.parse_tuple_type()?
        } else if matches!(self.peek(), Some(Token::Ident(name)) if name == "Array") {
            self.advance();
            self.expect(&Token::Lt)?;
            let element = self.parse_type()?;
            self.expect_gt()?;
            Type::Array(Box::new(element))
        } else {
            self.parse_base_type()?
        };

        // `T[][]...` builds a nested type iteratively; cap the depth so an
        // adversarial `i32[]` repeated thousands of times cannot build a type
        // that overflows the stack when it is later dropped.
        let mut array_depth = 0;
        while matches!(self.peek(), Some(Token::LBracket)) {
            array_depth += 1;
            if array_depth > MAX_RECURSION_DEPTH {
                return Err("type is nested too deeply".to_string());
            }
            self.advance();
            self.expect(&Token::RBracket)?;
            base = Type::Array(Box::new(base));
        }

        // T?  (skipped in a conditional bound, where `?` is the separator)
        if allow_optional && matches!(self.peek(), Some(Token::Question)) {
            self.advance();
            base = Type::Optional(Box::new(base));
        }

        // Union: A | B | C (without leading pipe)
        if matches!(self.peek(), Some(Token::Pipe)) {
            let mut variants = vec![base];
            while matches!(self.peek(), Some(Token::Pipe)) {
                self.advance();
                if !matches!(self.peek(), Some(Token::Pipe) | None)
                    && !matches!(self.peek(), Some(Token::RBrace) | Some(Token::Semicolon))
                {
                    let next = self.parse_type()?;
                    // Flatten nested unions (from recursive parse_type calls)
                    if let Type::Union(inner) = next {
                        variants.extend(inner);
                    } else {
                        variants.push(next);
                    }
                }
            }
            base = Type::Union(variants);
        }

        // Conditional type: `check extends bound ? then : otherwise`.
        if matches!(self.peek(), Some(Token::Extends)) {
            self.advance();
            let bound = self.parse_type_flagged(false)?;
            self.expect(&Token::Question)?;
            let then = self.parse_type()?;
            self.expect(&Token::Colon)?;
            let otherwise = self.parse_type()?;
            base = Type::Conditional {
                check: Box::new(base),
                bound: Box::new(bound),
                then: Box::new(then),
                otherwise: Box::new(otherwise),
            };
        }

        Ok(base)
    }

    /// Consumes a `>` that closes a type-argument list, splitting a `>>` / `>>>`
    /// token (from nested generics like `Box<Array<T>>`) into its leading `>`.
    fn expect_gt(&mut self) -> Result<(), String> {
        match self.peek() {
            Some(Token::Gt) => {
                self.advance();
                Ok(())
            }
            Some(Token::Shr) => {
                self.tokens[self.pos] = Token::Gt;
                Ok(())
            }
            Some(Token::UShr) => {
                self.tokens[self.pos] = Token::Shr;
                Ok(())
            }
            other => Err(format!("Expected `>`, found {}", found(&other))),
        }
    }

    /// Parses a `<T, U, ...>` type-argument list (the opening `<` included).
    fn parse_type_arguments(&mut self) -> Result<Vec<Type>, String> {
        self.expect(&Token::Lt)?;
        let mut args = Vec::new();
        while !matches!(
            self.peek(),
            Some(Token::Gt) | Some(Token::Shr) | Some(Token::UShr) | None
        ) {
            args.push(self.parse_type()?);
            if matches!(self.peek(), Some(Token::Comma)) {
                self.advance();
            } else {
                break;
            }
        }
        self.expect_gt()?;
        Ok(args)
    }

    fn parse_tuple_type(&mut self) -> Result<Type, String> {
        self.expect(&Token::LBracket)?;
        let mut elements = Vec::new();
        while !matches!(self.peek(), Some(Token::RBracket) | None) {
            elements.push(self.parse_type()?);
            if matches!(self.peek(), Some(Token::Comma)) {
                self.advance();
            } else {
                break;
            }
        }
        self.expect(&Token::RBracket)?;
        Ok(Type::Tuple(elements))
    }

    fn parse_inline_object_type(&mut self) -> Result<Type, String> {
        self.expect(&Token::LBrace)?;
        let mut fields = Vec::new();
        while !matches!(self.peek(), Some(Token::RBrace) | None) {
            // The field's span opens on its first token, which is the first
            // decorator when it has one, so a validator failure anchors on the
            // whole field.
            let field_start = self.start_span();
            let decorators = self.parse_decorators()?;
            let readonly = matches!(self.peek(), Some(Token::Readonly));
            if readonly {
                self.advance();
            }
            let field_name = match self.advance() {
                Some(Token::Ident(name)) => name.clone(),
                other => return Err(format!("Expected field name, found {}", found(&other))),
            };
            let optional = if matches!(self.peek(), Some(Token::Question)) {
                self.advance();
                true
            } else {
                false
            };
            self.expect(&Token::Colon)?;
            let ty = self.parse_type()?;
            let span = self.finish_span(field_start);
            self.skip_semicolon();
            if matches!(self.peek(), Some(Token::Comma)) {
                self.advance();
            }
            fields.push(Field {
                name: field_name,
                ty,
                readonly,
                optional,
                decorators,
                span,
            });
        }
        self.expect(&Token::RBrace)?;
        Ok(Type::Object(fields))
    }

    pub(crate) fn parse_decorators(&mut self) -> Result<Vec<ValidatorDecorator>, String> {
        let mut decorators = Vec::new();
        while matches!(self.peek(), Some(Token::AtSign)) {
            // The span opens on the `@`, so a diagnostic about the decorator
            // covers the whole decorator and not just its name.
            let decorator_start = self.start_span();
            self.advance();
            let name = match self.advance() {
                Some(Token::Ident(name)) => name.clone(),
                Some(Token::In) => "in".to_string(),
                other => {
                    return Err(format!(
                        "Expected validator name after `@`, found {}",
                        found(&other)
                    ));
                }
            };
            let (args, argument_ranges) = if matches!(self.peek(), Some(Token::LParen)) {
                self.advance();
                self.parse_args_with_ranges()?
            } else {
                (Vec::new(), Vec::new())
            };
            decorators.push(ValidatorDecorator {
                name,
                args,
                argument_ranges,
                span: self.finish_span(decorator_start),
            });
        }
        Ok(decorators)
    }

    /// Parse the initializer of a variable declaration after its type. A present
    /// `= expr` yields `Some(expr)`. An absent initializer (`let x: T;`) yields
    /// `None` for deferred initialization, which is only allowed for `let` — a
    /// `const` must be initialized at its declaration.
    /// Parse the type annotation of a variable declaration. The `: Type` is
    /// optional when an initializer (`= value`) follows: the type is then
    /// inferred and recorded as `Type::Infer`. A declaration without both an
    /// annotation and an initializer (e.g. `let x;`) cannot be inferred and is
    /// rejected.
    /// Consumes the `readonly` that qualifies a `readonly const` binding.
    ///
    /// Only a `readonly` immediately followed by `const` or `let` is a binding
    /// qualifier; anywhere else the keyword still belongs to a type position
    /// (`x: readonly i32[]`), so this leaves the cursor untouched.
    fn consume_readonly_binding_prefix(&mut self) -> Result<bool, String> {
        if matches!(self.peek(), Some(Token::Readonly))
            && matches!(self.peek2(), Some(Token::Const) | Some(Token::Let))
        {
            self.advance();
            return Ok(true);
        }
        Ok(false)
    }

    /// Rejects `const readonly` with the fix instead of letting `readonly` reach
    /// the binding-name parser, which would report it as a reserved identifier
    /// and say nothing about the order being the whole problem.
    fn reject_trailing_readonly_binding_prefix(&mut self) -> Result<(), String> {
        if matches!(self.peek(), Some(Token::Readonly)) {
            return Err(READONLY_ORDER_MESSAGE.to_string());
        }
        Ok(())
    }

    fn parse_var_decl_type(&mut self) -> Result<Type, String> {
        if matches!(self.peek(), Some(Token::Colon)) {
            self.advance();
            return self.parse_type();
        }
        if matches!(self.peek(), Some(Token::Eq)) {
            return Ok(Type::Infer);
        }
        Err(
            "type annotation required: a declaration without an initializer cannot be inferred"
                .to_string(),
        )
    }

    fn parse_var_decl_value(
        &mut self,
        mutable: bool,
    ) -> Result<(Option<Expr>, Option<OnFail>), String> {
        if matches!(self.peek(), Some(Token::Eq)) {
            self.advance();
            let value = self.parse_expr()?;
            let onfail = self.parse_onfail()?;
            return Ok((Some(value), onfail));
        }
        if !mutable {
            return Err(
                "`const` must be initialized; use `let` for deferred initialization, or add `= value`"
                    .to_string(),
            );
        }
        Ok((None, None))
    }

    fn parse_onfail(&mut self) -> Result<Option<OnFail>, String> {
        if !matches!(self.peek(), Some(Token::OnFail)) {
            return Ok(None);
        }

        let start = self.start_span();
        self.advance();
        let handler = if matches!(self.peek(), Some(Token::LBrace)) {
            OnFailHandler::Block(self.parse_block()?)
        } else {
            OnFailHandler::Expr(self.parse_expr()?)
        };

        Ok(Some(OnFail {
            handler,
            span: self.finish_span(start),
        }))
    }

    fn parse_base_type(&mut self) -> Result<Type, String> {
        let __start = self.start_span();
        match self.advance() {
            Some(Token::TyI8) => Ok(Type::I8),
            Some(Token::TyI16) => Ok(Type::I16),
            Some(Token::TyI32) => Ok(Type::I32),
            Some(Token::TyI64) => Ok(Type::I64),
            Some(Token::TyI128) => Ok(Type::I128),
            Some(Token::TyIsize) => Ok(Type::Isize),
            Some(Token::TyU8) => Ok(Type::U8),
            Some(Token::TyU16) => Ok(Type::U16),
            Some(Token::TyU32) => Ok(Type::U32),
            Some(Token::TyU64) => Ok(Type::U64),
            Some(Token::TyU128) => Ok(Type::U128),
            Some(Token::TyUsize) => Ok(Type::Usize),
            Some(Token::TyF32) => Ok(Type::F32),
            Some(Token::TyF64) => Ok(Type::F64),
            Some(Token::TyF128) => Ok(Type::F128),
            Some(Token::TyDecimal) => Ok(Type::Decimal),
            Some(Token::TyChar) => Ok(Type::Char),
            Some(Token::TyBool) => Ok(Type::Bool),
            Some(Token::TyString) => Ok(Type::Str),
            Some(Token::TyVoid) => Ok(Type::Void),
            Some(Token::TyUnknown) => Ok(Type::Unknown),
            Some(Token::TyNever) => Ok(Type::Never),
            Some(Token::StringLit(s)) => Ok(Type::Lit(Box::new(
                ExprKind::StrLit(s.clone()).spanned(self.finish_span(__start)),
            ))),
            Some(Token::IntLit(n)) => Ok(Type::Lit(Box::new(
                ExprKind::IntLit(*n).spanned(self.finish_span(__start)),
            ))),
            Some(Token::FloatLit(n)) => Ok(Type::Lit(Box::new(
                ExprKind::FloatLit(n.clone()).spanned(self.finish_span(__start)),
            ))),
            Some(Token::SpecialFloatLit(n)) => Ok(Type::Lit(Box::new(
                ExprKind::FloatLit(n.clone()).spanned(self.finish_span(__start)),
            ))),
            Some(Token::True) => Ok(Type::Lit(Box::new(
                ExprKind::BoolLit(true).spanned(self.finish_span(__start)),
            ))),
            Some(Token::False) => Ok(Type::Lit(Box::new(
                ExprKind::BoolLit(false).spanned(self.finish_span(__start)),
            ))),
            Some(Token::Null) => Err(
                "`null` is not a type; use `T?` to make a type nullable (e.g. `string?`)"
                    .to_string(),
            ),
            Some(Token::Typeof) => {
                let expr = self.parse_expr()?;
                Ok(Type::TypeQuery(Box::new(expr)))
            }
            Some(Token::Ident(name)) => {
                let name = name.clone();
                if matches!(self.peek(), Some(Token::Lt)) {
                    // Generic type application: `Name<Arg, ...>`.
                    let args = self.parse_type_arguments()?;
                    return Ok(Type::Apply { name, args });
                }
                if name == "Regex" {
                    Ok(Type::Regex)
                } else if self
                    .type_parameter_scopes
                    .iter()
                    .rev()
                    .any(|scope| scope.contains(&name))
                {
                    Ok(Type::Generic(name))
                } else {
                    Ok(Type::Named(name))
                }
            }
            Some(t) => {
                let message = format!("Expected type, found {t:?}");
                Err(self.fail_consumed(message))
            }
            None => {
                let message = "Expected type, found end of file".to_string();
                Err(self.fail(message))
            }
        }
    }

    // ── Program ──────────────────────────────────────────────────────────────

    pub fn parse_program(&mut self) -> Result<Program, ParseError> {
        // Run the recursive descent on a dedicated large stack so that deeply
        // nested input trips the `MAX_RECURSION_DEPTH` guard with a clean error
        // instead of exhausting the caller's (often 2 MiB) stack first. Each
        // nesting level walks the full precedence chain (~15 frames), so on a
        // small stack a pathological input overflows around depth 30 — before
        // the depth-32 guard can fire. A 64 MiB stack keeps the logical guard
        // authoritative, mirroring how rustc and tsc parse on an oversized
        // stack. The scoped thread borrows `self` and is joined before returning.
        const PARSER_STACK_SIZE: usize = 64 * 1024 * 1024;
        std::thread::scope(|scope| {
            std::thread::Builder::new()
                .name("tyrus-parser".into())
                .stack_size(PARSER_STACK_SIZE)
                .spawn_scoped(scope, move || {
                    self.parse_program_inner().map_err(|message| {
                        // Prefer the diagnostic stashed where the error was
                        // born — `E0003` from a binding helper, or a plain one
                        // anchored by `fail`.
                        //
                        // A plain stash is only used when its message is the
                        // one that actually propagated. That check is what
                        // makes the caret trustworthy: a speculative branch can
                        // stash an error, fail, and be rolled back by a path
                        // that does not restore this field, leaving a span from
                        // one failure attached to the message of another. The
                        // symptom was `Expected type, found Eq` with the caret
                        // under the `2` of `const z: = 2;`. When they disagree
                        // the span is dropped rather than published, because a
                        // caret pointing at a token the sentence never mentions
                        // is worse than no caret at all.
                        //
                        // `E0003` is exempt: those are stashed with the span of
                        // the name they name, and carry a code the plain path
                        // never sets.
                        let mut error = match self.pending_error.take() {
                            Some(stashed)
                                if stashed.code.is_some() || stashed.message == message =>
                            {
                                stashed
                            }
                            _ => ParseError::new(message),
                        };
                        // Answered here as well as in `stash_plain`, so the
                        // flag is right for every error rather than only for
                        // the helpers already moved onto `fail`. A helper that
                        // returns a bare `String` still gets a truthful answer,
                        // because the cursor is a fact about the parser, not
                        // about which helper happened to fail.
                        error.at_end_of_input |= self.at_end_of_input();
                        error
                    })
                })
                .expect("failed to spawn the tyrus parser thread")
                .join()
                .unwrap_or_else(|payload| std::panic::resume_unwind(payload))
        })
    }

    fn parse_program_inner(&mut self) -> Result<Program, String> {
        let __stmt_start = self.start_span();
        // Cap the total input so a pathologically large file cannot exhaust
        // memory/CPU building an enormous AST (a DoS control). This is a coarse
        // bound; it does not by itself prevent a deep left-nested chain from
        // overflowing the stack on drop (that needs an iterative drop).
        if self.tokens.len() > MAX_TOKENS {
            return Err(format!(
                "input is too large: {} tokens (limit {MAX_TOKENS})",
                self.tokens.len()
            ));
        }
        let mut items = vec![];
        let mut imports = vec![];
        let mut exports = vec![];
        let mut tests = vec![];

        while self.peek().is_some() {
            if matches!(self.peek(), Some(Token::Import)) {
                imports.push(self.parse_import()?);
                continue;
            }
            // `@test` marks the following top-level function as a test.
            let is_test = if matches!(self.peek(), Some(Token::AtSign)) {
                self.advance();
                match self.advance() {
                    Some(Token::Ident(name)) if name == "test" => true,
                    other => {
                        return Err(format!(
                            "Expected `@test` before a top-level declaration, found {}",
                            found(&other)
                        ));
                    }
                }
            } else {
                false
            };
            let mut exported = false;
            // `export default` names the reserved `default` key; any other
            // `export` either introduces a declaration or is a clause.
            let mut default_export_span = None;
            if matches!(self.peek(), Some(Token::Export)) {
                let export_start = self.start_span();
                self.advance();
                if is_test {
                    return Err("`@test` functions cannot be exported".to_string());
                }
                if let Some(clause) = self.parse_export_clause()? {
                    exports.extend(clause);
                    continue;
                }
                if matches!(self.peek(), Some(Token::Default)) {
                    self.advance();
                    default_export_span = Some(self.finish_span(export_start));
                } else {
                    exported = true;
                }
            }

            if let Some(span) = default_export_span {
                // A bare identifier exports an existing binding; anything else
                // is bound to a synthetic const first, which is what makes
                // `export default () => {}` and `export default 42` work.
                if matches!(self.peek(), Some(Token::Ident(_)))
                    && matches!(self.peek2(), Some(Token::Semicolon) | None)
                {
                    let local = match self.advance() {
                        Some(Token::Ident(name)) => name.clone(),
                        other => {
                            return Err(format!("Expected exported name, found {}", found(&other)));
                        }
                    };
                    self.skip_semicolon();
                    exports.push(ExportDecl::Named {
                        exported: DEFAULT_EXPORT.to_string(),
                        local,
                        inline: false,
                        span,
                    });
                    continue;
                }
                // `export default function name() {}` / `export default const x = ...`
                if matches!(
                    self.peek(),
                    Some(Token::Function)
                        | Some(Token::Const)
                        | Some(Token::Let)
                        | Some(Token::Async)
                        | Some(Token::Comptime)
                ) {
                    let item = self.parse_item()?;
                    let name = match &item {
                        Item::FnDecl { name, .. }
                        | Item::Stmt(Stmt {
                            kind: StmtKind::VarDecl { name, .. },
                            ..
                        }) => name.clone(),
                        _ => {
                            return Err(
                                "`export default` must be followed by an expression or a named declaration"
                                    .to_string(),
                            )
                        }
                    };
                    items.push(item);
                    exports.push(ExportDecl::Named {
                        exported: DEFAULT_EXPORT.to_string(),
                        local: name,
                        inline: true,
                        span,
                    });
                    continue;
                }
                // An anonymous arrow becomes a real function declaration under a
                // synthetic name, so its exported type comes from its own
                // signature rather than from inference over a nameless binding.
                if self.arrow_signature_at(self.pos) {
                    let local = format!("__tyrus_default_export_{}", items.len());
                    let (type_params, params, ret_type, throws, body) =
                        self.parse_arrow_fn_parts()?;
                    self.skip_semicolon();
                    items.push(Item::FnDecl {
                        name: local.clone(),
                        is_async: false,
                        is_comptime: false,
                        type_params,
                        params,
                        ret_type,
                        throws,
                        body,
                        span,
                    });
                    exports.push(ExportDecl::Named {
                        exported: DEFAULT_EXPORT.to_string(),
                        local,
                        inline: true,
                        span,
                    });
                    continue;
                }
                // Any other expression would export a binding with no name in
                // the source, which leaves importers with an uninferred type.
                // Requiring a name keeps the exported type observable.
                return Err(
                    "`export default` needs a named declaration or a function; bind the value first with `const name = ...;` and write `export default name;`"
                        .to_string(),
                );
            }

            let item = self.parse_item()?;
            if is_test {
                match &item {
                    Item::FnDecl { name, .. }
                    | Item::Stmt(Stmt {
                        kind: StmtKind::VarDecl { name, .. },
                        ..
                    }) => {
                        tests.push(name.clone());
                    }
                    _ => {
                        return Err(
                            "`@test` must be followed by a function declaration".to_string()
                        );
                    }
                }
            }
            if exported {
                let name = match &item {
                    Item::InterfaceDecl { name, .. }
                    | Item::BehaviorInterfaceDecl { name, .. }
                    | Item::FnDecl { name, .. }
                    | Item::TypeAlias { name, .. }
                    | Item::EnumDecl { name, .. }
                    | Item::Stmt(Stmt {
                        kind: StmtKind::VarDecl { name, .. },
                        ..
                    }) => name.clone(),
                    _ => {
                        return Err(
                            "`export` must be followed by a top-level declaration".to_string()
                        );
                    }
                };
                exports.push(ExportDecl::Named {
                    exported: name.clone(),
                    local: name,
                    inline: true,
                    span: item.span(),
                });
            }
            items.push(item);
        }

        Ok(Program {
            imports,
            exports,
            items,
            tests,
        })
    }

    fn parse_import(&mut self) -> Result<ImportDecl, String> {
        let start = self.start_span();
        self.expect(&Token::Import)?;
        let mut specifiers = Vec::new();

        // `import x from "./m"` and `import x, { a } from "./m"`. A default
        // import is a named import of the reserved `default` key, so the rest
        // of the pipeline needs no separate concept for it.
        if matches!(self.peek(), Some(Token::Ident(_))) {
            let local_start = self.start_span();
            let local = self.expect_binding_ident(BindingKind::Import)?;
            specifiers.push(ImportSpecifier {
                imported: DEFAULT_EXPORT.to_string(),
                local,
                kind: ImportKind::Default,
                span: self.finish_span(local_start),
            });
            if matches!(self.peek(), Some(Token::Comma)) {
                self.advance();
            } else {
                let source = self.parse_import_source()?;
                return Ok(ImportDecl {
                    source,
                    specifiers,
                    span: self.finish_span(start),
                });
            }
        }

        match self.peek() {
            // `import * as m from "./m"`.
            Some(Token::Star) => {
                let namespace_start = self.start_span();
                self.advance();
                self.expect(&Token::As)?;
                let local = self.expect_binding_ident(BindingKind::Import)?;
                specifiers.push(ImportSpecifier {
                    imported: String::new(),
                    local,
                    kind: ImportKind::Namespace,
                    span: self.finish_span(namespace_start),
                });
            }
            Some(Token::LBrace) => {
                self.advance();
                while !matches!(self.peek(), Some(Token::RBrace) | None) {
                    let specifier_start = self.start_span();
                    let imported_span = self.token_ranges.get(self.pos).cloned();
                    // `import { type X }` is an inline type-only import: `type`
                    // is a modifier, not the imported name.
                    let is_type_only = matches!(self.peek(), Some(Token::Type));
                    if is_type_only {
                        self.advance();
                    }
                    // `import { default as x }` is the explicit spelling of a
                    // default import, so `default` is accepted as a name here.
                    let imported = match self.advance() {
                        Some(Token::Ident(name)) => name.clone(),
                        Some(Token::Default) => DEFAULT_EXPORT.to_string(),
                        other => {
                            return Err(format!("Expected imported name, found {}", found(&other)));
                        }
                    };
                    let local = if matches!(self.peek(), Some(Token::As)) {
                        self.advance();
                        // The alias is a fresh binding in this module's scope.
                        self.expect_binding_ident(BindingKind::Import)?
                    } else if imported == DEFAULT_EXPORT {
                        return Err(
                            "`default` must be aliased: write `import { default as name } from ...` or `import name from ...`"
                                .to_string(),
                        );
                    } else {
                        // Without an alias the imported name becomes the local binding.
                        self.reject_reserved_name(&imported, imported_span)?;
                        imported.clone()
                    };
                    specifiers.push(ImportSpecifier {
                        imported,
                        local,
                        kind: if is_type_only {
                            ImportKind::Type
                        } else {
                            ImportKind::Named
                        },
                        span: self.finish_span(specifier_start),
                    });
                    if matches!(self.peek(), Some(Token::Comma)) {
                        self.advance();
                    } else {
                        break;
                    }
                }
                self.expect(&Token::RBrace)?;
            }
            other => {
                return Err(format!(
                    "Expected `{{`, an identifier or `*` after `import`, found {}",
                    found(&other)
                ));
            }
        }

        let source = self.parse_import_source()?;
        Ok(ImportDecl {
            source,
            specifiers,
            span: self.finish_span(start),
        })
    }

    fn parse_import_source(&mut self) -> Result<String, String> {
        self.expect(&Token::From)?;
        let source = match self.advance() {
            Some(Token::StringLit(source)) => source.clone(),
            other => return Err(format!("Expected module string, found {}", found(&other))),
        };
        self.skip_semicolon();
        Ok(source)
    }

    /// `export { a, b as c };`, `export { a } from "./m";`, `export * from "./m";`
    /// and `export default expr;`. Returns `None` when the `export` keyword
    /// introduces a declaration instead, which the caller parses as an item.
    fn parse_export_clause(&mut self) -> Result<Option<Vec<ExportDecl>>, String> {
        let start = self.start_span();
        match self.peek() {
            Some(Token::Star) => {
                self.advance();
                self.expect(&Token::From)?;
                let source = match self.advance() {
                    Some(Token::StringLit(source)) => source.clone(),
                    other => {
                        return Err(format!("Expected module string, found {}", found(&other)));
                    }
                };
                self.skip_semicolon();
                Ok(Some(vec![ExportDecl::All {
                    source,
                    span: self.finish_span(start),
                }]))
            }
            Some(Token::LBrace) => {
                self.advance();
                let mut entries = Vec::new();
                while !matches!(self.peek(), Some(Token::RBrace) | None) {
                    let entry_start = self.start_span();
                    let local = match self.advance() {
                        Some(Token::Ident(name)) => name.clone(),
                        // Only meaningful as `export { default as x } from "./m"`.
                        Some(Token::Default) => DEFAULT_EXPORT.to_string(),
                        other => {
                            return Err(format!("Expected exported name, found {}", found(&other)));
                        }
                    };
                    let exported = if matches!(self.peek(), Some(Token::As)) {
                        self.advance();
                        match self.advance() {
                            Some(Token::Ident(name)) => name.clone(),
                            Some(Token::Default) => DEFAULT_EXPORT.to_string(),
                            other => {
                                return Err(format!(
                                    "Expected export alias, found {}",
                                    found(&other)
                                ));
                            }
                        }
                    } else {
                        local.clone()
                    };
                    entries.push((local, exported, self.finish_span(entry_start)));
                    if matches!(self.peek(), Some(Token::Comma)) {
                        self.advance();
                    } else {
                        break;
                    }
                }
                self.expect(&Token::RBrace)?;
                // `export { a } from "./m"` forwards without binding `a` locally.
                let source = if matches!(self.peek(), Some(Token::From)) {
                    self.advance();
                    match self.advance() {
                        Some(Token::StringLit(source)) => Some(source.clone()),
                        other => {
                            return Err(format!("Expected module string, found {}", found(&other)));
                        }
                    }
                } else {
                    None
                };
                self.skip_semicolon();
                let declarations = entries
                    .into_iter()
                    .map(|(local, exported, span)| match &source {
                        Some(source) => ExportDecl::Re {
                            exported,
                            imported: local,
                            source: source.clone(),
                            span,
                        },
                        None => ExportDecl::Named {
                            exported,
                            local,
                            inline: false,
                            span,
                        },
                    })
                    .collect();
                Ok(Some(declarations))
            }
            _ => Ok(None),
        }
    }

    fn parse_item(&mut self) -> Result<Item, String> {
        let __stmt_start = self.start_span();
        // type Name = A | B | C;
        if matches!(self.peek(), Some(Token::Type)) {
            self.advance();
            let name = self.expect_binding_ident(BindingKind::Type)?;
            let type_params = self.parse_type_params()?;
            self.type_parameter_scopes
                .push(type_params.iter().map(|param| param.name.clone()).collect());
            self.expect(&Token::Eq)?;
            // Skip leading | for union types: type X = | A | B | C;
            if matches!(self.peek(), Some(Token::Pipe)) {
                self.advance();
            }
            let ty = self.parse_type()?;
            self.skip_semicolon();
            self.type_parameter_scopes.pop();
            // Convert inline object types to interface declarations
            match ty {
                Type::Union(variants) => {
                    // Keep union aliases as semantic unions. Codegen may choose a
                    // flat representation later, but type checking must not expose
                    // variant-only fields as if they existed on every value.
                    return Ok(Item::TypeAlias {
                        name,
                        type_params,
                        ty: Type::Union(variants),
                        merged_fields: vec![],
                        span: self.finish_span(__stmt_start),
                    });
                }
                Type::Object(fields) => {
                    return Ok(Item::InterfaceDecl {
                        name,
                        type_params,
                        extends: Vec::new(),
                        fields,
                        from_type_alias: true,
                        span: self.finish_span(__stmt_start),
                    });
                }
                other => {
                    return Ok(Item::TypeAlias {
                        name,
                        type_params,
                        ty: other,
                        merged_fields: vec![],
                        span: self.finish_span(__stmt_start),
                    });
                }
            }
        }
        // enum Name[: repr] { Member[ = value], ... }
        if matches!(self.peek(), Some(Token::Enum)) {
            self.advance();
            let name = self.expect_binding_ident(BindingKind::Enum)?;
            // Optional explicit representation: `enum Name: i32 { ... }`
            let repr = if matches!(self.peek(), Some(Token::Colon)) {
                self.advance();
                self.parse_type()?
            } else {
                Type::Void
            };
            self.expect(&Token::LBrace)?;
            let mut members = Vec::new();
            let mut member_names = HashSet::new();
            while !matches!(self.peek(), Some(Token::RBrace) | None) {
                let member_span = self.failure_span();
                let member_name = self.expect_binding_ident(BindingKind::Enum)?;
                if !member_names.insert(member_name.clone()) {
                    let message =
                        format!("enum variant `{member_name}` is declared more than once");
                    self.pending_error = Some(ParseError {
                        message: message.clone(),
                        code: Some("E0428"),
                        span: member_span,
                        help: vec![format!("rename the duplicate variant `{member_name}`")],
                        at_end_of_input: false,
                    });
                    return Err(message);
                }
                let (payload, value) = if matches!(self.peek(), Some(Token::LParen)) {
                    // Tuple variant: Member(Type, Type, ...)
                    self.advance();
                    let mut types = Vec::new();
                    while !matches!(self.peek(), Some(Token::RParen) | None) {
                        types.push(self.parse_type()?);
                        if matches!(self.peek(), Some(Token::Comma)) {
                            self.advance();
                        } else {
                            break;
                        }
                    }
                    self.expect(&Token::RParen)?;
                    (EnumPayload::Tuple(types), None)
                } else if matches!(self.peek(), Some(Token::LBrace)) {
                    // Struct variant: Member { field: Type, field: Type }
                    self.advance();
                    let mut fields = Vec::new();
                    while !matches!(self.peek(), Some(Token::RBrace) | None) {
                        let field_name = self.expect_binding_ident(BindingKind::Variable)?;
                        self.expect(&Token::Colon)?;
                        let field_type = self.parse_type()?;
                        fields.push(Field {
                            name: field_name,
                            ty: field_type,
                            readonly: false,
                            optional: false,
                            decorators: Vec::new(),
                            span: self.finish_span(self.start_span()),
                        });
                        if matches!(self.peek(), Some(Token::Comma)) {
                            self.advance();
                        } else {
                            break;
                        }
                    }
                    self.expect(&Token::RBrace)?;
                    (EnumPayload::Struct(fields), None)
                } else {
                    // Unit variant: Member or Member = value
                    let value = if matches!(self.peek(), Some(Token::Eq)) {
                        self.advance();
                        Some(self.parse_expr()?)
                    } else {
                        None
                    };
                    (EnumPayload::Unit, value)
                };
                members.push(EnumMember {
                    name: member_name,
                    value,
                    payload,
                });
                if matches!(self.peek(), Some(Token::Comma)) {
                    self.advance();
                } else {
                    break;
                }
            }
            self.expect(&Token::RBrace)?;
            self.skip_semicolon();
            return Ok(Item::EnumDecl {
                name,
                repr,
                members,
                span: self.finish_span(__stmt_start),
            });
        }
        if matches!(self.peek(), Some(Token::Interface)) {
            self.advance();
            let name = self.expect_binding_ident(BindingKind::Type)?;
            let type_params = self.parse_type_params()?;
            self.type_parameter_scopes
                .push(type_params.iter().map(|param| param.name.clone()).collect());
            let mut targets = Vec::new();
            if matches!(self.peek(), Some(Token::At)) {
                self.advance();
                loop {
                    targets.push(self.parse_type()?);
                    if matches!(self.peek(), Some(Token::Comma)) {
                        self.advance();
                    } else {
                        break;
                    }
                }
            }
            // extends Super1, Super2, ...
            let mut extends = Vec::new();
            if matches!(self.peek(), Some(Token::Extends)) {
                self.advance();
                loop {
                    extends.push(self.parse_type()?);
                    if matches!(self.peek(), Some(Token::Comma)) {
                        self.advance();
                    } else {
                        break;
                    }
                }
            }
            self.expect(&Token::LBrace)?;
            let behavior_body = matches!(
                (self.peek(), self.peek2()),
                (
                    Some(Token::Ident(_)),
                    Some(Token::LParen | Token::Semicolon)
                )
            );
            if !targets.is_empty() || behavior_body {
                let mut methods = Vec::new();
                let mut bindings = Vec::new();
                while !matches!(self.peek(), Some(Token::RBrace) | None) {
                    let method_start = self.start_span();
                    let method_name = self.expect_binding_ident(BindingKind::Function)?;
                    if !matches!(self.peek(), Some(Token::LParen)) {
                        bindings.push(method_name);
                        self.skip_semicolon();
                        continue;
                    }
                    let (method_type_params, params, ret_type, throws, body) =
                        self.parse_fn_body_parts()?;
                    methods.push(BehaviorMethod {
                        name: method_name,
                        type_params: method_type_params,
                        params,
                        ret_type,
                        throws,
                        body,
                        span: self.finish_span(method_start),
                    });
                    self.skip_semicolon();
                }
                self.expect(&Token::RBrace)?;
                self.skip_semicolon();
                self.type_parameter_scopes.pop();
                return Ok(Item::BehaviorInterfaceDecl {
                    name,
                    type_params,
                    targets,
                    extends,
                    methods,
                    bindings,
                    span: self.finish_span(__stmt_start),
                });
            }
            let mut fields = Vec::new();
            while !matches!(self.peek(), Some(Token::RBrace) | None) {
                // The field's span opens on its first token, which is the first
                // decorator when it has one, so a validator failure anchors on the
                // whole field.
                let field_start = self.start_span();
                let decorators = self.parse_decorators()?;
                let readonly = matches!(self.peek(), Some(Token::Readonly));
                if readonly {
                    self.advance();
                }
                let field_name = match self.advance() {
                    Some(Token::Ident(name)) => name.clone(),
                    other => return Err(format!("Expected field name, found {}", found(&other))),
                };
                let optional = if matches!(self.peek(), Some(Token::Question)) {
                    self.advance();
                    true
                } else {
                    false
                };
                self.expect(&Token::Colon)?;
                let ty = self.parse_type()?;
                let span = self.finish_span(field_start);
                self.skip_semicolon();
                if matches!(self.peek(), Some(Token::Comma)) {
                    self.advance();
                }
                fields.push(Field {
                    name: field_name,
                    ty,
                    readonly,
                    optional,
                    decorators,
                    span,
                });
            }
            self.expect(&Token::RBrace)?;
            self.skip_semicolon();
            self.type_parameter_scopes.pop();
            return Ok(Item::InterfaceDecl {
                name,
                type_params,
                extends,
                fields,
                from_type_alias: false,
                span: self.finish_span(__stmt_start),
            });
        }
        // [async|comptime] function name<T>(params): RetType { body }
        let comptime_function = matches!(
            (self.peek(), self.peek2()),
            (Some(Token::Comptime), Some(Token::Function))
        );
        if matches!(self.peek(), Some(Token::Async) | Some(Token::Function)) || comptime_function {
            let is_async = matches!(self.peek(), Some(Token::Async));
            let is_comptime = matches!(self.peek(), Some(Token::Comptime));
            if matches!(self.peek(), Some(Token::Async)) {
                self.advance(); // consume async
            }
            if matches!(self.peek(), Some(Token::Comptime)) {
                self.advance(); // consume comptime
            }
            if matches!(self.peek(), Some(Token::Function)) {
                self.advance(); // consume function
                let name = self.expect_binding_ident(BindingKind::Function)?;
                let (type_params, params, ret_type, throws, body) = self.parse_fn_body_parts()?;
                self.skip_semicolon();
                return Ok(Item::FnDecl {
                    name,
                    is_async,
                    is_comptime,
                    type_params,
                    params,
                    ret_type,
                    throws,
                    body,
                    span: self.finish_span(__stmt_start),
                });
            }
        }
        // const name = (params): RetType => { body };   ← function declaration
        // const name: Type = expr;                      ← variable declaration
        // const [a, b] = expr;                          ← array destructure
        // const { x, y } = expr;                        ← object destructure
        let is_comptime = matches!(self.peek(), Some(Token::Comptime));
        if is_comptime {
            self.advance();
        }
        let is_readonly = self.consume_readonly_binding_prefix()?;
        if matches!(self.peek(), Some(Token::Const) | Some(Token::Let)) {
            let mutable = matches!(self.peek(), Some(Token::Let));
            self.advance();
            self.reject_trailing_readonly_binding_prefix()?;
            if is_readonly && mutable {
                return Err(READONLY_LET_MESSAGE.to_string());
            }

            if is_comptime && mutable {
                return Err(
                    "`comptime` may only qualify `function` or a `const` arrow function"
                        .to_string(),
                );
            }

            // Array destructure: const [a, b] = expr;
            if matches!(self.peek(), Some(Token::LBracket)) {
                if is_readonly {
                    return Err(READONLY_DESTRUCTURE_MESSAGE.to_string());
                }
                return self.parse_array_destructure(mutable);
            }
            // Object destructure: const { x, y } = expr;
            if matches!(self.peek(), Some(Token::LBrace)) {
                if is_readonly {
                    return Err(READONLY_DESTRUCTURE_MESSAGE.to_string());
                }
                return self.parse_object_destructure(mutable);
            }

            let name = self.expect_binding_ident(BindingKind::Variable)?;

            // const name = (params): RetType => { ... }  — arrow function
            if is_readonly
                && matches!(self.peek(), Some(Token::Eq))
                && (self.arrow_signature_follows_eq()
                    || matches!(self.peek2(), Some(Token::Async) | Some(Token::Function)))
            {
                return Err(READONLY_FUNCTION_MESSAGE.to_string());
            }
            // const name = (params): RetType => { ... }  — arrow function
            if matches!(self.peek(), Some(Token::Eq)) && self.arrow_signature_follows_eq() {
                self.advance(); // consume =
                let (type_params, params, ret_type, throws, body) = self.parse_arrow_fn_parts()?;
                self.skip_semicolon();
                return Ok(Item::FnDecl {
                    name,
                    is_async: false,
                    is_comptime,
                    type_params,
                    params,
                    ret_type,
                    throws,
                    body,
                    span: self.finish_span(__stmt_start),
                });
            }

            // const name = async (params): RetType => { ... }
            // const name = function [fname](params): RetType { ... }
            // const name = async function [fname](params): RetType { ... }
            if matches!(self.peek(), Some(Token::Eq))
                && matches!(self.peek2(), Some(Token::Async) | Some(Token::Function))
            {
                self.advance(); // consume =
                let is_async = matches!(self.peek(), Some(Token::Async));
                if matches!(self.peek(), Some(Token::Async)) {
                    self.advance(); // consume async
                }
                if matches!(self.peek(), Some(Token::Function)) {
                    self.advance(); // consume function
                                    // consume optional function name
                    if matches!(self.peek(), Some(Token::Ident(_))) {
                        self.advance();
                    }
                    let (type_params, params, ret_type, throws, body) =
                        self.parse_fn_body_parts()?;
                    self.skip_semicolon();
                    return Ok(Item::FnDecl {
                        name,
                        is_async,
                        is_comptime,
                        type_params,
                        params,
                        ret_type,
                        throws,
                        body,
                        span: self.finish_span(__stmt_start),
                    });
                }
                // async arrow: async (params): RetType => { ... }
                let (type_params, params, ret_type, throws, body) = self.parse_arrow_fn_parts()?;
                self.skip_semicolon();
                return Ok(Item::FnDecl {
                    name,
                    is_async,
                    is_comptime,
                    type_params,
                    params,
                    ret_type,
                    throws,
                    body,
                    span: self.finish_span(__stmt_start),
                });
            }

            if is_comptime {
                return Err("`comptime const` requires an arrow function initializer".to_string());
            }

            // variable declaration
            let ty = self.parse_var_decl_type()?;
            let ty = if is_readonly {
                readonly_binding_type(ty)?
            } else {
                ty
            };

            let (value, onfail) = self.parse_var_decl_value(mutable)?;
            self.skip_semicolon();

            return Ok(Item::Stmt(
                StmtKind::VarDecl {
                    mutable,
                    name,
                    ty,
                    value,
                    onfail,
                }
                .spanned(self.finish_span(__stmt_start)),
            ));
        } else if is_comptime {
            return Err("expected `function` or `const` after `comptime`".to_string());
        }

        // Everything else is a statement
        let stmt = self.parse_stmt()?;
        Ok(Item::Stmt(stmt))
    }

    // ── Statements ───────────────────────────────────────────────────────────

    fn parse_block(&mut self) -> Result<Vec<Stmt>, String> {
        self.enter_recursion("block")?;
        self.expect(&Token::LBrace)?;
        let mut stmts = vec![];

        while !matches!(self.peek(), Some(Token::RBrace) | None) {
            let stmt = self.parse_stmt()?;
            stmts.push(stmt);
        }

        self.expect(&Token::RBrace)?;
        self.depth -= 1;
        Ok(stmts)
    }

    /// Consume an assignment operator (`=`, `+=`, `??=`, …) if one is next,
    /// returning the matching `AssignOp`.
    fn parse_assign_op(&mut self) -> Option<AssignOp> {
        let op = match self.peek()? {
            Token::Eq => AssignOp::Assign,
            Token::PlusEq => AssignOp::AddAssign,
            Token::MinusEq => AssignOp::SubAssign,
            Token::StarEq => AssignOp::MulAssign,
            Token::SlashEq => AssignOp::DivAssign,
            Token::PercentEq => AssignOp::ModAssign,
            Token::PowerEq => AssignOp::PowAssign,
            Token::AndEq => AssignOp::AndAssign,
            Token::OrEq => AssignOp::OrAssign,
            Token::AmpersandEq => AssignOp::BitAndAssign,
            Token::PipeEq => AssignOp::BitOrAssign,
            Token::CaretEq => AssignOp::BitXorAssign,
            Token::ShlEq => AssignOp::ShlAssign,
            Token::ShrEq => AssignOp::ShrAssign,
            Token::UShrEq => AssignOp::UShrAssign,
            Token::NullCoalesceEq => AssignOp::NullCoalesceAssign,
            _ => return None,
        };
        self.advance();
        Some(op)
    }

    /// Build an assignment statement from a parsed place expression on the left
    /// of an assignment operator. Handles plain variables, index targets, and
    /// field targets (including nested places such as `users[0].name`).
    fn finish_place_assignment(
        &mut self,
        target: Expr,
        op: AssignOp,
        start: Span,
    ) -> Result<Stmt, String> {
        let value = self.parse_expr()?;
        self.skip_semicolon();
        let kind = match target.kind {
            ExprKind::FieldAccess { object, field } => StmtKind::FieldAssign {
                object: *object,
                field,
                op,
                value,
            },
            ExprKind::IndexAccess { object, index } => match object.kind {
                ExprKind::Ident(name) if matches!(op, AssignOp::Assign) => StmtKind::IndexAssign {
                    name,
                    index: *index,
                    value,
                },
                ExprKind::Ident(_) => {
                    return Err(
                        "error: compound assignment to an indexed element is not supported"
                            .to_string(),
                    );
                }
                _ => {
                    return Err(
                        "error: assignment to this indexed target is not supported yet".to_string(),
                    );
                }
            },
            ExprKind::Ident(name) => StmtKind::Assign { name, op, value },
            _ => return Err("error: invalid assignment target".to_string()),
        };
        Ok(kind.spanned(self.finish_span(start)))
    }

    fn parse_stmt(&mut self) -> Result<Stmt, String> {
        let __stmt_start = self.start_span();
        let __start = self.start_span();
        match self.peek() {
            Some(Token::Break) => {
                self.advance();
                // `break expr;` carries the value a `loop` evaluates to. The
                // expression is optional: `break;` alone is the plain exit.
                let value = if matches!(
                    self.peek(),
                    None | Some(Token::Semicolon) | Some(Token::RBrace) | Some(Token::RParen)
                ) {
                    None
                } else {
                    Some(self.parse_expr()?)
                };
                self.skip_semicolon();
                Ok(StmtKind::Break(value).spanned(self.finish_span(__stmt_start)))
            }

            Some(Token::Continue) => {
                self.advance();
                self.skip_semicolon();
                Ok(StmtKind::Continue.spanned(self.finish_span(__stmt_start)))
            }

            Some(Token::Defer) | Some(Token::ErrDefer) => {
                let kind = if matches!(self.peek(), Some(Token::Defer)) {
                    DeferKind::Always
                } else {
                    DeferKind::OnError
                };
                let keyword_span = self.current_span();
                self.advance();
                let body = if matches!(self.peek(), Some(Token::LBrace)) {
                    self.parse_block()?
                } else {
                    let expression_start = self.start_span();
                    let expression = self.parse_expr()?;
                    self.skip_semicolon();
                    vec![StmtKind::Expr(expression).spanned(self.finish_span(expression_start))]
                };
                Ok(StmtKind::Defer {
                    kind,
                    keyword_span,
                    body,
                }
                .spanned(self.finish_span(__stmt_start)))
            }

            Some(Token::While) => {
                self.advance();
                self.expect(&Token::LParen)?;
                let cond = self.parse_expr()?;
                self.expect(&Token::RParen)?;
                let body = self.parse_block()?;
                Ok(StmtKind::While { cond, body }.spanned(self.finish_span(__stmt_start)))
            }

            Some(Token::Do) => {
                self.advance();
                let body = self.parse_block()?;
                self.expect(&Token::While)?;
                self.expect(&Token::LParen)?;
                let cond = self.parse_expr()?;
                self.expect(&Token::RParen)?;
                self.skip_semicolon();
                Ok(StmtKind::DoWhile { body, cond }.spanned(self.finish_span(__stmt_start)))
            }

            Some(Token::For) => {
                self.advance();
                self.expect(&Token::LParen)?;
                if matches!(self.peek(), Some(Token::Const) | Some(Token::Let)) {
                    let mark = self.mark();
                    let mutable = matches!(self.peek(), Some(Token::Let));
                    self.advance();
                    // `for (const [a, b] of xs)` / `for (const { x, y } of xs)`:
                    // desugar into `for (const __item of xs) { const <pattern> =
                    // __item; ... }`, reusing the destructuring machinery.
                    if matches!(self.peek(), Some(Token::LBracket) | Some(Token::LBrace)) {
                        let is_object = matches!(self.peek(), Some(Token::LBrace));
                        let bindings = if is_object {
                            self.parse_object_destructure_bindings(mutable)?
                        } else {
                            self.parse_array_destructure_bindings(mutable)?
                        };
                        // `for...in` yields string keys, which cannot be
                        // destructured; only `for...of` binds destructurable
                        // elements.
                        if matches!(self.peek(), Some(Token::In)) {
                            return Err("`for...in` does not support destructuring; its keys are strings — use `for...of` to destructure elements, or bind a single name".to_string());
                        }
                        self.expect(&Token::Of)?;
                        let iterable = self.parse_expr()?;
                        self.expect(&Token::RParen)?;
                        let mut body = self.parse_block()?;
                        let item = format!("__tyrus_forof_item_{}", self.pos);
                        let destructure = if is_object {
                            StmtKind::ObjectDestructure {
                                mutable,
                                bindings,
                                value: ExprKind::Ident(item.clone())
                                    .spanned(self.finish_span(__start)),
                            }
                        } else {
                            StmtKind::ArrayDestructure {
                                mutable,
                                bindings,
                                value: ExprKind::Ident(item.clone())
                                    .spanned(self.finish_span(__start)),
                            }
                        };
                        body.insert(0, destructure.spanned(self.finish_span(__stmt_start)));
                        return Ok(StmtKind::ForOf {
                            mutable: false,
                            name: item,
                            iterable,
                            body,
                        }
                        .spanned(self.finish_span(__stmt_start)));
                    }
                    let name_span = self.token_ranges.get(self.pos).cloned();
                    if let Some(Token::Ident(name)) = self.peek().cloned() {
                        self.advance();
                        if matches!(self.peek(), Some(Token::Of)) {
                            self.advance();
                            self.reject_reserved_name(&name, name_span)?;
                            let iterable = self.parse_expr()?;
                            self.expect(&Token::RParen)?;
                            let body = self.parse_block()?;
                            return Ok(StmtKind::ForOf {
                                mutable,
                                name,
                                iterable,
                                body,
                            }
                            .spanned(self.finish_span(__stmt_start)));
                        }
                        if matches!(self.peek(), Some(Token::In)) {
                            self.advance();
                            self.reject_reserved_name(&name, name_span)?;
                            let object = self.parse_expr()?;
                            self.expect(&Token::RParen)?;
                            let body = self.parse_block()?;
                            return Ok(StmtKind::ForIn { name, object, body }
                                .spanned(self.finish_span(__stmt_start)));
                        }
                    }
                    self.reset(mark);
                }
                let init = Box::new(self.parse_stmt()?);
                let cond = self.parse_expr()?;
                self.expect(&Token::Semicolon)?;
                let update = Box::new(self.parse_stmt()?);
                self.expect(&Token::RParen)?;
                let body = self.parse_block()?;

                if !matches!(
                    init.as_ref().kind(),
                    StmtKind::VarDecl { .. } | StmtKind::Assign { .. }
                ) {
                    return Err(
                        "for initializer must be a variable declaration or assignment".to_string(),
                    );
                }
                let is_update = matches!(
                    update.as_ref(),
                    Stmt {
                        kind: StmtKind::Assign { .. },
                        ..
                    } | Stmt {
                        kind: StmtKind::Expr(Expr {
                            kind: ExprKind::PrefixIncr(_),
                            ..
                        }),
                        ..
                    } | Stmt {
                        kind: StmtKind::Expr(Expr {
                            kind: ExprKind::PrefixDecr(_),
                            ..
                        }),
                        ..
                    } | Stmt {
                        kind: StmtKind::Expr(Expr {
                            kind: ExprKind::PostfixIncr(_),
                            ..
                        }),
                        ..
                    } | Stmt {
                        kind: StmtKind::Expr(Expr {
                            kind: ExprKind::PostfixDecr(_),
                            ..
                        }),
                        ..
                    }
                );
                if !is_update {
                    return Err(
                        "for update must be an assignment or increment/decrement".to_string()
                    );
                }

                Ok(StmtKind::For {
                    init,
                    cond,
                    update,
                    body,
                }
                .spanned(self.finish_span(__stmt_start)))
            }

            Some(Token::Switch) => self.parse_switch_stmt(),

            Some(Token::Match) => self.parse_match_stmt(),

            Some(Token::Readonly) | Some(Token::Const) | Some(Token::Let) => {
                let is_readonly = self.consume_readonly_binding_prefix()?;
                let mutable = matches!(self.peek(), Some(Token::Let));
                self.advance();
                self.reject_trailing_readonly_binding_prefix()?;
                if is_readonly && mutable {
                    return Err(READONLY_LET_MESSAGE.to_string());
                }

                // Array destructure: const [a, b] = expr;
                if matches!(self.peek(), Some(Token::LBracket)) {
                    if is_readonly {
                        return Err(READONLY_DESTRUCTURE_MESSAGE.to_string());
                    }
                    return self.parse_array_destructure_stmt(mutable);
                }
                // Object destructure: const { x, y } = expr;
                if matches!(self.peek(), Some(Token::LBrace)) {
                    if is_readonly {
                        return Err(READONLY_DESTRUCTURE_MESSAGE.to_string());
                    }
                    return self.parse_object_destructure_stmt(mutable);
                }

                let name = self.expect_binding_ident(BindingKind::Variable)?;
                if is_readonly
                    && matches!(self.peek(), Some(Token::Eq))
                    && (self.arrow_signature_follows_eq()
                        || matches!(self.peek2(), Some(Token::Async) | Some(Token::Function)))
                {
                    return Err(READONLY_FUNCTION_MESSAGE.to_string());
                }

                // const name = (params): RetType => { ... }  — function
                if matches!(self.peek(), Some(Token::Eq)) && self.arrow_signature_follows_eq() {
                    self.advance(); // consume =
                    let (type_params, params, ret_type, throws, body) =
                        self.parse_arrow_fn_parts()?;
                    self.skip_semicolon();
                    return Ok(StmtKind::VarDecl {
                        mutable,
                        name,
                        ty: Type::Infer,
                        value: Some(
                            ExprKind::ArrowFn {
                                is_async: false,
                                type_params,
                                params,
                                ret_type,
                                throws,
                                body,
                            }
                            .spanned(self.finish_span(__start)),
                        ),
                        onfail: None,
                    }
                    .spanned(self.finish_span(__stmt_start)));
                }

                let ty = self.parse_var_decl_type()?;
                let ty = if is_readonly {
                    readonly_binding_type(ty)?
                } else {
                    ty
                };

                let (value, onfail) = self.parse_var_decl_value(mutable)?;
                self.skip_semicolon();

                Ok(StmtKind::VarDecl {
                    mutable,
                    name,
                    ty,
                    value,
                    onfail,
                }
                .spanned(self.finish_span(__stmt_start)))
            }

            Some(Token::Return) => {
                self.advance();
                if matches!(
                    self.peek(),
                    Some(Token::Semicolon) | Some(Token::RBrace) | None
                ) {
                    self.skip_semicolon();
                    Ok(StmtKind::Return(None).spanned(self.finish_span(__stmt_start)))
                } else if matches!(self.peek(), Some(Token::TyVoid)) {
                    self.advance();
                    self.skip_semicolon();
                    Ok(StmtKind::Return(None).spanned(self.finish_span(__stmt_start)))
                } else {
                    let expr = self.parse_expr()?;
                    self.skip_semicolon();
                    Ok(StmtKind::Return(Some(expr)).spanned(self.finish_span(__stmt_start)))
                }
            }

            Some(Token::Throw) => {
                self.advance();
                let expr = self.parse_expr()?;
                self.skip_semicolon();
                Ok(StmtKind::Throw(expr).spanned(self.finish_span(__stmt_start)))
            }

            Some(Token::Try) => {
                self.advance();
                let try_body = self.parse_block()?;
                self.expect(&Token::Catch)?;
                self.expect(&Token::LParen)?;
                let catch_binding = self.expect_binding_ident(BindingKind::Catch)?;
                // `catch (error)` binds `Error`. The empty span at the end of the
                // binding marks the type as not written: the formatter keeps the
                // source as it was, and a diagnostic about the type anchors at
                // the binding instead of at the start of the file.
                let (catch_type, catch_type_span) = if matches!(self.peek(), Some(Token::Colon)) {
                    self.advance();
                    let __catch_type_start = self.start_span();
                    let catch_type = self.parse_type()?;
                    (catch_type, self.finish_span(__catch_type_start))
                } else {
                    let end = self.previous_span().end;
                    (Type::Named("Error".to_string()), Span::new(end, end))
                };
                self.expect(&Token::RParen)?;
                let catch_body = self.parse_block()?;
                let finally_body = if matches!(self.peek(), Some(Token::Finally)) {
                    self.advance();
                    Some(self.parse_block()?)
                } else {
                    None
                };
                Ok(StmtKind::TryCatch {
                    try_body,
                    catch_binding,
                    catch_type,
                    catch_type_span,
                    catch_body,
                    finally_body,
                }
                .spanned(self.finish_span(__stmt_start)))
            }

            Some(Token::Ident(_)) => {
                // Could be: assign (x = ...), compound assign (x += ...) or expr stmt
                let stmt_start = self.mark();
                let name = match self.advance() {
                    Some(Token::Ident(s)) => s.clone(),
                    _ => unreachable!(),
                };

                if matches!(self.peek(), Some(Token::LBracket)) {
                    let mark = self.mark();
                    self.advance();
                    let index = self.parse_expr()?;
                    self.expect(&Token::RBracket)?;
                    if matches!(self.peek(), Some(Token::Eq)) {
                        self.advance();
                        let value = self.parse_expr()?;
                        self.skip_semicolon();
                        return Ok(StmtKind::IndexAssign { name, index, value }
                            .spanned(self.finish_span(__stmt_start)));
                    }
                    self.reset(mark);
                }

                let assign_op = self.parse_assign_op();

                if let Some(op) = assign_op {
                    let value = self.parse_expr()?;
                    self.skip_semicolon();
                    return Ok(StmtKind::Assign { name, op, value }
                        .spanned(self.finish_span(__stmt_start)));
                }

                // Not a bare-identifier assignment: reparse from the start as a
                // full expression so an expression statement supports the
                // complete operator grammar (e.g. `cond && effect();`,
                // `x > 0 || abort();`), not just call/postfix chains.
                self.reset(stmt_start);
                let expr = self.parse_expr()?;
                // A place expression followed by an assignment operator is a
                // field or nested index assignment (`obj.f = v`, `a[i].f += v`).
                if let Some(op) = self.parse_assign_op() {
                    return self.finish_place_assignment(expr, op, __stmt_start);
                }
                self.skip_semicolon();
                Ok(StmtKind::Expr(expr).spanned(self.finish_span(__stmt_start)))
            }

            _ => {
                let expr = self.parse_expr()?;
                self.skip_semicolon();
                Ok(StmtKind::Expr(expr).spanned(self.finish_span(__stmt_start)))
            }
        }
    }

    // ── Expressions ──────────────────────────────────────────────────────────

    fn parse_expr(&mut self) -> Result<Expr, String> {
        self.enter_recursion("expression")?;
        let result = self.parse_ternary();
        self.depth -= 1;
        result
    }

    fn parse_pipe(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        let mut left = self.parse_null_coalesce()?;

        // `left |> right`, left-associative. The right side is a call
        // expression (identifier, member, or call); the desugar into a real
        // call happens later, in the semantic passes.
        while matches!(self.peek(), Some(Token::PipeOperator)) {
            self.advance();
            let right = self.parse_postfix()?;
            left = ExprKind::Pipeline {
                left: Box::new(left),
                right: Box::new(right),
            }
            .spanned(self.finish_span(__start));
        }

        Ok(left)
    }

    fn parse_null_coalesce(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        let mut left = self.parse_or()?;

        while matches!(self.peek(), Some(Token::NullCoalesce)) {
            self.advance();
            let right = self.parse_or()?;
            left = ExprKind::BinOp {
                op: BinOp::NullCoalesce,
                left: Box::new(left),
                right: Box::new(right),
            }
            .spanned(self.finish_span(__start));
        }

        Ok(left)
    }

    fn parse_ternary(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        let expr = self.parse_pipe()?;
        if matches!(self.peek(), Some(Token::Question)) {
            self.advance();
            let then_expr = self.parse_expr()?;
            self.expect(&Token::Colon)?;
            let else_expr = self.parse_ternary()?;
            return Ok(ExprKind::Ternary {
                cond: Box::new(expr),
                then_expr: Box::new(then_expr),
                else_expr: Box::new(else_expr),
            }
            .spanned(self.finish_span(__start)));
        }
        Ok(expr)
    }

    fn parse_or(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        let mut left = self.parse_and()?;

        while matches!(self.peek(), Some(Token::Or)) {
            self.advance();
            let right = self.parse_and()?;
            left = ExprKind::BinOp {
                op: BinOp::Or,
                left: Box::new(left),
                right: Box::new(right),
            }
            .spanned(self.finish_span(__start));
        }

        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        let mut left = self.parse_bitwise_or()?;

        while matches!(self.peek(), Some(Token::And)) {
            self.advance();
            let right = self.parse_bitwise_or()?;
            left = ExprKind::BinOp {
                op: BinOp::And,
                left: Box::new(left),
                right: Box::new(right),
            }
            .spanned(self.finish_span(__start));
        }

        Ok(left)
    }

    fn parse_bitwise_or(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        let mut left = self.parse_bitwise_xor()?;

        while matches!(self.peek(), Some(Token::Pipe)) {
            self.advance();
            let right = self.parse_bitwise_xor()?;
            left = ExprKind::BinOp {
                op: BinOp::BitOr,
                left: Box::new(left),
                right: Box::new(right),
            }
            .spanned(self.finish_span(__start));
        }

        Ok(left)
    }

    fn parse_bitwise_xor(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        let mut left = self.parse_bitwise_and()?;

        while matches!(self.peek(), Some(Token::Caret)) {
            self.advance();
            let right = self.parse_bitwise_and()?;
            left = ExprKind::BinOp {
                op: BinOp::BitXor,
                left: Box::new(left),
                right: Box::new(right),
            }
            .spanned(self.finish_span(__start));
        }

        Ok(left)
    }

    fn parse_bitwise_and(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        let mut left = self.parse_shift()?;

        while matches!(self.peek(), Some(Token::Ampersand)) {
            self.advance();
            let right = self.parse_shift()?;
            left = ExprKind::BinOp {
                op: BinOp::BitAnd,
                left: Box::new(left),
                right: Box::new(right),
            }
            .spanned(self.finish_span(__start));
        }

        Ok(left)
    }

    fn parse_shift(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        let mut left = self.parse_equality()?;

        loop {
            let op = match self.peek() {
                Some(Token::Shl) => BinOp::Shl,
                Some(Token::Shr) => BinOp::Shr,
                Some(Token::UShr) => BinOp::UShr,
                _ => break,
            };
            self.advance();
            let right = self.parse_equality()?;
            left = ExprKind::BinOp {
                op,
                left: Box::new(left),
                right: Box::new(right),
            }
            .spanned(self.finish_span(__start));
        }

        Ok(left)
    }

    fn parse_equality(&mut self) -> Result<Expr, String> {
        // `==` chains with the relational operators below (`a < b == c` is as
        // valid as `a < b < c`), so it is handled inside
        // `parse_chained_comparison`, not here. `!=` never chains -- there is
        // no algebraic reading of `a != b != c` -- so it stays a plain,
        // left-associative two-term operator at this level.
        let __start = self.start_span();
        let mut left = self.parse_comparison()?;

        while matches!(self.peek(), Some(Token::NotEqEq)) {
            self.advance();
            let right = self.parse_comparison()?;
            left = ExprKind::BinOp {
                op: BinOp::Neq,
                left: Box::new(left),
                right: Box::new(right),
            }
            .spanned(self.finish_span(__start));
        }

        Ok(left)
    }

    fn parse_comparison(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        let mut left = self.parse_chained_comparison()?;

        loop {
            // `not in` is `not` (lexed as `Token::Bang`) immediately followed by
            // `in`; a bare `not` prefixing some other expression is handled much
            // deeper in the grammar (parse_unary), so this lookahead cannot
            // collide with it.
            let negate =
                matches!(self.peek(), Some(Token::Bang)) && matches!(self.peek2(), Some(Token::In));
            if negate {
                self.advance();
            } else if !matches!(self.peek(), Some(Token::In)) {
                break;
            }
            self.advance();
            let right = self.parse_chained_comparison()?;
            let in_expr = ExprKind::In {
                key: Box::new(left),
                object: Box::new(right),
            }
            .spanned(self.finish_span(__start));
            left = if negate {
                ExprKind::Not(Box::new(in_expr)).spanned(self.finish_span(__start))
            } else {
                in_expr
            };
        }

        // `is` / `not is` — type check with narrowing. Same precedence level
        // as `in`/`not in`. `not is` uses the same two-token lookahead pattern.
        loop {
            let negate =
                matches!(self.peek(), Some(Token::Bang)) && matches!(self.peek2(), Some(Token::Is));
            if negate {
                self.advance();
            } else if !matches!(self.peek(), Some(Token::Is)) {
                break;
            }
            self.advance();
            let ty = self.parse_type()?;
            let is_expr = ExprKind::Is {
                expr: Box::new(left),
                ty,
            }
            .spanned(self.finish_span(__start));
            left = if negate {
                ExprKind::Not(Box::new(is_expr)).spanned(self.finish_span(__start))
            } else {
                is_expr
            };
        }

        Ok(left)
    }

    /// `a < b`, `a < b < c`, `a <= b == c < d`, ...: one or more of
    /// `<`, `<=`, `>`, `>=`, `==` chained directly, sugar for
    /// `a < b && b < c && ...` that evaluates each term exactly once (see
    /// `ExprKind::ChainedComparison`). Two terms produce a plain `BinOp`,
    /// identical to before this sugar existed; three or more produce a
    /// `ChainedComparison`.
    fn parse_chained_comparison(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        let mut terms = vec![self.parse_range()?];
        let mut ops = Vec::new();

        loop {
            let op = match self.peek() {
                Some(Token::Gt) => BinOp::Gt,
                Some(Token::Lt) => BinOp::Lt,
                Some(Token::Gte) => BinOp::Gte,
                Some(Token::Lte) => BinOp::Lte,
                Some(Token::EqEqEq) => BinOp::Eq,
                _ => break,
            };
            self.advance();
            terms.push(self.parse_range()?);
            ops.push(op);
        }

        match ops.len() {
            0 => Ok(terms.pop().expect("at least one term was parsed")),
            1 => {
                let op = ops.pop().expect("checked len == 1");
                let right = terms.pop().expect("two terms for one op");
                let left = terms.pop().expect("two terms for one op");
                Ok(ExprKind::BinOp {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                }
                .spanned(self.finish_span(__start)))
            }
            _ => Ok(ExprKind::ChainedComparison { terms, ops }.spanned(self.finish_span(__start))),
        }
    }

    /// `a..b` (exclusive) / `a..=b` (inclusive): a bounded numeric range,
    /// sitting between chained comparisons and addition in precedence so that
    /// `a + 1..b * 2` parses each bound through `parse_addition`.
    fn parse_range(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        let start = self.parse_addition()?;

        let inclusive = match self.peek() {
            Some(Token::DotDot) => false,
            Some(Token::DotDotEq) => true,
            _ => return Ok(start),
        };
        self.advance();
        let end = self.parse_addition()?;

        Ok(ExprKind::Range {
            start: Box::new(start),
            end: Box::new(end),
            inclusive,
        }
        .spanned(self.finish_span(__start)))
    }

    fn parse_addition(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        let mut left = self.parse_multiplication()?;

        loop {
            let op = match self.peek() {
                Some(Token::Plus) => BinOp::Add,
                Some(Token::Minus) => BinOp::Sub,
                _ => break,
            };
            self.advance();
            let right = self.parse_multiplication()?;
            left = ExprKind::BinOp {
                op,
                left: Box::new(left),
                right: Box::new(right),
            }
            .spanned(self.finish_span(__start));
        }

        Ok(left)
    }

    fn parse_multiplication(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        let mut left = self.parse_power()?;

        loop {
            let op = match self.peek() {
                Some(Token::Star) => BinOp::Mul,
                Some(Token::Slash) => BinOp::Div,
                Some(Token::Percent) => BinOp::Mod,
                _ => break,
            };
            self.advance();
            let right = self.parse_power()?;
            left = ExprKind::BinOp {
                op,
                left: Box::new(left),
                right: Box::new(right),
            }
            .spanned(self.finish_span(__start));
        }

        Ok(left)
    }

    /// Exponentiation has higher precedence than multiplication and is
    /// right-associative: `2 ** 3 ** 2` means `2 ** (3 ** 2)`.
    fn parse_power(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        let left = self.parse_unary()?;
        if matches!(self.peek(), Some(Token::Power)) {
            self.advance();
            let right = self.parse_power()?;
            return Ok(ExprKind::BinOp {
                op: BinOp::Pow,
                left: Box::new(left),
                right: Box::new(right),
            }
            .spanned(self.finish_span(__start)));
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        if matches!(self.peek(), Some(Token::PlusPlus)) {
            self.advance();
            let expr = self.parse_unary()?;
            return Ok(ExprKind::PrefixIncr(Box::new(expr)).spanned(self.finish_span(__start)));
        }

        if matches!(self.peek(), Some(Token::MinusMinus)) {
            self.advance();
            let expr = self.parse_unary()?;
            return Ok(ExprKind::PrefixDecr(Box::new(expr)).spanned(self.finish_span(__start)));
        }

        if matches!(self.peek(), Some(Token::Bang)) {
            self.advance();
            let expr = self.parse_unary()?;
            return Ok(ExprKind::Not(Box::new(expr)).spanned(self.finish_span(__start)));
        }

        if matches!(self.peek(), Some(Token::Minus)) {
            if let Some(Token::IntOverflowLit(value)) = self.peek2() {
                if is_i128_min_magnitude(value) {
                    self.advance();
                    self.advance();
                    return Ok(ExprKind::IntLit(i128::MIN).spanned(self.finish_span(__start)));
                }
                self.advance();
                return Err("integer literal does not fit in i128".to_string());
            }
            self.advance();
            let expr = self.parse_unary()?;
            return Ok(ExprKind::Neg(Box::new(expr)).spanned(self.finish_span(__start)));
        }

        if matches!(self.peek(), Some(Token::Plus)) {
            self.advance();
            return self.parse_unary();
        }

        if matches!(self.peek(), Some(Token::Tilde)) {
            self.advance();
            let expr = self.parse_unary()?;
            return Ok(ExprKind::BitNot(Box::new(expr)).spanned(self.finish_span(__start)));
        }

        if matches!(self.peek(), Some(Token::Await)) {
            let span = self.token_ranges.get(self.pos).cloned();
            self.advance();
            if !self.peek().is_some_and(Self::can_start_unary_expression) {
                return Err(self.stash_await_missing_expression_error(span));
            }
            let expr = self.parse_unary()?;
            return Ok(ExprKind::Await(Box::new(expr)).spanned(self.finish_span(__start)));
        }

        // `Set(...)` and `Map(...)` are built-in constructors, written as plain
        // calls. They used to require `new`, which was the only thing keeping
        // that keyword alive: `new` exists in tyrus solely as a word reserved
        // for a future feature, and a reserved word that one built-in still
        // depends on is not reserved. The type arguments are what distinguishes
        // a construction from an ordinary call here, so both spellings —
        // `Set<i32>()` and `Set([1, 2])` — route through the same parse.
        if matches!(self.peek(), Some(Token::Ident(name)) if name == "Set" || name == "Map")
            && matches!(self.peek2(), Some(Token::Lt | Token::LParen))
        {
            return self.parse_collection_constructor();
        }

        // &mut name  or  &name
        if matches!(self.peek(), Some(Token::Ampersand)) {
            self.advance();
            let mutable = if matches!(self.peek(), Some(Token::Ident(s)) if s == "mut") {
                self.advance();
                true
            } else {
                false
            };
            let name = match self.advance() {
                Some(Token::Ident(s)) => s.clone(),
                other => {
                    return Err(format!(
                        "Expected identifier after &, found {}",
                        found(&other)
                    ));
                }
            };
            // `&order.items` borrows a part. The reference still reads through
            // `order`, so the name stays the root binding and the place records
            // which part: every pass that asks what is borrowed keeps asking
            // about the binding, and only the value produced is the field.
            let place = if matches!(self.peek(), Some(Token::Dot | Token::LBracket)) {
                let base = ExprKind::Ident(name.clone()).spanned(self.finish_span(__start));
                Some(Box::new(self.parse_postfix_from(base)?))
            } else {
                None
            };
            return Ok(ExprKind::Borrow {
                mutable,
                name,
                place,
            }
            .spanned(self.finish_span(__start)));
        }

        self.parse_postfix()
    }

    fn parse_collection_constructor(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        let constructor = match self.advance() {
            Some(Token::Ident(name)) => name.clone(),
            other => return Err(format!("Expected `Set` or `Map`, found {}", found(&other))),
        };
        match constructor.as_str() {
            "Set" => {
                let type_args = if matches!(self.peek(), Some(Token::Lt)) {
                    self.parse_type_arguments()?
                } else {
                    Vec::new()
                };
                if type_args.len() > 1 {
                    return Err("`Set` expects at most one type argument".to_string());
                }
                let initial = self.parse_new_collection_arg("Set")?;
                Ok(ExprKind::NewSet {
                    ty: type_args.into_iter().next(),
                    initial,
                }
                .spanned(self.finish_span(__start)))
            }
            "Map" => {
                let type_args = if matches!(self.peek(), Some(Token::Lt)) {
                    self.parse_type_arguments()?
                } else {
                    Vec::new()
                };
                if type_args.len() == 1 || type_args.len() > 2 {
                    return Err("`Map` expects two type arguments `<K, V>`".to_string());
                }
                let initial = self.parse_new_collection_arg("Map")?;
                let mut type_args = type_args.into_iter();
                Ok(ExprKind::NewMap {
                    key: type_args.next(),
                    value: type_args.next(),
                    initial,
                }
                .spanned(self.finish_span(__start)))
            }
            other => Err(format!(
                "internal: `{other}` is not a collection constructor"
            )),
        }
    }

    /// Parses the optional single array argument of `Set(...)` / `new
    /// Map(...)`, returning the initializer expression when present.
    fn parse_new_collection_arg(&mut self, name: &str) -> Result<Option<Box<Expr>>, String> {
        self.expect(&Token::LParen)?;
        let args = self.parse_args()?;
        if args.len() > 1 {
            return Err(format!(
                "new {name} expects at most one argument, but {} were provided",
                args.len()
            ));
        }
        Ok(args.into_iter().next().map(Box::new))
    }

    /// Speculatively parses a slice spec `start? ('..' | '..=') end?` right
    /// after the `[` of an index access, backtracking to `mark` and returning
    /// `None` when no `..`/`..=` is found — the bracket then holds a plain
    /// index expression instead, parsed by the caller through the full
    /// `parse_expr` grammar (a slice bound only ever needs addition-level
    /// precedence, so `parse_addition` is enough here and never swallows a
    /// `..` that belongs to a nested `ExprKind::Range`, unlike `parse_expr`
    /// would for an open-ended bound). Does not consume the closing `]`.
    fn try_parse_slice_spec(&mut self) -> Option<(Option<Expr>, Option<Expr>, bool)> {
        let mark = self.mark();
        let start = if matches!(self.peek(), Some(Token::DotDot) | Some(Token::DotDotEq)) {
            None
        } else {
            match self.parse_addition() {
                Ok(expr) => Some(expr),
                Err(_) => {
                    self.reset(mark);
                    return None;
                }
            }
        };
        let inclusive = match self.peek() {
            Some(Token::DotDot) => false,
            Some(Token::DotDotEq) => true,
            _ => {
                self.reset(mark);
                return None;
            }
        };
        self.advance();
        let end = if matches!(self.peek(), Some(Token::RBracket)) {
            None
        } else {
            match self.parse_addition() {
                Ok(expr) => Some(expr),
                Err(_) => {
                    self.reset(mark);
                    return None;
                }
            }
        };
        if !matches!(self.peek(), Some(Token::RBracket)) {
            self.reset(mark);
            return None;
        }
        Some((start, end, inclusive))
    }

    fn parse_postfix(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        let expr = self.parse_primary()?;
        self.parse_postfix_from_at(expr, __start)
    }

    /// Continues postfix parsing from an expression already in hand.
    ///
    /// `&order.items` needs this: the name is read before the `&` handler knows
    /// a field follows, and the suffix belongs to that name rather than to a
    /// fresh primary.
    fn parse_postfix_from(&mut self, base: Expr) -> Result<Expr, String> {
        let start = self.start_span();
        self.parse_postfix_from_at(base, start)
    }

    fn parse_postfix_from_at(&mut self, base: Expr, __start: Span) -> Result<Expr, String> {
        let mut expr = base;

        loop {
            match self.peek() {
                // expr.method(args)
                Some(Token::Dot) => {
                    self.advance();
                    let method_start = self.start_span();
                    let method = match self.advance() {
                        Some(Token::Ident(s)) => s.clone(),
                        Some(token) if keyword_as_name(token).is_some() => {
                            keyword_as_name(token).unwrap().to_string()
                        }
                        other => {
                            return Err(format!("Expected method name, found {}", found(&other)));
                        }
                    };
                    let method_span = self.finish_span(method_start);
                    let type_args = if matches!(self.peek(), Some(Token::Lt)) {
                        let mark = self.mark();
                        match self.parse_type_arguments() {
                            Ok(type_args) if matches!(self.peek(), Some(Token::LParen)) => {
                                type_args
                            }
                            _ => {
                                self.reset(mark);
                                Vec::new()
                            }
                        }
                    } else {
                        Vec::new()
                    };
                    if matches!(self.peek(), Some(Token::LParen)) {
                        self.advance();
                        let args = self.parse_args()?;
                        expr = ExprKind::MethodCall {
                            object: Box::new(expr),
                            method,
                            method_span,
                            type_args,
                            args,
                        }
                        .spanned(self.finish_span(__start));
                    } else if matches!(self.peek(), Some(Token::LBrace)) {
                        // Struct enum variants use the Rust-like constructor
                        // spelling `Enum.Variant { field: value }`.
                        let argument = self.parse_primary()?;
                        expr = ExprKind::MethodCall {
                            object: Box::new(expr),
                            method,
                            method_span,
                            type_args,
                            args: vec![argument],
                        }
                        .spanned(self.finish_span(__start));
                    } else {
                        expr = ExprKind::FieldAccess {
                            object: Box::new(expr),
                            field: method,
                        }
                        .spanned(self.finish_span(__start));
                    }
                }
                // expr?.method(args)  or  expr?.field
                Some(Token::OptChain) => {
                    self.advance();
                    let member = match self.advance() {
                        Some(Token::Ident(s)) => s.clone(),
                        Some(token) if keyword_as_name(token).is_some() => {
                            keyword_as_name(token).unwrap().to_string()
                        }
                        other => {
                            return Err(format!(
                                "Expected member name after ?., found {}",
                                found(&other)
                            ));
                        }
                    };
                    let type_args = if matches!(self.peek(), Some(Token::Lt)) {
                        let mark = self.mark();
                        match self.parse_type_arguments() {
                            Ok(type_args) if matches!(self.peek(), Some(Token::LParen)) => {
                                type_args
                            }
                            _ => {
                                self.reset(mark);
                                Vec::new()
                            }
                        }
                    } else {
                        Vec::new()
                    };
                    if matches!(self.peek(), Some(Token::LParen)) {
                        self.advance();
                        let args = self.parse_args()?;
                        expr = ExprKind::OptionalMethodCall {
                            object: Box::new(expr),
                            method: member,
                            type_args,
                            args,
                        }
                        .spanned(self.finish_span(__start));
                    } else {
                        expr = ExprKind::OptionalFieldAccess {
                            object: Box::new(expr),
                            field: member,
                        }
                        .spanned(self.finish_span(__start));
                    }
                }
                Some(Token::LBracket) => {
                    self.advance();
                    if let Some((start, end, inclusive)) = self.try_parse_slice_spec() {
                        self.advance(); // consume `]`
                                        // `arr[a..b]` desugars to `arr.slice(a, b)` (and its
                                        // open-ended/inclusive variants) — the exact same AST
                                        // `.slice()` written by hand already produces, so type
                                        // checking, ownership and codegen need no changes at
                                        // all for slicing.
                        let args = match (start, end) {
                            (None, None) => Vec::new(),
                            (Some(start), None) => vec![start],
                            (None, Some(end)) => {
                                vec![
                                    Expr::synthetic(ExprKind::IntLit(0)),
                                    slice_end(end, inclusive),
                                ]
                            }
                            (Some(start), Some(end)) => vec![start, slice_end(end, inclusive)],
                        };
                        expr = ExprKind::MethodCall {
                            object: Box::new(expr),
                            method: "slice".to_string(),
                            method_span: self.finish_span(__start),
                            type_args: Vec::new(),
                            args,
                        }
                        .spanned(self.finish_span(__start));
                        continue;
                    }
                    let index = self.parse_expr()?;
                    self.expect(&Token::RBracket)?;
                    expr = ExprKind::IndexAccess {
                        object: Box::new(expr),
                        index: Box::new(index),
                    }
                    .spanned(self.finish_span(__start));
                }
                // expr(args)  — calling the result of an expression, as in
                // `makeAdder(5)(3)`. A call on a bare name never reaches here:
                // `parse_primary` already produced a `FnCall` for it.
                Some(Token::LParen) => {
                    self.advance();
                    let args = self.parse_args()?;
                    expr = ExprKind::CallValue {
                        callee: Box::new(expr),
                        type_args: Vec::new(),
                        args,
                    }
                    .spanned(self.finish_span(__start));
                }
                // expr? propagates a Result error and extracts its success
                // payload. The existing ternary operator also starts with `?`,
                // so consume postfix propagation only when the next token
                // clearly terminates or continues the postfix expression.
                Some(Token::Question)
                    if matches!(
                        self.peek2(),
                        Some(
                            Token::Semicolon
                                | Token::Comma
                                | Token::RParen
                                | Token::RBracket
                                | Token::RBrace
                                | Token::Dot
                                | Token::OptChain
                                | Token::As
                        ) | None
                    ) =>
                {
                    self.advance();
                    expr = ExprKind::Try(Box::new(expr)).spanned(self.finish_span(__start));
                }
                // expr!  (unwrap nullable). `Bang` immediately followed by
                // `in` or `is` is `not in` / `not is` instead (`not` lexes to
                // the same token as `!`), handled by `parse_comparison`;
                // postfix unwrap must not swallow it first. Missing `is` here
                // made `value not is string` an unwrap of `value`.
                Some(Token::Bang) if !matches!(self.peek2(), Some(Token::In | Token::Is)) => {
                    self.advance();
                    expr = ExprKind::Unwrap(Box::new(expr)).spanned(self.finish_span(__start));
                }
                // value as Type  (type assertion)
                Some(Token::As) => {
                    self.advance();
                    if matches!(self.peek(), Some(Token::Const)) {
                        self.advance();
                        expr = ExprKind::ConstAssert(Box::new(expr))
                            .spanned(self.finish_span(__start));
                    } else {
                        let ty = self.parse_type()?;
                        expr = ExprKind::TypeAssert {
                            value: Box::new(expr),
                            ty,
                        }
                        .spanned(self.finish_span(__start));
                    }
                }
                _ => break,
            }
        }

        if matches!(self.peek(), Some(Token::PlusPlus)) {
            self.advance();
            expr = ExprKind::PostfixIncr(Box::new(expr)).spanned(self.finish_span(__start));
        } else if matches!(self.peek(), Some(Token::MinusMinus)) {
            self.advance();
            expr = ExprKind::PostfixDecr(Box::new(expr)).spanned(self.finish_span(__start));
        }

        Ok(expr)
    }

    fn parse_primary(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        match self.peek().cloned() {
            Some(Token::StringLit(_)) => {
                if let Some(Token::StringLit(s)) = self.advance().cloned() {
                    Ok(ExprKind::StrLit(s).spanned(self.finish_span(__start)))
                } else {
                    unreachable!()
                }
            }
            Some(Token::RegexLit(_)) => {
                if let Some(Token::RegexLit(literal)) = self.advance().cloned() {
                    Ok(ExprKind::RegexLit {
                        pattern: literal.pattern,
                        flags: literal.flags,
                    }
                    .spanned(self.finish_span(__start)))
                } else {
                    unreachable!()
                }
            }
            Some(Token::TemplateLit(_)) => {
                if let Some(Token::TemplateLit(source)) = self.advance().cloned() {
                    self.parse_template_literal(&source)
                } else {
                    unreachable!()
                }
            }
            Some(Token::IntLit(_)) => {
                if let Some(Token::IntLit(n)) = self.advance().cloned() {
                    Ok(ExprKind::IntLit(n).spanned(self.finish_span(__start)))
                } else {
                    unreachable!()
                }
            }
            Some(Token::TypedIntLit(_)) => {
                if let Some(Token::TypedIntLit((value, ty))) = self.advance().cloned() {
                    Ok(ExprKind::TypeAssert {
                        value: Box::new(ExprKind::IntLit(value).spanned(self.previous_span())),
                        ty,
                    }
                    .spanned(self.finish_span(__start)))
                } else {
                    unreachable!()
                }
            }
            Some(Token::TypedUIntLit(_)) => {
                if let Some(Token::TypedUIntLit((value, ty))) = self.advance().cloned() {
                    Ok(ExprKind::TypeAssert {
                        value: Box::new(ExprKind::UIntLit(value).spanned(self.previous_span())),
                        ty,
                    }
                    .spanned(self.finish_span(__start)))
                } else {
                    unreachable!()
                }
            }
            Some(Token::IntOverflowLit(_)) => {
                let Some(Token::IntOverflowLit(raw)) = self.peek().cloned() else {
                    unreachable!();
                };
                match raw.parse::<u128>() {
                    Ok(value) => {
                        self.advance();
                        Ok(ExprKind::UIntLit(value).spanned(self.finish_span(__start)))
                    }
                    Err(_) => Err("integer literal does not fit in u128".to_string()),
                }
            }
            Some(Token::FloatLit(_)) => {
                if let Some(Token::FloatLit(f)) = self.advance().cloned() {
                    Ok(ExprKind::FloatLit(f).spanned(self.finish_span(__start)))
                } else {
                    unreachable!()
                }
            }
            Some(Token::SpecialFloatLit(_)) => {
                if let Some(Token::SpecialFloatLit(f)) = self.advance().cloned() {
                    Ok(ExprKind::FloatLit(f).spanned(self.finish_span(__start)))
                } else {
                    unreachable!()
                }
            }
            Some(Token::DecimalLit(_)) => {
                if let Some(Token::DecimalLit(value)) = self.advance().cloned() {
                    Ok(ExprKind::DecimalLit(value).spanned(self.finish_span(__start)))
                } else {
                    unreachable!()
                }
            }
            Some(Token::TypedFloatLit(_)) => {
                if let Some(Token::TypedFloatLit((value, ty))) = self.advance().cloned() {
                    Ok(ExprKind::TypeAssert {
                        value: Box::new(ExprKind::FloatLit(value).spanned(self.previous_span())),
                        ty,
                    }
                    .spanned(self.finish_span(__start)))
                } else {
                    unreachable!()
                }
            }
            Some(Token::FloatOverflowLit) => Err("float literal does not fit in f64".to_string()),
            Some(Token::True) => {
                self.advance();
                Ok(ExprKind::BoolLit(true).spanned(self.finish_span(__start)))
            }
            Some(Token::False) => {
                self.advance();
                Ok(ExprKind::BoolLit(false).spanned(self.finish_span(__start)))
            }
            Some(Token::Null) => {
                self.advance();
                Ok(ExprKind::Null.spanned(self.finish_span(__start)))
            }
            Some(Token::None) => {
                self.advance();
                Ok(ExprKind::None.spanned(self.finish_span(__start)))
            }
            Some(Token::Percent) => {
                self.advance();
                Ok(ExprKind::Topic.spanned(self.finish_span(__start)))
            }

            Some(Token::Typeof) => {
                self.advance();
                let expr = self.parse_unary()?;
                Ok(ExprKind::Typeof(Box::new(expr)).spanned(self.finish_span(__start)))
            }

            Some(Token::Comptime) => {
                self.advance();
                self.expect(&Token::LParen)?;
                let expr = self.parse_expr()?;
                self.expect(&Token::RParen)?;
                Ok(ExprKind::Comptime(Box::new(expr)).spanned(self.finish_span(__start)))
            }

            // [async] function [name](params): RetType { body }  — function expression
            Some(Token::Function) | Some(Token::Async) => {
                let is_async = matches!(self.peek(), Some(Token::Async));
                if matches!(self.peek(), Some(Token::Async)) {
                    self.advance(); // consume async
                }
                if matches!(self.peek(), Some(Token::Function)) {
                    self.advance();
                    // consume optional function name
                    if matches!(self.peek(), Some(Token::Ident(_))) {
                        self.advance();
                    }
                    let (type_params, params, ret_type, throws, body) =
                        self.parse_fn_body_parts()?;
                    return Ok(ExprKind::ArrowFn {
                        is_async,
                        type_params,
                        params,
                        ret_type,
                        throws,
                        body,
                    }
                    .spanned(self.finish_span(__start)));
                }
                let (type_params, params, ret_type, throws, body) = self.parse_arrow_fn_parts()?;
                Ok(ExprKind::ArrowFn {
                    is_async,
                    type_params,
                    params,
                    ret_type,
                    throws,
                    body,
                }
                .spanned(self.finish_span(__start)))
            }

            Some(Token::LBrace) => {
                self.advance();
                if matches!(self.peek(), Some(Token::Ellipsis)) {
                    self.advance();
                    let base = self.parse_expr()?;
                    let mut fields = Vec::new();
                    if matches!(self.peek(), Some(Token::Comma)) {
                        self.advance();
                    }
                    while !matches!(self.peek(), Some(Token::RBrace) | None) {
                        let field_start = self.start_span();
                        let is_ident = matches!(self.peek(), Some(Token::Ident(_)));
                        let name = match self.advance() {
                            Some(Token::Ident(name)) => name.clone(),
                            Some(Token::IntLit(value)) => value.to_string(),
                            Some(token) if keyword_as_name(token).is_some() => {
                                keyword_as_name(token).unwrap().to_string()
                            }
                            other => {
                                return Err(format!(
                                    "Expected object field, found {}",
                                    found(&other)
                                ));
                            }
                        };
                        // Shorthand (`{ name }`, sugar for `{ name: name }`): a
                        // field with no `:` is only legal when the name is a
                        // plain identifier — an int-literal or keyword field
                        // name has no matching local to reference, so those
                        // still require the explicit form.
                        let value = if matches!(self.peek(), Some(Token::Colon)) {
                            self.advance();
                            if matches!(self.peek(), Some(Token::TyVoid)) {
                                self.advance();
                                self.spanned(ExprKind::Ident("void".to_string()), field_start)
                            } else {
                                self.parse_expr()?
                            }
                        } else if is_ident {
                            self.spanned(ExprKind::Ident(name.clone()), field_start)
                        } else {
                            return Err(format!(
                                "error: field `{name}` has no shorthand form; write `{name}: value`"
                            ));
                        };
                        fields.push((name, value));
                        if matches!(self.peek(), Some(Token::Comma)) {
                            self.advance();
                        } else {
                            break;
                        }
                    }
                    self.expect(&Token::RBrace)?;
                    return Ok(ExprKind::ObjectUpdate {
                        base: Box::new(base),
                        fields,
                    }
                    .spanned(self.finish_span(__start)));
                }
                let mut fields = Vec::new();
                while !matches!(self.peek(), Some(Token::RBrace) | None) {
                    let field_start = self.start_span();
                    let is_ident = matches!(self.peek(), Some(Token::Ident(_)));
                    let name = match self.advance() {
                        Some(Token::Ident(name)) => name.clone(),
                        Some(Token::IntLit(value)) => value.to_string(),
                        Some(token) if keyword_as_name(token).is_some() => {
                            keyword_as_name(token).unwrap().to_string()
                        }
                        other => {
                            return Err(format!("Expected object field, found {}", found(&other)));
                        }
                    };
                    // Shorthand (`{ name }`, sugar for `{ name: name }`): only
                    // legal for a plain identifier field name, same reasoning
                    // as the `ObjectUpdate` branch above.
                    let value = if matches!(self.peek(), Some(Token::Colon)) {
                        self.advance();
                        if matches!(self.peek(), Some(Token::TyVoid)) {
                            self.advance();
                            self.spanned(ExprKind::Ident("void".to_string()), field_start)
                        } else {
                            self.parse_expr()?
                        }
                    } else if is_ident {
                        self.spanned(ExprKind::Ident(name.clone()), field_start)
                    } else {
                        return Err(format!(
                            "error: field `{name}` has no shorthand form; write `{name}: value`"
                        ));
                    };
                    fields.push((name, value));
                    if matches!(self.peek(), Some(Token::Comma)) {
                        self.advance();
                    } else {
                        break;
                    }
                }
                self.expect(&Token::RBrace)?;
                Ok(ExprKind::ObjectLit(fields).spanned(self.finish_span(__start)))
            }

            Some(Token::LBracket) => {
                self.advance();
                // Check for empty array first
                if matches!(self.peek(), Some(Token::RBracket)) {
                    self.advance();
                    return Ok(ExprKind::ArrayLit(Vec::new()).spanned(self.finish_span(__start)));
                }
                // Check for array spread at the beginning: [...a, ...]
                if matches!(self.peek(), Some(Token::Ellipsis)) {
                    // This is a spread at the beginning, parse as regular array literal
                    let mut values = Vec::new();
                    while !matches!(self.peek(), Some(Token::RBracket) | None) {
                        if matches!(self.peek(), Some(Token::Comma)) {
                            self.advance();
                        }
                        if matches!(self.peek(), Some(Token::RBracket)) {
                            break;
                        }
                        if matches!(self.peek(), Some(Token::Ellipsis)) {
                            let spread_start = self.start_span();
                            self.advance();
                            let spread_expr = self.parse_expr()?;
                            values.push(
                                self.spanned(ExprKind::Spread(Box::new(spread_expr)), spread_start),
                            );
                        } else {
                            values.push(self.parse_expr()?);
                        }
                    }
                    self.expect(&Token::RBracket)?;
                    return Ok(ExprKind::ArrayLit(values).spanned(self.finish_span(__start)));
                }
                // Parse the first element
                let first_element = self.parse_expr()?;
                // Check for array repeat syntax: [value; count]
                if matches!(self.peek(), Some(Token::Semicolon)) {
                    self.advance(); // consume ;
                    let count = self.parse_expr()?;
                    self.expect(&Token::RBracket)?;
                    return Ok(ExprKind::ArrayRepeat {
                        value: Box::new(first_element),
                        count: Box::new(count),
                    }
                    .spanned(self.finish_span(__start)));
                }
                // Regular array literal
                let mut values = vec![first_element];
                while !matches!(self.peek(), Some(Token::RBracket) | None) {
                    if matches!(self.peek(), Some(Token::Comma)) {
                        self.advance();
                    }
                    if matches!(self.peek(), Some(Token::RBracket)) {
                        break;
                    }
                    if matches!(self.peek(), Some(Token::Ellipsis)) {
                        let spread_start = self.start_span();
                        self.advance();
                        let spread_expr = self.parse_expr()?;
                        values.push(
                            self.spanned(ExprKind::Spread(Box::new(spread_expr)), spread_start),
                        );
                    } else {
                        values.push(self.parse_expr()?);
                    }
                }
                self.expect(&Token::RBracket)?;
                Ok(ExprKind::ArrayLit(values).spanned(self.finish_span(__start)))
            }

            Some(Token::LParen) => {
                let mark = self.mark();
                if let Ok((type_params, params, ret_type, throws, body)) =
                    self.parse_arrow_fn_parts()
                {
                    return Ok(ExprKind::ArrowFn {
                        is_async: false,
                        type_params,
                        params,
                        ret_type,
                        throws,
                        body,
                    }
                    .spanned(self.finish_span(__start)));
                }

                // Not an arrow function: backtrack and parse a parenthesized
                // expression. `reset` also clears any reserved-keyword error the
                // speculative parameter parse may have stashed, so a value like
                // `(x as f64)` is not misreported as `as` being used as a name.
                self.reset(mark);
                self.advance();
                let expr = self.parse_expr()?;
                self.expect(&Token::RParen)?;
                Ok(expr)
            }

            Some(Token::Ident(name)) => {
                let name = name.clone();
                let span = self.token_ranges.get(self.pos).cloned();
                // A bare-identifier arrow parameter (`x => ...`) spans just the
                // identifier, which is the token about to be consumed.
                let param_span = self.current_span();
                self.advance();
                // A word reserved for a future feature is never a valid value or
                // single-parameter arrow binding. Rejecting it here (E0003) also
                // covers `(and) => ...`, which backtracks into a parenthesized
                // expression whose inner primary is this identifier.
                if crate::keywords::is_reserved_future(&name) {
                    return Err(self.stash_reserved_error(
                        &name,
                        crate::keywords::ReservedKind::Future,
                        span,
                    ));
                }
                if matches!(self.peek(), Some(Token::Arrow)) {
                    // Unlike a future-reserved word, an ambient builtin (`print`,
                    // `assert`, ...) *is* a valid value on its own -- only
                    // rejected once confirmed as becoming a new binding here (a
                    // bare-identifier arrow parameter), never as a plain
                    // reference/call below.
                    if crate::keywords::is_ambient_builtin(&name) {
                        return Err(self.stash_reserved_error(
                            &name,
                            crate::keywords::ReservedKind::Builtin,
                            span,
                        ));
                    }
                    self.advance();
                    let body = if matches!(self.peek(), Some(Token::LBrace)) {
                        self.parse_block()?
                    } else {
                        let value = self.parse_expr()?;
                        let span = value.span;
                        vec![StmtKind::Return(Some(value)).spanned(span)]
                    };
                    return Ok(ExprKind::ArrowFn {
                        is_async: false,
                        type_params: Vec::new(),
                        params: vec![Param {
                            decorators: Vec::new(),
                            pattern: ParamPattern::Name(name),
                            ty: Type::Infer,
                            mutable: false,
                            optional: false,
                            default_value: None,
                            rest: false,
                            span: param_span,
                        }],
                        ret_type: Type::Infer,
                        throws: Vec::new(),
                        body,
                    }
                    .spanned(self.finish_span(__start)));
                }
                self.parse_expr_from_ident(name)
            }
            Some(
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
                | Token::TyDecimal,
            ) => {
                let name = match self.advance() {
                    Some(Token::TyI8) => "i8",
                    Some(Token::TyI16) => "i16",
                    Some(Token::TyI32) => "i32",
                    Some(Token::TyI64) => "i64",
                    Some(Token::TyI128) => "i128",
                    Some(Token::TyIsize) => "isize",
                    Some(Token::TyU8) => "u8",
                    Some(Token::TyU16) => "u16",
                    Some(Token::TyU32) => "u32",
                    Some(Token::TyU64) => "u64",
                    Some(Token::TyU128) => "u128",
                    Some(Token::TyUsize) => "usize",
                    Some(Token::TyF32) => "f32",
                    Some(Token::TyF64) => "f64",
                    Some(Token::TyF128) => "f128",
                    Some(Token::TyDecimal) => "decimal",
                    _ => unreachable!(),
                };
                self.parse_expr_from_ident(name.to_string())
            }

            Some(Token::If) => {
                self.advance();
                self.expect(&Token::LParen)?;
                let cond = self.parse_expr()?;
                self.expect(&Token::RParen)?;
                let then_block = self.parse_block()?;

                let else_block = if matches!(self.peek(), Some(Token::Else)) {
                    self.advance();
                    if matches!(self.peek(), Some(Token::If)) {
                        let value = self.parse_expr()?;
                        let span = value.span;
                        Some(vec![StmtKind::Expr(value).spanned(span)])
                    } else {
                        Some(self.parse_block()?)
                    }
                } else {
                    None
                };

                Ok(ExprKind::If {
                    cond: Box::new(cond),
                    then_block,
                    else_block,
                }
                .spanned(self.finish_span(__start)))
            }

            Some(Token::Loop) => {
                self.advance();
                let body = self.parse_block()?;
                Ok(ExprKind::Loop { body }.spanned(self.finish_span(__start)))
            }

            other => {
                let message = format!("Expected an expression, found {}", found(&other));
                Err(self.fail(message))
            }
        }
    }

    fn parse_template_literal(&self, source: &str) -> Result<Expr, String> {
        let __start = self.start_span();
        let mut parts = Vec::new();
        let mut text_start = 0;
        let bytes = source.as_bytes();
        let mut i = 0;

        while i + 1 < bytes.len() {
            if bytes[i] == b'\\' {
                i += 2;
                continue;
            }
            if bytes[i] != b'$' || bytes[i + 1] != b'{' {
                i += 1;
                continue;
            }

            if text_start < i {
                parts.push(TemplatePart::Text(crate::lexer::decode_string_content(
                    &source[text_start..i],
                )));
            }

            let expr_start = i + 2;
            let mut depth = 1;
            i = expr_start;
            while i < bytes.len() && depth > 0 {
                match bytes[i] {
                    b'{' => depth += 1,
                    b'}' => depth -= 1,
                    b'\"' | b'\'' => {
                        let quote = bytes[i];
                        i += 1;
                        while i < bytes.len() && bytes[i] != quote {
                            i += if bytes[i] == b'\\' { 2 } else { 1 };
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
            if depth != 0 {
                return Err("Unclosed interpolation in template literal".to_string());
            }

            let (expression_source, format_spec) =
                Self::split_template_format_spec(&source[expr_start..i - 1]);
            let tokens = crate::lexer::lex(expression_source)
                .map_err(|_| "Invalid token in template interpolation".to_string())?;
            let mut parser = Parser::new(tokens);
            let expression = parser.parse_expr()?;
            if parser.peek().is_some() {
                return Err("Unexpected token in template interpolation".to_string());
            }
            parts.push(TemplatePart::Expr(expression, format_spec));
            text_start = i;
        }

        if text_start < source.len() {
            parts.push(TemplatePart::Text(crate::lexer::decode_string_content(
                &source[text_start..],
            )));
        }
        Ok(ExprKind::TemplateLit(parts).spanned(self.finish_span(__start)))
    }

    /// Splits `${expr:spec}`'s inner source on the format specifier, if the
    /// text after the last `:` matches the tiny fixed grammar a specifier is
    /// (`.Nf` or `0Nd`) — `:` is not valid trailing expression syntax in
    /// tyrus, so this cannot misfire on a real expression, and checking only
    /// the suffix (not "is there a `:` anywhere") is what keeps a ternary or
    /// an object literal's own `:` inside the expression untouched.
    fn split_template_format_spec(source: &str) -> (&str, Option<FormatSpec>) {
        let Some(colon) = source.rfind(':') else {
            return (source, None);
        };
        let (expr_part, spec_part) = (&source[..colon], &source[colon + 1..]);
        match Self::parse_format_spec(spec_part) {
            Some(spec) => (expr_part, Some(spec)),
            None => (source, None),
        }
    }

    fn parse_format_spec(text: &str) -> Option<FormatSpec> {
        let is_digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        if let Some(digits) = text.strip_prefix('.').and_then(|s| s.strip_suffix('f')) {
            return is_digits(digits)
                .then(|| digits.parse().ok())
                .flatten()
                .map(FormatSpec::FixedPoint);
        }
        if let Some(digits) = text.strip_prefix('0').and_then(|s| s.strip_suffix('d')) {
            return is_digits(digits)
                .then(|| format!("0{digits}").parse().ok())
                .flatten()
                .map(FormatSpec::ZeroPadded);
        }
        None
    }

    /// Continues parsing after we already consumed an Ident token.
    fn parse_expr_from_ident(&mut self, name: String) -> Result<Expr, String> {
        // The caller already consumed the identifier, so the node's span opens on
        // that token rather than on the one the parser is looking at now.
        let __start = self.previous_span();
        let mark = self.mark();
        let type_args = if matches!(self.peek(), Some(Token::Lt)) {
            let parsed = (|| -> Result<Vec<Type>, String> {
                self.advance();
                let mut types = Vec::new();
                while !matches!(self.peek(), Some(Token::Gt) | None) {
                    types.push(self.parse_type()?);
                    if matches!(self.peek(), Some(Token::Comma)) {
                        self.advance();
                    } else {
                        break;
                    }
                }
                self.expect(&Token::Gt)?;
                if !matches!(self.peek(), Some(Token::LParen)) {
                    return Err("not a generic call".to_string());
                }
                Ok(types)
            })();
            match parsed {
                Ok(types) => types,
                Err(_) => {
                    self.reset(mark);
                    Vec::new()
                }
            }
        } else {
            Vec::new()
        };
        // name(args)  — function call
        if matches!(self.peek(), Some(Token::LParen)) {
            self.advance();
            let args = self.parse_args()?;
            return Ok(ExprKind::FnCall {
                callee: name,
                type_args,
                args,
            }
            .spanned(self.finish_span(__start)));
        }

        Ok(ExprKind::Ident(name).spanned(self.finish_span(__start)))
    }

    fn parse_args(&mut self) -> Result<Vec<Expr>, String> {
        Ok(self.parse_args_with_ranges()?.0)
    }

    fn parse_args_with_ranges(&mut self) -> Result<(Vec<Expr>, Vec<Range<usize>>), String> {
        let mut args = vec![];
        let mut argument_ranges = vec![];

        while !matches!(self.peek(), Some(Token::RParen) | None) {
            let argument_start = self.token_start(self.pos);
            if matches!(self.peek(), Some(Token::Ellipsis)) {
                // The spread covers `...expr`, so its span opens on the `...`.
                let spread_start = self.start_span();
                self.advance();
                let spread_expr = self.parse_expr()?;
                args.push(self.spanned(ExprKind::Spread(Box::new(spread_expr)), spread_start));
            } else {
                args.push(self.parse_expr()?);
            }
            argument_ranges.push(argument_start..self.previous_token_end());
            if matches!(self.peek(), Some(Token::Comma)) {
                self.advance();
            }
        }

        self.expect(&Token::RParen)?;
        Ok((args, argument_ranges))
    }

    // ── Destructuring ─────────────────────────────────────────────────────────

    fn parse_array_destructure(&mut self, mutable: bool) -> Result<Item, String> {
        let __stmt_start = self.start_span();
        let bindings = self.parse_array_destructure_bindings(mutable)?;
        self.expect(&Token::Eq)?;
        let value = self.parse_expr()?;
        self.skip_semicolon();
        Ok(Item::Stmt(
            StmtKind::ArrayDestructure {
                mutable,
                bindings,
                value,
            }
            .spanned(self.finish_span(__stmt_start)),
        ))
    }

    fn parse_object_destructure(&mut self, mutable: bool) -> Result<Item, String> {
        let __stmt_start = self.start_span();
        let bindings = self.parse_object_destructure_bindings(mutable)?;
        self.expect(&Token::Eq)?;
        let value = self.parse_expr()?;
        self.skip_semicolon();
        Ok(Item::Stmt(
            StmtKind::ObjectDestructure {
                mutable,
                bindings,
                value,
            }
            .spanned(self.finish_span(__stmt_start)),
        ))
    }

    fn parse_array_destructure_stmt(&mut self, mutable: bool) -> Result<Stmt, String> {
        let __stmt_start = self.start_span();
        let bindings = self.parse_array_destructure_bindings(mutable)?;
        self.expect(&Token::Eq)?;
        let value = self.parse_expr()?;
        self.skip_semicolon();
        Ok(StmtKind::ArrayDestructure {
            mutable,
            bindings,
            value,
        }
        .spanned(self.finish_span(__stmt_start)))
    }

    fn parse_object_destructure_stmt(&mut self, mutable: bool) -> Result<Stmt, String> {
        let __stmt_start = self.start_span();
        let bindings = self.parse_object_destructure_bindings(mutable)?;
        self.expect(&Token::Eq)?;
        let value = self.parse_expr()?;
        self.skip_semicolon();
        Ok(StmtKind::ObjectDestructure {
            mutable,
            bindings,
            value,
        }
        .spanned(self.finish_span(__stmt_start)))
    }

    fn parse_array_destructure_bindings(
        &mut self,
        mutable: bool,
    ) -> Result<Vec<DestructureBinding>, String> {
        self.advance(); // consume [
        let mut bindings = Vec::new();
        while !matches!(self.peek(), Some(Token::RBracket) | None) {
            // `_` discards the element: extracted and released like any
            // other local at scope exit, but under a synthesized name `_`
            // itself cannot spell, so it declares nothing a later `_` in the
            // same pattern could collide with and reading `_` afterward is
            // an ordinary "undeclared identifier" error. `self.pos` is
            // already used the same way for `for...of` destructure's
            // synthetic item name.
            let (name, discarded) = if matches!(self.peek(), Some(Token::Ident(s)) if s == "_") {
                self.advance();
                (format!("__tyrus_discard_{}", self.pos), true)
            } else {
                (self.expect_binding_ident(BindingKind::Variable)?, false)
            };
            let ty = Type::Infer;
            bindings.push(DestructureBinding {
                name,
                mutable,
                ty,
                discarded,
            });
            if matches!(self.peek(), Some(Token::Comma)) {
                self.advance();
            } else {
                break;
            }
        }
        self.expect(&Token::RBracket)?;
        Ok(bindings)
    }

    fn parse_object_destructure_bindings(
        &mut self,
        mutable: bool,
    ) -> Result<Vec<DestructureBinding>, String> {
        self.advance(); // consume {
        let mut bindings = Vec::new();
        while !matches!(self.peek(), Some(Token::RBrace) | None) {
            let name = self.expect_binding_ident(BindingKind::Variable)?;
            let ty = Type::Infer;
            bindings.push(DestructureBinding {
                name,
                mutable,
                ty,
                discarded: false,
            });
            if matches!(self.peek(), Some(Token::Comma)) {
                self.advance();
            } else {
                break;
            }
        }
        self.expect(&Token::RBrace)?;
        Ok(bindings)
    }

    // ── Arrow function ────────────────────────────────────────────────────────

    fn parse_arrow_fn_parts(&mut self) -> Result<ParsedFunctionParts, String> {
        let __stmt_start = self.start_span();
        let type_params = self.parse_type_params()?;
        self.type_parameter_scopes
            .push(type_params.iter().map(|param| param.name.clone()).collect());
        self.expect(&Token::LParen)?;
        let params = self.parse_params()?;
        self.expect(&Token::RParen)?;

        // : ReturnType
        let ret_type = if matches!(self.peek(), Some(Token::Colon)) {
            self.advance();
            if matches!(self.peek(), Some(Token::Arrow)) {
                Type::Infer
            } else {
                self.parse_type()?
            }
        } else {
            Type::Infer
        };

        let throws = self.parse_throws_clause()?;

        self.expect(&Token::Arrow)?;

        // => expr  (single expression body)
        if !matches!(self.peek(), Some(Token::LBrace)) {
            let expr = self.parse_expr()?;
            self.type_parameter_scopes.pop();
            return Ok((
                type_params,
                params,
                ret_type,
                throws,
                vec![StmtKind::Return(Some(expr)).spanned(self.finish_span(__stmt_start))],
            ));
        }

        // => { body }
        let body = self.parse_block()?;
        self.type_parameter_scopes.pop();
        Ok((type_params, params, ret_type, throws, body))
    }

    fn parse_throws_clause(&mut self) -> Result<Vec<Type>, String> {
        if !matches!(self.peek(), Some(Token::Throws)) {
            return Ok(Vec::new());
        }
        self.advance();
        let ty = self.parse_type()?;
        Ok(match ty {
            Type::Union(types) => types,
            ty => vec![ty],
        })
    }

    fn parse_fn_body_parts(&mut self) -> Result<ParsedFunctionParts, String> {
        let type_params = self.parse_type_params()?;
        self.type_parameter_scopes
            .push(type_params.iter().map(|p| p.name.clone()).collect());
        self.expect(&Token::LParen)?;
        let params = self.parse_params()?;
        self.expect(&Token::RParen)?;
        let ret_type = if matches!(self.peek(), Some(Token::Colon)) {
            self.advance();
            self.parse_type()?
        } else {
            Type::Infer
        };
        let throws = self.parse_throws_clause()?;
        let body = self.parse_block()?;
        self.type_parameter_scopes.pop();
        Ok((type_params, params, ret_type, throws, body))
    }

    fn parse_type_params(&mut self) -> Result<Vec<TypeParam>, String> {
        if !matches!(self.peek(), Some(Token::Lt)) {
            return Ok(Vec::new());
        }
        self.advance();
        let mut params = Vec::new();
        while !matches!(self.peek(), Some(Token::Gt) | None) {
            let name = self.expect_binding_ident(BindingKind::Type)?;
            let constraint = if matches!(self.peek(), Some(Token::Extends)) {
                self.advance();
                Some(self.parse_type()?)
            } else {
                None
            };
            params.push(TypeParam { name, constraint });
            if matches!(self.peek(), Some(Token::Comma)) {
                self.advance();
            } else {
                break;
            }
        }
        self.expect(&Token::Gt)?;
        Ok(params)
    }

    fn parse_params(&mut self) -> Result<Vec<Param>, String> {
        let mut params = vec![];

        while !matches!(self.peek(), Some(Token::RParen) | None) {
            let param_start = self.start_span();
            let decorators = self.parse_decorators()?;

            // ...name (rest parameter)
            let rest = if matches!(self.peek(), Some(Token::Ellipsis)) {
                self.advance();
                true
            } else {
                false
            };

            // mut name: Type  or  name: Type
            let mutable = if !rest && matches!(self.peek(), Some(Token::Ident(s)) if s == "mut") {
                self.advance();
                true
            } else {
                false
            };

            // Parse the parameter pattern: {x, y}, [a, b], or a simple name
            let pattern = match self.peek() {
                Some(Token::LBrace) => {
                    self.advance();
                    let mut names = vec![];
                    while !matches!(self.peek(), Some(Token::RBrace) | None) {
                        names.push(self.expect_binding_ident(BindingKind::Parameter)?);
                        if matches!(self.peek(), Some(Token::Comma)) {
                            self.advance();
                        }
                    }
                    if !matches!(self.peek(), Some(Token::RBrace)) {
                        return Err("Expected `}}` after object destructure pattern".to_string());
                    }
                    self.advance(); // RBrace
                    ParamPattern::Object(names)
                }
                Some(Token::LBracket) => {
                    self.advance();
                    let mut names = vec![];
                    while !matches!(self.peek(), Some(Token::RBracket) | None) {
                        names.push(self.expect_binding_ident(BindingKind::Parameter)?);
                        if matches!(self.peek(), Some(Token::Comma)) {
                            self.advance();
                        }
                    }
                    if !matches!(self.peek(), Some(Token::RBracket)) {
                        return Err("Expected `]` after array destructure pattern".to_string());
                    }
                    self.advance(); // RBracket
                    ParamPattern::Array(names)
                }
                _ => {
                    let name = self.expect_binding_ident(BindingKind::Parameter)?;
                    ParamPattern::Name(name)
                }
            };

            // name?: Type  (optional parameter — only for Name patterns)
            let optional = if let ParamPattern::Name(_) = &pattern {
                if matches!(self.peek(), Some(Token::Question)) {
                    self.advance();
                    true
                } else {
                    false
                }
            } else {
                false
            };

            // pattern: Type
            let ty = if matches!(self.peek(), Some(Token::Colon)) {
                self.advance();
                if matches!(self.peek(), Some(Token::RParen) | Some(Token::Comma)) {
                    Type::Infer
                } else {
                    self.parse_type()?
                }
            } else {
                Type::Infer
            };

            // name: Type = expr  (default value — only for Name patterns)
            let default_value = if let ParamPattern::Name(_) = &pattern {
                if matches!(self.peek(), Some(Token::Eq)) {
                    self.advance();
                    Some(Box::new(self.parse_expr()?))
                } else {
                    None
                }
            } else {
                None
            };

            params.push(Param {
                decorators,
                pattern,
                ty,
                mutable,
                optional,
                default_value,
                rest,
                span: self.finish_span(param_start),
            });

            if matches!(self.peek(), Some(Token::Comma)) {
                self.advance();
            }
        }

        // Validate: rest must be last, no duplicate rest
        let mut found_rest = false;
        for param in &params {
            if param.rest {
                if found_rest {
                    return Err("Only one rest parameter is allowed".to_string());
                }
                found_rest = true;
            }
        }
        if let Some(last) = params.last() {
            if params.iter().any(|p| p.rest) && !last.rest {
                return Err("Rest parameter must be last".to_string());
            }
        }

        Ok(params)
    }

    /// The statements of one `case`/`default` clause.
    ///
    /// A braced body is an ordinary block. A braceless body runs until the next
    /// `case`, `default` or the closing `}` — the ECMAScript rule — so
    /// `case 0: total += 1; break;` is a clause with two statements. Parsing
    /// only one left the following `break` stranded, which made valid switches
    /// fail and let `tyrus fmt` rewrite a braced clause into a form that no
    /// longer parsed.
    fn parse_switch_clause_body(&mut self) -> Result<Vec<Stmt>, String> {
        if matches!(self.peek(), Some(Token::LBrace)) {
            return self.parse_block();
        }
        let mut body = Vec::new();
        while !matches!(
            self.peek(),
            Some(Token::Case) | Some(Token::Default) | Some(Token::RBrace) | None
        ) {
            body.push(self.parse_stmt()?);
        }
        Ok(body)
    }

    fn parse_switch_stmt(&mut self) -> Result<Stmt, String> {
        let __stmt_start = self.start_span();
        self.advance();
        self.expect(&Token::LParen)?;
        let expr = self.parse_expr()?;
        self.expect(&Token::RParen)?;
        self.expect(&Token::LBrace)?;

        let mut cases = vec![];
        let mut default = None;
        let mut default_index = None;

        while !matches!(self.peek(), Some(Token::RBrace) | None) {
            match self.peek() {
                Some(Token::Case) => {
                    self.advance();
                    let value = self.parse_expr()?;
                    self.expect(&Token::Colon)?;
                    let body = self.parse_switch_clause_body()?;
                    cases.push(SwitchCase { value, body });
                }
                Some(Token::Default) => {
                    if default.is_some() {
                        return Err("Only one default clause is allowed in a switch".to_string());
                    }
                    self.advance();
                    self.expect(&Token::Colon)?;
                    let body = self.parse_switch_clause_body()?;
                    default = Some(body);
                    default_index = Some(cases.len());
                }
                _ => break,
            }
        }

        self.expect(&Token::RBrace)?;
        Ok(StmtKind::Switch {
            expr,
            cases,
            default,
            default_index,
        }
        .spanned(self.finish_span(__stmt_start)))
    }

    fn parse_match_stmt(&mut self) -> Result<Stmt, String> {
        let __stmt_start = self.start_span();
        self.advance();
        self.expect(&Token::LParen)?;
        let expr = self.parse_expr()?;
        self.expect(&Token::RParen)?;
        self.expect(&Token::LBrace)?;

        let mut arms = vec![];
        let default = None;

        while !matches!(self.peek(), Some(Token::RBrace) | None) {
            let __pattern_start = self.start_span();
            let pattern = self.parse_match_pattern()?;
            let pattern_span = self.finish_span(__pattern_start);
            let guard = if matches!(self.peek(), Some(Token::If)) {
                self.advance();
                self.expect(&Token::LParen)?;
                let guard_expr = self.parse_expr()?;
                self.expect(&Token::RParen)?;
                Some(guard_expr)
            } else {
                None
            };
            self.expect(&Token::Arrow)?;
            let (compact, body) = if matches!(self.peek(), Some(Token::LBrace)) {
                let body = self.parse_block()?;
                // A separator after a block arm is allowed but not required.
                self.skip_semicolon();
                (false, body)
            } else {
                let expression = self.parse_expr()?;
                let span = expression.span;
                self.expect(&Token::Semicolon)?;
                // A compact arm is an expression-returning arm, not an
                // expression statement. This keeps return checking, control
                // flow and code generation identical to block arms.
                (
                    true,
                    vec![Stmt::new(StmtKind::Return(Some(expression)), span)],
                )
            };
            arms.push(MatchArm {
                pattern,
                pattern_span,
                guard,
                compact,
                body,
            });
        }

        self.expect(&Token::RBrace)?;
        Ok(StmtKind::Match {
            expr,
            arms,
            default,
        }
        .spanned(self.finish_span(__stmt_start)))
    }

    fn parse_literal_expr(&mut self) -> Result<Expr, String> {
        let __start = self.start_span();
        match self.advance() {
            Some(Token::StringLit(s)) => {
                Ok(ExprKind::StrLit(s.clone()).spanned(self.finish_span(__start)))
            }
            Some(Token::RegexLit(literal)) => Ok(ExprKind::RegexLit {
                pattern: literal.pattern.clone(),
                flags: literal.flags.clone(),
            }
            .spanned(self.finish_span(__start))),
            Some(Token::IntLit(n)) => Ok(ExprKind::IntLit(*n).spanned(self.finish_span(__start))),
            Some(Token::IntOverflowLit(raw)) => raw
                .parse::<u128>()
                .map(|value| ExprKind::UIntLit(value).spanned(self.finish_span(__start)))
                .map_err(|_| "integer literal does not fit in u128".to_string()),
            Some(Token::FloatLit(f)) => {
                Ok(ExprKind::FloatLit(f.clone()).spanned(self.finish_span(__start)))
            }
            Some(Token::SpecialFloatLit(f)) => {
                Ok(ExprKind::FloatLit(f.clone()).spanned(self.finish_span(__start)))
            }
            Some(Token::FloatOverflowLit) => Err("float literal does not fit in f64".to_string()),
            Some(Token::True) => Ok(ExprKind::BoolLit(true).spanned(self.finish_span(__start))),
            Some(Token::False) => Ok(ExprKind::BoolLit(false).spanned(self.finish_span(__start))),
            Some(Token::Null) => Ok(ExprKind::Null.spanned(self.finish_span(__start))),
            Some(Token::None) => Ok(ExprKind::None.spanned(self.finish_span(__start))),
            other => Err(format!("Expected literal, found {}", found(&other))),
        }
    }

    fn parse_match_pattern(&mut self) -> Result<MatchPattern, String> {
        // Allow optional parentheses around patterns: (pattern) =>
        let parenthesized = matches!(self.peek(), Some(Token::LParen));
        if parenthesized {
            self.advance();
        }
        let result = self.parse_match_pattern_inner();
        if parenthesized {
            self.expect(&Token::RParen)?;
        }
        result
    }

    fn parse_match_pattern_inner(&mut self) -> Result<MatchPattern, String> {
        match self.peek() {
            Some(Token::Ident(s)) if s == "_" => {
                self.advance();
                Ok(MatchPattern::Wildcard)
            }
            Some(Token::Ident(s)) if s == "mut" => {
                self.advance();
                let span = self.token_ranges.get(self.pos).cloned();
                match self.advance().cloned() {
                    Some(Token::Ident(name)) => {
                        self.reject_reserved_name(&name, span)?;
                        Ok(MatchPattern::Binding(name))
                    }
                    other => Err(format!(
                        "Expected identifier after mut, found {}",
                        found(&other)
                    )),
                }
            }
            Some(Token::Ident(s)) => {
                let name = s.clone();
                let span = self.token_ranges.get(self.pos).cloned();
                self.advance();
                if matches!(name.as_str(), "Ok" | "Err")
                    && matches!(self.peek(), Some(Token::LParen))
                {
                    self.advance();
                    let binding = if matches!(self.peek(), Some(Token::RParen)) {
                        None
                    } else {
                        match self.advance().cloned() {
                            Some(Token::Ident(binding)) => Some(binding),
                            other => {
                                return Err(format!(
                                    "Expected identifier binding in `{name}(...)` match pattern, found {}",
                                    found(&other)
                                ));
                            }
                        }
                    };
                    self.expect(&Token::RParen)?;
                    return Ok(MatchPattern::ResultVariant {
                        success: name == "Ok",
                        binding,
                    });
                }
                self.reject_reserved_name(&name, span)?;
                // Check for enum variant pattern: EnumName.Variant or EnumName.Variant(payload)
                if matches!(self.peek(), Some(Token::Dot)) {
                    self.advance();
                    let variant_name = match self.advance() {
                        Some(Token::Ident(v)) => v.clone(),
                        other => {
                            return Err(format!(
                                "Expected variant name after `.` in enum pattern, found {}",
                                found(&other)
                            ));
                        }
                    };
                    // Check for payload binding
                    let binding = if matches!(self.peek(), Some(Token::LParen)) {
                        self.advance();
                        // Parse comma-separated patterns for tuple variant destructuring
                        let mut patterns = Vec::new();
                        while !matches!(self.peek(), Some(Token::RParen) | None) {
                            patterns.push(self.parse_match_pattern()?);
                            if matches!(self.peek(), Some(Token::Comma)) {
                                self.advance();
                            } else {
                                break;
                            }
                        }
                        self.expect(&Token::RParen)?;
                        let inner = if patterns.len() == 1 {
                            patterns.into_iter().next().unwrap()
                        } else {
                            MatchPattern::Tuple(patterns)
                        };
                        Some(Box::new(inner))
                    } else if matches!(self.peek(), Some(Token::LBrace)) {
                        // Struct variant pattern: EnumName.Variant { field1: x, field2: y }
                        self.advance();
                        let mut fields = vec![];
                        while !matches!(self.peek(), Some(Token::RBrace) | None) {
                            let field_name = match self.advance() {
                                Some(Token::Ident(f)) => f.clone(),
                                other => {
                                    return Err(format!(
                                        "Expected field name in struct pattern, found {}",
                                        found(&other)
                                    ));
                                }
                            };
                            let field_binding =
                                if matches!(self.peek(), Some(Token::Colon)) {
                                    self.advance();
                                    match self.parse_match_pattern()? {
                                        MatchPattern::Binding(name) => name,
                                        _ => return Err(
                                            "expected an identifier binding in enum struct pattern"
                                                .to_string(),
                                        ),
                                    }
                                } else {
                                    field_name.clone()
                                };
                            fields.push(ObjectMatchField {
                                key: field_name,
                                binding: Some(field_binding),
                                literal: None,
                            });
                            if matches!(self.peek(), Some(Token::Comma)) {
                                self.advance();
                            }
                        }
                        self.expect(&Token::RBrace)?;
                        Some(Box::new(MatchPattern::Object(fields)))
                    } else {
                        None
                    };
                    return Ok(MatchPattern::EnumVariant {
                        enum_name: name,
                        variant: variant_name,
                        binding,
                    });
                }
                Ok(MatchPattern::Binding(name))
            }
            Some(Token::LBrace) => {
                self.advance();
                let mut fields = vec![];
                while !matches!(self.peek(), Some(Token::RBrace) | None) {
                    let key = match self.advance() {
                        Some(Token::Ident(s)) => s.clone(),
                        other => {
                            return Err(format!(
                                "Expected identifier in object pattern, found {}",
                                found(&other)
                            ));
                        }
                    };
                    if matches!(self.peek(), Some(Token::Colon)) {
                        self.advance();
                        match self.peek() {
                            Some(Token::StringLit(_))
                            | Some(Token::IntLit(_))
                            | Some(Token::FloatLit(_))
                            | Some(Token::SpecialFloatLit(_))
                            | Some(Token::True)
                            | Some(Token::False)
                            | Some(Token::Null)
                            | Some(Token::None) => {
                                let value = self.parse_literal_expr()?;
                                fields.push(ObjectMatchField {
                                    key,
                                    binding: None,
                                    literal: Some(value),
                                });
                            }
                            Some(Token::Ident(name)) => {
                                let name = name.clone();
                                self.advance();
                                fields.push(ObjectMatchField {
                                    key,
                                    binding: Some(name),
                                    literal: None,
                                });
                            }
                            Some(other) => {
                                return Err(format!(
                                    "Expected literal or identifier after `:` in object pattern, found {other:?}"
                                ));
                            }
                            None => {
                                return Err(
                                    "Expected literal or identifier after `:` in object pattern"
                                        .to_string(),
                                );
                            }
                        }
                    } else {
                        fields.push(ObjectMatchField {
                            key: key.clone(),
                            binding: Some(key),
                            literal: None,
                        });
                    }
                    if matches!(self.peek(), Some(Token::Comma)) {
                        self.advance();
                    }
                }
                self.expect(&Token::RBrace)?;
                Ok(MatchPattern::Object(fields))
            }
            Some(Token::LBracket) => {
                let array_start = self.start_span();
                self.advance();
                let mut elements = vec![];
                while !matches!(self.peek(), Some(Token::RBracket) | None) {
                    let element_start = self.start_span();
                    let rest = matches!(self.peek(), Some(Token::Ellipsis));
                    if rest {
                        self.advance();
                    }
                    let pattern = self.parse_match_pattern()?;
                    elements.push(MatchArrayElement {
                        pattern,
                        kind: if rest {
                            MatchArrayElementKind::Rest
                        } else {
                            MatchArrayElementKind::Pattern
                        },
                        span: self.finish_span(element_start),
                    });
                    if matches!(self.peek(), Some(Token::Comma)) {
                        self.advance();
                    }
                }
                self.expect(&Token::RBracket)?;
                let rest_positions = elements
                    .iter()
                    .enumerate()
                    .filter_map(|(index, element)| element.is_rest().then_some(index))
                    .collect::<Vec<_>>();
                if rest_positions.len() > 1 {
                    let duplicate = &elements[rest_positions[1]];
                    return Err(self.stash_array_pattern_error(
                        "E0791",
                        "an array match pattern may contain at most one rest pattern",
                        duplicate.span,
                        "remove the extra rest pattern",
                    ));
                }
                if let Some(rest_index) = rest_positions.first() {
                    if *rest_index + 1 != elements.len() {
                        let rest = &elements[*rest_index];
                        return Err(self.stash_array_pattern_error(
                            "E0792",
                            "the rest pattern in an array match pattern must be the last element",
                            rest.span,
                            "move the rest pattern to the end of the array pattern",
                        ));
                    }
                    if !matches!(
                        &elements[*rest_index].pattern,
                        MatchPattern::Binding(_) | MatchPattern::Wildcard
                    ) {
                        let rest = &elements[*rest_index];
                        return Err(self.stash_array_pattern_error(
                            "E0793",
                            "an array rest pattern must bind an identifier or use `_`",
                            rest.span,
                            "replace the rest pattern with an identifier or `_`",
                        ));
                    }
                }
                Ok(MatchPattern::Array {
                    elements,
                    span: self.finish_span(array_start),
                })
            }
            // `..b` / `..=b` — open-start range. `parse_expr` cannot parse this
            // (it has no left operand to hang the range off of), so it is
            // handled here, before falling through to a literal pattern.
            Some(Token::DotDot) | Some(Token::DotDotEq) => {
                let inclusive = matches!(self.peek(), Some(Token::DotDotEq));
                self.advance();
                let end = self.parse_addition()?;
                Ok(MatchPattern::Range {
                    start: None,
                    end: Some(end),
                    inclusive,
                })
            }
            // Literal expressions, and `a..b` / `a..=b` / `a..` range patterns.
            // A range bound is parsed at `parse_addition` precedence, not
            // through `parse_expr`/`parse_range` — the latter would try to
            // consume an end for `a..` and fail on the `=>`/`if` that follows
            // an open-end range, the same reasoning as index-slicing's
            // `try_parse_slice_spec`.
            _ => {
                let expr = self.parse_addition()?;
                match self.peek() {
                    Some(Token::DotDot) => {
                        self.advance();
                        let end = if matches!(self.peek(), Some(Token::Arrow) | Some(Token::If)) {
                            None
                        } else {
                            Some(self.parse_addition()?)
                        };
                        return Ok(MatchPattern::Range {
                            start: Some(expr),
                            end,
                            inclusive: false,
                        });
                    }
                    Some(Token::DotDotEq) => {
                        self.advance();
                        let end = self.parse_addition()?;
                        return Ok(MatchPattern::Range {
                            start: Some(expr),
                            end: Some(end),
                            inclusive: true,
                        });
                    }
                    _ => {}
                }
                match &expr.kind() {
                    ExprKind::IntLit(_)
                    | ExprKind::FloatLit(_)
                    | ExprKind::StrLit(_)
                    | ExprKind::BoolLit(_)
                    | ExprKind::Null
                    | ExprKind::None => Ok(MatchPattern::Lit(expr)),
                    _ => Err(
                        "Expected pattern (wildcard _, binding, destructure, literal, or range)"
                            .to_string(),
                    ),
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/parser.rs"]
mod tests;
