use super::*;
use std::ffi::CString;

fn owned(text: &str) -> TyrusString {
    let raw = CString::new(text).unwrap().into_raw();
    unsafe { TyrusString::from_owned(raw) }.expect("text is within the length limit")
}

fn release(value: TyrusString) {
    assert!(value.is_owned(), "only an owned buffer may be freed");
    drop(unsafe { CString::from_raw(value.as_ptr().cast_mut()) });
}

/// The whole point: both lengths are read, not computed, and they answer
/// different questions on text that is not ASCII.
#[test]
fn reports_both_lengths_without_walking_the_buffer() {
    let value = owned("héllo");
    assert_eq!(value.char_len(), 5);
    assert_eq!(value.byte_len(), 6);
    release(value);
}

/// An astral character is four bytes and one character, the widest gap the
/// encoding produces.
#[test]
fn counts_an_astral_character_as_one() {
    let value = owned("a🚀b");
    assert_eq!(value.char_len(), 3);
    assert_eq!(value.byte_len(), 6);
    release(value);
}

#[test]
fn handles_the_empty_string() {
    let value = owned("");
    assert_eq!(value.char_len(), 0);
    assert_eq!(value.byte_len(), 0);
    assert_eq!(unsafe { value.as_str() }, "");
    release(value);
}

/// ASCII is the case where the two lengths agree, and agreeing is not the same
/// as being one field.
#[test]
fn both_lengths_agree_on_ascii() {
    let value = owned("hello");
    assert_eq!(value.char_len(), value.byte_len());
    release(value);
}

/// The ownership bit lives in the high bit of the byte length, so the length
/// has to read back unchanged with the bit set.
#[test]
fn the_ownership_bit_does_not_disturb_the_length() {
    let value = owned("héllo");
    assert!(value.is_owned());
    assert_eq!(value.byte_len(), 6);
    release(value);

    let text = c"héllo";
    let borrowed = TyrusString::from_static(text).unwrap();
    assert!(!borrowed.is_owned());
    assert_eq!(borrowed.byte_len(), 6);
    assert_eq!(borrowed.char_len(), 5);
}

/// A static buffer must never report itself as freeable: mistaking one for a
/// heap buffer is a crash, not a leak.
#[test]
fn a_static_string_is_never_owned() {
    let value = TyrusString::from_static(c"literal").unwrap();
    assert!(!value.is_owned());
    assert_eq!(value.char_len(), 7);
}

/// The terminator is maintained precisely so this costs nothing, so it is worth
/// a test that the pointer really is a usable C string.
#[test]
fn hands_out_a_nul_terminated_pointer() {
    let value = owned("héllo");
    let recovered = unsafe { CStr::from_ptr(value.as_ptr()) };
    assert_eq!(recovered.to_bytes(), "héllo".as_bytes());
    assert_eq!(recovered.to_str().unwrap(), unsafe { value.as_str() });
    release(value);
}

#[test]
fn rejects_a_null_pointer() {
    assert!(unsafe { TyrusString::borrowed(std::ptr::null()) }.is_none());
}

/// Sixteen bytes is not decoration: it is the System V threshold that keeps the
/// value in registers instead of memory, and the reason `capacity` was left
/// out. A field added without thinking would break that silently.
#[test]
fn occupies_exactly_two_registers() {
    assert_eq!(std::mem::size_of::<TyrusString>(), 16);
    assert_eq!(std::mem::align_of::<TyrusString>(), 8);
}
