//! JSON helpers used by generated HTTP schema wrappers and typed JWT claims.
//!
//! # FFI safety contract
//!
//! Generated callers must pass live `TyrusString` values — whose buffers are not NUL-terminated
//! and must not be read as C strings — along with valid builder/document handles created by this
//! module and correctly aligned writable output pointers. Handles have unique ownership and must be
//! freed exactly once. A returned string owns its buffer, and that ownership transfers to generated
//! code, which releases it through the value's ownership bit.

use super::*;
use serde_json::{Number, Value};
use tyrus_string::TyrusString;

const JSON_OK: i32 = 0;
const JSON_MISSING: i32 = 1;
const JSON_TYPE_ERROR: i32 = 2;
const JSON_INVALID: i32 = 3;

fn parse_object(body: TyrusString) -> Result<serde_json::Map<String, Value>, i32> {
    let Ok(body) = text(&body) else {
        return Err(JSON_INVALID);
    };
    match serde_json::from_str::<Value>(&body) {
        Ok(Value::Object(object)) => Ok(object),
        Ok(_) => Err(JSON_TYPE_ERROR),
        Err(_) => Err(JSON_INVALID),
    }
}

fn field_value(body: TyrusString, key: TyrusString) -> Result<Option<Value>, i32> {
    let Ok(key) = text(&key) else {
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
    body: TyrusString,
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
    key: TyrusString,
) -> Result<Option<&'a Value>, i32> {
    // SAFETY: the generated caller keeps the document and key alive for this lookup; the returned
    // reference is consumed before the document can be freed.
    let Some(document) = document.as_ref() else {
        return Err(JSON_INVALID);
    };
    let Ok(key) = text(&key) else {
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
    key: TyrusString,
    out: *mut TyrusString,
) -> i32 {
    match document_field_value(document, key) {
        Ok(Some(Value::String(value))) => {
            // A null here means the text held an interior NUL, which the caller
            // distinguishes from an absent field by the error code.
            let allocated = crate::strings::alloc_string(value.as_str());
            if allocated.is_null() {
                JSON_TYPE_ERROR
            } else {
                write_out_string(out, allocated)
            }
        }
        Ok(Some(_)) => JSON_TYPE_ERROR,
        Ok(None) => JSON_MISSING,
        Err(code) => code,
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_json_document_get_bool(
    document: *const TyrusJsonDocument,
    key: TyrusString,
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
    key: TyrusString,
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
    key: TyrusString,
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
    key: TyrusString,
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
    key: TyrusString,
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
    key: TyrusString,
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
    key: TyrusString,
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
    key: TyrusString,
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

/// The string sibling of [`write_out`]. A `string` is not `Copy` — two values
/// believing they own one buffer is a double free — so it moves into the slot
/// instead of being bit-copied, and `write` rather than assignment because the
/// slot is uninitialized.
unsafe fn write_out_string(out: *mut TyrusString, value: TyrusString) -> i32 {
    if out.is_null() {
        value.release();
        return JSON_INVALID;
    }
    std::ptr::write(out, value);
    JSON_OK
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_json_get_string(
    body: TyrusString,
    key: TyrusString,
    out: *mut TyrusString,
) -> i32 {
    match field_value(body, key) {
        Ok(Some(Value::String(value))) => {
            let allocated = crate::strings::alloc_string(&value);
            if allocated.is_null() {
                JSON_TYPE_ERROR
            } else {
                write_out_string(out, allocated)
            }
        }
        Ok(Some(_)) => JSON_TYPE_ERROR,
        Ok(None) => JSON_MISSING,
        Err(code) => code,
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_json_get_bool(
    body: TyrusString,
    key: TyrusString,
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
    body: TyrusString,
    key: TyrusString,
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
    body: TyrusString,
    key: TyrusString,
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
    body: TyrusString,
    key: TyrusString,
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
    body: TyrusString,
    key: TyrusString,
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
    key: TyrusString,
) -> Option<(&'a mut TyrusJsonBuilder, String)> {
    Some((builder.as_mut()?, text(&key).ok()?))
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_json_builder_add_string(
    builder: *mut TyrusJsonBuilder,
    key: TyrusString,
    value: TyrusString,
) -> i32 {
    let Some((builder, key)) = builder_and_key(builder, key) else {
        return -1;
    };
    let Ok(value) = text(&value) else {
        return -1;
    };
    builder.object.insert(key, Value::String(value));
    0
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_json_builder_add_bool(
    builder: *mut TyrusJsonBuilder,
    key: TyrusString,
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
    key: TyrusString,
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
    key: TyrusString,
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
    key: TyrusString,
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
    key: TyrusString,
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
pub unsafe extern "C" fn tyrus_json_builder_finish(builder: *mut TyrusJsonBuilder) -> TyrusString {
    let Some(builder) = builder.as_ref() else {
        return TyrusString::null();
    };
    // `alloc_string` already answers null for an interior NUL, so the only
    // failure left to fold in is serialization itself.
    match serde_json::to_string(&builder.object) {
        Ok(value) => crate::strings::alloc_string(&value),
        Err(_) => TyrusString::null(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_flat_json_fields() {
        let body = TyrusString::literal(r#"{"name":"Ada","age":42,"active":true}"#);
        let name_key = TyrusString::literal("name");
        let age_key = TyrusString::literal("age");
        let active_key = TyrusString::literal("active");
        let mut name = TyrusString::null();
        let mut age = 0_i64;
        let mut active = false;

        unsafe {
            assert_eq!(
                tyrus_json_get_string(body.borrow(), name_key.borrow(), &mut name),
                0
            );
            assert_eq!(name.as_str(), "Ada");
            name.release();
            assert_eq!(
                tyrus_json_get_i64(body.borrow(), age_key.borrow(), &mut age),
                0
            );
            assert_eq!(age, 42);
            assert_eq!(
                tyrus_json_get_bool(body.borrow(), active_key.borrow(), &mut active),
                0
            );
            assert!(active);
        }
    }

    #[test]
    fn builds_flat_json_objects() {
        let id_key = TyrusString::literal("id");
        let active_key = TyrusString::literal("active");
        let id = TyrusString::literal("user-1");
        let builder = tyrus_json_builder_new();

        unsafe {
            assert_eq!(
                tyrus_json_builder_add_string(builder, id_key.borrow(), id.borrow()),
                0
            );
            assert_eq!(
                tyrus_json_builder_add_bool(builder, active_key.borrow(), true),
                0
            );
            let output = tyrus_json_builder_finish(builder);
            let output_text = text(&output).unwrap();
            assert!(output_text.contains("\"id\":\"user-1\""));
            assert!(output_text.contains("\"active\":true"));
            output.release();
            tyrus_json_builder_free(builder);
        }
    }

    #[test]
    fn preserves_decimal_json_numbers_without_f64_conversion() {
        let body = r#"{"amount":0.1000000000000000000000000000000001}"#;
        let amount_key = "amount";
        let mut value = TyrusDecimal {
            coefficient: 0,
            exponent: 0,
        };
        let mut status = -1;
        let document =
            unsafe { tyrus_json_document_parse(TyrusString::literal(body), &mut status) };
        assert_eq!(status, JSON_OK);
        let builder = tyrus_json_builder_new();

        unsafe {
            assert_eq!(
                tyrus_json_document_get_decimal(
                    document,
                    TyrusString::literal(amount_key),
                    &mut value
                ),
                JSON_OK
            );
            assert_eq!(
                value.coefficient,
                1_000_000_000_000_000_000_000_000_000_000_001
            );
            assert_eq!(value.exponent, -34);
            assert_eq!(
                tyrus_json_builder_add_decimal(builder, TyrusString::literal(amount_key), &value),
                JSON_OK
            );
            let output = tyrus_json_builder_finish(builder);
            assert_eq!(
                text(&output).unwrap(),
                r#"{"amount":1000000000000000000000000000000001e-34}"#
            );
            output.release();
            tyrus_json_builder_free(builder);
            tyrus_json_document_free(document);
        }
    }

    #[test]
    fn parses_a_document_once_and_checks_field_ranges() {
        let body = TyrusString::literal(
            r#"{"name":"Ada","active":true,"attempts":2147483647,"subjectId":18446744073709551615,"ratio":1.5}"#,
        );
        let name_key = TyrusString::literal("name");
        let active_key = TyrusString::literal("active");
        let attempts_key = TyrusString::literal("attempts");
        let subject_id_key = TyrusString::literal("subjectId");
        let ratio_key = TyrusString::literal("ratio");
        let mut status = -1;
        let document = unsafe { tyrus_json_document_parse(body.borrow(), &mut status) };
        assert_eq!(status, JSON_OK);
        assert!(!document.is_null());
        let mut name = TyrusString::null();
        let mut active = false;
        let mut attempts = 0_i32;
        let mut subject_id = 0_u64;
        let mut ratio = 0_f32;
        unsafe {
            assert_eq!(
                tyrus_json_document_get_string(document, name_key.borrow(), &mut name),
                JSON_OK
            );
            assert_eq!(
                tyrus_json_document_get_bool(document, active_key.borrow(), &mut active),
                JSON_OK
            );
            assert_eq!(
                tyrus_json_document_get_i32(document, attempts_key.borrow(), &mut attempts),
                JSON_OK
            );
            assert_eq!(
                tyrus_json_document_get_u64(document, subject_id_key.borrow(), &mut subject_id),
                JSON_OK
            );
            assert_eq!(
                tyrus_json_document_get_f32(document, ratio_key.borrow(), &mut ratio),
                JSON_OK
            );
            assert_eq!(name.as_str(), "Ada");
            assert!(active);
            assert_eq!(attempts, i32::MAX);
            assert_eq!(subject_id, u64::MAX);
            assert_eq!(ratio, 1.5);
            name.release();
            tyrus_json_document_free(document);
        }
    }

    #[test]
    fn rejects_invalid_documents_missing_fields_and_numeric_overflow() {
        let invalid = TyrusString::literal("[]");
        let mut status = -1;
        let document = unsafe { tyrus_json_document_parse(invalid.borrow(), &mut status) };
        assert!(document.is_null());
        assert_eq!(status, JSON_TYPE_ERROR);

        let body = TyrusString::literal(r#"{"value":2147483648}"#);
        let value_key = TyrusString::literal("value");
        let missing_key = TyrusString::literal("missing");
        let document = unsafe { tyrus_json_document_parse(body.borrow(), &mut status) };
        let mut value = 0_i32;
        unsafe {
            assert_eq!(
                tyrus_json_document_get_i32(document, value_key.borrow(), &mut value),
                JSON_TYPE_ERROR
            );
            assert_eq!(
                tyrus_json_document_get_i32(document, missing_key.borrow(), &mut value),
                JSON_MISSING
            );
            tyrus_json_document_free(document);
        }
    }
}
