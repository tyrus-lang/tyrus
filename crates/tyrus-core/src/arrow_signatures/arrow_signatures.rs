//! Writes the types an arrow function left to inference into the program.
//!
//! The type checker settles the parameters and the return type of an arrow
//! such as `(value: string) => value + value`, but code generation only reads
//! the annotations in the tree. Writing the checker's answer there gives both
//! the same types, instead of asking code generation to infer them again. The
//! type arguments a call of a generic function left out, recorded as a tuple,
//! are written down for the same reason.

use crate::ast::{Expr, ExprKind, Item, Param, Program, Type};
use crate::collections::HashMap;
use crate::span::Span;

/// Whether the arrow has a type for the checker to settle.
pub(crate) fn leaves_types_to_inference(params: &[Param], ret_type: &Type) -> bool {
    matches!(ret_type, Type::Infer)
        || params
            .iter()
            .any(|parameter| matches!(parameter.ty, Type::Infer))
}

pub(crate) fn annotate(program: &mut Program, signatures: &HashMap<Span, Type>) {
    if signatures.is_empty() {
        return;
    }
    for item in &mut program.items {
        let Some(signature) = signatures.get(&item.span()) else {
            continue;
        };
        if let Item::FnDecl {
            params, ret_type, ..
        } = item
        {
            write_signature(params, ret_type, signature);
        }
    }
    crate::ctfe::rewrite_expressions(program, &mut |expr| {
        if let Some(signature) = signatures.get(&expr.span) {
            annotate_arrow(expr, signature);
        }
        false
    });
}

/// Writes the default values a call of a local function left out into the call.
/// A closure is called through its type, which only says how many arguments it
/// takes.
pub(crate) fn complete_calls(program: &mut Program, omitted: &HashMap<Span, Vec<Expr>>) {
    if omitted.is_empty() {
        return;
    }
    crate::ctfe::rewrite_expressions(program, &mut |expr| {
        if let Some(defaults) = omitted.get(&expr.span)
            && let ExprKind::FnCall { args, .. } = &mut expr.kind
        {
            args.extend(defaults.iter().cloned());
        }
        false
    });
}

fn annotate_arrow(expr: &mut Expr, signature: &Type) {
    if let (ExprKind::FnCall { type_args, .. }, Type::Tuple(inferred)) = (&mut expr.kind, signature)
    {
        if type_args.is_empty() && inferred.iter().all(is_nameable) {
            type_args.clone_from(inferred);
        }
        return;
    }
    let ExprKind::ArrowFn {
        params, ret_type, ..
    } = &mut expr.kind
    else {
        return;
    };
    write_signature(params, ret_type, signature);
}

fn write_signature(params: &mut [Param], ret_type: &mut Type, signature: &Type) {
    let (Type::Function { params: types, ret }
    | Type::GenericFunction {
        params: types, ret, ..
    }) = signature
    else {
        return;
    };
    if types.len() != params.len() {
        return;
    }
    for (parameter, ty) in params.iter_mut().zip(types) {
        if matches!(parameter.ty, Type::Infer) && is_settled(ty) {
            parameter.ty = match ty {
                // The `?` of the parameter already says it.
                Type::Optional(inner) if parameter.optional => inner.as_ref().clone(),
                _ => ty.clone(),
            };
        }
    }
    if matches!(ret_type, Type::Infer) && is_settled(ret) {
        *ret_type = ret.as_ref().clone();
    }
}

/// Whether a program could write the type as a type argument. The type of an
/// object literal has no name: code generation picks the interface it builds.
fn is_nameable(ty: &Type) -> bool {
    match ty {
        Type::Object(_) | Type::Lit(_) => false,
        Type::Array(inner)
        | Type::Readonly(inner)
        | Type::Ref(inner)
        | Type::MutRef(inner)
        | Type::Optional(inner)
        | Type::Set(inner) => is_nameable(inner),
        Type::Map(first, second)
        | Type::Result {
            success: first,
            error: second,
        } => is_nameable(first) && is_nameable(second),
        Type::Tuple(types) | Type::Union(types) | Type::Apply { args: types, .. } => {
            types.iter().all(is_nameable)
        }
        Type::Function { params, ret } => params.iter().all(is_nameable) && is_nameable(ret),
        _ => is_settled(ty),
    }
}

/// Whether the type names a concrete layout. A value the checker could not
/// type stays unannotated, so code generation still reports it.
fn is_settled(ty: &Type) -> bool {
    match ty {
        Type::Infer | Type::Unknown | Type::Never => false,
        Type::Array(inner)
        | Type::Readonly(inner)
        | Type::Ref(inner)
        | Type::MutRef(inner)
        | Type::Optional(inner)
        | Type::Set(inner) => is_settled(inner),
        Type::Map(key, value) => is_settled(key) && is_settled(value),
        Type::Result { success, error } => is_settled(success) && is_settled(error),
        Type::Tuple(types) | Type::Union(types) => types.iter().all(is_settled),
        Type::Apply { args, .. } => args.iter().all(is_settled),
        Type::Object(fields) => fields.iter().all(|field| is_settled(&field.ty)),
        Type::Function { params, ret } => params.iter().all(is_settled) && is_settled(ret),
        _ => true,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/arrow_signatures.rs"]
mod tests;
