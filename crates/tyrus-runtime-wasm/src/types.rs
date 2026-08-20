//! Allocation helpers used by the WASM-only stubs.
//!
//! The layouts themselves live in [`crate::abi`], shared with the native
//! runtime. Nothing target-specific belongs here beyond what the stubs need to
//! hand a C string back to generated code.

use std::ffi::c_char;
use std::ptr;

/// Copy a Rust string into a freshly allocated C string.
pub(crate) fn alloc_c_string(s: &str) -> *mut c_char {
    match std::ffi::CString::new(s) {
        Ok(cstr) => cstr.into_raw(),
        Err(_) => ptr::null_mut(),
    }
}
