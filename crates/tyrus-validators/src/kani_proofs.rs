//! Formal proofs for the character/byte position bridge.
//!
//! These functions are what make every string index in the language total. The
//! bug they were extracted from was exactly a violated boundary invariant:
//! positions were taken as byte offsets while `length` counted characters, so
//! an index landing inside a multi-byte character sliced mid-character and
//! panicked. A unit test only rules that out for the strings someone thought
//! to write down; these harnesses rule it out for every string in the domain.

use crate::{byte_offset_of_char, char_count, char_index_of_byte};

/// Longest string modeled. Four bytes is the shortest width that still admits
/// every UTF-8 encoding length (1 through 4), so a single astral character and
/// a mixed multi-character string are both inside the domain.
const MAX_BYTES: usize = 4;

/// A nondeterministic string of up to `MAX_BYTES` bytes.
///
/// Built by constraining nondeterministic bytes to valid UTF-8 rather than by
/// assembling characters, so the domain includes every encoding shape the
/// decoder can meet — including the multi-byte sequences the original bug hid
/// in. Ill-formed byte strings are outside the domain: `text()` is only ever
/// reached through a `&str`, whose validity is the caller's invariant.
fn any_utf8(storage: &[u8]) -> Option<&str> {
    core::str::from_utf8(storage).ok()
}

/// The offset handed back for any index is always inside the string and always
/// on a character boundary — the two facts that make `&value[offset..]` total.
/// This is the invariant whose absence produced `start byte index 2 is not a
/// char boundary` at runtime.
#[kani::proof]
#[kani::unwind(5)]
fn byte_offset_of_char_lands_on_a_character_boundary() {
    let storage: [u8; MAX_BYTES] = kani::any();
    let len: usize = kani::any();
    kani::assume(len <= MAX_BYTES);
    let Some(value) = any_utf8(&storage[..len]) else {
        return;
    };

    let index: usize = kani::any();

    let offset = byte_offset_of_char(value, index);

    assert!(offset <= value.len());
    assert!(value.is_char_boundary(offset));
}

/// An index at or past the end saturates at the string's byte length instead of
/// wrapping or overflowing, so an out-of-range position yields an empty slice
/// rather than a panic. Covers the whole unbounded tail of the index domain,
/// including `usize::MAX`.
#[kani::proof]
#[kani::unwind(5)]
fn an_out_of_range_index_saturates_at_the_end() {
    let storage: [u8; MAX_BYTES] = kani::any();
    let len: usize = kani::any();
    kani::assume(len <= MAX_BYTES);
    let Some(value) = any_utf8(&storage[..len]) else {
        return;
    };

    let index: usize = kani::any();
    kani::assume(index >= char_count(value));

    assert_eq!(byte_offset_of_char(value, index), value.len());
}

/// Converting a position to bytes and back is the identity for every index
/// inside the string. This is what keeps `length`, `indexOf` and `charAt`
/// speaking the same unit: a position that survives the round trip cannot mean
/// one thing to a search and another to a slice.
#[kani::proof]
#[kani::unwind(5)]
fn a_position_survives_the_round_trip_through_bytes() {
    let storage: [u8; MAX_BYTES] = kani::any();
    let len: usize = kani::any();
    kani::assume(len <= MAX_BYTES);
    let Some(value) = any_utf8(&storage[..len]) else {
        return;
    };

    let index: usize = kani::any();
    kani::assume(index < char_count(value));

    let offset = byte_offset_of_char(value, index);

    assert_eq!(char_index_of_byte(value, offset), index);
}

/// Characters are counted, never bytes: the count never exceeds the byte length
/// and only equals it when every character is one byte wide. A regression that
/// swapped the unit back would break one side or the other here.
#[kani::proof]
#[kani::unwind(5)]
fn char_count_never_exceeds_the_byte_length() {
    let storage: [u8; MAX_BYTES] = kani::any();
    let len: usize = kani::any();
    kani::assume(len <= MAX_BYTES);
    let Some(value) = any_utf8(&storage[..len]) else {
        return;
    };

    let characters = char_count(value);

    assert!(characters <= value.len());
    assert_eq!(characters == value.len(), value.is_ascii());
}
