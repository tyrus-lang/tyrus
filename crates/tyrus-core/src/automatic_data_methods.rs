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

/// Whether a type can be encoded and decoded by the automatic JSON methods.
///
/// JSON has a narrower domain than debug output: values must have a stable JSON
/// representation and decoding must be able to recreate their ownership-safe
/// native layout without falling back to a lossy string conversion.
pub fn supports_json(
    ty: &Type,
    interfaces: &HashMap<String, Vec<Field>>,
    data_interfaces: &HashSet<String>,
) -> bool {
    let Type::Named(name) = ty else {
        return false;
    };
    if !data_interfaces.contains(name) {
        return false;
    }
    let mut visiting = HashSet::new();
    supports_json_named(name, interfaces, data_interfaces, &mut visiting)
}

fn supports_json_named(
    name: &str,
    interfaces: &HashMap<String, Vec<Field>>,
    data_interfaces: &HashSet<String>,
    visiting: &mut HashSet<String>,
) -> bool {
    if !data_interfaces.contains(name) || !visiting.insert(name.to_string()) {
        return false;
    }
    let supported = interfaces.get(name).is_some_and(|fields| {
        fields.iter().all(|field| {
            supports_json_inner(&field.ty, interfaces, data_interfaces, visiting, false)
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
) -> bool {
    match ty {
        Type::Optional(inner) if !inside_array => {
            supports_json_inner(inner, interfaces, data_interfaces, visiting, false)
        }
        Type::Array(inner) if !inside_array => {
            supports_json_inner(inner, interfaces, data_interfaces, visiting, true)
        }
        Type::Named(name) => supports_json_named(name, interfaces, data_interfaces, visiting),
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
