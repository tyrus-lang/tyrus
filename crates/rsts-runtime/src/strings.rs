//! Native string operations exposed through C ABI.
//!
//! All functions take C strings (`*const c_char`) and return heap-allocated
//! C strings where applicable. The caller owns the returned memory.

use super::*;

fn text(value: *const c_char) -> Result<String, ()> {
    if value.is_null() {
        return Err(());
    }
    unsafe { CStr::from_ptr(value) }
        .to_str()
        .map(str::to_owned)
        .map_err(|_| ())
}

fn alloc_string(value: &str) -> *mut c_char {
    CString::new(value).map_or(std::ptr::null_mut(), CString::into_raw)
}

fn normalize_index(index: i64, length: i64) -> i64 {
    if index < 0 {
        (length + index).max(0)
    } else {
        index.min(length)
    }
}

fn clamp_byte_index(index: i64, len: usize) -> usize {
    if index < 0 {
        0
    } else {
        (index as usize).min(len)
    }
}

/// Format a float for display: shortest round-tripping representation, but
/// keeping a trailing `.0` for integral values (so `1.0` prints as `1.0`,
/// not `1` or `1.000000`). Returns a heap C string owned by the caller.
#[no_mangle]
pub extern "C" fn rsts_format_f64(value: f64) -> *mut c_char {
    let formatted = if value.is_finite() && value == value.trunc() {
        format!("{value:.1}")
    } else {
        format!("{value}")
    };
    alloc_string(&formatted)
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_char_at(s: *const c_char, index: i64) -> *mut c_char {
    let Ok(text) = text(s) else {
        return std::ptr::null_mut();
    };
    if text.is_empty() {
        return alloc_string("");
    }
    let index = normalize_index(index, text.len() as i64) as usize;
    if index >= text.len() {
        return alloc_string("");
    }
    let ch = text[index..].chars().next().unwrap_or('\0');
    alloc_string(&ch.to_string())
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_char_code_at(s: *const c_char, index: i64) -> i32 {
    let Ok(text) = text(s) else {
        return -1;
    };
    if text.is_empty() {
        return -1;
    }
    let index = normalize_index(index, text.len() as i64) as usize;
    if index >= text.len() {
        return -1;
    }
    text[index..].chars().next().map(|c| c as i32).unwrap_or(-1)
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_includes(s: *const c_char, search: *const c_char) -> i64 {
    let (Ok(text), Ok(search)) = (text(s), text(search)) else {
        return 0;
    };
    i64::from(text.contains(&search))
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_starts_with(s: *const c_char, search: *const c_char) -> i64 {
    let (Ok(text), Ok(search)) = (text(s), text(search)) else {
        return 0;
    };
    i64::from(text.starts_with(&search))
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_ends_with(s: *const c_char, search: *const c_char) -> i64 {
    let (Ok(text), Ok(search)) = (text(s), text(search)) else {
        return 0;
    };
    i64::from(text.ends_with(&search))
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_index_of(
    s: *const c_char,
    search: *const c_char,
    from_index: i64,
) -> i64 {
    let (Ok(text), Ok(search)) = (text(s), text(search)) else {
        return -1;
    };
    if search.is_empty() {
        return clamp_byte_index(from_index, text.len()) as i64;
    }
    let from = from_index.max(0) as usize;
    if from >= text.len() {
        return -1;
    }
    text[from..]
        .find(&search)
        .map(|i| (i + from) as i64)
        .unwrap_or(-1)
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_last_index_of(
    s: *const c_char,
    search: *const c_char,
    from_index: i64,
) -> i64 {
    let (Ok(text), Ok(search)) = (text(s), text(search)) else {
        return -1;
    };
    if search.is_empty() {
        return clamp_byte_index(from_index, text.len()) as i64;
    }
    let len = text.len();
    let from = if from_index < 0 || from_index as usize >= len {
        len
    } else {
        (from_index as usize)
            .min(len - search.len())
            .saturating_add(search.len())
    };
    if from < search.len() {
        return -1;
    }
    text[..from].rfind(&search).map(|i| i as i64).unwrap_or(-1)
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_slice(s: *const c_char, start: i64, end: i64) -> *mut c_char {
    let Ok(text) = text(s) else {
        return std::ptr::null_mut();
    };
    let len = text.len() as i64;
    let start = normalize_index(start, len) as usize;
    let end = if end < 0 {
        (len + end).max(0) as usize
    } else {
        (end as usize).min(text.len())
    };
    if start >= end || start >= text.len() {
        return alloc_string("");
    }
    alloc_string(&text[start..end])
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_substring(
    s: *const c_char,
    start: i64,
    end: i64,
) -> *mut c_char {
    let Ok(text) = text(s) else {
        return std::ptr::null_mut();
    };
    let len = text.len() as i64;
    let start = start.max(0).min(len) as usize;
    let end = if end < 0 {
        0
    } else {
        (end as usize).min(text.len())
    };
    let (start, end) = if start > end {
        (end, start)
    } else {
        (start, end)
    };
    if start >= text.len() || start >= end {
        return alloc_string("");
    }
    alloc_string(&text[start..end])
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_trim(s: *const c_char) -> *mut c_char {
    let Ok(text) = text(s) else {
        return std::ptr::null_mut();
    };
    alloc_string(text.trim())
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_trim_start(s: *const c_char) -> *mut c_char {
    let Ok(text) = text(s) else {
        return std::ptr::null_mut();
    };
    alloc_string(text.trim_start())
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_trim_end(s: *const c_char) -> *mut c_char {
    let Ok(text) = text(s) else {
        return std::ptr::null_mut();
    };
    alloc_string(text.trim_end())
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_to_lower(s: *const c_char) -> *mut c_char {
    let Ok(text) = text(s) else {
        return std::ptr::null_mut();
    };
    alloc_string(&text.to_lowercase())
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_to_upper(s: *const c_char) -> *mut c_char {
    let Ok(text) = text(s) else {
        return std::ptr::null_mut();
    };
    alloc_string(&text.to_uppercase())
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_replace(
    s: *const c_char,
    search: *const c_char,
    replacement: *const c_char,
) -> *mut c_char {
    let (Ok(text), Ok(search), Ok(replacement)) = (text(s), text(search), text(replacement)) else {
        return std::ptr::null_mut();
    };
    alloc_string(&text.replacen(&search, &replacement, 1))
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_repeat(s: *const c_char, count: i64) -> *mut c_char {
    let Ok(text) = text(s) else {
        return std::ptr::null_mut();
    };
    let count = count.max(0) as usize;
    if count == 0 || text.is_empty() {
        return alloc_string("");
    }
    alloc_string(&text.repeat(count))
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_pad_start(
    s: *const c_char,
    target_length: i64,
    pad_string: *const c_char,
) -> *mut c_char {
    let (Ok(text), Ok(pad)) = (text(s), text(pad_string)) else {
        return std::ptr::null_mut();
    };
    let target = target_length.max(0) as usize;
    if text.len() >= target || pad.is_empty() {
        return alloc_string(&text);
    }
    let needed = target - text.len();
    let padding = pad.repeat(needed / pad.len() + 1);
    alloc_string(&format!("{}{text}", &padding[..needed]))
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_pad_end(
    s: *const c_char,
    target_length: i64,
    pad_string: *const c_char,
) -> *mut c_char {
    let (Ok(text), Ok(pad)) = (text(s), text(pad_string)) else {
        return std::ptr::null_mut();
    };
    let target = target_length.max(0) as usize;
    if text.len() >= target || pad.is_empty() {
        return alloc_string(&text);
    }
    let needed = target - text.len();
    let padding = pad.repeat(needed / pad.len() + 1);
    alloc_string(&format!("{text}{}", &padding[..needed]))
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_concat(s: *const c_char, other: *const c_char) -> *mut c_char {
    let (Ok(text), Ok(other)) = (text(s), text(other)) else {
        return std::ptr::null_mut();
    };
    let mut result = text;
    result.push_str(&other);
    alloc_string(&result)
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_split(
    s: *const c_char,
    separator: *const c_char,
    out_array: *mut RstsArray,
) {
    let set_empty = |arr: *mut RstsArray| {
        if !arr.is_null() {
            unsafe {
                (*arr).data = std::ptr::null_mut();
                (*arr).length = 0;
                (*arr).capacity = 0;
            }
        }
    };
    let (Ok(text), Ok(separator)) = (text(s), text(separator)) else {
        return set_empty(out_array);
    };
    let parts: Vec<&str> = if separator.is_empty() {
        text.split("").filter(|s| !s.is_empty()).collect()
    } else {
        text.split(&separator).collect()
    };
    let count = parts.len();
    if count == 0 {
        return set_empty(out_array);
    }
    let mut data: Vec<*const c_char> = Vec::with_capacity(count);
    for part in parts {
        data.push(alloc_string(part) as *const c_char);
    }
    let ptr = data.as_mut_ptr();
    let len = data.len() as i64;
    let cap = data.capacity() as i64;
    std::mem::forget(data);
    unsafe {
        (*out_array).data = ptr as *mut u8;
        (*out_array).length = len;
        (*out_array).capacity = cap;
    }
}
