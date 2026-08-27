//! `Semaphore`/`SemaphorePermit` for `tyrus:tasks`.
//!
//! Unlike `Mutex<T>`/`RwLock<T>`, a `Semaphore` protects no value of its
//! own — it only limits how many tasks may enter a region at once — so
//! there is no boxed payload and no `.value` accessor here. `tokio::sync::
//! Semaphore` already does the counting and the fair queueing; this module
//! only wraps it in the FFI-friendly retain/free/acquire/release shape the
//! rest of `tyrus:tasks` uses.
//!
//! `SemaphorePermit` is simpler than `MutexGuard<T>`/`RwReadGuard<T>`/
//! `RwWriteGuard<T>`: a `tokio::sync::OwnedSemaphorePermit` already carries
//! its own `Arc<Semaphore>` internally, so the permit does not need to
//! separately retain a reference to keep the semaphore alive — releasing
//! the permit (dropping it) both returns its unit of concurrency to the
//! semaphore and releases that internal reference on its own.

use std::ffi::c_void;
use std::mem::ManuallyDrop;
use std::sync::Arc;

use tokio::sync::Semaphore as AsyncSemaphore;

use crate::TyrusPromise;
use crate::executor::executor;
use crate::promise::{tyrus_promise_fulfill, tyrus_promise_pending, tyrus_promise_retain};

/// The `Semaphore` runtime handle: a plain `Arc<tokio::sync::Semaphore>`.
/// Reference-counted like `Mutex<T>`/`RwLock<T>`'s own handles, for the same
/// reason: a `Semaphore` moved into a `spawn` task needs its own independent
/// reference, distinct from a binding still held by the caller.
pub type TyrusSemaphore = AsyncSemaphore;

/// The `SemaphorePermit` runtime handle.
pub struct TyrusSemaphorePermit {
    _permit: tokio::sync::OwnedSemaphorePermit,
}

/// Create a `Semaphore` — `Semaphore(permits)`.
#[no_mangle]
pub extern "C" fn tyrus_semaphore_new(permits: usize) -> *const TyrusSemaphore {
    Arc::into_raw(Arc::new(AsyncSemaphore::new(permits)))
}

/// # Safety
///
/// `semaphore` must be a valid handle returned by `tyrus_semaphore_new`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_semaphore_retain(
    semaphore: *const TyrusSemaphore,
) -> *const TyrusSemaphore {
    Arc::increment_strong_count(semaphore);
    semaphore
}

/// # Safety
///
/// `semaphore` must be a valid handle returned by `tyrus_semaphore_new`, or null.
#[no_mangle]
pub unsafe extern "C" fn tyrus_semaphore_free(semaphore: *const TyrusSemaphore) {
    if !semaphore.is_null() {
        drop(Arc::from_raw(semaphore));
    }
}

/// `Semaphore.acquire(): Promise<SemaphorePermit>` — waits for a permit,
/// then resolves with a boxed pointer to the acquired permit, the same
/// shape `Mutex<T>.lock()` uses.
///
/// # Safety
///
/// `semaphore` must be a valid handle returned by `tyrus_semaphore_new`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_semaphore_acquire(
    semaphore: *const TyrusSemaphore,
) -> *mut TyrusPromise {
    let semaphore_arc = Arc::from_raw(semaphore);
    let semaphore_arc = ManuallyDrop::new(semaphore_arc);
    let semaphore_clone: Arc<TyrusSemaphore> = Arc::clone(&semaphore_arc);
    let promise = tyrus_promise_pending();
    tyrus_promise_retain(promise);
    let promise_address = promise as usize;
    executor().spawn(async move {
        // `Semaphore::acquire_owned` only errs if the semaphore was closed —
        // `tyrus:tasks` never closes one, so this cannot fail in practice.
        let permit = semaphore_clone
            .acquire_owned()
            .await
            .expect("tyrus:tasks never closes a Semaphore");
        let guard = Box::new(TyrusSemaphorePermit { _permit: permit });
        let guard_ptr: *mut TyrusSemaphorePermit = Box::into_raw(guard);
        let boxed = libc::malloc(std::mem::size_of::<*mut TyrusSemaphorePermit>())
            as *mut *mut TyrusSemaphorePermit;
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

/// `Semaphore.tryAcquire(): SemaphorePermit?` — never waits: the acquired
/// permit's pointer directly, or null if no permit is currently available.
///
/// # Safety
///
/// `semaphore` must be a valid handle returned by `tyrus_semaphore_new`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_semaphore_try_acquire(
    semaphore: *const TyrusSemaphore,
) -> *mut c_void {
    let semaphore_arc = Arc::from_raw(semaphore);
    let semaphore_arc = ManuallyDrop::new(semaphore_arc);
    let semaphore_clone: Arc<TyrusSemaphore> = Arc::clone(&semaphore_arc);
    let Ok(permit) = semaphore_clone.try_acquire_owned() else {
        return std::ptr::null_mut();
    };
    let guard = Box::new(TyrusSemaphorePermit { _permit: permit });
    Box::into_raw(guard).cast()
}

/// Releases the permit back to its `Semaphore`.
///
/// # Safety
///
/// `permit` must be a valid handle returned by `tyrus_semaphore_acquire`/`tyrus_semaphore_try_acquire`, or null.
#[no_mangle]
pub unsafe extern "C" fn tyrus_semaphore_permit_release(permit: *mut TyrusSemaphorePermit) {
    if permit.is_null() {
        return;
    }
    drop(Box::from_raw(permit));
}
