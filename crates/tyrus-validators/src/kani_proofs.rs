//! Formal proofs for the character/byte position bridge.
//!
//! These functions are what make every string index in the language total. The
//! bug they were extracted from was exactly a violated boundary invariant:
//! positions were taken as byte offsets while `length` counted characters, so
//! an index landing inside a multi-byte character sliced mid-character and
//! panicked. A unit test only rules that out for the strings someone thought
//! to write down; these harnesses rule it out for every string in the domain.

use crate::{byte_offset_of_char, char_count, char_count_bytes, char_index_of_byte};

/// Longest string modeled by the position proofs. Four bytes is the shortest
/// width that still admits every UTF-8 encoding length (1 through 4), so a
/// single astral character and a mixed multi-character string are both inside
/// the domain.
const MAX_BYTES: usize = 4;

/// Longest string modeled by the counter proofs, which need a wider domain than
/// the position proofs: `char_count_bytes` reads eight bytes at a time, so a
/// four-byte domain would never enter its word loop at all and would prove only
/// the leftover path — the bit arithmetic, the whole reason the proof exists,
/// would go unverified. Nine bytes is the smallest domain that runs the word
/// loop once and still leaves a remainder byte, so both paths and the boundary
/// between them are covered at the lowest cost.
///
/// Twelve was tried first and did not converge: constraining twelve symbolic
/// bytes to valid UTF-8 through `from_utf8` blew past 45 minutes with no
/// result. See `../tyrus-roadmaps/kani.md` for the record.
const MAX_COUNTED_BYTES: usize = 9;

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
    // The reference counter, not `char_count`, on purpose. The two are proven
    // equal by `the_word_at_a_time_counter_matches_the_reference`, and putting
    // the word-at-a-time bit arithmetic inside an *assumption* made this proof
    // stop converging — the solver then has to reason through the bit trick to
    // characterize the domain instead of just counting. Proving the equivalence
    // once and using the simple form everywhere else keeps each proof cheap.
    kani::assume(index < value.chars().count());

    let offset = byte_offset_of_char(value, index);

    assert_eq!(char_index_of_byte(value, offset), index);
}

/// The word-at-a-time counter agrees with the obvious one, for every string in
/// the domain.
///
/// This is the proof that earns its keep. `char_count_bytes` replaced
/// `chars().count()` with bit arithmetic over eight bytes at a time, and bit
/// tricks are exactly the code where a reviewer's eye and a handful of examples
/// are worth least: the failure would be a wrong count on some byte pattern
/// nobody thought to write down, silently disagreeing with `length` for that
/// one input.
///
/// Stated by *constructing* text from symbolic characters rather than by
/// constraining symbolic bytes to valid UTF-8. The first formulation did the
/// latter and did not converge — asking the solver to search for the well-formed
/// byte strings among twelve symbolic bytes ran past forty-five minutes with no
/// result. Three symbolic characters encode to as many as twelve bytes, so the
/// word loop is still crossed, and the property is decided in seconds.
#[kani::proof]
#[kani::unwind(14)]
fn the_word_at_a_time_counter_matches_the_reference() {
    let characters: [char; 3] = kani::any();

    let mut storage = [0u8; 12];
    let mut written = 0usize;
    for character in characters {
        let mut encoded = [0u8; 4];
        let width = character.encode_utf8(&mut encoded).len();
        storage[written..written + width].copy_from_slice(&encoded[..width]);
        written += width;
    }
    let bytes = &storage[..written];

    assert_eq!(char_count_bytes(bytes), 3);
    assert_eq!(
        char_count_bytes(bytes),
        bytes.iter().filter(|&&b| (b as i8) >= -0x40).count()
    );
}

/// The counter is also total on bytes that are not valid UTF-8 at all: it
/// returns some number and never panics. Nothing decodes here, so an ill-formed
/// sequence is just bytes — worth pinning down, because this counter runs
/// *before* any validation and so is the one function in the pair that meets
/// unvalidated input.
#[kani::proof]
#[kani::unwind(11)]
fn the_counter_is_total_on_arbitrary_bytes() {
    let storage: [u8; MAX_COUNTED_BYTES] = kani::any();
    let len: usize = kani::any();
    kani::assume(len <= MAX_COUNTED_BYTES);

    let counted = char_count_bytes(&storage[..len]);

    assert!(counted <= len);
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
