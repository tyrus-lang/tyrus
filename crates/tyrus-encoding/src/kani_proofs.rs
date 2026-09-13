//! Formal proofs for the canonical codecs.
//!
//! Every strict decoder in `tyrus:encoding` promises two things: it inverts its
//! encoder, and it accepts nothing the encoder could not have produced. The
//! second promise is the one examples cannot settle, because the inputs that
//! break it are the ones nobody thinks to write: a padding count that matches
//! the length but not the residue, or trailing bits that are not zero. Each
//! harness below states both promises as one property over every input in a
//! bounded domain: `decode(text) == Some(bytes)` implies `encode(bytes) == text`,
//! and `decode(encode(bytes)) == Some(bytes)`.
//!
//! Text is modeled as symbolic bytes, never as a symbolic `&str`. The decoders
//! take bytes for exactly this reason: `kani.md` records that constraining
//! symbolic bytes to valid UTF-8 is the search that does not converge.
//!
//! Domains are one encoded group plus a partial one at most, which is where all
//! of the padding and residue rules live; longer inputs repeat the same group
//! logic. Run each harness with
//! `cargo kani -p tyrus-encoding --harness <name>`.

use crate::*;

/// Symbolic bytes of a symbolic length up to `N`.
fn bounded_bytes<const N: usize>(storage: &[u8; N]) -> &[u8] {
    let len: usize = kani::any();
    kani::assume(len <= N);
    &storage[..len]
}

/// Hexadecimal: two bytes are two full pairs, and four symbolic text bytes
/// cover every pair shape, including odd length and mixed-case digits.
#[kani::proof]
#[kani::unwind(6)]
fn hex_decode_accepts_exactly_the_canonical_encoding() {
    let storage: [u8; 2] = kani::any();
    let bytes = bounded_bytes(&storage);
    assert_eq!(
        hex_decode(hex_encode(bytes).as_bytes()).as_deref(),
        Some(bytes)
    );

    let text_storage: [u8; 4] = kani::any();
    let text = bounded_bytes(&text_storage);
    if let Some(decoded) = hex_decode(text) {
        assert_eq!(hex_encode(&decoded).as_bytes(), text);
    }
}

/// Base64, both alphabets: up to four bytes spans one full group and one
/// partial group, and eight symbolic text bytes cover every padding count and
/// residue the standard and URL-safe rules distinguish.
#[kani::proof]
#[kani::unwind(10)]
fn base64_decode_accepts_exactly_the_canonical_encoding() {
    let url_safe: bool = kani::any();

    let storage: [u8; 4] = kani::any();
    let bytes = bounded_bytes(&storage);
    let encoded = base64_encode(bytes, url_safe);
    assert_eq!(
        base64_decode(encoded.as_bytes(), url_safe).as_deref(),
        Some(bytes)
    );

    let text_storage: [u8; 8] = kani::any();
    let text = bounded_bytes(&text_storage);
    if let Some(decoded) = base64_decode(text, url_safe) {
        assert_eq!(base64_encode(&decoded, url_safe).as_bytes(), text);
    }
}

/// Base32: one group of up to five bytes, and eight symbolic text bytes, the
/// only length a non-empty canonical group can have.
#[kani::proof]
#[kani::unwind(10)]
fn base32_decode_accepts_exactly_the_canonical_encoding() {
    let storage: [u8; 5] = kani::any();
    let bytes = bounded_bytes(&storage);
    assert_eq!(
        base32_decode(base32_encode(bytes).as_bytes()).as_deref(),
        Some(bytes)
    );

    let text_storage: [u8; 8] = kani::any();
    let text = bounded_bytes(&text_storage);
    if let Some(decoded) = base32_decode(text) {
        assert_eq!(base32_encode(&decoded).as_bytes(), text);
    }
}

/// Radix: every `i64` in every supported base formats to text that parses back
/// to the same value, including `i64::MIN`, whose magnitude has no positive
/// `i64` counterpart. The unwind bound is 64 binary digits plus the sign.
#[kani::proof]
#[kani::unwind(67)]
fn radix_parse_inverts_format_for_every_i64() {
    let value: i64 = kani::any();
    let base = match kani::any::<u8>() % 4 {
        0 => 2,
        1 => 8,
        2 => 10,
        _ => 16,
    };
    let text = radix_format_i64(value, base).expect("the base is supported");
    assert_eq!(radix_parse_i64(text.as_bytes(), base), Ok(value));
}

/// Radix: parsing never panics and never wraps. Over short symbolic text in a
/// symbolic base, the result is either a value within range or a failure; the
/// verifier's own overflow checks cover the arithmetic in between.
#[kani::proof]
#[kani::unwind(6)]
fn radix_parse_is_total_on_arbitrary_text() {
    let storage: [u8; 4] = kani::any();
    let text = bounded_bytes(&storage);
    let base: i32 = kani::any();
    let signed = radix_parse_i64(text, base);
    let unsigned = radix_parse_u64(text, base);
    if !valid_radix_base(base) {
        assert_eq!(signed, Err(RadixFailure::InvalidBase));
        assert_eq!(unsigned, Err(RadixFailure::InvalidBase));
    }
}
