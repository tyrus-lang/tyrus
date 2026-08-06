//! Native sorted map runtime for `tyrus:algorithm`.
//!
//! # FFI safety contract
//!
//! All pointers must be non-null and point to valid `TyrusSortedMap`
//! allocations. `set`/`get`/`has`/`delete` receive a pointer to `key_size`
//! bytes describing one key and (for `set`) a pointer to `value_size` bytes
//! describing the value; both are copied into the tree, so the caller retains
//! ownership of its buffers. `get`/`min`/`max` return a freshly `malloc`ed
//! copy (matching the compiler's nullable-pointer `T?` representation) or null
//! when absent; the caller owns that allocation.

use super::sorted_avl::{delete, find, insert, max_key, min_key, AvlNode};
use super::*;
use std::ptr;

extern "C" {
    fn malloc(size: usize) -> *mut c_void;
}

/// Opaque sorted map handle shared with generated code through a raw pointer.
pub struct TyrusSortedMap {
    root: Option<Box<AvlNode>>,
    len: usize,
    key_size: usize,
    value_size: usize,
    compare: Option<unsafe extern "C" fn(*const u8, *const u8) -> i32>,
}

fn with_compare(map: &TyrusSortedMap) -> impl Fn(&[u8], &[u8]) -> i32 {
    let compare_fn = map.compare;
    move |a: &[u8], b: &[u8]| match compare_fn {
        Some(f) => unsafe { f(a.as_ptr(), b.as_ptr()) },
        None => 0,
    }
}

/// Creates a new empty sorted map.
///
/// `key_size` and `value_size` are the sizes in bytes of each key and value.
/// `compare` is an optional comparison function over keys: returns > 0 if a > b,
/// < 0 if a < b, 0 if equal.
#[no_mangle]
pub unsafe extern "C" fn tyrus_sorted_map_new(
    key_size: usize,
    value_size: usize,
    compare: Option<unsafe extern "C" fn(*const u8, *const u8) -> i32>,
) -> *mut TyrusSortedMap {
    let map = Box::new(TyrusSortedMap {
        root: None,
        len: 0,
        key_size,
        value_size,
        compare,
    });
    Box::into_raw(map)
}

/// Inserts `key -> value`, replacing the previous value when the key already
/// exists.
#[no_mangle]
pub unsafe extern "C" fn tyrus_sorted_map_set(
    map: *mut TyrusSortedMap,
    key: *const u8,
    value: *const u8,
) {
    let map = &mut *map;
    let key_bytes = std::slice::from_raw_parts(key, map.key_size).to_vec();
    let value_bytes = std::slice::from_raw_parts(value, map.value_size).to_vec();
    let (root, inserted) = insert(
        map.root.take(),
        &key_bytes,
        Some(value_bytes.into_boxed_slice()),
        true,
        &with_compare(map),
    );
    map.root = root;
    if inserted {
        map.len += 1;
    }
}

/// Returns a freshly allocated copy of the value at `key`, or null when the key
/// is absent. The layout matches the compiler's `T?` representation.
#[no_mangle]
pub unsafe extern "C" fn tyrus_sorted_map_get(
    map: *const TyrusSortedMap,
    key: *const u8,
) -> *mut u8 {
    let map = &*map;
    let key_bytes = std::slice::from_raw_parts(key, map.key_size);
    let Some(value) = find(&map.root, key_bytes, &with_compare(map)) else {
        return ptr::null_mut();
    };
    let storage = malloc(map.value_size.max(1)).cast::<u8>();
    if storage.is_null() {
        return ptr::null_mut();
    }
    std::ptr::copy_nonoverlapping(value.as_ptr(), storage, map.value_size);
    storage
}

/// Whether `key` is present.
#[no_mangle]
pub unsafe extern "C" fn tyrus_sorted_map_has(map: *const TyrusSortedMap, key: *const u8) -> bool {
    let map = &*map;
    let key_bytes = std::slice::from_raw_parts(key, map.key_size);
    find(&map.root, key_bytes, &with_compare(map)).is_some()
}

/// Removes `key`, returning whether it was present.
#[no_mangle]
pub unsafe extern "C" fn tyrus_sorted_map_delete(
    map: *mut TyrusSortedMap,
    key: *const u8,
) -> bool {
    let map = &mut *map;
    let key_bytes = std::slice::from_raw_parts(key, map.key_size);
    let (root, deleted, _) = delete(map.root.take(), key_bytes, &with_compare(map));
    map.root = root;
    if deleted {
        map.len -= 1;
    }
    deleted
}

fn extreme_key(map: &TyrusSortedMap, key: Option<&[u8]>) -> *mut u8 {
    let Some(key) = key else {
        return ptr::null_mut();
    };
    let storage = unsafe { malloc(map.key_size.max(1)).cast::<u8>() };
    if storage.is_null() {
        return ptr::null_mut();
    }
    unsafe {
        std::ptr::copy_nonoverlapping(key.as_ptr(), storage, map.key_size);
    }
    storage
}

/// Returns a freshly allocated copy of the smallest key, or null when the map
/// is empty.
#[no_mangle]
pub unsafe extern "C" fn tyrus_sorted_map_min(map: *const TyrusSortedMap) -> *mut u8 {
    let map = &*map;
    extreme_key(map, min_key(&map.root))
}

/// Returns a freshly allocated copy of the largest key, or null when the map is
/// empty.
#[no_mangle]
pub unsafe extern "C" fn tyrus_sorted_map_max(map: *const TyrusSortedMap) -> *mut u8 {
    let map = &*map;
    extreme_key(map, max_key(&map.root))
}

/// Returns the number of entries in the map.
#[no_mangle]
pub unsafe extern "C" fn tyrus_sorted_map_len(map: *const TyrusSortedMap) -> usize {
    (*map).len
}

/// Returns true if the map is empty.
#[no_mangle]
pub unsafe extern "C" fn tyrus_sorted_map_is_empty(map: *const TyrusSortedMap) -> bool {
    (*map).len == 0
}

/// Removes every entry from the map.
#[no_mangle]
pub unsafe extern "C" fn tyrus_sorted_map_clear(map: *mut TyrusSortedMap) {
    let map = &mut *map;
    map.root = None;
    map.len = 0;
}

/// Frees the map and all of its nodes.
#[no_mangle]
pub unsafe extern "C" fn tyrus_sorted_map_free(map: *mut TyrusSortedMap) {
    if !map.is_null() {
        drop(Box::from_raw(map));
    }
}
