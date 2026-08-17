//! Character operations for WASM runtime.

/// Returns 1 if the code point is an ASCII alphabetic character.
#[no_mangle]
pub extern "C" fn tyrus_char_is_alphabetic(cp: u32) -> i64 {
    match char::from_u32(cp) {
        Some(ch) => i64::from(ch.is_alphabetic()),
        None => 0,
    }
}

/// Returns 1 if the code point is an ASCII alphanumeric character.
#[no_mangle]
pub extern "C" fn tyrus_char_is_alphanumeric(cp: u32) -> i64 {
    match char::from_u32(cp) {
        Some(ch) => i64::from(ch.is_alphanumeric()),
        None => 0,
    }
}

/// Returns 1 if the code point is an ASCII digit.
#[no_mangle]
pub extern "C" fn tyrus_char_is_digit(cp: u32) -> i64 {
    match char::from_u32(cp) {
        Some(ch) => i64::from(ch.is_ascii_digit()),
        None => 0,
    }
}

/// Returns 1 if the code point is whitespace.
#[no_mangle]
pub extern "C" fn tyrus_char_is_whitespace(cp: u32) -> i64 {
    match char::from_u32(cp) {
        Some(ch) => i64::from(ch.is_whitespace()),
        None => 0,
    }
}

/// Returns the lowercase version of the code point.
#[no_mangle]
pub extern "C" fn tyrus_char_to_lower(cp: u32) -> u32 {
    match char::from_u32(cp) {
        Some(ch) => ch.to_lowercase().next().map(|c| c as u32).unwrap_or(cp),
        None => cp,
    }
}

/// Returns the uppercase version of the code point.
#[no_mangle]
pub extern "C" fn tyrus_char_to_upper(cp: u32) -> u32 {
    match char::from_u32(cp) {
        Some(ch) => ch.to_uppercase().next().map(|c| c as u32).unwrap_or(cp),
        None => cp,
    }
}
