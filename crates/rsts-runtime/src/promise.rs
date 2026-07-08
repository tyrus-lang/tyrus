//! Native Promise handle ABI used by async lowering.

use super::*;
use std::ffi::{c_char, CStr, CString};

pub const RSTS_PROMISE_PENDING: i32 = 0;
pub const RSTS_PROMISE_FULFILLED: i32 = 1;
pub const RSTS_PROMISE_REJECTED: i32 = 2;
pub const RSTS_PROMISE_CANCELLED: i32 = 3;

pub type RstsPromiseDrop = Option<unsafe extern "C" fn(*mut c_void)>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PromiseState {
    Pending,
    Fulfilled,
    Rejected,
    Cancelled,
}

impl PromiseState {
    fn code(self) -> i32 {
        match self {
            PromiseState::Pending => RSTS_PROMISE_PENDING,
            PromiseState::Fulfilled => RSTS_PROMISE_FULFILLED,
            PromiseState::Rejected => RSTS_PROMISE_REJECTED,
            PromiseState::Cancelled => RSTS_PROMISE_CANCELLED,
        }
    }
}

#[repr(C)]
pub struct RstsPromise {
    state: PromiseState,
    value: *mut c_void,
    drop_value: RstsPromiseDrop,
    error: Option<CString>,
}

impl RstsPromise {
    fn pending() -> Self {
        Self {
            state: PromiseState::Pending,
            value: ptr::null_mut(),
            drop_value: None,
            error: None,
        }
    }

    fn fulfilled(value: *mut c_void, drop_value: RstsPromiseDrop) -> Self {
        Self {
            state: PromiseState::Fulfilled,
            value,
            drop_value,
            error: None,
        }
    }

    fn rejected(message: String) -> Self {
        Self {
            state: PromiseState::Rejected,
            value: ptr::null_mut(),
            drop_value: None,
            error: Some(cstring_lossy(message)),
        }
    }

    fn cancelled(message: String) -> Self {
        Self {
            state: PromiseState::Cancelled,
            value: ptr::null_mut(),
            drop_value: None,
            error: Some(cstring_lossy(message)),
        }
    }

    unsafe fn drop_payload(&mut self) {
        if !self.value.is_null() {
            if let Some(drop_value) = self.drop_value {
                drop_value(self.value);
            }
        }
        self.value = ptr::null_mut();
        self.drop_value = None;
    }
}

impl Drop for RstsPromise {
    fn drop(&mut self) {
        unsafe {
            self.drop_payload();
        }
    }
}

fn cstring_lossy(message: impl Into<String>) -> CString {
    let message = message.into().replace('\0', "\\0");
    CString::new(message).unwrap_or_else(|_| CString::new("rsts promise error").unwrap())
}

unsafe fn message_from_ptr(message: *const c_char, fallback: &str) -> String {
    if message.is_null() {
        fallback.to_string()
    } else {
        CStr::from_ptr(message).to_string_lossy().into_owned()
    }
}

unsafe fn promise_mut<'a>(promise: *mut RstsPromise) -> &'a mut RstsPromise {
    if promise.is_null() {
        crate::panic::abort_with(ptr::null(), "rsts runtime error: null Promise handle");
    }
    &mut *promise
}

unsafe fn promise_ref<'a>(promise: *const RstsPromise) -> &'a RstsPromise {
    if promise.is_null() {
        crate::panic::abort_with(ptr::null(), "rsts runtime error: null Promise handle");
    }
    &*promise
}

/// Create a pending Promise handle.
#[no_mangle]
pub extern "C" fn rsts_promise_pending() -> *mut RstsPromise {
    Box::into_raw(Box::new(RstsPromise::pending()))
}

/// Create a fulfilled Promise handle that owns `value`.
#[no_mangle]
pub extern "C" fn rsts_promise_resolve(
    value: *mut c_void,
    drop_value: RstsPromiseDrop,
) -> *mut RstsPromise {
    Box::into_raw(Box::new(RstsPromise::fulfilled(value, drop_value)))
}

/// Create a fulfilled `Promise<void>`.
#[no_mangle]
pub extern "C" fn rsts_promise_resolve_void() -> *mut RstsPromise {
    rsts_promise_resolve(ptr::null_mut(), None)
}

/// Create a rejected Promise handle with a UTF-8 error message.
///
/// # Safety
///
/// `message` must be null or a valid NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn rsts_promise_reject(message: *const c_char) -> *mut RstsPromise {
    let message = message_from_ptr(message, "rsts promise rejected");
    Box::into_raw(Box::new(RstsPromise::rejected(message)))
}

/// Create a cancelled Promise handle with a UTF-8 reason.
///
/// # Safety
///
/// `message` must be null or a valid NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn rsts_promise_cancelled(message: *const c_char) -> *mut RstsPromise {
    let message = message_from_ptr(message, "rsts promise cancelled");
    Box::into_raw(Box::new(RstsPromise::cancelled(message)))
}

/// Fulfill a pending Promise. Returns 1 when the transition succeeds.
///
/// # Safety
///
/// `promise` must be a valid Promise handle returned by this runtime.
#[no_mangle]
pub unsafe extern "C" fn rsts_promise_fulfill(
    promise: *mut RstsPromise,
    value: *mut c_void,
    drop_value: RstsPromiseDrop,
) -> i32 {
    let promise = promise_mut(promise);
    if promise.state != PromiseState::Pending {
        return 0;
    }
    promise.state = PromiseState::Fulfilled;
    promise.value = value;
    promise.drop_value = drop_value;
    promise.error = None;
    1
}

/// Reject a pending Promise. Returns 1 when the transition succeeds.
///
/// # Safety
///
/// `promise` must be a valid Promise handle returned by this runtime and `message` must be null or a valid NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn rsts_promise_reject_pending(
    promise: *mut RstsPromise,
    message: *const c_char,
) -> i32 {
    let promise = promise_mut(promise);
    if promise.state != PromiseState::Pending {
        return 0;
    }
    promise.state = PromiseState::Rejected;
    promise.error = Some(cstring_lossy(message_from_ptr(
        message,
        "rsts promise rejected",
    )));
    1
}

/// Cancel a pending Promise. Returns 1 when the transition succeeds.
///
/// # Safety
///
/// `promise` must be a valid Promise handle returned by this runtime and `message` must be null or a valid NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn rsts_promise_cancel_pending(
    promise: *mut RstsPromise,
    message: *const c_char,
) -> i32 {
    let promise = promise_mut(promise);
    if promise.state != PromiseState::Pending {
        return 0;
    }
    promise.state = PromiseState::Cancelled;
    promise.error = Some(cstring_lossy(message_from_ptr(
        message,
        "rsts promise cancelled",
    )));
    1
}

/// Return the numeric Promise state.
///
/// # Safety
///
/// `promise` must be a valid Promise handle returned by this runtime.
#[no_mangle]
pub unsafe extern "C" fn rsts_promise_state(promise: *const RstsPromise) -> i32 {
    promise_ref(promise).state.code()
}

/// Return the fulfilled payload pointer without transferring ownership.
///
/// # Safety
///
/// `promise` must be a valid Promise handle returned by this runtime.
#[no_mangle]
pub unsafe extern "C" fn rsts_promise_value_ptr(promise: *const RstsPromise) -> *mut c_void {
    let promise = promise_ref(promise);
    if promise.state == PromiseState::Fulfilled {
        promise.value
    } else {
        ptr::null_mut()
    }
}

/// Return the rejection/cancellation message or null.
///
/// # Safety
///
/// `promise` must be a valid Promise handle returned by this runtime.
#[no_mangle]
pub unsafe extern "C" fn rsts_promise_error_message(promise: *const RstsPromise) -> *const c_char {
    promise_ref(promise)
        .error
        .as_ref()
        .map(|message| message.as_ptr())
        .unwrap_or(ptr::null())
}

/// Return the fulfilled payload pointer or abort on stderr for pending/rejected/cancelled promises.
///
/// # Safety
///
/// `promise` must be a valid Promise handle returned by this runtime.
#[no_mangle]
pub unsafe extern "C" fn rsts_promise_await(promise: *mut RstsPromise) -> *mut c_void {
    let promise = promise_mut(promise);
    match promise.state {
        PromiseState::Fulfilled => promise.value,
        PromiseState::Pending => crate::panic::abort_with(
            ptr::null(),
            "rsts runtime error: attempted to await a pending Promise before executor support is implemented",
        ),
        PromiseState::Rejected => {
            let message = promise
                .error
                .as_ref()
                .map(|message| message.as_ptr())
                .unwrap_or(ptr::null());
            crate::panic::abort_with(message, "rsts promise rejected")
        }
        PromiseState::Cancelled => {
            let message = promise
                .error
                .as_ref()
                .map(|message| message.as_ptr())
                .unwrap_or(ptr::null());
            crate::panic::abort_with(message, "rsts promise cancelled")
        }
    }
}

/// Free a Promise handle and its owned payload.
///
/// # Safety
///
/// `promise` must be null or a handle returned by this runtime that has not already been freed.
#[no_mangle]
pub unsafe extern "C" fn rsts_promise_free(promise: *mut RstsPromise) {
    if !promise.is_null() {
        drop(Box::from_raw(promise));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static DROPS: AtomicUsize = AtomicUsize::new(0);

    unsafe extern "C" fn count_drop(value: *mut c_void) {
        if !value.is_null() {
            drop(Box::from_raw(value as *mut i32));
            DROPS.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[test]
    fn resolved_promise_exposes_value_and_frees_payload() {
        DROPS.store(0, Ordering::SeqCst);
        let value = Box::into_raw(Box::new(42_i32)) as *mut c_void;
        let promise = rsts_promise_resolve(value, Some(count_drop));
        unsafe {
            assert_eq!(rsts_promise_state(promise), RSTS_PROMISE_FULFILLED);
            assert_eq!(rsts_promise_value_ptr(promise), value);
            assert_eq!(rsts_promise_await(promise), value);
            rsts_promise_free(promise);
        }
        assert_eq!(DROPS.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn pending_promise_can_be_fulfilled_once() {
        DROPS.store(0, Ordering::SeqCst);
        let promise = rsts_promise_pending();
        let first = Box::into_raw(Box::new(1_i32)) as *mut c_void;
        let second = Box::into_raw(Box::new(2_i32)) as *mut c_void;
        unsafe {
            assert_eq!(rsts_promise_state(promise), RSTS_PROMISE_PENDING);
            assert_eq!(rsts_promise_fulfill(promise, first, Some(count_drop)), 1);
            assert_eq!(rsts_promise_fulfill(promise, second, Some(count_drop)), 0);
            assert_eq!(rsts_promise_state(promise), RSTS_PROMISE_FULFILLED);
            assert_eq!(rsts_promise_value_ptr(promise), first);
            rsts_promise_free(promise);
            count_drop(second);
        }
        assert_eq!(DROPS.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn rejected_promise_exposes_error_message() {
        let message = CString::new("failed").unwrap();
        let promise = unsafe { rsts_promise_reject(message.as_ptr()) };
        unsafe {
            assert_eq!(rsts_promise_state(promise), RSTS_PROMISE_REJECTED);
            let actual = CStr::from_ptr(rsts_promise_error_message(promise))
                .to_str()
                .unwrap();
            assert_eq!(actual, "failed");
            rsts_promise_free(promise);
        }
    }

    #[test]
    fn cancelled_pending_promise_keeps_reason() {
        let promise = rsts_promise_pending();
        let message = CString::new("shutdown").unwrap();
        unsafe {
            assert_eq!(rsts_promise_cancel_pending(promise, message.as_ptr()), 1);
            assert_eq!(rsts_promise_state(promise), RSTS_PROMISE_CANCELLED);
            let actual = CStr::from_ptr(rsts_promise_error_message(promise))
                .to_str()
                .unwrap();
            assert_eq!(actual, "shutdown");
            rsts_promise_free(promise);
        }
    }
}
