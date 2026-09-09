//! Native UTF-8, UTF-16, hexadecimal, Base64, Base32, and radix conversion for `tyrus:encoding`.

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
    // The same, for a function that returns nothing. A separate arm rather than
    // passing `()` as the fallback, because `return ()` is a unit expression
    // clippy rejects and the bare `return` says the same thing.
    ($code:expr, $message:expr) => {{
        set_encoding_error($code, $message);
        return;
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
                out.code =
                    TyrusString::literal(code.to_str().expect("a static error code is UTF-8"));
                out.message = TyrusString::literal(
                    message.to_str().expect("a static error message is UTF-8"),
                );
            }
        }
    });
}

unsafe fn input_slice<'a, T>(data: *const T, length: usize) -> Result<&'a [T], ()> {
    let bytes = length.checked_mul(std::mem::size_of::<T>()).ok_or(())?;
    if bytes > MAX_ENCODING_INPUT_BYTES || (length > 0 && data.is_null()) {
        return Err(());
    }
    Ok(if length == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(data, length) }
    })
}

unsafe fn write_array<T: Copy>(out: *mut TyrusArray, values: &[T]) -> Result<(), ()> {
    let Some(out) = (unsafe { out.as_mut() }) else {
        return Err(());
    };
    if values.is_empty() {
        *out = TyrusArray {
            data: ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
        return Ok(());
    }
    let bytes = values
        .len()
        .checked_mul(std::mem::size_of::<T>())
        .ok_or(())?;
    let allocation = unsafe { malloc(bytes) }.cast::<T>();
    if allocation.is_null() {
        return Err(());
    }
    unsafe { ptr::copy_nonoverlapping(values.as_ptr(), allocation, values.len()) };
    *out = TyrusArray {
        data: allocation.cast(),
        length: values.len(),
        capacity: values.len(),
    };
    Ok(())
}

unsafe fn input_string(value: &TyrusString) -> Result<&str, ()> {
    if value.is_null() || unsafe { value.as_str() }.len() > MAX_ENCODING_INPUT_BYTES {
        return Err(());
    }
    Ok(unsafe { value.as_str() })
}

fn utf16_from_bytes(bytes: &[u8], little_endian: bool) -> Result<Vec<u16>, ()> {
    if !bytes.len().is_multiple_of(2) {
        return Err(());
    }
    // `as_chunks` gives `[u8; 2]` directly, which is what `from_le_bytes` and
    // `from_be_bytes` take: the pair's length is in the type, so there is no
    // indexing left to bounds-check. The remainder is empty by the guard above.
    Ok(bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            if little_endian {
                u16::from_le_bytes(*pair)
            } else {
                u16::from_be_bytes(*pair)
            }
        })
        .collect())
}

fn decode_utf16(units: &[u16], lossy: bool) -> Result<String, ()> {
    let decoded = std::char::decode_utf16(units.iter().copied());
    if lossy {
        Ok(decoded
            .map(|value| value.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect())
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
        encoding_error!(c"ERR_ENCODING_INVALID_INPUT", c"input string is invalid");
    };
    if unsafe { write_array(out, value.as_bytes()) }.is_err() {
        encoding_error!(
            c"ERR_ENCODING_ALLOCATION_FAILED",
            c"could not allocate encoded bytes"
        );
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_utf8_decode(data: *const u8, length: usize) -> TyrusString {
    let Ok(bytes) = (unsafe { input_slice(data, length) }) else {
        encoding_error!(
            c"ERR_ENCODING_INVALID_INPUT",
            c"input bytes are invalid",
            TyrusString::null()
        );
    };
    match std::str::from_utf8(bytes) {
        Ok(text) => crate::strings::alloc_string(text),
        Err(_) => encoding_error!(
            c"ERR_ENCODING_INVALID_UTF8",
            c"input is not valid UTF-8",
            TyrusString::null()
        ),
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_utf8_decode_lossy(
    data: *const u8,
    length: usize,
) -> TyrusString {
    let Ok(bytes) = (unsafe { input_slice(data, length) }) else {
        encoding_error!(
            c"ERR_ENCODING_INVALID_INPUT",
            c"input bytes are invalid",
            TyrusString::null()
        );
    };
    crate::strings::alloc_string(&String::from_utf8_lossy(bytes))
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_utf16_encode(value: TyrusString, out: *mut TyrusArray) {
    let Ok(value) = (unsafe { input_string(&value) }) else {
        encoding_error!(c"ERR_ENCODING_INVALID_INPUT", c"input string is invalid");
    };
    let units: Vec<u16> = value.encode_utf16().collect();
    if unsafe { write_array(out, &units) }.is_err() {
        encoding_error!(
            c"ERR_ENCODING_ALLOCATION_FAILED",
            c"could not allocate UTF-16 units"
        );
    }
}

unsafe fn encode_utf16_bytes(value: TyrusString, out: *mut TyrusArray, little_endian: bool) {
    let Ok(value) = (unsafe { input_string(&value) }) else {
        encoding_error!(c"ERR_ENCODING_INVALID_INPUT", c"input string is invalid");
    };
    let bytes: Vec<u8> = value
        .encode_utf16()
        .flat_map(|unit| {
            if little_endian {
                unit.to_le_bytes()
            } else {
                unit.to_be_bytes()
            }
        })
        .collect();
    if unsafe { write_array(out, &bytes) }.is_err() {
        encoding_error!(
            c"ERR_ENCODING_ALLOCATION_FAILED",
            c"could not allocate UTF-16 bytes"
        );
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_utf16_encode_le(value: TyrusString, out: *mut TyrusArray) {
    unsafe { encode_utf16_bytes(value, out, true) }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_utf16_encode_be(value: TyrusString, out: *mut TyrusArray) {
    unsafe { encode_utf16_bytes(value, out, false) }
}

unsafe fn decode_utf16_units(data: *const u16, length: usize, lossy: bool) -> TyrusString {
    let Ok(units) = (unsafe { input_slice(data, length) }) else {
        encoding_error!(
            c"ERR_ENCODING_INVALID_INPUT",
            c"input UTF-16 units are invalid",
            TyrusString::null()
        );
    };
    encoding_string(decode_utf16(units, lossy))
}

unsafe fn decode_utf16_bytes(
    data: *const u8,
    length: usize,
    little_endian: bool,
    lossy: bool,
) -> TyrusString {
    let Ok(bytes) = (unsafe { input_slice(data, length) }) else {
        encoding_error!(
            c"ERR_ENCODING_INVALID_INPUT",
            c"input bytes are invalid",
            TyrusString::null()
        );
    };
    encoding_string(
        utf16_from_bytes(bytes, little_endian).and_then(|units| decode_utf16(&units, lossy)),
    )
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_utf16_decode(
    data: *const u16,
    length: usize,
) -> TyrusString {
    unsafe { decode_utf16_units(data, length, false) }
}
#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_utf16_decode_lossy(
    data: *const u16,
    length: usize,
) -> TyrusString {
    unsafe { decode_utf16_units(data, length, true) }
}
#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_utf16_decode_le(
    data: *const u8,
    length: usize,
) -> TyrusString {
    unsafe { decode_utf16_bytes(data, length, true, false) }
}
#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_utf16_decode_le_lossy(
    data: *const u8,
    length: usize,
) -> TyrusString {
    unsafe { decode_utf16_bytes(data, length, true, true) }
}
#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_utf16_decode_be(
    data: *const u8,
    length: usize,
) -> TyrusString {
    unsafe { decode_utf16_bytes(data, length, false, false) }
}
#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_utf16_decode_be_lossy(
    data: *const u8,
    length: usize,
) -> TyrusString {
    unsafe { decode_utf16_bytes(data, length, false, true) }
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

fn hex_encode(bytes: &[u8]) -> Result<String, ()> {
    let Some(len) = bytes.len().checked_mul(2) else {
        return Err(());
    };
    let mut out = String::with_capacity(len);
    for byte in bytes {
        out.push(char::from_digit((byte >> 4) as u32, 16).expect("a nibble is a valid digit"));
        out.push(char::from_digit((byte & 0x0f) as u32, 16).expect("a nibble is a valid digit"));
    }
    Ok(out)
}

fn hex_decode(text: &str) -> Result<Vec<u8>, ()> {
    if !text.len().is_multiple_of(2) {
        return Err(());
    }
    // `as_chunks` gives `[u8; 2]` directly: the pair's length is in the type,
    // so there is no indexing left to bounds-check. The remainder is empty by
    // the even-length guard above.
    let mut out = Vec::with_capacity(text.len() / 2);
    for pair in text.as_bytes().as_chunks::<2>().0 {
        let (Some(high), Some(low)) = (hex_nibble(pair[0]), hex_nibble(pair[1])) else {
            return Err(());
        };
        out.push((high << 4) | low);
    }
    Ok(out)
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_hex_encode(data: *const u8, length: usize) -> TyrusString {
    let Ok(bytes) = (unsafe { input_slice(data, length) }) else {
        encoding_error!(
            c"ERR_ENCODING_INVALID_INPUT",
            c"input bytes are invalid",
            TyrusString::null()
        );
    };
    match hex_encode(bytes) {
        Ok(text) => crate::strings::alloc_string(&text),
        Err(()) => encoding_error!(
            c"ERR_ENCODING_ALLOCATION_FAILED",
            c"could not allocate the hexadecimal string",
            TyrusString::null()
        ),
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_hex_decode(value: TyrusString, out: *mut TyrusArray) {
    let Ok(value) = (unsafe { input_string(&value) }) else {
        encoding_error!(c"ERR_ENCODING_INVALID_INPUT", c"input string is invalid");
    };
    match hex_decode(value) {
        Ok(bytes) => {
            if unsafe { write_array(out, &bytes) }.is_err() {
                encoding_error!(
                    c"ERR_ENCODING_ALLOCATION_FAILED",
                    c"could not allocate decoded bytes"
                );
            }
        }
        Err(()) => encoding_error!(
            c"ERR_ENCODING_INVALID_HEX",
            c"input is not valid hexadecimal"
        ),
    }
}

const BASE64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const BASE64URL_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
const BASE32_ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

fn base64_encode_bytes(bytes: &[u8], url_safe: bool) -> Result<String, ()> {
    let alphabet = if url_safe {
        BASE64URL_ALPHABET
    } else {
        BASE64_ALPHABET
    };
    let full_groups = bytes.len() / 3;
    let capacity = match bytes.len() % 3 {
        0 => full_groups.checked_mul(4).ok_or(())?,
        remainder => {
            let padded = if remainder == 1 { 2 } else { 3 };
            full_groups
                .checked_mul(4)
                .and_then(|chars| chars.checked_add(padded))
                .ok_or(())?
        }
    };
    let mut out = String::with_capacity(capacity);
    for chunk in bytes.chunks(3) {
        let value = ((chunk[0] as u32) << 16)
            | ((chunk.get(1).copied().unwrap_or(0) as u32) << 8)
            | chunk.get(2).copied().unwrap_or(0) as u32;
        out.push(alphabet[((value >> 18) & 0x3f) as usize] as char);
        out.push(alphabet[((value >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(alphabet[((value >> 6) & 0x3f) as usize] as char);
        } else if !url_safe {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(alphabet[(value & 0x3f) as usize] as char);
        } else if !url_safe {
            out.push('=');
        }
    }
    Ok(out)
}

fn base64_value(byte: u8, url_safe: bool) -> Option<u32> {
    Some(match byte {
        b'A'..=b'Z' => (byte - b'A') as u32,
        b'a'..=b'z' => (byte - b'a' + 26) as u32,
        b'0'..=b'9' => (byte - b'0' + 52) as u32,
        b'+' if !url_safe => 62,
        b'/' if !url_safe => 63,
        b'-' if url_safe => 62,
        b'_' if url_safe => 63,
        _ => return None,
    })
}

fn base64_decode_bytes(text: &str, url_safe: bool) -> Result<Vec<u8>, ()> {
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    let content: &[u8] = if url_safe {
        // Unpadded alphabet: every length except `len % 4 == 1` is meaningful,
        // and `=` is not part of the alphabet at all.
        if bytes.len() % 4 == 1 {
            return Err(());
        }
        bytes
    } else {
        // Padded alphabet: the length is a multiple of 4 and padding, when
        // present, fills the last group to 4 characters ("==" for 1 byte,
        // "=" for 2).
        if !bytes.len().is_multiple_of(4) {
            return Err(());
        }
        let padding = match bytes[bytes.len() - 1] {
            b'=' => match bytes[bytes.len() - 2] {
                b'=' => 2,
                _ => 1,
            },
            _ => 0,
        };
        let content = &bytes[..bytes.len() - padding];
        if padding == 1 && content.len() % 4 != 3 || padding == 2 && content.len() % 4 != 2 {
            return Err(());
        }
        if content.contains(&b'=') {
            return Err(());
        }
        content
    };
    let mut out = Vec::with_capacity(content.len() / 4 * 3);
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    for &byte in content {
        let Some(value) = base64_value(byte, url_safe) else {
            return Err(());
        };
        buffer = (buffer << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    // Canonical encoding: the trailing bits that do not fill a byte must be
    // zero, or the string smuggles extra information past the padding.
    if bits > 0 && buffer & ((1 << bits) - 1) != 0 {
        return Err(());
    }
    Ok(out)
}

fn base32_encode_bytes(bytes: &[u8]) -> Result<String, ()> {
    let groups = bytes.len().div_ceil(5);
    let capacity = groups.checked_mul(8).ok_or(())?;
    let mut out = String::with_capacity(capacity);
    for chunk in bytes.chunks(5) {
        let bits = chunk.len() * 8;
        let characters = bits.div_ceil(5);
        let field = characters * 5;
        let mut buffer: u64 = 0;
        for &byte in chunk {
            buffer = (buffer << 8) | byte as u64;
        }
        // Left-align the chunk into a `field`-bit window so the low pad bits
        // stay zero: the encoding is canonical by construction.
        buffer <<= field - bits;
        for index in 0..characters {
            let value = ((buffer >> (field - 5 * (index + 1))) & 0x1f) as usize;
            out.push(BASE32_ALPHABET[value] as char);
        }
        for _ in characters..8 {
            out.push('=');
        }
    }
    Ok(out)
}

fn base32_value(byte: u8) -> Option<u32> {
    match byte {
        b'A'..=b'Z' => Some((byte - b'A') as u32),
        b'2'..=b'7' => Some((byte - b'2' + 26) as u32),
        _ => None,
    }
}

fn base32_decode_bytes(text: &str) -> Result<Vec<u8>, ()> {
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    if !bytes.len().is_multiple_of(8) {
        return Err(());
    }
    let padding = bytes.iter().rev().take_while(|&&byte| byte == b'=').count();
    let content = &bytes[..bytes.len() - padding];
    if content.is_empty() || content.contains(&b'=') {
        return Err(());
    }
    // Valid group sizes cover one byte (2 chars), two (4), three (5), four
    // (7), and a full five-byte group (8). A padding count that leaves any
    // other residue is malformed.
    if !matches!(content.len() % 8, 0 | 2 | 4 | 5 | 7) {
        return Err(());
    }
    let mut out = Vec::with_capacity(content.len() / 8 * 5);
    let mut buffer: u64 = 0;
    let mut bits: u32 = 0;
    for &byte in content {
        let Some(value) = base32_value(byte) else {
            return Err(());
        };
        buffer = (buffer << 5) | value as u64;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    if bits > 0 && buffer & ((1 << bits) - 1) != 0 {
        return Err(());
    }
    Ok(out)
}

#[derive(Clone, Copy)]
enum RadixFailure {
    InvalidBase,
    InvalidInput,
    Overflow,
}

impl RadixFailure {
    fn code(self) -> &'static CStr {
        match self {
            RadixFailure::InvalidBase => c"ERR_ENCODING_INVALID_RADIX",
            RadixFailure::InvalidInput => c"ERR_ENCODING_INVALID_RADIX",
            RadixFailure::Overflow => c"ERR_ENCODING_INPUT_TOO_LARGE",
        }
    }

    fn message(self) -> &'static CStr {
        match self {
            RadixFailure::InvalidBase => c"base must be 2, 8, 10, or 16",
            RadixFailure::InvalidInput => c"input is not a valid base 2, 8, 10, or 16 integer",
            RadixFailure::Overflow => c"value overflows the target integer type",
        }
    }
}

fn valid_radix_base(base: i32) -> bool {
    matches!(base, 2 | 8 | 10 | 16)
}

fn radix_digit(byte: u8, base: i32) -> Option<u32> {
    if base <= 0 {
        return None;
    }
    let value = match byte {
        b'0'..=b'9' => (byte - b'0') as u32,
        // The canonical alphabet is lowercase: uppercase digits are rejected
        // rather than silently normalized, the same rule `hex.decode` follows.
        b'a'..=b'f' => (byte - b'a' + 10) as u32,
        _ => return None,
    };
    (value < base as u32).then_some(value)
}

fn radix_format(value: i64, base: i32) -> Result<String, RadixFailure> {
    if !valid_radix_base(base) {
        return Err(RadixFailure::InvalidBase);
    }
    if value == 0 {
        return Ok("0".to_string());
    }
    let base = base as u32;
    let negative = value < 0;
    let mut magnitude = value.unsigned_abs() as u128;
    let mut digits = Vec::with_capacity(65);
    while magnitude > 0 {
        digits.push(
            char::from_digit((magnitude % base as u128) as u32, base)
                .expect("a digit is valid for bases 2, 8, 10, and 16"),
        );
        magnitude /= base as u128;
    }
    digits.reverse();
    let mut out = String::with_capacity(digits.len() + usize::from(negative));
    if negative {
        out.push('-');
    }
    out.extend(digits);
    Ok(out)
}

fn radix_parse_i64(text: &str, base: i32) -> Result<i64, RadixFailure> {
    if !valid_radix_base(base) {
        return Err(RadixFailure::InvalidBase);
    }
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return Err(RadixFailure::InvalidInput);
    }
    let (negative, digits) = match bytes[0] {
        b'-' => (true, &bytes[1..]),
        b'+' => return Err(RadixFailure::InvalidInput),
        _ => (false, bytes),
    };
    if digits.is_empty() {
        return Err(RadixFailure::InvalidInput);
    }
    // Accumulate in `i128` so an overflowing magnitude is detectable before
    // it wraps into i64.
    let limit = i64::MAX as i128 + 1;
    let mut magnitude: i128 = 0;
    for &byte in digits {
        let Some(digit) = radix_digit(byte, base) else {
            return Err(RadixFailure::InvalidInput);
        };
        magnitude = magnitude * base as i128 + digit as i128;
        if magnitude > limit {
            return Err(RadixFailure::Overflow);
        }
    }
    if negative {
        if magnitude == limit {
            Ok(i64::MIN)
        } else {
            Ok(-(magnitude as i64))
        }
    } else if magnitude > i64::MAX as i128 {
        Err(RadixFailure::Overflow)
    } else {
        Ok(magnitude as i64)
    }
}

fn radix_parse_u64(text: &str, base: i32) -> Result<u64, RadixFailure> {
    if !valid_radix_base(base) {
        return Err(RadixFailure::InvalidBase);
    }
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return Err(RadixFailure::InvalidInput);
    }
    if matches!(bytes[0], b'-' | b'+') {
        return Err(RadixFailure::InvalidInput);
    }
    let mut magnitude: u128 = 0;
    for &byte in bytes {
        let Some(digit) = radix_digit(byte, base) else {
            return Err(RadixFailure::InvalidInput);
        };
        magnitude = magnitude * base as u128 + digit as u128;
        if magnitude > u64::MAX as u128 {
            return Err(RadixFailure::Overflow);
        }
    }
    Ok(magnitude as u64)
}

fn base64_encode_standard(bytes: &[u8]) -> Result<String, ()> {
    base64_encode_bytes(bytes, false)
}

fn base64_encode_url(bytes: &[u8]) -> Result<String, ()> {
    base64_encode_bytes(bytes, true)
}

fn encoding_encode_string(
    result: Result<String, ()>,
    failure_code: &'static CStr,
    failure_message: &'static CStr,
) -> TyrusString {
    match result {
        Ok(text) => crate::strings::alloc_string(&text),
        Err(()) => {
            set_encoding_error(failure_code, failure_message);
            TyrusString::null()
        }
    }
}

fn encode_bytes_to_string(
    data: *const u8,
    length: usize,
    encode: fn(&[u8]) -> Result<String, ()>,
) -> TyrusString {
    let Ok(bytes) = (unsafe { input_slice(data, length) }) else {
        set_encoding_error(c"ERR_ENCODING_INVALID_INPUT", c"input bytes are invalid");
        return TyrusString::null();
    };
    encoding_encode_string(
        encode(bytes),
        c"ERR_ENCODING_ALLOCATION_FAILED",
        c"could not allocate the encoded string",
    )
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_base64_encode(
    data: *const u8,
    length: usize,
) -> TyrusString {
    encode_bytes_to_string(data, length, base64_encode_standard)
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_base64url_encode(
    data: *const u8,
    length: usize,
) -> TyrusString {
    encode_bytes_to_string(data, length, base64_encode_url)
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_base32_encode(
    data: *const u8,
    length: usize,
) -> TyrusString {
    encode_bytes_to_string(data, length, base32_encode_bytes)
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_base64_decode(value: TyrusString, out: *mut TyrusArray) {
    let Ok(value) = (unsafe { input_string(&value) }) else {
        encoding_error!(c"ERR_ENCODING_INVALID_INPUT", c"input string is invalid");
    };
    match base64_decode_bytes(value, false) {
        Ok(bytes) => {
            if unsafe { write_array(out, &bytes) }.is_err() {
                encoding_error!(
                    c"ERR_ENCODING_ALLOCATION_FAILED",
                    c"could not allocate decoded bytes"
                );
            }
        }
        Err(()) => encoding_error!(c"ERR_ENCODING_INVALID_BASE64", c"input is not valid base64"),
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_base64url_decode(value: TyrusString, out: *mut TyrusArray) {
    let Ok(value) = (unsafe { input_string(&value) }) else {
        encoding_error!(c"ERR_ENCODING_INVALID_INPUT", c"input string is invalid");
    };
    match base64_decode_bytes(value, true) {
        Ok(bytes) => {
            if unsafe { write_array(out, &bytes) }.is_err() {
                encoding_error!(
                    c"ERR_ENCODING_ALLOCATION_FAILED",
                    c"could not allocate decoded bytes"
                );
            }
        }
        Err(()) => encoding_error!(
            c"ERR_ENCODING_INVALID_BASE64",
            c"input is not valid base64url"
        ),
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_base32_decode(value: TyrusString, out: *mut TyrusArray) {
    let Ok(value) = (unsafe { input_string(&value) }) else {
        encoding_error!(c"ERR_ENCODING_INVALID_INPUT", c"input string is invalid");
    };
    match base32_decode_bytes(value) {
        Ok(bytes) => {
            if unsafe { write_array(out, &bytes) }.is_err() {
                encoding_error!(
                    c"ERR_ENCODING_ALLOCATION_FAILED",
                    c"could not allocate decoded bytes"
                );
            }
        }
        Err(()) => encoding_error!(c"ERR_ENCODING_INVALID_BASE32", c"input is not valid base32"),
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_radix_format(value: i64, base: i32) -> TyrusString {
    match radix_format(value, base) {
        Ok(text) => crate::strings::alloc_string(&text),
        Err(failure) => {
            set_encoding_error(failure.code(), failure.message());
            TyrusString::null()
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_radix_parse_i64(value: TyrusString, base: i32) -> i64 {
    let Ok(value) = (unsafe { input_string(&value) }) else {
        encoding_error!(c"ERR_ENCODING_INVALID_INPUT", c"input string is invalid", 0);
    };
    match radix_parse_i64(value, base) {
        Ok(parsed) => parsed,
        Err(failure) => {
            set_encoding_error(failure.code(), failure.message());
            0
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_encoding_radix_parse_u64(value: TyrusString, base: i32) -> u64 {
    let Ok(value) = (unsafe { input_string(&value) }) else {
        encoding_error!(c"ERR_ENCODING_INVALID_INPUT", c"input string is invalid", 0);
    };
    match radix_parse_u64(value, base) {
        Ok(parsed) => parsed,
        Err(failure) => {
            set_encoding_error(failure.code(), failure.message());
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    extern "C" {
        fn free(pointer: *mut c_void);
    }

    unsafe fn owned(value: TyrusString) -> String {
        let text = unsafe { value.as_str() }.to_owned();
        unsafe { value.release() };
        text
    }

    #[test]
    fn decodes_utf16_units_and_explicit_byte_order() {
        let units = [0x0041u16, 0xd83d, 0xde00];
        let le = [0x41u8, 0x00, 0x3d, 0xd8, 0x00, 0xde];
        let be = [0x00u8, 0x41, 0xd8, 0x3d, 0xde, 0x00];
        assert_eq!(
            unsafe { owned(tyrus_encoding_utf16_decode(units.as_ptr(), units.len())) },
            "A😀"
        );
        assert_eq!(
            unsafe { owned(tyrus_encoding_utf16_decode_le(le.as_ptr(), le.len())) },
            "A😀"
        );
        assert_eq!(
            unsafe { owned(tyrus_encoding_utf16_decode_be(be.as_ptr(), be.len())) },
            "A😀"
        );
        assert_eq!(
            unsafe { owned(tyrus_encoding_utf16_decode(std::ptr::null(), 0)) },
            ""
        );
    }

    #[test]
    fn strict_utf16_rejects_invalid_surrogates_and_lossy_replaces_them() {
        let invalid = [0xd800u16];
        tyrus_encoding_clear_error();
        assert!(unsafe { tyrus_encoding_utf16_decode(invalid.as_ptr(), invalid.len()) }.is_null());
        let mut error = EncodingErrorTaken {
            code: TyrusString::null(),
            message: TyrusString::null(),
        };
        unsafe { tyrus_encoding_take_error(&mut error) };
        assert_eq!(unsafe { error.code.as_str() }, "ERR_ENCODING_INVALID_UTF16");
        assert_eq!(
            unsafe { error.message.as_str() },
            "input is not valid UTF-16"
        );
        assert_eq!(
            unsafe {
                owned(tyrus_encoding_utf16_decode_lossy(
                    invalid.as_ptr(),
                    invalid.len(),
                ))
            },
            "�"
        );
        assert!(unsafe { tyrus_encoding_utf16_decode_le([0xffu8].as_ptr(), 1) }.is_null());
    }

    #[test]
    fn encodes_utf16_without_changing_the_native_utf8_string() {
        let value = crate::strings::alloc_string("A😀");
        let mut units = TyrusArray {
            data: ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
        unsafe { tyrus_encoding_utf16_encode(value.borrow(), &mut units) };
        assert_eq!(
            unsafe { std::slice::from_raw_parts(units.data.cast::<u16>(), units.length) },
            &[0x0041, 0xd83d, 0xde00]
        );
        unsafe { free(units.data.cast()) };
        unsafe { value.release() };
    }

    #[test]
    fn hex_encodes_lowercase_and_decodes_round_trip() {
        let bytes = [0xde, 0xad, 0xbe, 0xef, 0x00, 0xff];
        assert_eq!(
            unsafe { owned(tyrus_encoding_hex_encode(bytes.as_ptr(), bytes.len())) },
            "deadbeef00ff"
        );
        let value = crate::strings::alloc_string("deadbeef00ff");
        let mut out = TyrusArray {
            data: ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
        unsafe { tyrus_encoding_hex_decode(value.borrow(), &mut out) };
        assert_eq!(
            unsafe { std::slice::from_raw_parts(out.data.cast::<u8>(), out.length) },
            &bytes
        );
        unsafe { free(out.data.cast()) };
        unsafe { value.release() };
        assert_eq!(
            unsafe { owned(tyrus_encoding_hex_encode(ptr::null(), 0)) },
            ""
        );
    }

    #[test]
    fn strict_hex_rejects_invalid_input() {
        let invalid = ["abc", "0x41", "41 42", "ZZ", "DEad", "4"];
        for text in invalid {
            tyrus_encoding_clear_error();
            let value = crate::strings::alloc_string(text);
            let mut out = TyrusArray {
                data: ptr::null_mut(),
                length: 0,
                capacity: 0,
            };
            unsafe { tyrus_encoding_hex_decode(value.borrow(), &mut out) };
            let mut error = EncodingErrorTaken {
                code: TyrusString::null(),
                message: TyrusString::null(),
            };
            unsafe { tyrus_encoding_take_error(&mut error) };
            assert_eq!(unsafe { error.code.as_str() }, "ERR_ENCODING_INVALID_HEX");
            unsafe { value.release() };
        }
    }

    fn decode_bytes(
        decode: unsafe extern "C" fn(TyrusString, *mut TyrusArray),
        text: &str,
    ) -> Result<Vec<u8>, String> {
        tyrus_encoding_clear_error();
        let value = crate::strings::alloc_string(text);
        let mut out = TyrusArray {
            data: ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
        unsafe { decode(value.borrow(), &mut out) };
        unsafe { value.release() };
        let mut error = EncodingErrorTaken {
            code: TyrusString::null(),
            message: TyrusString::null(),
        };
        unsafe { tyrus_encoding_take_error(&mut error) };
        let code = unsafe { error.code.as_str() }.to_owned();
        if code.is_empty() {
            if out.length == 0 {
                unsafe { free(out.data.cast()) };
                return Ok(Vec::new());
            }
            let bytes =
                unsafe { std::slice::from_raw_parts(out.data.cast::<u8>(), out.length) }.to_vec();
            unsafe { free(out.data.cast()) };
            Ok(bytes)
        } else {
            unsafe { free(out.data.cast()) };
            Err(code)
        }
    }

    #[test]
    fn base64_encodes_with_padding_and_round_trips() {
        assert_eq!(
            unsafe { owned(tyrus_encoding_base64_encode(ptr::null(), 0)) },
            ""
        );
        assert_eq!(
            unsafe { owned(tyrus_encoding_base64_encode(b"f".as_ptr(), b"f".len(),)) },
            "Zg=="
        );
        assert_eq!(
            unsafe { owned(tyrus_encoding_base64_encode(b"fo".as_ptr(), b"fo".len(),)) },
            "Zm8="
        );
        assert_eq!(
            unsafe { owned(tyrus_encoding_base64_encode(b"foo".as_ptr(), b"foo".len(),)) },
            "Zm9v"
        );
        let bytes: &[u8] = b"\x00\x01\x02\xde\xad\xbe\xef\xff";
        assert_eq!(
            unsafe { owned(tyrus_encoding_base64_encode(bytes.as_ptr(), bytes.len(),)) },
            "AAEC3q2+7/8=",
        );
    }

    #[test]
    fn base64_decode_round_trips_and_rejects_invariant_breaks() {
        assert_eq!(
            decode_bytes(tyrus_encoding_base64_decode, "").unwrap(),
            Vec::<u8>::new()
        );
        let fixtures = [
            ("Zg==", b"f".as_slice()),
            ("Zm8=", b"fo".as_slice()),
            ("Zm9v", b"foo".as_slice()),
            ("Zm9vYg==", b"foob".as_slice()),
            (
                "AAEC3q2+7/8=",
                &[0x00u8, 0x01, 0x02, 0xde, 0xad, 0xbe, 0xef, 0xff][..],
            ),
        ];
        for (encoded, expected) in fixtures {
            assert_eq!(
                decode_bytes(tyrus_encoding_base64_decode, encoded).unwrap(),
                expected,
                "round trip for `{encoded}`"
            );
        }
        let invalid = [
            "Zg",
            "Zg=",
            "Zg===",
            "Zg=c",
            "=Zm9",
            "Z===",
            "Zm9vY",
            "Zm9vYg",
            "Zm9vYg=",
            "Z9vYg==",
            "-_-_",
            "Z g=",
            "1",
            "AAEC3q2+7z==",
        ];
        for text in invalid {
            let result = decode_bytes(tyrus_encoding_base64_decode, text);
            assert_eq!(
                result.map_err(|_| ()),
                Err(()),
                "`{text}` must be rejected by standard base64"
            );
        }
    }

    #[test]
    fn base64url_is_unpadded_and_rejects_padding_or_standard_alphabet() {
        for (bytes, encoded) in [
            (b"f".as_slice(), "Zg"),
            (b"fo".as_slice(), "Zm8"),
            (b"foo".as_slice(), "Zm9v"),
            (&[0xfbu8, 0xff][..], "-_8"),
            (&[0xfbu8, 0xff, 0x00][..], "-_8A"),
            (&[0xffu8, 0xff, 0xfe][..], "___-"),
        ] {
            assert_eq!(
                unsafe { owned(tyrus_encoding_base64url_encode(bytes.as_ptr(), bytes.len(),)) },
                encoded,
                "encoding `{bytes:?}`"
            );
            assert_eq!(
                decode_bytes(tyrus_encoding_base64url_decode, encoded).unwrap(),
                bytes,
                "decoding `{encoded}`"
            );
        }
        let invalid = [
            "Zg==",
            "Zm9v=",
            "AAEC3q2+7/8=",
            "+/8",
            "Zg/c",
            "-_8A===",
            "1",
            "Z g",
        ];
        for text in invalid {
            assert_eq!(
                decode_bytes(tyrus_encoding_base64url_decode, text).map_err(|_| ()),
                Err(()),
                "`{text}` must be rejected by base64url"
            );
        }
    }

    #[test]
    fn base32_encodes_with_padding_and_round_trips() {
        assert_eq!(
            unsafe { owned(tyrus_encoding_base32_encode(ptr::null(), 0)) },
            ""
        );
        for (bytes, encoded) in [
            (b"".as_slice(), ""),
            (b"f".as_slice(), "MY======"),
            (b"fo".as_slice(), "MZXQ===="),
            (b"foo".as_slice(), "MZXW6==="),
            (b"foob".as_slice(), "MZXW6YQ="),
            (b"fooba".as_slice(), "MZXW6YTB"),
            (b"foobar".as_slice(), "MZXW6YTBOI======"),
        ] {
            assert_eq!(
                unsafe { owned(tyrus_encoding_base32_encode(bytes.as_ptr(), bytes.len(),)) },
                encoded,
                "encoding `{bytes:?}`"
            );
            assert_eq!(
                decode_bytes(tyrus_encoding_base32_decode, encoded).unwrap(),
                bytes,
                "round trip for `{encoded}`"
            );
        }
    }

    #[test]
    fn strict_base32_rejects_non_canonical_input() {
        let invalid = [
            "my======",
            "MZXW6YQ",
            "MY====",
            "MZXW6YTB======",
            "MZXW6YQ=Y=",
            "1MZXW6===",
            "MZ XW6===",
            "========",
            "MZXW7===",
            "MZ======",
        ];
        for text in invalid {
            assert_eq!(
                decode_bytes(tyrus_encoding_base32_decode, text).map_err(|_| ()),
                Err(()),
                "`{text}` must be rejected by base32"
            );
        }
    }

    #[test]
    fn radix_formats_in_each_supported_base() {
        let cases: &[(i64, i32, &str)] = &[
            (0, 2, "0"),
            (255, 2, "11111111"),
            (255, 8, "377"),
            (255, 10, "255"),
            (255, 16, "ff"),
            (-255, 16, "-ff"),
            (i64::MIN, 10, "-9223372036854775808"),
            (i64::MAX, 16, "7fffffffffffffff"),
        ];
        for &(value, base, expected) in cases {
            tyrus_encoding_clear_error();
            let text = unsafe { owned(tyrus_encoding_radix_format(value, base)) };
            let mut error = EncodingErrorTaken {
                code: TyrusString::null(),
                message: TyrusString::null(),
            };
            unsafe { tyrus_encoding_take_error(&mut error) };
            assert!(
                unsafe { error.code.as_str() }.is_empty(),
                "format({value}, {base})"
            );
            assert_eq!(text, expected);
        }
        tyrus_encoding_clear_error();
        let null = unsafe { tyrus_encoding_radix_format(10, 3) };
        let mut error = EncodingErrorTaken {
            code: TyrusString::null(),
            message: TyrusString::null(),
        };
        unsafe { tyrus_encoding_take_error(&mut error) };
        assert!(null.is_null());
        assert_eq!(unsafe { error.code.as_str() }, "ERR_ENCODING_INVALID_RADIX");
    }

    #[test]
    fn radix_parses_signed_and_unsigned_canonical_input() {
        let value = crate::strings::alloc_string("-ff");
        assert_eq!(
            unsafe { tyrus_encoding_radix_parse_i64(value.borrow(), 16) },
            -255
        );
        unsafe { value.release() };
        let value = crate::strings::alloc_string("ffffffffffffffff");
        assert_eq!(
            unsafe { tyrus_encoding_radix_parse_u64(value.borrow(), 16) },
            u64::MAX
        );
        unsafe { value.release() };
        let value = crate::strings::alloc_string("-9223372036854775808");
        assert_eq!(
            unsafe { tyrus_encoding_radix_parse_i64(value.borrow(), 10) },
            i64::MIN
        );
        unsafe { value.release() };
    }

    #[test]
    fn radix_rejects_invalid_base_signs_and_overflow() {
        let rejected: &[(&str, i32)] = &[
            ("1g", 10),
            ("-0", 1),
            ("10", 3),
            ("+10", 10),
            ("", 10),
            ("FF", 16),
            ("0x10", 16),
            ("12", 2),
            ("9", 8),
        ];
        for &(text, base) in rejected {
            tyrus_encoding_clear_error();
            let value = crate::strings::alloc_string(text);
            let parsed = unsafe { tyrus_encoding_radix_parse_i64(value.borrow(), base) };
            unsafe { value.release() };
            let mut error = EncodingErrorTaken {
                code: TyrusString::null(),
                message: TyrusString::null(),
            };
            unsafe { tyrus_encoding_take_error(&mut error) };
            assert_ne!(unsafe { error.code.as_str() }, "", "`{text}` base {base}");
            assert_eq!(parsed, 0);
        }
        // Overflow: beyond i64 for signed parse, and beyond u64 for unsigned parse.
        let value = crate::strings::alloc_string("18446744073709551616");
        tyrus_encoding_clear_error();
        let parsed = unsafe { tyrus_encoding_radix_parse_u64(value.borrow(), 10) };
        unsafe { value.release() };
        let mut error = EncodingErrorTaken {
            code: TyrusString::null(),
            message: TyrusString::null(),
        };
        unsafe { tyrus_encoding_take_error(&mut error) };
        assert_eq!(
            unsafe { error.code.as_str() },
            "ERR_ENCODING_INPUT_TOO_LARGE"
        );
        assert_eq!(parsed, 0);

        let value = crate::strings::alloc_string("-1");
        tyrus_encoding_clear_error();
        let parsed = unsafe { tyrus_encoding_radix_parse_u64(value.borrow(), 10) };
        unsafe { value.release() };
        let mut error = EncodingErrorTaken {
            code: TyrusString::null(),
            message: TyrusString::null(),
        };
        unsafe { tyrus_encoding_take_error(&mut error) };
        assert_eq!(unsafe { error.code.as_str() }, "ERR_ENCODING_INVALID_RADIX");
        assert_eq!(parsed, 0);
    }
}
