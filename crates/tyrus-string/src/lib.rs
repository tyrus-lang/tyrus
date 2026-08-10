//! The isolated, length-carrying representation planned for Tyrus strings.
//!
//! `TyrusString` deliberately does not require a trailing NUL. This keeps the
//! language value compatible with slices and embedded U+0000 characters. APIs
//! that need a C string must opt into `to_c_string`, which performs the only
//! necessary copy and rejects an interior NUL.

use std::ffi::{CString, NulError};

const OWNED_BIT: u32 = 1 << 31;
const BYTE_MASK: u32 = !OWNED_BIT;

/// Packs the length fields into the two-register ABI representation.
#[must_use]
pub const fn pack_lengths(bytes: u32, chars: u32, owned: bool) -> u64 {
    let ownership = if owned { OWNED_BIT } else { 0 };
    ((chars as u64) << 32) | (bytes | ownership) as u64
}

/// A UTF-8 string value with its byte and character lengths carried inline.
///
/// The layout is intentionally 16 bytes: a pointer followed by two `u32`
/// values. The high bit of `bytes_and_ownership` records whether the buffer is
/// owned by this value. Static values never release their pointer.
#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TyrusString {
    ptr: *mut u8,
    bytes_and_ownership: u32,
    chars: u32,
}

impl TyrusString {
    /// Creates the empty absence representation used by nullable FFI results.
    #[must_use]
    pub const fn null() -> Self {
        Self {
            ptr: std::ptr::null_mut(),
            bytes_and_ownership: 0,
            chars: 0,
        }
    }

    /// Creates a non-owning value referring to a static string literal.
    #[must_use]
    pub fn from_static(value: &'static str) -> Self {
        assert!(
            value.len() <= BYTE_MASK as usize,
            "Tyrus string exceeds 2 GiB"
        );
        let chars = value.chars().count();
        assert!(
            chars <= u32::MAX as usize,
            "Tyrus string has too many characters"
        );
        Self {
            ptr: value.as_ptr() as *mut u8,
            bytes_and_ownership: value.len() as u32,
            chars: chars as u32,
        }
    }

    /// Copies a valid UTF-8 string into an owned, non-NUL-terminated buffer.
    #[must_use]
    pub fn from_str_owned(value: &str) -> Self {
        let bytes = value.as_bytes();
        assert!(
            bytes.len() <= BYTE_MASK as usize,
            "Tyrus string exceeds 2 GiB"
        );
        let chars = value.chars().count();
        assert!(
            chars <= u32::MAX as usize,
            "Tyrus string has too many characters"
        );
        let mut owned = bytes.to_vec();
        let ptr = owned.as_mut_ptr();
        std::mem::forget(owned);
        Self {
            ptr,
            bytes_and_ownership: bytes.len() as u32 | OWNED_BIT,
            chars: chars as u32,
        }
    }

    /// Reconstructs a value from a valid UTF-8 buffer and explicit lengths.
    ///
    /// This is the low-level constructor used at an FFI boundary. The caller
    /// must guarantee that `ptr` references `bytes` valid UTF-8 bytes for the
    /// lifetime of the returned value and that `chars` is their character count.
    #[must_use]
    pub unsafe fn from_raw(ptr: *mut u8, bytes: u32, chars: u32, owned: bool) -> Self {
        assert!(bytes <= BYTE_MASK, "Tyrus string exceeds 2 GiB");
        assert!(chars <= bytes, "character count cannot exceed byte count");
        Self {
            ptr,
            bytes_and_ownership: bytes | if owned { OWNED_BIT } else { 0 },
            chars,
        }
    }

    #[must_use]
    pub const fn is_null(self) -> bool {
        self.ptr.is_null()
    }

    #[must_use]
    pub const fn is_owned(self) -> bool {
        self.bytes_and_ownership & OWNED_BIT != 0
    }

    #[must_use]
    pub const fn byte_len(self) -> usize {
        (self.bytes_and_ownership & BYTE_MASK) as usize
    }

    #[must_use]
    pub const fn char_len(self) -> usize {
        self.chars as usize
    }

    #[must_use]
    pub const fn as_raw_ptr(self) -> *const u8 {
        self.ptr.cast_const()
    }

    /// Returns the packed `(bytes, chars)` representation used by the ABI.
    #[must_use]
    pub const fn packed_lengths(self) -> u64 {
        ((self.chars as u64) << 32) | self.bytes_and_ownership as u64
    }

    /// Views the value as UTF-8 without scanning for a terminator.
    ///
    /// # Safety
    /// The value must not be null, and its pointer and byte length must still
    /// describe the valid allocation from which it was constructed.
    pub unsafe fn as_str<'a>(self) -> &'a str {
        std::str::from_utf8_unchecked(std::slice::from_raw_parts(self.ptr, self.byte_len()))
    }

    /// Copies this value into a temporary NUL-terminated C string.
    pub fn to_c_string(self) -> Result<CString, NulError> {
        // SAFETY: callers can only construct a non-null value with a valid
        // UTF-8 buffer through the public safe constructors or the documented
        // unsafe raw constructor.
        unsafe { CString::new(self.as_str()) }
    }

    /// Releases an owned buffer. Static and null values are no-ops.
    ///
    /// # Safety
    /// This value must be the unique owner of its buffer and must not be used
    /// after this call.
    pub unsafe fn release(self) {
        if self.is_owned() && !self.ptr.is_null() {
            drop(Vec::from_raw_parts(
                self.ptr,
                self.byte_len(),
                self.byte_len(),
            ));
        }
    }
}

#[cfg(kani)]
mod kani_proofs;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_is_two_words() {
        assert_eq!(std::mem::size_of::<TyrusString>(), 16);
    }

    #[test]
    fn static_value_is_not_owned() {
        let value = TyrusString::from_static("héllo");
        assert!(!value.is_owned());
        assert_eq!(value.byte_len(), 6);
        assert_eq!(value.char_len(), 5);
    }

    #[test]
    fn owned_value_round_trips_and_releases() {
        let value = TyrusString::from_str_owned("héllo");
        assert!(value.is_owned());
        assert_eq!(unsafe { value.as_str() }, "héllo");
        unsafe {
            value.release();
        }
    }

    #[test]
    fn embedded_nul_is_preserved_until_c_boundary() {
        let value = TyrusString::from_str_owned("a\0b");
        assert_eq!(value.byte_len(), 3);
        assert_eq!(value.char_len(), 3);
        assert_eq!(value.to_c_string().unwrap_err().nul_position(), 1);
        unsafe {
            value.release();
        }
    }

    #[test]
    fn null_is_zero_and_non_owned() {
        let value = TyrusString::null();
        assert!(value.is_null());
        assert!(!value.is_owned());
        assert_eq!(value.packed_lengths(), 0);
    }

    #[test]
    fn raw_lengths_keep_ownership_out_of_byte_length() {
        let value = unsafe { TyrusString::from_raw(std::ptr::null_mut(), 7, 3, true) };
        assert_eq!(value.byte_len(), 7);
        assert_eq!(value.char_len(), 3);
        assert!(value.is_owned());
    }

    #[test]
    fn packed_lengths_match_the_documented_abi() {
        let value = TyrusString::from_static("hé");
        assert_eq!(value.packed_lengths(), pack_lengths(3, 2, false));
        assert_eq!(
            pack_lengths(7, 3, true),
            (3_u64 << 32) | (OWNED_BIT | 7) as u64
        );
    }
}
