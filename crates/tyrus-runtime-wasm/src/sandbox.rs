//! Reporting "this is not available here" instead of trapping.
//!
//! The playground runs a program inside a WASM instance in a Web Worker. It has
//! no filesystem, no sockets, no processes and no operating system to ask — so
//! `tyrus:os`, `tyrus:fs`, `tyrus:net`, `tyrus:http`, `process` and the async
//! executor cannot work there, and never will. That part is a fact about the
//! sandbox, not a gap to fill.
//!
//! What *was* a defect is how they failed. Each stub had been given a
//! hand-written signature that disagreed with the one codegen emits, so
//! `wasm-ld` linked a trapping stub in its place: calling `cpus()` in the
//! playground killed the instance with a bare `unreachable`, which reads to the
//! author as "my program crashed" rather than "this API is not available here".
//!
//! Now every stub carries the native signature and reports a real error through
//! the same `<Module>Error` channel the native runtime uses. A program can catch
//! it, match on a stable `code`, and print a message that says what happened.
//!
//! Both strings are `&'static` with an explicit NUL, so nothing is allocated and
//! nothing has to be freed — the same guarantee the native error slots give, and
//! what lets a caught error outlive the call that produced it.

use std::cell::Cell;
use tyrus_string::TyrusString;

/// A pending error: a stable machine-readable code and a human-readable
/// message, both NUL-terminated static text.
#[derive(Clone, Copy)]
pub(crate) struct SandboxError {
    pub(crate) code: &'static str,
    pub(crate) message: &'static str,
}

/// One pending-error slot per module, mirroring the native runtime's
/// thread-locals. A slot holds at most one error: the next call overwrites it,
/// and `take` clears it, so a stale error cannot be misread as a fresh one.
pub(crate) struct ErrorSlot(Cell<Option<SandboxError>>, Cell<Option<*const u8>>);

impl ErrorSlot {
    pub(crate) const fn new() -> Self {
        Self(Cell::new(None), Cell::new(None))
    }

    /// Record `error` as pending and announce it once on stderr.
    ///
    /// Announcing matters because only some of these APIs can actually raise:
    /// an export whose `ExportInfo` carries no `throws` has no error channel at
    /// all, so codegen never drains this slot and the caller just receives the
    /// empty value. `cpus()` is one — without the notice it returns an empty
    /// list and the program silently concludes the machine has no CPUs.
    ///
    /// Announcing is *not* aborting: these are recoverable conditions, and the
    /// native runtime already answers with a zeroed result on platforms that
    /// cannot supply the data. The playground stays consistent with that and
    /// adds a line to stderr saying why.
    ///
    /// Repeats of the same message are suppressed so a call in a loop does not
    /// bury the program's own output.
    pub(crate) fn set(&self, error: SandboxError) {
        if self.1.get() != Some(error.message.as_ptr()) {
            self.1.set(Some(error.message.as_ptr()));
            announce(error);
        }
        self.0.set(Some(error));
    }

    /// Move the pending error into `code_out`/`message_out`, leaving them
    /// untouched when nothing is pending — the caller checks its own pre-zeroed
    /// slot rather than a return value, exactly as the native runtime does.
    ///
    /// # Safety
    ///
    /// Both pointers must be null or point at writable `TyrusString` slots.
    pub(crate) unsafe fn take_into(
        &self,
        code_out: *mut TyrusString,
        message_out: *mut TyrusString,
    ) {
        let Some(error) = self.0.take() else {
            return;
        };
        // Static text, so these own nothing and releasing them is a no-op —
        // which is the contract `<Module>Error` codes are written to.
        if !code_out.is_null() {
            *code_out = TyrusString::literal(error.code);
        }
        if !message_out.is_null() {
            *message_out = TyrusString::literal(error.message);
        }
    }
}

// A WASM instance is single-threaded, so a plain `static` is sound here where
// the native runtime needs a thread-local.
unsafe impl Sync for ErrorSlot {}

/// Write the error to the playground's stderr buffer, without the trailing NUL
/// that makes the text a C string.
fn announce(error: SandboxError) {
    unsafe {
        crate::output::write_stderr(error.code.as_bytes());
        crate::output::write_stderr(b": ");
        crate::output::write_stderr(error.message.as_bytes());
        crate::output::write_stderr(b"\n");
    }
}

pub(crate) static OS_ERROR: ErrorSlot = ErrorSlot::new();
pub(crate) static FS_ERROR: ErrorSlot = ErrorSlot::new();

/// Build a [`SandboxError`] naming the API the program reached for.
///
/// `concat!` folds the message at compile time, so both strings are literals in
/// the data section rather than anything built at runtime.
macro_rules! sandbox_error {
    ($code:literal, $api:literal) => {
        $crate::sandbox::SandboxError {
            code: $code,
            message: concat!(
                "`",
                $api,
                "` is not available in the playground sandbox, which runs your program in the \
                 browser with no operating system, filesystem or network access"
            ),
        }
    };
}

/// Record that `$api` from `$module` is unavailable, then yield `$fallback`.
///
/// The value handed back is what generated code reads when it does not check
/// the error slot, so it has to be the harmless empty case for the type — never
/// an uninitialized or arbitrary one.
macro_rules! unavailable {
    ($slot:expr, $code:literal, $api:literal) => {{
        $slot.set($crate::sandbox::sandbox_error!($code, $api));
    }};
}

pub(crate) use {sandbox_error, unavailable};
