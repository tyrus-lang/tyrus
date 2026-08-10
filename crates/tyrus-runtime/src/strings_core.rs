//! What the string operations compute, separated from how they cross the ABI.
//!
//! Every function here takes `&str` and returns a `String`, an index or a
//! boolean. None of them knows what a `*const c_char` is, and none allocates a
//! representation — the entry points in [`crate::strings`] do that.
//!
//! # Why the split exists
//!
//! The representation is moving from a NUL-terminated pointer to a pointer plus
//! a length (see `../tyrus-roadmaps/string-representation.md`), and that change
//! is atomic across the whole FFI surface. Every one of these operations had its
//! logic braided together with three ABI concerns: reading a C string in,
//! deciding what a null pointer means, and allocating a C string out. Migrating
//! them in that state means rewriting the logic and the boundary in the same
//! edit, on two hundred functions, with the tree red throughout.
//!
//! Split, the boundary is the only thing left to change. `slice` computes a
//! substring; whether that substring is handed back as a `CString` or as a
//! sixteen-byte value is a question the caller answers. The flip rewrites the
//! answer once per function instead of rewriting the function.
//!
//! # Indices are characters
//!
//! Every index and length in this module counts Unicode scalar values, never
//! UTF-8 bytes, so that positions agree with `length` and `chars()`. The
//! conversion to byte offsets happens here and stays here.

use tyrus_validators::{
    byte_offset_of_char as byte_offset, char_count as char_len, char_index_of_byte as char_index,
};

/// Sentinel the generated code passes for an omitted trailing index argument
/// (`slice(start)`, `lastIndexOf(search)`). It has to be a value no real index
/// can take: a string cannot hold `i64::MAX` code points.
pub(crate) const INDEX_UNSET: i64 = i64::MAX;

/// Resolves a possibly-negative index against a length, the way `slice` does:
/// a negative index counts from the end, and both ends clamp.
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

/// The number of characters. This is what `length` returns.
///
/// Counted over the raw bytes rather than the decoded text: a character is any
/// byte that is not a continuation byte, which is a property of the byte and
/// does not need the sequence to be well formed.
///
/// This is the one operation the new representation deletes outright — the count
/// will be a field read, and nothing will call this on a value that already
/// carries it.
pub(crate) fn length_of_bytes(bytes: &[u8]) -> i64 {
    tyrus_validators::char_count_bytes(bytes) as i64
}

/// The character at `index`, or the empty string when there is none.
///
/// A negative index counts from the end, as in `slice` — not the JavaScript
/// behaviour for `charAt`, but the behaviour this language already had, and the
/// split is not the place to change it.
pub(crate) fn char_at(text: &str, index: i64) -> String {
    let index = normalize_index(index, char_len(text) as i64) as usize;
    text.chars()
        .nth(index)
        .map(String::from)
        .unwrap_or_default()
}

/// The code point at `index`, or `-1` when there is none. Indexes as
/// [`char_at`] does.
pub(crate) fn char_code_at(text: &str, index: i64) -> i32 {
    let index = normalize_index(index, char_len(text) as i64) as usize;
    text.chars()
        .nth(index)
        .map_or(-1, |character| character as i32)
}

pub(crate) fn count_occurrences(text: &str, search: &str) -> i64 {
    if search.is_empty() {
        return 0;
    }
    text.matches(search).count() as i64
}

pub(crate) fn index_of(text: &str, search: &str, from_index: i64) -> i64 {
    let len = char_len(text);
    if search.is_empty() {
        return clamp_byte_index(from_index, len) as i64;
    }
    let from = from_index.max(0) as usize;
    if from >= len {
        return -1;
    }
    let start = byte_offset(text, from);
    text[start..]
        .find(search)
        .map(|offset| char_index(text, start + offset) as i64)
        .unwrap_or(-1)
}

pub(crate) fn last_index_of(text: &str, search: &str, from_index: i64) -> i64 {
    let len = char_len(text);
    if search.is_empty() {
        return clamp_byte_index(from_index, len) as i64;
    }
    let search_len = char_len(search);
    // Exclusive end of the window to search, in code points: a match has to
    // *start* at or before `from_index`, so the window extends past it by the
    // length of the search text.
    //
    // A negative `from_index` means position zero, not "search everything".
    // Those two used to share a branch, which made `"abcabc".lastIndexOf("a",
    // -1)` answer `3` where JavaScript answers `0`. They are distinguishable
    // only because an omitted argument arrives as `INDEX_UNSET` rather than
    // as `-1`.
    //
    // The negative case is tested before any `as usize`, since casting a
    // negative to `usize` produces a huge number that would pass an `>= len`
    // test and land back on the wrong branch.
    let window_end = if from_index == INDEX_UNSET {
        len
    } else if from_index < 0 {
        search_len.min(len)
    } else if from_index as usize >= len {
        len
    } else {
        (from_index as usize)
            .min(len.saturating_sub(search_len))
            .saturating_add(search_len)
    };
    if window_end < search_len {
        return -1;
    }
    let end = byte_offset(text, window_end);
    text[..end]
        .rfind(search)
        .map(|offset| char_index(text, offset) as i64)
        .unwrap_or(-1)
}

/// `slice`, where a negative bound counts from the end.
pub(crate) fn slice(text: &str, start: i64, end: i64) -> &str {
    let len = char_len(text) as i64;
    let start = normalize_index(start, len);
    let end = if end == INDEX_UNSET {
        len
    } else {
        normalize_index(end, len)
    };
    if start >= end {
        return "";
    }
    &text[byte_offset(text, start as usize)..byte_offset(text, end as usize)]
}

/// `substring`, which clamps a negative bound to zero rather than counting from
/// the end, and swaps the pair when they arrive reversed.
pub(crate) fn substring(text: &str, start: i64, end: i64) -> &str {
    let len = char_len(text) as i64;
    let start = start.clamp(0, len);
    let end = if end == INDEX_UNSET {
        len
    } else {
        end.clamp(0, len)
    };
    let (start, end) = if start > end {
        (end, start)
    } else {
        (start, end)
    };
    if start >= end {
        return "";
    }
    &text[byte_offset(text, start as usize)..byte_offset(text, end as usize)]
}

pub(crate) fn replace_first(text: &str, search: &str, replacement: &str) -> String {
    text.replacen(search, replacement, 1)
}

pub(crate) fn repeat(text: &str, count: i64) -> String {
    let count = count.max(0) as usize;
    if count == 0 || text.is_empty() {
        return String::new();
    }
    text.repeat(count)
}

/// The padding to place beside `text` to reach `target_length` characters, or
/// `None` when the text is already long enough or there is nothing to pad with.
///
/// Returning the padding rather than the padded string is what lets both
/// `padStart` and `padEnd` share this: they differ only in which side it goes.
fn padding(text: &str, target_length: i64, pad: &str) -> Option<String> {
    let target = target_length.max(0) as usize;
    let len = char_len(text);
    if len >= target || pad.is_empty() {
        return None;
    }
    Some(pad.chars().cycle().take(target - len).collect())
}

pub(crate) fn pad_start(text: &str, target_length: i64, pad: &str) -> String {
    match padding(text, target_length, pad) {
        Some(padding) => format!("{padding}{text}"),
        None => text.to_string(),
    }
}

pub(crate) fn pad_end(text: &str, target_length: i64, pad: &str) -> String {
    match padding(text, target_length, pad) {
        Some(padding) => format!("{text}{padding}"),
        None => text.to_string(),
    }
}

pub(crate) fn concat(text: &str, other: &str) -> String {
    let mut result = String::with_capacity(text.len() + other.len());
    result.push_str(text);
    result.push_str(other);
    result
}

/// The pieces `split` produces. An empty separator splits into characters, as
/// it does in JavaScript.
pub(crate) fn split<'a>(text: &'a str, separator: &str) -> Vec<&'a str> {
    if separator.is_empty() {
        text.split("").filter(|part| !part.is_empty()).collect()
    } else {
        text.split(separator).collect()
    }
}

#[cfg(test)]
#[path = "../tests/unit/strings_core.rs"]
mod tests;
