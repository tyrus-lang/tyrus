//! Native capability backing `Promise.withResolvers`.

use crate::promise::{RstsPromise, RstsPromiseDrop};
use crate::{
    rsts_promise_free, rsts_promise_fulfill, rsts_promise_pending, rsts_promise_reject_pending,
    rsts_promise_retain,
};
use std::ffi::{c_char, c_void};

#[repr(C)]
pub struct RstsPromiseCapability {
    promise: *mut RstsPromise,
}

#[no_mangle]
pub extern "C" fn rsts_promise_with_resolvers() -> *mut RstsPromiseCapability {
    Box::into_raw(Box::new(RstsPromiseCapability {
        promise: rsts_promise_pending(),
    }))
}

#[no_mangle]
pub unsafe extern "C" fn rsts_promise_capability_promise(
    capability: *mut RstsPromiseCapability,
) -> *mut RstsPromise {
    if capability.is_null() {
        return std::ptr::null_mut();
    }
    rsts_promise_retain((*capability).promise)
}

#[no_mangle]
pub unsafe extern "C" fn rsts_promise_capability_resolve(
    capability: *mut RstsPromiseCapability,
    value: *mut c_void,
    drop_value: RstsPromiseDrop,
) -> i32 {
    if capability.is_null() {
        if !value.is_null() {
            if let Some(drop_value) = drop_value {
                drop_value(value);
            }
        }
        return 0;
    }
    let settled = rsts_promise_fulfill((*capability).promise, value, drop_value);
    if settled == 0 && !value.is_null() {
        if let Some(drop_value) = drop_value {
            drop_value(value);
        }
    }
    settled
}

#[no_mangle]
pub unsafe extern "C" fn rsts_promise_capability_reject(
    capability: *mut RstsPromiseCapability,
    message: *const c_char,
) -> i32 {
    if capability.is_null() {
        return 0;
    }
    rsts_promise_reject_pending((*capability).promise, message)
}

#[no_mangle]
pub unsafe extern "C" fn rsts_promise_capability_free(capability: *mut RstsPromiseCapability) {
    if capability.is_null() {
        return;
    }
    let capability = Box::from_raw(capability);
    rsts_promise_free(capability.promise);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{rsts_promise_free, rsts_promise_state, RSTS_PROMISE_FULFILLED};

    #[test]
    fn capability_settles_once_and_keeps_the_promise_alive() {
        unsafe {
            let capability = rsts_promise_with_resolvers();
            let promise = rsts_promise_capability_promise(capability);
            assert_eq!(
                rsts_promise_capability_resolve(capability, std::ptr::null_mut(), None),
                1
            );
            assert_eq!(
                rsts_promise_capability_reject(capability, c"late".as_ptr()),
                0
            );
            rsts_promise_capability_free(capability);
            assert_eq!(rsts_promise_state(promise), RSTS_PROMISE_FULFILLED);
            rsts_promise_free(promise);
        }
    }
}
