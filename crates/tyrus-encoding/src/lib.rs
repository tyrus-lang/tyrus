//! Pure canonical codecs behind `tyrus:encoding`.
//!
//! This crate holds the rules of every codec and nothing else: no FFI, no C
//! allocator, no thread-local error slot, and no process abort. The runtime maps
//! a `None` or a [`RadixFailure`] to its own `EncodingError` codes. Keeping the
//! rules here, away from the ABI, is what lets them be verified formally: the
//! runtime crate cannot be compiled by the verifier, and a harness that modeled
//! its raw pointers would prove the model rather than the codec.
//!
//! Decoders take bytes rather than `&str`. A decoder only ever inspects ASCII,
//! and taking bytes keeps the proofs off `from_utf8` over symbolic input, which
//! is the search `kani.md` records as the one that does not converge.

#![forbid(unsafe_code)]

const BASE64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const BASE64URL_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
const BASE32_ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// Joins byte pairs into UTF-16 code units in the requested byte order.
///
/// Returns `None` for an odd byte count: half a code unit is malformed input,
/// not something to pad or drop.
pub fn utf16_from_bytes(bytes: &[u8], little_endian: bool) -> Option<Vec<u16>> {
    if !bytes.len().is_multiple_of(2) {
        return None;
    }
    // `as_chunks` gives `[u8; 2]` directly, which is what `from_le_bytes` and
    // `from_be_bytes` take: the pair's length is in the type, so there is no
    // indexing left to bounds-check. The remainder is empty by the guard above.
    Some(
        bytes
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
            .collect(),
    )
}

/// Decodes UTF-16 code units. The strict form returns `None` for an unpaired
/// surrogate; the lossy form replaces each one with U+FFFD.
pub fn decode_utf16(units: &[u16], lossy: bool) -> Option<String> {
    let decoded = std::char::decode_utf16(units.iter().copied());
    if lossy {
        Some(
            decoded
                .map(|value| value.unwrap_or(char::REPLACEMENT_CHARACTER))
                .collect(),
        )
    } else {
        decoded.collect::<Result<String, _>>().ok()
    }
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

/// Encodes bytes as lowercase hexadecimal without a prefix.
pub fn hex_encode(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    // A slice holds at most `isize::MAX` bytes, so twice its length fits `usize`.
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(DIGITS[(byte >> 4) as usize] as char);
        out.push(DIGITS[(byte & 0x0f) as usize] as char);
    }
    out
}

/// Decodes complete pairs of lowercase hexadecimal digits.
///
/// Odd length, a prefix, whitespace, uppercase digits, and any other byte make
/// the whole input malformed.
pub fn hex_decode(text: &[u8]) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    // `as_chunks` gives `[u8; 2]` directly: the pair's length is in the type,
    // so there is no indexing left to bounds-check. The remainder is empty by
    // the even-length guard above.
    let mut out = Vec::with_capacity(text.len() / 2);
    for pair in text.as_chunks::<2>().0 {
        let (Some(high), Some(low)) = (hex_nibble(pair[0]), hex_nibble(pair[1])) else {
            return None;
        };
        out.push((high << 4) | low);
    }
    Some(out)
}

/// Encodes bytes as RFC 4648 base64: the standard alphabet with mandatory `=`
/// padding, or the URL-safe alphabet without padding.
pub fn base64_encode(bytes: &[u8], url_safe: bool) -> String {
    let alphabet = if url_safe {
        BASE64URL_ALPHABET
    } else {
        BASE64_ALPHABET
    };
    // Four characters per started group bounds both variants; a slice holds at
    // most `isize::MAX` bytes, so the product cannot overflow `usize`.
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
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
    out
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

/// Decodes the canonical form of one base64 variant, and only that form.
pub fn base64_decode(bytes: &[u8], url_safe: bool) -> Option<Vec<u8>> {
    if bytes.is_empty() {
        return Some(Vec::new());
    }
    let content: &[u8] = if url_safe {
        // Unpadded alphabet: every length except `len % 4 == 1` is meaningful,
        // and `=` is not part of the alphabet at all.
        if bytes.len() % 4 == 1 {
            return None;
        }
        bytes
    } else {
        // Padded alphabet: the length is a multiple of 4 and padding, when
        // present, fills the last group to 4 characters ("==" for 1 byte,
        // "=" for 2).
        if !bytes.len().is_multiple_of(4) {
            return None;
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
            return None;
        }
        if content.contains(&b'=') {
            return None;
        }
        content
    };
    let mut out = Vec::with_capacity(content.len() / 4 * 3);
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    for &byte in content {
        let value = base64_value(byte, url_safe)?;
        // Only the low `bits` bits are still pending; the rest were already
        // written out, so dropping them keeps the shift inside `u32`.
        buffer = ((buffer << 6) | value) & 0x3fff;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    // Canonical encoding: the trailing bits that do not fill a byte must be
    // zero, or the string smuggles extra information past the padding.
    if bits > 0 && buffer & ((1 << bits) - 1) != 0 {
        return None;
    }
    Some(out)
}

/// Encodes bytes as canonical uppercase RFC 4648 base32 with `=` padding.
pub fn base32_encode(bytes: &[u8]) -> String {
    // Eight characters per started group; a slice holds at most `isize::MAX`
    // bytes, so the product cannot overflow `usize`.
    let mut out = String::with_capacity(bytes.len().div_ceil(5) * 8);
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
    out
}

fn base32_value(byte: u8) -> Option<u32> {
    match byte {
        b'A'..=b'Z' => Some((byte - b'A') as u32),
        b'2'..=b'7' => Some((byte - b'2' + 26) as u32),
        _ => None,
    }
}

/// Decodes canonical uppercase base32 with padding, and only that form.
pub fn base32_decode(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.is_empty() {
        return Some(Vec::new());
    }
    if !bytes.len().is_multiple_of(8) {
        return None;
    }
    let padding = bytes.iter().rev().take_while(|&&byte| byte == b'=').count();
    let content = &bytes[..bytes.len() - padding];
    if content.is_empty() || content.contains(&b'=') {
        return None;
    }
    // Valid group sizes cover one byte (2 chars), two (4), three (5), four
    // (7), and a full five-byte group (8). A padding count that leaves any
    // other residue is malformed.
    if !matches!(content.len() % 8, 0 | 2 | 4 | 5 | 7) {
        return None;
    }
    let mut out = Vec::with_capacity(content.len() / 8 * 5);
    let mut buffer: u64 = 0;
    let mut bits: u32 = 0;
    for &byte in content {
        let value = base32_value(byte)?;
        // Only the low `bits` bits are still pending; the rest were already
        // written out, so dropping them keeps the shift inside `u64`.
        buffer = ((buffer << 5) | value as u64) & 0x1fff;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    if bits > 0 && buffer & ((1 << bits) - 1) != 0 {
        return None;
    }
    Some(out)
}

/// Why a radix operation rejected its input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RadixFailure {
    /// The base is not 2, 8, 10, or 16.
    InvalidBase,
    /// The text is empty, carries a forbidden sign or prefix, or holds a digit
    /// outside the base's lowercase alphabet.
    InvalidInput,
    /// The digits spell a value outside the target integer type.
    Overflow,
}

/// Whether `base` is one of the supported radixes.
pub fn valid_radix_base(base: i32) -> bool {
    matches!(base, 2 | 8 | 10 | 16)
}

fn radix_digit(byte: u8, base: u32) -> Option<u32> {
    let value = match byte {
        b'0'..=b'9' => (byte - b'0') as u32,
        // The canonical alphabet is lowercase: uppercase digits are rejected
        // rather than silently normalized, the same rule `hex_decode` follows.
        b'a'..=b'f' => (byte - b'a' + 10) as u32,
        _ => return None,
    };
    (value < base).then_some(value)
}

fn radix_digits(mut magnitude: u64, base: u32, negative: bool) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    // 64 binary digits plus a sign is the longest spelling of any `i64` or `u64`.
    let mut buffer = [0u8; 65];
    let mut start = buffer.len();
    loop {
        start -= 1;
        buffer[start] = DIGITS[(magnitude % base as u64) as usize];
        magnitude /= base as u64;
        if magnitude == 0 {
            break;
        }
    }
    if negative {
        start -= 1;
        buffer[start] = b'-';
    }
    buffer[start..].iter().map(|&byte| byte as char).collect()
}

/// Formats a signed integer in base 2, 8, 10, or 16 with lowercase digits and
/// a leading `-` for negative values.
pub fn radix_format_i64(value: i64, base: i32) -> Result<String, RadixFailure> {
    if !valid_radix_base(base) {
        return Err(RadixFailure::InvalidBase);
    }
    Ok(radix_digits(value.unsigned_abs(), base as u32, value < 0))
}

/// Accumulates digits into a magnitude no larger than `limit`.
///
/// The digits are validated before any arithmetic, so text that is both
/// malformed and too long reports the malformation: a stray character is the
/// more actionable of the two answers.
fn radix_magnitude(digits: &[u8], base: u32, limit: u64) -> Result<u64, RadixFailure> {
    if digits.is_empty() || !digits.iter().all(|&byte| radix_digit(byte, base).is_some()) {
        return Err(RadixFailure::InvalidInput);
    }
    digits.iter().try_fold(0u64, |magnitude, &byte| {
        let digit = radix_digit(byte, base).ok_or(RadixFailure::InvalidInput)?;
        magnitude
            .checked_mul(base as u64)
            .and_then(|value| value.checked_add(digit as u64))
            .filter(|&value| value <= limit)
            .ok_or(RadixFailure::Overflow)
    })
}

/// Parses a signed integer. One leading `-` is allowed; `+`, prefixes,
/// whitespace, separators, and uppercase digits are not.
pub fn radix_parse_i64(text: &[u8], base: i32) -> Result<i64, RadixFailure> {
    if !valid_radix_base(base) {
        return Err(RadixFailure::InvalidBase);
    }
    let base = base as u32;
    match text.split_first() {
        Some((b'-', digits)) => {
            let magnitude = radix_magnitude(digits, base, i64::MIN.unsigned_abs())?;
            // `0 - magnitude` for every magnitude up to `2^63`, which is exactly
            // `i64::MIN`: no intermediate positive value that would overflow.
            Ok(0i64.wrapping_sub_unsigned(magnitude))
        }
        Some((b'+', _)) => Err(RadixFailure::InvalidInput),
        _ => {
            let magnitude = radix_magnitude(text, base, i64::MAX as u64)?;
            Ok(magnitude as i64)
        }
    }
}

/// Parses an unsigned integer. Any sign, prefix, whitespace, separator, or
/// uppercase digit is rejected.
pub fn radix_parse_u64(text: &[u8], base: i32) -> Result<u64, RadixFailure> {
    if !valid_radix_base(base) {
        return Err(RadixFailure::InvalidBase);
    }
    radix_magnitude(text, base as u32, u64::MAX)
}

#[cfg(kani)]
mod kani_proofs;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trips_and_rejects_non_canonical_text() {
        let bytes = [0xde, 0xad, 0xbe, 0xef, 0x00, 0xff];
        assert_eq!(hex_encode(&bytes), "deadbeef00ff");
        assert_eq!(hex_decode(b"deadbeef00ff").unwrap(), bytes);
        for text in ["abc", "0x41", "41 42", "ZZ", "DEad", "4"] {
            assert_eq!(hex_decode(text.as_bytes()), None, "`{text}`");
        }
    }

    #[test]
    fn base64_variants_round_trip_rfc_4648_vectors() {
        for (bytes, standard, url) in [
            (&b""[..], "", ""),
            (b"f", "Zg==", "Zg"),
            (b"fo", "Zm8=", "Zm8"),
            (b"foo", "Zm9v", "Zm9v"),
            (b"foob", "Zm9vYg==", "Zm9vYg"),
            (&[0xfb, 0xff][..], "+/8=", "-_8"),
        ] {
            assert_eq!(base64_encode(bytes, false), standard);
            assert_eq!(base64_encode(bytes, true), url);
            assert_eq!(base64_decode(standard.as_bytes(), false).unwrap(), bytes);
            assert_eq!(base64_decode(url.as_bytes(), true).unwrap(), bytes);
        }
        for text in [
            "Zg",
            "Zg=",
            "Zg===",
            "Zg=c",
            "Z===",
            "-_-_",
            "Z g=",
            "AAEC3q2+7z==",
        ] {
            assert_eq!(base64_decode(text.as_bytes(), false), None, "`{text}`");
        }
        for text in ["Zg==", "+/8", "1", "Zh"] {
            assert_eq!(base64_decode(text.as_bytes(), true), None, "`{text}`");
        }
    }

    #[test]
    fn base32_round_trips_rfc_4648_vectors() {
        for (bytes, encoded) in [
            (&b""[..], ""),
            (b"f", "MY======"),
            (b"fo", "MZXQ===="),
            (b"foo", "MZXW6==="),
            (b"foob", "MZXW6YQ="),
            (b"fooba", "MZXW6YTB"),
            (b"foobar", "MZXW6YTBOI======"),
        ] {
            assert_eq!(base32_encode(bytes), encoded);
            assert_eq!(base32_decode(encoded.as_bytes()).unwrap(), bytes);
        }
        for text in ["my======", "MZXW6YQ", "========", "MZXW7===", "MZ======"] {
            assert_eq!(base32_decode(text.as_bytes()), None, "`{text}`");
        }
    }

    #[test]
    fn utf16_rejects_odd_bytes_and_unpaired_surrogates() {
        assert_eq!(utf16_from_bytes(&[0x41], true), None);
        assert_eq!(
            utf16_from_bytes(&[0x41, 0x00, 0x3d, 0xd8], true).unwrap(),
            [0x0041, 0xd83d]
        );
        assert_eq!(decode_utf16(&[0xd800], false), None);
        assert_eq!(decode_utf16(&[0xd800], true).unwrap(), "\u{fffd}");
        assert_eq!(
            decode_utf16(&[0x0041, 0xd83d, 0xde00], false).unwrap(),
            "A😀"
        );
    }

    #[test]
    fn radix_formats_and_parses_every_base_at_the_limits() {
        for (value, base, text) in [
            (0, 2, "0"),
            (255, 2, "11111111"),
            (255, 8, "377"),
            (-255, 16, "-ff"),
            (i64::MIN, 10, "-9223372036854775808"),
            (
                i64::MIN,
                2,
                "-1000000000000000000000000000000000000000000000000000000000000000",
            ),
            (i64::MAX, 16, "7fffffffffffffff"),
        ] {
            assert_eq!(radix_format_i64(value, base).unwrap(), text);
            assert_eq!(radix_parse_i64(text.as_bytes(), base), Ok(value));
        }
        assert_eq!(radix_parse_u64(b"ffffffffffffffff", 16), Ok(u64::MAX));
        assert_eq!(radix_format_i64(10, 3), Err(RadixFailure::InvalidBase));
    }

    #[test]
    fn radix_parse_separates_invalid_input_from_overflow() {
        use RadixFailure::*;
        for (text, base, failure) in [
            ("", 10, InvalidInput),
            ("-", 10, InvalidInput),
            ("+10", 10, InvalidInput),
            ("FF", 16, InvalidInput),
            ("0x10", 16, InvalidInput),
            ("12", 2, InvalidInput),
            ("9", 8, InvalidInput),
            ("10", 3, InvalidBase),
            ("9223372036854775808", 10, Overflow),
            ("-9223372036854775809", 10, Overflow),
            ("99999999999999999999z", 10, InvalidInput),
        ] {
            assert_eq!(
                radix_parse_i64(text.as_bytes(), base),
                Err(failure),
                "`{text}`"
            );
        }
        assert_eq!(radix_parse_u64(b"-1", 10), Err(InvalidInput));
        assert_eq!(radix_parse_u64(b"18446744073709551616", 10), Err(Overflow));
    }
}
