//! Number parsing for WASM runtime.

use std::ffi::{c_char, CStr};

/// Parse a string as i64. Returns null on failure.
///
/// # Safety
/// `text` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_parse_i64(text: *const c_char) -> *mut i64 {
    let Ok(s) = (unsafe { CStr::from_ptr(text) }).to_str() else {
        return std::ptr::null_mut();
    };
    match s.trim().parse::<i64>() {
        Ok(v) => Box::into_raw(Box::new(v)),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Parse a string as i32. Returns null on failure.
///
/// # Safety
/// `text` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_parse_i32(text: *const c_char) -> *mut i32 {
    let Ok(s) = (unsafe { CStr::from_ptr(text) }).to_str() else {
        return std::ptr::null_mut();
    };
    match s.trim().parse::<i32>() {
        Ok(v) => Box::into_raw(Box::new(v)),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Parse a string as i16. Returns null on failure.
///
/// # Safety
/// `text` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_parse_i16(text: *const c_char) -> *mut i16 {
    let Ok(s) = (unsafe { CStr::from_ptr(text) }).to_str() else {
        return std::ptr::null_mut();
    };
    match s.trim().parse::<i16>() {
        Ok(v) => Box::into_raw(Box::new(v)),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Parse a string as i8. Returns null on failure.
///
/// # Safety
/// `text` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_parse_i8(text: *const c_char) -> *mut i8 {
    let Ok(s) = (unsafe { CStr::from_ptr(text) }).to_str() else {
        return std::ptr::null_mut();
    };
    match s.trim().parse::<i8>() {
        Ok(v) => Box::into_raw(Box::new(v)),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Parse a string as isize. Returns null on failure.
///
/// # Safety
/// `text` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_parse_isize(text: *const c_char) -> *mut isize {
    let Ok(s) = (unsafe { CStr::from_ptr(text) }).to_str() else {
        return std::ptr::null_mut();
    };
    match s.trim().parse::<isize>() {
        Ok(v) => Box::into_raw(Box::new(v)),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Parse a string as u64. Returns null on failure.
///
/// # Safety
/// `text` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_parse_u64(text: *const c_char) -> *mut u64 {
    let Ok(s) = (unsafe { CStr::from_ptr(text) }).to_str() else {
        return std::ptr::null_mut();
    };
    match s.trim().parse::<u64>() {
        Ok(v) => Box::into_raw(Box::new(v)),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Parse a string as u32. Returns null on failure.
///
/// # Safety
/// `text` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_parse_u32(text: *const c_char) -> *mut u32 {
    let Ok(s) = (unsafe { CStr::from_ptr(text) }).to_str() else {
        return std::ptr::null_mut();
    };
    match s.trim().parse::<u32>() {
        Ok(v) => Box::into_raw(Box::new(v)),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Parse a string as u16. Returns null on failure.
///
/// # Safety
/// `text` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_parse_u16(text: *const c_char) -> *mut u16 {
    let Ok(s) = (unsafe { CStr::from_ptr(text) }).to_str() else {
        return std::ptr::null_mut();
    };
    match s.trim().parse::<u16>() {
        Ok(v) => Box::into_raw(Box::new(v)),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Parse a string as u8. Returns null on failure.
///
/// # Safety
/// `text` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_parse_u8(text: *const c_char) -> *mut u8 {
    let Ok(s) = (unsafe { CStr::from_ptr(text) }).to_str() else {
        return std::ptr::null_mut();
    };
    match s.trim().parse::<u8>() {
        Ok(v) => Box::into_raw(Box::new(v)),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Parse a string as usize. Returns null on failure.
///
/// # Safety
/// `text` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_parse_usize(text: *const c_char) -> *mut usize {
    let Ok(s) = (unsafe { CStr::from_ptr(text) }).to_str() else {
        return std::ptr::null_mut();
    };
    match s.trim().parse::<usize>() {
        Ok(v) => Box::into_raw(Box::new(v)),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Parse leading characters as f64. Returns null on failure.
///
/// # Safety
/// `text` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_parse_f64_leading(text: *const c_char) -> *mut f64 {
    let Ok(s) = (unsafe { CStr::from_ptr(text) }).to_str() else {
        return std::ptr::null_mut();
    };
    let trimmed = s.trim_start();
    let len = trimmed
        .find(|c: char| {
            !c.is_ascii_digit() && c != '.' && c != '-' && c != '+' && c != 'e' && c != 'E'
        })
        .unwrap_or(trimmed.len());
    if len == 0 {
        return std::ptr::null_mut();
    }
    match trimmed[..len].parse::<f64>() {
        Ok(v) => Box::into_raw(Box::new(v)),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Parse the whole string as f64. Returns null on failure.
///
/// # Safety
/// `text` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_parse_f64_whole(text: *const c_char) -> *mut f64 {
    let Ok(s) = (unsafe { CStr::from_ptr(text) }).to_str() else {
        return std::ptr::null_mut();
    };
    match s.trim().parse::<f64>() {
        Ok(v) => Box::into_raw(Box::new(v)),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Parse leading characters as f32. Returns null on failure.
///
/// # Safety
/// `text` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_parse_f32_leading(text: *const c_char) -> *mut f32 {
    let Ok(s) = (unsafe { CStr::from_ptr(text) }).to_str() else {
        return std::ptr::null_mut();
    };
    let trimmed = s.trim_start();
    let len = trimmed
        .find(|c: char| {
            !c.is_ascii_digit() && c != '.' && c != '-' && c != '+' && c != 'e' && c != 'E'
        })
        .unwrap_or(trimmed.len());
    if len == 0 {
        return std::ptr::null_mut();
    }
    match trimmed[..len].parse::<f32>() {
        Ok(v) => Box::into_raw(Box::new(v)),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Parse the whole string as f32. Returns null on failure.
///
/// # Safety
/// `text` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_parse_f32_whole(text: *const c_char) -> *mut f32 {
    let Ok(s) = (unsafe { CStr::from_ptr(text) }).to_str() else {
        return std::ptr::null_mut();
    };
    match s.trim().parse::<f32>() {
        Ok(v) => Box::into_raw(Box::new(v)),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Parse a string as i128. Returns null on failure.
///
/// # Safety
/// `text` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_parse_i128(text: *const c_char) -> *mut i128 {
    let Ok(s) = (unsafe { CStr::from_ptr(text) }).to_str() else {
        return std::ptr::null_mut();
    };
    match s.trim().parse::<i128>() {
        Ok(v) => Box::into_raw(Box::new(v)),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Parse a string as u128. Returns null on failure.
///
/// # Safety
/// `text` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_parse_u128(text: *const c_char) -> *mut u128 {
    let Ok(s) = (unsafe { CStr::from_ptr(text) }).to_str() else {
        return std::ptr::null_mut();
    };
    match s.trim().parse::<u128>() {
        Ok(v) => Box::into_raw(Box::new(v)),
        Err(_) => std::ptr::null_mut(),
    }
}
