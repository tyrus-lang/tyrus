//! JSON helpers used by generated HTTP schema wrappers and typed JWT claims.
//!
//! # FFI safety contract
//!
//! Generated callers must pass live NUL-terminated C strings, valid builder/document handles
//! created by this module, and correctly aligned writable output pointers. Handles have unique
//! ownership and must be freed exactly once. Returned strings are allocated C strings whose
//! ownership transfers to generated code.

use super::*;
use serde_json::{Number, Value};

const JSON_OK: i32 = 0;
const JSON_MISSING: i32 = 1;
const JSON_TYPE_ERROR: i32 = 2;
const JSON_INVALID: i32 = 3;

fn parse_object(body: *const c_char) -> Result<serde_json::Map<String, Value>, i32> {
    let Ok(body) = text(body) else {
        return Err(JSON_INVALID);
    };
    match serde_json::from_str::<Value>(&body) {
        Ok(Value::Object(object)) => Ok(object),
        Ok(_) => Err(JSON_TYPE_ERROR),
        Err(_) => Err(JSON_INVALID),
    }
}

fn field_value(body: *const c_char, key: *const c_char) -> Result<Option<Value>, i32> {
    let Ok(key) = text(key) else {
        return Err(JSON_INVALID);
    };
    let object = parse_object(body)?;
    Ok(object.get(&key).cloned())
}

#[repr(C)]
pub struct TyrusJsonDocument {
    object: serde_json::Map<String, Value>,
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_json_document_parse(
    body: *const c_char,
    status: *mut i32,
) -> *mut TyrusJsonDocument {
    match parse_object(body) {
        Ok(object) => {
            if !status.is_null() {
                *status = JSON_OK;
            }
            Box::into_raw(Box::new(TyrusJsonDocument { object }))
        }
        Err(code) => {
            if !status.is_null() {
                *status = code;
            }
            ptr::null_mut()
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_json_document_free(document: *mut TyrusJsonDocument) {
    if !document.is_null() {
        drop(Box::from_raw(document));
    }
}

unsafe fn document_field_value<'a>(
    document: *const TyrusJsonDocument,
    key: *const c_char,
) -> Result<Option<&'a Value>, i32> {
    // SAFETY: the generated caller keeps the document and key alive for this lookup; the returned
    // reference is consumed before the document can be freed.
    let Some(document) = document.as_ref() else {
        return Err(JSON_INVALID);
    };
    let Ok(key) = text(key) else {
        return Err(JSON_INVALID);
    };
    Ok(document.object.get(&key))
}

fn decimal_value(value: &Value) -> Option<TyrusDecimal> {
    TyrusDecimal::parse(&value.as_number()?.to_string())
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_json_document_get_string(
    document: *const TyrusJsonDocument,
    key: *const c_char,
    out: *mut *const c_char,
) -> i32 {
    match document_field_value(document, key) {
        Ok(Some(Value::String(value))) => match CString::new(value.as_str()) {
            Ok(value) => write_out(out, value.into_raw()),
            Err(_) => JSON_TYPE_ERROR,
        },
        Ok(Some(_)) => JSON_TYPE_ERROR,
        Ok(None) => JSON_MISSING,
        Err(code) => code,
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_json_document_get_bool(
    document: *const TyrusJsonDocument,
    key: *const c_char,
    out: *mut bool,
) -> i32 {
    match document_field_value(document, key) {
        Ok(Some(Value::Bool(value))) => write_out(out, *value),
        Ok(Some(_)) => JSON_TYPE_ERROR,
        Ok(None) => JSON_MISSING,
        Err(code) => code,
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_json_document_get_i64(
    document: *const TyrusJsonDocument,
    key: *const c_char,
    out: *mut i64,
) -> i32 {
    match document_field_value(document, key) {
        Ok(Some(value)) => value
            .as_i64()
            .map(|value| write_out(out, value))
            .unwrap_or(JSON_TYPE_ERROR),
        Ok(None) => JSON_MISSING,
        Err(code) => code,
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_json_document_get_i32(
    document: *const TyrusJsonDocument,
    key: *const c_char,
    out: *mut i32,
) -> i32 {
    match document_field_value(document, key) {
        Ok(Some(value)) => value
            .as_i64()
            .and_then(|value| i32::try_from(value).ok())
            .map(|value| write_out(out, value))
            .unwrap_or(JSON_TYPE_ERROR),
        Ok(None) => JSON_MISSING,
        Err(code) => code,
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_json_document_get_u64(
    document: *const TyrusJsonDocument,
    key: *const c_char,
    out: *mut u64,
) -> i32 {
    match document_field_value(document, key) {
        Ok(Some(value)) => value
            .as_u64()
            .map(|value| write_out(out, value))
            .unwrap_or(JSON_TYPE_ERROR),
        Ok(None) => JSON_MISSING,
        Err(code) => code,
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_json_document_get_u32(
    document: *const TyrusJsonDocument,
    key: *const c_char,
    out: *mut u32,
) -> i32 {
    match document_field_value(document, key) {
        Ok(Some(value)) => value
            .as_u64()
            .and_then(|value| u32::try_from(value).ok())
            .map(|value| write_out(out, value))
            .unwrap_or(JSON_TYPE_ERROR),
        Ok(None) => JSON_MISSING,
        Err(code) => code,
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_json_document_get_f64(
    document: *const TyrusJsonDocument,
    key: *const c_char,
    out: *mut f64,
) -> i32 {
    match document_field_value(document, key) {
        Ok(Some(value)) => value
            .as_f64()
            .filter(|value| value.is_finite())
            .map(|value| write_out(out, value))
            .unwrap_or(JSON_TYPE_ERROR),
        Ok(None) => JSON_MISSING,
        Err(code) => code,
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_json_document_get_f32(
    document: *const TyrusJsonDocument,
    key: *const c_char,
    out: *mut f32,
) -> i32 {
    match document_field_value(document, key) {
        Ok(Some(value)) => value
            .as_f64()
            .filter(|value| value.is_finite())
            .map(|value| value as f32)
            .filter(|value| value.is_finite())
            .map(|value| write_out(out, value))
            .unwrap_or(JSON_TYPE_ERROR),
        Ok(None) => JSON_MISSING,
        Err(code) => code,
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_json_document_get_decimal(
    document: *const TyrusJsonDocument,
    key: *const c_char,
    out: *mut TyrusDecimal,
) -> i32 {
    match document_field_value(document, key) {
        Ok(Some(value)) => decimal_value(value)
            .map(|value| write_out(out, value))
            .unwrap_or(JSON_TYPE_ERROR),
        Ok(None) => JSON_MISSING,
        Err(code) => code,
    }
}

unsafe fn write_out<T: Copy>(out: *mut T, value: T) -> i32 {
    if out.is_null() {
        return JSON_INVALID;
    }
    *out = value;
    JSON_OK
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_json_get_string(
    body: *const c_char,
    key: *const c_char,
    out: *mut *const c_char,
) -> i32 {
    match field_value(body, key) {
        Ok(Some(Value::String(value))) => match CString::new(value) {
            Ok(value) => write_out(out, value.into_raw()),
            Err(_) => JSON_TYPE_ERROR,
        },
        Ok(Some(_)) => JSON_TYPE_ERROR,
        Ok(None) => JSON_MISSING,
        Err(code) => code,
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_json_get_bool(
    body: *const c_char,
    key: *const c_char,
    out: *mut bool,
) -> i32 {
    match field_value(body, key) {
        Ok(Some(Value::Bool(value))) => write_out(out, value),
        Ok(Some(_)) => JSON_TYPE_ERROR,
        Ok(None) => JSON_MISSING,
        Err(code) => code,
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_json_get_i64(
    body: *const c_char,
    key: *const c_char,
    out: *mut i64,
) -> i32 {
    match field_value(body, key) {
        Ok(Some(value)) => value
            .as_i64()
            .map(|value| write_out(out, value))
            .unwrap_or(JSON_TYPE_ERROR),
        Ok(None) => JSON_MISSING,
        Err(code) => code,
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_json_get_u64(
    body: *const c_char,
    key: *const c_char,
    out: *mut u64,
) -> i32 {
    match field_value(body, key) {
        Ok(Some(value)) => value
            .as_u64()
            .map(|value| write_out(out, value))
            .unwrap_or(JSON_TYPE_ERROR),
        Ok(None) => JSON_MISSING,
        Err(code) => code,
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_json_get_f64(
    body: *const c_char,
    key: *const c_char,
    out: *mut f64,
) -> i32 {
    match field_value(body, key) {
        Ok(Some(value)) => value
            .as_f64()
            .filter(|value| value.is_finite())
            .map(|value| write_out(out, value))
            .unwrap_or(JSON_TYPE_ERROR),
        Ok(None) => JSON_MISSING,
        Err(code) => code,
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_json_get_decimal(
    body: *const c_char,
    key: *const c_char,
    out: *mut TyrusDecimal,
) -> i32 {
    match field_value(body, key) {
        Ok(Some(value)) => decimal_value(&value)
            .map(|value| write_out(out, value))
            .unwrap_or(JSON_TYPE_ERROR),
        Ok(None) => JSON_MISSING,
        Err(code) => code,
    }
}

#[repr(C)]
pub struct TyrusJsonBuilder {
    object: serde_json::Map<String, Value>,
}

#[no_mangle]
pub extern "C" fn tyrus_json_builder_new() -> *mut TyrusJsonBuilder {
    Box::into_raw(Box::new(TyrusJsonBuilder {
        object: serde_json::Map::new(),
    }))
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_json_builder_free(builder: *mut TyrusJsonBuilder) {
    if !builder.is_null() {
        drop(Box::from_raw(builder));
    }
}

unsafe fn builder_and_key<'a>(
    builder: *mut TyrusJsonBuilder,
    key: *const c_char,
) -> Option<(&'a mut TyrusJsonBuilder, String)> {
    Some((builder.as_mut()?, text(key).ok()?))
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_json_builder_add_string(
    builder: *mut TyrusJsonBuilder,
    key: *const c_char,
    value: *const c_char,
) -> i32 {
    let Some((builder, key)) = builder_and_key(builder, key) else {
        return -1;
    };
    let Ok(value) = text(value) else {
        return -1;
    };
    builder.object.insert(key, Value::String(value));
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_json_builder_add_bool(
    builder: *mut TyrusJsonBuilder,
    key: *const c_char,
    value: bool,
) -> i32 {
    let Some((builder, key)) = builder_and_key(builder, key) else {
        return -1;
    };
    builder.object.insert(key, Value::Bool(value));
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_json_builder_add_i64(
    builder: *mut TyrusJsonBuilder,
    key: *const c_char,
    value: i64,
) -> i32 {
    let Some((builder, key)) = builder_and_key(builder, key) else {
        return -1;
    };
    builder.object.insert(key, Value::Number(value.into()));
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_json_builder_add_u64(
    builder: *mut TyrusJsonBuilder,
    key: *const c_char,
    value: u64,
) -> i32 {
    let Some((builder, key)) = builder_and_key(builder, key) else {
        return -1;
    };
    builder.object.insert(key, Value::Number(value.into()));
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_json_builder_add_f64(
    builder: *mut TyrusJsonBuilder,
    key: *const c_char,
    value: f64,
) -> i32 {
    let Some((builder, key)) = builder_and_key(builder, key) else {
        return -1;
    };
    let Some(number) = Number::from_f64(value) else {
        return -1;
    };
    builder.object.insert(key, Value::Number(number));
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_json_builder_add_decimal(
    builder: *mut TyrusJsonBuilder,
    key: *const c_char,
    value: *const TyrusDecimal,
) -> i32 {
    let Some((builder, key)) = builder_and_key(builder, key) else {
        return -1;
    };
    let Some(value) = value.as_ref() else {
        return -1;
    };
    let Ok(number) = value.json_number_text().parse::<Number>() else {
        return -1;
    };
    builder.object.insert(key, Value::Number(number));
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_json_builder_finish(
    builder: *mut TyrusJsonBuilder,
) -> *const c_char {
    let Some(builder) = builder.as_ref() else {
        return ptr::null();
    };
    match serde_json::to_string(&builder.object)
        .ok()
        .and_then(|value| CString::new(value).ok())
    {
        Some(value) => value.into_raw(),
        None => ptr::null(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_flat_json_fields() {
        let body = CString::new(r#"{"name":"Ada","age":42,"active":true}"#).unwrap();
        let name_key = CString::new("name").unwrap();
        let age_key = CString::new("age").unwrap();
        let active_key = CString::new("active").unwrap();
        let mut name = ptr::null();
        let mut age = 0_i64;
        let mut active = false;

        unsafe {
            assert_eq!(
                tyrus_json_get_string(body.as_ptr(), name_key.as_ptr(), &mut name),
                0
            );
            assert_eq!(text(name).unwrap(), "Ada");
            drop(CString::from_raw(name as *mut c_char));
            assert_eq!(
                tyrus_json_get_i64(body.as_ptr(), age_key.as_ptr(), &mut age),
                0
            );
            assert_eq!(age, 42);
            assert_eq!(
                tyrus_json_get_bool(body.as_ptr(), active_key.as_ptr(), &mut active),
                0
            );
            assert!(active);
        }
    }

    #[test]
    fn builds_flat_json_objects() {
        let id_key = CString::new("id").unwrap();
        let active_key = CString::new("active").unwrap();
        let id = CString::new("user-1").unwrap();
        let builder = tyrus_json_builder_new();

        unsafe {
            assert_eq!(
                tyrus_json_builder_add_string(builder, id_key.as_ptr(), id.as_ptr()),
                0
            );
            assert_eq!(
                tyrus_json_builder_add_bool(builder, active_key.as_ptr(), true),
                0
            );
            let output = tyrus_json_builder_finish(builder);
            let output_text = text(output).unwrap();
            assert!(output_text.contains("\"id\":\"user-1\""));
            assert!(output_text.contains("\"active\":true"));
            drop(CString::from_raw(output as *mut c_char));
            tyrus_json_builder_free(builder);
        }
    }

    #[test]
    fn preserves_decimal_json_numbers_without_f64_conversion() {
        let body = CString::new(r#"{"amount":0.1000000000000000000000000000000001}"#).unwrap();
        let amount_key = CString::new("amount").unwrap();
        let mut value = TyrusDecimal {
            coefficient: 0,
            exponent: 0,
        };
        let mut status = -1;
        let document = unsafe { tyrus_json_document_parse(body.as_ptr(), &mut status) };
        assert_eq!(status, JSON_OK);
        let builder = tyrus_json_builder_new();

        unsafe {
            assert_eq!(
                tyrus_json_document_get_decimal(document, amount_key.as_ptr(), &mut value),
                JSON_OK
            );
            assert_eq!(
                value.coefficient,
                1_000_000_000_000_000_000_000_000_000_000_001
            );
            assert_eq!(value.exponent, -34);
            assert_eq!(
                tyrus_json_builder_add_decimal(builder, amount_key.as_ptr(), &value),
                JSON_OK
            );
            let output = tyrus_json_builder_finish(builder);
            assert_eq!(
                text(output).unwrap(),
                r#"{"amount":1000000000000000000000000000000001e-34}"#
            );
            drop(CString::from_raw(output.cast_mut()));
            tyrus_json_builder_free(builder);
            tyrus_json_document_free(document);
        }
    }

    #[test]
    fn parses_a_document_once_and_checks_field_ranges() {
        let body = CString::new(
            r#"{"name":"Ada","active":true,"attempts":2147483647,"subjectId":18446744073709551615,"ratio":1.5}"#,
        )
        .unwrap();
        let name_key = CString::new("name").unwrap();
        let active_key = CString::new("active").unwrap();
        let attempts_key = CString::new("attempts").unwrap();
        let subject_id_key = CString::new("subjectId").unwrap();
        let ratio_key = CString::new("ratio").unwrap();
        let mut status = -1;
        let document = unsafe { tyrus_json_document_parse(body.as_ptr(), &mut status) };
        assert_eq!(status, JSON_OK);
        assert!(!document.is_null());
        let mut name = ptr::null();
        let mut active = false;
        let mut attempts = 0_i32;
        let mut subject_id = 0_u64;
        let mut ratio = 0_f32;
        unsafe {
            assert_eq!(
                tyrus_json_document_get_string(document, name_key.as_ptr(), &mut name),
                JSON_OK
            );
            assert_eq!(
                tyrus_json_document_get_bool(document, active_key.as_ptr(), &mut active),
                JSON_OK
            );
            assert_eq!(
                tyrus_json_document_get_i32(document, attempts_key.as_ptr(), &mut attempts),
                JSON_OK
            );
            assert_eq!(
                tyrus_json_document_get_u64(document, subject_id_key.as_ptr(), &mut subject_id),
                JSON_OK
            );
            assert_eq!(
                tyrus_json_document_get_f32(document, ratio_key.as_ptr(), &mut ratio),
                JSON_OK
            );
            assert_eq!(text(name).unwrap(), "Ada");
            assert!(active);
            assert_eq!(attempts, i32::MAX);
            assert_eq!(subject_id, u64::MAX);
            assert_eq!(ratio, 1.5);
            drop(CString::from_raw(name.cast_mut()));
            tyrus_json_document_free(document);
        }
    }

    #[test]
    fn rejects_invalid_documents_missing_fields_and_numeric_overflow() {
        let invalid = CString::new("[]").unwrap();
        let mut status = -1;
        let document = unsafe { tyrus_json_document_parse(invalid.as_ptr(), &mut status) };
        assert!(document.is_null());
        assert_eq!(status, JSON_TYPE_ERROR);

        let body = CString::new(r#"{"value":2147483648}"#).unwrap();
        let value_key = CString::new("value").unwrap();
        let missing_key = CString::new("missing").unwrap();
        let document = unsafe { tyrus_json_document_parse(body.as_ptr(), &mut status) };
        let mut value = 0_i32;
        unsafe {
            assert_eq!(
                tyrus_json_document_get_i32(document, value_key.as_ptr(), &mut value),
                JSON_TYPE_ERROR
            );
            assert_eq!(
                tyrus_json_document_get_i32(document, missing_key.as_ptr(), &mut value),
                JSON_MISSING
            );
            tyrus_json_document_free(document);
        }
    }
}
