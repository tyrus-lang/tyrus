//! Validation-failure handling exposed to generated rsts programs.

use super::panic::abort_with;
use std::ffi::c_char;

/// A single structured validation issue.
///
/// Generated code currently uses the aborting validation path for implicit
/// decorators. This ABI type is the stable building block for explicit
/// validation APIs that need to return errors instead of terminating.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RstsValidationIssue {
    pub target: *const c_char,
    pub validator: *const c_char,
    pub message: *const c_char,
}

/// A structured validation error returned by future explicit validation APIs.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RstsValidationError {
    pub message: *const c_char,
    pub issues: *const RstsValidationIssue,
    pub issue_count: usize,
}

/// Return whether a structured validation error contains at least one issue.
///
/// # Safety
///
/// `error` must be null or point to a valid `RstsValidationError`.
#[no_mangle]
pub unsafe extern "C" fn rsts_validation_error_has_issues(
    error: *const RstsValidationError,
) -> bool {
    !error.is_null() && (*error).issue_count > 0
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr;

    #[test]
    fn detects_structured_validation_issues() {
        let error = RstsValidationError {
            message: ptr::null(),
            issues: ptr::null(),
            issue_count: 1,
        };

        assert!(unsafe { rsts_validation_error_has_issues(&error) });
        assert!(!unsafe { rsts_validation_error_has_issues(ptr::null()) });
    }
}
