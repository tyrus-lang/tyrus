//! Built-in interfaces shared by the type checker and codegen.
//!
//! Both consumers need the exact same field list, in the exact same order,
//! for every interface registered here: the type checker uses it for
//! member-access type checking, and codegen's `llvm_type` lowers a
//! `Type::Named` interface to an LLVM struct whose field order must match
//! what the runtime's `#[repr(C)]` FFI structs (or, for `HttpRequest`, the
//! native HTTP server) actually produce. A single source keeps the two from
//! drifting out of sync — see `crates/tyrus-core/src/type_checker.rs` and
//! `crates/tyrus-codegen/src/core.rs`, which both call [`builtin_interfaces`].
//!
//! An interface whose fields are themselves parameterized by another native
//! module (e.g. crypto's namespace interfaces, CLI's prompt option
//! interfaces) is not here — each of those already has its own dedicated,
//! already-shared function (`crypto::crypto_namespace_interface_fields`,
//! `cli::option_interfaces`) that both consumers call directly.

use crate::ast::{Expr, ExprKind, Field, Type};
use crate::span::Span;
use std::collections::HashMap;

fn field(name: &str, ty: Type) -> Field {
    Field {
        name: name.to_string(),
        ty,
        readonly: false,
        optional: false,
        decorators: Vec::new(),
        span: Span::DUMMY,
    }
}

fn readonly_field(name: &str, ty: Type) -> Field {
    Field {
        readonly: true,
        ..field(name, ty)
    }
}

pub fn builtin_interfaces() -> HashMap<String, Vec<Field>> {
    HashMap::from([
        (
            "HttpRequest".to_string(),
            vec![
                field("method", Type::Str),
                field("path", Type::Str),
                field("body", Type::Str),
                field("params", Type::Str),
                field("query", Type::Str),
                field("headers", Type::Str),
                field("cookies", Type::Str),
            ],
        ),
        (
            "HttpResponse".to_string(),
            vec![
                field("status", Type::I32),
                field("body", Type::Str),
                field("cookies", Type::Str),
            ],
        ),
        (
            "HttpError".to_string(),
            vec![
                readonly_field("status", Type::I32),
                readonly_field("error", Type::Str),
                readonly_field("message", Type::Str),
            ],
        ),
        (
            "CorsOptions".to_string(),
            vec![
                field("origin", Type::Array(Box::new(Type::Str))),
                field("methods", Type::Array(Box::new(Type::Str))),
                field("allowedHeaders", Type::Array(Box::new(Type::Str))),
                field("exposedHeaders", Type::Array(Box::new(Type::Str))),
                field("credentials", Type::Bool),
                field("maxAge", Type::I32),
            ],
        ),
        (
            "ValidationIssue".to_string(),
            vec![
                readonly_field("target", Type::Str),
                readonly_field("validator", Type::Str),
                readonly_field("message", Type::Str),
            ],
        ),
        (
            "ValidationError".to_string(),
            vec![
                // A literal type, not a plain `Str`: `error.name` is
                // statically known to always be `"ValidationError"`. Codegen
                // resolves `Type::Lit` to its underlying primitive's LLVM
                // type before laying out the struct, so this does not change
                // the struct layout — it just gives the checker narrower
                // information than `Str` would.
                readonly_field(
                    "name",
                    Type::Lit(Box::new(Expr::synthetic(ExprKind::StrLit(
                        "ValidationError".to_string(),
                    )))),
                ),
                readonly_field("message", Type::Str),
                readonly_field(
                    "issues",
                    Type::Readonly(Box::new(Type::Array(Box::new(Type::Named(
                        "ValidationIssue".to_string(),
                    ))))),
                ),
            ],
        ),
        (
            "MemoryInfo".to_string(),
            vec![readonly_field("rss", Type::U64)],
        ),
        (
            "CpuUsage".to_string(),
            vec![
                readonly_field("user", Type::U64),
                readonly_field("system", Type::U64),
            ],
        ),
        (
            "UserInfo".to_string(),
            vec![
                readonly_field("username", Type::Str),
                readonly_field("homedir", Type::Str),
                readonly_field("shell", Type::Str),
            ],
        ),
        (
            "CpuInfo".to_string(),
            vec![
                readonly_field("model", Type::Str),
                readonly_field("speed", Type::U32),
            ],
        ),
        (
            "BatteryInfo".to_string(),
            vec![
                readonly_field("level", Type::F32),
                readonly_field("charging", Type::Bool),
                readonly_field("timeToFull", Type::Optional(Box::new(Type::U32))),
                readonly_field("timeToEmpty", Type::Optional(Box::new(Type::U32))),
            ],
        ),
    ])
}
