//! Type definitions and target constants for the `tyrus:encoding` native module.

use crate::ast::{Field, Type};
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
        _ => None,
    }
}

pub fn encoding_namespace_interface_fields() -> Vec<(String, Vec<Field>)> {
    vec![
        ("Utf8Namespace".to_string(), utf8_namespace_fields()),
        ("Utf16Namespace".to_string(), utf16_namespace_fields()),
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
    ])
}
