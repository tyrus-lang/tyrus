//! Native Sparse Table (immutable RMQ) runtime for `tyrus:algorithm`.
//!
//! # FFI safety contract
//!
//! All pointers must be non-null and point to valid `TyrusSparseTable`
//! allocations. `query` ranges must satisfy `from < to <= n`; anything else
//! aborts through `tyrus_panic`.
//!
//! The table is built once from the input array and is immutable:
//! `query(from, to)` returns the minimum of the half-open interval `[from, to)`
//! in O(1) time by combining two precomputed sparse levels.

use crate::tyrus_panic;

fn out_of_bounds_range() -> ! {
    unsafe { tyrus_panic(c"tyrus runtime error: SparseTable range is out of bounds".as_ptr()) }
}

fn allocation_failed() -> ! {
    unsafe { tyrus_panic(c"tyrus runtime error: SparseTable allocation failed".as_ptr()) }
}

/// Opaque Sparse Table handle shared with generated code through a raw pointer.
pub struct TyrusSparseTable {
    /// Flat buffer of `levels * n` i32 values; level `j` starts at `j * n`.
    data: Vec<i32>,
    /// Number of elements in the source array.
    n: usize,
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_sparse_table_new(
    data: *const i32,
    length: usize,
) -> *mut TyrusSparseTable {
    let n = length;
    let levels = if n == 0 {
        1
    } else {
        (63 - (n as u64).leading_zeros()) as usize + 1
    };
    let total = levels.checked_mul(n).unwrap_or_else(|| allocation_failed());
    let mut table = vec![0i32; total];
    if n > 0 {
        std::ptr::copy_nonoverlapping(data, table.as_mut_ptr(), n);
    }
    for j in 1..levels {
        let step = 1usize << (j - 1);
        let span = 1usize << j;
        let count = n + 1 - span;
        for i in 0..count {
            let a = table[(j - 1) * n + i];
            let b = table[(j - 1) * n + i + step];
            table[j * n + i] = a.min(b);
        }
    }
    let st = Box::new(TyrusSparseTable { data: table, n });
    Box::into_raw(st)
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_sparse_table_query(
    st: *const TyrusSparseTable,
    from: usize,
    to: usize,
) -> i32 {
    let st = &*st;
    if from >= to || to > st.n {
        out_of_bounds_range();
    }
    let len = to - from;
    let j = (63 - (len as u64).leading_zeros()) as usize;
    let table = &st.data;
    let a = table[j * st.n + from];
    let b = table[j * st.n + (to - (1usize << j))];
    a.min(b)
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_sparse_table_len(st: *const TyrusSparseTable) -> usize {
    (*st).n
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_sparse_table_is_empty(st: *const TyrusSparseTable) -> bool {
    (*st).n == 0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_sparse_table_free(st: *mut TyrusSparseTable) {
    if !st.is_null() {
        drop(Box::from_raw(st));
    }
}
