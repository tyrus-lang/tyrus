//! Layouts and helpers that both runtime targets must agree on, byte for byte.
//!
//! These live apart from the rest of `types` because the WASM runtime shares
//! this file verbatim. Generated code loads and stores at fixed offsets, so a
//! second declaration of `TyrusArray` in the other crate is a silent ABI break
//! waiting to happen — there is only one now.

use std::ffi::{c_char, CStr};

/// A `string[]` as it crosses the ABI: a borrowed pointer array plus its bounds.
#[repr(C)]
pub struct TyrusStringArray {
    pub data: *const *const c_char,
    pub length: usize,
    pub capacity: usize,
}

/// Dynamic array handle shared with generated code through a raw pointer.
///
/// `length` and `capacity` are `usize`, which is 64-bit natively and 32-bit on
/// `wasm32`. Codegen accounts for the difference; this declaration must not.
#[repr(C)]
pub struct TyrusArray {
    pub data: *mut u8,
    pub length: usize,
    pub capacity: usize,
}

/// Read a C string into an owned `String`, rejecting null and invalid UTF-8.
pub(crate) fn text(value: *const c_char) -> Result<String, ()> {
    if value.is_null() {
        return Err(());
    }
    unsafe { CStr::from_ptr(value) }
        .to_str()
        .map(str::to_owned)
        .map_err(|_| ())
}
