//! The two bodies that have no shape, and what a route sees for each.
//!
//! `TextBody` and `BytesBody` name a body that is the value itself rather than
//! an object with fields: text as it was written, or bytes as they arrived.
//! Both are declared in the route, not inferred from what a handler passes or
//! from a content type the sender chose, because `response` and `body` are the
//! contract a reader of the route consults.
//!
//! The rule lives here because three parts of the compiler ask it and would
//! otherwise each carry a copy: the type checker, to give the handler's
//! `request` and `reply.send` the right type; code generation, to build the
//! value; and the route contract, which has to agree with the checker field for
//! field or the handler reads the wrong one.

use crate::ast::Type;

/// A body that is the text itself.
pub const TEXT_BODY: &str = "TextBody";

/// A body that is the bytes themselves.
pub const BYTES_BODY: &str = "BytesBody";

/// The value a shapeless body carries, or `None` for a schema with fields.
pub fn shapeless_body_type(schema: &str) -> Option<Type> {
    match schema {
        TEXT_BODY => Some(Type::Str),
        BYTES_BODY => Some(Type::Array(Box::new(Type::U8))),
        _ => None,
    }
}

/// Whether a schema names a body that has no fields to describe.
pub fn is_shapeless_body(schema: &str) -> bool {
    shapeless_body_type(schema).is_some()
}

/// The type a request channel has in the handler's `request`.
///
/// Only `body` can be shapeless: `params`, `query`, `headers` and `cookies` are
/// name-value pairs the runtime collected, and there is no single text or byte
/// string for them to be.
pub fn request_channel_type(channel: &str, schema: &str) -> Type {
    match shapeless_body_type(schema) {
        Some(ty) if channel == "body" => ty,
        _ => Type::Named(schema.to_string()),
    }
}
