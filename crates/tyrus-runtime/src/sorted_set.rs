//! Native sorted set runtime for `tyrus:algorithm`.
//!
//! # FFI safety contract
//!
//! All pointers must be non-null and point to valid `TyrusSortedSet`
//! allocations. `insert`/`remove`/`contains` receive a pointer to
//! `element_size` bytes describing one element; the bytes are copied into the
//! tree, so the caller retains ownership of its buffer. `min`/`max` return a
//! freshly `malloc`ed copy of the extreme element (matching the compiler's
//! nullable-pointer `T?` representation) or null when the set is empty; the
//! caller owns that allocation.

use super::sorted_avl::{contains, delete, insert, max_key, min_key, AvlNode};
use super::*;
use std::ptr;

extern "C" {
    fn malloc(size: usize) -> *mut c_void;
}

/// Opaque sorted set handle shared with generated code through a raw pointer.
pub struct TyrusSortedSet {
    root: Option<Box<AvlNode>>,
    len: usize,
    element_size: usize,
    compare: Option<unsafe extern "C" fn(*const u8, *const u8) -> i32>,
}

fn with_compare(tree: &TyrusSortedSet) -> impl Fn(&[u8], &[u8]) -> i32 {
    let compare_fn = tree.compare;
    move |a: &[u8], b: &[u8]| match compare_fn {
        Some(f) => unsafe { f(a.as_ptr(), b.as_ptr()) },
        None => 0,
    }
}

/// Creates a new empty sorted set.
///
/// `element_size` is the size in bytes of each element. `compare` is an
/// optional comparison function: returns > 0 if a > b, < 0 if a < b, 0 if equal.
#[no_mangle]
pub unsafe extern "C" fn tyrus_sorted_set_new(
    element_size: usize,
    compare: Option<unsafe extern "C" fn(*const u8, *const u8) -> i32>,
) -> *mut TyrusSortedSet {
    let set = Box::new(TyrusSortedSet {
        root: None,
        len: 0,
        element_size,
        compare,
    });
    Box::into_raw(set)
}

/// Inserts a copy of the element, returning true when it was newly added and
/// false when the set already contained an equal element.
#[no_mangle]
pub unsafe extern "C" fn tyrus_sorted_set_insert(
    set: *mut TyrusSortedSet,
    element: *const u8,
) -> bool {
    let set = &mut *set;
    let key = std::slice::from_raw_parts(element, set.element_size);
    let (root, inserted) = insert(set.root.take(), key, None, false, &with_compare(set));
    set.root = root;
    if inserted {
        set.len += 1;
    }
    inserted
}

/// Removes the given element, returning true when it was present.
#[no_mangle]
pub unsafe extern "C" fn tyrus_sorted_set_remove(
    set: *mut TyrusSortedSet,
    element: *const u8,
) -> bool {
    let set = &mut *set;
    let key = std::slice::from_raw_parts(element, set.element_size);
    let result = delete(set.root.take(), key, &with_compare(set));
    set.root = result.root;
    if result.deleted {
        set.len -= 1;
    }
    result.deleted
}

/// Returns true if the set contains the given element.
#[no_mangle]
pub unsafe extern "C" fn tyrus_sorted_set_contains(
    set: *const TyrusSortedSet,
    element: *const u8,
) -> bool {
    let set = &*set;
    let key = std::slice::from_raw_parts(element, set.element_size);
    contains(&set.root, key, &with_compare(set))
}

fn extreme(set: &TyrusSortedSet, key: Option<&[u8]>) -> *mut u8 {
    let Some(key) = key else {
        return ptr::null_mut();
    };
    let storage = unsafe { malloc(set.element_size.max(1)).cast::<u8>() };
    if storage.is_null() {
        return ptr::null_mut();
    }
    unsafe {
        std::ptr::copy_nonoverlapping(key.as_ptr(), storage, set.element_size);
    }
    storage
}

/// Returns a freshly allocated copy of the smallest element, or null when the
/// set is empty.
#[no_mangle]
pub unsafe extern "C" fn tyrus_sorted_set_min(set: *const TyrusSortedSet) -> *mut u8 {
    let set = &*set;
    extreme(set, min_key(&set.root))
}

/// Returns a freshly allocated copy of the largest element, or null when the
/// set is empty.
#[no_mangle]
pub unsafe extern "C" fn tyrus_sorted_set_max(set: *const TyrusSortedSet) -> *mut u8 {
    let set = &*set;
    extreme(set, max_key(&set.root))
}

/// Returns the number of distinct elements in the set.
#[no_mangle]
pub unsafe extern "C" fn tyrus_sorted_set_len(set: *const TyrusSortedSet) -> usize {
    (*set).len
}

/// Returns true if the set is empty.
#[no_mangle]
pub unsafe extern "C" fn tyrus_sorted_set_is_empty(set: *const TyrusSortedSet) -> bool {
    (*set).len == 0
}

/// Removes every element from the set.
#[no_mangle]
pub unsafe extern "C" fn tyrus_sorted_set_clear(set: *mut TyrusSortedSet) {
    let set = &mut *set;
    set.root = None;
    set.len = 0;
}

/// Frees the set and all of its nodes.
#[no_mangle]
pub unsafe extern "C" fn tyrus_sorted_set_free(set: *mut TyrusSortedSet) {
    if !set.is_null() {
        drop(Box::from_raw(set));
    }
}
