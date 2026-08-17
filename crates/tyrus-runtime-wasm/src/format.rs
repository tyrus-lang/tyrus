//! Number formatting for WASM runtime.

use crate::types::alloc_c_string;
use std::ffi::c_char;

/// Format an f64 to its string representation.
/// Whole finite numbers get `.1` suffix (e.g. `5.0` → `"5.0"`).
#[no_mangle]
pub extern "C" fn tyrus_format_f64(value: f64) -> *mut c_char {
    let formatted = if value.is_finite() && value == value.trunc() {
        format!("{value:.1}")
    } else {
        format!("{value}")
    };
    alloc_c_string(&formatted)
}

/// Format an f32 to its string representation.
/// Uses f32 formatting directly (not widened to f64) to avoid artifacts.
#[no_mangle]
pub extern "C" fn tyrus_format_f32(value: f32) -> *mut c_char {
    let formatted = if value.is_finite() && value == value.trunc() {
        format!("{value:.1}")
    } else {
        format!("{value}")
    };
    alloc_c_string(&formatted)
}

/// Format an f128 (represented as low/high u64) to string.
///
/// # Safety
/// Low and high u64 together form the f128 bits.
#[no_mangle]
pub unsafe extern "C" fn tyrus_format_f128(_low: u64, high: u64) -> *mut c_char {
    // f128 not stable in stable Rust — approximate via f64 for display.
    let value = f64::from_bits(high);
    let formatted = if value.is_finite() && value == value.trunc() {
        format!("{value:.1}")
    } else {
        format!("{value}")
    };
    alloc_c_string(&formatted)
}

/// Format an i128 to string.
#[no_mangle]
pub extern "C" fn tyrus_format_i128(value: i128) -> *mut c_char {
    alloc_c_string(&value.to_string())
}

/// Format a u128 to string.
#[no_mangle]
pub extern "C" fn tyrus_format_u128(value: u128) -> *mut c_char {
    alloc_c_string(&value.to_string())
}

/// Format an f64 with a specific number of decimal places.
#[no_mangle]
pub extern "C" fn tyrus_format_f64_precision(value: f64, precision: u32) -> *mut c_char {
    alloc_c_string(&format!("{value:.*}", precision as usize))
}

/// Format an i128 with zero-padding to `width`.
#[no_mangle]
pub extern "C" fn tyrus_format_i128_padded(value: i128, width: u32) -> *mut c_char {
    alloc_c_string(&format!("{value:0width$}", width = width as usize))
}

/// Format a u128 with zero-padding to `width`.
#[no_mangle]
pub extern "C" fn tyrus_format_u128_padded(value: u128, width: u32) -> *mut c_char {
    alloc_c_string(&format!("{value:0width$}", width = width as usize))
}

/// Format a Unicode code point as a single-character string.
#[no_mangle]
pub extern "C" fn tyrus_format_char(value: u32) -> *mut c_char {
    match char::from_u32(value) {
        Some(ch) => {
            let mut buf = [0u8; 4];
            let s = ch.encode_utf8(&mut buf);
            alloc_c_string(s)
        }
        None => alloc_c_string(""),
    }
}

/// Returns 1 if the code point is valid, 0 otherwise.
#[no_mangle]
pub extern "C" fn tyrus_char_is_valid(value: u32) -> bool {
    char::from_u32(value).is_some()
}
