//! String operations for WASM runtime.

use crate::types::{alloc_c_string, realloc, text, TyrusArray};
use std::ffi::c_char;
use std::ptr;
use tyrus_validators::{char_byte_offset, char_count, char_index_at_byte, normalize_char_index};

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

/// Same rule as the native runtime's `clamp_byte_index`: a negative index
/// means the start, anything past the end means the end.
fn clamp_char_index(index: i64, count: usize) -> usize {
    if index < 0 {
        0
    } else {
        (index as usize).min(count)
    }
}

/// Returns the index of the first occurrence of `search` at or after
/// `from_index`, or -1.
///
/// # Safety
/// Both pointers must be valid NUL-terminated C strings.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_index_of(
    s: *const c_char,
    search: *const c_char,
    from_index: i64,
) -> i64 {
    let (Ok(haystack), Ok(needle)) = (text(s), text(search)) else {
        return -1;
    };
    let count = char_count(&haystack);
    if needle.is_empty() {
        return clamp_char_index(from_index, count) as i64;
    }
    let from = from_index.max(0) as usize;
    if from >= count {
        return -1;
    }
    let from = char_byte_offset(&haystack, from);
    haystack[from..]
        .find(&*needle)
        .map(|offset| char_index_at_byte(&haystack, offset + from))
        .unwrap_or(-1)
}

/// Returns the index of the last occurrence of `search` starting at or before
/// `from_index`, or -1.
///
/// # Safety
/// Both pointers must be valid NUL-terminated C strings.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_last_index_of(
    s: *const c_char,
    search: *const c_char,
    from_index: i64,
) -> i64 {
    let (Ok(haystack), Ok(needle)) = (text(s), text(search)) else {
        return -1;
    };
    let count = char_count(&haystack);
    if needle.is_empty() {
        return clamp_char_index(from_index, count) as i64;
    }
    // `from_index` is the last character position the match may *start* at, so
    // the search window ends `needle` bytes after it.
    let from = if from_index < 0 || from_index as usize >= count {
        haystack.len()
    } else {
        char_byte_offset(&haystack, from_index as usize).saturating_add(needle.len())
    };
    let from = from.min(haystack.len());
    if from < needle.len() {
        return -1;
    }
    haystack[..from]
        .rfind(&*needle)
        .map(|offset| char_index_at_byte(&haystack, offset))
        .unwrap_or(-1)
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

/// Returns the substring `[start, end)` (character indexes, negative counts
/// from the end, clamped to bounds). Empty string on an inverted/degenerate
/// range.
///
/// # Safety
/// `s` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_slice(s: *const c_char, start: i64, end: i64) -> *mut c_char {
    let Ok(t) = text(s) else {
        return ptr::null_mut();
    };
    let count = char_count(&t);
    let start = normalize_char_index(start, count);
    let end = normalize_char_index(end, count);
    if start >= end || start >= count {
        return alloc_c_string("");
    }
    let start = char_byte_offset(&t, start);
    let end = char_byte_offset(&t, end);
    alloc_c_string(&t[start..end])
}

/// Returns the substring `[start, end)` (character indexes). Unlike `slice`,
/// negative indexes clamp to 0 and an inverted range is swapped rather than
/// treated as empty, matching `String.prototype.substring` semantics.
///
/// # Safety
/// `s` must be a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_substring(
    s: *const c_char,
    start: i64,
    end: i64,
) -> *mut c_char {
    let Ok(t) = text(s) else {
        return ptr::null_mut();
    };
    let count = char_count(&t);
    let start = start.max(0).min(count as i64) as usize;
    let end = if end < 0 {
        0
    } else {
        (end as usize).min(count)
    };
    let (start, end) = if start > end {
        (end, start)
    } else {
        (start, end)
    };
    if start >= count || start >= end {
        return alloc_c_string("");
    }
    let start = char_byte_offset(&t, start);
    let end = char_byte_offset(&t, end);
    alloc_c_string(&t[start..end])
}

/// Replaces the first occurrence of `search` in `s` with `replacement`.
///
/// # Safety
/// All three pointers must be valid NUL-terminated C strings.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_replace(
    s: *const c_char,
    search: *const c_char,
    replacement: *const c_char,
) -> *mut c_char {
    let (Ok(t), Ok(search), Ok(replacement)) = (text(s), text(search), text(replacement)) else {
        return ptr::null_mut();
    };
    alloc_c_string(&t.replacen(&search, &replacement, 1))
}

/// Pads `s` on the left with copies of `pad_string` until it reaches
/// `target_length` characters. Returns `s` unchanged if already long enough
/// or if `pad_string` is empty.
///
/// # Safety
/// Both pointers must be valid NUL-terminated C strings.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_pad_start(
    s: *const c_char,
    target_length: i64,
    pad_string: *const c_char,
) -> *mut c_char {
    let (Ok(t), Ok(pad)) = (text(s), text(pad_string)) else {
        return ptr::null_mut();
    };
    let target = target_length.max(0) as usize;
    let count = char_count(&t);
    if count >= target || pad.is_empty() {
        return alloc_c_string(&t);
    }
    let needed = target - count;
    let padding = pad.repeat(needed / char_count(&pad) + 1);
    let padding = &padding[..char_byte_offset(&padding, needed)];
    alloc_c_string(&format!("{padding}{t}"))
}

/// Pads `s` on the right with copies of `pad_string` until it reaches
/// `target_length` characters. Returns `s` unchanged if already long enough
/// or if `pad_string` is empty.
///
/// # Safety
/// Both pointers must be valid NUL-terminated C strings.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_pad_end(
    s: *const c_char,
    target_length: i64,
    pad_string: *const c_char,
) -> *mut c_char {
    let (Ok(t), Ok(pad)) = (text(s), text(pad_string)) else {
        return ptr::null_mut();
    };
    let target = target_length.max(0) as usize;
    let count = char_count(&t);
    if count >= target || pad.is_empty() {
        return alloc_c_string(&t);
    }
    let needed = target - count;
    let padding = pad.repeat(needed / char_count(&pad) + 1);
    let padding = &padding[..char_byte_offset(&padding, needed)];
    alloc_c_string(&format!("{t}{padding}"))
}

/// Splits `s` by `separator` into a `string[]`. An empty separator splits
/// into individual characters. Writes an empty (null/0/0) array on failure.
///
/// # Safety
/// `separator` must be a valid NUL-terminated C string. `out_array` must
/// point to a writable `TyrusArray`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_split(
    s: *const c_char,
    separator: *const c_char,
    out_array: *mut TyrusArray,
) {
    let set_empty = || {
        if let Some(out) = out_array.as_mut() {
            out.data = ptr::null_mut();
            out.length = 0;
            out.capacity = 0;
        }
    };
    let (Ok(t), Ok(separator)) = (text(s), text(separator)) else {
        return set_empty();
    };
    let parts: Vec<&str> = if separator.is_empty() {
        t.split("").filter(|part| !part.is_empty()).collect()
    } else {
        t.split(&separator).collect()
    };
    let count = parts.len();
    if count == 0 {
        return set_empty();
    }
    let elem_size = std::mem::size_of::<*mut c_char>();
    let Some(bytes) = count.checked_mul(elem_size) else {
        return set_empty();
    };
    let data = realloc(ptr::null_mut(), bytes).cast::<*mut c_char>();
    if data.is_null() {
        return set_empty();
    }
    for (i, part) in parts.iter().enumerate() {
        data.add(i).write(alloc_c_string(part));
    }
    let Some(out) = out_array.as_mut() else {
        return;
    };
    out.data = data.cast();
    out.length = count;
    out.capacity = count;
}

/// Splits `s` into its Unicode scalar values (code points, as `u32`),
/// preserving order. Writes an empty (null/0/0) array on failure.
///
/// # Safety
/// `s` must be a valid NUL-terminated C string pointer. `out_array` must
/// point to a writable `TyrusArray`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_chars(s: *const c_char, out_array: *mut TyrusArray) {
    let set_empty = || {
        if let Some(out) = out_array.as_mut() {
            out.data = ptr::null_mut();
            out.length = 0;
            out.capacity = 0;
        }
    };
    let Ok(t) = text(s) else {
        return set_empty();
    };
    let count = t.chars().count();
    if count == 0 {
        return set_empty();
    }
    let elem_size = std::mem::size_of::<u32>();
    let Some(bytes) = count.checked_mul(elem_size) else {
        return set_empty();
    };
    let data = realloc(ptr::null_mut(), bytes).cast::<u32>();
    if data.is_null() {
        return set_empty();
    }
    for (i, character) in t.chars().enumerate() {
        data.add(i).write(character as u32);
    }
    let Some(out) = out_array.as_mut() else {
        return;
    };
    out.data = data.cast();
    out.length = count;
    out.capacity = count;
}
