//! Runtime abort/panic helpers exposed to generated tyrus programs.

use std::ffi::{c_char, CStr};

/// Report `message` on standard error (falling back to `fallback` when the
/// pointer is null) and terminate the process with a non-zero status.
///
/// Only the last two lines differ between targets: a WASM instance has no
/// process to exit and no file descriptors, so the text goes to the buffer the
/// playground worker reads and the instance traps. The message itself — which
/// is the part generated code and the tests care about — is produced once.
///
/// # Safety
///
/// `message` must be either null or a valid NUL-terminated C string pointer for
/// the duration of the call.
pub(crate) unsafe fn abort_with(message: *const c_char, fallback: &str) -> ! {
    let text = if message.is_null() {
        fallback.to_string()
    } else {
        CStr::from_ptr(message).to_string_lossy().into_owned()
    };
    #[cfg(not(target_arch = "wasm32"))]
    {
        eprintln!("{text}");
        std::process::exit(1);
    }
    #[cfg(target_arch = "wasm32")]
    {
        crate::output::write_stderr(text.as_bytes());
        crate::output::write_stderr(b"\n");
        core::arch::wasm32::unreachable()
    }
}

/// General runtime panic for compiler-inserted safety checks (integer overflow,
/// division by zero, narrowing range, null unwrap, negative exponent, ...).
/// Reports `message` on stderr and aborts; error output never goes to stdout,
/// which is reserved for the program's normal output.
///
/// # Safety
///
/// `message` must be either null or a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_panic(message: *const c_char) -> ! {
    abort_with(message, "tyrus runtime error")
}
