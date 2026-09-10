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
        "slice"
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
        "of" | "from"
            | "map"
            | "filter"
            | "zip"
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

/// Whether a string method returns an array whose buffer and every string
/// element are newly allocated and may therefore receive deep cleanup.
pub fn owned_string_array_frame_method(method: &str) -> bool {
    matches!(
        method,
        "split"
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
