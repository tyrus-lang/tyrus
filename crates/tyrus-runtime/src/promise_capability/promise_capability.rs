//! The environment shared by the two functions of `Promise.withResolvers`.
//!
//! The Promise owns it and the functions only borrow it, so a program that
//! never copies one has nothing to release. A copy, such as `resolve` kept in
//! an array, counts as a closure and may outlive the Promise: the environment
//! reaches it through a weak reference, and settling a Promise nobody holds any
//! more does nothing.

use crate::closure::tyrus_closure_release;
use crate::promise::{TyrusPromise, TyrusPromiseDrop};
use crate::{tyrus_promise_fulfill_owned, tyrus_promise_reject_pending};
use std::ffi::c_void;
use std::mem::{offset_of, size_of};
use std::sync::atomic::AtomicI64;
use std::sync::{Arc, Weak};
use tyrus_string::TyrusString;

/// Starts with the header every closure environment has.
#[repr(C)]
struct ResolverEnvironment {
    count: AtomicI64,
    drop: unsafe extern "C" fn(*mut c_void),
    promise: Weak<TyrusPromise>,
}

const _: () = {
    assert!(offset_of!(ResolverEnvironment, count) == 0);
    assert!(offset_of!(ResolverEnvironment, drop) == 8);
    assert!(size_of::<AtomicI64>() == 8);
};

/// The reference a Promise keeps to the environment of its own functions.
pub(crate) struct PromiseResolver(*mut c_void);

unsafe impl Send for PromiseResolver {}

impl Drop for PromiseResolver {
    fn drop(&mut self) {
        unsafe { tyrus_closure_release(self.0) };
    }
}

unsafe extern "C" fn drop_environment(environment: *mut c_void) {
    drop(unsafe { Box::from_raw(environment.cast::<ResolverEnvironment>()) });
}

unsafe fn target(environment: *mut c_void) -> Option<Arc<TyrusPromise>> {
    unsafe { &*environment.cast::<ResolverEnvironment>() }
        .promise
        .upgrade()
}

/// Returns the environment of the functions that settle `promise`, which lives
/// at least as long as the Promise does.
///
/// # Safety
/// `promise` must be a Promise the caller holds.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tyrus_promise_resolver(promise: *mut TyrusPromise) -> *mut c_void {
    let held = unsafe {
        Arc::increment_strong_count(promise);
        Arc::from_raw(promise)
    };
    let environment = Box::into_raw(Box::new(ResolverEnvironment {
        count: AtomicI64::new(1),
        drop: drop_environment,
        promise: Arc::downgrade(&held),
    }))
    .cast::<c_void>();
    held.keep_resolver(PromiseResolver(environment));
    environment
}

/// Fulfills the Promise of `environment` and takes `value`, which is released
/// here when the Promise is settled already or gone.
///
/// # Safety
/// `environment` must come from [`tyrus_promise_resolver`] and still be held.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tyrus_promise_resolver_fulfill(
    environment: *mut c_void,
    value: *mut c_void,
    drop_value: TyrusPromiseDrop,
) -> i32 {
    unsafe {
        if let Some(promise) = target(environment) {
            return tyrus_promise_fulfill_owned(
                Arc::as_ptr(&promise).cast_mut(),
                value,
                drop_value,
            );
        }
        if !value.is_null()
            && let Some(drop_value) = drop_value
        {
            drop_value(value);
        }
        0
    }
}

/// Rejects the Promise of `environment`, unless it is settled already or gone.
///
/// # Safety
/// `environment` must come from [`tyrus_promise_resolver`] and still be held.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tyrus_promise_resolver_reject(
    environment: *mut c_void,
    message: TyrusString,
) -> i32 {
    unsafe {
        target(environment).map_or(0, |promise| {
            tyrus_promise_reject_pending(Arc::as_ptr(&promise).cast_mut(), message)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::closure::tyrus_closure_retain;
    use crate::{
        TYRUS_PROMISE_FULFILLED, tyrus_promise_free, tyrus_promise_pending, tyrus_promise_state,
    };
    use std::sync::atomic::{AtomicUsize, Ordering};

    static DROPS: AtomicUsize = AtomicUsize::new(0);

    unsafe extern "C" fn count_drop(_: *mut c_void) {
        DROPS.fetch_add(1, Ordering::SeqCst);
    }

    #[test]
    fn the_functions_settle_their_promise_once() {
        unsafe {
            let promise = tyrus_promise_pending();
            let environment = tyrus_promise_resolver(promise);
            assert_eq!(
                tyrus_promise_resolver_fulfill(environment, std::ptr::null_mut(), None),
                1
            );
            assert_eq!(
                tyrus_promise_resolver_reject(environment, TyrusString::literal("late")),
                0
            );
            assert_eq!(tyrus_promise_state(promise), TYRUS_PROMISE_FULFILLED);
            tyrus_promise_free(promise);
        }
    }

    #[test]
    fn a_copy_that_outlives_the_promise_settles_nothing_and_releases_the_value() {
        unsafe {
            let promise = tyrus_promise_pending();
            let environment = tyrus_promise_resolver(promise);
            tyrus_closure_retain(environment);
            tyrus_promise_free(promise);
            let mut value = 1_i32;
            let value = std::ptr::from_mut(&mut value).cast::<c_void>();
            assert_eq!(
                tyrus_promise_resolver_fulfill(environment, value, Some(count_drop)),
                0
            );
            assert_eq!(DROPS.load(Ordering::SeqCst), 1);
            assert_eq!(
                tyrus_promise_resolver_reject(environment, TyrusString::literal("gone")),
                0
            );
            tyrus_closure_release(environment);
        }
    }
}
