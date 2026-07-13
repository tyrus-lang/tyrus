//! Destructors for compiler-boxed asynchronous payloads.

use std::ffi::{c_char, c_void, CString};

#[repr(C)]
struct RstsArray {
    data: *mut c_void,
    len: usize,
    capacity: usize,
}

#[repr(C)]
pub struct RstsAsyncError {
    message: *mut c_char,
}

#[repr(C)]
pub struct RstsAsyncErrorArray {
    data: *mut RstsAsyncError,
    len: usize,
    capacity: usize,
}

#[repr(C)]
pub struct RstsAsyncAggregateError {
    message: *mut c_char,
    errors: RstsAsyncErrorArray,
}

#[no_mangle]
pub unsafe extern "C" fn rsts_promise_clone_aggregate_error(
    promise: *const crate::promise::RstsPromise,
) -> *mut RstsAsyncAggregateError {
    let (message, errors) = crate::promise::promise_error_parts(promise);
    let message = CString::new(message)
        .unwrap_or_else(|_| CString::new("Promise rejected").unwrap())
        .into_raw();
    let mut errors = errors
        .into_iter()
        .map(|message| RstsAsyncError {
            message: CString::new(message)
                .unwrap_or_else(|_| CString::new("Promise rejected").unwrap())
                .into_raw(),
        })
        .collect::<Vec<_>>();
    let array = RstsAsyncErrorArray {
        data: errors.as_mut_ptr(),
        len: errors.len(),
        capacity: errors.capacity(),
    };
    std::mem::forget(errors);
    Box::into_raw(Box::new(RstsAsyncAggregateError {
        message,
        errors: array,
    }))
}

#[no_mangle]
pub unsafe extern "C" fn rsts_drop_async_aggregate_error(aggregate: *mut RstsAsyncAggregateError) {
    if aggregate.is_null() {
        return;
    }
    let aggregate = Box::from_raw(aggregate);
    if !aggregate.message.is_null() {
        drop(CString::from_raw(aggregate.message));
    }
    if !aggregate.errors.data.is_null() {
        let errors = Vec::from_raw_parts(
            aggregate.errors.data,
            aggregate.errors.len,
            aggregate.errors.capacity,
        );
        for error in errors {
            if !error.message.is_null() {
                drop(CString::from_raw(error.message));
            }
        }
    }
}

unsafe extern "C" {
    fn free(value: *mut c_void);
}

#[repr(C)]
struct RstsPromiseClosureContext {
    function: *mut c_void,
    environment: *mut c_void,
}

#[no_mangle]
pub unsafe extern "C" fn rsts_drop_promise_closure_context(context: *mut c_void) {
    if context.is_null() {
        return;
    }
    let closure = &*context.cast::<RstsPromiseClosureContext>();
    if !closure.environment.is_null() {
        free(closure.environment);
    }
    free(context);
}

#[no_mangle]
pub unsafe extern "C" fn rsts_drop_async_box(value: *mut c_void) {
    free(value);
}

#[no_mangle]
pub unsafe extern "C" fn rsts_drop_async_string(value: *mut c_void) {
    if value.is_null() {
        return;
    }
    let string = *(value.cast::<*mut c_char>());
    if !string.is_null() {
        free(string.cast());
    }
    free(value);
}

#[no_mangle]
pub unsafe extern "C" fn rsts_drop_async_copy_array(value: *mut c_void) {
    if value.is_null() {
        return;
    }
    let array = &*value.cast::<RstsArray>();
    if !array.data.is_null() {
        free(array.data);
    }
    free(value);
}

#[no_mangle]
pub unsafe extern "C" fn rsts_drop_async_string_array(value: *mut c_void) {
    if value.is_null() {
        return;
    }
    let array = &*value.cast::<RstsArray>();
    if !array.data.is_null() {
        let strings = std::slice::from_raw_parts_mut(array.data.cast::<*mut c_char>(), array.len);
        for string in strings {
            if !string.is_null() {
                free((*string).cast());
            }
        }
        free(array.data);
    }
    free(value);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CStr;

    #[test]
    fn aggregate_error_is_deep_cloned_for_an_async_catch_binding() {
        unsafe {
            let promise =
                crate::promise::rejected_aggregate(vec!["first".to_string(), "second".to_string()]);
            let aggregate = rsts_promise_clone_aggregate_error(promise);
            crate::rsts_promise_free(promise);
            assert_eq!(
                CStr::from_ptr((*aggregate).message).to_str().unwrap(),
                "All promises were rejected"
            );
            assert_eq!((*aggregate).errors.len, 2);
            assert_eq!(
                CStr::from_ptr((*(*aggregate).errors.data).message)
                    .to_str()
                    .unwrap(),
                "first"
            );
            assert_eq!(
                CStr::from_ptr((*(*aggregate).errors.data.add(1)).message)
                    .to_str()
                    .unwrap(),
                "second"
            );
            rsts_drop_async_aggregate_error(aggregate);
        }
    }
}
