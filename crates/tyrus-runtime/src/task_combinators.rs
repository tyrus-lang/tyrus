//! Task composition primitives for `tyrus:tasks`: `joinAll`, `race`, `timeout`.
//!
//! `joinAll<T>(handles: JoinHandle<T>[]): Promise<T[]>` needs no runtime code
//! of its own: `JoinHandle<T>` reuses `Promise<T>`'s exact representation
//! (see `crates/tyrus-codegen/src/expressions.rs`'s doc comment on
//! `emit_join_handle_instance_method`), so codegen dispatches it straight to
//! the existing `tyrus_promise_all_typed` — the same call `Promise.all`
//! itself emits.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::executor::schedule_runtime_callback;
use crate::promise::{tyrus_promise_take_payload, TyrusPromise};
use crate::promise_combinators::tyrus_promise_race;
use crate::{
    tyrus_promise_cancel_pending, tyrus_promise_fulfill, tyrus_promise_on_settle,
    tyrus_promise_pending, tyrus_promise_propagate_failure, tyrus_promise_reject_pending,
    tyrus_promise_retain, tyrus_promise_state, tyrus_tasks_sleep, TYRUS_PROMISE_FULFILLED,
};
use tyrus_string::TyrusString;

struct RaceCancelContext {
    losers: Vec<*mut TyrusPromise>,
}

unsafe impl Send for RaceCancelContext {}

// The combinator that settled `output` (`settle_input`, in
// `promise_combinators.rs`) does so while holding its own internal
// `CombinatorState::data` mutex, and `tyrus_promise_fulfill` calls every
// waiter registered on `output` — including this one — synchronously, from
// inside that same call. Cancelling a loser that is *also* one of this
// race's own inputs re-enters `settle_input` for that loser's index (the
// combinator registered its own wake on every input too) and deadlocks
// relocking the mutex the outer call still holds. `schedule_runtime_callback`
// defers the actual cancellation to its own executor-polled task, off that
// call stack entirely, so nothing here ever re-enters the combinator's lock.
unsafe extern "C" fn cancel_race_losers(context: *mut c_void) {
    schedule_runtime_callback(cancel_race_losers_deferred, context);
}

unsafe extern "C" fn cancel_race_losers_deferred(context: *mut c_void) {
    let context = Box::from_raw(context.cast::<RaceCancelContext>());
    for loser in context.losers {
        tyrus_promise_cancel_pending(loser, TyrusString::literal("lost the race"));
        crate::tyrus_promise_free(loser);
    }
}

/// `race<T>(handles: JoinHandle<T>[]): Promise<T>` — resolves or rejects with
/// whichever handle settles first, exactly like `Promise.race`, and then
/// cooperatively cancels every other handle through the same mechanism
/// `cancel`/`JoinHandle<T>.abort()` already use. Cancelling a handle that has
/// already settled (the winner, or one that finished between the race
/// settling and this cleanup running) is a harmless no-op — `cancel` only
/// ever transitions a still-pending Promise.
///
/// # Safety
///
/// `handles` must point to `len` valid `*mut TyrusPromise` handles (or be
/// null with `len == 0`).
#[no_mangle]
pub unsafe extern "C" fn tyrus_tasks_race(
    handles: *const *mut TyrusPromise,
    len: usize,
) -> *mut TyrusPromise {
    let output = tyrus_promise_race(handles, len);
    if len == 0 || handles.is_null() {
        return output;
    }
    let losers: Vec<*mut TyrusPromise> = std::slice::from_raw_parts(handles, len).to_vec();
    for loser in &losers {
        tyrus_promise_retain(*loser);
    }
    let context = Box::new(RaceCancelContext { losers });
    tyrus_promise_on_settle(
        output,
        Some(cancel_race_losers),
        Box::into_raw(context).cast(),
    );
    output
}

struct TimeoutState {
    output: *mut TyrusPromise,
    task: *mut TyrusPromise,
    timer: *mut TyrusPromise,
    decided: AtomicBool,
}

unsafe impl Send for TimeoutState {}
unsafe impl Sync for TimeoutState {}

unsafe fn transfer_or_propagate(source: *mut TyrusPromise, output: *mut TyrusPromise) {
    if tyrus_promise_state(source) == TYRUS_PROMISE_FULFILLED {
        let (value, drop_value) = tyrus_promise_take_payload(source);
        tyrus_promise_fulfill(output, value, drop_value);
    } else {
        tyrus_promise_propagate_failure(source, output);
    }
}

unsafe extern "C" fn task_settled_first(context: *mut c_void) {
    let state = Arc::from_raw(context.cast::<TimeoutState>());
    if state.decided.swap(true, Ordering::SeqCst) {
        return;
    }
    transfer_or_propagate(state.task, state.output);
    // The timer is not a cooperative task with a body to interrupt — it is a
    // plain `tokio::time::sleep`, harmless to let run to completion — but
    // cancelling it here still frees the caller from ever observing it settle.
    tyrus_promise_cancel_pending(state.timer, TyrusString::literal("task settled first"));
    crate::tyrus_promise_free(state.output);
    crate::tyrus_promise_free(state.task);
    crate::tyrus_promise_free(state.timer);
}

unsafe extern "C" fn timer_settled_first(context: *mut c_void) {
    let state = Arc::from_raw(context.cast::<TimeoutState>());
    if state.decided.swap(true, Ordering::SeqCst) {
        return;
    }
    tyrus_promise_reject_pending(
        state.output,
        TyrusString::literal("Timed out before the task completed"),
    );
    tyrus_promise_cancel_pending(state.task, TyrusString::literal("timed out"));
    crate::tyrus_promise_free(state.output);
    crate::tyrus_promise_free(state.task);
    crate::tyrus_promise_free(state.timer);
}

/// `timeout<T>(ms: u64, task: Promise<T>): Promise<T>` — resolves/rejects
/// with `task`'s own outcome if it settles within `ms` milliseconds,
/// otherwise rejects and cooperatively cancels `task` (through the same
/// mechanism `cancel` uses) once the timer elapses first.
///
/// # Safety
///
/// `task` must be a valid Promise handle.
#[no_mangle]
pub unsafe extern "C" fn tyrus_tasks_timeout(
    ms: u64,
    task: *mut TyrusPromise,
) -> *mut TyrusPromise {
    let output = tyrus_promise_pending();
    tyrus_promise_retain(output);
    tyrus_promise_retain(task);
    let timer = tyrus_tasks_sleep(ms);
    tyrus_promise_retain(timer);

    let state = Arc::new(TimeoutState {
        output,
        task,
        timer,
        decided: AtomicBool::new(false),
    });
    tyrus_promise_on_settle(
        task,
        Some(task_settled_first),
        Arc::into_raw(state.clone()) as *mut TimeoutState as *mut c_void,
    );
    tyrus_promise_on_settle(
        timer,
        Some(timer_settled_first),
        Arc::into_raw(state) as *mut TimeoutState as *mut c_void,
    );
    output
}
