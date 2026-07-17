//! Text styling helper for generated tyrus programs.
//!
//! `styleText` resolves its style names to ANSI escape sequences at compile
//! time; this helper wraps the (possibly dynamic) text with those sequences,
//! but only when color output is enabled — respecting `NO_COLOR`,
//! `FORCE_COLOR`, and whether stdout is a terminal.

use std::ffi::{c_char, CStr, CString};
use std::io::IsTerminal;
use std::sync::OnceLock;

/// Whether ANSI color should be emitted, decided once per process.
fn color_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| {
        // `NO_COLOR` (non-empty) wins; then `FORCE_COLOR`; else TTY detection.
        if std::env::var("NO_COLOR").is_ok_and(|value| !value.is_empty()) {
            return false;
        }
        if std::env::var("FORCE_COLOR").is_ok_and(|value| !value.is_empty() && value != "0") {
            return true;
        }
        std::io::stdout().is_terminal()
    })
}

unsafe fn text_of(value: *const c_char) -> String {
    if value.is_null() {
        String::new()
    } else {
        CStr::from_ptr(value).to_string_lossy().into_owned()
    }
}

/// Wrap `text` with the `open`/`close` ANSI sequences when color is enabled,
/// otherwise return `text` unchanged. Returns a heap C string owned by the
/// caller.
///
/// # Safety
///
/// `open`, `text`, and `close` must be null or valid NUL-terminated C strings.
#[no_mangle]
pub unsafe extern "C" fn tyrus_style(
    open: *const c_char,
    text: *const c_char,
    close: *const c_char,
) -> *mut c_char {
    let text = text_of(text);
    let result = if color_enabled() {
        format!("{}{text}{}", text_of(open), text_of(close))
    } else {
        text
    };
    CString::new(result).map_or(std::ptr::null_mut(), CString::into_raw)
}
