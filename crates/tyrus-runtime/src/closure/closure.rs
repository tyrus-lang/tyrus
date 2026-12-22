use std::os::raw::c_void;
use std::sync::atomic::{AtomicI64, Ordering, fence};

type DropFn = unsafe extern "C" fn(*mut c_void);

unsafe extern "C" {
    fn free(ptr: *mut c_void);
}

/// The counter every closure environment starts with. It is atomic because the
/// handlers of a server run on several threads and may share one closure.
unsafe fn counter<'a>(environment: *mut c_void) -> &'a AtomicI64 {
    unsafe { &*environment.cast::<AtomicI64>() }
}

/// One more owner shares this environment. A null environment belongs to a
/// function without captures, which has nothing to count.
///
/// # Safety
/// `environment` must be null or an environment with the header the compiler
/// writes, still held by the caller.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tyrus_closure_retain(environment: *mut c_void) {
    if !environment.is_null() {
        unsafe { counter(environment) }.fetch_add(1, Ordering::Relaxed);
    }
}

/// One fewer owner shares this environment; the last one out tears it down.
///
/// The destructor at offset 8 frees the captures and then the block itself. A
/// null destructor means the environment has no owned captures, so the block is
/// freed directly. Releasing below zero cannot happen unless a retain was
/// missed at a copy site, that would be a use-after-free, which is why every
/// copy the compiler emits must be paired with exactly one release.
///
/// # Safety
/// `environment` must be null or an environment with the header the compiler
/// writes, and the caller gives up the reference it held.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tyrus_closure_release(environment: *mut c_void) {
    if environment.is_null() || unsafe { counter(environment) }.fetch_sub(1, Ordering::Release) > 1
    {
        return;
    }
    fence(Ordering::Acquire);
    unsafe {
        let drop_slot = (environment as *mut u8).add(8) as *mut Option<DropFn>;
        match *drop_slot {
            Some(drop_fn) => drop_fn(environment),
            None => free(environment),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    static DROPS: AtomicUsize = AtomicUsize::new(0);

    #[repr(C)]
    struct Environment {
        count: i64,
        drop: Option<DropFn>,
    }

    unsafe extern "C" fn count_drop(_: *mut c_void) {
        DROPS.fetch_add(1, Ordering::SeqCst);
    }

    #[test]
    fn the_last_owner_runs_the_destructor_whatever_thread_it_is_on() {
        let mut environment = Environment {
            count: 1,
            drop: Some(count_drop),
        };
        let address = std::ptr::from_mut(&mut environment) as usize;
        std::thread::scope(|scope| {
            for _ in 0..4 {
                unsafe { tyrus_closure_retain(address as *mut c_void) };
                scope.spawn(move || {
                    for _ in 0..1000 {
                        unsafe {
                            tyrus_closure_retain(address as *mut c_void);
                            tyrus_closure_release(address as *mut c_void);
                        }
                    }
                    unsafe { tyrus_closure_release(address as *mut c_void) };
                });
            }
        });
        assert_eq!(DROPS.load(Ordering::SeqCst), 0);
        unsafe { tyrus_closure_release(address as *mut c_void) };
        assert_eq!(DROPS.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_function_without_captures_has_nothing_to_count() {
        unsafe {
            tyrus_closure_retain(std::ptr::null_mut());
            tyrus_closure_release(std::ptr::null_mut());
        }
    }
}

#[cfg(kani)]
mod verification {
    use super::*;

    static DROPS: AtomicI64 = AtomicI64::new(0);

    #[repr(C)]
    struct Environment {
        count: i64,
        drop: Option<DropFn>,
    }

    unsafe extern "C" fn count_drop(_: *mut c_void) {
        DROPS.fetch_add(1, Ordering::Relaxed);
    }

    /// Whatever the order in which owners come and go, the destructor runs once,
    /// and only when no owner is left.
    #[kani::proof]
    #[kani::unwind(6)]
    fn the_destructor_runs_once_when_no_owner_is_left() {
        let mut environment = Environment {
            count: 1,
            drop: Some(count_drop),
        };
        let pointer = std::ptr::from_mut(&mut environment).cast::<c_void>();
        let mut owners: i64 = 1;
        for _ in 0..5 {
            if owners == 0 {
                break;
            }
            if kani::any() {
                unsafe { tyrus_closure_retain(pointer) };
                owners += 1;
            } else {
                unsafe { tyrus_closure_release(pointer) };
                owners -= 1;
            }
            assert!(DROPS.load(Ordering::Relaxed) == i64::from(owners == 0));
        }
    }
}
