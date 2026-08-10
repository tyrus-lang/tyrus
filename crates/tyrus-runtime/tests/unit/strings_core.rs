//! The string operations tested as functions, without an ABI in the way.
//!
//! These used to be reachable only through `*const c_char`, which meant a test
//! had to build a `CString`, hand over a raw pointer and free what came back —
//! so the cheap cases mostly went untested and the awkward ones (an index
//! landing inside a multi-byte character, a reversed pair, a negative bound)
//! were checked end to end or not at all. The point of the split is that the
//! logic is now ordinary Rust, and the tests can say what they mean.

use super::*;

/// Accented text is where a character index and a byte offset disagree, so it is
/// the shape every index case is written over: `"héllo"` is five characters in
/// six bytes.
const ACCENTED: &str = "héllo";

#[test]
fn counts_characters_rather_than_bytes() {
    assert_eq!(length_of_bytes(ACCENTED.as_bytes()), 5);
    assert_eq!(length_of_bytes("a🚀b".as_bytes()), 3);
    assert_eq!(length_of_bytes(b""), 0);
}

/// The count is defined over bytes that are not continuation bytes, so it holds
/// even where the sequence is not well formed — the constructors run before
/// anything has validated the buffer.
#[test]
fn the_count_is_total_on_bytes_that_are_not_valid_utf8() {
    assert_eq!(length_of_bytes(&[0xff, 0xfe]), 2);
}

#[test]
fn slices_on_character_boundaries() {
    assert_eq!(slice(ACCENTED, 1, 3), "él");
    assert_eq!(slice(ACCENTED, 0, INDEX_UNSET), ACCENTED);
    // A negative bound counts from the end.
    assert_eq!(slice(ACCENTED, -2, INDEX_UNSET), "lo");
    // An empty or inverted range is empty rather than a panic.
    assert_eq!(slice(ACCENTED, 3, 1), "");
    assert_eq!(slice(ACCENTED, 9, 12), "");
}

/// `substring` differs from `slice` in exactly two ways, and both are here: a
/// negative bound clamps to zero instead of counting from the end, and a
/// reversed pair is swapped instead of being empty.
#[test]
fn substring_clamps_and_swaps_where_slice_does_not() {
    assert_eq!(substring(ACCENTED, 3, 1), "él");
    assert_eq!(substring(ACCENTED, -2, 2), "hé");
    assert_eq!(slice(ACCENTED, -2, 2), "");
}

#[test]
fn finds_indices_in_characters() {
    assert_eq!(index_of(ACCENTED, "llo", 0), 2);
    assert_eq!(index_of(ACCENTED, "z", 0), -1);
    assert_eq!(index_of("abcabc", "a", -1), 0);
    // An empty search matches at the clamped starting position.
    assert_eq!(index_of(ACCENTED, "", 2), 2);
    assert_eq!(index_of(ACCENTED, "", 99), 5);
}

/// A negative `from_index` means position zero, as in JavaScript — not "search
/// the whole string". The two used to share a branch, and `"abcabc"
/// .lastIndexOf("a", -1)` answered `3` instead of `0`.
#[test]
fn last_index_of_treats_a_negative_start_as_zero() {
    assert_eq!(last_index_of("abcabc", "a", INDEX_UNSET), 3);
    assert_eq!(last_index_of("abcabc", "a", -1), 0);
    assert_eq!(last_index_of("abcabc", "a", 2), 0);
    assert_eq!(last_index_of("abcabc", "z", INDEX_UNSET), -1);
}

/// Indexing counts characters, and a negative index counts from the end the way
/// `slice` does. That is not what JavaScript's `charAt` does — it returns the
/// empty string for a negative index — and the difference is recorded here
/// rather than silently preserved, since it is the language's existing
/// behaviour and separating the core from the ABI is not the place to change it.
#[test]
fn reads_characters_by_index_counting_a_negative_from_the_end() {
    assert_eq!(char_at(ACCENTED, 1), "é");
    assert_eq!(char_at(ACCENTED, -1), "o");
    assert_eq!(char_at(ACCENTED, -4), "é");
    // Past either end there is no character, and the index is clamped rather
    // than wrapped.
    assert_eq!(char_at(ACCENTED, 9), "");
    assert_eq!(char_at(ACCENTED, -99), "h");

    assert_eq!(char_code_at(ACCENTED, 1), 0xe9);
    assert_eq!(char_code_at(ACCENTED, -1), 'o' as i32);
    assert_eq!(char_code_at(ACCENTED, 9), -1);
}

#[test]
fn counts_occurrences_without_overlap() {
    assert_eq!(count_occurrences("abcabc", "abc"), 2);
    assert_eq!(count_occurrences("aaa", "aa"), 1);
    // An empty needle counts nothing rather than once per position.
    assert_eq!(count_occurrences("abc", ""), 0);
}

#[test]
fn replaces_only_the_first_match() {
    assert_eq!(replace_first("abcabc", "abc", "x"), "xabc");
    assert_eq!(replace_first(ACCENTED, "é", "e"), "hello");
}

#[test]
fn repeats_and_refuses_a_negative_count() {
    assert_eq!(repeat("ab", 3), "ababab");
    assert_eq!(repeat("ab", 0), "");
    assert_eq!(repeat("ab", -5), "");
    assert_eq!(repeat("", 5), "");
}

/// Padding counts characters, so accented text pads to the width the user sees
/// rather than to a byte count.
#[test]
fn pads_to_a_character_width_on_either_side() {
    assert_eq!(pad_start(ACCENTED, 8, "."), "...héllo");
    assert_eq!(pad_end(ACCENTED, 8, "."), "héllo...");
    // The pad text repeats and is cut mid-cycle when it has to be.
    assert_eq!(pad_start("x", 5, "ab"), "ababx");
    // Already long enough, or nothing to pad with.
    assert_eq!(pad_start(ACCENTED, 2, "."), ACCENTED);
    assert_eq!(pad_start(ACCENTED, 8, ""), ACCENTED);
}

#[test]
fn concatenates() {
    assert_eq!(concat(ACCENTED, " world"), "héllo world");
    assert_eq!(concat("", ""), "");
}

#[test]
fn splits_on_a_separator_and_on_nothing() {
    assert_eq!(split("a-b-c", "-"), vec!["a", "b", "c"]);
    // An empty separator splits into characters, not into bytes.
    assert_eq!(split(ACCENTED, ""), vec!["h", "é", "l", "l", "o"]);
    // A separator that never matches gives the whole text back as one piece.
    assert_eq!(split("abc", "-"), vec!["abc"]);
}
