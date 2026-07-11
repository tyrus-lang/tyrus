//! Validation-failure handling exposed to generated rsts programs.

use super::panic::abort_with;
use std::cell::RefCell;
use std::ffi::c_char;
use std::ptr;

thread_local! {
    static VALIDATION_ISSUES: RefCell<Vec<RstsValidationIssue>> = const { RefCell::new(Vec::new()) };
}

/// A single structured validation issue.
///
/// Generated code collects these values during one validation operation and
/// transfers the resulting allocation to the caught `ValidationError`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RstsValidationIssue {
    pub target: *const c_char,
    pub validator: *const c_char,
    pub message: *const c_char,
}

/// A structured validation error exposed to generated programs.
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

#[no_mangle]
pub extern "C" fn rsts_validation_issues_begin() {
    VALIDATION_ISSUES.with(|issues| issues.borrow_mut().clear());
}

#[no_mangle]
pub extern "C" fn rsts_validation_issue_add(
    target: *const c_char,
    validator: *const c_char,
    message: *const c_char,
) {
    VALIDATION_ISSUES.with(|issues| {
        issues.borrow_mut().push(RstsValidationIssue {
            target,
            validator,
            message,
        });
    });
}

#[no_mangle]
pub extern "C" fn rsts_validation_issues_count() -> usize {
    VALIDATION_ISSUES.with(|issues| issues.borrow().len())
}

#[no_mangle]
pub extern "C" fn rsts_validation_issues_take() -> *mut RstsValidationIssue {
    VALIDATION_ISSUES.with(|issues| {
        let values = std::mem::take(&mut *issues.borrow_mut());
        if values.is_empty() {
            return ptr::null_mut();
        }
        Box::into_raw(values.into_boxed_slice()).cast::<RstsValidationIssue>()
    })
}

/// # Safety
///
/// `issues` and `count` must describe an allocation returned by
/// `rsts_validation_issues_take`, and the allocation must be released once.
#[no_mangle]
pub unsafe extern "C" fn rsts_validation_issues_free(
    issues: *mut RstsValidationIssue,
    count: usize,
) {
    if issues.is_null() || count == 0 {
        return;
    }
    drop(Box::from_raw(ptr::slice_from_raw_parts_mut(issues, count)));
}

/// Abort the program after a validator decoration fails at runtime.
///
/// `message` is the fully formatted diagnostic produced by codegen (validator,
/// target and detail). The message is written to standard error and the process
/// exits with a non-zero status, so shells and parent processes observe the
/// failure. This path is reserved for invalid typed `.env` startup state.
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

    #[test]
    fn collects_transfers_and_releases_multiple_issues() {
        rsts_validation_issues_begin();
        rsts_validation_issue_add(ptr::null(), ptr::null(), ptr::null());
        rsts_validation_issue_add(ptr::null(), ptr::null(), ptr::null());
        assert_eq!(rsts_validation_issues_count(), 2);
        let issues = rsts_validation_issues_take();
        assert!(!issues.is_null());
        assert_eq!(rsts_validation_issues_count(), 0);
        unsafe { rsts_validation_issues_free(issues, 2) };
    }
}
