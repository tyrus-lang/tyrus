//! Type definitions and target constants for the `tyrus:algorithm` native module.

use crate::ast::*;
use crate::module_loader::ExportInfo;
use crate::span::Span;
use std::collections::HashMap;

// ─── Target constants ───

pub const UNION_FIND_NEW_TARGET: &str = "__tyrus_algorithm_union_find_new";
pub const UNION_FIND_FIND_TARGET: &str = "__tyrus_algorithm_union_find_find";
pub const UNION_FIND_UNION_TARGET: &str = "__tyrus_algorithm_union_find_union";
pub const UNION_FIND_CONNECTED_TARGET: &str = "__tyrus_algorithm_union_find_connected";
pub const UNION_FIND_SET_COUNT_TARGET: &str = "__tyrus_algorithm_union_find_set_count";
pub const UNION_FIND_FREE_TARGET: &str = "__tyrus_algorithm_union_find_free";

pub const BINARY_HEAP_NEW_TARGET: &str = "__tyrus_algorithm_binary_heap_new";
pub const BINARY_HEAP_PUSH_TARGET: &str = "__tyrus_algorithm_binary_heap_push";
pub const BINARY_HEAP_POP_TARGET: &str = "__tyrus_algorithm_binary_heap_pop";
pub const BINARY_HEAP_PEEK_TARGET: &str = "__tyrus_algorithm_binary_heap_peek";
pub const BINARY_HEAP_LEN_TARGET: &str = "__tyrus_algorithm_binary_heap_len";
pub const BINARY_HEAP_IS_EMPTY_TARGET: &str = "__tyrus_algorithm_binary_heap_is_empty";
pub const BINARY_HEAP_CLEAR_TARGET: &str = "__tyrus_algorithm_binary_heap_clear";
pub const BINARY_HEAP_FREE_TARGET: &str = "__tyrus_algorithm_binary_heap_free";

// ─── Helpers ───

fn algorithm_field(name: &str, ty: Type) -> Field {
    Field {
        name: name.to_string(),
        ty,
        readonly: false,
        optional: false,
        decorators: Vec::new(),
        span: Span::DUMMY,
    }
}

// ─── UnionFind interface fields ───

pub fn union_find_interface_fields() -> Vec<Field> {
    vec![
        algorithm_field(
            "find",
            Type::Function {
                params: vec![Type::Usize],
                ret: Box::new(Type::Usize),
            },
        ),
        algorithm_field(
            "union",
            Type::Function {
                params: vec![Type::Usize, Type::Usize],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "connected",
            Type::Function {
                params: vec![Type::Usize, Type::Usize],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "setCount",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Usize),
            },
        ),
    ]
}

// ─── BinaryHeap interface fields ───
//
// BinaryHeap<T> is generic; the element type is erased at the C ABI boundary.
// All methods operate on opaque pointers. The type parameter T is tracked only
// at the type-checker level.

pub fn binary_heap_interface_fields() -> Vec<Field> {
    vec![
        algorithm_field(
            "push",
            Type::Function {
                params: vec![Type::Unknown],
                ret: Box::new(Type::Void),
            },
        ),
        algorithm_field(
            "pop",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "peek",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "len",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Usize),
            },
        ),
        algorithm_field(
            "isEmpty",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Bool),
            },
        ),
        algorithm_field(
            "clear",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Void),
            },
        ),
    ]
}

// ─── Algorithm namespace exports ───

pub(crate) fn algorithm_builtins() -> HashMap<String, ExportInfo> {
    let mut builtins = HashMap::new();
    builtins.insert(
        "UnionFind".to_string(),
        ExportInfo {
            target: UNION_FIND_NEW_TARGET.to_string(),
            ty: Type::Function {
                params: vec![Type::Usize],
                ret: Box::new(Type::Named("UnionFind".to_string())),
            },
            interface_fields: Some(union_find_interface_fields()),
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    builtins.insert(
        "BinaryHeap".to_string(),
        ExportInfo {
            target: BINARY_HEAP_NEW_TARGET.to_string(),
            ty: Type::Function {
                params: vec![],
                ret: Box::new(Type::Named("BinaryHeap".to_string())),
            },
            interface_fields: Some(binary_heap_interface_fields()),
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    builtins
}

/// Returns all types with their interface fields for registration in `self.interfaces`.
pub fn algorithm_interface_fields() -> Vec<(String, Vec<Field>)> {
    vec![
        ("UnionFind".to_string(), union_find_interface_fields()),
        ("BinaryHeap".to_string(), binary_heap_interface_fields()),
    ]
}

/// Maps a type name and method to its runtime target constant.
pub fn algorithm_method_target(type_name: &str, method: &str) -> Option<&'static str> {
    match (type_name, method) {
        ("UnionFind", "find") => Some(UNION_FIND_FIND_TARGET),
        ("UnionFind", "union") => Some(UNION_FIND_UNION_TARGET),
        ("UnionFind", "connected") => Some(UNION_FIND_CONNECTED_TARGET),
        ("UnionFind", "setCount") => Some(UNION_FIND_SET_COUNT_TARGET),
        ("BinaryHeap", "push") => Some(BINARY_HEAP_PUSH_TARGET),
        ("BinaryHeap", "pop") => Some(BINARY_HEAP_POP_TARGET),
        ("BinaryHeap", "peek") => Some(BINARY_HEAP_PEEK_TARGET),
        ("BinaryHeap", "len") => Some(BINARY_HEAP_LEN_TARGET),
        ("BinaryHeap", "isEmpty") => Some(BINARY_HEAP_IS_EMPTY_TARGET),
        ("BinaryHeap", "clear") => Some(BINARY_HEAP_CLEAR_TARGET),
        _ => None,
    }
}

/// Returns whether a synchronous native algorithm method can raise a catchable `Error`.
pub fn algorithm_method_throws(_type_name: &str, _method: &str) -> bool {
    false
}

/// Returns parameter names for a given method, for LSP signature help.
pub fn algorithm_method_parameter_names(
    type_name: &str,
    method: &str,
) -> Option<&'static [&'static str]> {
    match (type_name, method) {
        ("UnionFind", "find") => Some(&["x"]),
        ("UnionFind", "union") => Some(&["x", "y"]),
        ("UnionFind", "connected") => Some(&["x", "y"]),
        ("UnionFind", "setCount") => Some(&[]),
        ("BinaryHeap", "push") => Some(&["item"]),
        ("BinaryHeap", "pop") => Some(&[]),
        ("BinaryHeap", "peek") => Some(&[]),
        ("BinaryHeap", "len") => Some(&[]),
        ("BinaryHeap", "isEmpty") => Some(&[]),
        ("BinaryHeap", "clear") => Some(&[]),
        _ => None,
    }
}
