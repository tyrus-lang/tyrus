//! Text styling helper for generated tyrus programs.
//!
//! `styleText` resolves its style names to ANSI escape sequences at compile
//! time; this helper wraps the (possibly dynamic) text with those sequences,
//! but only when color output is enabled — respecting `NO_COLOR`,
//! `FORCE_COLOR`, and whether stdout is a terminal.

use std::io::IsTerminal;
use std::sync::OnceLock;
use tyrus_string::TyrusString;

/// Shared precedence for every color decision in this module: `NO_COLOR`
/// (non-empty) wins, then `FORCE_COLOR`, else the given stream's own TTY
/// detection.
fn resolve_color_enabled(is_terminal: bool) -> bool {
    if std::env::var("NO_COLOR").is_ok_and(|value| !value.is_empty()) {
        return false;
    }
    if std::env::var("FORCE_COLOR").is_ok_and(|value| !value.is_empty() && value != "0") {
        return true;
    }
    is_terminal
}

/// Whether ANSI color should be emitted on stdout, decided once per process.
fn color_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| resolve_color_enabled(std::io::stdout().is_terminal()))
}

/// Whether ANSI color should be emitted on stderr, decided once per process.
/// Checked independently of `color_enabled` (stdout) so `console.warn`/
/// `console.error` colorize based on whether *stderr* is a terminal, not
/// whichever stream happened to be checked first -- piping stdout to a file
/// while stderr stays attached to a TTY (or vice versa) must not flip the
/// other stream's color decision.
fn stderr_color_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| resolve_color_enabled(std::io::stderr().is_terminal()))
}

unsafe fn text_of(value: &TyrusString) -> String {
    if value.is_null() {
        String::new()
    } else {
        unsafe { value.as_str() }.to_owned()
    }
}

/// Wrap `text` with the `open`/`close` ANSI sequences when color is enabled,
/// otherwise return `text` unchanged. Returns a heap C string owned by the
/// caller.
///
/// # Safety
///
/// `open`, `text`, `close` must each be a valid `TyrusString` — the absent value, or one whose buffer stays live for the duration of the call. The buffer is not NUL-terminated and must not be read as a C string.
#[no_mangle]
pub unsafe extern "C" fn tyrus_style(
    open: TyrusString,
    text: TyrusString,
    close: TyrusString,
) -> TyrusString {
    let text = text_of(&text);
    let result = if color_enabled() {
        format!("{}{text}{}", text_of(&open), text_of(&close))
    } else {
        text
    };
    crate::strings::alloc_string(&result)
}

/// Whether `console.warn`/`console.error` should wrap their output in ANSI
/// color. The escape sequences themselves are compile-time literals
/// (`tyrus_core::style_text::ansi_open`/`ANSI_RESET`); only this yes/no
/// decision needs a runtime check, and it costs nothing beyond reading a
/// process-wide cached boolean after the first call.
#[no_mangle]
pub extern "C" fn tyrus_console_stderr_color_enabled() -> bool {
    stderr_color_enabled()
}
