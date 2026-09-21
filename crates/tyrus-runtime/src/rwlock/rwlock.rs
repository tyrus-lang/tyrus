//! `RwLock<T>`/`RwReadGuard<T>`/`RwWriteGuard<T>` for `tyrus:task`.
//!
//! Mirrors `mutex.rs` exactly, except the inner lock is a
//! `tokio::sync::RwLock<()>` instead of a `tokio::sync::Mutex<()>`, so
//! multiple readers may hold the lock at once while a writer needs exclusive
//! access. `RwLock<T>` boxes its protected value the same way `Mutex<T>`
//! does, restricted to the same payload subset.
//!
//! `RwReadGuard<T>`/`RwWriteGuard<T>` are native opaque handles, not nested
//! values inside `RwLock<T>` itself: `read()`/`write()`/`tryRead()`/
//! `tryWrite()` hand out direct in-place access to the *same* boxed storage
//! the `RwLock<T>` owns, for as long as the guard holds its half of the
//! lock. `guard.value` (codegen, `crates/tyrus-codegen/src/expressions/expressions.rs`)
//! reads (and, for `RwWriteGuard<T>` only, writes) that storage directly
//! through a pointer this module exposes, there is no copy in either
//! direction.

use std::ffi::c_void;
use std::sync::Arc;

use tokio::sync::{OwnedRwLockReadGuard, OwnedRwLockWriteGuard, RwLock as AsyncRwLock};

use crate::abi::TyrusPromiseDrop;
use crate::executor::executor;
use crate::promise::{tyrus_promise_fulfill, tyrus_promise_pending, tyrus_promise_retain};
use crate::TyrusPromise;

/// The `RwLock<T>` runtime handle. Reference-counted like `Mutex<T>`'s own
/// handle, for the same reason: an `RwLock<T>` moved into a `spawn` task
/// needs its own independent reference, distinct from a binding still held
/// by the caller.
pub struct TyrusRwLock {
    lock: Arc<AsyncRwLock<()>>,
    storage: *mut c_void,
    drop_value: TyrusPromiseDrop,
}

// SAFETY: `storage` is only ever read while a `TyrusRwLockReadGuard` exists,
// or read/written while a `TyrusRwLockWriteGuard` exists, the same
// shared-or-exclusive access a real `std`/`tokio` `RwLock<T>` would provide,
// just enforced across the FFI boundary instead of by the type system.
unsafe impl Send for TyrusRwLock {}
unsafe impl Sync for TyrusRwLock {}

impl Drop for TyrusRwLock {
    fn drop(&mut self) {
        if !self.storage.is_null() {
            if let Some(drop_value) = self.drop_value {
                unsafe { drop_value(self.storage) };
            }
        }
    }
}

/// The `RwReadGuard<T>` runtime handle: an acquired read permit, plus the
/// `RwLock<T>` it belongs to (retained for as long as the guard exists, so
/// the storage it points into cannot be freed out from under it).
pub struct TyrusRwLockReadGuard {
    rwlock: *const TyrusRwLock,
    _permit: OwnedRwLockReadGuard<()>,
}

/// The `RwWriteGuard<T>` runtime handle: an acquired write permit, plus the
/// `RwLock<T>` it belongs to, same rationale as the read guard above.
pub struct TyrusRwLockWriteGuard {
    rwlock: *const TyrusRwLock,
    _permit: OwnedRwLockWriteGuard<()>,
}

/// Create an `RwLock<T>`, `RwLock<T>(value)`. Takes ownership of `value`
/// exactly like `Mutex<T>(value)` does.
///
/// # Safety
///
/// `value` must be a pointer this process heap-allocated (or null with a
/// no-op drop) and `drop_value` its matching drop function.
#[no_mangle]
pub unsafe extern "C" fn tyrus_rwlock_new(
    value: *mut c_void,
    drop_value: TyrusPromiseDrop,
) -> *const TyrusRwLock {
    let rwlock = Arc::new(TyrusRwLock {
        lock: Arc::new(AsyncRwLock::new(())),
        storage: value,
        drop_value,
    });
    Arc::into_raw(rwlock)
}

/// # Safety
///
/// `rwlock` must be a valid handle returned by `tyrus_rwlock_new`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_rwlock_retain(rwlock: *const TyrusRwLock) -> *const TyrusRwLock {
    Arc::increment_strong_count(rwlock);
    rwlock
}

/// # Safety
///
/// `rwlock` must be a valid handle returned by `tyrus_rwlock_new`, or null.
#[no_mangle]
pub unsafe extern "C" fn tyrus_rwlock_free(rwlock: *const TyrusRwLock) {
    if !rwlock.is_null() {
        drop(Arc::from_raw(rwlock));
    }
}

/// `RwLock<T>.read(): Promise<RwReadGuard<T>>`, waits for read access, then
/// resolves with a boxed pointer to the acquired guard, the same shape
/// `Mutex<T>.lock()` uses.
///
/// # Safety
///
/// `rwlock` must be a valid handle returned by `tyrus_rwlock_new`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_rwlock_read(rwlock: *const TyrusRwLock) -> *mut TyrusPromise {
    let rwlock_arc = Arc::from_raw(rwlock);
    let rwlock_arc = std::mem::ManuallyDrop::new(rwlock_arc);
    let rwlock_clone: Arc<TyrusRwLock> = Arc::clone(&rwlock_arc);
    let promise = tyrus_promise_pending();
    tyrus_promise_retain(promise);
    let promise_address = promise as usize;
    let lock = Arc::clone(&rwlock_clone.lock);
    executor().spawn(async move {
        let permit = lock.read_owned().await;
        let guard = Box::new(TyrusRwLockReadGuard {
            rwlock: Arc::into_raw(rwlock_clone),
            _permit: permit,
        });
        let guard_ptr: *mut TyrusRwLockReadGuard = Box::into_raw(guard);
        let boxed = libc::malloc(std::mem::size_of::<*mut TyrusRwLockReadGuard>())
            as *mut *mut TyrusRwLockReadGuard;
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

/// `RwLock<T>.write(): Promise<RwWriteGuard<T>>`, waits for exclusive write
/// access, then resolves with a boxed pointer to the acquired guard.
///
/// # Safety
///
/// `rwlock` must be a valid handle returned by `tyrus_rwlock_new`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_rwlock_write(rwlock: *const TyrusRwLock) -> *mut TyrusPromise {
    let rwlock_arc = Arc::from_raw(rwlock);
    let rwlock_arc = std::mem::ManuallyDrop::new(rwlock_arc);
    let rwlock_clone: Arc<TyrusRwLock> = Arc::clone(&rwlock_arc);
    let promise = tyrus_promise_pending();
    tyrus_promise_retain(promise);
    let promise_address = promise as usize;
    let lock = Arc::clone(&rwlock_clone.lock);
    executor().spawn(async move {
        let permit = lock.write_owned().await;
        let guard = Box::new(TyrusRwLockWriteGuard {
            rwlock: Arc::into_raw(rwlock_clone),
            _permit: permit,
        });
        let guard_ptr: *mut TyrusRwLockWriteGuard = Box::into_raw(guard);
        let boxed = libc::malloc(std::mem::size_of::<*mut TyrusRwLockWriteGuard>())
            as *mut *mut TyrusRwLockWriteGuard;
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

/// `RwLock<T>.tryRead(): RwReadGuard<T>?`, never waits: the acquired
/// guard's pointer directly, or null if a writer currently holds the lock.
///
/// # Safety
///
/// `rwlock` must be a valid handle returned by `tyrus_rwlock_new`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_rwlock_try_read(rwlock: *const TyrusRwLock) -> *mut c_void {
    let rwlock_ref = &*rwlock;
    let Ok(permit) = Arc::clone(&rwlock_ref.lock).try_read_owned() else {
        return std::ptr::null_mut();
    };
    tyrus_rwlock_retain(rwlock);
    let guard = Box::new(TyrusRwLockReadGuard {
        rwlock,
        _permit: permit,
    });
    Box::into_raw(guard).cast()
}

/// `RwLock<T>.tryWrite(): RwWriteGuard<T>?`, never waits: the acquired
/// guard's pointer directly, or null if the lock is currently held (by a
/// reader or a writer) elsewhere.
///
/// The pointer is the guard itself, not a box holding it, so it is not yet a
/// `T?` in the generated code's representation, the caller wraps it (see
/// `emit_optional_pointer_box`). Treating it as an optional directly read the
/// guard's first field, which is the lock handle, and unlocked that instead.
///
/// # Safety
///
/// `rwlock` must be a valid handle returned by `tyrus_rwlock_new`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_rwlock_try_write(rwlock: *const TyrusRwLock) -> *mut c_void {
    let rwlock_ref = &*rwlock;
    let Ok(permit) = Arc::clone(&rwlock_ref.lock).try_write_owned() else {
        return std::ptr::null_mut();
    };
    tyrus_rwlock_retain(rwlock);
    let guard = Box::new(TyrusRwLockWriteGuard {
        rwlock,
        _permit: permit,
    });
    Box::into_raw(guard).cast()
}

/// The pointer `guard.value` reads through, in place.
///
/// # Safety
///
/// `guard` must be a valid handle returned by `tyrus_rwlock_read`/`tyrus_rwlock_try_read`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_rwlock_read_guard_storage(
    guard: *const TyrusRwLockReadGuard,
) -> *mut c_void {
    (*(*guard).rwlock).storage
}

/// The pointer `guard.value` reads/writes through, in place.
///
/// # Safety
///
/// `guard` must be a valid handle returned by `tyrus_rwlock_write`/`tyrus_rwlock_try_write`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_rwlock_write_guard_storage(
    guard: *const TyrusRwLockWriteGuard,
) -> *mut c_void {
    (*(*guard).rwlock).storage
}

/// Releases the read permit and this guard's own reference to its
/// `RwLock<T>`.
///
/// # Safety
///
/// `guard` must be a valid handle returned by `tyrus_rwlock_read`/`tyrus_rwlock_try_read`, or null.
#[no_mangle]
pub unsafe extern "C" fn tyrus_rwlock_read_guard_unlock(guard: *mut TyrusRwLockReadGuard) {
    if guard.is_null() {
        return;
    }
    let guard = Box::from_raw(guard);
    tyrus_rwlock_free(guard.rwlock);
}

/// Releases the write permit and this guard's own reference to its
/// `RwLock<T>`.
///
/// # Safety
///
/// `guard` must be a valid handle returned by `tyrus_rwlock_write`/`tyrus_rwlock_try_write`, or null.
#[no_mangle]
pub unsafe extern "C" fn tyrus_rwlock_write_guard_unlock(guard: *mut TyrusRwLockWriteGuard) {
    if guard.is_null() {
        return;
    }
    let guard = Box::from_raw(guard);
    tyrus_rwlock_free(guard.rwlock);
}
