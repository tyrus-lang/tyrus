//! Closure retain/release for WASM runtime.
//! In WASM, closures are reference-counted. These are no-ops for now
//! since the WASM sandbox doesn't need complex ownership tracking.

/// Retain a closure (increment reference count). No-op in WASM sandbox.
#[no_mangle]
pub extern "C" fn tyrus_closure_retain(_ptr: *mut u8) {}

/// Release a closure (decrement reference count). No-op in WASM sandbox.
#[no_mangle]
pub extern "C" fn tyrus_closure_release(_ptr: *mut u8) {}
