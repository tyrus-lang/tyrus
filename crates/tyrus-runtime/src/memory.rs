//! Secure memory erasure primitives used by `tyrus:memory`.

use super::*;
use std::cell::Cell;
use std::ffi::CStr;
use tyrus_string::{TyrusString, ZeroizeError};

extern "C" {
    fn free(pointer: *mut c_void);
}

#[repr(C)]
pub struct MemoryErrorTaken {
    pub code: TyrusString,
    pub message: TyrusString,
}

thread_local! {
    static LAST_MEMORY_ERROR: Cell<Option<(&'static CStr, &'static CStr)>> = const { Cell::new(None) };
}

fn set_memory_error(code: &'static CStr, message: &'static CStr) {
    LAST_MEMORY_ERROR.with(|slot| slot.set(Some((code, message))));
}

/// Overwrite exactly `length` bytes through volatile stores, then prevent the
/// compiler from moving later memory operations before the erasure.
///
/// # Safety
///
/// `pointer` must be valid and writable for `length` bytes. The caller keeps
/// the allocation alive until this function returns.
unsafe fn volatile_zero_bytes(pointer: *mut u8, length: usize) {
    for index in 0..length {
        unsafe { std::ptr::write_volatile(pointer.add(index), 0) };
    }
    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
}

#[no_mangle]
pub extern "C" fn tyrus_memory_clear_error() {
    LAST_MEMORY_ERROR.with(|slot| slot.set(None));
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_memory_take_error(out: *mut MemoryErrorTaken) {
    LAST_MEMORY_ERROR.with(|slot| {
        if let Some((code, message)) = slot.take() {
            if let Some(out) = unsafe { out.as_mut() } {
                out.code =
                    TyrusString::literal(code.to_str().expect("a static error code is UTF-8"));
                out.message = TyrusString::literal(
                    message.to_str().expect("a static error message is UTF-8"),
                );
            }
        }
    });
}

/// Erases an exclusively owned dynamic string and releases it.
///
/// Returns zero on success. On failure it preserves the value and records a
/// `MemoryError` for the generated caller to throw.
#[no_mangle]
pub unsafe extern "C" fn tyrus_memory_zeroize_string(value: TyrusString) -> i32 {
    match unsafe { value.zeroize_and_release() } {
        Ok(()) => 0,
        Err((ZeroizeError::NotOwned, _preserved)) => {
            set_memory_error(
                c"ERR_MEMORY_NOT_OWNED",
                c"zeroize requires an exclusively owned dynamic string",
            );
            -1
        }
        Err((ZeroizeError::Shared, _preserved)) => {
            set_memory_error(
                c"ERR_MEMORY_SHARED_VALUE",
                c"zeroize cannot erase a string with shared references",
            );
            -1
        }
    }
}

/// Volatile-zeroes and releases a `u8[]` allocation, leaving its handle empty.
#[no_mangle]
pub unsafe extern "C" fn tyrus_memory_zeroize_u8_array(array: *mut TyrusArray) -> i32 {
    let Some(array) = (unsafe { array.as_mut() }) else {
        set_memory_error(
            c"ERR_MEMORY_INVALID_VALUE",
            c"zeroize received an invalid array",
        );
        return -1;
    };
    if array.length > array.capacity || (array.length > 0 && array.data.is_null()) {
        set_memory_error(
            c"ERR_MEMORY_INVALID_VALUE",
            c"zeroize received an invalid array",
        );
        return -1;
    }
    unsafe { volatile_zero_bytes(array.data, array.length) };
    if !array.data.is_null() {
        unsafe { free(array.data.cast()) };
    }
    array.data = std::ptr::null_mut();
    array.length = 0;
    array.capacity = 0;
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    extern "C" {
        fn malloc(size: usize) -> *mut c_void;
    }

    #[test]
    fn zeroize_u8_array_clears_the_handle_after_releasing_it() {
        let allocation = unsafe { malloc(3) }.cast::<u8>();
        assert!(!allocation.is_null());
        unsafe { allocation.copy_from_nonoverlapping([1, 2, 3].as_ptr(), 3) };
        let mut array = TyrusArray {
            data: allocation,
            length: 3,
            capacity: 3,
        };
        assert_eq!(unsafe { tyrus_memory_zeroize_u8_array(&mut array) }, 0);
        assert!(array.data.is_null());
        assert_eq!(array.length, 0);
        assert_eq!(array.capacity, 0);
    }

    #[test]
    fn volatile_zero_bytes_erases_only_the_requested_range() {
        let allocation = unsafe { malloc(4) }.cast::<u8>();
        assert!(!allocation.is_null());
        unsafe { allocation.copy_from_nonoverlapping([1, 2, 3, 0xaa].as_ptr(), 4) };

        unsafe { volatile_zero_bytes(allocation, 3) };

        let contents = unsafe { std::slice::from_raw_parts(allocation, 4) };
        assert_eq!(contents, &[0, 0, 0, 0xaa]);
        unsafe { free(allocation.cast()) };
    }

    #[test]
    fn zeroize_u8_array_rejects_an_invalid_handle_without_freeing_it() {
        tyrus_memory_clear_error();
        let mut array = TyrusArray {
            data: std::ptr::null_mut(),
            length: 1,
            capacity: 1,
        };
        assert_eq!(unsafe { tyrus_memory_zeroize_u8_array(&mut array) }, -1);
        assert!(array.data.is_null());
        assert_eq!(array.length, 1);
        assert_eq!(array.capacity, 1);
    }
}
