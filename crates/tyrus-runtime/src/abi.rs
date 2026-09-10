//! Layouts and helpers that both runtime targets must agree on, byte for byte.
//!
//! These live apart from the rest of `types` because the WASM runtime shares
//! this file verbatim. Generated code loads and stores at fixed offsets, so a
//! second declaration of `TyrusArray` in the other crate is a silent ABI break
//! waiting to happen — there is only one now.

use std::ffi::{c_char, c_void};
use tyrus_string::TyrusString;

/// A `string[]` as it crosses the ABI: a borrowed array of `string` values plus
/// its bounds.
///
/// The elements are the sixteen-byte values themselves, not pointers to them —
/// a `string` carries its buffer pointer and its lengths inline, so there is no
/// separate object to point at.
#[repr(C)]
pub struct TyrusStringArray {
    pub data: *const TyrusString,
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

// ── Layouts the sandbox stubs need ───────────────────────────────────────────
//
// A stub that reports "unavailable" still has to accept exactly what generated
// code passes and return exactly what it expects. These layouts used to be
// declared only in the native modules that implement them — modules that pull in
// axum, tokio, sysinfo and friends and so cannot build for wasm — which left the
// wasm side inventing its own signatures. They live here so both targets read
// one definition, and the implementation stays where it was.

/// Filled by `tyrus_os_user_info`.
#[repr(C)]
pub struct UserInfo {
    pub username: TyrusString,
    pub homedir: TyrusString,
    pub shell: TyrusString,
}

/// A pending `tyrus:os` error, moved out by `tyrus_os_take_error`.
#[repr(C)]
pub struct OsErrorTaken {
    pub code: TyrusString,
    pub message: TyrusString,
}

/// A pending `tyrus:http` error, moved out by `tyrus_http_take_error`.
#[repr(C)]
pub struct HttpErrorTaken {
    pub code: TyrusString,
    pub message: TyrusString,
}

/// A pending `tyrus:fs` error, moved out by `tyrus_fs_take_error`.
#[repr(C)]
pub struct FsErrorTaken {
    pub code: TyrusString,
    pub message: TyrusString,
}

/// A pending `tyrus:process` error, moved out by `tyrus_process_take_error`.
#[repr(C)]
pub struct ProcessErrorTaken {
    pub code: TyrusString,
    pub message: TyrusString,
}

/// Optional fields of `notify`.
///
/// Every field here is a *box*, not text: an optional value is a pointer to a
/// slot holding the payload, and absence is a null pointer. `icon` boxes a
/// string, the other two box integers. They read as `*mut c_char` only because
/// that spelling was standing in for "opaque box pointer".
#[repr(C)]
pub struct NotifyOptionsFfi {
    pub icon: *mut c_char,
    pub urgency: *mut c_char,
    pub timeout: *mut c_char,
}

/// One sRGB colour, matching the language's `Color` interface.
#[repr(C)]
pub struct ColorFfi {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// Filled by `tyrus_process_memory_usage`.
#[repr(C)]
pub struct MemoryUsage {
    pub rss: u64,
}

/// Filled by `tyrus_process_cpu_usage`.
#[repr(C)]
pub struct CpuUsage {
    pub user: u64,
    pub system: u64,
}

/// Destructor for a value a promise owns; null when the value needs none.
pub type TyrusPromiseDrop = Option<unsafe extern "C" fn(*mut c_void)>;

/// A hook asking whoever is producing a promise's value to stop.
///
/// Lives here rather than beside the promise because both runtimes have to
/// spell it the same way, and this module is the one they share.
pub type TyrusPromiseCancelHook = unsafe extern "C" fn(*mut c_void);

/// Resumes one generated async frame.
// Reached through the crate root so the alias resolves against whichever
// definition the target provides: the real handles natively, the opaque
// stand-ins below on wasm.
pub type TyrusAsyncPoll =
    unsafe extern "C" fn(*mut c_void, *mut crate::TyrusPromise, *mut crate::TyrusAsyncTask) -> i32;

/// Tears down a generated async frame; null when it owns nothing.
pub type TyrusAsyncDropFrame = Option<unsafe extern "C" fn(*mut c_void)>;
