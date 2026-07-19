//! Process-level information for generated tyrus programs.
//!
//! Command-line arguments come from `std::env::args_os`, which works even
//! though the Rust runtime is not the program's entry point: on the supported
//! platforms the standard library captures `argc`/`argv` during process
//! startup, before `main` runs. That keeps the generated `main` signature
//! unchanged.
//!
//! Unlike Node.js, where `argv[0]` is the interpreter and `argv[1]` is the
//! script, a tyrus program is the executable, so `argv[0]` is the program's own
//! path and the user's arguments start at index 1 — the C and Rust convention.

use super::strings::alloc_string;
use super::types::TyrusArray;
use std::ffi::c_char;

/// Fills `out_array` with the process arguments as a tyrus `string[]`.
///
/// An argument that is not valid UTF-8 is replaced lossily rather than dropped,
/// so indexes still line up with what the shell passed.
///
/// # Safety
///
/// `out_array` must point at a writable `TyrusArray`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_process_argv(out_array: *mut TyrusArray) {
    if out_array.is_null() {
        return;
    }
    let args: Vec<String> = std::env::args_os()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    if args.is_empty() {
        unsafe {
            (*out_array).data = std::ptr::null_mut();
            (*out_array).length = 0;
            (*out_array).capacity = 0;
        }
        return;
    }
    let mut data: Vec<*const c_char> = Vec::with_capacity(args.len());
    for arg in &args {
        data.push(alloc_string(arg) as *const c_char);
    }
    let ptr = data.as_mut_ptr();
    let len = data.len();
    let cap = data.capacity();
    std::mem::forget(data);
    unsafe {
        (*out_array).data = ptr as *mut u8;
        (*out_array).length = len;
        (*out_array).capacity = cap;
    }
}
