//! Native UTF-8 and UTF-16 conversion for `tyrus:encoding`.

use super::*;
use std::cell::Cell;
use std::ffi::CStr;
use std::ptr;
use tyrus_string::TyrusString;

extern "C" {
    fn malloc(size: usize) -> *mut c_void;
}

const MAX_ENCODING_INPUT_BYTES: usize = 64 * 1024 * 1024;

#[repr(C)]
pub struct EncodingErrorTaken {
    pub code: TyrusString,
    pub message: TyrusString,
}

thread_local! {
    static LAST_ENCODING_ERROR: Cell<Option<(&'static CStr, &'static CStr)>> = const { Cell::new(None) };
}

fn set_encoding_error(code: &'static CStr, message: &'static CStr) {
    LAST_ENCODING_ERROR.with(|slot| slot.set(Some((code, message))));
}

macro_rules! encoding_error {
    ($code:expr, $message:expr, $fallback:expr) => {{
        set_encoding_error($code, $message);
        return $fallback;
    }};
}

#[no_mangle]
pub extern "C" fn tyrus_encoding_clear_error() {
    LAST_ENCODING_ERROR.with(|slot| slot.set(None));
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_take_error(out: *mut EncodingErrorTaken) {
    LAST_ENCODING_ERROR.with(|slot| {
        if let Some((code, message)) = slot.take() {
            if let Some(out) = unsafe { out.as_mut() } {
                out.code = TyrusString::literal(code.to_str().expect("a static error code is UTF-8"));
                out.message = TyrusString::literal(message.to_str().expect("a static error message is UTF-8"));
            }
        }
    });
}

unsafe fn input_slice<'a, T>(data: *const T, length: usize) -> Result<&'a [T], ()> {
    let bytes = length.checked_mul(std::mem::size_of::<T>()).ok_or(())?;
    if bytes > MAX_ENCODING_INPUT_BYTES || (length > 0 && data.is_null()) {
        return Err(());
    }
    Ok(if length == 0 { &[] } else { unsafe { std::slice::from_raw_parts(data, length) } })
}

unsafe fn write_array<T: Copy>(out: *mut TyrusArray, values: &[T]) -> Result<(), ()> {
    let Some(out) = (unsafe { out.as_mut() }) else {
        return Err(());
    };
    if values.is_empty() {
        *out = TyrusArray { data: ptr::null_mut(), length: 0, capacity: 0 };
        return Ok(());
    }
    let bytes = values.len().checked_mul(std::mem::size_of::<T>()).ok_or(())?;
    let allocation = unsafe { malloc(bytes) }.cast::<T>();
    if allocation.is_null() {
        return Err(());
    }
    unsafe { ptr::copy_nonoverlapping(values.as_ptr(), allocation, values.len()) };
    *out = TyrusArray { data: allocation.cast(), length: values.len(), capacity: values.len() };
    Ok(())
}

unsafe fn input_string(value: &TyrusString) -> Result<&str, ()> {
    if value.is_null() || unsafe { value.as_str() }.len() > MAX_ENCODING_INPUT_BYTES {
        return Err(());
    }
    Ok(unsafe { value.as_str() })
}

fn utf16_from_bytes(bytes: &[u8], little_endian: bool) -> Result<Vec<u16>, ()> {
    if bytes.len() % 2 != 0 {
        return Err(());
    }
    Ok(bytes.chunks_exact(2).map(|pair| if little_endian { u16::from_le_bytes([pair[0], pair[1]]) } else { u16::from_be_bytes([pair[0], pair[1]]) }).collect())
}

fn decode_utf16(units: &[u16], lossy: bool) -> Result<String, ()> {
    let decoded = std::char::decode_utf16(units.iter().copied());
    if lossy {
        Ok(decoded.map(|value| value.unwrap_or(char::REPLACEMENT_CHARACTER)).collect())
    } else {
        decoded.collect::<Result<String, _>>().map_err(|_| ())
    }
}

fn encoding_string(value: Result<String, ()>) -> TyrusString {
    match value {
        Ok(value) => crate::strings::alloc_string(&value),
        Err(()) => {
            set_encoding_error(c"ERR_ENCODING_INVALID_UTF16", c"input is not valid UTF-16");
            TyrusString::null()
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_utf8_encode(value: TyrusString, out: *mut TyrusArray) {
    let Ok(value) = (unsafe { input_string(&value) }) else {
        encoding_error!(c"ERR_ENCODING_INVALID_INPUT", c"input string is invalid", ());
    };
    if unsafe { write_array(out, value.as_bytes()) }.is_err() {
        encoding_error!(c"ERR_ENCODING_ALLOCATION_FAILED", c"could not allocate encoded bytes", ());
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_utf8_decode(data: *const u8, length: usize) -> TyrusString {
    let Ok(bytes) = (unsafe { input_slice(data, length) }) else {
        encoding_error!(c"ERR_ENCODING_INVALID_INPUT", c"input bytes are invalid", TyrusString::null());
    };
    match std::str::from_utf8(bytes) {
        Ok(text) => crate::strings::alloc_string(text),
        Err(_) => encoding_error!(c"ERR_ENCODING_INVALID_UTF8", c"input is not valid UTF-8", TyrusString::null()),
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_utf8_decode_lossy(data: *const u8, length: usize) -> TyrusString {
    let Ok(bytes) = (unsafe { input_slice(data, length) }) else {
        encoding_error!(c"ERR_ENCODING_INVALID_INPUT", c"input bytes are invalid", TyrusString::null());
    };
    crate::strings::alloc_string(&String::from_utf8_lossy(bytes))
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_utf16_encode(value: TyrusString, out: *mut TyrusArray) {
    let Ok(value) = (unsafe { input_string(&value) }) else {
        encoding_error!(c"ERR_ENCODING_INVALID_INPUT", c"input string is invalid", ());
    };
    let units: Vec<u16> = value.encode_utf16().collect();
    if unsafe { write_array(out, &units) }.is_err() {
        encoding_error!(c"ERR_ENCODING_ALLOCATION_FAILED", c"could not allocate UTF-16 units", ());
    }
}

unsafe fn encode_utf16_bytes(value: TyrusString, out: *mut TyrusArray, little_endian: bool) {
    let Ok(value) = (unsafe { input_string(&value) }) else {
        encoding_error!(c"ERR_ENCODING_INVALID_INPUT", c"input string is invalid", ());
    };
    let bytes: Vec<u8> = value.encode_utf16().flat_map(|unit| if little_endian { unit.to_le_bytes() } else { unit.to_be_bytes() }).collect();
    if unsafe { write_array(out, &bytes) }.is_err() {
        encoding_error!(c"ERR_ENCODING_ALLOCATION_FAILED", c"could not allocate UTF-16 bytes", ());
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_utf16_encode_le(value: TyrusString, out: *mut TyrusArray) { unsafe { encode_utf16_bytes(value, out, true) } }

#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_utf16_encode_be(value: TyrusString, out: *mut TyrusArray) { unsafe { encode_utf16_bytes(value, out, false) } }

unsafe fn decode_utf16_units(data: *const u16, length: usize, lossy: bool) -> TyrusString {
    let Ok(units) = (unsafe { input_slice(data, length) }) else {
        encoding_error!(c"ERR_ENCODING_INVALID_INPUT", c"input UTF-16 units are invalid", TyrusString::null());
    };
    encoding_string(decode_utf16(units, lossy))
}

unsafe fn decode_utf16_bytes(data: *const u8, length: usize, little_endian: bool, lossy: bool) -> TyrusString {
    let Ok(bytes) = (unsafe { input_slice(data, length) }) else {
        encoding_error!(c"ERR_ENCODING_INVALID_INPUT", c"input bytes are invalid", TyrusString::null());
    };
    encoding_string(utf16_from_bytes(bytes, little_endian).and_then(|units| decode_utf16(&units, lossy)))
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_utf16_decode(data: *const u16, length: usize) -> TyrusString { unsafe { decode_utf16_units(data, length, false) } }
#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_utf16_decode_lossy(data: *const u16, length: usize) -> TyrusString { unsafe { decode_utf16_units(data, length, true) } }
#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_utf16_decode_le(data: *const u8, length: usize) -> TyrusString { unsafe { decode_utf16_bytes(data, length, true, false) } }
#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_utf16_decode_le_lossy(data: *const u8, length: usize) -> TyrusString { unsafe { decode_utf16_bytes(data, length, true, true) } }
#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_utf16_decode_be(data: *const u8, length: usize) -> TyrusString { unsafe { decode_utf16_bytes(data, length, false, false) } }
#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_utf16_decode_be_lossy(data: *const u8, length: usize) -> TyrusString { unsafe { decode_utf16_bytes(data, length, false, true) } }
