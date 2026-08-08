//! Native suffix-array runtime for `tyrus:algorithm`.
//!
//! # FFI safety contract
//!
//! `data` must point to `length` readable bytes (a NUL-terminated tyrus
//! string) and `output` must point to writable `TyrusArray` storage. The
//! runtime allocates the result with libc `malloc`, so generated code releases
//! the buffer with `free` when the tyrus array goes out of scope. The result
//! array holds the starting indices of every suffix sorted lexicographically
//! over the raw UTF-8 bytes.

use std::ffi::{c_char, c_void};
use std::ptr;
use std::slice;

use crate::TyrusArray;

extern "C" {
    fn malloc(size: usize) -> *mut c_void;
}

/// Fills `output` with the suffix array of the byte string `data[0..length]`.
///
/// This is the direct `O(n^2 log n)` sorting construction: every starting
/// index is ranked by comparing its tail of the string. An empty string yields
/// an empty array.
#[no_mangle]
pub unsafe extern "C" fn tyrus_suffix_array(
    data: *const c_char,
    length: usize,
    output: *mut TyrusArray,
) {
    let Some(output) = output.as_mut() else {
        return;
    };
    if length == 0 || data.is_null() {
        *output = TyrusArray {
            data: ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
        return;
    }
    let bytes = slice::from_raw_parts(data.cast::<u8>(), length);
    let mut suffixes: Vec<usize> = (0..length).collect();
    suffixes.sort_unstable_by(|&i, &j| bytes[i..].cmp(&bytes[j..]));
    let allocation = malloc(length * std::mem::size_of::<usize>()).cast::<usize>();
    if allocation.is_null() {
        *output = TyrusArray {
            data: ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
        return;
    }
    ptr::copy_nonoverlapping(suffixes.as_ptr(), allocation, length);
    *output = TyrusArray {
        data: allocation.cast::<u8>(),
        length,
        capacity: length,
    };
}
