//! The single source for the string `typeof` produces.
//!
//! The type checker decides whether `typeof value === "..."` narrows, and code
//! generation produces the string the comparison is made against. When those
//! two lived as separate tables they drifted: `decimal` was in the checker's
//! and missing from the generator's, so the comparison was always false and the
//! branch the compiler proved reachable never ran, with no error anywhere. One
//! table, both callers.

use crate::ast::{ExprKind, Type};

/// The runtime type name of `ty`.
///
/// A tyrus type answers with its own name, not with JavaScript's collapsed
/// categories: `42` is `i32`, not `number`, and `[1, 2]` is `i32[]`, not
/// `object`. Only two shapes answer with a category, because they have no name
/// to give: an anonymous object type, and a function, whose full signature
/// would be a type expression rather than a tag.
pub fn typeof_name(ty: &Type) -> String {
    match ty {
        // A literal type is its value; at runtime the value is its underlying
        // type, which is what a `typeof` comparison can be written against.
        Type::Lit(expr) => match expr.kind() {
            ExprKind::StrLit(_) => "string".to_string(),
            ExprKind::RegexLit { .. } => typeof_name(&Type::Regex),
            ExprKind::IntLit(_) => "i32".to_string(),
            ExprKind::UIntLit(_) => "u128".to_string(),
            ExprKind::FloatLit(_) => "f64".to_string(),
            ExprKind::BoolLit(_) => "boolean".to_string(),
            ExprKind::Null | ExprKind::None => "never".to_string(),
            _ => "unknown".to_string(),
        },
        Type::Object(_) => "object".to_string(),
        Type::Function { .. } | Type::GenericFunction { .. } => "function".to_string(),
        Type::Named(name) => crate::module_loader::original_global_name(name).to_string(),
        Type::Array(element) => format!("{}[]", typeof_name(element)),
        Type::Optional(inner) => format!("{}?", typeof_name(inner)),
        Type::Readonly(inner) => typeof_name(inner),
        Type::Ref(inner) | Type::MutRef(inner) => typeof_name(inner),
        other => other.to_string(),
    }
}

/// Whether a value of `ty` answers `typeof` with `name`.
pub fn matches_typeof_name(ty: &Type, name: &str) -> bool {
    typeof_name(ty) == name
}
