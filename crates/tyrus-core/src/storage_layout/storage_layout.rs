//! The order in which the fields of an interface are kept in memory.
//!
//! Code generation stores the widest fields first, while an anonymous object
//! keeps them as written. Whoever needs to know that two types are laid out
//! alike before any code exists asks here.

use crate::ast::{Field, Type};
use crate::collections::HashSet;

/// The declared fields of an interface, by name.
pub type FieldsOf<'a> = &'a dyn Fn(&str) -> Option<&'a [Field]>;

pub fn storage_order(fields: &mut [Field], fields_of: FieldsOf) {
    fields.sort_by_key(|field| {
        let mut seen = HashSet::default();
        std::cmp::Reverse(field_weight(field, fields_of, &mut seen))
    });
}

fn field_weight(field: &Field, fields_of: FieldsOf, seen: &mut HashSet<String>) -> (u32, u32) {
    if field.optional {
        return (8, 8);
    }
    type_weight(&field.ty, fields_of, seen)
}

fn total<'f>(
    parts: impl Iterator<Item = &'f Field>,
    fields_of: FieldsOf,
    seen: &mut HashSet<String>,
) -> (u32, u32) {
    parts.fold((1, 0), |(align, size), field| {
        let (field_align, field_size) = field_weight(field, fields_of, seen);
        (align.max(field_align), size + field_size)
    })
}

/// The alignment and the size of a value, in that order, as code generation
/// weighs them.
fn type_weight(ty: &Type, fields_of: FieldsOf, seen: &mut HashSet<String>) -> (u32, u32) {
    const POINTER: (u32, u32) = (8, 8);
    match ty {
        Type::Readonly(inner) | Type::Ref(inner) | Type::MutRef(inner) => {
            type_weight(inner, fields_of, seen)
        }
        Type::Bool | Type::I8 | Type::U8 => (1, 1),
        Type::I16 | Type::U16 => (2, 2),
        Type::I32 | Type::U32 | Type::F32 | Type::Char => (4, 4),
        Type::I64 | Type::U64 | Type::F64 | Type::Isize | Type::Usize => (8, 8),
        Type::I128 | Type::U128 | Type::F128 => (16, 16),
        Type::Decimal => (16, 32),
        Type::Array(_) => (8, 24),
        Type::Str | Type::Regex => (8, 16),
        Type::Range(element) => {
            let (align, size) = type_weight(element, fields_of, seen);
            (align, size * 2 + 1)
        }
        Type::Tuple(elements) => elements.iter().fold((1, 0), |(align, size), element| {
            let (element_align, element_size) = type_weight(element, fields_of, seen);
            (align.max(element_align), size + element_size)
        }),
        Type::Object(fields) => total(fields.iter(), fields_of, seen),
        Type::Named(name) if seen.insert(name.clone()) => {
            fields_of(name).map_or(POINTER, |fields| total(fields.iter(), fields_of, seen))
        }
        _ => POINTER,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/storage_layout.rs"]
mod tests;
