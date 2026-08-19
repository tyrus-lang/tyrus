//! Runtime panic for WASM. Traps the WASM instance (unreachable instruction).

use std::ffi::{c_char, CStr};

/// General runtime panic for compiler-inserted safety checks.
/// In WASM this traps the instance — the browser reports it as a runtime error.
///
/// # Safety
/// `message` must be either null or a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_panic(message: *const c_char) -> ! {
    let msg = if message.is_null() {
        "tyrus runtime error"
    } else {
        CStr::from_ptr(message)
            .to_str()
            .unwrap_or("tyrus runtime error")
    };
    crate::output::write_stderr(msg.as_bytes());
    crate::output::write_stderr(b"\n");
    #[cfg(target_arch = "wasm32")]
    {
        core::arch::wasm32::unreachable()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::process::abort()
    }
}

/// Validation-specific panic. Same behavior as `tyrus_panic` in WASM.
///
/// # Safety
/// `message` must be either null or a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_panic_validation(message: *const c_char) -> ! {
    tyrus_panic(message)
}
