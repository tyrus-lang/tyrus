//! Validation-failure handling exposed to generated tyrus programs.

use super::panic::abort_with;
use std::cell::RefCell;
use std::ptr;
use tyrus_string::TyrusString;

thread_local! {
    static VALIDATION_ISSUES: RefCell<Vec<TyrusValidationIssue>> = const { RefCell::new(Vec::new()) };
}

/// A single structured validation issue.
///
/// Generated code collects these values during one validation operation and
/// transfers the resulting allocation to the caught `ValidationError`.
#[repr(C)]
#[derive(Debug)]
pub struct TyrusValidationIssue {
    pub target: TyrusString,
    pub validator: TyrusString,
    pub message: TyrusString,
}

/// A structured validation error exposed to generated programs.
#[repr(C)]
#[derive(Debug)]
pub struct TyrusValidationError {
    pub message: TyrusString,
    pub issues: *const TyrusValidationIssue,
    pub issue_count: usize,
}

/// Return whether a structured validation error contains at least one issue.
///
/// # Safety
///
/// `error` must be null or point to a valid `TyrusValidationError`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_validation_error_has_issues(
    error: *const TyrusValidationError,
) -> bool {
    !error.is_null() && (*error).issue_count > 0
}

/// Render an uncaught `ValidationError` for the abort message.
///
/// An uncaught throw used to print `uncaught exception: <error>` for anything
/// that was not a string, which told the developer that validation failed but
/// not which field, which rule, or why. The returned string is leaked on
/// purpose: the caller is on its way to `exit`.
///
/// The error is passed field by field rather than as a struct, because
/// generated code holds a `ValidationError` by value and its layout is the
/// compiler's, not this crate's.
///
/// # Safety
///
/// `message` must be null or a valid C string, and `issues` must be null or
/// point to `issue_count` initialized issues.
#[no_mangle]
pub unsafe extern "C" fn tyrus_validation_error_describe(
    message: TyrusString,
    issues: *const TyrusValidationIssue,
    issue_count: usize,
) -> TyrusString {
    let fallback = || crate::strings::alloc_string("ValidationError");
    let read = |text: &TyrusString| -> Option<String> {
        (!text.is_null()).then(|| unsafe { text.as_str() }.to_owned())
    };
    let issues = if issues.is_null() {
        &[][..]
    } else {
        std::slice::from_raw_parts(issues, issue_count)
    };
    let Some(first) = issues.first() else {
        let Some(message) = read(&message) else {
            return fallback();
        };
        let allocated = crate::strings::alloc_string(&format!("ValidationError: {message}"));
        return if allocated.is_null() {
            fallback()
        } else {
            allocated
        };
    };
    let validator = read(&first.validator).unwrap_or_else(|| "validator".to_string());
    let target = read(&first.target).unwrap_or_else(|| "value".to_string());
    let message = read(&first.message).unwrap_or_else(|| "value is invalid".to_string());
    let mut text = format!("ValidationError: `{validator}` failed for `{target}`: {message}");
    // The issues beyond the first are counted rather than printed, so the abort
    // line stays one line; a `catch` can still read every one of them.
    if issues.len() > 1 {
        let rest = issues.len() - 1;
        let plural = if rest == 1 { "issue" } else { "issues" };
        text.push_str(&format!(" (and {rest} more {plural})"));
    }
    // `alloc_string` returns null for the one case `CString::new` rejects,
    // an interior NUL, which is where the fallback text belongs.
    let allocated = crate::strings::alloc_string(&text);
    if allocated.is_null() {
        fallback()
    } else {
        allocated
    }
}

#[no_mangle]
pub extern "C" fn tyrus_validation_issues_begin() {
    VALIDATION_ISSUES.with(|issues| issues.borrow_mut().clear());
}

#[no_mangle]
pub extern "C" fn tyrus_validation_issue_add(
    target: TyrusString,
    validator: TyrusString,
    message: TyrusString,
) {
    VALIDATION_ISSUES.with(|issues| {
        issues.borrow_mut().push(TyrusValidationIssue {
            target,
            validator,
            message,
        });
    });
}

/// Drains the collected issues as `(target, validator, message)` triples.
///
/// The HTTP runtime reports them in a rejected request's body, which is what
/// tells a client which field failed which rule instead of only that something
/// did. Reading them here, rather than through a second collector of its own,
/// is what keeps route validation and Validator Decorations one mechanism.
// This module is shared with the WASM runtime through `#[path]`, and the only
// caller is the HTTP server, which has no counterpart there: the sandbox has no
// network. So the function is unused in that crate however it is built, which
// is a fact about which runtime includes a server rather than dead code.
#[allow(dead_code)]
pub(crate) fn take_validation_issues() -> Vec<(String, String, String)> {
    VALIDATION_ISSUES.with(|issues| {
        std::mem::take(&mut *issues.borrow_mut())
            .into_iter()
            .filter_map(|issue| {
                let target = crate::types::text(&issue.target).ok()?;
                let validator = crate::types::text(&issue.validator).ok()?;
                let message = crate::types::text(&issue.message).ok()?;
                Some((target, validator, message))
            })
            .collect()
    })
}

#[no_mangle]
pub extern "C" fn tyrus_validation_issues_count() -> usize {
    VALIDATION_ISSUES.with(|issues| issues.borrow().len())
}

#[no_mangle]
pub extern "C" fn tyrus_validation_issues_take() -> *mut TyrusValidationIssue {
    VALIDATION_ISSUES.with(|issues| {
        let values = std::mem::take(&mut *issues.borrow_mut());
        if values.is_empty() {
            return ptr::null_mut();
        }
        Box::into_raw(values.into_boxed_slice()).cast::<TyrusValidationIssue>()
    })
}

/// # Safety
///
/// `issues` and `count` must describe an allocation returned by
/// `tyrus_validation_issues_take`, and the allocation must be released once.
#[no_mangle]
pub unsafe extern "C" fn tyrus_validation_issues_free(
    issues: *mut TyrusValidationIssue,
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
/// `message` must be a valid `TyrusString` — the absent value, or one whose buffer stays live for the duration of the call. The buffer is not NUL-terminated and must not be read as a C string.
#[no_mangle]
pub unsafe extern "C" fn tyrus_panic_validation(message: TyrusString) -> ! {
    abort_with(message, "tyrus validation error")
}

#[cfg(test)]
mod tests {
    use super::*;
    // Only the tests build C strings directly now; the module itself allocates
    // through `alloc_string`.

    use std::ptr;

    #[test]
    fn detects_structured_validation_issues() {
        let error = TyrusValidationError {
            message: TyrusString::null(),
            issues: ptr::null(),
            issue_count: 1,
        };

        assert!(unsafe { tyrus_validation_error_has_issues(&error) });
        assert!(!unsafe { tyrus_validation_error_has_issues(ptr::null()) });
    }

    #[test]
    fn an_uncaught_validation_error_names_the_field_and_the_rule() {
        // The abort line used to read `uncaught exception: <error>`, which said
        // that validation failed but not which field, which rule, or why.
        let target = TyrusString::literal("age");
        let validator = TyrusString::literal("@min(18)");
        let message = TyrusString::literal("value must be at least 18");
        let issue = TyrusValidationIssue {
            target: target.borrow(),
            validator: validator.borrow(),
            message: message.borrow(),
        };

        let described = unsafe { tyrus_validation_error_describe(TyrusString::null(), &issue, 1) };
        let text = unsafe { described.as_str() };
        assert_eq!(
            text,
            "ValidationError: `@min(18)` failed for `age`: value must be at least 18"
        );
        unsafe { described.release() };
    }

    #[test]
    fn an_uncaught_validation_error_counts_the_issues_it_does_not_print() {
        let target = TyrusString::literal("username");
        let validator = TyrusString::literal("@minLength(3)");
        let message = TyrusString::literal("value must be at least 3 characters");
        let issue = || TyrusValidationIssue {
            target: target.borrow(),
            validator: validator.borrow(),
            message: message.borrow(),
        };
        let issues = [issue(), issue(), issue()];

        let described =
            unsafe { tyrus_validation_error_describe(TyrusString::null(), issues.as_ptr(), 3) };
        let text = unsafe { described.as_str() };
        assert_eq!(
            text,
            "ValidationError: `@minLength(3)` failed for `username`: value must be at least 3 characters (and 2 more issues)"
        );
        unsafe { described.release() };
    }

    #[test]
    fn collects_transfers_and_releases_multiple_issues() {
        tyrus_validation_issues_begin();
        tyrus_validation_issue_add(
            TyrusString::null(),
            TyrusString::null(),
            TyrusString::null(),
        );
        tyrus_validation_issue_add(
            TyrusString::null(),
            TyrusString::null(),
            TyrusString::null(),
        );
        assert_eq!(tyrus_validation_issues_count(), 2);
        let issues = tyrus_validation_issues_take();
        assert!(!issues.is_null());
        assert_eq!(tyrus_validation_issues_count(), 0);
        unsafe { tyrus_validation_issues_free(issues, 2) };
    }
}
