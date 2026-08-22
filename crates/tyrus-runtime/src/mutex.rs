//! `Mutex<T>`/`MutexGuard<T>` for `tyrus:tasks`.
//!
//! A `Mutex<T>` boxes its protected value the exact same way a channel
//! payload or a resolved `Promise<T>` payload is (see `channel.rs`), so it is
//! restricted to the same subset: `string`, arrays of `Copy` elements, and
//! `Copy` scalars.
//!
//! `MutexGuard<T>` is a native opaque handle, not a nested value inside
//! `Mutex<T>` itself: `lock()`/`tryLock()` hand out direct in-place access to
//! the *same* boxed storage the `Mutex<T>` owns, for as long as the guard
//! holds the lock. `guard.value` (codegen, `crates/tyrus-codegen/src/
//! expressions.rs`) reads/writes that storage directly through a pointer
//! this module exposes — there is no copy in either direction.

use std::ffi::c_void;
use std::sync::Arc;

use tokio::sync::{Mutex as AsyncMutex, OwnedMutexGuard};

use crate::abi::TyrusPromiseDrop;
use crate::executor::executor;
use crate::promise::{tyrus_promise_fulfill, tyrus_promise_pending, tyrus_promise_retain};
use crate::TyrusPromise;

/// The `Mutex<T>` runtime handle. Reference-counted like `Sender<T>`/
/// `Receiver<T>`'s own handles, so codegen can retain/free it the same way —
/// a `Mutex<T>` moved into a `spawn` task needs its own independent
/// reference, distinct from a binding still held by the caller.
pub struct TyrusMutex {
    lock: Arc<AsyncMutex<()>>,
    storage: *mut c_void,
    drop_value: TyrusPromiseDrop,
}

// SAFETY: `storage` is only ever read or written while the associated
// `lock` is held by whichever `TyrusMutexGuard` currently exists — the same
// mutual exclusion a real `std`/`tokio` `Mutex<T>` would provide, just
// enforced across the FFI boundary instead of by the type system.
unsafe impl Send for TyrusMutex {}
unsafe impl Sync for TyrusMutex {}

impl Drop for TyrusMutex {
    fn drop(&mut self) {
        if !self.storage.is_null() {
            if let Some(drop_value) = self.drop_value {
                unsafe { drop_value(self.storage) };
            }
        }
    }
}

/// The `MutexGuard<T>` runtime handle: an acquired lock, plus the `Mutex<T>`
/// it belongs to (retained for as long as the guard exists, so the storage
/// it points into cannot be freed out from under it).
pub struct TyrusMutexGuard {
    mutex: *const TyrusMutex,
    _permit: OwnedMutexGuard<()>,
}

/// Create a `Mutex<T>` — `Mutex<T>(value)`. Takes ownership of `value`
/// exactly like a channel `send`/a resolved `Promise<T>` payload: `value`
/// must already be a heap-allocated box matching `T`'s layout, and
/// `drop_value` is the matching drop function codegen picked for `T`.
///
/// # Safety
///
/// `value` must be a pointer this process heap-allocated (or null with a
/// no-op drop) and `drop_value` its matching drop function.
#[no_mangle]
pub unsafe extern "C" fn tyrus_mutex_new(
    value: *mut c_void,
    drop_value: TyrusPromiseDrop,
) -> *const TyrusMutex {
    let mutex = Arc::new(TyrusMutex {
        lock: Arc::new(AsyncMutex::new(())),
        storage: value,
        drop_value,
    });
    Arc::into_raw(mutex)
}

/// # Safety
///
/// `mutex` must be a valid handle returned by `tyrus_mutex_new`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_mutex_retain(mutex: *const TyrusMutex) -> *const TyrusMutex {
    Arc::increment_strong_count(mutex);
    mutex
}

/// # Safety
///
/// `mutex` must be a valid handle returned by `tyrus_mutex_new`, or null.
#[no_mangle]
pub unsafe extern "C" fn tyrus_mutex_free(mutex: *const TyrusMutex) {
    if !mutex.is_null() {
        drop(Arc::from_raw(mutex));
    }
}

/// `Mutex<T>.lock(): Promise<MutexGuard<T>>` — waits for the lock, then
/// resolves with a boxed pointer to the acquired guard. The box holds only
/// that one pointer (`tyrus_drop_async_box` frees just the box if the
/// `Promise` is dropped without being awaited — the guard itself is not a
/// pending `tyrus:tasks` allocation to reap: an unawaited `Promise<T>` is
/// already rejected everywhere else in the language, so this path is not
/// reachable without also holding the lock forever, which callers of `lock`
/// already have to avoid on their own).
///
/// # Safety
///
/// `mutex` must be a valid handle returned by `tyrus_mutex_new`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_mutex_lock(mutex: *const TyrusMutex) -> *mut TyrusPromise {
    let mutex_arc = Arc::from_raw(mutex);
    let mutex_arc = std::mem::ManuallyDrop::new(mutex_arc);
    let mutex_clone: Arc<TyrusMutex> = Arc::clone(&mutex_arc);
    let promise = tyrus_promise_pending();
    tyrus_promise_retain(promise);
    let promise_address = promise as usize;
    let lock = Arc::clone(&mutex_clone.lock);
    executor().spawn(async move {
        let permit = lock.lock_owned().await;
        let guard = Box::new(TyrusMutexGuard {
            mutex: Arc::into_raw(mutex_clone),
            _permit: permit,
        });
        let guard_ptr: *mut TyrusMutexGuard = Box::into_raw(guard);
        let boxed =
            libc::malloc(std::mem::size_of::<*mut TyrusMutexGuard>()) as *mut *mut TyrusMutexGuard;
        std::ptr::write(boxed, guard_ptr);
        let promise = promise_address as *mut TyrusPromise;
        tyrus_promise_fulfill(
            promise,
            boxed.cast(),
            Some(crate::async_payload::tyrus_drop_async_box),
        );
        crate::promise::tyrus_promise_free(promise);
    });
    promise
}

/// `Mutex<T>.tryLock(): MutexGuard<T>?` — never waits: the acquired guard's
/// pointer directly (an `Optional<T>` is always a pointer, and a guard's own
/// representation already is one, so there is no separate box to allocate),
/// or null if the lock is currently held elsewhere.
///
/// # Safety
///
/// `mutex` must be a valid handle returned by `tyrus_mutex_new`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_mutex_try_lock(mutex: *const TyrusMutex) -> *mut c_void {
    let mutex_ref = &*mutex;
    let Ok(permit) = Arc::clone(&mutex_ref.lock).try_lock_owned() else {
        return std::ptr::null_mut();
    };
    tyrus_mutex_retain(mutex);
    let guard = Box::new(TyrusMutexGuard {
        mutex,
        _permit: permit,
    });
    Box::into_raw(guard).cast()
}

/// The pointer `guard.value` reads/writes through, in place.
///
/// # Safety
///
/// `guard` must be a valid handle returned by `tyrus_mutex_lock`/`tyrus_mutex_try_lock`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_mutex_guard_storage(guard: *const TyrusMutexGuard) -> *mut c_void {
    (*(*guard).mutex).storage
}

/// Releases the lock and this guard's own reference to its `Mutex<T>`.
///
/// # Safety
///
/// `guard` must be a valid handle returned by `tyrus_mutex_lock`/`tyrus_mutex_try_lock`, or null.
#[no_mangle]
pub unsafe extern "C" fn tyrus_mutex_guard_unlock(guard: *mut TyrusMutexGuard) {
    if guard.is_null() {
        return;
    }
    let guard = Box::from_raw(guard);
    tyrus_mutex_free(guard.mutex);
}
