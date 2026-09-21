//! Formal proofs for the canonical codecs.
//!
//! Every strict decoder in `tyrus:encoding` promises two things: it inverts its
//! encoder, and it accepts nothing the encoder could not have produced. The
//! second promise is the one examples cannot settle, because the inputs that
//! break it are the ones nobody thinks to write: a padding count that matches
//! the length but not the residue, or trailing bits that are not zero. Each
//! codec gets one harness per promise.
//!
//! Three rules keep the models small enough to finish, and each one is the fix
//! for a harness that did not:
//!
//! * **No allocation.** The harnesses call the `*_into` cores with fixed-size
//!   arrays. The first version went through `String` and `Vec`; the verifier
//!   modeled the allocator with every symbolic length, symbolic execution
//!   produced over 600,000 steps for the smallest codec, and the conversion to a
//!   propositional formula exhausted the machine's memory before the solver ran.
//! * **`assert!`, never `assert_eq!`.** A failing `assert_eq!` formats both
//!   operands with `Debug`, which pulls the whole formatting machinery into the
//!   model even though it is never reached.
//! * **Bytes, never `&str`.** `kani.md` records that constraining symbolic bytes
//!   to valid UTF-8 is the search that does not converge; the decoders take
//!   bytes so the text never has to be one.
//!
//! Domains are one encoded group plus a partial one at most, which is where all
//! of the padding and residue rules live; longer inputs repeat the same group
//! logic. Run one harness at a time, under a memory cap so the kernel stops the
//! verifier instead of the editor if a model still grows too large:
//!
//! `systemd-run --user --scope -p MemoryMax=8G -p MemorySwapMax=0 cargo kani -p tyrus-encoding --harness <name>`

use crate::*;

/// Symbolic bytes of a symbolic length up to `N`.
fn bounded<const N: usize>(storage: &[u8; N]) -> &[u8] {
    let len: usize = kani::any();
    kani::assume(len <= N);
    &storage[..len]
}

#[kani::proof]
#[kani::unwind(5)]
fn hex_decode_inverts_hex_encode() {
    let storage: [u8; 2] = kani::any();
    let bytes = bounded(&storage);
    let mut text = [0u8; 4];
    let Some(written) = hex_encode_into(bytes, &mut text) else {
        panic!("four characters hold two bytes");
    };
    let mut decoded = [0u8; 2];
    assert!(hex_decode_into(&text[..written], &mut decoded) == Some(bytes.len()));
    assert!(decoded[..bytes.len()] == *bytes);
}

#[kani::proof]
#[kani::unwind(5)]
fn hex_decode_accepts_only_what_hex_encode_produces() {
    let storage: [u8; 4] = kani::any();
    let text = bounded(&storage);
    let mut decoded = [0u8; 2];
    if let Some(count) = hex_decode_into(text, &mut decoded) {
        let mut again = [0u8; 4];
        let Some(written) = hex_encode_into(&decoded[..count], &mut again) else {
            panic!("four characters hold two bytes");
        };
        assert!(again[..written] == *text);
    }
}

#[kani::proof]
#[kani::unwind(9)]
fn base64_decode_inverts_base64_encode() {
    let url_safe: bool = kani::any();
    let storage: [u8; 4] = kani::any();
    let bytes = bounded(&storage);
    let mut text = [0u8; 8];
    let Some(written) = base64_encode_into(bytes, url_safe, &mut text) else {
        panic!("eight characters hold four bytes");
    };
    let mut decoded = [0u8; 4];
    assert!(base64_decode_into(&text[..written], url_safe, &mut decoded) == Some(bytes.len()));
    assert!(decoded[..bytes.len()] == *bytes);
}

#[kani::proof]
#[kani::unwind(9)]
fn base64_decode_accepts_only_what_base64_encode_produces() {
    let url_safe: bool = kani::any();
    let storage: [u8; 8] = kani::any();
    let text = bounded(&storage);
    let mut decoded = [0u8; 6];
    if let Some(count) = base64_decode_into(text, url_safe, &mut decoded) {
        let mut again = [0u8; 8];
        let Some(written) = base64_encode_into(&decoded[..count], url_safe, &mut again) else {
            panic!(
                "eight characters of text decode to at most six bytes, which re-encode to eight"
            );
        };
        assert!(again[..written] == *text);
    }
}

#[kani::proof]
#[kani::unwind(9)]
fn base32_decode_inverts_base32_encode() {
    let storage: [u8; 5] = kani::any();
    let bytes = bounded(&storage);
    let mut text = [0u8; 8];
    let Some(written) = base32_encode_into(bytes, &mut text) else {
        panic!("eight characters hold five bytes");
    };
    let mut decoded = [0u8; 5];
    assert!(base32_decode_into(&text[..written], &mut decoded) == Some(bytes.len()));
    assert!(decoded[..bytes.len()] == *bytes);
}

#[kani::proof]
#[kani::unwind(9)]
fn base32_decode_accepts_only_what_base32_encode_produces() {
    let storage: [u8; 8] = kani::any();
    let text = bounded(&storage);
    let mut decoded = [0u8; 5];
    if let Some(count) = base32_decode_into(text, &mut decoded) {
        let mut again = [0u8; 8];
        let Some(written) = base32_encode_into(&decoded[..count], &mut again) else {
            panic!("eight characters hold five bytes");
        };
        assert!(again[..written] == *text);
    }
}

/// Every `i64` formats in `base` to text that parses back to the same value,
/// including `i64::MIN`, whose magnitude has no positive `i64` counterpart.
///
/// One harness per base rather than a symbolic base: with a constant divisor the
/// solver reasons about a fixed division instead of a symbolic one, and each
/// base's unwind bound can be its own digit count.
fn radix_round_trip(base: i32) {
    let value: i64 = kani::any();
    let mut buffer = [0u8; RADIX_MAX_LEN];
    let Ok(start) = radix_format_i64_into(value, base, &mut buffer) else {
        panic!("the base is supported");
    };
    assert!(radix_parse_i64(&buffer[start..], base) == Ok(value));
}

/// 64 binary digits, a sign, and one iteration to leave each loop.
#[kani::proof]
#[kani::unwind(67)]
fn radix_parse_inverts_format_in_base_2() {
    radix_round_trip(2);
}

/// 22 octal digits, a sign, and one iteration to leave each loop.
#[kani::proof]
#[kani::unwind(25)]
fn radix_parse_inverts_format_in_base_8() {
    radix_round_trip(8);
}

/// 19 decimal digits, a sign, and one iteration to leave each loop.
#[kani::proof]
#[kani::unwind(22)]
fn radix_parse_inverts_format_in_base_10() {
    radix_round_trip(10);
}

/// 16 hexadecimal digits, a sign, and one iteration to leave each loop.
#[kani::proof]
#[kani::unwind(19)]
fn radix_parse_inverts_format_in_base_16() {
    radix_round_trip(16);
}

/// Parsing never panics and never wraps on arbitrary short text in an
/// arbitrary base; the verifier's own overflow and bounds checks cover the
/// arithmetic, and an unsupported base is always reported as such.
#[kani::proof]
#[kani::unwind(6)]
fn radix_parse_is_total_on_arbitrary_text() {
    let storage: [u8; 4] = kani::any();
    let text = bounded(&storage);
    let base: i32 = kani::any();
    let signed = radix_parse_i64(text, base);
    let unsigned = radix_parse_u64(text, base);
    if !valid_radix_base(base) {
        assert!(signed == Err(RadixFailure::InvalidBase));
        assert!(unsigned == Err(RadixFailure::InvalidBase));
    }
}
