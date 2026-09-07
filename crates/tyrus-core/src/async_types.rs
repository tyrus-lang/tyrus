//! Public native types shared by async analysis, code generation, and editors.

use crate::ast::{Expr, ExprKind, Field, Type};
use crate::span::Span;
use std::collections::HashMap;

fn field(name: &str, ty: Type) -> Field {
    Field {
        name: name.to_string(),
        ty,
        readonly: true,
        optional: false,
        decorators: Vec::new(),
        span: Span::DUMMY,
    }
}

pub fn error_interfaces() -> HashMap<String, Vec<Field>> {
    HashMap::from([
        ("Error".to_string(), vec![field("message", Type::Str)]),
        (
            "AggregateError".to_string(),
            vec![
                field("message", Type::Str),
                field(
                    "errors",
                    Type::Array(Box::new(Type::Named("Error".to_string()))),
                ),
            ],
        ),
    ])
}

/// Whether a string initializer is lowered by a runtime operation that always
/// returns a newly allocated buffer. Async frame cleanup may only take ownership
/// when this proof is syntactic; arbitrary string-returning functions can still
/// return static or borrowed storage.
pub fn owned_string_frame_method(method: &str) -> bool {
    matches!(
        method,
        // `copy()` is the deep clone itself: it lowers to the same walk the
        // frame uses to take ownership, so its result is always a buffer of its
        // own. Leaving it out was worth a diagnostic of its own, because it is
        // the expression the compiler tells you to write: `E3081` refuses to
        // read a non-Copy field out of a value and points at `.copy()`, which
        // then could not be held across an `await`.
        "copy"
            | "slice"
            | "substring"
            | "trim"
            | "trimStart"
            | "trimEnd"
            | "toLowerCase"
            | "toUpperCase"
            | "concat"
            | "replace"
            | "repeat"
            | "padStart"
            | "padEnd"
            | "toSlugCase"
            | "toDashCase"
            | "toKebabCase"
            | "toPascalCase"
            | "toCamelCase"
            | "toSnakeCase"
            | "truncate"
            | "truncateEllipsis"
            | "stripHtml"
            | "escapeHtml"
            | "urlEncode"
            | "urlDecode"
    )
}

/// Whether an array-producing method returns a fresh element buffer. This is
/// sufficient ownership proof for arrays whose elements are Copy values.
pub fn owned_copy_array_frame_method(method: &str) -> bool {
    matches!(
        method,
        // See `owned_string_frame_method` for why `copy` belongs here.
        "copy"
            | "of"
            | "from"
            | "map"
            | "filter"
            | "toSorted"
            | "slice"
            | "concat"
            | "toReversed"
            | "shuffle"
            | "sample"
            | "with"
            | "values"
            | "keys"
            | "flat"
            | "flatMap"
    )
}

/// Whether a method on a native handle returns a string the caller owns.
///
/// Separate from [`owned_string_frame_method`] because that list is about
/// methods *on a string*, and asks for a `Str` receiver: a `TcpListener` never
/// matches it, so adding a name there would have been inert. All four natives
/// that answer an address build the text from it and hand back a fresh
/// allocation every time. Without this, reading an address into a local made an
/// `async` function refuse to compile at all.
pub fn owned_string_handle_method(method: &str) -> bool {
    matches!(method, "localAddress" | "peerAddress")
}

/// Whether a string method returns an array whose buffer and every string
/// element are newly allocated and may therefore receive deep cleanup.
pub fn owned_string_array_frame_method(method: &str) -> bool {
    matches!(
        method,
        // The clone `copy()` performs walks into the elements for a `string[]`,
        // so the frame owns the buffer and every string in it, which is exactly
        // what this list means.
        "copy"
            | "split"
            | "splice"
            | "slice"
            | "concat"
            | "toReversed"
            | "shuffle"
            | "sample"
            | "with"
            | "values"
    )
}

/// Whether an array literal owns only its pointer buffer while every string
/// element refers to static literal storage.
pub fn static_string_array_frame_literal(expression: &Expr) -> bool {
    matches!(
        expression.kind(),
        ExprKind::ArrayLit(values)
            if values.iter().all(|value| matches!(value.kind(), ExprKind::StrLit(_)))
    )
}
