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
    error: Option<PromiseError>,
    waiters: Vec<(unsafe extern "C" fn(*mut c_void), *mut c_void)>,
}

#[derive(Clone)]
struct PromiseError {
    message: CString,
    errors: Vec<CString>,
}

impl PromiseError {
    fn single(message: impl Into<String>) -> Self {
        Self {
            message: cstring_lossy(message),
            errors: Vec::new(),
        }
    }

    fn aggregate(messages: Vec<String>) -> Self {
        Self {
            message: cstring_lossy("All promises were rejected"),
            errors: messages.into_iter().map(cstring_lossy).collect(),
        }
    }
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
                error: Some(PromiseError::single(message)),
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
                error: Some(PromiseError::single(message)),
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

#[no_mangle]
pub unsafe extern "C" fn rsts_promise_fulfill_owned(
    promise: *mut RstsPromise,
    value: *mut c_void,
    drop_value: RstsPromiseDrop,
) -> i32 {
    let settled = rsts_promise_fulfill(promise, value, drop_value);
    if settled == 0 && !value.is_null() {
        if let Some(drop_value) = drop_value {
            drop_value(value);
        }
    }
    settled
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
        data.error = Some(PromiseError::single(message_from_ptr(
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
        data.error = Some(PromiseError::single(message_from_ptr(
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

/// Transfer the fulfilled payload out of a Promise exactly once.
///
/// The caller becomes responsible for the allocation returned by this function.
/// A second take, or a take from a non-fulfilled Promise, returns null.
#[no_mangle]
pub unsafe extern "C" fn rsts_promise_take_value(promise: *mut RstsPromise) -> *mut c_void {
    rsts_promise_take_payload(promise).0
}

pub(crate) unsafe fn rsts_promise_take_payload(
    promise: *mut RstsPromise,
) -> (*mut c_void, RstsPromiseDrop) {
    let mut data = promise_data(promise_ref(promise));
    if data.state != PromiseState::Fulfilled || data.value.is_null() {
        return (ptr::null_mut(), None);
    }
    let drop_value = data.drop_value.take();
    (
        std::mem::replace(&mut data.value, ptr::null_mut()),
        drop_value,
    )
}

pub(crate) unsafe fn promise_error_string(promise: *const RstsPromise) -> String {
    let data = promise_data(promise_ref(promise));
    data.error
        .as_ref()
        .map(|error| error.message.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Promise rejected without an error message".to_string())
}

pub(crate) unsafe fn promise_error_parts(promise: *const RstsPromise) -> (String, Vec<String>) {
    let data = promise_data(promise_ref(promise));
    data.error
        .as_ref()
        .map(|error| {
            (
                error.message.to_string_lossy().into_owned(),
                error
                    .errors
                    .iter()
                    .map(|message| message.to_string_lossy().into_owned())
                    .collect(),
            )
        })
        .unwrap_or_else(|| {
            (
                "Promise rejected without an error message".to_string(),
                Vec::new(),
            )
        })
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
        .map(|error| error.message.as_ptr())
        .unwrap_or(ptr::null())
}

/// Return the number of ordered child errors carried by an AggregateError.
#[no_mangle]
pub unsafe extern "C" fn rsts_promise_aggregate_error_count(promise: *const RstsPromise) -> usize {
    promise_data(promise_ref(promise))
        .error
        .as_ref()
        .map(|error| error.errors.len())
        .unwrap_or(0)
}

/// Return one ordered AggregateError child message, or null when out of bounds.
#[no_mangle]
pub unsafe extern "C" fn rsts_promise_aggregate_error_at(
    promise: *const RstsPromise,
    index: usize,
) -> *const c_char {
    promise_data(promise_ref(promise))
        .error
        .as_ref()
        .and_then(|error| error.errors.get(index))
        .map(|message| message.as_ptr())
        .unwrap_or(ptr::null())
}

pub(crate) fn rejected_aggregate(messages: Vec<String>) -> *mut RstsPromise {
    let mut promise = RstsPromise::pending();
    let data = promise.data.get_mut().unwrap();
    data.state = PromiseState::Rejected;
    data.error = Some(PromiseError::aggregate(messages));
    Arc::into_raw(Arc::new(promise)).cast_mut()
}

/// Copy a rejected or cancelled state from `source` into pending `target`.
#[no_mangle]
pub unsafe extern "C" fn rsts_promise_propagate_failure(
    source: *const RstsPromise,
    target: *mut RstsPromise,
) -> i32 {
    let (state, error) = {
        let source = promise_data(promise_ref(source));
        (source.state, source.error.clone())
    };
    if !matches!(state, PromiseState::Rejected | PromiseState::Cancelled) {
        return 0;
    }
    let target_ref = promise_ref(target);
    let waiters = {
        let mut target = promise_data(target_ref);
        if target.state != PromiseState::Pending {
            return 0;
        }
        target.state = state;
        target.error = error;
        std::mem::take(&mut target.waiters)
    };
    target_ref.settled.notify_all();
    wake_all(waiters);
    1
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
                .map(|error| error.message.as_ptr())
                .unwrap_or(ptr::null());
            crate::panic::abort_with(message, "rsts promise rejected")
        }
        PromiseState::Cancelled => {
            let message = data
                .error
                .as_ref()
                .map(|error| error.message.as_ptr())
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
    fn fulfilled_payload_can_be_taken_exactly_once() {
        DROPS.store(0, Ordering::SeqCst);
        let value = Box::into_raw(Box::new(42_i32)) as *mut c_void;
        let promise = rsts_promise_resolve(value, Some(count_drop));
        unsafe {
            let taken = rsts_promise_take_value(promise);
            assert_eq!(*(taken as *const i32), 42);
            assert!(rsts_promise_take_value(promise).is_null());
            rsts_promise_free(promise);
            assert_eq!(DROPS.load(Ordering::SeqCst), 0);
            drop(Box::from_raw(taken as *mut i32));
        }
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
    fn settling_once_wakes_every_registered_waiter_once() {
        let first = Box::into_raw(Box::new(AtomicUsize::new(0)));
        let second = Box::into_raw(Box::new(AtomicUsize::new(0)));
        let promise = rsts_promise_pending();
        unsafe {
            assert_eq!(
                rsts_promise_on_settle(promise, Some(count_wake), first.cast()),
                1
            );
            assert_eq!(
                rsts_promise_on_settle(promise, Some(count_wake), second.cast()),
                1
            );
            assert_eq!(rsts_promise_fulfill(promise, ptr::null_mut(), None), 1);
            assert_eq!((*first).load(Ordering::SeqCst), 1);
            assert_eq!((*second).load(Ordering::SeqCst), 1);
            assert_eq!(rsts_promise_fulfill(promise, ptr::null_mut(), None), 0);
            assert_eq!((*first).load(Ordering::SeqCst), 1);
            assert_eq!((*second).load(Ordering::SeqCst), 1);
            rsts_promise_free(promise);
            drop(Box::from_raw(first));
            drop(Box::from_raw(second));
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

    #[test]
    fn aggregate_error_preserves_input_order_and_stable_message() {
        let promise = rejected_aggregate(vec!["first".to_string(), "second".to_string()]);
        unsafe {
            assert_eq!(rsts_promise_state(promise), RSTS_PROMISE_REJECTED);
            assert_eq!(
                CStr::from_ptr(rsts_promise_error_message(promise))
                    .to_str()
                    .unwrap(),
                "All promises were rejected"
            );
            assert_eq!(rsts_promise_aggregate_error_count(promise), 2);
            assert_eq!(
                CStr::from_ptr(rsts_promise_aggregate_error_at(promise, 0))
                    .to_str()
                    .unwrap(),
                "first"
            );
            assert_eq!(
                CStr::from_ptr(rsts_promise_aggregate_error_at(promise, 1))
                    .to_str()
                    .unwrap(),
                "second"
            );
            assert!(rsts_promise_aggregate_error_at(promise, 2).is_null());
            rsts_promise_free(promise);
        }
    }
}
