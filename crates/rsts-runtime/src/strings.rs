//! Native string operations exposed through C ABI.
//!
//! All functions take C strings (`*const c_char`) and return heap-allocated
//! C strings where applicable. The caller owns the returned memory.

use super::*;
use std::net::IpAddr;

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

fn panic_message(message: String) -> ! {
    let message =
        CString::new(message).unwrap_or_else(|_| CString::new("rsts runtime error").unwrap());
    unsafe { rsts_panic(message.as_ptr()) }
}

fn has_ascii_digits(value: &str, count: usize) -> bool {
    value.len() == count && value.bytes().all(|byte| byte.is_ascii_digit())
}

fn is_email_text(value: &str) -> bool {
    if value.is_empty()
        || value
            .bytes()
            .any(|byte| byte.is_ascii_whitespace() || byte.is_ascii_control())
        || value.matches('@').count() != 1
    {
        return false;
    }
    let (local, domain) = value.split_once('@').unwrap();
    if local.is_empty()
        || domain.is_empty()
        || local.starts_with('.')
        || local.ends_with('.')
        || domain.starts_with('.')
        || domain.ends_with('.')
        || local.contains("..")
        || domain.contains("..")
        || !domain.contains('.')
    {
        return false;
    }
    if !local.bytes().all(|byte| {
        byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'%' | b'+' | b'-')
    }) {
        return false;
    }
    let mut labels = domain.split('.');
    let Some(tld) = labels.next_back() else {
        return false;
    };
    if tld.len() < 2 {
        return false;
    }
    domain.split('.').all(|label| {
        !label.is_empty()
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    })
}

fn is_cpf_text(value: &str) -> bool {
    let Some(digits) = normalize_cpf(value) else {
        return false;
    };
    if digits.windows(2).all(|window| window[0] == window[1]) {
        return false;
    }
    let first = cpf_check_digit(&digits[..9], 10);
    let second = cpf_check_digit(&digits[..10], 11);
    digits[9] == first && digits[10] == second
}

fn normalize_cpf(value: &str) -> Option<Vec<u8>> {
    let bytes = value.as_bytes();
    if bytes.len() == 11 && bytes.iter().all(u8::is_ascii_digit) {
        return Some(bytes.iter().map(|byte| byte - b'0').collect());
    }
    if bytes.len() == 14
        && bytes[3] == b'.'
        && bytes[7] == b'.'
        && bytes[11] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| matches!(index, 3 | 7 | 11) || byte.is_ascii_digit())
    {
        return Some(
            bytes
                .iter()
                .filter(|byte| byte.is_ascii_digit())
                .map(|byte| byte - b'0')
                .collect(),
        );
    }
    None
}

fn cpf_check_digit(digits: &[u8], first_weight: u8) -> u8 {
    let sum: u32 = digits
        .iter()
        .enumerate()
        .map(|(index, digit)| u32::from(*digit) * u32::from(first_weight - index as u8))
        .sum();
    let remainder = sum % 11;
    if remainder < 2 {
        0
    } else {
        (11 - remainder) as u8
    }
}

fn is_cnpj_text(value: &str) -> bool {
    let Some(chars) = normalize_cnpj(value) else {
        return false;
    };
    let first = cnpj_check_digit(&chars[..12], &[5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2]);
    let mut second_input = chars[..12].to_vec();
    second_input.push((first + b'0') as char);
    let second = cnpj_check_digit(&second_input, &[6, 5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2]);
    cnpj_digit_value(chars[12]) == Some(first) && cnpj_digit_value(chars[13]) == Some(second)
}

fn normalize_cnpj(value: &str) -> Option<Vec<char>> {
    let bytes = value.as_bytes();
    let raw = if bytes.len() == 14 {
        if !bytes[..12].iter().all(u8::is_ascii_alphanumeric)
            || !bytes[12..].iter().all(u8::is_ascii_digit)
        {
            return None;
        }
        value.to_string()
    } else if bytes.len() == 18
        && bytes[2] == b'.'
        && bytes[6] == b'.'
        && bytes[10] == b'/'
        && bytes[15] == b'-'
    {
        let mut raw = String::with_capacity(14);
        for (index, byte) in bytes.iter().enumerate() {
            if matches!(index, 2 | 6 | 10 | 15) {
                continue;
            }
            if raw.len() < 12 {
                if !byte.is_ascii_alphanumeric() {
                    return None;
                }
            } else if !byte.is_ascii_digit() {
                return None;
            }
            raw.push(*byte as char);
        }
        raw
    } else {
        return None;
    };
    Some(
        raw.chars()
            .map(|character| character.to_ascii_uppercase())
            .collect(),
    )
}

fn cnpj_check_digit(chars: &[char], weights: &[u8]) -> u8 {
    let sum: u32 = chars
        .iter()
        .zip(weights)
        .map(|(character, weight)| u32::from(cnpj_base_value(*character)) * u32::from(*weight))
        .sum();
    let remainder = sum % 11;
    if remainder < 2 {
        0
    } else {
        (11 - remainder) as u8
    }
}

fn cnpj_base_value(character: char) -> u8 {
    character as u8 - b'0'
}

fn cnpj_digit_value(character: char) -> Option<u8> {
    character.to_digit(10).map(|value| value as u8)
}

fn is_hex_digit(byte: u8) -> bool {
    byte.is_ascii_hexdigit()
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
pub unsafe extern "C" fn rsts_string_search_regex(s: *const c_char, pattern: *const c_char) -> i32 {
    let (Ok(text), Ok(pattern)) = (text(s), text(pattern)) else {
        return -1;
    };
    let Ok(regex) = regex::Regex::new(&pattern) else {
        return -1;
    };
    regex.find(&text).map(|m| m.start() as i32).unwrap_or(-1)
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_matches_regex(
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
pub unsafe extern "C" fn rsts_regex_exec(
    pattern: *const c_char,
    input: *const c_char,
    out: *mut RstsArray,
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
    let strings: Vec<CString> = captures
        .iter()
        .map(|m| {
            m.map_or(CString::new("").unwrap(), |m| {
                CString::new(m.as_str()).unwrap()
            })
        })
        .collect();
    let ptrs: Vec<*const c_char> = strings.iter().map(|s| s.as_ptr()).collect();
    if count > 0 {
        std::ptr::copy_nonoverlapping(ptrs.as_ptr(), data.cast(), count);
        std::mem::forget(strings);
    }
    *out = RstsArray {
        data,
        length: count as i64,
        capacity: count as i64,
    };
    1
}

#[no_mangle]
pub unsafe extern "C" fn rsts_regex_exec_all(
    pattern: *const c_char,
    input: *const c_char,
    out: *mut RstsArray,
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
    let outer_array_size = std::mem::size_of::<RstsArray>();
    let element_ptr_size = std::mem::size_of::<*const c_char>();
    let mut match_arrays: Vec<RstsArray> = Vec::new();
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
        let strings: Vec<CString> = captures
            .iter()
            .map(|m| {
                m.map_or(CString::new("").unwrap(), |m| {
                    CString::new(m.as_str()).unwrap()
                })
            })
            .collect();
        let ptrs: Vec<*const c_char> = strings.iter().map(|s| s.as_ptr()).collect();
        if count > 0 {
            std::ptr::copy_nonoverlapping(ptrs.as_ptr(), data.cast(), count);
            std::mem::forget(strings);
        }
        match_arrays.push(RstsArray {
            data,
            length: count as i64,
            capacity: count as i64,
        });
    }
    let match_count = match_arrays.len();
    if match_count == 0 {
        *out = RstsArray {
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
    std::mem::forget(match_arrays);
    *out = RstsArray {
        data: outer_data,
        length: match_count as i64,
        capacity: match_count as i64,
    };
    match_count as i64
}

#[no_mangle]
pub unsafe extern "C" fn rsts_regex_replace(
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
    alloc_string(&regex.replace(&input, &replacement))
}

#[no_mangle]
pub unsafe extern "C" fn rsts_regex_split(
    pattern: *const c_char,
    input: *const c_char,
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
    let len = data.len() as i64;
    let cap = data.capacity() as i64;
    std::mem::forget(data);
    unsafe {
        (*out_array).data = ptr as *mut u8;
        (*out_array).length = len;
        (*out_array).capacity = cap;
    }
}

#[no_mangle]
pub unsafe extern "C" fn rsts_regex_new(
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
        pattern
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
pub unsafe extern "C" fn rsts_regex_get_source(pattern: *const c_char) -> *mut c_char {
    let Ok(pattern) = text(pattern) else {
        return std::ptr::null_mut();
    };
    let (source, _) = parse_regex_compiled(&pattern);
    alloc_string(source)
}

#[no_mangle]
pub unsafe extern "C" fn rsts_regex_get_flags(pattern: *const c_char) -> *mut c_char {
    let Ok(pattern) = text(pattern) else {
        return std::ptr::null_mut();
    };
    let (_, flags) = parse_regex_compiled(&pattern);
    alloc_string(flags)
}

#[no_mangle]
pub unsafe extern "C" fn rsts_regex_to_string(pattern: *const c_char) -> *mut c_char {
    let Ok(pattern) = text(pattern) else {
        return alloc_string("/(?:)/");
    };
    let (source, flags) = parse_regex_compiled(&pattern);
    alloc_string(&format!("/{source}/{flags}"))
}

#[no_mangle]
pub unsafe extern "C" fn rsts_regex_has_flag(pattern: *const c_char, flag_byte: i64) -> i64 {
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
pub unsafe extern "C" fn rsts_string_len(s: *const c_char) -> i64 {
    let Ok(text) = text(s) else {
        return -1;
    };
    text.chars().count() as i64
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_not_blank(s: *const c_char) -> i64 {
    let Ok(text) = text(s) else {
        return 0;
    };
    i64::from(!text.trim().is_empty())
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_is_trimmed(s: *const c_char) -> i64 {
    let Ok(text) = text(s) else {
        return 0;
    };
    i64::from(text.trim() == text)
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_is_lowercase(s: *const c_char) -> i64 {
    let Ok(text) = text(s) else {
        return 0;
    };
    i64::from(text.to_lowercase() == text)
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_is_uppercase(s: *const c_char) -> i64 {
    let Ok(text) = text(s) else {
        return 0;
    };
    i64::from(text.to_uppercase() == text)
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_is_email(s: *const c_char) -> i64 {
    let Ok(text) = text(s) else {
        return 0;
    };
    i64::from(is_email_text(&text))
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_is_url(s: *const c_char) -> i64 {
    let Ok(text) = text(s) else {
        return 0;
    };
    let Some((scheme, rest)) = text.split_once("://") else {
        return 0;
    };
    let valid_scheme = matches!(scheme, "http" | "https");
    let host = rest.split('/').next().unwrap_or_default();
    i64::from(valid_scheme && !host.is_empty() && !host.chars().any(char::is_whitespace))
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_is_uuid(s: *const c_char, version: i64) -> i64 {
    let Ok(text) = text(s) else {
        return 0;
    };
    let bytes = text.as_bytes();
    if bytes.len() != 36 {
        return 0;
    }
    for index in [8, 13, 18, 23] {
        if bytes[index] != b'-' {
            return 0;
        }
    }
    let hex_positions = (0..bytes.len()).filter(|index| ![8, 13, 18, 23].contains(index));
    if !hex_positions
        .into_iter()
        .all(|index| is_hex_digit(bytes[index]))
    {
        return 0;
    }
    if version == 0 {
        return 1;
    }
    i64::from((1..=8).contains(&version) && bytes[14] == b'0' + version as u8)
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_is_ip(s: *const c_char) -> i64 {
    let Ok(text) = text(s) else {
        return 0;
    };
    i64::from(text.parse::<IpAddr>().is_ok())
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_is_ipv4(s: *const c_char) -> i64 {
    let Ok(text) = text(s) else {
        return 0;
    };
    i64::from(matches!(text.parse::<IpAddr>(), Ok(IpAddr::V4(_))))
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_is_ipv6(s: *const c_char) -> i64 {
    let Ok(text) = text(s) else {
        return 0;
    };
    i64::from(matches!(text.parse::<IpAddr>(), Ok(IpAddr::V6(_))))
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_is_e164(s: *const c_char) -> i64 {
    let Ok(text) = text(s) else {
        return 0;
    };
    let Some(number) = text.strip_prefix('+') else {
        return 0;
    };
    i64::from((1..=15).contains(&number.len()) && number.bytes().all(|byte| byte.is_ascii_digit()))
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_is_cep(s: *const c_char) -> i64 {
    let Ok(text) = text(s) else {
        return 0;
    };
    let valid = has_ascii_digits(&text, 8)
        || (text.len() == 9
            && has_ascii_digits(&text[..5], 5)
            && &text[5..6] == "-"
            && has_ascii_digits(&text[6..], 3));
    i64::from(valid)
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_is_cpf(s: *const c_char) -> i64 {
    let Ok(text) = text(s) else {
        return 0;
    };
    i64::from(is_cpf_text(&text))
}

#[no_mangle]
pub unsafe extern "C" fn rsts_string_is_cnpj(s: *const c_char) -> i64 {
    let Ok(text) = text(s) else {
        return 0;
    };
    i64::from(is_cnpj_text(&text))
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

#[cfg(test)]
mod tests {
    use super::*;

    fn cstr(value: &str) -> CString {
        CString::new(value).unwrap()
    }

    #[test]
    fn regex_exec_all_returns_all_matches() {
        let pattern = cstr(r"\w+");
        let input = cstr("hello world");
        let mut out = RstsArray {
            data: std::ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
        let result = unsafe { rsts_regex_exec_all(pattern.as_ptr(), input.as_ptr(), &mut out) };
        assert!(result > 0, "expected matches, got {result}");
        assert_eq!(out.length, 2, "expected 2 matches");
        unsafe {
            let inner: &RstsArray = &*(out.data as *const RstsArray);
            assert_eq!(inner.length, 1, "each match has 1 group");
            let s = CStr::from_ptr(*(inner.data as *const *const c_char))
                .to_str()
                .unwrap();
            assert_eq!(s, "hello");
            let inner2: &RstsArray = &*((out.data as *const RstsArray).add(1));
            assert_eq!(inner2.length, 1);
            let s2 = CStr::from_ptr(*(inner2.data as *const *const c_char))
                .to_str()
                .unwrap();
            assert_eq!(s2, "world");
        }
    }

    #[test]
    fn regex_exec_all_with_capture_groups() {
        let pattern = cstr(r"(\w+)=(\w+)");
        let input = cstr("a=1 b=2");
        let mut out = RstsArray {
            data: std::ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
        let result = unsafe { rsts_regex_exec_all(pattern.as_ptr(), input.as_ptr(), &mut out) };
        assert!(result > 0, "expected matches, got {result}");
        assert_eq!(out.length, 2, "expected 2 matches");
        unsafe {
            let inner: &RstsArray = &*(out.data as *const RstsArray);
            assert_eq!(inner.length, 3, "match has 3 groups");
            let ptrs = inner.data as *const *const c_char;
            let s0 = CStr::from_ptr(*ptrs).to_str().unwrap();
            assert_eq!(s0, "a=1");
            let s1 = CStr::from_ptr(*ptrs.add(1)).to_str().unwrap();
            assert_eq!(s1, "a");
            let s2 = CStr::from_ptr(*ptrs.add(2)).to_str().unwrap();
            assert_eq!(s2, "1");
        }
    }

    #[test]
    fn regex_exec_all_no_match_returns_zero() {
        let pattern = cstr(r"\d+");
        let input = cstr("hello world");
        let mut out = RstsArray {
            data: std::ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
        let result = unsafe { rsts_regex_exec_all(pattern.as_ptr(), input.as_ptr(), &mut out) };
        assert_eq!(result, 0);
        assert_eq!(out.length, 0);
    }

    #[test]
    fn regex_replaces_first_match() {
        let pattern = cstr(r"\d+");
        let input = cstr("abc123def456");
        let replacement = cstr("X");
        let result =
            unsafe { rsts_regex_replace(pattern.as_ptr(), input.as_ptr(), replacement.as_ptr()) };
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
            unsafe { rsts_regex_replace(pattern.as_ptr(), input.as_ptr(), replacement.as_ptr()) };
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
        let result = unsafe { rsts_string_search_regex(input.as_ptr(), pattern.as_ptr()) };
        assert_eq!(result, 3);
    }

    #[test]
    fn regex_search_no_match_returns_negative_one() {
        let pattern = cstr(r"\d+");
        let input = cstr("abcdef");
        let result = unsafe { rsts_string_search_regex(input.as_ptr(), pattern.as_ptr()) };
        assert_eq!(result, -1);
    }

    #[test]
    fn regex_splits_by_pattern() {
        let pattern = cstr(r"\s+");
        let input = cstr("hello   world  foo");
        let mut out = RstsArray {
            data: std::ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
        unsafe { rsts_regex_split(pattern.as_ptr(), input.as_ptr(), &mut out) };
        assert_eq!(out.length, 3);
        unsafe {
            let ptrs = out.data as *const *const c_char;
            let s0 = CStr::from_ptr(*ptrs).to_str().unwrap();
            assert_eq!(s0, "hello");
            let s1 = CStr::from_ptr(*ptrs.add(1)).to_str().unwrap();
            assert_eq!(s1, "world");
            let s2 = CStr::from_ptr(*ptrs.add(2)).to_str().unwrap();
            assert_eq!(s2, "foo");
        }
    }

    #[test]
    fn regex_new_compiles_pattern_and_flags() {
        let pattern = cstr("hello");
        let flags = cstr("im");
        let result = unsafe { rsts_regex_new(pattern.as_ptr(), flags.as_ptr()) };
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
        let result = unsafe { rsts_regex_new(pattern.as_ptr(), flags.as_ptr()) };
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
            assert_eq!(rsts_string_is_email(email.as_ptr()), 1);
            assert_eq!(rsts_string_is_email(invalid_email.as_ptr()), 0);
            assert_eq!(rsts_string_is_email(invalid_email_double_at.as_ptr()), 0);
            assert_eq!(rsts_string_is_email(invalid_email_bad_domain.as_ptr()), 0);
            assert_eq!(rsts_string_is_url(url.as_ptr()), 1);
            assert_eq!(rsts_string_is_url(invalid_url.as_ptr()), 0);
            assert_eq!(
                rsts_string_matches_regex(slug.as_ptr(), slug_pattern.as_ptr()),
                1
            );
            assert_eq!(
                rsts_string_matches_regex(invalid_slug.as_ptr(), slug_pattern.as_ptr()),
                0
            );
            assert_eq!(
                rsts_string_matches_regex(slug.as_ptr(), invalid_pattern.as_ptr()),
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
            assert_eq!(rsts_string_is_uuid(uuid.as_ptr(), 7), 1);
            assert_eq!(rsts_string_is_uuid(uuid.as_ptr(), 4), 0);
            assert_eq!(rsts_string_is_ip(ipv4.as_ptr()), 1);
            assert_eq!(rsts_string_is_ipv4(ipv4.as_ptr()), 1);
            assert_eq!(rsts_string_is_ipv6(ipv4.as_ptr()), 0);
            assert_eq!(rsts_string_is_ipv6(ipv6.as_ptr()), 1);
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
            assert_eq!(rsts_string_is_cep(cep.as_ptr()), 1);
            assert_eq!(rsts_string_is_cpf(cpf.as_ptr()), 1);
            assert_eq!(rsts_string_is_cpf(cpf_compact.as_ptr()), 1);
            assert_eq!(rsts_string_is_cpf(invalid_cpf_digits.as_ptr()), 0);
            assert_eq!(rsts_string_is_cpf(invalid_cpf_repeated.as_ptr()), 0);
            assert_eq!(rsts_string_is_cnpj(cnpj.as_ptr()), 1);
            assert_eq!(rsts_string_is_cnpj(cnpj_compact.as_ptr()), 1);
            assert_eq!(rsts_string_is_cnpj(alphanumeric_cnpj.as_ptr()), 1);
            assert_eq!(rsts_string_is_cnpj(alphanumeric_cnpj_compact.as_ptr()), 1);
            assert_eq!(rsts_string_is_cnpj(invalid_cnpj_digits.as_ptr()), 0);
            assert_eq!(rsts_string_is_cnpj(invalid_cnpj_suffix.as_ptr()), 0);
        }
    }
}
