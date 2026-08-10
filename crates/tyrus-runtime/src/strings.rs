//! Native string operations exposed through C ABI.
//!
//! All functions take C strings (`*const c_char`) and return heap-allocated
//! C strings where applicable. The caller owns the returned memory.

use super::*;

/// Borrows a C string from the generated code as `&str`, validating UTF-8.
///
/// This borrows rather than copies. It used to end in `.map(str::to_owned)`,
/// which allocated and memcpy'd the entire receiver on *every* call into this
/// module — so `s.length`, `s.includes(...)` and the other functions that
/// logically allocate nothing still paid a malloc, a copy of the whole string
/// and a free just to look at it. Nothing here needs ownership: every one of
/// these functions reads the input and either returns a number or builds a
/// fresh string from it.
///
/// # Safety
///
/// The returned lifetime is chosen by the caller and is not tied to anything
/// real, so it must not outlive `value`. Every caller is an `extern "C"`
/// entry point that uses the borrow within the call and never stores it, which
/// the module contract already requires: the pointer stays valid for the
/// complete call.
fn text<'a>(value: *const c_char) -> Result<&'a str, ()> {
    if value.is_null() {
        return Err(());
    }
    unsafe { CStr::from_ptr(value) }.to_str().map_err(|_| ())
}

pub(crate) fn alloc_string(value: &str) -> *mut c_char {
    CString::new(value).map_or(std::ptr::null_mut(), CString::into_raw)
}

fn panic_message(message: String) -> ! {
    let message =
        CString::new(message).unwrap_or_else(|_| CString::new("tyrus runtime error").unwrap());
    unsafe { tyrus_panic(message.as_ptr()) }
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

/// Sentinel the codegen passes for an omitted trailing index argument
/// (`slice(start)`, `lastIndexOf(search)`). It has to be a value no real index
/// can take: a string cannot hold `i64::MAX` code points. `-1` was used here
/// before and collided with the legitimate "one from the end" index, which is
/// what made `"hello".slice(1)` return `"ell"`.
const INDEX_UNSET: i64 = i64::MAX;

// Every index in the string API is measured in characters, never in UTF-8
// bytes, so that positions agree with `length` and `chars()`. Byte offsets leak
// the encoding into the language: they disagree with `length` on any non-ASCII
// text, and slicing one that lands inside a multi-byte character panics instead
// of producing a value.
//
// The conversion lives in `tyrus-validators` — a crate with no dependencies,
// which is what lets Kani verify the boundary invariant these three share (see
// `crates/tyrus-validators/src/kani_proofs.rs`).
use tyrus_validators::{
    byte_offset_of_char as byte_offset, char_count as char_len, char_index_of_byte as char_index,
};

/// Format a float for display: shortest round-tripping representation, but
/// keeping a trailing `.0` for integral values (so `1.0` prints as `1.0`,
/// not `1` or `1.000000`). Returns a heap C string owned by the caller.
#[no_mangle]
pub extern "C" fn tyrus_format_f64(value: f64) -> *mut c_char {
    let formatted = if value.is_finite() && value == value.trunc() {
        format!("{value:.1}")
    } else {
        format!("{value}")
    };
    alloc_string(&formatted)
}

/// The `f32` sibling of [`tyrus_format_f64`]. Formatting an `f32` by widening
/// it to `f64` first would print the widening artifact rather than the value:
/// `0.1f32` reads back as `0.10000000149011612`, because that is the shortest
/// text round-tripping the *`f64`*. Rounded against `f32` it is just `0.1`.
#[no_mangle]
pub extern "C" fn tyrus_format_f32(value: f32) -> *mut c_char {
    let formatted = if value.is_finite() && value == value.trunc() {
        format!("{value:.1}")
    } else {
        format!("{value}")
    };
    alloc_string(&formatted)
}

/// Format an `f128` from its two raw halves. The value cannot cross the ABI as
/// a number — Rust has no stable `f128` — so the generated code hands over the
/// bit pattern and [`crate::binary128`] produces the shortest text that still
/// round-trips, the same guarantee `f32`/`f64` printing gives.
/// Returns a heap C string owned by the caller.
#[no_mangle]
pub extern "C" fn tyrus_format_f128(low: u64, high: u64) -> *mut c_char {
    alloc_string(&crate::binary128::format(low, high))
}

/// Format a signed 128-bit integer as decimal. Every narrower signed integer is
/// sign-extended to `i128` before calling this, so one helper covers them all.
/// Returns a heap C string owned by the caller.
#[no_mangle]
pub extern "C" fn tyrus_format_i128(value: i128) -> *mut c_char {
    alloc_string(&value.to_string())
}

/// Format a float with an exact decimal-place count (the template literal
/// `${x:.Nf}` specifier). `precision` is a `u32` widened from the literal
/// `N`, always small in practice, so `as usize` never truncates in a way a
/// caller would not have already rejected upstream (the parser only accepts
/// decimal digits). Returns a heap C string owned by the caller.
#[no_mangle]
pub extern "C" fn tyrus_format_f64_precision(value: f64, precision: u32) -> *mut c_char {
    alloc_string(&format!("{value:.*}", precision as usize))
}

/// Format a signed 128-bit integer zero-padded to a total width (the
/// template literal `${x:0Nd}` specifier). A negative value's sign does not
/// count against the padding width, matching Rust's own `{:0width}`.
/// Returns a heap C string owned by the caller.
#[no_mangle]
pub extern "C" fn tyrus_format_i128_padded(value: i128, width: u32) -> *mut c_char {
    alloc_string(&format!("{value:0width$}", width = width as usize))
}

/// The unsigned sibling of [`tyrus_format_i128_padded`].
#[no_mangle]
pub extern "C" fn tyrus_format_u128_padded(value: u128, width: u32) -> *mut c_char {
    alloc_string(&format!("{value:0width$}", width = width as usize))
}

/// Render a `char` — a Unicode scalar value carried as a 32-bit code point — as
/// its UTF-8 text. The compiler only ever produces valid scalars (the literal is
/// checked, and `u32 as char` is range-checked), so an invalid one would be a
/// compiler bug; it renders as the replacement character rather than aborting.
/// Returns a heap C string owned by the caller.
#[no_mangle]
pub extern "C" fn tyrus_format_char(value: u32) -> *mut c_char {
    let character = char::from_u32(value).unwrap_or(char::REPLACEMENT_CHARACTER);
    alloc_string(&character.to_string())
}

/// Whether `value` is a Unicode scalar value, i.e. a code point that a `char`
/// may hold: surrogates and anything above `U+10FFFF` are not.
#[no_mangle]
pub extern "C" fn tyrus_char_is_valid(value: u32) -> bool {
    char::from_u32(value).is_some()
}

/// Format an unsigned 128-bit integer as decimal. Narrower unsigned integers are
/// zero-extended to `u128` first. Returns a heap C string owned by the caller.
#[no_mangle]
pub extern "C" fn tyrus_format_u128(value: u128) -> *mut c_char {
    alloc_string(&value.to_string())
}

extern "C" {
    fn malloc(size: usize) -> *mut c_void;
}

/// Boxes a value into a fresh heap slot, matching the compiler's nullable-pointer
/// `T?` representation. Returns null on allocation failure.
unsafe fn box_value<T: Copy>(value: T) -> *mut T {
    let storage = malloc(std::mem::size_of::<T>().max(1)).cast::<T>();
    if !storage.is_null() {
        *storage = value;
    }
    storage
}

/// The leading numeric prefix of `text` (optional sign, decimal digits, optional
/// fractional and exponent parts). Used by `parseInt`/`parseFloat`.
fn leading_number(text: &str, allow_fraction: bool) -> Option<&str> {
    let text = text.trim_start();
    let bytes = text.as_bytes();
    let mut end = 0;
    if end < bytes.len() && (bytes[end] == b'+' || bytes[end] == b'-') {
        end += 1;
    }
    let digits_start = end;
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        end += 1;
    }
    if allow_fraction && end < bytes.len() && bytes[end] == b'.' {
        end += 1;
        while end < bytes.len() && bytes[end].is_ascii_digit() {
            end += 1;
        }
    }
    if allow_fraction
        && end < bytes.len()
        && (bytes[end] == b'e' || bytes[end] == b'E')
        && end > digits_start
    {
        let mut exp = end + 1;
        if exp < bytes.len() && (bytes[exp] == b'+' || bytes[exp] == b'-') {
            exp += 1;
        }
        if exp < bytes.len() && bytes[exp].is_ascii_digit() {
            end = exp;
            while end < bytes.len() && bytes[end].is_ascii_digit() {
                end += 1;
            }
        }
    }
    // Require at least one digit.
    if text[digits_start..end].bytes().any(|b| b.is_ascii_digit()) {
        Some(&text[..end])
    } else {
        None
    }
}

/// `parseInt(text)` — the leading base-10 integer, or null when absent.
#[no_mangle]
pub unsafe extern "C" fn tyrus_parse_i64(text: *const c_char) -> *mut i64 {
    let Ok(text) = self::text(text) else {
        return std::ptr::null_mut();
    };
    match leading_number(&text, false).and_then(|prefix| prefix.parse::<i64>().ok()) {
        Some(value) => box_value(value),
        None => std::ptr::null_mut(),
    }
}

/// `parseInt(text)` at a width chosen by the annotation, mirroring Rust's
/// `str::parse::<T>()`. Text whose value does not fit the target width simply
/// does not parse as that type, so the result is absence (null) rather than a
/// truncated value.
macro_rules! parse_int_at_width {
    ($name:ident, $ty:ty) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(text: *const c_char) -> *mut $ty {
            let Ok(text) = self::text(text) else {
                return std::ptr::null_mut();
            };
            match leading_number(&text, false).and_then(|prefix| prefix.parse::<$ty>().ok()) {
                Some(value) => box_value(value),
                None => std::ptr::null_mut(),
            }
        }
    };
}

parse_int_at_width!(tyrus_parse_i8, i8);
parse_int_at_width!(tyrus_parse_i16, i16);
parse_int_at_width!(tyrus_parse_i32, i32);
parse_int_at_width!(tyrus_parse_i128, i128);
parse_int_at_width!(tyrus_parse_isize, isize);
parse_int_at_width!(tyrus_parse_u8, u8);
parse_int_at_width!(tyrus_parse_u16, u16);
parse_int_at_width!(tyrus_parse_u32, u32);
parse_int_at_width!(tyrus_parse_u64, u64);
parse_int_at_width!(tyrus_parse_u128, u128);
parse_int_at_width!(tyrus_parse_usize, usize);

/// `parseFloat(text)` at `f32` width — the leading floating-point number.
#[no_mangle]
pub unsafe extern "C" fn tyrus_parse_f32_leading(text: *const c_char) -> *mut f32 {
    let Ok(text) = self::text(text) else {
        return std::ptr::null_mut();
    };
    match leading_number(&text, true).and_then(|prefix| prefix.parse::<f32>().ok()) {
        Some(value) => box_value(value),
        None => std::ptr::null_mut(),
    }
}

/// `Number(text)` at `f32` width — the whole trimmed string as a float.
#[no_mangle]
pub unsafe extern "C" fn tyrus_parse_f32_whole(text: *const c_char) -> *mut f32 {
    let Ok(text) = self::text(text) else {
        return std::ptr::null_mut();
    };
    match text.trim().parse::<f32>() {
        Ok(value) => box_value(value),
        Err(_) => std::ptr::null_mut(),
    }
}

/// `parseFloat(text)` — the leading floating-point number, or null when absent.
#[no_mangle]
pub unsafe extern "C" fn tyrus_parse_f64_leading(text: *const c_char) -> *mut f64 {
    let Ok(text) = self::text(text) else {
        return std::ptr::null_mut();
    };
    match leading_number(&text, true).and_then(|prefix| prefix.parse::<f64>().ok()) {
        Some(value) => box_value(value),
        None => std::ptr::null_mut(),
    }
}

/// `Number(text)` — the whole trimmed string as a float, or null when invalid.
#[no_mangle]
pub unsafe extern "C" fn tyrus_parse_f64_whole(text: *const c_char) -> *mut f64 {
    let Ok(text) = self::text(text) else {
        return std::ptr::null_mut();
    };
    match text.trim().parse::<f64>() {
        Ok(value) => box_value(value),
        Err(_) => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_char_at(s: *const c_char, index: i64) -> *mut c_char {
    let Ok(text) = text(s) else {
        return std::ptr::null_mut();
    };
    let index = normalize_index(index, char_len(&text) as i64) as usize;
    match text.chars().nth(index) {
        Some(character) => alloc_string(&character.to_string()),
        None => alloc_string(""),
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_char_code_at(s: *const c_char, index: i64) -> i32 {
    let Ok(text) = text(s) else {
        return -1;
    };
    let index = normalize_index(index, char_len(&text) as i64) as usize;
    text.chars()
        .nth(index)
        .map_or(-1, |character| character as i32)
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_includes(s: *const c_char, search: *const c_char) -> i64 {
    let (Ok(text), Ok(search)) = (text(s), text(search)) else {
        return 0;
    };
    i64::from(text.contains(&search))
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_starts_with(s: *const c_char, search: *const c_char) -> i64 {
    let (Ok(text), Ok(search)) = (text(s), text(search)) else {
        return 0;
    };
    i64::from(text.starts_with(&search))
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_ends_with(s: *const c_char, search: *const c_char) -> i64 {
    let (Ok(text), Ok(search)) = (text(s), text(search)) else {
        return 0;
    };
    i64::from(text.ends_with(&search))
}

/// `string.count(sub)`: the number of non-overlapping occurrences of `sub`
/// (`"banana".count("an") == 2`, not 3 — matches advance past each hit rather
/// than sliding one byte at a time). An empty `sub` returns `0`: "how many
/// occurrences of nothing" has no useful answer, and returning `0` avoids
/// reproducing Python's `str.count("")` oddity (`len + 1`).
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_count_occurrences(
    s: *const c_char,
    sub: *const c_char,
) -> i64 {
    let (Ok(text), Ok(sub)) = (text(s), text(sub)) else {
        return 0;
    };
    if sub.is_empty() {
        return 0;
    }
    text.matches(sub).count() as i64
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_search_regex(
    s: *const c_char,
    pattern: *const c_char,
) -> i32 {
    let (Ok(text), Ok(pattern)) = (text(s), text(pattern)) else {
        return -1;
    };
    let Ok(regex) = regex::Regex::new(&pattern) else {
        return -1;
    };
    regex.find(&text).map(|m| m.start() as i32).unwrap_or(-1)
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_matches_regex(
    s: *const c_char,
    pattern: *const c_char,
) -> i64 {
    let (Ok(text), Ok(pattern)) = (text(s), text(pattern)) else {
        return 0;
    };
    let Ok(regex) = regex::Regex::new(&pattern) else {
        return 0;
    };
    i64::from(regex.is_match(&text))
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_regex_exec(
    pattern: *const c_char,
    input: *const c_char,
    out: *mut TyrusArray,
) -> i64 {
    let (Ok(pattern), Ok(input)) = (text(pattern), text(input)) else {
        return 0;
    };
    let Ok(regex) = regex::Regex::new(&pattern) else {
        return 0;
    };
    let Some(captures) = regex.captures(&input) else {
        return 0;
    };
    let Some(out) = out.as_mut() else {
        return 0;
    };
    let count = captures.len();
    let element_size = std::mem::size_of::<*const c_char>();
    let bytes = count.checked_mul(element_size).unwrap_or(0);
    let data = if bytes > 0 {
        let ptr = alloc_raw(bytes);
        if ptr.is_null() {
            return 0;
        }
        ptr
    } else {
        std::ptr::null_mut()
    };
    // `into_raw` transfers ownership of each string's own bytes to the raw
    // pointer copied into `data` below, so `ptrs` — a plain `Vec<*mut
    // c_char>`, which owns nothing `Drop` cares about — can be dropped
    // normally once its contents are copied out. An earlier version
    // collected `.as_ptr()` (a borrow) and `mem::forget`'d the whole
    // `Vec<CString>` to keep those borrows valid — which also silently
    // leaked the vec's own backing allocation (the `CString` handles
    // themselves, not the bytes they point to), since forgetting skips
    // freeing that spine along with skipping the (correctly avoided) double
    // free of the string bytes.
    let ptrs: Vec<*mut c_char> = captures
        .iter()
        .map(|m| {
            m.map_or(CString::new("").unwrap(), |m| {
                CString::new(m.as_str()).unwrap()
            })
            .into_raw()
        })
        .collect();
    if count > 0 {
        std::ptr::copy_nonoverlapping(ptrs.as_ptr(), data.cast(), count);
    }
    *out = TyrusArray {
        data,
        length: count,
        capacity: count,
    };
    1
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_regex_exec_all(
    pattern: *const c_char,
    input: *const c_char,
    out: *mut TyrusArray,
) -> i64 {
    let (Ok(pattern), Ok(input)) = (text(pattern), text(input)) else {
        return 0;
    };
    let Ok(regex) = regex::Regex::new(&pattern) else {
        return 0;
    };
    let Some(out) = out.as_mut() else {
        return 0;
    };
    let outer_array_size = std::mem::size_of::<TyrusArray>();
    let element_ptr_size = std::mem::size_of::<*const c_char>();
    let mut match_arrays: Vec<TyrusArray> = Vec::new();
    for captures in regex.captures_iter(&input) {
        let count = captures.len();
        let bytes = count.checked_mul(element_ptr_size).unwrap_or(0);
        let data = if bytes > 0 {
            let ptr = alloc_raw(bytes);
            if ptr.is_null() {
                return 0;
            }
            ptr
        } else {
            std::ptr::null_mut()
        };
        // `into_raw` transfers ownership of each string's bytes to the raw
        // pointer, so `ptrs` owns nothing `Drop` cares about and needs no
        // `mem::forget` to stay valid — unlike collecting `.as_ptr()`
        // borrows, which forced forgetting the whole `Vec<CString>` and
        // silently leaked its own backing allocation along with it.
        let ptrs: Vec<*mut c_char> = captures
            .iter()
            .map(|m| {
                m.map_or(CString::new("").unwrap(), |m| {
                    CString::new(m.as_str()).unwrap()
                })
                .into_raw()
            })
            .collect();
        if count > 0 {
            std::ptr::copy_nonoverlapping(ptrs.as_ptr(), data.cast(), count);
        }
        match_arrays.push(TyrusArray {
            data,
            length: count,
            capacity: count,
        });
    }
    let match_count = match_arrays.len();
    if match_count == 0 {
        *out = TyrusArray {
            data: std::ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
        return 0;
    }
    let outer_bytes = match_count.checked_mul(outer_array_size).unwrap_or(0);
    let outer_data = alloc_raw(outer_bytes);
    if outer_data.is_null() {
        return 0;
    }
    std::ptr::copy_nonoverlapping(match_arrays.as_ptr(), outer_data.cast(), match_count);
    // `TyrusArray` is a plain `repr(C)` struct with no `Drop` of its own, so
    // `match_arrays` dropping normally here only deallocates its own spine
    // — copied out just above — never touching what its elements' `data`
    // pointers point to. No `mem::forget` is needed, and the one that used
    // to sit here leaked that spine for no reason: nothing about this
    // vec's own elements required preserving.
    *out = TyrusArray {
        data: outer_data,
        length: match_count,
        capacity: match_count,
    };
    match_count as i64
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_regex_replace(
    pattern: *const c_char,
    input: *const c_char,
    replacement: *const c_char,
) -> *mut c_char {
    let (Ok(pattern), Ok(input), Ok(replacement)) = (text(pattern), text(input), text(replacement))
    else {
        return std::ptr::null_mut();
    };
    let Ok(regex) = regex::Regex::new(&pattern) else {
        return std::ptr::null_mut();
    };
    alloc_string(&regex.replace(input, replacement))
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_regex_split(
    pattern: *const c_char,
    input: *const c_char,
    out_array: *mut TyrusArray,
) {
    let set_empty = |arr: *mut TyrusArray| {
        if !arr.is_null() {
            unsafe {
                (*arr).data = std::ptr::null_mut();
                (*arr).length = 0;
                (*arr).capacity = 0;
            }
        }
    };
    let (Ok(pattern), Ok(input)) = (text(pattern), text(input)) else {
        return set_empty(out_array);
    };
    let Ok(regex) = regex::Regex::new(&pattern) else {
        return set_empty(out_array);
    };
    let parts: Vec<&str> = regex.split(&input).collect();
    let count = parts.len();
    if count == 0 {
        return set_empty(out_array);
    }
    let mut data: Vec<*const c_char> = Vec::with_capacity(count);
    for part in parts {
        data.push(alloc_string(part) as *const c_char);
    }
    let ptr = data.as_mut_ptr();
    let len = data.len();
    let cap = data.capacity();
    std::mem::forget(data);
    unsafe {
        (*out_array).data = ptr as *mut u8;
        (*out_array).length = len;
        (*out_array).capacity = cap;
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_regex_new(
    pattern: *const c_char,
    flags: *const c_char,
) -> *mut c_char {
    let Ok(pattern) = text(pattern) else {
        panic_message("new RegExp pattern must be a valid string".to_string());
    };
    let Ok(flags) = text(flags) else {
        panic_message("new RegExp flags must be a valid string".to_string());
    };
    let mut normalized_flags = String::new();
    for flag in flags.chars() {
        match flag {
            'i' | 'm' | 's' | 'x' => {
                if !normalized_flags.contains(flag) {
                    normalized_flags.push(flag);
                }
            }
            other => panic_message(format!(
                "`RegExp` flag `{other}` is not supported; supported flags are `i`, `m`, `s`, and `x`"
            )),
        }
    }
    let compiled = if normalized_flags.is_empty() {
        pattern.to_owned()
    } else {
        format!("(?{normalized_flags}){pattern}")
    };
    if let Err(error) = regex::Regex::new(&compiled) {
        panic_message(format!(
            "`RegExp` pattern is invalid: {error}. Look-around assertions and backreferences are not supported"
        ));
    }
    alloc_string(&compiled)
}

/// Parse a compiled regex pattern `(?imsx)pattern` into (source, flags).
/// If the string does not start with a flags-only group, flags is empty
/// and the entire string is treated as the source.
fn parse_regex_compiled(pattern: &str) -> (&str, &str) {
    if let Some(rest) = pattern.strip_prefix("(?") {
        if let Some(end) = rest.find(')') {
            let flags = &rest[..end];
            if !flags.is_empty()
                && flags
                    .bytes()
                    .all(|b| matches!(b, b'i' | b'm' | b's' | b'x'))
            {
                return (&rest[end + 1..], flags);
            }
        }
    }
    (pattern, "")
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_regex_get_source(pattern: *const c_char) -> *mut c_char {
    let Ok(pattern) = text(pattern) else {
        return std::ptr::null_mut();
    };
    let (source, _) = parse_regex_compiled(&pattern);
    alloc_string(source)
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_regex_get_flags(pattern: *const c_char) -> *mut c_char {
    let Ok(pattern) = text(pattern) else {
        return std::ptr::null_mut();
    };
    let (_, flags) = parse_regex_compiled(&pattern);
    alloc_string(flags)
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_regex_to_string(pattern: *const c_char) -> *mut c_char {
    let Ok(pattern) = text(pattern) else {
        return alloc_string("/(?:)/");
    };
    let (source, flags) = parse_regex_compiled(&pattern);
    alloc_string(&format!("/{source}/{flags}"))
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_regex_has_flag(pattern: *const c_char, flag_byte: i64) -> i64 {
    let Ok(pattern) = text(pattern) else {
        return 0;
    };
    let flag = flag_byte as u8 as char;
    let (_, flags) = parse_regex_compiled(&pattern);
    i64::from(flags.contains(flag))
}

fn alloc_raw(size: usize) -> *mut u8 {
    unsafe {
        let ptr = std::alloc::alloc(std::alloc::Layout::from_size_align(size, 1).unwrap());
        if ptr.is_null() {
            std::alloc::handle_alloc_error(std::alloc::Layout::from_size_align(size, 1).unwrap());
        }
        ptr
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_len(s: *const c_char) -> i64 {
    if s.is_null() {
        return -1;
    }
    // Counts over the raw bytes rather than through `text()`. Validating UTF-8
    // is a whole pass of its own, and counting characters does not need it: a
    // character is any byte that is not a continuation byte, which is a
    // property of the byte, not of the sequence being well formed. The pointer
    // still has to be walked once to find its NUL, so this is one pass instead
    // of three.
    //
    // Deliberately *not* routed through `tyrus_string::TyrusString` yet. Doing
    // so was measured at a 10% regression on short strings — the shape that
    // dominates real use — for no gain at all, since the shim still has to walk
    // the buffer while the signature carries no length. The representation
    // earns its place here in Phase 4, when the length travels with the pointer
    // and this becomes a field read.
    let bytes = unsafe { CStr::from_ptr(s) }.to_bytes();
    tyrus_validators::char_count_bytes(bytes) as i64
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_not_blank(s: *const c_char) -> i64 {
    let Ok(text) = text(s) else {
        return 0;
    };
    i64::from(tyrus_validators::is_not_blank(&text))
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_is_trimmed(s: *const c_char) -> i64 {
    let Ok(text) = text(s) else {
        return 0;
    };
    i64::from(tyrus_validators::is_trimmed(&text))
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_is_lowercase(s: *const c_char) -> i64 {
    let Ok(text) = text(s) else {
        return 0;
    };
    i64::from(tyrus_validators::is_lowercase(&text))
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_is_uppercase(s: *const c_char) -> i64 {
    let Ok(text) = text(s) else {
        return 0;
    };
    i64::from(tyrus_validators::is_uppercase(&text))
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_is_email(s: *const c_char) -> i64 {
    let Ok(text) = text(s) else {
        return 0;
    };
    i64::from(tyrus_validators::is_email(&text))
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_is_url(s: *const c_char) -> i64 {
    let Ok(text) = text(s) else {
        return 0;
    };
    i64::from(tyrus_validators::is_url(&text))
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_is_uuid(s: *const c_char, version: i64) -> i64 {
    let Ok(text) = text(s) else {
        return 0;
    };
    let version = (version != 0).then_some(version);
    i64::from(tyrus_validators::is_uuid(&text, version))
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_is_ip(s: *const c_char) -> i64 {
    let Ok(text) = text(s) else {
        return 0;
    };
    i64::from(tyrus_validators::is_ip(&text))
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_is_ipv4(s: *const c_char) -> i64 {
    let Ok(text) = text(s) else {
        return 0;
    };
    i64::from(tyrus_validators::is_ipv4(&text))
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_is_ipv6(s: *const c_char) -> i64 {
    let Ok(text) = text(s) else {
        return 0;
    };
    i64::from(tyrus_validators::is_ipv6(&text))
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_is_e164(s: *const c_char) -> i64 {
    let Ok(text) = text(s) else {
        return 0;
    };
    i64::from(tyrus_validators::is_e164(&text))
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_is_cep(s: *const c_char) -> i64 {
    let Ok(text) = text(s) else {
        return 0;
    };
    i64::from(tyrus_validators::is_cep(&text))
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_is_cpf(s: *const c_char) -> i64 {
    let Ok(text) = text(s) else {
        return 0;
    };
    i64::from(tyrus_validators::is_cpf(&text))
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_is_cnpj(s: *const c_char) -> i64 {
    let Ok(text) = text(s) else {
        return 0;
    };
    i64::from(tyrus_validators::is_cnpj(&text))
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_index_of(
    s: *const c_char,
    search: *const c_char,
    from_index: i64,
) -> i64 {
    let (Ok(text), Ok(search)) = (text(s), text(search)) else {
        return -1;
    };
    let len = char_len(&text);
    if search.is_empty() {
        return clamp_byte_index(from_index, len) as i64;
    }
    let from = from_index.max(0) as usize;
    if from >= len {
        return -1;
    }
    let start = byte_offset(&text, from);
    text[start..]
        .find(&search)
        .map(|offset| char_index(&text, start + offset) as i64)
        .unwrap_or(-1)
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_last_index_of(
    s: *const c_char,
    search: *const c_char,
    from_index: i64,
) -> i64 {
    let (Ok(text), Ok(search)) = (text(s), text(search)) else {
        return -1;
    };
    let len = char_len(&text);
    if search.is_empty() {
        return clamp_byte_index(from_index, len) as i64;
    }
    let search_len = char_len(&search);
    // Exclusive end of the window to search, in code points: a match has to
    // *start* at or before `from_index`, so the window extends past it by the
    // length of the search text.
    //
    // A negative `from_index` means position zero, not "search everything".
    // Those two used to share a branch, which made `"abcabc".lastIndexOf("a",
    // -1)` answer `3` where JavaScript answers `0`. They are distinguishable
    // only because an omitted argument now arrives as `INDEX_UNSET` rather than
    // as `-1`.
    // The negative case is tested before any `as usize`, since casting a
    // negative to `usize` produces a huge number that would pass an `>= len`
    // test and land back on the wrong branch.
    let window_end = if from_index == INDEX_UNSET {
        len
    } else if from_index < 0 {
        search_len.min(len)
    } else if from_index as usize >= len {
        len
    } else {
        (from_index as usize)
            .min(len.saturating_sub(search_len))
            .saturating_add(search_len)
    };
    if window_end < search_len {
        return -1;
    }
    let end = byte_offset(&text, window_end);
    text[..end]
        .rfind(&search)
        .map(|offset| char_index(&text, offset) as i64)
        .unwrap_or(-1)
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_slice(s: *const c_char, start: i64, end: i64) -> *mut c_char {
    let Ok(text) = text(s) else {
        return std::ptr::null_mut();
    };
    let len = char_len(&text) as i64;
    let start = normalize_index(start, len);
    let end = if end == INDEX_UNSET {
        len
    } else {
        normalize_index(end, len)
    };
    if start >= end {
        return alloc_string("");
    }
    let start = byte_offset(&text, start as usize);
    let end = byte_offset(&text, end as usize);
    alloc_string(&text[start..end])
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_substring(
    s: *const c_char,
    start: i64,
    end: i64,
) -> *mut c_char {
    let Ok(text) = text(s) else {
        return std::ptr::null_mut();
    };
    let len = char_len(&text) as i64;
    let start = start.clamp(0, len);
    // `substring` clamps a negative bound to zero rather than counting from the
    // end, and swaps the pair when they arrive reversed.
    let end = if end == INDEX_UNSET {
        len
    } else {
        end.clamp(0, len)
    };
    let (start, end) = if start > end {
        (end, start)
    } else {
        (start, end)
    };
    if start >= end {
        return alloc_string("");
    }
    let start = byte_offset(&text, start as usize);
    let end = byte_offset(&text, end as usize);
    alloc_string(&text[start..end])
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_trim(s: *const c_char) -> *mut c_char {
    let Ok(text) = text(s) else {
        return std::ptr::null_mut();
    };
    alloc_string(text.trim())
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_trim_start(s: *const c_char) -> *mut c_char {
    let Ok(text) = text(s) else {
        return std::ptr::null_mut();
    };
    alloc_string(text.trim_start())
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_trim_end(s: *const c_char) -> *mut c_char {
    let Ok(text) = text(s) else {
        return std::ptr::null_mut();
    };
    alloc_string(text.trim_end())
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_to_lower(s: *const c_char) -> *mut c_char {
    let Ok(text) = text(s) else {
        return std::ptr::null_mut();
    };
    alloc_string(&text.to_lowercase())
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_to_upper(s: *const c_char) -> *mut c_char {
    let Ok(text) = text(s) else {
        return std::ptr::null_mut();
    };
    alloc_string(&text.to_uppercase())
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_replace(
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
pub unsafe extern "C" fn tyrus_string_repeat(s: *const c_char, count: i64) -> *mut c_char {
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
pub unsafe extern "C" fn tyrus_string_pad_start(
    s: *const c_char,
    target_length: i64,
    pad_string: *const c_char,
) -> *mut c_char {
    let (Ok(text), Ok(pad)) = (text(s), text(pad_string)) else {
        return std::ptr::null_mut();
    };
    let target = target_length.max(0) as usize;
    let len = char_len(&text);
    if len >= target || pad.is_empty() {
        return alloc_string(&text);
    }
    let padding: String = pad.chars().cycle().take(target - len).collect();
    alloc_string(&format!("{padding}{text}"))
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_pad_end(
    s: *const c_char,
    target_length: i64,
    pad_string: *const c_char,
) -> *mut c_char {
    let (Ok(text), Ok(pad)) = (text(s), text(pad_string)) else {
        return std::ptr::null_mut();
    };
    let target = target_length.max(0) as usize;
    let len = char_len(&text);
    if len >= target || pad.is_empty() {
        return alloc_string(&text);
    }
    let padding: String = pad.chars().cycle().take(target - len).collect();
    alloc_string(&format!("{text}{padding}"))
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_concat(
    s: *const c_char,
    other: *const c_char,
) -> *mut c_char {
    let (Ok(text), Ok(other)) = (text(s), text(other)) else {
        return std::ptr::null_mut();
    };
    let mut result = String::with_capacity(text.len() + other.len());
    result.push_str(text);
    result.push_str(other);
    alloc_string(&result)
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_string_split(
    s: *const c_char,
    separator: *const c_char,
    out_array: *mut TyrusArray,
) {
    let set_empty = |arr: *mut TyrusArray| {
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
    let len = data.len();
    let cap = data.capacity();
    std::mem::forget(data);
    unsafe {
        (*out_array).data = ptr as *mut u8;
        (*out_array).length = len;
        (*out_array).capacity = cap;
    }
}

/// The `char` methods. Each takes a code point and answers with Rust's Unicode
/// tables, so `'ç'.toUpperCase()` and `'٣'.isDigit()` behave for every script,
/// not just ASCII. An invalid code point cannot reach these: the compiler checks
/// the literal and range-checks `as char`.
fn scalar(value: u32) -> char {
    char::from_u32(value).unwrap_or(char::REPLACEMENT_CHARACTER)
}

/// Uppercase a `char`. A character whose uppercase form is more than one
/// character (`'ß'` → `"SS"`) has no single-`char` answer, so it is returned
/// unchanged; `string.toUpperCase()` is the method that handles those.
#[no_mangle]
pub extern "C" fn tyrus_char_to_upper(value: u32) -> u32 {
    let mut uppercase = scalar(value).to_uppercase();
    match (uppercase.next(), uppercase.next()) {
        (Some(single), None) => single as u32,
        _ => value,
    }
}

/// Lowercase a `char`, with the same single-character rule as
/// [`tyrus_char_to_upper`].
#[no_mangle]
pub extern "C" fn tyrus_char_to_lower(value: u32) -> u32 {
    let mut lowercase = scalar(value).to_lowercase();
    match (lowercase.next(), lowercase.next()) {
        (Some(single), None) => single as u32,
        _ => value,
    }
}

#[no_mangle]
pub extern "C" fn tyrus_char_is_digit(value: u32) -> bool {
    scalar(value).is_numeric()
}

#[no_mangle]
pub extern "C" fn tyrus_char_is_alphabetic(value: u32) -> bool {
    scalar(value).is_alphabetic()
}

#[no_mangle]
pub extern "C" fn tyrus_char_is_alphanumeric(value: u32) -> bool {
    scalar(value).is_alphanumeric()
}

#[no_mangle]
pub extern "C" fn tyrus_char_is_whitespace(value: u32) -> bool {
    scalar(value).is_whitespace()
}

/// `string.chars()` — the string's Unicode scalar values, in order. This is the
/// unit of iteration a `char` is for: it counts characters, where indexing by
/// byte would split one apart.
///
/// # Safety
/// `out_array` must point to a writable `TyrusArray`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_string_chars(s: *const c_char, out_array: *mut TyrusArray) {
    let Ok(text) = text(s) else {
        unsafe {
            (*out_array).data = std::ptr::null_mut();
            (*out_array).length = 0;
            (*out_array).capacity = 0;
        }
        return;
    };
    let mut data: Vec<u32> = text.chars().map(|character| character as u32).collect();
    let ptr = data.as_mut_ptr();
    let len = data.len();
    let cap = data.capacity();
    std::mem::forget(data);
    unsafe {
        (*out_array).data = ptr as *mut u8;
        (*out_array).length = len;
        (*out_array).capacity = cap;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cstr(value: &str) -> CString {
        CString::new(value).unwrap()
    }

    /// Reads back a string the runtime allocated, freeing it.
    unsafe fn take_string(pointer: *mut c_char) -> String {
        assert!(!pointer.is_null(), "runtime returned a null string");
        let owned = CStr::from_ptr(pointer).to_string_lossy().into_owned();
        drop(CString::from_raw(pointer));
        owned
    }

    /// Every index in the string API counts code points, so a multi-byte
    /// character occupies exactly one position — the same one `length` and
    /// `chars()` see. Indexing by UTF-8 byte used to disagree with `length`
    /// here and, worse, panicked whenever an index landed inside a character.
    #[test]
    fn indexes_by_code_point_rather_than_utf8_byte() {
        let text = cstr("héllo");
        unsafe {
            assert_eq!(tyrus_string_len(text.as_ptr()), 5);
            assert_eq!(take_string(tyrus_string_char_at(text.as_ptr(), 1)), "é");
            // The byte index of `l` is 3; its code point index is 2.
            assert_eq!(take_string(tyrus_string_char_at(text.as_ptr(), 2)), "l");
            assert_eq!(take_string(tyrus_string_char_at(text.as_ptr(), 4)), "o");
            assert_eq!(tyrus_string_char_code_at(text.as_ptr(), 1), 233);
            assert_eq!(take_string(tyrus_string_slice(text.as_ptr(), 1, 3)), "él");
            assert_eq!(
                take_string(tyrus_string_substring(text.as_ptr(), 1, 3)),
                "él"
            );
            assert_eq!(
                tyrus_string_index_of(text.as_ptr(), cstr("llo").as_ptr(), 0),
                2
            );
            assert_eq!(
                tyrus_string_last_index_of(text.as_ptr(), cstr("l").as_ptr(), INDEX_UNSET),
                3
            );
        }
    }

    /// An astral character (`🚀` is four UTF-8 bytes) is still one position.
    #[test]
    fn treats_an_astral_character_as_one_position() {
        let text = cstr("a🚀b");
        unsafe {
            assert_eq!(tyrus_string_len(text.as_ptr()), 3);
            assert_eq!(take_string(tyrus_string_char_at(text.as_ptr(), 1)), "🚀");
            assert_eq!(take_string(tyrus_string_slice(text.as_ptr(), 1, 2)), "🚀");
            assert_eq!(take_string(tyrus_string_char_at(text.as_ptr(), 2)), "b");
        }
    }

    /// An index at or past the end is empty rather than a panic, and a
    /// negative one counts from the end.
    #[test]
    fn clamps_out_of_range_indexes_instead_of_panicking() {
        let text = cstr("héllo");
        unsafe {
            assert_eq!(take_string(tyrus_string_char_at(text.as_ptr(), 5)), "");
            assert_eq!(take_string(tyrus_string_char_at(text.as_ptr(), 99)), "");
            assert_eq!(tyrus_string_char_code_at(text.as_ptr(), 99), -1);
            assert_eq!(take_string(tyrus_string_char_at(text.as_ptr(), -1)), "o");
            assert_eq!(take_string(tyrus_string_slice(text.as_ptr(), -2, 99)), "lo");
            assert_eq!(take_string(tyrus_string_slice(text.as_ptr(), 3, 1)), "");
        }
    }

    /// `INDEX_UNSET` marks an omitted trailing argument. It has to reach the
    /// end of the string: the previous sentinel was `-1`, which the negative
    /// index path read as "stop one short" and silently truncated the result.
    #[test]
    fn an_omitted_end_argument_reaches_the_end_of_the_string() {
        let text = cstr("hello");
        unsafe {
            assert_eq!(
                take_string(tyrus_string_slice(text.as_ptr(), 1, INDEX_UNSET)),
                "ello"
            );
            assert_eq!(
                take_string(tyrus_string_substring(text.as_ptr(), 1, INDEX_UNSET)),
                "ello"
            );
        }
    }

    /// A negative `from_index` means position zero, matching JavaScript, and is
    /// a different thing from the argument being omitted. The two shared a
    /// branch until the omitted case got its own sentinel, and `lastIndexOf`
    /// answered as if the caller had asked to search the whole string.
    #[test]
    fn a_negative_last_index_of_start_means_position_zero() {
        let text = cstr("abcabc");
        let needle = cstr("a");
        unsafe {
            // Omitted: the whole string, so the last match.
            assert_eq!(
                tyrus_string_last_index_of(text.as_ptr(), needle.as_ptr(), INDEX_UNSET),
                3
            );
            // Negative: only a match starting at zero qualifies.
            assert_eq!(
                tyrus_string_last_index_of(text.as_ptr(), needle.as_ptr(), -1),
                0
            );
            assert_eq!(
                tyrus_string_last_index_of(text.as_ptr(), needle.as_ptr(), -99),
                0
            );
            // A needle that cannot start at zero is not found at all.
            assert_eq!(
                tyrus_string_last_index_of(text.as_ptr(), cstr("b").as_ptr(), -1),
                -1
            );
            // An explicit zero agrees with the negative case.
            assert_eq!(
                tyrus_string_last_index_of(text.as_ptr(), needle.as_ptr(), 0),
                0
            );
            // Positions in between still work.
            assert_eq!(
                tyrus_string_last_index_of(text.as_ptr(), needle.as_ptr(), 2),
                0
            );
            // An empty needle clamps rather than searching.
            assert_eq!(
                tyrus_string_last_index_of(text.as_ptr(), cstr("").as_ptr(), -1),
                0
            );
            assert_eq!(
                tyrus_string_last_index_of(text.as_ptr(), cstr("").as_ptr(), INDEX_UNSET),
                6
            );
        }
    }

    /// Padding counts code points too, and never slices a character in half.
    #[test]
    fn pads_by_code_point() {
        unsafe {
            assert_eq!(
                take_string(tyrus_string_pad_start(
                    cstr("é").as_ptr(),
                    3,
                    cstr("→").as_ptr()
                )),
                "→→é"
            );
            assert_eq!(
                take_string(tyrus_string_pad_end(
                    cstr("é").as_ptr(),
                    3,
                    cstr("→").as_ptr()
                )),
                "é→→"
            );
            // Already at or past the target length: returned unchanged.
            assert_eq!(
                take_string(tyrus_string_pad_start(
                    cstr("héllo").as_ptr(),
                    3,
                    cstr("0").as_ptr()
                )),
                "héllo"
            );
        }
    }

    /// Frees a `TyrusArray` produced by `tyrus_regex_exec_all`: the outer
    /// array of per-match `TyrusArray`s and the string arrays it contains
    /// are both `alloc_raw` buffers (not `malloc`), and each string slot is
    /// an owned `CString` from `into_raw`.
    unsafe fn free_regex_exec_all_result(out: &TyrusArray) {
        let inner_arrays = out.data as *mut TyrusArray;
        for match_index in 0..out.length {
            let inner = &*inner_arrays.add(match_index);
            let slots = inner.data as *mut *mut c_char;
            for slot_index in 0..inner.length {
                drop(CString::from_raw(*slots.add(slot_index)));
            }
            if !inner.data.is_null() {
                let size = inner.length * std::mem::size_of::<*const c_char>();
                std::alloc::dealloc(
                    inner.data,
                    std::alloc::Layout::from_size_align(size, 1).unwrap(),
                );
            }
        }
        if !out.data.is_null() {
            let size = out.length * std::mem::size_of::<TyrusArray>();
            std::alloc::dealloc(
                out.data,
                std::alloc::Layout::from_size_align(size, 1).unwrap(),
            );
        }
    }

    #[test]
    fn regex_exec_all_returns_all_matches() {
        let pattern = cstr(r"\w+");
        let input = cstr("hello world");
        let mut out = TyrusArray {
            data: std::ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
        let result = unsafe { tyrus_regex_exec_all(pattern.as_ptr(), input.as_ptr(), &mut out) };
        assert!(result > 0, "expected matches, got {result}");
        assert_eq!(out.length, 2, "expected 2 matches");
        unsafe {
            let inner: &TyrusArray = &*(out.data as *const TyrusArray);
            assert_eq!(inner.length, 1, "each match has 1 group");
            let s = CStr::from_ptr(*(inner.data as *const *const c_char))
                .to_str()
                .unwrap();
            assert_eq!(s, "hello");
            let inner2: &TyrusArray = &*((out.data as *const TyrusArray).add(1));
            assert_eq!(inner2.length, 1);
            let s2 = CStr::from_ptr(*(inner2.data as *const *const c_char))
                .to_str()
                .unwrap();
            assert_eq!(s2, "world");
            free_regex_exec_all_result(&out);
        }
    }

    fn owned(ptr: *mut c_char) -> String {
        let text = unsafe { CStr::from_ptr(ptr) }.to_str().unwrap().to_string();
        unsafe { drop(CString::from_raw(ptr)) };
        text
    }

    #[test]
    fn format_f64_precision_pads_and_truncates_decimal_places() {
        assert_eq!(owned(tyrus_format_f64_precision(12.34567, 2)), "12.35");
        assert_eq!(owned(tyrus_format_f64_precision(3.0, 2)), "3.00");
        assert_eq!(owned(tyrus_format_f64_precision(12.34567, 0)), "12");
    }

    #[test]
    fn format_i128_padded_pads_with_leading_zeros() {
        assert_eq!(owned(tyrus_format_i128_padded(7, 4)), "0007");
        assert_eq!(owned(tyrus_format_i128_padded(-7, 4)), "-007");
        assert_eq!(
            owned(tyrus_format_i128_padded(123456789, 12)),
            "000123456789"
        );
        // Already wider than the requested padding: the value is never truncated.
        assert_eq!(owned(tyrus_format_i128_padded(12345, 2)), "12345");
    }

    #[test]
    fn format_u128_padded_pads_with_leading_zeros() {
        assert_eq!(owned(tyrus_format_u128_padded(7, 4)), "0007");
        assert_eq!(owned(tyrus_format_u128_padded(12345, 2)), "12345");
    }

    #[test]
    fn regex_exec_all_with_capture_groups() {
        let pattern = cstr(r"(\w+)=(\w+)");
        let input = cstr("a=1 b=2");
        let mut out = TyrusArray {
            data: std::ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
        let result = unsafe { tyrus_regex_exec_all(pattern.as_ptr(), input.as_ptr(), &mut out) };
        assert!(result > 0, "expected matches, got {result}");
        assert_eq!(out.length, 2, "expected 2 matches");
        unsafe {
            let inner: &TyrusArray = &*(out.data as *const TyrusArray);
            assert_eq!(inner.length, 3, "match has 3 groups");
            let ptrs = inner.data as *const *const c_char;
            let s0 = CStr::from_ptr(*ptrs).to_str().unwrap();
            assert_eq!(s0, "a=1");
            let s1 = CStr::from_ptr(*ptrs.add(1)).to_str().unwrap();
            assert_eq!(s1, "a");
            let s2 = CStr::from_ptr(*ptrs.add(2)).to_str().unwrap();
            assert_eq!(s2, "1");
            free_regex_exec_all_result(&out);
        }
    }

    #[test]
    fn regex_exec_all_no_match_returns_zero() {
        let pattern = cstr(r"\d+");
        let input = cstr("hello world");
        let mut out = TyrusArray {
            data: std::ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
        let result = unsafe { tyrus_regex_exec_all(pattern.as_ptr(), input.as_ptr(), &mut out) };
        assert_eq!(result, 0);
        assert_eq!(out.length, 0);
    }

    #[test]
    fn regex_replaces_first_match() {
        let pattern = cstr(r"\d+");
        let input = cstr("abc123def456");
        let replacement = cstr("X");
        let result =
            unsafe { tyrus_regex_replace(pattern.as_ptr(), input.as_ptr(), replacement.as_ptr()) };
        let s = unsafe { CStr::from_ptr(result).to_str().unwrap() };
        assert_eq!(s, "abcXdef456");
        unsafe {
            let _ = CString::from_raw(result);
        };
    }

    #[test]
    fn regex_replaces_no_match_returns_original() {
        let pattern = cstr(r"\d+");
        let input = cstr("abcdef");
        let replacement = cstr("X");
        let result =
            unsafe { tyrus_regex_replace(pattern.as_ptr(), input.as_ptr(), replacement.as_ptr()) };
        let s = unsafe { CStr::from_ptr(result).to_str().unwrap() };
        assert_eq!(s, "abcdef");
        unsafe {
            let _ = CString::from_raw(result);
        };
    }

    #[test]
    fn regex_search_returns_first_match_position() {
        let pattern = cstr(r"\d+");
        let input = cstr("abc123def");
        let result = unsafe { tyrus_string_search_regex(input.as_ptr(), pattern.as_ptr()) };
        assert_eq!(result, 3);
    }

    #[test]
    fn regex_search_no_match_returns_negative_one() {
        let pattern = cstr(r"\d+");
        let input = cstr("abcdef");
        let result = unsafe { tyrus_string_search_regex(input.as_ptr(), pattern.as_ptr()) };
        assert_eq!(result, -1);
    }

    #[test]
    fn regex_splits_by_pattern() {
        let pattern = cstr(r"\s+");
        let input = cstr("hello   world  foo");
        let mut out = TyrusArray {
            data: std::ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
        unsafe { tyrus_regex_split(pattern.as_ptr(), input.as_ptr(), &mut out) };
        assert_eq!(out.length, 3);
        unsafe {
            let ptrs = out.data as *const *const c_char;
            let s0 = CStr::from_ptr(*ptrs).to_str().unwrap();
            assert_eq!(s0, "hello");
            let s1 = CStr::from_ptr(*ptrs.add(1)).to_str().unwrap();
            assert_eq!(s1, "world");
            let s2 = CStr::from_ptr(*ptrs.add(2)).to_str().unwrap();
            assert_eq!(s2, "foo");
            // `tyrus_regex_split` forgets a `Vec<*const c_char>` (not an
            // `alloc_raw` buffer) whose slots are owned `CString`s from
            // `alloc_string`'s `into_raw`.
            let reclaimed: Vec<*const c_char> =
                Vec::from_raw_parts(out.data as *mut *const c_char, out.length, out.capacity);
            for slot in reclaimed {
                drop(CString::from_raw(slot as *mut c_char));
            }
        }
    }

    #[test]
    fn regex_new_compiles_pattern_and_flags() {
        let pattern = cstr("hello");
        let flags = cstr("im");
        let result = unsafe { tyrus_regex_new(pattern.as_ptr(), flags.as_ptr()) };
        let s = unsafe { CStr::from_ptr(result).to_str().unwrap() };
        assert_eq!(s, "(?im)hello");
        unsafe {
            let _ = CString::from_raw(result);
        };
    }

    #[test]
    fn regex_new_deduplicates_flags() {
        let pattern = cstr("hello");
        let flags = cstr("iim");
        let result = unsafe { tyrus_regex_new(pattern.as_ptr(), flags.as_ptr()) };
        let s = unsafe { CStr::from_ptr(result).to_str().unwrap() };
        assert_eq!(s, "(?im)hello");
        unsafe {
            let _ = CString::from_raw(result);
        };
    }

    #[test]
    fn validates_string_shape_helpers() {
        let email = cstr("ada@example.com");
        let invalid_email = cstr("ada.example.com");
        let invalid_email_double_at = cstr("ada@@example.com");
        let invalid_email_bad_domain = cstr("ada@example..com");
        let url = cstr("https://example.com/docs");
        let invalid_url = cstr("mailto:ada@example.com");
        let slug = cstr("release-2026");
        let invalid_slug = cstr("Release 2026");
        let slug_pattern = cstr("^[a-z0-9-]+$");
        let invalid_pattern = cstr("(?=release).*");
        unsafe {
            assert_eq!(tyrus_string_is_email(email.as_ptr()), 1);
            assert_eq!(tyrus_string_is_email(invalid_email.as_ptr()), 0);
            assert_eq!(tyrus_string_is_email(invalid_email_double_at.as_ptr()), 0);
            assert_eq!(tyrus_string_is_email(invalid_email_bad_domain.as_ptr()), 0);
            assert_eq!(tyrus_string_is_url(url.as_ptr()), 1);
            assert_eq!(tyrus_string_is_url(invalid_url.as_ptr()), 0);
            assert_eq!(
                tyrus_string_matches_regex(slug.as_ptr(), slug_pattern.as_ptr()),
                1
            );
            assert_eq!(
                tyrus_string_matches_regex(invalid_slug.as_ptr(), slug_pattern.as_ptr()),
                0
            );
            assert_eq!(
                tyrus_string_matches_regex(slug.as_ptr(), invalid_pattern.as_ptr()),
                0
            );
        }
    }

    #[test]
    fn validates_identifier_and_network_helpers() {
        let uuid = cstr("01890f3d-7d2b-7cc8-98f1-97a7c8f1a111");
        let ipv4 = cstr("127.0.0.1");
        let ipv6 = cstr("::1");
        unsafe {
            assert_eq!(tyrus_string_is_uuid(uuid.as_ptr(), 7), 1);
            assert_eq!(tyrus_string_is_uuid(uuid.as_ptr(), 4), 0);
            assert_eq!(tyrus_string_is_ip(ipv4.as_ptr()), 1);
            assert_eq!(tyrus_string_is_ipv4(ipv4.as_ptr()), 1);
            assert_eq!(tyrus_string_is_ipv6(ipv4.as_ptr()), 0);
            assert_eq!(tyrus_string_is_ipv6(ipv6.as_ptr()), 1);
        }
    }

    #[test]
    fn validates_localized_format_helpers() {
        let cep = cstr("01001-000");
        let cpf = cstr("123.456.789-09");
        let cpf_compact = cstr("12345678909");
        let invalid_cpf_digits = cstr("123.456.789-00");
        let invalid_cpf_repeated = cstr("111.111.111-11");
        let cnpj = cstr("12.345.678/0001-95");
        let cnpj_compact = cstr("12345678000195");
        let alphanumeric_cnpj = cstr("AB.CDE.F12/3456-80");
        let alphanumeric_cnpj_compact = cstr("ABCDEF12345680");
        let invalid_cnpj_digits = cstr("AB.CDE.F12/3456-81");
        let invalid_cnpj_suffix = cstr("AB.CDE.F12/3456-AA");
        unsafe {
            assert_eq!(tyrus_string_is_cep(cep.as_ptr()), 1);
            assert_eq!(tyrus_string_is_cpf(cpf.as_ptr()), 1);
            assert_eq!(tyrus_string_is_cpf(cpf_compact.as_ptr()), 1);
            assert_eq!(tyrus_string_is_cpf(invalid_cpf_digits.as_ptr()), 0);
            assert_eq!(tyrus_string_is_cpf(invalid_cpf_repeated.as_ptr()), 0);
            assert_eq!(tyrus_string_is_cnpj(cnpj.as_ptr()), 1);
            assert_eq!(tyrus_string_is_cnpj(cnpj_compact.as_ptr()), 1);
            assert_eq!(tyrus_string_is_cnpj(alphanumeric_cnpj.as_ptr()), 1);
            assert_eq!(tyrus_string_is_cnpj(alphanumeric_cnpj_compact.as_ptr()), 1);
            assert_eq!(tyrus_string_is_cnpj(invalid_cnpj_digits.as_ptr()), 0);
            assert_eq!(tyrus_string_is_cnpj(invalid_cnpj_suffix.as_ptr()), 0);
        }
    }

    #[test]
    fn count_occurrences_counts_non_overlapping_matches() {
        let banana = cstr("banana");
        let an = cstr("an");
        let xx = cstr("xx");
        let empty_needle = cstr("");
        let empty_haystack = cstr("");
        unsafe {
            assert_eq!(
                tyrus_string_count_occurrences(banana.as_ptr(), an.as_ptr()),
                2
            );
            assert_eq!(
                tyrus_string_count_occurrences(banana.as_ptr(), xx.as_ptr()),
                0
            );
            assert_eq!(
                tyrus_string_count_occurrences(banana.as_ptr(), empty_needle.as_ptr()),
                0
            );
            assert_eq!(
                tyrus_string_count_occurrences(empty_haystack.as_ptr(), an.as_ptr()),
                0
            );
        }
    }

    #[test]
    fn count_occurrences_does_not_count_overlapping_matches() {
        // "aaa".count("aa") is 1, not 2: the second match would need to reuse
        // a byte already consumed by the first.
        let aaa = cstr("aaa");
        let aa = cstr("aa");
        unsafe {
            assert_eq!(tyrus_string_count_occurrences(aaa.as_ptr(), aa.as_ptr()), 1);
        }
    }
}
