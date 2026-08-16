//! Bounded formal proofs for the character/byte bridge of string indices.
//!
//! This module is compiled only by Kani. The property it pins down is the one
//! every indexed string method depends on: a character index converts to a byte
//! offset that is a real character boundary, so slicing at it can never split a
//! character. Getting this wrong is not a wrong answer but a panic in the
//! middle of a program — `byte index 2 is not a char boundary` — which is what
//! `"héllo".slice(0, 2)` used to do.
//!
//! Following the convention in `../tyrus-roadmaps/kani.md`: the text is
//! *built* from symbolic `char`s rather than restricting symbolic bytes to
//! valid UTF-8. Making the solver search for well-formed byte sequences is what
//! made an earlier proof of this same property fail to converge.

use crate::{char_byte_offset, char_count, char_index_at_byte, normalize_char_index};

/// Characters per symbolic string. Three is enough to place an index before,
/// inside and after a multi-byte character, and keeps the encoded text at
/// 12 bytes worst case.
const MAX_CHARS: usize = 3;

/// One symbolic character, drawn from a representative of each UTF-8 width.
///
/// **Declared bound.** A fully symbolic `char` ranges over all of Unicode minus
/// the surrogate range, and CBMC does not decide these harnesses within ten
/// minutes when the text is built from those — the encoder runs symbolically
/// for every position. The property under proof is about *width*: how many
/// bytes a character occupies, and therefore where the next one starts. Four
/// characters, one per width, cover that dimension exactly, and the harnesses
/// then decide in seconds. What this does not cover is any behaviour that
/// depends on a character's identity rather than its width, of which these
/// functions have none: every one of them only ever counts or locates.
fn symbolic_char() -> char {
    let width: u8 = kani::any();
    kani::assume(width < 4);
    match width {
        0 => 'a',  // 1 byte
        1 => 'é',  // 2 bytes
        2 => '€',  // 3 bytes
        _ => '🚀', // 4 bytes
    }
}

/// A symbolic string of up to [`MAX_CHARS`] characters, built by encoding
/// symbolic `char`s so it is valid UTF-8 by construction. Never by restricting
/// symbolic *bytes* to valid UTF-8: making the solver search for well-formed
/// sequences is what kept the earlier form of this proof from converging.
fn symbolic_text() -> String {
    let count: usize = kani::any();
    kani::assume(count <= MAX_CHARS);
    let mut text = String::new();
    for _ in 0..count {
        text.push(symbolic_char());
    }
    text
}

#[kani::proof]
#[kani::unwind(5)]
fn a_character_index_always_lands_on_a_character_boundary() {
    let text = symbolic_text();
    let index: usize = kani::any();
    kani::assume(index <= MAX_CHARS);

    let offset = char_byte_offset(&text, index);

    // The offset is inside the text and never splits a character, which is
    // exactly the precondition `&text[offset..]` needs.
    assert!(offset <= text.len());
    assert!(text.is_char_boundary(offset));
}

#[kani::proof]
#[kani::unwind(5)]
fn an_index_past_the_last_character_lands_on_the_end() {
    let text = symbolic_text();
    let index: usize = kani::any();
    kani::assume(index >= char_count(&text) && index <= MAX_CHARS);

    // Reaching past the end yields the end, so a caller clamping a range gets
    // an empty slice rather than an out-of-bounds one.
    assert_eq!(char_byte_offset(&text, index), text.len());
}

#[kani::proof]
#[kani::unwind(5)]
fn a_character_position_survives_the_round_trip_through_bytes() {
    let text = symbolic_text();
    let index: usize = kani::any();
    kani::assume(index < char_count(&text));

    let offset = char_byte_offset(&text, index);

    // Converting a position to bytes and back is the identity, which is what
    // lets a search report its result in the units the program uses.
    assert_eq!(char_index_at_byte(&text, offset), index as i64);
}

#[kani::proof]
#[kani::unwind(5)]
fn a_normalized_index_never_leaves_the_character_range() {
    let text = symbolic_text();
    let count = char_count(&text);
    let index: i64 = kani::any();

    let normalized = normalize_char_index(index, count);

    // Whatever the program passes — a large positive, a negative counting back
    // from the end, a value below `-count` — the result is a position this
    // string actually has, so no caller has to bounds-check again.
    assert!(normalized <= count);
    assert!(text.is_char_boundary(char_byte_offset(&text, normalized)));
}

#[kani::proof]
#[kani::unwind(5)]
fn a_negative_index_counts_back_from_the_end() {
    let count: usize = kani::any();
    kani::assume(count <= MAX_CHARS);
    let back: i64 = kani::any();
    kani::assume(back > 0 && back <= count as i64);

    // `-1` is the last character, not the first, and never wraps around.
    assert_eq!(normalize_char_index(-back, count), count - back as usize);
}
