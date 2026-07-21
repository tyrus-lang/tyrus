//! Reference counting for escaping closure environments.
//!
//! An escaping closure owns a heap environment laid out as
//! `{ i64 refcount, void (*drop)(void*), <captures...> }`. A closure value is a
//! `{ function, environment }` pair copied by value, so aliasing a closure —
//! binding it again, capturing it, storing it — makes several owners share one
//! environment. The count tracks how many; the block is torn down when the last
//! owner releases it, which is what lets an aliased or captured closure be freed
//! exactly once rather than either leaking or being freed per owner.
//!
//! The compiler creates the block with a count of one, emits a
//! [`tyrus_closure_retain`] at each copy that adds an owner, and a
//! [`tyrus_closure_release`] where each owner goes out of scope.

use std::os::raw::c_void;

type DropFn = unsafe extern "C" fn(*mut c_void);

extern "C" {
    fn free(ptr: *mut c_void);
}

/// One more owner now shares this environment. A null pointer is a closure with
/// no captures — nothing is counted or freed.
#[no_mangle]
pub unsafe extern "C" fn tyrus_closure_retain(environment: *mut c_void) {
    if environment.is_null() {
        return;
    }
    let count = environment as *mut i64;
    *count += 1;
}

/// One fewer owner shares this environment; the last one out tears it down.
///
/// The destructor at offset 8 frees the captures and then the block itself. A
/// null destructor means the environment has no owned captures, so the block is
/// freed directly. Releasing below zero cannot happen unless a retain was
/// missed at a copy site — that would be a use-after-free, which is why every
/// copy the compiler emits must be paired with exactly one release.
#[no_mangle]
pub unsafe extern "C" fn tyrus_closure_release(environment: *mut c_void) {
    if environment.is_null() {
        return;
    }
    let count = environment as *mut i64;
    *count -= 1;
    if *count > 0 {
        return;
    }
    let drop_slot = (environment as *mut u8).add(8) as *mut Option<DropFn>;
    match *drop_slot {
        Some(drop_fn) => drop_fn(environment),
        None => free(environment),
    }
}
