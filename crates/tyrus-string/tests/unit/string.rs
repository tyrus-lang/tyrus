use super::*;

/// Builds an owned value over a leaked buffer, so the pointer stays live for
/// the test without the test having to model the free protocol.
fn owned(text: &str) -> TyrusString {
    let leaked: &'static mut [u8] = Box::leak(text.as_bytes().to_vec().into_boxed_slice());
    let len = leaked.len();
    unsafe { TyrusString::from_owned(leaked.as_mut_ptr(), len) }.expect("within the length limit")
}

/// The whole point: both lengths are read, not computed, and they answer
/// different questions on text that is not ASCII.
#[test]
fn reports_both_lengths_without_walking_the_buffer() {
    let value = TyrusString::from_static("héllo").unwrap();
    assert_eq!(value.char_len(), 5);
    assert_eq!(value.byte_len(), 6);
}

/// An astral character is four bytes and one character, the widest gap the
/// encoding produces.
#[test]
fn counts_an_astral_character_as_one() {
    let value = TyrusString::from_static("a🚀b").unwrap();
    assert_eq!(value.char_len(), 3);
    assert_eq!(value.byte_len(), 6);
}

#[test]
fn handles_the_empty_string() {
    let value = TyrusString::from_static("").unwrap();
    assert_eq!(value.char_len(), 0);
    assert_eq!(value.byte_len(), 0);
    assert_eq!(unsafe { value.as_str() }, "");
}

/// ASCII is the case where the two lengths agree, and agreeing is not the same
/// as being one field.
#[test]
fn both_lengths_agree_on_ascii() {
    let value = TyrusString::from_static("hello").unwrap();
    assert_eq!(value.char_len(), value.byte_len());
}

/// The ownership bit lives in the high bit of the byte length, so the length
/// has to read back unchanged with the bit set.
#[test]
fn the_ownership_bit_does_not_disturb_the_length() {
    let value = owned("héllo");
    assert!(value.is_owned());
    assert_eq!(value.byte_len(), 6);
    assert_eq!(value.char_len(), 5);

    let borrowed = TyrusString::from_static("héllo").unwrap();
    assert!(!borrowed.is_owned());
    assert_eq!(borrowed.byte_len(), 6);
    assert_eq!(borrowed.char_len(), 5);
}

/// A static buffer must never report itself as freeable: mistaking one for a
/// heap buffer is a crash, not a leak.
#[test]
fn a_static_string_is_never_owned() {
    let value = TyrusString::from_static("literal").unwrap();
    assert!(!value.is_owned());
    assert_eq!(value.char_len(), 7);
}

/// U+0000 is an ordinary character here, exactly as it is in Rust, Python and
/// JavaScript. The buffer carries its length, so nothing about a NUL is
/// special until someone asks for a C string.
#[test]
fn holds_a_nul_like_any_other_character() {
    let value = TyrusString::from_static("a\u{0}b").unwrap();
    assert_eq!(value.char_len(), 3);
    assert_eq!(value.byte_len(), 3);
    assert_eq!(unsafe { value.as_str() }, "a\u{0}b");
}

/// Converting to a C string is where the terminator is finally required, and
/// so is the only place a NUL can be refused — the role `CString::new` plays
/// in Rust.
#[test]
fn converts_to_a_c_string_and_refuses_an_interior_nul() {
    let value = TyrusString::from_static("héllo").unwrap();
    let c_string = unsafe { value.to_c_string() }.expect("no NUL is present");
    assert_eq!(c_string.to_bytes(), "héllo".as_bytes());
    assert_eq!(c_string.to_str().unwrap(), unsafe { value.as_str() });

    let with_nul = TyrusString::from_static("a\u{0}b").unwrap();
    let error = unsafe { with_nul.to_c_string() }.expect_err("a NUL must be refused");
    // The position is reported, not just the fact, so a caller can say where.
    assert_eq!(error.position(), 1);
}

#[test]
fn rejects_a_null_pointer() {
    assert!(unsafe { TyrusString::borrowed(std::ptr::null(), 0) }.is_none());
}

/// Sixteen bytes is not decoration: it is the System V threshold that keeps the
/// value in registers instead of memory, and the reason `capacity` was left
/// out. A field added without thinking would break that silently.
#[test]
fn occupies_exactly_two_registers() {
    assert_eq!(std::mem::size_of::<TyrusString>(), 16);
    assert_eq!(std::mem::align_of::<TyrusString>(), 8);
}
