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

/// A body produced incrementally by a byte stream.
pub const STREAM_BODY: &str = "StreamBody";

/// A body read as `multipart/form-data` parts.
pub const MULTIPART_BODY: &str = "MultipartBody";

/// The value a shapeless body carries, or `None` for a schema with fields.
pub fn shapeless_body_type(schema: &str) -> Option<Type> {
    match schema {
        TEXT_BODY => Some(Type::Str),
        BYTES_BODY => Some(Type::Array(Box::new(Type::U8))),
        STREAM_BODY => Some(Type::Apply {
            name: "ReadableStream".to_string(),
            args: vec![Type::Array(Box::new(Type::U8))],
        }),
        MULTIPART_BODY => Some(Type::Array(Box::new(Type::Named(
            "MultipartPart".to_string(),
        )))),
        _ => None,
    }
}

/// Whether a body of this shape can only be read, never written.
///
/// `MultipartBody` is the one: a route reads parts a sender wrote, and a server
/// that answers with multipart is rare enough that guessing at that contract
/// would be worse than not offering one. Saying so here keeps the refusal a
/// property of the type rather than a special case at the one place that asks.
pub fn is_request_only_body(schema: &str) -> bool {
    schema == MULTIPART_BODY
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

/// The verb a `fetch.<verb>(...)` names, as the method it sends.
///
/// Written on `fetch` itself rather than exported as bare `get`/`post`, which
/// would put those two names in the scope of every file that wanted one. The
/// verb sets the method, so writing `method` in the options of one is refused:
/// two places saying what a request is would eventually disagree.
pub fn fetch_verb_method(verb: &str) -> Option<&'static str> {
    Some(match verb {
        "get" => "GET",
        "post" => "POST",
        "put" => "PUT",
        "patch" => "PATCH",
        "delete" => "DELETE",
        "head" => "HEAD",
        "options" => "OPTIONS",
        "connect" => "CONNECT",
        "query" => "QUERY",
        "trace" => "TRACE",
        _ => return None,
    })
}
