//! Native Promise handle ABI used by async lowering.

use super::*;
use std::ffi::{c_char, CStr, CString};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

pub const RSTS_PROMISE_PENDING: i32 = 0;
pub const RSTS_PROMISE_FULFILLED: i32 = 1;
pub const RSTS_PROMISE_REJECTED: i32 = 2;
pub const RSTS_PROMISE_CANCELLED: i32 = 3;

pub type RstsPromiseDrop = Option<unsafe extern "C" fn(*mut c_void)>;
pub type RstsPromiseWake = Option<unsafe extern "C" fn(*mut c_void)>;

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
    data: Mutex<PromiseData>,
    settled: Condvar,
}

struct PromiseData {
    state: PromiseState,
    value: *mut c_void,
    drop_value: RstsPromiseDrop,
    error: Option<CString>,
    waiters: Vec<(unsafe extern "C" fn(*mut c_void), *mut c_void)>,
}

// Payloads and waiter contexts cross threads only through the runtime ABI. The
// compiler/runtime contract owns their lifetimes, while the mutex serializes all
// state transitions and waiter-list access.
unsafe impl Send for PromiseData {}

impl RstsPromise {
    fn pending() -> Self {
        Self {
            data: Mutex::new(PromiseData {
                state: PromiseState::Pending,
                value: ptr::null_mut(),
                drop_value: None,
                error: None,
                waiters: Vec::new(),
            }),
            settled: Condvar::new(),
        }
    }

    fn fulfilled(value: *mut c_void, drop_value: RstsPromiseDrop) -> Self {
        Self {
            data: Mutex::new(PromiseData {
                state: PromiseState::Fulfilled,
                value,
                drop_value,
                error: None,
                waiters: Vec::new(),
            }),
            settled: Condvar::new(),
        }
    }

    fn rejected(message: String) -> Self {
        Self {
            data: Mutex::new(PromiseData {
                state: PromiseState::Rejected,
                value: ptr::null_mut(),
                drop_value: None,
                error: Some(cstring_lossy(message)),
                waiters: Vec::new(),
            }),
            settled: Condvar::new(),
        }
    }

    fn cancelled(message: String) -> Self {
        Self {
            data: Mutex::new(PromiseData {
                state: PromiseState::Cancelled,
                value: ptr::null_mut(),
                drop_value: None,
                error: Some(cstring_lossy(message)),
                waiters: Vec::new(),
            }),
            settled: Condvar::new(),
        }
    }
}

impl Drop for PromiseData {
    fn drop(&mut self) {
        unsafe {
            if !self.value.is_null() {
                if let Some(drop_value) = self.drop_value {
                    drop_value(self.value);
                }
            }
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

unsafe fn promise_ref<'a>(promise: *const RstsPromise) -> &'a RstsPromise {
    if promise.is_null() {
        crate::panic::abort_with(ptr::null(), "rsts runtime error: null Promise handle");
    }
    &*promise
}

fn promise_data(promise: &RstsPromise) -> MutexGuard<'_, PromiseData> {
    promise
        .data
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn wake_all(waiters: Vec<(unsafe extern "C" fn(*mut c_void), *mut c_void)>) {
    for (wake, context) in waiters {
        unsafe { wake(context) };
    }
}

pub(crate) unsafe fn wait_until_settled(promise: *mut RstsPromise) -> i32 {
    let promise = promise_ref(promise);
    let mut data = promise_data(promise);
    while data.state == PromiseState::Pending {
        data = promise
            .settled
            .wait(data)
            .unwrap_or_else(|poisoned| poisoned.into_inner());
    }
    data.state.code()
}

/// Create a pending Promise handle.
#[no_mangle]
pub extern "C" fn rsts_promise_pending() -> *mut RstsPromise {
    Arc::into_raw(Arc::new(RstsPromise::pending())).cast_mut()
}

/// Create a fulfilled Promise handle that owns `value`.
#[no_mangle]
pub extern "C" fn rsts_promise_resolve(
    value: *mut c_void,
    drop_value: RstsPromiseDrop,
) -> *mut RstsPromise {
    Arc::into_raw(Arc::new(RstsPromise::fulfilled(value, drop_value))).cast_mut()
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
    Arc::into_raw(Arc::new(RstsPromise::rejected(message))).cast_mut()
}

/// Create a cancelled Promise handle with a UTF-8 reason.
///
/// # Safety
///
/// `message` must be null or a valid NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn rsts_promise_cancelled(message: *const c_char) -> *mut RstsPromise {
    let message = message_from_ptr(message, "rsts promise cancelled");
    Arc::into_raw(Arc::new(RstsPromise::cancelled(message))).cast_mut()
}

/// Retain a Promise handle for another owner, such as an executor task.
///
/// # Safety
///
/// `promise` must be a valid Promise handle returned by this runtime.
#[no_mangle]
pub unsafe extern "C" fn rsts_promise_retain(promise: *mut RstsPromise) -> *mut RstsPromise {
    let _ = promise_ref(promise);
    Arc::increment_strong_count(promise);
    promise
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
    let promise = promise_ref(promise);
    let waiters = {
        let mut data = promise_data(promise);
        if data.state != PromiseState::Pending {
            return 0;
        }
        data.state = PromiseState::Fulfilled;
        data.value = value;
        data.drop_value = drop_value;
        data.error = None;
        std::mem::take(&mut data.waiters)
    };
    promise.settled.notify_all();
    wake_all(waiters);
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
    let promise = promise_ref(promise);
    let waiters = {
        let mut data = promise_data(promise);
        if data.state != PromiseState::Pending {
            return 0;
        }
        data.state = PromiseState::Rejected;
        data.error = Some(cstring_lossy(message_from_ptr(
            message,
            "rsts promise rejected",
        )));
        std::mem::take(&mut data.waiters)
    };
    promise.settled.notify_all();
    wake_all(waiters);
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
    let promise = promise_ref(promise);
    let waiters = {
        let mut data = promise_data(promise);
        if data.state != PromiseState::Pending {
            return 0;
        }
        data.state = PromiseState::Cancelled;
        data.error = Some(cstring_lossy(message_from_ptr(
            message,
            "rsts promise cancelled",
        )));
        std::mem::take(&mut data.waiters)
    };
    promise.settled.notify_all();
    wake_all(waiters);
    1
}

/// Register a wake callback for a pending Promise.
///
/// Returns 1 when the callback was registered. If the Promise is already
/// settled, invokes the callback immediately and returns 0.
///
/// # Safety
///
/// `promise` must be valid. `context` must remain valid until the callback runs.
#[no_mangle]
pub unsafe extern "C" fn rsts_promise_on_settle(
    promise: *mut RstsPromise,
    wake: RstsPromiseWake,
    context: *mut c_void,
) -> i32 {
    let promise = promise_ref(promise);
    let Some(wake) = wake else {
        return 0;
    };
    {
        let mut data = promise_data(promise);
        if data.state == PromiseState::Pending {
            data.waiters.push((wake, context));
            return 1;
        }
    }
    wake(context);
    0
}

/// Return the numeric Promise state.
///
/// # Safety
///
/// `promise` must be a valid Promise handle returned by this runtime.
#[no_mangle]
pub unsafe extern "C" fn rsts_promise_state(promise: *const RstsPromise) -> i32 {
    promise_data(promise_ref(promise)).state.code()
}

/// Return the fulfilled payload pointer without transferring ownership.
///
/// # Safety
///
/// `promise` must be a valid Promise handle returned by this runtime.
#[no_mangle]
pub unsafe extern "C" fn rsts_promise_value_ptr(promise: *const RstsPromise) -> *mut c_void {
    let data = promise_data(promise_ref(promise));
    if data.state == PromiseState::Fulfilled {
        data.value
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
    promise_data(promise_ref(promise))
        .error
        .as_ref()
        .map(|message| message.as_ptr())
        .unwrap_or(ptr::null())
}

/// Copy a rejected or cancelled state from `source` into pending `target`.
#[no_mangle]
pub unsafe extern "C" fn rsts_promise_propagate_failure(
    source: *const RstsPromise,
    target: *mut RstsPromise,
) -> i32 {
    let source = promise_data(promise_ref(source));
    let message = source
        .error
        .as_ref()
        .map(|message| message.as_ptr())
        .unwrap_or(ptr::null());
    match source.state {
        PromiseState::Rejected => rsts_promise_reject_pending(target, message),
        PromiseState::Cancelled => rsts_promise_cancel_pending(target, message),
        PromiseState::Pending | PromiseState::Fulfilled => 0,
    }
}

/// Return the fulfilled payload pointer or abort on stderr for pending/rejected/cancelled promises.
///
/// # Safety
///
/// `promise` must be a valid Promise handle returned by this runtime.
#[no_mangle]
pub unsafe extern "C" fn rsts_promise_await(promise: *mut RstsPromise) -> *mut c_void {
    let data = promise_data(promise_ref(promise));
    match data.state {
        PromiseState::Fulfilled => data.value,
        PromiseState::Pending => crate::panic::abort_with(
            ptr::null(),
            "rsts runtime error: attempted to await a pending Promise before executor support is implemented",
        ),
        PromiseState::Rejected => {
            let message = data
                .error
                .as_ref()
                .map(|message| message.as_ptr())
                .unwrap_or(ptr::null());
            crate::panic::abort_with(message, "rsts promise rejected")
        }
        PromiseState::Cancelled => {
            let message = data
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
        Arc::decrement_strong_count(promise);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;

    static DROPS: AtomicUsize = AtomicUsize::new(0);

    unsafe extern "C" fn count_drop(value: *mut c_void) {
        if !value.is_null() {
            drop(Box::from_raw(value as *mut i32));
            DROPS.fetch_add(1, Ordering::SeqCst);
        }
    }

    unsafe extern "C" fn count_wake(context: *mut c_void) {
        let counter = &*(context as *const AtomicUsize);
        counter.fetch_add(1, Ordering::SeqCst);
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

    #[test]
    fn pending_promise_can_settle_from_another_thread_and_wake_once() {
        let wakes = Box::into_raw(Box::new(AtomicUsize::new(0)));
        let promise = rsts_promise_pending();
        unsafe {
            assert_eq!(
                rsts_promise_on_settle(promise, Some(count_wake), wakes.cast()),
                1
            );
            rsts_promise_retain(promise);
        }

        let promise_address = promise as usize;
        let producer = thread::spawn(move || unsafe {
            let promise = promise_address as *mut RstsPromise;
            assert_eq!(rsts_promise_fulfill(promise, ptr::null_mut(), None), 1);
            rsts_promise_free(promise);
        });
        producer.join().unwrap();

        unsafe {
            assert_eq!(rsts_promise_state(promise), RSTS_PROMISE_FULFILLED);
            assert_eq!((*wakes).load(Ordering::SeqCst), 1);
            rsts_promise_free(promise);
            drop(Box::from_raw(wakes));
        }
    }

    #[test]
    fn settled_promise_wakes_new_waiter_immediately() {
        let wakes = Box::into_raw(Box::new(AtomicUsize::new(0)));
        let promise = rsts_promise_resolve_void();
        unsafe {
            assert_eq!(
                rsts_promise_on_settle(promise, Some(count_wake), wakes.cast()),
                0
            );
            assert_eq!((*wakes).load(Ordering::SeqCst), 1);
            rsts_promise_free(promise);
            drop(Box::from_raw(wakes));
        }
    }

    #[test]
    fn rejected_and_cancelled_states_propagate_without_aborting() {
        unsafe {
            let rejected = rsts_promise_reject(c"boom".as_ptr());
            let rejected_target = rsts_promise_pending();
            let cancelled = rsts_promise_cancelled(c"stop".as_ptr());
            let cancelled_target = rsts_promise_pending();
            assert_eq!(rsts_promise_propagate_failure(rejected, rejected_target), 1);
            assert_eq!(rsts_promise_state(rejected_target), RSTS_PROMISE_REJECTED);
            assert_eq!(
                rsts_promise_propagate_failure(cancelled, cancelled_target),
                1
            );
            assert_eq!(rsts_promise_state(cancelled_target), RSTS_PROMISE_CANCELLED);
            rsts_promise_free(rejected);
            rsts_promise_free(rejected_target);
            rsts_promise_free(cancelled);
            rsts_promise_free(cancelled_target);
        }
    }
}
