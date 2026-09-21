//! Shared metadata for the public automatic data methods.
//!
//! The type checker, language server, and code generator must agree on the
//! method names and their dispatch kind. This module intentionally carries no
//! lowering logic: each implementation phase consumes the same registry.

use crate::ast::{Field, Type};
use std::collections::{HashMap, HashSet};

/// A public automatic data method recognized by the language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AutomaticDataMethod {
    Copy,
    Debug,
    Eq,
    JsonEncode,
    JsonDecode,
}

impl AutomaticDataMethod {
    /// Resolves an instance method name without claiming ordinary user-defined
    /// methods with the same name.
    pub fn instance(name: &str) -> Option<Self> {
        match name {
            "copy" => Some(Self::Copy),
            "toString" => Some(Self::Debug),
            "equals" => Some(Self::Eq),
            "toJson" => Some(Self::JsonEncode),
            _ => None,
        }
    }

    /// Resolves a static method name on a named data interface.
    pub fn static_method(name: &str) -> Option<Self> {
        match name {
            "fromJson" => Some(Self::JsonDecode),
            _ => None,
        }
    }

    /// The public spelling shown in diagnostics, completion, and hover.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Copy => "copy",
            Self::Debug => "toString",
            Self::Eq => "equals",
            Self::JsonEncode => "toJson",
            Self::JsonDecode => "fromJson",
        }
    }

    /// Whether the method is invoked from a type name rather than a value.
    pub const fn is_static(self) -> bool {
        matches!(self, Self::JsonDecode)
    }
}

/// Whether a type can be rendered by the Phase 2 automatic `toString()`.
///
/// The checker and editor completion both use this query so the editor never
/// offers the automatic method for a type the compiler will reject.
pub fn supports_debug(
    ty: &Type,
    interfaces: &HashMap<String, Vec<Field>>,
    data_interfaces: &HashSet<String>,
) -> bool {
    supports_debug_inner(ty, interfaces, data_interfaces, &mut HashSet::new())
}

/// Whether a type can be cloned by the Phase 2 automatic `copy()`.
pub fn supports_copy(
    ty: &Type,
    interfaces: &HashMap<String, Vec<Field>>,
    data_interfaces: &HashSet<String>,
) -> bool {
    supports_copy_inner(ty, interfaces, data_interfaces, &mut HashSet::new())
}

fn supports_copy_inner(
    ty: &Type,
    interfaces: &HashMap<String, Vec<Field>>,
    data_interfaces: &HashSet<String>,
    visiting: &mut HashSet<String>,
) -> bool {
    if ty.is_copy() || matches!(ty, Type::Str) {
        return true;
    }
    match ty {
        Type::Array(inner) | Type::Optional(inner) => {
            supports_copy_inner(inner, interfaces, data_interfaces, visiting)
        }
        Type::Tuple(elements) => elements
            .iter()
            .all(|element| supports_copy_inner(element, interfaces, data_interfaces, visiting)),
        Type::Object(fields) => fields
            .iter()
            .all(|field| supports_copy_inner(&field.ty, interfaces, data_interfaces, visiting)),
        Type::Named(name) => {
            if !data_interfaces.contains(name) || !visiting.insert(name.clone()) {
                return false;
            }
            let supported = interfaces.get(name).is_some_and(|fields| {
                fields.iter().all(|field| {
                    supports_copy_inner(&field.ty, interfaces, data_interfaces, visiting)
                })
            });
            visiting.remove(name);
            supported
        }
        _ => false,
    }
}

/// Whether a type can be compared by the Phase 2 automatic `equals()`.
pub fn supports_eq(
    ty: &Type,
    interfaces: &HashMap<String, Vec<Field>>,
    data_interfaces: &HashSet<String>,
) -> bool {
    supports_eq_inner(ty, interfaces, data_interfaces, &mut HashSet::new())
}

/// Which half of the JSON contract a type is being checked against.
///
/// The two directions are not symmetric. Writing a value only has to render
/// what is already in hand; reading has to rebuild an ownership-safe native
/// layout from arbitrary text, and to refuse everything it cannot. A shape can
/// therefore be encodable before it is decodable, and a discriminated union is
/// exactly that shape today.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonDirection {
    Encode,
    Decode,
}

/// Whether a type can be written by `toJson()`.
pub fn supports_json_encode(
    ty: &Type,
    interfaces: &HashMap<String, Vec<Field>>,
    data_interfaces: &HashSet<String>,
) -> bool {
    supports_json_in(ty, interfaces, data_interfaces, JsonDirection::Encode)
}

/// Whether a type can be read back by `Type.fromJson()`.
pub fn supports_json(
    ty: &Type,
    interfaces: &HashMap<String, Vec<Field>>,
    data_interfaces: &HashSet<String>,
) -> bool {
    supports_json_in(ty, interfaces, data_interfaces, JsonDirection::Decode)
}

fn supports_json_in(
    ty: &Type,
    interfaces: &HashMap<String, Vec<Field>>,
    data_interfaces: &HashSet<String>,
    direction: JsonDirection,
) -> bool {
    let Type::Named(name) = ty else {
        return false;
    };
    if !data_interfaces.contains(name) {
        return false;
    }
    let mut visiting = HashSet::new();
    supports_json_named(name, interfaces, data_interfaces, &mut visiting, direction)
}

fn supports_json_named(
    name: &str,
    interfaces: &HashMap<String, Vec<Field>>,
    data_interfaces: &HashSet<String>,
    visiting: &mut HashSet<String>,
    direction: JsonDirection,
) -> bool {
    if !data_interfaces.contains(name) || !visiting.insert(name.to_string()) {
        return false;
    }
    let supported = interfaces.get(name).is_some_and(|fields| {
        fields.iter().all(|field| {
            supports_json_inner(
                &field.ty,
                interfaces,
                data_interfaces,
                visiting,
                false,
                direction,
            )
        })
    });
    visiting.remove(name);
    supported
}

fn supports_json_inner(
    ty: &Type,
    interfaces: &HashMap<String, Vec<Field>>,
    data_interfaces: &HashSet<String>,
    visiting: &mut HashSet<String>,
    inside_array: bool,
    direction: JsonDirection,
) -> bool {
    match ty {
        Type::Optional(inner) if !inside_array => supports_json_inner(
            inner,
            interfaces,
            data_interfaces,
            visiting,
            false,
            direction,
        ),
        Type::Array(inner) if !inside_array => supports_json_inner(
            inner,
            interfaces,
            data_interfaces,
            visiting,
            true,
            direction,
        ),
        Type::Named(name) => {
            supports_json_named(name, interfaces, data_interfaces, visiting, direction)
        }
        // A discriminated union writes as the object its live variant already
        // is, and reads back by choosing the variant from the discriminant and
        // refusing text that matches none. Both directions need the same thing
        // of the shape: a field holding a distinct literal in each variant.
        Type::Union(variants) => {
            is_discriminated_union(variants)
                && variants.iter().all(|variant| {
                    supports_json_variant(variant, interfaces, data_interfaces, visiting, direction)
                })
        }
        Type::Str
        | Type::Bool
        | Type::I32
        | Type::I64
        | Type::U32
        | Type::U64
        | Type::F32
        | Type::F64
        | Type::Decimal => true,
        _ => false,
    }
}

/// Every field of one union variant, the literal discriminant included.
fn supports_json_variant(
    variant: &Type,
    interfaces: &HashMap<String, Vec<Field>>,
    data_interfaces: &HashSet<String>,
    visiting: &mut HashSet<String>,
    direction: JsonDirection,
) -> bool {
    let Type::Object(fields) = variant else {
        return false;
    };
    fields.iter().all(|field| {
        if let Type::Lit(literal) = &field.ty {
            return json_literal_is_renderable(literal);
        }
        supports_json_inner(
            &field.ty,
            interfaces,
            data_interfaces,
            visiting,
            false,
            direction,
        )
    })
}

/// A literal type carries its value in the type, and JSON can render it as long
/// as it is a string, a number or a boolean.
fn json_literal_is_renderable(literal: &crate::ast::Expr) -> bool {
    json_literal_key(literal).is_some()
}

/// The value a literal type holds, written so two literals can be compared by
/// value.
///
/// Comparing the expressions themselves would compare their source spans too,
/// which would make two variants that both declare `kind: "done"` look
/// distinct: exactly the union the discriminant cannot tell apart.
fn json_literal_key(literal: &crate::ast::Expr) -> Option<String> {
    use crate::ast::ExprKind;
    Some(match literal.kind() {
        ExprKind::StrLit(text) => format!("s{text}"),
        ExprKind::IntLit(value) => format!("i{value}"),
        ExprKind::UIntLit(value) => format!("u{value}"),
        ExprKind::FloatLit(value) => format!("f{}", value.value()),
        ExprKind::BoolLit(value) => format!("b{value}"),
        _ => return None,
    })
}

/// The field the variants are told apart by, when they have one.
pub fn union_discriminant_field(variants: &[Type]) -> Option<String> {
    if variants.len() < 2 {
        return None;
    }
    let Some(Type::Object(first)) = variants.first() else {
        return None;
    };
    first
        .iter()
        .find(|candidate| {
            matches!(candidate.ty, Type::Lit(_)) && discriminates(variants, &candidate.name)
        })
        .map(|field| field.name.clone())
}

/// The literal one variant declares for the discriminant, rendered the way the
/// runtime renders the value it reads: the text of a string, the digits of a
/// number, `true` or `false`.
pub fn union_variant_discriminant_text(variant: &Type, discriminant: &str) -> Option<String> {
    let Type::Object(fields) = variant else {
        return None;
    };
    let field = fields.iter().find(|field| field.name == discriminant)?;
    let Type::Lit(literal) = &field.ty else {
        return None;
    };
    use crate::ast::ExprKind;
    Some(match literal.kind() {
        ExprKind::StrLit(text) => text.clone(),
        ExprKind::IntLit(value) => value.to_string(),
        ExprKind::UIntLit(value) => value.to_string(),
        ExprKind::BoolLit(value) => value.to_string(),
        _ => return None,
    })
}

/// Whether `name` holds a distinct literal in every variant.
fn discriminates(variants: &[Type], name: &str) -> bool {
    let mut seen: Vec<String> = Vec::new();
    for variant in variants {
        let Type::Object(fields) = variant else {
            return false;
        };
        let Some(field) = fields.iter().find(|field| field.name == name) else {
            return false;
        };
        let Type::Lit(literal) = &field.ty else {
            return false;
        };
        let Some(written) = json_literal_key(literal) else {
            return false;
        };
        if seen.contains(&written) {
            return false;
        }
        seen.push(written);
    }
    true
}

/// Whether the variants form a discriminated union: every one an object, and
/// some shared field holding a distinct literal in each.
///
/// This is what makes the encoding honest. Without a discriminant the reader
/// cannot tell the variants apart, so writing one would produce JSON that means
/// nothing on its own.
pub fn is_discriminated_union(variants: &[Type]) -> bool {
    if variants.len() < 2 {
        return false;
    }
    let Some(Type::Object(first)) = variants.first() else {
        return false;
    };
    first.iter().any(|candidate| {
        matches!(candidate.ty, Type::Lit(_)) && discriminates(variants, &candidate.name)
    })
}

fn supports_eq_inner(
    ty: &Type,
    interfaces: &HashMap<String, Vec<Field>>,
    data_interfaces: &HashSet<String>,
    visiting: &mut HashSet<String>,
) -> bool {
    match ty {
        Type::Optional(inner) => supports_eq_inner(inner, interfaces, data_interfaces, visiting),
        Type::Array(_) => false,
        Type::Tuple(elements) => elements
            .iter()
            .all(|element| supports_eq_inner(element, interfaces, data_interfaces, visiting)),
        Type::Object(fields) => fields
            .iter()
            .all(|field| supports_eq_inner(&field.ty, interfaces, data_interfaces, visiting)),
        Type::Named(name) => {
            if !data_interfaces.contains(name) || !visiting.insert(name.clone()) {
                return false;
            }
            let supported = interfaces.get(name).is_some_and(|fields| {
                fields.iter().all(|field| {
                    supports_eq_inner(&field.ty, interfaces, data_interfaces, visiting)
                })
            });
            visiting.remove(name);
            supported
        }
        _ => true,
    }
}

fn supports_debug_inner(
    ty: &Type,
    interfaces: &HashMap<String, Vec<Field>>,
    data_interfaces: &HashSet<String>,
    visiting: &mut HashSet<String>,
) -> bool {
    if matches!(
        ty,
        Type::Str
            | Type::Bool
            | Type::Char
            | Type::I8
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
            | Type::F32
            | Type::F64
            | Type::F128
            | Type::Decimal
    ) {
        return true;
    }
    match ty {
        Type::Object(fields) => fields
            .iter()
            .all(|field| supports_debug_inner(&field.ty, interfaces, data_interfaces, visiting)),
        Type::Optional(inner) | Type::Array(inner) => {
            supports_debug_inner(inner, interfaces, data_interfaces, visiting)
        }
        Type::Union(variants) | Type::Tuple(variants) => variants
            .iter()
            .all(|variant| supports_debug_inner(variant, interfaces, data_interfaces, visiting)),
        Type::Named(name) => {
            if !data_interfaces.contains(name) || !visiting.insert(name.clone()) {
                return false;
            }
            let supported = interfaces.get(name).is_some_and(|fields| {
                fields.iter().all(|field| {
                    supports_debug_inner(&field.ty, interfaces, data_interfaces, visiting)
                })
            });
            visiting.remove(name);
            supported
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{supports_debug, AutomaticDataMethod};
    use crate::ast::{Field, Type};
    use std::collections::{HashMap, HashSet};

    #[test]
    fn recognizes_the_public_automatic_method_names() {
        assert_eq!(
            AutomaticDataMethod::instance("copy"),
            Some(AutomaticDataMethod::Copy)
        );
        assert_eq!(
            AutomaticDataMethod::instance("toString"),
            Some(AutomaticDataMethod::Debug)
        );
        assert_eq!(
            AutomaticDataMethod::instance("equals"),
            Some(AutomaticDataMethod::Eq)
        );
        assert_eq!(
            AutomaticDataMethod::instance("toJson"),
            Some(AutomaticDataMethod::JsonEncode)
        );
        assert_eq!(
            AutomaticDataMethod::static_method("fromJson"),
            Some(AutomaticDataMethod::JsonDecode)
        );
        assert_eq!(AutomaticDataMethod::instance("fromJson"), None);
        assert_eq!(AutomaticDataMethod::static_method("toJson"), None);
    }

    #[test]
    fn accepts_recursive_data_shapes_for_debug() {
        let mut interfaces = HashMap::new();
        interfaces.insert(
            "User".to_string(),
            vec![Field {
                name: "tags".to_string(),
                ty: Type::Array(Box::new(Type::Str)),
                readonly: false,
                optional: false,
                decorators: Vec::new(),
                span: crate::span::Span::DUMMY,
            }],
        );
        let data_interfaces = HashSet::from(["User".to_string()]);
        assert!(supports_debug(
            &Type::Named("User".to_string()),
            &interfaces,
            &data_interfaces
        ));
    }
}
