//! Public native types shared by async analysis, code generation, and editors.

use crate::ast::{Field, Type};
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
