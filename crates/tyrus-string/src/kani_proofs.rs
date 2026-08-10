//! Bounded proofs for string metadata. Raw pointer validity remains an FFI concern.

use super::{pack_lengths, TyrusString, BYTE_MASK, OWNED_BIT};

#[kani::proof]
fn byte_length_never_contains_the_ownership_bit() {
    let bytes: u32 = kani::any();
    kani::assume(bytes <= BYTE_MASK);
    let value = unsafe { TyrusString::from_raw(std::ptr::null_mut(), bytes, 0, true) };
    assert_eq!(value.byte_len(), bytes as usize);
    assert!(value.is_owned());
}

#[kani::proof]
fn packed_lengths_preserve_both_counts() {
    let bytes: u32 = kani::any();
    let chars: u32 = kani::any();
    kani::assume(bytes <= BYTE_MASK);
    kani::assume(chars <= bytes);
    let packed = pack_lengths(bytes, chars, false);
    assert_eq!(packed as u32, bytes);
    assert_eq!((packed >> 32) as u32, chars);
}

#[kani::proof]
fn ownership_uses_only_the_high_byte_length_bit() {
    let bytes: u32 = kani::any();
    kani::assume(bytes <= BYTE_MASK);
    assert_eq!(
        pack_lengths(bytes, 0, false) ^ pack_lengths(bytes, 0, true),
        OWNED_BIT as u64
    );
}

#[kani::proof]
fn null_has_no_lengths_or_ownership() {
    let value = TyrusString::null();
    assert!(value.is_null());
    assert!(!value.is_owned());
    assert_eq!(value.byte_len(), 0);
    assert_eq!(value.char_len(), 0);
}
