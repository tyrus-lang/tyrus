//! String operations for WASM runtime.

use crate::types::{alloc_c_string, text};
use std::ffi::c_char;

/// Returns the number of Unicode code points (char count), not byte length.
///
/// # Safety
/// `s` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_len(s: *const c_char) -> i64 {
    let Ok(t) = text(s) else {
        return -1;
    };
    tyrus_validators::char_count(&t) as i64
}

/// Returns 1 if the string is not blank, 0 otherwise.
///
/// # Safety
/// `s` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_not_blank(s: *const c_char) -> i64 {
    let Ok(t) = text(s) else {
        return 0;
    };
    i64::from(tyrus_validators::is_not_blank(&t))
}

/// Returns 1 if the string is trimmed, 0 otherwise.
///
/// # Safety
/// `s` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_is_trimmed(s: *const c_char) -> i64 {
    let Ok(t) = text(s) else {
        return 0;
    };
    i64::from(tyrus_validators::is_trimmed(&t))
}

/// Returns 1 if the string is lowercase, 0 otherwise.
///
/// # Safety
/// `s` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_is_lowercase(s: *const c_char) -> i64 {
    let Ok(t) = text(s) else {
        return 0;
    };
    i64::from(t.chars().all(|c| !c.is_alphabetic() || c.is_lowercase()))
}

/// Returns 1 if the string is uppercase, 0 otherwise.
///
/// # Safety
/// `s` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_is_uppercase(s: *const c_char) -> i64 {
    let Ok(t) = text(s) else {
        return 0;
    };
    i64::from(t.chars().all(|c| !c.is_alphabetic() || c.is_uppercase()))
}

/// Returns the character at the given index (Unicode code point index).
///
/// # Safety
/// `s` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_char_at(s: *const c_char, index: i64) -> *mut c_char {
    let Ok(t) = text(s) else {
        return std::ptr::null_mut();
    };
    let count = tyrus_validators::char_count(&t);
    let resolved = if index < 0 {
        (count as i64 + index) as usize
    } else {
        index as usize
    };
    if resolved >= count {
        return std::ptr::null_mut();
    }
    let byte_offset = tyrus_validators::char_byte_offset(&t, resolved);
    let ch = t[byte_offset..].chars().next().unwrap_or('\0');
    let mut buf = [0u8; 4];
    let s = ch.encode_utf8(&mut buf);
    alloc_c_string(s)
}

/// Returns the Unicode code point (as i32) at the given index.
///
/// # Safety
/// `s` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_char_code_at(s: *const c_char, index: i64) -> i32 {
    let Ok(t) = text(s) else {
        return -1;
    };
    let count = tyrus_validators::char_count(&t);
    let resolved = if index < 0 {
        (count as i64 + index) as usize
    } else {
        index as usize
    };
    if resolved >= count {
        return -1;
    }
    let byte_offset = tyrus_validators::char_byte_offset(&t, resolved);
    t[byte_offset..].chars().next().unwrap_or('\0') as i32
}

/// Returns 1 if `s` contains `search`, 0 otherwise.
///
/// # Safety
/// Both pointers must be valid NUL-terminated C strings.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_includes(s: *const c_char, search: *const c_char) -> i64 {
    let Ok(haystack) = text(s) else {
        return 0;
    };
    let Ok(needle) = text(search) else {
        return 0;
    };
    i64::from(haystack.contains(&*needle))
}

/// Returns 1 if `s` starts with `prefix`, 0 otherwise.
///
/// # Safety
/// Both pointers must be valid NUL-terminated C strings.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_starts_with(s: *const c_char, prefix: *const c_char) -> i64 {
    let Ok(t) = text(s) else {
        return 0;
    };
    let Ok(p) = text(prefix) else {
        return 0;
    };
    i64::from(t.starts_with(&*p))
}

/// Returns 1 if `s` ends with `suffix`, 0 otherwise.
///
/// # Safety
/// Both pointers must be valid NUL-terminated C strings.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_ends_with(s: *const c_char, suffix: *const c_char) -> i64 {
    let Ok(t) = text(s) else {
        return 0;
    };
    let Ok(sfx) = text(suffix) else {
        return 0;
    };
    i64::from(t.ends_with(&*sfx))
}

/// Returns the index of the first occurrence of `search` in `s`, or -1.
///
/// # Safety
/// Both pointers must be valid NUL-terminated C strings.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_index_of(s: *const c_char, search: *const c_char) -> i64 {
    let Ok(haystack) = text(s) else {
        return -1;
    };
    let Ok(needle) = text(search) else {
        return -1;
    };
    match haystack.find(&*needle) {
        Some(byte_pos) => {
            let char_pos = haystack[..byte_pos].chars().count() as i64;
            char_pos
        }
        None => -1,
    }
}

/// Returns the index of the last occurrence of `search` in `s`, or -1.
///
/// # Safety
/// Both pointers must be valid NUL-terminated C strings.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_last_index_of(
    s: *const c_char,
    search: *const c_char,
) -> i64 {
    let Ok(haystack) = text(s) else {
        return -1;
    };
    let Ok(needle) = text(search) else {
        return -1;
    };
    match haystack.rfind(&*needle) {
        Some(byte_pos) => {
            let char_pos = haystack[..byte_pos].chars().count() as i64;
            char_pos
        }
        None => -1,
    }
}

/// Returns the lowercased copy of `s`.
///
/// # Safety
/// `s` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_to_lower(s: *const c_char) -> *mut c_char {
    let Ok(t) = text(s) else {
        return std::ptr::null_mut();
    };
    alloc_c_string(&t.to_lowercase())
}

/// Returns the uppercased copy of `s`.
///
/// # Safety
/// `s` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_to_upper(s: *const c_char) -> *mut c_char {
    let Ok(t) = text(s) else {
        return std::ptr::null_mut();
    };
    alloc_c_string(&t.to_uppercase())
}

/// Returns a trimmed copy of `s`.
///
/// # Safety
/// `s` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_trim(s: *const c_char) -> *mut c_char {
    let Ok(t) = text(s) else {
        return std::ptr::null_mut();
    };
    alloc_c_string(t.trim())
}

/// Returns a trim_end copy of `s`.
///
/// # Safety
/// `s` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_trim_end(s: *const c_char) -> *mut c_char {
    let Ok(t) = text(s) else {
        return std::ptr::null_mut();
    };
    alloc_c_string(t.trim_end())
}

/// Returns a trim_start copy of `s`.
///
/// # Safety
/// `s` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_trim_start(s: *const c_char) -> *mut c_char {
    let Ok(t) = text(s) else {
        return std::ptr::null_mut();
    };
    alloc_c_string(t.trim_start())
}

/// Returns a repeated copy of `s` `count` times.
///
/// # Safety
/// `s` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_repeat(s: *const c_char, count: i64) -> *mut c_char {
    let Ok(t) = text(s) else {
        return std::ptr::null_mut();
    };
    if count < 0 {
        return std::ptr::null_mut();
    }
    let repeated: String = t.repeat(count as usize);
    alloc_c_string(&repeated)
}

/// Concatenates `a` and `b` into a new string.
///
/// # Safety
/// Both pointers must be valid NUL-terminated C strings.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_concat(a: *const c_char, b: *const c_char) -> *mut c_char {
    let Ok(s1) = text(a) else {
        return std::ptr::null_mut();
    };
    let Ok(s2) = text(b) else {
        return std::ptr::null_mut();
    };
    let result = format!("{s1}{s2}");
    alloc_c_string(&result)
}

/// Returns the byte length of the string.
///
/// # Safety
/// `s` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_byte_length(s: *const c_char) -> i64 {
    let Ok(t) = text(s) else {
        return -1;
    };
    t.len() as i64
}
