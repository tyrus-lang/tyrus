//! Native Fenwick Tree (binary indexed tree) runtime for `tyrus:algorithm`.
//!
//! # FFI safety contract
//!
//! All pointers must be non-null and point to valid `TyrusFenwickTree`
//! allocations. `add` indices must be within `[0, size)` and `sum` indices
//! within `[0, size]`; anything else aborts through `tyrus_panic`.
//!
//! Indexing follows the reference implementation: `sum(k)` returns the sum of
//! the first `k` elements (indices `[0, k)`), and `add(i, delta)` applies
//! `delta` to the element at 0-based index `i`.

use crate::tyrus_panic;

fn out_of_bounds() -> ! {
    unsafe { tyrus_panic(c"tyrus runtime error: FenwickTree index is out of bounds".as_ptr()) }
}

/// Opaque Fenwick Tree handle shared with generated code through a raw pointer.
pub struct TyrusFenwickTree {
    size: usize,
    tree: Vec<i32>,
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_fenwick_tree_new(size: usize) -> *mut TyrusFenwickTree {
    let capacity = match size.checked_add(1) {
        Some(capacity) => capacity,
        None => out_of_bounds(),
    };
    let ft = Box::new(TyrusFenwickTree {
        size,
        tree: vec![0i32; capacity],
    });
    Box::into_raw(ft)
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_fenwick_tree_add(
    ft: *mut TyrusFenwickTree,
    index: usize,
    delta: i32,
) {
    let ft = &mut *ft;
    if index >= ft.size {
        out_of_bounds();
    }
    let mut idx = index + 1;
    while idx < ft.tree.len() {
        ft.tree[idx] += delta;
        idx += idx & (!idx + 1);
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_fenwick_tree_sum(ft: *const TyrusFenwickTree, index: usize) -> i32 {
    let ft = &*ft;
    if index > ft.size {
        out_of_bounds();
    }
    let mut idx = index;
    let mut sum = 0i32;
    while idx > 0 {
        sum += ft.tree[idx];
        idx -= idx & (!idx + 1);
    }
    sum
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_fenwick_tree_len(ft: *const TyrusFenwickTree) -> usize {
    (*ft).size
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_fenwick_tree_is_empty(ft: *const TyrusFenwickTree) -> bool {
    (*ft).size == 0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_fenwick_tree_free(ft: *mut TyrusFenwickTree) {
    if !ft.is_null() {
        drop(Box::from_raw(ft));
    }
}
