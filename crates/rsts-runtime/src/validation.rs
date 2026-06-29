//! Validation-failure handling exposed to generated rsts programs.

use super::panic::abort_with;
use std::ffi::c_char;

/// Abort the program after a validator decoration fails at runtime.
///
/// `message` is the fully formatted diagnostic produced by codegen (validator,
/// target and detail). The message is written to standard error and the process
/// exits with a non-zero status, so shells and parent processes observe the
/// failure. This is the internal-context panic path; HTTP and other boundaries
/// will layer structured reporting on top of the same failure point.
///
/// # Safety
///
/// `message` must be either null or a valid NUL-terminated C string pointer for
/// the duration of the call.
#[no_mangle]
pub unsafe extern "C" fn rsts_panic_validation(message: *const c_char) -> ! {
    abort_with(message, "rsts validation error")
}
