//! Allocation helpers used by the WASM-only stubs.
//!
//! The layouts themselves live in [`crate::abi`], shared with the native
//! runtime. Nothing target-specific belongs here beyond what the stubs need to
//! hand a C string back to generated code.

use tyrus_string::TyrusString;

/// Read a `string` value into an owned `String`, rejecting the null string.
///
/// The shared modules reach this through `use super::*`, exactly as they reach
/// the native crate's copy — the two must agree, since they are one source.
pub(crate) fn text(value: &TyrusString) -> Result<String, ()> {
    if value.is_null() {
        return Err(());
    }
    Ok(unsafe { value.as_str() }.to_owned())
}

/// A `string` value over freshly allocated text, for stubs that answer with a
/// fixed placeholder.
pub(crate) fn alloc_value_string(s: &str) -> TyrusString {
    crate::strings::alloc_string(s)
}
