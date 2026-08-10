//! The native representation of a `string`.
//!
//! A `string` is a pointer plus a length — the same shape as Rust's `&str` —
//! carrying its byte length and its character count in sixteen bytes. Nothing
//! here is wired into the compiler yet; see
//! `../tyrus-roadmaps/string-representation.md` for the phases that do that.
//!
//! # Why the buffer is not NUL-terminated
//!
//! The first version of this crate required a terminator, so that a `string`
//! could be handed to `printf` and to the C ABI at no cost. That was the wrong
//! trade, and it is worth recording why, because the reasoning generalizes.
//!
//! The saving was real but narrow — file paths for libc calls, and output —
//! while the cost fell on everything:
//!
//! * **A `strlen` per call.** Finding a terminator is a scan of the whole
//!   buffer. Every string function in the runtime paid one just to learn where
//!   its input ended. A stored length removes that scan from all of them.
//! * **Slices could never be free.** Returning `"ell"` as a window into
//!   `"hello"` would need a NUL after the second `l`, in the middle of the
//!   original buffer. So `slice` and `substring` were forced to allocate and
//!   copy. Saving one copy at the C boundary cost a copy on every slice.
//! * **U+0000 could never be held**, though it is an ordinary character
//!   everywhere else: Rust, Python and JavaScript all store it without fuss.
//!
//! What remains is a genuine cost, paid where it belongs: code that needs a
//! `char*` converts, and the conversion is the one operation that can fail on
//! an interior NUL. That is exactly Rust's arrangement — `String` holds
//! anything, `CString::new` refuses — and [`TyrusString::to_c_string`] is this
//! crate's `CString::new`.
//!
//! # Why not the rest of Rust's layout
//!
//! Rust's `String` is twenty-four bytes: pointer, capacity, length.
//!
//! *Capacity* exists so a buffer can grow in place. Tyrus strings are
//! immutable — every operation returns a new string — so nothing grows and
//! there is no capacity to track. Dropping that field is what leaves room for
//! a character count inside sixteen bytes, and sixteen is the System V
//! threshold: at that size the value travels in two registers, and at
//! twenty-four it goes through memory.
//!
//! *A character count* is something Rust does not keep at all — `String::len()`
//! is a byte count, and `chars().count()` stays linear. Tyrus defines `length`
//! as characters, so it is stored, and the immutability that removed capacity
//! is also what makes it cheap: written once at construction, never invalidated.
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

use std::ffi::{c_char, CString};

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

/// Why a `string` could not be handed to a C API: it holds a NUL, which would
/// end the C string early. Carries the position, like Rust's `NulError`, so the
/// caller can report *where* rather than only *that*.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InteriorNul {
    position: usize,
}

impl InteriorNul {
    /// Byte offset of the first NUL in the text.
    pub fn position(&self) -> usize {
        self.position
    }
}

/// A `string` as the generated code sees it.
///
/// `#[repr(C)]` because this is an ABI type: the field order is a contract with
/// the code the compiler emits, not an implementation detail.
#[repr(C)]
#[derive(Debug)]
pub struct TyrusString {
    /// UTF-8 bytes. Not NUL-terminated, and free to contain a NUL.
    ptr: *const u8,
    /// Byte length, with [`OWNED`] in the high bit.
    bytes: u32,
    /// Character count — Unicode scalar values — which is what `length` reads.
    chars: u32,
}

impl TyrusString {
    /// A string over text that outlives the program, such as a literal the
    /// compiler placed in `.rodata`. Safe, because a `&'static str` already
    /// carries every guarantee the representation needs.
    pub fn from_static(text: &'static str) -> Option<Self> {
        Self::from_bytes(text.as_bytes())
    }

    /// A string over a heap buffer this value takes responsibility for freeing.
    ///
    /// # Safety
    ///
    /// `ptr` must be non-null and valid for reads of `bytes` bytes holding
    /// valid UTF-8, and must be a live allocation nothing else will free.
    /// Ownership moves into the return value.
    pub unsafe fn from_owned(ptr: *mut u8, bytes: usize) -> Option<Self> {
        Some(unsafe { Self::borrowed(ptr, bytes) }?.into_owned())
    }

    /// A string over a buffer owned by someone else, which this value will
    /// never free.
    ///
    /// # Safety
    ///
    /// `ptr` must be non-null and valid for reads of `bytes` bytes holding
    /// valid UTF-8, and the buffer must outlive the returned value.
    pub unsafe fn borrowed(ptr: *const u8, bytes: usize) -> Option<Self> {
        if ptr.is_null() {
            return None;
        }
        Self::from_bytes(unsafe { std::slice::from_raw_parts(ptr, bytes) })
    }

    /// Builds the value from the buffer's bytes.
    ///
    /// The whole of this crate's logic lives here, over a plain slice, where
    /// the verifier can reach it.
    #[inline]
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
    #[inline]
    fn length_fields(bytes: &[u8]) -> Option<(u32, u32)> {
        if bytes.len() > MAX_BYTE_LEN {
            return None;
        }
        Some((
            bytes.len() as u32,
            tyrus_validators::char_count_bytes(bytes) as u32,
        ))
    }

    /// Marks the buffer as this value's to free. Consuming rather than mutating
    /// in place, so the borrowed value cannot outlive the claim.
    fn into_owned(mut self) -> Self {
        self.bytes |= OWNED;
        self
    }

    /// The number of characters, in constant time. This is what `length`
    /// returns, and reading it is the point of the whole representation.
    #[inline]
    pub fn char_len(&self) -> usize {
        self.chars as usize
    }

    /// The number of UTF-8 bytes, in constant time.
    #[inline]
    pub fn byte_len(&self) -> usize {
        (self.bytes & !OWNED) as usize
    }

    /// Whether this value is responsible for freeing the buffer.
    #[inline]
    pub fn is_owned(&self) -> bool {
        self.bytes & OWNED != 0
    }

    /// The raw pointer, for code that already knows the length. This is *not* a
    /// C string: use [`to_c_string`](Self::to_c_string) for that.
    pub fn as_raw_ptr(&self) -> *const u8 {
        self.ptr
    }

    /// The bytes.
    ///
    /// # Safety
    ///
    /// The buffer must still be live.
    pub unsafe fn as_bytes(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.ptr, self.byte_len()) }
    }

    /// The text as a `&str`.
    ///
    /// # Safety
    ///
    /// The buffer must still be live, and must hold the valid UTF-8 the
    /// constructors require.
    pub unsafe fn as_str(&self) -> &str {
        unsafe { std::str::from_utf8_unchecked(self.as_bytes()) }
    }

    /// A NUL-terminated copy, for handing to a C API.
    ///
    /// This is the boundary the representation pushes the C ABI's restriction
    /// out to, and the only operation that can fail because of a NUL — the same
    /// role `CString::new` plays in Rust. It allocates, because a terminator
    /// cannot be added to a buffer this value does not own the end of.
    ///
    /// # Safety
    ///
    /// The buffer must still be live.
    pub unsafe fn to_c_string(&self) -> Result<CString, InteriorNul> {
        let bytes = unsafe { self.as_bytes() };
        match bytes.iter().position(|byte| *byte == 0) {
            Some(position) => Err(InteriorNul { position }),
            None => Ok(CString::new(bytes).expect("no NUL is present")),
        }
    }
}

/// Convenience for the FFI side, which speaks `*const c_char`.
impl TyrusString {
    /// A string over a C-owned buffer, given its length.
    ///
    /// # Safety
    ///
    /// As [`borrowed`](Self::borrowed).
    pub unsafe fn borrowed_c(ptr: *const c_char, bytes: usize) -> Option<Self> {
        unsafe { Self::borrowed(ptr.cast::<u8>(), bytes) }
    }

    /// A string over a NUL-terminated buffer, finding the end with `strlen`.
    ///
    /// **A migration shim, not part of the design.** The whole point of storing
    /// a length is to stop scanning for the end, and this scans. It exists so
    /// the representation can be introduced behind the current FFI signatures —
    /// which pass a pointer and no length — and validated against the test
    /// corpus before those signatures change. It goes away when they do.
    ///
    /// A buffer holding an interior NUL is reported as ending there, which is
    /// the same truncation the C ABI imposes today: this shim cannot see more
    /// than the caller gave it a way to describe.
    ///
    /// # Safety
    ///
    /// `ptr` must be non-null, NUL-terminated and hold valid UTF-8, and the
    /// buffer must outlive the returned value.
    #[inline]
    pub unsafe fn borrowed_from_c_str(ptr: *const c_char) -> Option<Self> {
        if ptr.is_null() {
            return None;
        }
        let bytes = unsafe { std::ffi::CStr::from_ptr(ptr) }.to_bytes();
        Self::from_bytes(bytes)
    }
}

#[cfg(test)]
#[path = "../tests/unit/string.rs"]
mod tests;
