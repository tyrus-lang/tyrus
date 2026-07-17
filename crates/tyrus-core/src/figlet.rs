//! Compile-time recognition of `figlet` (imported from `tyrus:utils`), which
//! renders text as a FIGlet ASCII-art banner. The font is a string literal
//! validated at compile time; the rendering itself happens in the runtime.

use crate::ast::Expr;
use crate::ast::ExprKind;

/// The marker type carried by the imported `figlet` symbol so uses are
/// recognized by shape and are not confused with a user-defined `figlet`.
pub const FIGLET_MARKER: &str = "__Figlet";

/// The font used when `figlet(text)` omits the font argument.
pub const DEFAULT_FONT: &str = "standard";

/// The FIGlet fonts bundled with the runtime, in completion order.
pub const FONT_NAMES: &[&str] = &["standard", "small", "big", "slant"];

pub fn is_known_font(name: &str) -> bool {
    FONT_NAMES.contains(&name)
}

/// A recognized `figlet(...)` call rooted at the special identifier.
pub enum FigletForm<'a> {
    /// `figlet(text)` or `figlet(text, "font")`.
    Rendered {
        text: &'a Expr,
        font: Option<&'a str>,
    },
    /// Rooted at `figlet`, but with the wrong number of arguments.
    Arity,
    /// The font argument is present but not a string literal.
    NonLiteralFont(&'a Expr),
}

/// Recognizes a `figlet(...)` call. Returns `None` when `expr` is not a `figlet`
/// use. `is_figlet` decides whether an identifier resolves to the imported
/// (non-shadowed) `figlet`.
pub fn as_figlet<'a>(expr: &'a Expr, is_figlet: &impl Fn(&str) -> bool) -> Option<FigletForm<'a>> {
    match expr.kind() {
        ExprKind::FnCall { callee, args, .. } if is_figlet(callee) => Some(match args.as_slice() {
            [text] => FigletForm::Rendered { text, font: None },
            [text, font] => match font {
                Expr {
                    kind: ExprKind::StrLit(name),
                    ..
                } => FigletForm::Rendered {
                    text,
                    font: Some(name),
                },
                _ => FigletForm::NonLiteralFont(font),
            },
            _ => FigletForm::Arity,
        }),
        _ => None,
    }
}

/// Whether `expr` is a bare `figlet` identifier (imported but never called).
pub fn is_incomplete_figlet(expr: &Expr, is_figlet: &impl Fn(&str) -> bool) -> bool {
    matches!(expr.kind(), ExprKind::Ident(name) if is_figlet(name))
}
