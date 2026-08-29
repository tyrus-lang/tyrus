//! Native Promise handle ABI used by async lowering.

use super::*;
pub use crate::abi::TyrusPromiseDrop;
use std::ffi::CString;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use tyrus_string::TyrusString;

pub const TYRUS_PROMISE_PENDING: i32 = 0;
pub const TYRUS_PROMISE_FULFILLED: i32 = 1;
pub const TYRUS_PROMISE_REJECTED: i32 = 2;
pub const TYRUS_PROMISE_CANCELLED: i32 = 3;

pub type TyrusPromiseWake = Option<unsafe extern "C" fn(*mut c_void)>;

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
            PromiseState::Pending => TYRUS_PROMISE_PENDING,
            PromiseState::Fulfilled => TYRUS_PROMISE_FULFILLED,
            PromiseState::Rejected => TYRUS_PROMISE_REJECTED,
            PromiseState::Cancelled => TYRUS_PROMISE_CANCELLED,
        }
    }
}

#[repr(C)]
pub struct TyrusPromise {
    data: Mutex<PromiseData>,
    settled: Condvar,
}

struct PromiseData {
    state: PromiseState,
    value: *mut c_void,
    drop_value: TyrusPromiseDrop,
    /// Boxed rather than inline: the payload is three collections wide, and a
    /// Promise that settles successfully — the overwhelming majority — would
    /// otherwise carry that space for a value it never stores.
    error: Option<Box<PromiseError>>,
    waiters: Vec<(unsafe extern "C" fn(*mut c_void), *mut c_void)>,
}

#[derive(Clone)]
struct PromiseError {
    message: CString,
    code: Option<CString>,
    errors: Vec<CString>,
}

impl PromiseError {
    fn single(message: impl Into<String>) -> Box<Self> {
        Box::new(Self {
            message: cstring_lossy(message),
            code: None,
            errors: Vec::new(),
        })
    }

    fn structured(code: impl Into<String>, message: impl Into<String>) -> Box<Self> {
        Box::new(Self {
            message: cstring_lossy(message),
            code: Some(cstring_lossy(code)),
            errors: Vec::new(),
        })
    }

    fn aggregate(messages: Vec<String>) -> Box<Self> {
        Box::new(Self {
            message: cstring_lossy("All promises were rejected"),
            code: None,
            errors: messages.into_iter().map(cstring_lossy).collect(),
        })
    }
}

// Payloads and waiter contexts cross threads only through the runtime ABI. The
// compiler/runtime contract owns their lifetimes, while the mutex serializes all
// state transitions and waiter-list access.
unsafe impl Send for PromiseData {}

impl TyrusPromise {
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

    fn fulfilled(value: *mut c_void, drop_value: TyrusPromiseDrop) -> Self {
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
    CString::new(message).unwrap_or_else(|_| CString::new("tyrus promise error").expect("no NUL"))
}

unsafe fn message_from_ptr(message: TyrusString, fallback: &str) -> String {
    if message.is_null() {
        fallback.to_string()
    } else {
        unsafe { message.as_str() }.to_owned()
    }
}

unsafe fn promise_ref<'a>(promise: *const TyrusPromise) -> &'a TyrusPromise {
    if promise.is_null() {
        crate::panic::abort_with(
            TyrusString::null(),
            "tyrus runtime error: null Promise handle",
        );
    }
    &*promise
}

fn promise_data(promise: &TyrusPromise) -> MutexGuard<'_, PromiseData> {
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

pub(crate) unsafe fn wait_until_settled(promise: *mut TyrusPromise) -> i32 {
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
pub extern "C" fn tyrus_promise_pending() -> *mut TyrusPromise {
    Arc::into_raw(Arc::new(TyrusPromise::pending())).cast_mut()
}

/// Create a fulfilled Promise handle that owns `value`.
#[no_mangle]
pub extern "C" fn tyrus_promise_resolve(
    value: *mut c_void,
    drop_value: TyrusPromiseDrop,
) -> *mut TyrusPromise {
    Arc::into_raw(Arc::new(TyrusPromise::fulfilled(value, drop_value))).cast_mut()
}

/// Create a fulfilled `Promise<void>`.
#[no_mangle]
pub extern "C" fn tyrus_promise_resolve_void() -> *mut TyrusPromise {
    tyrus_promise_resolve(ptr::null_mut(), None)
}

/// Create a rejected Promise handle with a UTF-8 error message.
///
/// # Safety
///
/// `message` must be a valid `TyrusString` — the absent value, or one whose buffer stays live for the duration of the call. The buffer is not NUL-terminated and must not be read as a C string.
#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_reject(message: TyrusString) -> *mut TyrusPromise {
    let message = message_from_ptr(message, "tyrus promise rejected");
    Arc::into_raw(Arc::new(TyrusPromise::rejected(message))).cast_mut()
}

/// Create a cancelled Promise handle with a UTF-8 reason.
///
/// # Safety
///
/// `message` must be a valid `TyrusString` — the absent value, or one whose buffer stays live for the duration of the call. The buffer is not NUL-terminated and must not be read as a C string.
#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_cancelled(message: TyrusString) -> *mut TyrusPromise {
    let message = message_from_ptr(message, "tyrus promise cancelled");
    Arc::into_raw(Arc::new(TyrusPromise::cancelled(message))).cast_mut()
}

/// Retain a Promise handle for another owner, such as an executor task.
///
/// # Safety
///
/// `promise` must be a valid Promise handle returned by this runtime.
#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_retain(promise: *mut TyrusPromise) -> *mut TyrusPromise {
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
pub unsafe extern "C" fn tyrus_promise_fulfill(
    promise: *mut TyrusPromise,
    value: *mut c_void,
    drop_value: TyrusPromiseDrop,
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
pub unsafe extern "C" fn tyrus_promise_fulfill_owned(
    promise: *mut TyrusPromise,
    value: *mut c_void,
    drop_value: TyrusPromiseDrop,
) -> i32 {
    let settled = tyrus_promise_fulfill(promise, value, drop_value);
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
/// `promise` must be a valid Promise handle returned by this runtime, and `message` must be a valid `TyrusString` — the absent value, or one whose buffer stays live for the duration of the call. The buffer is not NUL-terminated and must not be read as a C string.
#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_reject_pending(
    promise: *mut TyrusPromise,
    message: TyrusString,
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
            "tyrus promise rejected",
        )));
        std::mem::take(&mut data.waiters)
    };
    promise.settled.notify_all();
    wake_all(waiters);
    1
}

/// Reject a pending Promise with a stable error code and human-readable message.
#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_reject_pending_structured(
    promise: *mut TyrusPromise,
    code: TyrusString,
    message: TyrusString,
) -> i32 {
    let promise_ref = promise_ref(promise);
    let waiters = {
        let mut data = promise_data(promise_ref);
        if data.state != PromiseState::Pending {
            return 0;
        }
        data.state = PromiseState::Rejected;
        data.error = Some(PromiseError::structured(
            message_from_ptr(code, "ERR_RUNTIME"),
            message_from_ptr(message, "tyrus promise rejected"),
        ));
        std::mem::take(&mut data.waiters)
    };
    promise_ref.settled.notify_all();
    wake_all(waiters);
    1
}

/// Cancel a pending Promise. Returns 1 when the transition succeeds.
///
/// # Safety
///
/// `promise` must be a valid Promise handle returned by this runtime, and `message` must be a valid `TyrusString` — the absent value, or one whose buffer stays live for the duration of the call. The buffer is not NUL-terminated and must not be read as a C string.
#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_cancel_pending(
    promise: *mut TyrusPromise,
    message: TyrusString,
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
            "tyrus promise cancelled",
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
pub unsafe extern "C" fn tyrus_promise_on_settle(
    promise: *mut TyrusPromise,
    wake: TyrusPromiseWake,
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

/// Remove the pending waiter whose context matches `context`.
///
/// The caller owns the retained context reference associated with a removed
/// waiter and must release it. Once settlement has taken the waiter list this
/// returns `false`; the wake callback then remains responsible for that
/// reference.
pub(crate) unsafe fn remove_pending_waiter_context(
    promise: *mut TyrusPromise,
    context: *mut c_void,
) -> bool {
    let mut data = promise_data(promise_ref(promise));
    if data.state != PromiseState::Pending {
        return false;
    }
    let Some(index) = data
        .waiters
        .iter()
        .position(|(_, candidate)| *candidate == context)
    else {
        return false;
    };
    data.waiters.swap_remove(index);
    true
}

/// Return the numeric Promise state.
///
/// # Safety
///
/// `promise` must be a valid Promise handle returned by this runtime.
#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_state(promise: *const TyrusPromise) -> i32 {
    promise_data(promise_ref(promise)).state.code()
}

/// Return the fulfilled payload pointer without transferring ownership.
///
/// # Safety
///
/// `promise` must be a valid Promise handle returned by this runtime.
#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_value_ptr(promise: *const TyrusPromise) -> *mut c_void {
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
pub unsafe extern "C" fn tyrus_promise_take_value(promise: *mut TyrusPromise) -> *mut c_void {
    tyrus_promise_take_payload(promise).0
}

pub(crate) unsafe fn tyrus_promise_take_payload(
    promise: *mut TyrusPromise,
) -> (*mut c_void, TyrusPromiseDrop) {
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

pub(crate) unsafe fn promise_error_string(promise: *const TyrusPromise) -> String {
    let data = promise_data(promise_ref(promise));
    data.error
        .as_ref()
        .map(|error| error.message.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Promise rejected without an error message".to_string())
}

pub(crate) unsafe fn promise_error_parts(promise: *const TyrusPromise) -> (String, Vec<String>) {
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
pub unsafe extern "C" fn tyrus_promise_error_message(promise: *const TyrusPromise) -> TyrusString {
    promise_data(promise_ref(promise))
        .error
        .as_ref()
        .and_then(|error| unsafe { TyrusString::lend(error.message.to_str().ok()?) })
        .unwrap_or_else(TyrusString::null)
}

/// Return the stable structured error code, or the null string for an
/// unstructured error.
///
/// Lends rather than allocates, exactly like [`tyrus_promise_error_message`]:
/// the caller clones it into its own frame when it needs to keep it.
#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_error_code(promise: *const TyrusPromise) -> TyrusString {
    promise_data(promise_ref(promise))
        .error
        .as_ref()
        .and_then(|error| unsafe { TyrusString::lend(error.code.as_ref()?.to_str().ok()?) })
        .unwrap_or_else(TyrusString::null)
}

/// Return the number of ordered child errors carried by an AggregateError.
#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_aggregate_error_count(
    promise: *const TyrusPromise,
) -> usize {
    promise_data(promise_ref(promise))
        .error
        .as_ref()
        .map(|error| error.errors.len())
        .unwrap_or(0)
}

/// Return one ordered AggregateError child message, or null when out of bounds.
#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_aggregate_error_at(
    promise: *const TyrusPromise,
    index: usize,
) -> TyrusString {
    promise_data(promise_ref(promise))
        .error
        .as_ref()
        .and_then(|error| error.errors.get(index))
        .and_then(|message| unsafe { TyrusString::lend(message.to_str().ok()?) })
        .unwrap_or_else(TyrusString::null)
}

pub(crate) fn rejected_aggregate(messages: Vec<String>) -> *mut TyrusPromise {
    let mut promise = TyrusPromise::pending();
    let data = promise.data.get_mut().unwrap();
    data.state = PromiseState::Rejected;
    data.error = Some(PromiseError::aggregate(messages));
    Arc::into_raw(Arc::new(promise)).cast_mut()
}

/// Copy a rejected or cancelled state from `source` into pending `target`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_propagate_failure(
    source: *const TyrusPromise,
    target: *mut TyrusPromise,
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
pub unsafe extern "C" fn tyrus_promise_await(promise: *mut TyrusPromise) -> *mut c_void {
    let data = promise_data(promise_ref(promise));
    match data.state {
        PromiseState::Fulfilled => data.value,
        PromiseState::Pending => crate::panic::abort_with(
            TyrusString::null(),
            "tyrus runtime error: attempted to await a pending Promise before executor support is implemented",
        ),
        PromiseState::Rejected => {
            let message = data
                .error
                .as_ref()
                .and_then(|error| unsafe { TyrusString::lend(error.message.to_str().ok()?) })
                .unwrap_or_else(TyrusString::null);
            crate::panic::abort_with(message, "tyrus promise rejected")
        }
        PromiseState::Cancelled => {
            let message = data
                .error
                .as_ref()
                .and_then(|error| unsafe { TyrusString::lend(error.message.to_str().ok()?) })
                .unwrap_or_else(TyrusString::null);
            crate::panic::abort_with(message, "tyrus promise cancelled")
        }
    }
}

/// Free a Promise handle and its owned payload.
///
/// # Safety
///
/// `promise` must be null or a handle returned by this runtime that has not already been freed.
#[no_mangle]
pub unsafe extern "C" fn tyrus_promise_free(promise: *mut TyrusPromise) {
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
    fn a_promise_pays_only_a_pointer_for_the_error_it_may_never_hold() {
        // The niche in `Box` makes the absent case free, so a fulfilled Promise
        // carries one pointer instead of the whole three-collection payload.
        assert_eq!(
            std::mem::size_of::<Option<Box<PromiseError>>>(),
            std::mem::size_of::<*const c_void>()
        );
        assert!(std::mem::size_of::<PromiseError>() > std::mem::size_of::<*const c_void>());
    }

    #[test]
    fn resolved_promise_exposes_value_and_frees_payload() {
        DROPS.store(0, Ordering::SeqCst);
        let value = Box::into_raw(Box::new(42_i32)) as *mut c_void;
        let promise = tyrus_promise_resolve(value, Some(count_drop));
        unsafe {
            assert_eq!(tyrus_promise_state(promise), TYRUS_PROMISE_FULFILLED);
            assert_eq!(tyrus_promise_value_ptr(promise), value);
            assert_eq!(tyrus_promise_await(promise), value);
            tyrus_promise_free(promise);
        }
        assert_eq!(DROPS.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn fulfilled_payload_can_be_taken_exactly_once() {
        DROPS.store(0, Ordering::SeqCst);
        let value = Box::into_raw(Box::new(42_i32)) as *mut c_void;
        let promise = tyrus_promise_resolve(value, Some(count_drop));
        unsafe {
            let taken = tyrus_promise_take_value(promise);
            assert_eq!(*(taken as *const i32), 42);
            assert!(tyrus_promise_take_value(promise).is_null());
            tyrus_promise_free(promise);
            assert_eq!(DROPS.load(Ordering::SeqCst), 0);
            drop(Box::from_raw(taken as *mut i32));
        }
    }

    #[test]
    fn pending_promise_can_be_fulfilled_once() {
        DROPS.store(0, Ordering::SeqCst);
        let promise = tyrus_promise_pending();
        let first = Box::into_raw(Box::new(1_i32)) as *mut c_void;
        let second = Box::into_raw(Box::new(2_i32)) as *mut c_void;
        unsafe {
            assert_eq!(tyrus_promise_state(promise), TYRUS_PROMISE_PENDING);
            assert_eq!(tyrus_promise_fulfill(promise, first, Some(count_drop)), 1);
            assert_eq!(tyrus_promise_fulfill(promise, second, Some(count_drop)), 0);
            assert_eq!(tyrus_promise_state(promise), TYRUS_PROMISE_FULFILLED);
            assert_eq!(tyrus_promise_value_ptr(promise), first);
            tyrus_promise_free(promise);
            count_drop(second);
        }
        assert_eq!(DROPS.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn rejected_promise_exposes_error_message() {
        let message = TyrusString::literal("failed");
        let promise = unsafe { tyrus_promise_reject(message.borrow()) };
        unsafe {
            assert_eq!(tyrus_promise_state(promise), TYRUS_PROMISE_REJECTED);
            let reason = tyrus_promise_error_message(promise);
            let actual = reason.as_str();
            assert_eq!(actual, "failed");
            tyrus_promise_free(promise);
        }
    }

    #[test]
    fn cancelled_pending_promise_keeps_reason() {
        let promise = tyrus_promise_pending();
        let message = TyrusString::literal("shutdown");
        unsafe {
            assert_eq!(tyrus_promise_cancel_pending(promise, message.borrow()), 1);
            assert_eq!(tyrus_promise_state(promise), TYRUS_PROMISE_CANCELLED);
            let reason = tyrus_promise_error_message(promise);
            let actual = reason.as_str();
            assert_eq!(actual, "shutdown");
            tyrus_promise_free(promise);
        }
    }

    #[test]
    fn pending_promise_can_settle_from_another_thread_and_wake_once() {
        let wakes = Box::into_raw(Box::new(AtomicUsize::new(0)));
        let promise = tyrus_promise_pending();
        unsafe {
            assert_eq!(
                tyrus_promise_on_settle(promise, Some(count_wake), wakes.cast()),
                1
            );
            tyrus_promise_retain(promise);
        }

        let promise_address = promise as usize;
        let producer = thread::spawn(move || unsafe {
            let promise = promise_address as *mut TyrusPromise;
            assert_eq!(tyrus_promise_fulfill(promise, ptr::null_mut(), None), 1);
            tyrus_promise_free(promise);
        });
        producer.join().unwrap();

        unsafe {
            assert_eq!(tyrus_promise_state(promise), TYRUS_PROMISE_FULFILLED);
            assert_eq!((*wakes).load(Ordering::SeqCst), 1);
            tyrus_promise_free(promise);
            drop(Box::from_raw(wakes));
        }
    }

    #[test]
    fn settled_promise_wakes_new_waiter_immediately() {
        let wakes = Box::into_raw(Box::new(AtomicUsize::new(0)));
        let promise = tyrus_promise_resolve_void();
        unsafe {
            assert_eq!(
                tyrus_promise_on_settle(promise, Some(count_wake), wakes.cast()),
                0
            );
            assert_eq!((*wakes).load(Ordering::SeqCst), 1);
            tyrus_promise_free(promise);
            drop(Box::from_raw(wakes));
        }
    }

    #[test]
    fn settling_once_wakes_every_registered_waiter_once() {
        let first = Box::into_raw(Box::new(AtomicUsize::new(0)));
        let second = Box::into_raw(Box::new(AtomicUsize::new(0)));
        let promise = tyrus_promise_pending();
        unsafe {
            assert_eq!(
                tyrus_promise_on_settle(promise, Some(count_wake), first.cast()),
                1
            );
            assert_eq!(
                tyrus_promise_on_settle(promise, Some(count_wake), second.cast()),
                1
            );
            assert_eq!(tyrus_promise_fulfill(promise, ptr::null_mut(), None), 1);
            assert_eq!((*first).load(Ordering::SeqCst), 1);
            assert_eq!((*second).load(Ordering::SeqCst), 1);
            assert_eq!(tyrus_promise_fulfill(promise, ptr::null_mut(), None), 0);
            assert_eq!((*first).load(Ordering::SeqCst), 1);
            assert_eq!((*second).load(Ordering::SeqCst), 1);
            tyrus_promise_free(promise);
            drop(Box::from_raw(first));
            drop(Box::from_raw(second));
        }
    }

    #[test]
    fn rejected_and_cancelled_states_propagate_without_aborting() {
        unsafe {
            let rejected = tyrus_promise_reject(TyrusString::literal("boom"));
            let rejected_target = tyrus_promise_pending();
            let cancelled = tyrus_promise_cancelled(TyrusString::literal("stop"));
            let cancelled_target = tyrus_promise_pending();
            assert_eq!(
                tyrus_promise_propagate_failure(rejected, rejected_target),
                1
            );
            assert_eq!(tyrus_promise_state(rejected_target), TYRUS_PROMISE_REJECTED);
            assert_eq!(
                tyrus_promise_propagate_failure(cancelled, cancelled_target),
                1
            );
            assert_eq!(
                tyrus_promise_state(cancelled_target),
                TYRUS_PROMISE_CANCELLED
            );
            tyrus_promise_free(rejected);
            tyrus_promise_free(rejected_target);
            tyrus_promise_free(cancelled);
            tyrus_promise_free(cancelled_target);
        }
    }

    #[test]
    fn aggregate_error_preserves_input_order_and_stable_message() {
        let promise = rejected_aggregate(vec!["first".to_string(), "second".to_string()]);
        unsafe {
            assert_eq!(tyrus_promise_state(promise), TYRUS_PROMISE_REJECTED);
            assert_eq!(
                tyrus_promise_error_message(promise).as_str(),
                "All promises were rejected"
            );
            assert_eq!(tyrus_promise_aggregate_error_count(promise), 2);
            assert_eq!(
                tyrus_promise_aggregate_error_at(promise, 0).as_str(),
                "first"
            );
            assert_eq!(
                tyrus_promise_aggregate_error_at(promise, 1).as_str(),
                "second"
            );
            assert!(tyrus_promise_aggregate_error_at(promise, 2).is_null());
            tyrus_promise_free(promise);
        }
    }
}
