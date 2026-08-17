//! Validation operations for WASM runtime.
//! Uses tyrus_validators for the actual checks.

use crate::types::{alloc_c_string, text};
use std::ffi::c_char;

/// Returns 1 if `value` is a valid email, 0 otherwise.
///
/// # Safety
/// `value` must be a valid NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_is_email(value: *const c_char) -> i64 {
    let Ok(s) = text(value) else { return 0 };
    i64::from(tyrus_validators::is_email(&s))
}

/// Returns 1 if `value` is a valid URL, 0 otherwise.
///
/// # Safety
/// `value` must be a valid NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_is_url(value: *const c_char) -> i64 {
    let Ok(s) = text(value) else { return 0 };
    i64::from(tyrus_validators::is_url(&s))
}

/// Returns 1 if `value` is a valid UUID (version 0 = any), 0 otherwise.
///
/// # Safety
/// `value` must be a valid NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_is_uuid(value: *const c_char, version: i64) -> i64 {
    let Ok(s) = text(value) else { return 0 };
    i64::from(tyrus_validators::is_uuid(&s, Some(version)))
}

/// Returns 1 if `value` is a valid IP address, 0 otherwise.
///
/// # Safety
/// `value` must be a valid NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_is_ip(value: *const c_char) -> i64 {
    let Ok(s) = text(value) else { return 0 };
    i64::from(tyrus_validators::is_ip(&s))
}

/// Returns 1 if `value` is a valid IPv4, 0 otherwise.
///
/// # Safety
/// `value` must be a valid NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_is_ipv4(value: *const c_char) -> i64 {
    let Ok(s) = text(value) else { return 0 };
    i64::from(tyrus_validators::is_ipv4(&s))
}

/// Returns 1 if `value` is a valid IPv6, 0 otherwise.
///
/// # Safety
/// `value` must be a valid NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_is_ipv6(value: *const c_char) -> i64 {
    let Ok(s) = text(value) else { return 0 };
    i64::from(tyrus_validators::is_ipv6(&s))
}

/// Returns 1 if `value` is a valid E.164 phone number, 0 otherwise.
///
/// # Safety
/// `value` must be a valid NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_is_e164(value: *const c_char) -> i64 {
    let Ok(s) = text(value) else { return 0 };
    i64::from(tyrus_validators::is_e164(&s))
}

/// Returns 1 if `value` is a valid Brazilian CEP, 0 otherwise.
///
/// # Safety
/// `value` must be a valid NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_is_cep(value: *const c_char) -> i64 {
    let Ok(s) = text(value) else { return 0 };
    i64::from(tyrus_validators::is_cep(&s))
}

/// Returns 1 if `value` is a valid Brazilian CPF, 0 otherwise.
///
/// # Safety
/// `value` must be a valid NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_is_cpf(value: *const c_char) -> i64 {
    let Ok(s) = text(value) else { return 0 };
    i64::from(tyrus_validators::is_cpf(&s))
}

/// Returns 1 if `value` is a valid Brazilian CNPJ, 0 otherwise.
///
/// # Safety
/// `value` must be a valid NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_is_cnpj(value: *const c_char) -> i64 {
    let Ok(s) = text(value) else { return 0 };
    i64::from(tyrus_validators::is_cnpj(&s))
}

// ── Validation issues (compile-time decorator support) ──

/// Begin collecting validation issues. Returns an opaque handle.
#[no_mangle]
pub extern "C" fn tyrus_validation_issues_begin() -> *mut u8 {
    // Return a dummy non-null pointer — the playground doesn't use
    // decorator validation, but the symbol must exist for linking.
    1 as *mut u8
}

/// Add a validation issue to the current collection. No-op in WASM.
#[no_mangle]
pub extern "C" fn tyrus_validation_issue_add(
    _handle: *mut u8,
    _field: *const c_char,
    _code: *const c_char,
    _message: *const c_char,
    _severity: i32,
) {
}

/// Return the number of collected validation issues.
#[no_mangle]
pub extern "C" fn tyrus_validation_issues_count(_handle: *mut u8) -> usize {
    0
}

/// Take the validation issues as a JSON string. Returns null if none.
#[no_mangle]
pub extern "C" fn tyrus_validation_issues_take(_handle: *mut u8) -> *mut c_char {
    std::ptr::null_mut()
}

/// Free the validation issues handle.
#[no_mangle]
pub extern "C" fn tyrus_validation_issues_free(_handle: *mut u8) {}

/// Describe a validation error code. Returns a static error description.
///
/// # Safety
/// `code` must be a valid NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn tyrus_validation_error_describe(code: *const c_char) -> *mut c_char {
    let desc = match text(code).as_deref() {
        Ok("REQUIRED") => "field is required",
        Ok("TYPE") => "invalid type",
        Ok("RANGE") => "value out of range",
        Ok("PATTERN") => "value does not match pattern",
        Ok("MIN_LENGTH") => "value is too short",
        Ok("MAX_LENGTH") => "value is too long",
        Ok("MIN") => "value is below minimum",
        Ok("MAX") => "value exceeds maximum",
        _ => "validation error",
    };
    alloc_c_string(desc)
}

/// Returns 1 if the validation error has issues, 0 otherwise.
#[no_mangle]
pub extern "C" fn tyrus_validation_error_has_issues(_handle: *mut u8) -> i64 {
    0
}
