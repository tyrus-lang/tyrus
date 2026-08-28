//! Type definitions and target constants for the `tyrus:memory` native module.

use crate::ast::{Type, TypeParam};
use crate::module_loader::ExportInfo;
use std::collections::HashMap;

pub const ZEROIZE_TARGET: &str = "__tyrus_memory_zeroize";
pub const DROP_TARGET: &str = "__tyrus_memory_drop";
pub const SIZE_OF_TARGET: &str = "__tyrus_memory_size_of";
pub const ALIGN_OF_TARGET: &str = "__tyrus_memory_align_of";
pub const SWAP_TARGET: &str = "__tyrus_memory_swap";
pub const REPLACE_TARGET: &str = "__tyrus_memory_replace";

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

pub fn layout_query_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: Vec::new(),
        ret: Box::new(Type::Usize),
    }
}

pub fn swap_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![
            Type::Generic("T".to_string()),
            Type::Generic("T".to_string()),
        ],
        ret: Box::new(Type::Void),
    }
}

pub fn replace_type() -> Type {
    Type::GenericFunction {
        type_params: vec![TypeParam {
            name: "T".to_string(),
            constraint: None,
        }],
        params: vec![
            Type::Generic("T".to_string()),
            Type::Generic("T".to_string()),
        ],
        ret: Box::new(Type::Generic("T".to_string())),
    }
}

pub fn has_stable_layout(ty: &Type) -> bool {
    matches!(
        ty,
        Type::I8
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
            | Type::Bool
            | Type::Char
    )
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
        (
            "sizeOf".to_string(),
            ExportInfo {
                target: SIZE_OF_TARGET.to_string(),
                ty: layout_query_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "alignOf".to_string(),
            ExportInfo {
                target: ALIGN_OF_TARGET.to_string(),
                ty: layout_query_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "swap".to_string(),
            ExportInfo {
                target: SWAP_TARGET.to_string(),
                ty: swap_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "replace".to_string(),
            ExportInfo {
                target: REPLACE_TARGET.to_string(),
                ty: replace_type(),
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
    ])
}
