//! C-compatible layouts shared by WASM runtime subsystems.
//!
//! These must match the native `tyrus-runtime` types exactly — the codegen
//! emits loads/stores at fixed offsets.

use std::alloc::Layout;
use std::ffi::{c_char, c_void};
use std::ptr;

/// Dynamic array handle shared with generated code through a raw pointer.
#[repr(C)]
pub struct TyrusArray {
    pub data: *mut u8,
    pub length: usize,
    pub capacity: usize,
}

/// Dynamic map handle. Keys and values are opaque byte blobs.
pub struct TyrusMap {
    pub values: std::collections::HashMap<Vec<u8>, Vec<u8>>,
    pub order: Vec<Vec<u8>>,
    pub key_size: usize,
    pub key_kind: i32,
    pub value_size: usize,
    pub grouped_element_size: Option<usize>,
}

/// Helper to read a C string safely, returning `Err(())` on null/invalid.
pub(crate) unsafe fn text(value: *const c_char) -> Result<String, ()> {
    if value.is_null() {
        return Err(());
    }
    std::ffi::CStr::from_ptr(value)
        .to_str()
        .map(str::to_owned)
        .map_err(|_| ())
}

/// Allocate `size` bytes via the global allocator, returning null on failure.
///
/// Replaces a former `realloc`/`free` pair that both passed `Layout(1, 1)` to
/// `std::alloc` for blocks allocated with a real size. Rust requires the layout
/// handed to `realloc`/`dealloc` to be the one the block was allocated with, so
/// those paths were undefined behavior. Neither was reachable — every caller
/// allocated fresh and released through the C `free` shim — so the fix is to
/// drop them rather than repair a growth path nothing asks for.
pub(crate) unsafe fn alloc_bytes(size: usize) -> *mut c_void {
    let layout = Layout::from_size_align_unchecked(size.max(1), 1);
    std::alloc::alloc(layout).cast()
}

/// Copy a Rust string into a freshly allocated C string.
pub(crate) fn alloc_c_string(s: &str) -> *mut c_char {
    match std::ffi::CString::new(s) {
        Ok(cstr) => cstr.into_raw(),
        Err(_) => ptr::null_mut(),
    }
}
