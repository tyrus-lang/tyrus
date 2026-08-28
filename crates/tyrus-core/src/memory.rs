//! Type definitions and target constants for the `tyrus:memory` native module.

use crate::ast::{Type, TypeParam};
use crate::module_loader::ExportInfo;
use std::collections::HashMap;

pub const ZEROIZE_TARGET: &str = "__tyrus_memory_zeroize";
pub const DROP_TARGET: &str = "__tyrus_memory_drop";

pub fn zeroize_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![Type::Generic("T".to_string())],
        ret: Box::new(Type::Void),
    }
}

pub fn drop_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![Type::Generic("T".to_string())],
        ret: Box::new(Type::Void),
    }
}

pub(crate) fn memory_builtins() -> HashMap<String, ExportInfo> {
    HashMap::from([
        (
            "MemoryError".to_string(),
            ExportInfo {
                target: "MemoryError".to_string(),
                ty: Type::Named("MemoryError".to_string()),
                interface_fields: Some(crate::builtin_interfaces::memory_error_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "zeroize".to_string(),
            ExportInfo {
                target: ZEROIZE_TARGET.to_string(),
                ty: zeroize_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Type::Named("MemoryError".to_string())],
            },
        ),
        (
            "drop".to_string(),
            ExportInfo {
                target: DROP_TARGET.to_string(),
                ty: drop_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
    ])
}
