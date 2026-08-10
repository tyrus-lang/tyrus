//! Capture analysis and generic type transformation helpers.

use super::*;
use tyrus_core::ast::ExprKind;
use tyrus_core::ast::FloatLiteral;
use tyrus_core::ast::StmtKind;

/// Whether `text` is a plain finite decimal literal — optional sign, digits, an
/// optional fraction, and an optional decimal exponent. This is the only shape
/// [`const_float_literal`] will hand to LLVM's string parser, which has no
/// error path of its own.
fn is_plain_decimal_literal(text: &str) -> bool {
    let text = text.strip_prefix(['+', '-']).unwrap_or(text);
    let (mantissa, exponent) = match text.split_once(['e', 'E']) {
        Some((mantissa, exponent)) => (mantissa, Some(exponent)),
        None => (text, None),
    };
    let (integer, fraction) = match mantissa.split_once('.') {
        Some((integer, fraction)) => (integer, Some(fraction)),
        None => (mantissa, None),
    };
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    digits(integer)
        && fraction.is_none_or(digits)
        && exponent
            .is_none_or(|exponent| digits(exponent.strip_prefix(['+', '-']).unwrap_or(exponent)))
}

/// Materialize a float constant of type `ty` from the literal's own decimal
/// text, so LLVM rounds the decimal straight to the target format.
///
/// Going through the `f64` value instead would round twice: once into `f64` at
/// parse time and again into `ty`. For `f128` that is not a rounding nicety but
/// real data loss — the extra ~60 mantissa bits arrive as zeros, so the wider
/// type silently delivered `f64` precision.
pub(super) fn const_float_literal<'ctx>(
    ty: FloatType<'ctx>,
    literal: &FloatLiteral,
) -> FloatValue<'ctx> {
    if is_plain_decimal_literal(literal.text()) {
        // SAFETY: `const_float_from_string` is unsafe because LLVM parses
        // without reporting failure; it is only reached with text just proven
        // to be a finite decimal literal, and never with the empty string its
        // own assertion rejects.
        unsafe { ty.const_float_from_string(literal.text()) }
    } else {
        // A synthesized literal whose text is not a plain decimal (an infinity
        // parsed out of the environment, say) still has a well-defined `f64`.
        ty.const_float(literal.value())
    }
}

pub(super) fn closure_captures(params: &[Param], body: &[Stmt]) -> HashSet<String> {
    let mut names = tyrus_core::ast::block_referenced_identifiers(body);
    for parameter in params {
        for name in parameter.pattern.binding_names() {
            names.remove(name);
        }
    }
    for statement in body {
        match statement.kind() {
            StmtKind::VarDecl { name, .. } => {
                names.remove(name);
            }
            StmtKind::ArrayDestructure { bindings, .. }
            | StmtKind::ObjectDestructure { bindings, .. } => {
                for binding in bindings {
                    names.remove(&binding.name);
                }
            }
            _ => {}
        }
    }
    names
}

pub(super) fn transparent_codegen_type(ty: &Type) -> &Type {
    match ty {
        Type::Infer => ty,
        Type::Ref(inner) | Type::MutRef(inner) | Type::Readonly(inner) => {
            transparent_codegen_type(inner)
        }
        _ => ty,
    }
}

/// Public compile function called by main.rs
pub(super) fn substitute_type(ty: &Type, substitutions: &HashMap<String, Type>) -> Type {
    match ty {
        Type::Generic(name) => substitutions
            .get(name)
            .cloned()
            .unwrap_or_else(|| ty.clone()),
        Type::Array(inner) => Type::Array(Box::new(substitute_type(inner, substitutions))),
        Type::Map(key, value) => Type::Map(
            Box::new(substitute_type(key, substitutions)),
            Box::new(substitute_type(value, substitutions)),
        ),
        Type::Set(value) => Type::Set(Box::new(substitute_type(value, substitutions))),
        Type::Tuple(elements) => Type::Tuple(
            elements
                .iter()
                .map(|element| substitute_type(element, substitutions))
                .collect(),
        ),
        Type::Ref(inner) => Type::Ref(Box::new(substitute_type(inner, substitutions))),
        Type::MutRef(inner) => Type::MutRef(Box::new(substitute_type(inner, substitutions))),
        Type::Optional(inner) => Type::Optional(Box::new(substitute_type(inner, substitutions))),
        Type::Function { params, ret } => Type::Function {
            params: params
                .iter()
                .map(|parameter| substitute_type(parameter, substitutions))
                .collect(),
            ret: Box::new(substitute_type(ret, substitutions)),
        },
        Type::GenericFunction {
            type_params,
            params,
            ret,
        } => Type::GenericFunction {
            type_params: type_params.clone(),
            params: params
                .iter()
                .map(|parameter| substitute_type(parameter, substitutions))
                .collect(),
            ret: Box::new(substitute_type(ret, substitutions)),
        },
        _ => ty.clone(),
    }
}

pub(super) fn infer_codegen_generics(
    expected: &Type,
    actual: &Type,
    substitutions: &mut HashMap<String, Type>,
) -> Result<(), String> {
    match (expected, actual) {
        (Type::Generic(name), actual) => match substitutions.get(name) {
            Some(existing) if existing != actual => Err(format!(
                "error: conflicting inferred types `{existing}` and `{actual}` for `{name}`"
            )),
            Some(_) => Ok(()),
            None => {
                substitutions.insert(name.clone(), actual.clone());
                Ok(())
            }
        },
        (Type::Array(expected), Type::Array(actual))
        | (Type::Ref(expected), Type::Ref(actual))
        | (Type::MutRef(expected), Type::MutRef(actual))
        | (Type::Optional(expected), Type::Optional(actual)) => {
            infer_codegen_generics(expected, actual, substitutions)
        }
        (Type::Tuple(expected), Type::Tuple(actual)) if expected.len() == actual.len() => expected
            .iter()
            .zip(actual)
            .try_for_each(|(expected, actual)| {
                infer_codegen_generics(expected, actual, substitutions)
            }),
        (
            Type::Function {
                params: expected_params,
                ret: expected_ret,
            },
            Type::Function {
                params: actual_params,
                ret: actual_ret,
            },
        ) => {
            for (expected, actual) in expected_params.iter().zip(actual_params) {
                infer_codegen_generics(expected, actual, substitutions)?;
            }
            infer_codegen_generics(expected_ret, actual_ret, substitutions)
        }
        _ => Ok(()),
    }
}

pub(super) fn mangle_type(ty: &Type) -> String {
    match ty {
        Type::Infer => "inferred".to_string(),
        Type::I8 => "i8".to_string(),
        Type::I16 => "i16".to_string(),
        Type::I32 => "i32".to_string(),
        Type::I64 => "i64".to_string(),
        Type::I128 => "i128".to_string(),
        Type::Isize => "isize".to_string(),
        Type::U8 => "u8".to_string(),
        Type::U16 => "u16".to_string(),
        Type::U32 => "u32".to_string(),
        Type::U64 => "u64".to_string(),
        Type::U128 => "u128".to_string(),
        Type::Usize => "usize".to_string(),
        Type::F32 => "f32".to_string(),
        Type::F64 => "f64".to_string(),
        Type::F128 => "f128".to_string(),
        Type::Bool => "bool".to_string(),
        Type::Char => "char".to_string(),
        Type::Regex => "regexp".to_string(),
        Type::Str => "string".to_string(),
        Type::Void => "void".to_string(),
        Type::Named(name) | Type::Generic(name) => name
            .chars()
            .map(|character| {
                if character.is_ascii_alphanumeric() {
                    character
                } else {
                    '_'
                }
            })
            .collect(),
        Type::Array(inner) => format!("array_{}", mangle_type(inner)),
        Type::Map(key, value) => format!("map_{}_to_{}", mangle_type(key), mangle_type(value)),
        Type::Set(value) => format!("set_{}", mangle_type(value)),
        Type::Range(element) => format!("range_{}", mangle_type(element)),
        Type::Tuple(elements) => format!(
            "tuple_{}",
            elements
                .iter()
                .map(mangle_type)
                .collect::<Vec<_>>()
                .join("_")
        ),
        Type::Readonly(inner) => format!("readonly_{}", mangle_type(inner)),
        Type::Ref(inner) => format!("ref_{}", mangle_type(inner)),
        Type::MutRef(inner) => format!("mut_ref_{}", mangle_type(inner)),
        Type::Optional(inner) => format!("optional_{}", mangle_type(inner)),
        Type::Function { params, ret } | Type::GenericFunction { params, ret, .. } => format!(
            "fn_{}_to_{}",
            params.iter().map(mangle_type).collect::<Vec<_>>().join("_"),
            mangle_type(ret)
        ),
        Type::Object(_) => "object".to_string(),
        Type::Union(variants) => format!(
            "union_{}",
            variants
                .iter()
                .map(mangle_type)
                .collect::<Vec<_>>()
                .join("_or_")
        ),
        Type::Unknown => "unknown".to_string(),
        Type::Never => "never".to_string(),
        Type::Lit(expr) => {
            let ut = match expr.as_ref().kind() {
                ExprKind::StrLit(_) => Type::Str,
                ExprKind::RegexLit { .. } => Type::Regex,
                ExprKind::IntLit(_) => Type::I32,
                ExprKind::UIntLit(_) => Type::U128,
                ExprKind::FloatLit(_) => Type::F64,
                ExprKind::BoolLit(_) => Type::Bool,
                _ => Type::Never,
            };
            format!("lit_{}", mangle_type(&ut))
        }
        Type::TypeQuery(expr) => format!("typeof_{}", expr_display(expr)),
        Type::Apply { name, args } => {
            let args = args.iter().map(mangle_type).collect::<Vec<_>>().join("_");
            format!("{name}_of_{args}")
        }
        Type::KeyOf(inner) => format!("keyof_{}", mangle_type(inner)),
        Type::Conditional { .. } => "conditional".to_string(),
        Type::InferVar(name) => format!("infer_{name}"),
    }
}

pub(super) fn field_storage_type(field: &Field) -> Type {
    if field.optional && !matches!(field.ty, Type::Optional(_)) {
        Type::Optional(Box::new(field.ty.clone()))
    } else {
        field.ty.clone()
    }
}

pub(super) fn is_integer_type(ty: &Type) -> bool {
    matches!(
        transparent_codegen_type(ty),
        Type::I8
            | Type::I16
            | Type::I32
            | Type::I64
            | Type::I128
            | Type::Isize
            | Type::U8
            | Type::U16
            | Type::U32
            | Type::U64
            | Type::U128
            | Type::Usize
    )
}

pub(super) fn is_unsigned_int_type(ty: &Type) -> bool {
    matches!(
        transparent_codegen_type(ty),
        Type::U8 | Type::U16 | Type::U32 | Type::U64 | Type::U128 | Type::Usize
    )
}

pub(super) fn is_float_type(ty: &Type) -> bool {
    matches!(
        transparent_codegen_type(ty),
        Type::F32 | Type::F64 | Type::F128
    )
}

pub(super) fn numeric_constant_type(type_name: &str, field: &str) -> Option<Type> {
    if !matches!(field, "MIN" | "MAX") {
        return None;
    }
    match type_name {
        "i8" => Some(Type::I8),
        "i16" => Some(Type::I16),
        "i32" => Some(Type::I32),
        "i64" => Some(Type::I64),
        "i128" => Some(Type::I128),
        "u8" => Some(Type::U8),
        "u16" => Some(Type::U16),
        "u32" => Some(Type::U32),
        "u64" => Some(Type::U64),
        "u128" => Some(Type::U128),
        "f32" => Some(Type::F32),
        "f64" => Some(Type::F64),
        "f128" => Some(Type::F128),
        _ => None,
    }
}

pub(super) fn is_functional_array_method(method: &str) -> bool {
    matches!(
        method,
        "map"
            | "filter"
            | "partition"
            | "some"
            | "every"
            | "find"
            | "findLast"
            | "findIndex"
            | "findLastIndex"
            | "forEach"
            | "reduce"
            | "reduceRight"
            | "sort"
            | "toSorted"
            | "flat"
            | "flatMap"
            | "count"
    )
}
