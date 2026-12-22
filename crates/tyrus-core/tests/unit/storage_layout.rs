use super::storage_order;
use crate::ast::{Field, Type};
use crate::span::Span;

fn field(name: &str, ty: Type, optional: bool) -> Field {
    Field {
        name: name.to_string(),
        ty,
        readonly: false,
        optional,
        decorators: Vec::new(),
        span: Span::DUMMY,
    }
}

fn order(mut fields: Vec<Field>) -> Vec<String> {
    let inner = vec![
        field("wide", Type::I128, false),
        field("flag", Type::Bool, false),
    ];
    storage_order(&mut fields, &|name| {
        (name == "Inner").then_some(inner.as_slice())
    });
    fields.into_iter().map(|field| field.name).collect()
}

#[test]
fn the_widest_fields_come_first_and_ties_keep_the_written_order() {
    assert_eq!(
        order(vec![
            field("flag", Type::Bool, false),
            field("count", Type::U64, false),
            field("maybe", Type::I128, true),
            field("name", Type::Str, false),
            field("items", Type::Array(Box::new(Type::I32)), false),
        ]),
        ["items", "name", "count", "maybe", "flag"]
    );
}

#[test]
fn a_named_field_weighs_what_its_interface_holds() {
    assert_eq!(
        order(vec![
            field("items", Type::Array(Box::new(Type::I32)), false),
            field("inner", Type::Named("Inner".to_string()), false),
            field("other", Type::Named("Unknown".to_string()), false),
        ]),
        ["inner", "items", "other"]
    );
}
