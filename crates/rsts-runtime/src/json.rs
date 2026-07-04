//! JSON helpers used by generated HTTP schema wrappers.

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

unsafe fn write_out<T: Copy>(out: *mut T, value: T) -> i32 {
    if out.is_null() {
        return JSON_INVALID;
    }
    *out = value;
    JSON_OK
}

#[no_mangle]
pub unsafe extern "C" fn rsts_json_get_string(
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
pub unsafe extern "C" fn rsts_json_get_bool(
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
pub unsafe extern "C" fn rsts_json_get_i64(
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
pub unsafe extern "C" fn rsts_json_get_u64(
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
pub unsafe extern "C" fn rsts_json_get_f64(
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

#[repr(C)]
pub struct RstsJsonBuilder {
    object: serde_json::Map<String, Value>,
}

#[no_mangle]
pub extern "C" fn rsts_json_builder_new() -> *mut RstsJsonBuilder {
    Box::into_raw(Box::new(RstsJsonBuilder {
        object: serde_json::Map::new(),
    }))
}

#[no_mangle]
pub unsafe extern "C" fn rsts_json_builder_free(builder: *mut RstsJsonBuilder) {
    if !builder.is_null() {
        drop(Box::from_raw(builder));
    }
}

unsafe fn builder_and_key<'a>(
    builder: *mut RstsJsonBuilder,
    key: *const c_char,
) -> Option<(&'a mut RstsJsonBuilder, String)> {
    Some((builder.as_mut()?, text(key).ok()?))
}

#[no_mangle]
pub unsafe extern "C" fn rsts_json_builder_add_string(
    builder: *mut RstsJsonBuilder,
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
pub unsafe extern "C" fn rsts_json_builder_add_bool(
    builder: *mut RstsJsonBuilder,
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
pub unsafe extern "C" fn rsts_json_builder_add_i64(
    builder: *mut RstsJsonBuilder,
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
pub unsafe extern "C" fn rsts_json_builder_add_u64(
    builder: *mut RstsJsonBuilder,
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
pub unsafe extern "C" fn rsts_json_builder_add_f64(
    builder: *mut RstsJsonBuilder,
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
pub unsafe extern "C" fn rsts_json_builder_finish(builder: *mut RstsJsonBuilder) -> *const c_char {
    let Some(builder) = builder.as_ref() else {
        return ptr::null();
    };
    match CString::new(Value::Object(builder.object.clone()).to_string()) {
        Ok(value) => value.into_raw(),
        Err(_) => ptr::null(),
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
                rsts_json_get_string(body.as_ptr(), name_key.as_ptr(), &mut name),
                0
            );
            assert_eq!(text(name).unwrap(), "Ada");
            assert_eq!(
                rsts_json_get_i64(body.as_ptr(), age_key.as_ptr(), &mut age),
                0
            );
            assert_eq!(age, 42);
            assert_eq!(
                rsts_json_get_bool(body.as_ptr(), active_key.as_ptr(), &mut active),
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
        let builder = rsts_json_builder_new();

        unsafe {
            assert_eq!(
                rsts_json_builder_add_string(builder, id_key.as_ptr(), id.as_ptr()),
                0
            );
            assert_eq!(
                rsts_json_builder_add_bool(builder, active_key.as_ptr(), true),
                0
            );
            let output = rsts_json_builder_finish(builder);
            let output = text(output).unwrap();
            assert!(output.contains("\"id\":\"user-1\""));
            assert!(output.contains("\"active\":true"));
            rsts_json_builder_free(builder);
        }
    }
}
