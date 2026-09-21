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
    /// token, an incomplete prefix that more text could still complete.
    ///
    /// This exists for the REPL, which must tell `let x = (` (keep prompting)
    /// from `console.log(x];` (report now). It used to answer that by searching
    /// the message for `found EOF`, so the wording of a diagnostic was load
    /// bearing: rewording it turned every continuation prompt into an error.
    /// The parser knows the answer structurally, it is whether the cursor sat
    /// past the last token, so it states it here instead of encoding it in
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
/// the reader was shown `Some(Semicolon)`, the parser's own `Option` wrapper,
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
/// size for a single compilation unit. Generous, a real source file is orders
/// of magnitude smaller, but finite, so a giant crafted input fails cleanly.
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
/// (`arr[a..=b]`) needs `end + 1`, synthesized here since there is no source
/// token for it. A literal end is folded directly (`3` becomes `4`) rather
/// than wrapped in a `BinOp::Add`: two untyped integer literals added
/// together commit early to `i32` (`numeric_result`'s rule for
/// `IntegerLiteral op IntegerLiteral`), which would reject `.slice`'s
/// `usize` parameter, folding keeps the same untyped-literal flexibility a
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

#[path = "declarations/declarations.rs"]
mod declarations;
#[path = "expressions/expressions.rs"]
mod expressions;
#[path = "statements/statements.rs"]
mod statements;
#[path = "types/types.rs"]
mod types;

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
    /// the sentence above it is worse than no caret, the reader trusts the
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
    /// cosmetic, it moves the caret one token to the right of what the message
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
    pub(crate) fn start_span(&self) -> Span {
        self.current_span()
    }

    /// Closes a span opened by [`Parser::start_span`], covering every token the
    /// node consumed.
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

    /// Parse the initializer of a variable declaration after its type. A present
    /// `= expr` yields `Some(expr)`. An absent initializer (`let x: T;`) yields
    /// `None` for deferred initialization, which is only allowed for `let`, a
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
        // small stack a pathological input overflows around depth 30, before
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
                        // born, `E0003` from a binding helper, or a plain one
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

        while self.peek().is_some() {
            if matches!(self.peek(), Some(Token::Import)) {
                imports.push(self.parse_import()?);
                continue;
            }
            let mut exported = false;
            // `export default` names the reserved `default` key; any other
            // `export` either introduces a declaration or is a clause.
            let mut default_export_span = None;
            if matches!(self.peek(), Some(Token::Export)) {
                let export_start = self.start_span();
                self.advance();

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
        })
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

            // const name = (params): RetType => { ... } , arrow function
            if is_readonly
                && matches!(self.peek(), Some(Token::Eq))
                && (self.arrow_signature_follows_eq()
                    || matches!(self.peek2(), Some(Token::Async) | Some(Token::Function)))
            {
                return Err(READONLY_FUNCTION_MESSAGE.to_string());
            }
            // const name = (params): RetType => { ... } , arrow function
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

    // ── Expressions ──────────────────────────────────────────────────────────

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

        // `is` / `not is`, type check with narrowing. Same precedence level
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
    /// `None` when no `..`/`..=` is found, the bracket then holds a plain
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
                                        // open-ended/inclusive variants), the exact same AST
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
                // expr(args) , calling the result of an expression, as in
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

    /// Splits `${expr:spec}`'s inner source on the format specifier, if the
    /// text after the last `:` matches the tiny fixed grammar a specifier is
    /// (`.Nf` or `0Nd`), `:` is not valid trailing expression syntax in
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

    // ── Arrow function ────────────────────────────────────────────────────────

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

            // name?: Type  (optional parameter, only for Name patterns)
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

            // name: Type = expr  (default value, only for Name patterns)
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
}

#[cfg(test)]
#[path = "../../tests/unit/parser.rs"]
mod tests;
