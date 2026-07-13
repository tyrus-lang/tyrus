//! Scheduled Promise continuation primitives used by `then`, `catch`, and `finally`.

use crate::executor::schedule_runtime_callback;
use crate::promise::{
    promise_error_string, rsts_promise_take_payload, rsts_promise_value_ptr, RstsPromise,
};
use crate::{
    rsts_promise_free, rsts_promise_on_settle, rsts_promise_pending,
    rsts_promise_propagate_failure, rsts_promise_reject_pending, rsts_promise_retain,
    rsts_promise_state, RSTS_PROMISE_FULFILLED,
};
use std::ffi::{c_char, c_void, CString};
use std::sync::Arc;

pub type RstsThenCallback =
    Option<unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut RstsPromise>;
pub type RstsCatchCallback =
    Option<unsafe extern "C" fn(*const c_char, *mut c_void) -> *mut RstsPromise>;
pub type RstsFinallyCallback = Option<unsafe extern "C" fn(*mut c_void) -> *mut RstsPromise>;
pub type RstsDropContext = Option<unsafe extern "C" fn(*mut c_void)>;

enum ChainCallback {
    Then(RstsThenCallback),
    Catch(RstsCatchCallback),
    Finally(RstsFinallyCallback),
}

struct ChainState {
    source: *mut RstsPromise,
    output: *mut RstsPromise,
    callback: ChainCallback,
    context: *mut c_void,
    drop_context: RstsDropContext,
}

unsafe impl Send for ChainState {}
unsafe impl Sync for ChainState {}

impl Drop for ChainState {
    fn drop(&mut self) {
        unsafe {
            if let Some(drop_context) = self.drop_context {
                drop_context(self.context);
            }
            rsts_promise_free(self.source);
            rsts_promise_free(self.output);
        }
    }
}

struct AdoptContext {
    chain: Arc<ChainState>,
    returned: *mut RstsPromise,
    preserve_source: bool,
}

unsafe extern "C" fn adopt_wake(context: *mut c_void) {
    let context = Box::from_raw(context.cast::<AdoptContext>());
    let state = rsts_promise_state(context.returned);
    if state == RSTS_PROMISE_FULFILLED {
        if context.preserve_source {
            transfer_or_propagate(context.chain.source, context.chain.output);
        } else {
            transfer_or_propagate(context.returned, context.chain.output);
        }
    } else {
        rsts_promise_propagate_failure(context.returned, context.chain.output);
    }
    rsts_promise_free(context.returned);
}

unsafe fn adopt(chain: Arc<ChainState>, returned: *mut RstsPromise, preserve_source: bool) {
    if returned.is_null() {
        rsts_promise_reject_pending(
            chain.output,
            c"Promise callback returned an invalid Promise".as_ptr(),
        );
        return;
    }
    let context = Box::new(AdoptContext {
        chain,
        returned,
        preserve_source,
    });
    rsts_promise_on_settle(returned, Some(adopt_wake), Box::into_raw(context).cast());
}

unsafe fn transfer_or_propagate(source: *mut RstsPromise, output: *mut RstsPromise) {
    if rsts_promise_state(source) == RSTS_PROMISE_FULFILLED {
        let (value, drop_value) = rsts_promise_take_payload(source);
        crate::rsts_promise_fulfill(output, value, drop_value);
    } else {
        rsts_promise_propagate_failure(source, output);
    }
}

unsafe extern "C" fn run_chain(context: *mut c_void) {
    let chain = Arc::from_raw(context.cast::<ChainState>());
    let source_state = rsts_promise_state(chain.source);
    match &chain.callback {
        ChainCallback::Then(callback) if source_state == RSTS_PROMISE_FULFILLED => {
            let Some(callback) = callback else {
                transfer_or_propagate(chain.source, chain.output);
                return;
            };
            let value = rsts_promise_value_ptr(chain.source);
            adopt(chain.clone(), callback(value, chain.context), false);
        }
        ChainCallback::Catch(callback) if source_state != RSTS_PROMISE_FULFILLED => {
            let Some(callback) = callback else {
                transfer_or_propagate(chain.source, chain.output);
                return;
            };
            let message = CString::new(promise_error_string(chain.source))
                .unwrap_or_else(|_| CString::new("Promise rejected").unwrap());
            adopt(
                chain.clone(),
                callback(message.as_ptr(), chain.context),
                false,
            );
        }
        ChainCallback::Finally(callback) => {
            let Some(callback) = callback else {
                transfer_or_propagate(chain.source, chain.output);
                return;
            };
            adopt(chain.clone(), callback(chain.context), true);
        }
        _ => transfer_or_propagate(chain.source, chain.output),
    }
}

unsafe extern "C" fn source_wake(context: *mut c_void) {
    schedule_runtime_callback(run_chain, context);
}

unsafe fn chain(
    source: *mut RstsPromise,
    callback: ChainCallback,
    context: *mut c_void,
    drop_context: RstsDropContext,
) -> *mut RstsPromise {
    let output = rsts_promise_pending();
    rsts_promise_retain(source);
    rsts_promise_retain(output);
    let state = Arc::new(ChainState {
        source,
        output,
        callback,
        context,
        drop_context,
    });
    rsts_promise_on_settle(
        source,
        Some(source_wake),
        Arc::into_raw(state).cast_mut().cast(),
    );
    output
}

#[no_mangle]
pub unsafe extern "C" fn rsts_promise_then(
    source: *mut RstsPromise,
    callback: RstsThenCallback,
    context: *mut c_void,
    drop_context: RstsDropContext,
) -> *mut RstsPromise {
    chain(source, ChainCallback::Then(callback), context, drop_context)
}

#[no_mangle]
pub unsafe extern "C" fn rsts_promise_catch(
    source: *mut RstsPromise,
    callback: RstsCatchCallback,
    context: *mut c_void,
    drop_context: RstsDropContext,
) -> *mut RstsPromise {
    chain(
        source,
        ChainCallback::Catch(callback),
        context,
        drop_context,
    )
}

#[no_mangle]
pub unsafe extern "C" fn rsts_promise_finally(
    source: *mut RstsPromise,
    callback: RstsFinallyCallback,
    context: *mut c_void,
    drop_context: RstsDropContext,
) -> *mut RstsPromise {
    chain(
        source,
        ChainCallback::Finally(callback),
        context,
        drop_context,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        rsts_async_block_on, rsts_promise_free, rsts_promise_reject, rsts_promise_resolve,
        rsts_promise_resolve_void, rsts_promise_take_value,
    };
    use std::ffi::CStr;
    use std::sync::atomic::{AtomicUsize, Ordering};

    unsafe extern "C" fn drop_i32(value: *mut c_void) {
        drop(Box::from_raw(value.cast::<i32>()));
    }

    unsafe extern "C" fn double_value(
        value: *mut c_void,
        context: *mut c_void,
    ) -> *mut RstsPromise {
        let calls = &*context.cast::<AtomicUsize>();
        calls.fetch_add(1, Ordering::SeqCst);
        let value = *value.cast::<i32>();
        rsts_promise_resolve(Box::into_raw(Box::new(value * 2)).cast(), Some(drop_i32))
    }

    unsafe extern "C" fn recover(message: *const c_char, context: *mut c_void) -> *mut RstsPromise {
        assert_eq!(CStr::from_ptr(message).to_str().unwrap(), "boom");
        let calls = &*context.cast::<AtomicUsize>();
        calls.fetch_add(1, Ordering::SeqCst);
        rsts_promise_resolve(Box::into_raw(Box::new(7_i32)).cast(), Some(drop_i32))
    }

    unsafe extern "C" fn finalize(context: *mut c_void) -> *mut RstsPromise {
        let calls = &*context.cast::<AtomicUsize>();
        calls.fetch_add(1, Ordering::SeqCst);
        rsts_promise_resolve_void()
    }

    #[test]
    fn then_runs_on_the_executor_and_flattens_the_returned_promise() {
        let calls = AtomicUsize::new(0);
        unsafe {
            let source =
                rsts_promise_resolve(Box::into_raw(Box::new(21_i32)).cast(), Some(drop_i32));
            let output = rsts_promise_then(
                source,
                Some(double_value),
                (&calls as *const AtomicUsize).cast_mut().cast(),
                None,
            );
            assert_eq!(calls.load(Ordering::SeqCst), 0);
            assert_eq!(rsts_async_block_on(output), 0);
            assert_eq!(calls.load(Ordering::SeqCst), 1);
            let value = rsts_promise_take_value(output);
            assert_eq!(*value.cast::<i32>(), 42);
            drop(Box::from_raw(value.cast::<i32>()));
            rsts_promise_free(output);
            rsts_promise_free(source);
        }
    }

    #[test]
    fn catch_recovers_and_finally_preserves_the_original_result() {
        let recover_calls = AtomicUsize::new(0);
        let finally_calls = AtomicUsize::new(0);
        unsafe {
            let rejected = rsts_promise_reject(c"boom".as_ptr());
            let recovered = rsts_promise_catch(
                rejected,
                Some(recover),
                (&recover_calls as *const AtomicUsize).cast_mut().cast(),
                None,
            );
            let finalized = rsts_promise_finally(
                recovered,
                Some(finalize),
                (&finally_calls as *const AtomicUsize).cast_mut().cast(),
                None,
            );
            assert_eq!(rsts_async_block_on(finalized), 0);
            assert_eq!(recover_calls.load(Ordering::SeqCst), 1);
            assert_eq!(finally_calls.load(Ordering::SeqCst), 1);
            let value = rsts_promise_take_value(finalized);
            assert_eq!(*value.cast::<i32>(), 7);
            drop(Box::from_raw(value.cast::<i32>()));
            rsts_promise_free(finalized);
            rsts_promise_free(recovered);
            rsts_promise_free(rejected);
        }
    }
}
