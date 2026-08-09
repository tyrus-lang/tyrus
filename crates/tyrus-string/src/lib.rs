//! The native representation of a `string`.
//!
//! A `string` is a NUL-terminated UTF-8 buffer that carries its own byte length
//! and character count, in sixteen bytes. Nothing here is wired into the
//! compiler yet — see `../tyrus-roadmaps/string-representation.md` for the
//! phases that do that.
//!
//! # Why not the shape Rust uses
//!
//! Rust's `String` is twenty-four bytes: pointer, capacity, length. Two of
//! those do not fit this language.
//!
//! *Capacity* exists so a buffer can grow in place. Tyrus strings are
//! immutable — every operation returns a new string — so nothing ever grows and
//! there is no capacity to track. Dropping that field is what leaves room for a
//! character count inside sixteen bytes, and sixteen is the System V threshold:
//! at that size a struct travels in two registers, and at twenty-four it goes
//! through memory.
//!
//! *Length in bytes* is all Rust records, because `String::len()` is defined as
//! a byte count; `"héllo".len()` is `6` there, and Rust caches no character
//! count at all, leaving `chars().count()` linear. Tyrus defines `length` as
//! characters, so a byte count alone would answer the wrong question. Both are
//! stored here, and the character count is what `length` reads.
//!
//! # Why the buffer stays NUL-terminated
//!
//! Rust has no reason to NUL-terminate and does not. Tyrus does: a `string` is
//! handed straight to `printf` and to the C ABI of the native runtime, and a
//! representation without a terminator would need a NUL-terminated copy at
//! every one of those crossings — an allocation and a copy per call, on the
//! path this representation exists to make cheaper.
//!
//! # Ownership
//!
//! The high bit of the byte length says whether the buffer belongs to this
//! value. A static buffer (a literal in `.rodata`) must never be freed and a
//! heap buffer must be freed exactly once, and confusing the two is not a leak
//! but a crash. That bit is the single source of truth for the question.
//!
//! The type is deliberately neither `Copy` nor `Clone`: two values that both
//! believe they own one buffer is the shape of a double free.

use std::ffi::{c_char, CStr};

#[cfg(kani)]
mod kani_proofs;

/// Marks the buffer as owned by the value holding it, in the high bit of the
/// byte length.
const OWNED: u32 = 1 << 31;

/// Longest string representable, in bytes, since the high bit of the length
/// field carries ownership instead. Two gibibytes of text in one string is far
/// past anything this language is meant to hold, and the limit is checked
/// rather than assumed: every constructor rejects a longer buffer instead of
/// silently overwriting the ownership bit with a length.
pub const MAX_BYTE_LEN: usize = (OWNED - 1) as usize;

/// A `string` as the generated code sees it.
///
/// `#[repr(C)]` because this is an ABI type: the field order is a contract with
/// the code the compiler emits, not an implementation detail.
#[repr(C)]
#[derive(Debug)]
pub struct TyrusString {
    /// UTF-8 bytes, always NUL-terminated. The NUL is not counted in `bytes`.
    ptr: *const u8,
    /// Byte length without the NUL, with [`OWNED`] in the high bit.
    bytes: u32,
    /// Character count — Unicode scalar values — which is what `length` reads.
    chars: u32,
}

impl TyrusString {
    /// A string over a buffer that outlives the program and must never be
    /// freed, such as a literal the compiler placed in `.rodata`.
    pub fn from_static(text: &'static CStr) -> Option<Self> {
        // Safety: a `&'static CStr` is NUL-terminated, valid for reads for the
        // whole program, and never freed — exactly the borrowed contract.
        unsafe { Self::borrowed(text.as_ptr()) }
    }

    /// A string over a heap buffer this value takes responsibility for freeing.
    ///
    /// # Safety
    ///
    /// `ptr` must be non-null, NUL-terminated, hold valid UTF-8, and be a live
    /// allocation that nothing else will free. Ownership moves into the return
    /// value.
    pub unsafe fn from_owned(ptr: *mut c_char) -> Option<Self> {
        Some(unsafe { Self::borrowed(ptr) }?.into_owned())
    }

    /// Marks the buffer as this value's to free. Consuming rather than mutating
    /// in place, so the borrowed value cannot outlive the claim.
    fn into_owned(mut self) -> Self {
        self.bytes |= OWNED;
        self
    }

    /// A string over a buffer owned by someone else, which this value will
    /// never free.
    ///
    /// # Safety
    ///
    /// `ptr` must be non-null, NUL-terminated and hold valid UTF-8, and the
    /// buffer must outlive the returned value.
    pub unsafe fn borrowed(ptr: *const c_char) -> Option<Self> {
        if ptr.is_null() {
            return None;
        }
        let bytes = unsafe { CStr::from_ptr(ptr) }.to_bytes();
        Self::from_bytes(bytes)
    }

    /// Builds the value from the buffer's bytes, excluding the terminator.
    ///
    /// Split out from the constructors deliberately. What they do besides this
    /// is find the NUL, which is `strlen` — a foreign C function, unmodelable by
    /// the verifier and not this crate's logic anyway. Everything that *is* this
    /// crate's logic lives here, over a plain slice, where it can be proved.
    fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let (bytes_field, chars_field) = Self::length_fields(bytes)?;
        Some(Self {
            ptr: bytes.as_ptr(),
            bytes: bytes_field,
            chars: chars_field,
        })
    }

    /// The two length fields for a buffer, or `None` when it is too long to
    /// describe without overwriting the ownership bit.
    fn length_fields(bytes: &[u8]) -> Option<(u32, u32)> {
        if bytes.len() > MAX_BYTE_LEN {
            return None;
        }
        Some((
            bytes.len() as u32,
            tyrus_validators::char_count_bytes(bytes) as u32,
        ))
    }

    /// The number of characters, in constant time. This is what `length`
    /// returns, and reading it is the point of the whole representation.
    pub fn char_len(&self) -> usize {
        self.chars as usize
    }

    /// The number of UTF-8 bytes, without the terminator, in constant time.
    pub fn byte_len(&self) -> usize {
        (self.bytes & !OWNED) as usize
    }

    /// Whether this value is responsible for freeing the buffer.
    pub fn is_owned(&self) -> bool {
        self.bytes & OWNED != 0
    }

    /// The buffer as a C string pointer, at no cost: the terminator is always
    /// there, which is the reason it is maintained.
    pub fn as_ptr(&self) -> *const c_char {
        self.ptr.cast::<c_char>()
    }

    /// The text as a `&str`.
    ///
    /// # Safety
    ///
    /// The buffer must still be live, and must hold the valid UTF-8 the
    /// constructors require.
    pub unsafe fn as_str(&self) -> &str {
        let bytes = unsafe { std::slice::from_raw_parts(self.ptr, self.byte_len()) };
        unsafe { std::str::from_utf8_unchecked(bytes) }
    }
}

#[cfg(test)]
#[path = "../tests/unit/string.rs"]
mod tests;
