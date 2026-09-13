//! Type definitions and target constants for the `tyrus:encoding` native module.

use crate::ast::{Expr, ExprKind, Field, Type};
use crate::module_loader::ExportInfo;
use crate::span::Span;
use std::collections::HashMap;

pub const UTF8_ENCODE_TARGET: &str = "__tyrus_encoding_utf8_encode";
pub const UTF8_DECODE_TARGET: &str = "__tyrus_encoding_utf8_decode";
pub const UTF8_DECODE_LOSSY_TARGET: &str = "__tyrus_encoding_utf8_decode_lossy";
pub const UTF16_ENCODE_TARGET: &str = "__tyrus_encoding_utf16_encode";
pub const UTF16_ENCODE_LE_TARGET: &str = "__tyrus_encoding_utf16_encode_le";
pub const UTF16_ENCODE_BE_TARGET: &str = "__tyrus_encoding_utf16_encode_be";
pub const UTF16_DECODE_TARGET: &str = "__tyrus_encoding_utf16_decode";
pub const UTF16_DECODE_LOSSY_TARGET: &str = "__tyrus_encoding_utf16_decode_lossy";
pub const UTF16_DECODE_LE_TARGET: &str = "__tyrus_encoding_utf16_decode_le";
pub const UTF16_DECODE_LE_LOSSY_TARGET: &str = "__tyrus_encoding_utf16_decode_le_lossy";
pub const UTF16_DECODE_BE_TARGET: &str = "__tyrus_encoding_utf16_decode_be";
pub const UTF16_DECODE_BE_LOSSY_TARGET: &str = "__tyrus_encoding_utf16_decode_be_lossy";
pub const HEX_ENCODE_TARGET: &str = "__tyrus_encoding_hex_encode";
pub const HEX_DECODE_TARGET: &str = "__tyrus_encoding_hex_decode";
pub const BASE64_ENCODE_TARGET: &str = "__tyrus_encoding_base64_encode";
pub const BASE64_DECODE_TARGET: &str = "__tyrus_encoding_base64_decode";
pub const BASE64URL_ENCODE_TARGET: &str = "__tyrus_encoding_base64url_encode";
pub const BASE64URL_DECODE_TARGET: &str = "__tyrus_encoding_base64url_decode";
pub const BASE32_ENCODE_TARGET: &str = "__tyrus_encoding_base32_encode";
pub const BASE32_DECODE_TARGET: &str = "__tyrus_encoding_base32_decode";
pub const RADIX_FORMAT_TARGET: &str = "__tyrus_encoding_radix_format";
pub const RADIX_PARSE_I64_TARGET: &str = "__tyrus_encoding_radix_parse_i64";
pub const RADIX_PARSE_U64_TARGET: &str = "__tyrus_encoding_radix_parse_u64";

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

fn u8_array() -> Type {
    Type::Array(Box::new(Type::U8))
}

fn u16_array() -> Type {
    Type::Array(Box::new(Type::U16))
}

pub fn utf8_namespace_fields() -> Vec<Field> {
    vec![
        field(
            "encode",
            Type::Function {
                params: vec![Type::Str],
                ret: Box::new(u8_array()),
            },
        ),
        field(
            "decode",
            Type::Function {
                params: vec![u8_array()],
                ret: Box::new(Type::Str),
            },
        ),
        field(
            "decodeLossy",
            Type::Function {
                params: vec![u8_array()],
                ret: Box::new(Type::Str),
            },
        ),
    ]
}

pub fn utf16_namespace_fields() -> Vec<Field> {
    vec![
        field(
            "encode",
            Type::Function {
                params: vec![Type::Str],
                ret: Box::new(u16_array()),
            },
        ),
        field(
            "encodeLE",
            Type::Function {
                params: vec![Type::Str],
                ret: Box::new(u8_array()),
            },
        ),
        field(
            "encodeBE",
            Type::Function {
                params: vec![Type::Str],
                ret: Box::new(u8_array()),
            },
        ),
        field(
            "decode",
            Type::Function {
                params: vec![u16_array()],
                ret: Box::new(Type::Str),
            },
        ),
        field(
            "decodeLossy",
            Type::Function {
                params: vec![u16_array()],
                ret: Box::new(Type::Str),
            },
        ),
        field(
            "decodeLE",
            Type::Function {
                params: vec![u8_array()],
                ret: Box::new(Type::Str),
            },
        ),
        field(
            "decodeLELossy",
            Type::Function {
                params: vec![u8_array()],
                ret: Box::new(Type::Str),
            },
        ),
        field(
            "decodeBE",
            Type::Function {
                params: vec![u8_array()],
                ret: Box::new(Type::Str),
            },
        ),
        field(
            "decodeBELossy",
            Type::Function {
                params: vec![u8_array()],
                ret: Box::new(Type::Str),
            },
        ),
    ]
}

pub fn hex_namespace_fields() -> Vec<Field> {
    vec![
        field(
            "encode",
            Type::Function {
                params: vec![u8_array()],
                ret: Box::new(Type::Str),
            },
        ),
        field(
            "decode",
            Type::Function {
                params: vec![Type::Str],
                ret: Box::new(u8_array()),
            },
        ),
    ]
}

pub fn base64_namespace_fields() -> Vec<Field> {
    vec![
        field(
            "encode",
            Type::Function {
                params: vec![u8_array()],
                ret: Box::new(Type::Str),
            },
        ),
        field(
            "decode",
            Type::Function {
                params: vec![Type::Str],
                ret: Box::new(u8_array()),
            },
        ),
    ]
}

pub fn base64_url_namespace_fields() -> Vec<Field> {
    vec![
        field(
            "encode",
            Type::Function {
                params: vec![u8_array()],
                ret: Box::new(Type::Str),
            },
        ),
        field(
            "decode",
            Type::Function {
                params: vec![Type::Str],
                ret: Box::new(u8_array()),
            },
        ),
    ]
}

pub fn base32_namespace_fields() -> Vec<Field> {
    vec![
        field(
            "encode",
            Type::Function {
                params: vec![u8_array()],
                ret: Box::new(Type::Str),
            },
        ),
        field(
            "decode",
            Type::Function {
                params: vec![Type::Str],
                ret: Box::new(u8_array()),
            },
        ),
    ]
}

/// The type of every `radix` base: `2 | 8 | 10 | 16`.
///
/// A literal union rather than `i32`, so an unsupported base is a compile-time
/// type error at the argument instead of a runtime failure every caller would
/// otherwise have to catch.
pub fn radix_base_type() -> Type {
    Type::Union(
        [2, 8, 10, 16]
            .into_iter()
            .map(|base| Type::Lit(Box::new(Expr::synthetic(ExprKind::IntLit(base)))))
            .collect(),
    )
}

pub fn radix_namespace_fields() -> Vec<Field> {
    vec![
        field(
            "format",
            Type::Function {
                params: vec![Type::I64, radix_base_type()],
                ret: Box::new(Type::Str),
            },
        ),
        field(
            "parseI64",
            Type::Function {
                params: vec![Type::Str, radix_base_type()],
                ret: Box::new(Type::I64),
            },
        ),
        field(
            "parseU64",
            Type::Function {
                params: vec![Type::Str, radix_base_type()],
                ret: Box::new(Type::U64),
            },
        ),
    ]
}

/// Whether a runtime target can throw `EncodingError`.
///
/// Only strict decoders and radix parsing reject input. Encoders, lossy
/// decoders, and `radix.format` accept every value their parameter types allow,
/// and the runtime aborts instead of throwing when a contract upstream is
/// broken, so they must not force callers to catch.
pub fn encoding_target_throws(target: &str) -> bool {
    matches!(
        target,
        UTF8_DECODE_TARGET
            | UTF16_DECODE_TARGET
            | UTF16_DECODE_LE_TARGET
            | UTF16_DECODE_BE_TARGET
            | HEX_DECODE_TARGET
            | BASE64_DECODE_TARGET
            | BASE64URL_DECODE_TARGET
            | BASE32_DECODE_TARGET
            | RADIX_PARSE_I64_TARGET
            | RADIX_PARSE_U64_TARGET
    )
}

/// Whether calling `method` on an encoding namespace type (`Utf8Namespace`,
/// `RadixNamespace`, ...) can throw `EncodingError`. Keyed by the namespace
/// type rather than the local name, so an aliased import is checked the same.
pub fn encoding_method_throws(namespace_type: &str, method: &str) -> bool {
    let namespace = match namespace_type {
        "Utf8Namespace" => "utf8",
        "Utf16Namespace" => "utf16",
        "HexNamespace" => "hex",
        "Base64Namespace" => "base64",
        "Base64UrlNamespace" => "base64Url",
        "Base32Namespace" => "base32",
        "RadixNamespace" => "radix",
        _ => return false,
    };
    encoding_method_target(namespace, method).is_some_and(encoding_target_throws)
}

pub fn encoding_method_target(namespace: &str, method: &str) -> Option<&'static str> {
    match (namespace, method) {
        ("utf8", "encode") => Some(UTF8_ENCODE_TARGET),
        ("utf8", "decode") => Some(UTF8_DECODE_TARGET),
        ("utf8", "decodeLossy") => Some(UTF8_DECODE_LOSSY_TARGET),
        ("utf16", "encode") => Some(UTF16_ENCODE_TARGET),
        ("utf16", "encodeLE") => Some(UTF16_ENCODE_LE_TARGET),
        ("utf16", "encodeBE") => Some(UTF16_ENCODE_BE_TARGET),
        ("utf16", "decode") => Some(UTF16_DECODE_TARGET),
        ("utf16", "decodeLossy") => Some(UTF16_DECODE_LOSSY_TARGET),
        ("utf16", "decodeLE") => Some(UTF16_DECODE_LE_TARGET),
        ("utf16", "decodeLELossy") => Some(UTF16_DECODE_LE_LOSSY_TARGET),
        ("utf16", "decodeBE") => Some(UTF16_DECODE_BE_TARGET),
        ("utf16", "decodeBELossy") => Some(UTF16_DECODE_BE_LOSSY_TARGET),
        ("hex", "encode") => Some(HEX_ENCODE_TARGET),
        ("hex", "decode") => Some(HEX_DECODE_TARGET),
        ("base64", "encode") => Some(BASE64_ENCODE_TARGET),
        ("base64", "decode") => Some(BASE64_DECODE_TARGET),
        ("base64Url", "encode") => Some(BASE64URL_ENCODE_TARGET),
        ("base64Url", "decode") => Some(BASE64URL_DECODE_TARGET),
        ("base32", "encode") => Some(BASE32_ENCODE_TARGET),
        ("base32", "decode") => Some(BASE32_DECODE_TARGET),
        ("radix", "format") => Some(RADIX_FORMAT_TARGET),
        ("radix", "parseI64") => Some(RADIX_PARSE_I64_TARGET),
        ("radix", "parseU64") => Some(RADIX_PARSE_U64_TARGET),
        _ => None,
    }
}

pub fn encoding_namespace_interface_fields() -> Vec<(String, Vec<Field>)> {
    vec![
        ("Utf8Namespace".to_string(), utf8_namespace_fields()),
        ("Utf16Namespace".to_string(), utf16_namespace_fields()),
        ("HexNamespace".to_string(), hex_namespace_fields()),
        ("Base64Namespace".to_string(), base64_namespace_fields()),
        (
            "Base64UrlNamespace".to_string(),
            base64_url_namespace_fields(),
        ),
        ("Base32Namespace".to_string(), base32_namespace_fields()),
        ("RadixNamespace".to_string(), radix_namespace_fields()),
    ]
}

pub(crate) fn encoding_builtins() -> HashMap<String, ExportInfo> {
    HashMap::from([
        (
            "EncodingError".to_string(),
            ExportInfo {
                target: "EncodingError".to_string(),
                ty: Type::Named("EncodingError".to_string()),
                interface_fields: Some(crate::builtin_interfaces::encoding_error_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "utf8".to_string(),
            ExportInfo {
                target: "utf8".to_string(),
                ty: Type::Named("Utf8Namespace".to_string()),
                interface_fields: Some(utf8_namespace_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "utf16".to_string(),
            ExportInfo {
                target: "utf16".to_string(),
                ty: Type::Named("Utf16Namespace".to_string()),
                interface_fields: Some(utf16_namespace_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "hex".to_string(),
            ExportInfo {
                target: "hex".to_string(),
                ty: Type::Named("HexNamespace".to_string()),
                interface_fields: Some(hex_namespace_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "base64".to_string(),
            ExportInfo {
                target: "base64".to_string(),
                ty: Type::Named("Base64Namespace".to_string()),
                interface_fields: Some(base64_namespace_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "base64Url".to_string(),
            ExportInfo {
                target: "base64Url".to_string(),
                ty: Type::Named("Base64UrlNamespace".to_string()),
                interface_fields: Some(base64_url_namespace_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "base32".to_string(),
            ExportInfo {
                target: "base32".to_string(),
                ty: Type::Named("Base32Namespace".to_string()),
                interface_fields: Some(base32_namespace_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "radix".to_string(),
            ExportInfo {
                target: "radix".to_string(),
                ty: Type::Named("RadixNamespace".to_string()),
                interface_fields: Some(radix_namespace_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
    ])
}
