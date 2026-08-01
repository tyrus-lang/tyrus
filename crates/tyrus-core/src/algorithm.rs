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

pub const COUNTER_NEW_TARGET: &str = "__tyrus_algorithm_counter_new";
pub const COUNTER_FROM_ARRAY_TARGET: &str = "__tyrus_algorithm_counter_from_array";
pub const COUNTER_ADD_TARGET: &str = "__tyrus_algorithm_counter_add";
pub const COUNTER_REMOVE_TARGET: &str = "__tyrus_algorithm_counter_remove";
pub const COUNTER_COUNT_TARGET: &str = "__tyrus_algorithm_counter_count";
pub const COUNTER_MOST_COMMON_TARGET: &str = "__tyrus_algorithm_counter_most_common";
pub const COUNTER_TOTAL_TARGET: &str = "__tyrus_algorithm_counter_total";
pub const COUNTER_UNIQUE_TARGET: &str = "__tyrus_algorithm_counter_unique";
pub const COUNTER_CLEAR_TARGET: &str = "__tyrus_algorithm_counter_clear";
pub const COUNTER_IS_EMPTY_TARGET: &str = "__tyrus_algorithm_counter_is_empty";
pub const COUNTER_FREE_TARGET: &str = "__tyrus_algorithm_counter_free";

pub const DEQUE_NEW_TARGET: &str = "__tyrus_algorithm_deque_new";
pub const DEQUE_PUSH_FRONT_TARGET: &str = "__tyrus_algorithm_deque_push_front";
pub const DEQUE_PUSH_BACK_TARGET: &str = "__tyrus_algorithm_deque_push_back";
pub const DEQUE_POP_FRONT_TARGET: &str = "__tyrus_algorithm_deque_pop_front";
pub const DEQUE_POP_BACK_TARGET: &str = "__tyrus_algorithm_deque_pop_back";
pub const DEQUE_PEEK_FRONT_TARGET: &str = "__tyrus_algorithm_deque_peek_front";
pub const DEQUE_PEEK_BACK_TARGET: &str = "__tyrus_algorithm_deque_peek_back";
pub const DEQUE_LEN_TARGET: &str = "__tyrus_algorithm_deque_len";
pub const DEQUE_IS_EMPTY_TARGET: &str = "__tyrus_algorithm_deque_is_empty";
pub const DEQUE_CLEAR_TARGET: &str = "__tyrus_algorithm_deque_clear";
pub const DEQUE_FREE_TARGET: &str = "__tyrus_algorithm_deque_free";

pub const FENWICK_TREE_NEW_TARGET: &str = "__tyrus_algorithm_fenwick_tree_new";
pub const FENWICK_TREE_ADD_TARGET: &str = "__tyrus_algorithm_fenwick_tree_add";
pub const FENWICK_TREE_SUM_TARGET: &str = "__tyrus_algorithm_fenwick_tree_sum";
pub const FENWICK_TREE_LEN_TARGET: &str = "__tyrus_algorithm_fenwick_tree_len";
pub const FENWICK_TREE_IS_EMPTY_TARGET: &str = "__tyrus_algorithm_fenwick_tree_is_empty";
pub const FENWICK_TREE_FREE_TARGET: &str = "__tyrus_algorithm_fenwick_tree_free";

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

// ─── Counter interface fields ───
//
// Counter<T> is generic; the element type is erased at the C ABI boundary.
// All methods operate on opaque pointers. The type parameter T is tracked only
// at the type-checker level.

pub fn counter_interface_fields() -> Vec<Field> {
    vec![
        algorithm_field(
            "add",
            Type::Function {
                params: vec![Type::Unknown, Type::I32],
                ret: Box::new(Type::Void),
            },
        ),
        algorithm_field(
            "remove",
            Type::Function {
                params: vec![Type::Unknown, Type::I32],
                ret: Box::new(Type::Void),
            },
        ),
        algorithm_field(
            "count",
            Type::Function {
                params: vec![Type::Unknown],
                ret: Box::new(Type::I32),
            },
        ),
        algorithm_field(
            "mostCommon",
            Type::Function {
                params: vec![Type::Usize],
                ret: Box::new(Type::Array(Box::new(Type::Tuple(vec![
                    Type::Unknown,
                    Type::I32,
                ])))),
            },
        ),
        algorithm_field(
            "total",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::I32),
            },
        ),
        algorithm_field(
            "unique",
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

// ─── Deque interface fields ───
//
// Deque<T> is generic; the element type is erased at the C ABI boundary.
// All methods operate on opaque pointers. The type parameter T is tracked only
// at the type-checker level.

pub fn deque_interface_fields() -> Vec<Field> {
    vec![
        algorithm_field(
            "pushFront",
            Type::Function {
                params: vec![Type::Unknown],
                ret: Box::new(Type::Void),
            },
        ),
        algorithm_field(
            "pushBack",
            Type::Function {
                params: vec![Type::Unknown],
                ret: Box::new(Type::Void),
            },
        ),
        algorithm_field(
            "popFront",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "popBack",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "peekFront",
            Type::Function {
                params: vec![],
                ret: Box::new(Type::Unknown),
            },
        ),
        algorithm_field(
            "peekBack",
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

// ─── FenwickTree interface fields ───
//
// FenwickTree is non-generic: it stores `i32` deltas and tracks a `usize` size.
// All methods operate on the opaque handle.

pub fn fenwick_tree_interface_fields() -> Vec<Field> {
    vec![
        algorithm_field(
            "add",
            Type::Function {
                params: vec![Type::Usize, Type::I32],
                ret: Box::new(Type::Void),
            },
        ),
        algorithm_field(
            "sum",
            Type::Function {
                params: vec![Type::Usize],
                ret: Box::new(Type::I32),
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
    builtins.insert(
        "Counter".to_string(),
        ExportInfo {
            target: COUNTER_NEW_TARGET.to_string(),
            ty: Type::Function {
                params: vec![],
                ret: Box::new(Type::Named("Counter".to_string())),
            },
            interface_fields: Some(counter_interface_fields()),
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    builtins.insert(
        "Deque".to_string(),
        ExportInfo {
            target: DEQUE_NEW_TARGET.to_string(),
            ty: Type::Function {
                params: vec![],
                ret: Box::new(Type::Named("Deque".to_string())),
            },
            interface_fields: Some(deque_interface_fields()),
            type_alias_ty: None,
            enum_info: None,
            throws: vec![],
        },
    );
    builtins.insert(
        "FenwickTree".to_string(),
        ExportInfo {
            target: FENWICK_TREE_NEW_TARGET.to_string(),
            ty: Type::Function {
                params: vec![Type::Usize],
                ret: Box::new(Type::Named("FenwickTree".to_string())),
            },
            interface_fields: Some(fenwick_tree_interface_fields()),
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
        ("Counter".to_string(), counter_interface_fields()),
        ("Deque".to_string(), deque_interface_fields()),
        ("FenwickTree".to_string(), fenwick_tree_interface_fields()),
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
        ("Counter", "add") => Some(COUNTER_ADD_TARGET),
        ("Counter", "remove") => Some(COUNTER_REMOVE_TARGET),
        ("Counter", "count") => Some(COUNTER_COUNT_TARGET),
        ("Counter", "mostCommon") => Some(COUNTER_MOST_COMMON_TARGET),
        ("Counter", "total") => Some(COUNTER_TOTAL_TARGET),
        ("Counter", "unique") => Some(COUNTER_UNIQUE_TARGET),
        ("Counter", "isEmpty") => Some(COUNTER_IS_EMPTY_TARGET),
        ("Counter", "clear") => Some(COUNTER_CLEAR_TARGET),
        ("Deque", "pushFront") => Some(DEQUE_PUSH_FRONT_TARGET),
        ("Deque", "pushBack") => Some(DEQUE_PUSH_BACK_TARGET),
        ("Deque", "popFront") => Some(DEQUE_POP_FRONT_TARGET),
        ("Deque", "popBack") => Some(DEQUE_POP_BACK_TARGET),
        ("Deque", "peekFront") => Some(DEQUE_PEEK_FRONT_TARGET),
        ("Deque", "peekBack") => Some(DEQUE_PEEK_BACK_TARGET),
        ("Deque", "len") => Some(DEQUE_LEN_TARGET),
        ("Deque", "isEmpty") => Some(DEQUE_IS_EMPTY_TARGET),
        ("Deque", "clear") => Some(DEQUE_CLEAR_TARGET),
        ("FenwickTree", "add") => Some(FENWICK_TREE_ADD_TARGET),
        ("FenwickTree", "sum") => Some(FENWICK_TREE_SUM_TARGET),
        ("FenwickTree", "len") => Some(FENWICK_TREE_LEN_TARGET),
        ("FenwickTree", "isEmpty") => Some(FENWICK_TREE_IS_EMPTY_TARGET),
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
        ("Counter", "add") => Some(&["item", "count"]),
        ("Counter", "remove") => Some(&["item", "count"]),
        ("Counter", "count") => Some(&["item"]),
        ("Counter", "mostCommon") => Some(&["k"]),
        ("Counter", "total") => Some(&[]),
        ("Counter", "unique") => Some(&[]),
        ("Counter", "isEmpty") => Some(&[]),
        ("Counter", "clear") => Some(&[]),
        ("Deque", "pushFront") => Some(&["item"]),
        ("Deque", "pushBack") => Some(&["item"]),
        ("Deque", "popFront") => Some(&[]),
        ("Deque", "popBack") => Some(&[]),
        ("Deque", "peekFront") => Some(&[]),
        ("Deque", "peekBack") => Some(&[]),
        ("Deque", "len") => Some(&[]),
        ("Deque", "isEmpty") => Some(&[]),
        ("Deque", "clear") => Some(&[]),
        ("FenwickTree", "add") => Some(&["index", "delta"]),
        ("FenwickTree", "sum") => Some(&["index"]),
        ("FenwickTree", "len") => Some(&[]),
        ("FenwickTree", "isEmpty") => Some(&[]),
        _ => None,
    }
}
