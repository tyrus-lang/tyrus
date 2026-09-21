//! Single-lock-per-line helpers for `print`/`console.log` and friends.
//!
//! `printf`/`dprintf` already lock internally per call, but a multi-argument
//! line is several calls, so two threads logging at once can still interleave
//! mid-line. The fix is to hold one lock for the whole line instead of one
//! per call -- but only ever around the *writes*: the codegen for
//! `print`/`console.log` (`Codegen::emit_print_line` in `tyrus-codegen`)
//! evaluates every argument's value *before* calling
//! `tyrus_stdout_lock_begin`/`tyrus_stderr_lock_begin`, and only the
//! already-computed values are printed while the lock is held. This matters
//! because tyrus's `throw` unwinds via `longjmp` (see
//! `crates/tyrus-codegen/src/statements/statements.rs`), which can jump straight out of
//! the current function -- if a `throw` happened *while the lock was held*,
//! the matching `tyrus_stdout_lock_end` would never run, deadlocking every
//! other thread's next print forever. Because the lock is only ever acquired
//! after argument evaluation is done, a `throw` triggered by evaluating an
//! argument (e.g. `print("a", risky(), "b")`) always happens before the lock
//! is taken, so there is never a lock left behind to leak.

use std::cell::RefCell;
use std::sync::{Mutex, MutexGuard};
use tyrus_string::TyrusString;

static STDOUT_LOCK: Mutex<()> = Mutex::new(());
static STDERR_LOCK: Mutex<()> = Mutex::new(());

thread_local! {
    // Holds the guard between a `*_lock_begin` and its matching `*_lock_end`
    // call. A `RefCell` (not a plain `Cell`) because `MutexGuard` isn't `Copy`.
    static STDOUT_GUARD: RefCell<Option<MutexGuard<'static, ()>>> = const { RefCell::new(None) };
    static STDERR_GUARD: RefCell<Option<MutexGuard<'static, ()>>> = const { RefCell::new(None) };
}

fn lock_begin(
    lock: &'static Mutex<()>,
    slot: &'static std::thread::LocalKey<RefCell<Option<MutexGuard<'static, ()>>>>,
) {
    let guard = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    slot.with(|cell| *cell.borrow_mut() = Some(guard));
}

fn lock_end(slot: &'static std::thread::LocalKey<RefCell<Option<MutexGuard<'static, ()>>>>) {
    slot.with(|cell| {
        cell.borrow_mut().take();
    });
}

/// Acquire the process-wide stdout print lock. Must be paired with
/// `tyrus_stdout_lock_end` on the same thread, with no `throw`-capable call
/// in between (the codegen guarantees this by only calling it once every
/// argument's value is already computed).
#[no_mangle]
pub extern "C" fn tyrus_stdout_lock_begin() {
    lock_begin(&STDOUT_LOCK, &STDOUT_GUARD);
}

/// Release the process-wide stdout print lock acquired by
/// `tyrus_stdout_lock_begin`.
#[no_mangle]
pub extern "C" fn tyrus_stdout_lock_end() {
    lock_end(&STDOUT_GUARD);
}

/// Acquire the process-wide stderr print lock. Independent of the stdout
/// lock, same as `io::stdout().lock()`/`io::stderr().lock()` are independent
/// in Rust -- `console.log` and `console.warn` never block each other.
#[no_mangle]
pub extern "C" fn tyrus_stderr_lock_begin() {
    lock_begin(&STDERR_LOCK, &STDERR_GUARD);
}

/// Release the process-wide stderr print lock acquired by
/// `tyrus_stderr_lock_begin`.
#[no_mangle]
pub extern "C" fn tyrus_stderr_lock_end() {
    lock_end(&STDERR_GUARD);
}

/// Whether stdout is attached to a real terminal, decided once per process.
/// `printCR` uses this to skip the ANSI "clear line" escape
/// (`\r\x1B[K`) when stdout is redirected to a file or pipe (CI logs,
/// `tyrus run > out.txt`) -- writing those raw control bytes there would not
/// clear anything, just corrupt the log with escape sequences.
#[no_mangle]
pub extern "C" fn tyrus_stdout_is_terminal() -> bool {
    static IS_TERMINAL: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *IS_TERMINAL.get_or_init(|| std::io::IsTerminal::is_terminal(&std::io::stdout()))
}

/// Write a string's bytes to `fd` (1 for stdout, 2 for stderr) using its
/// recorded byte length instead of scanning for a terminator.
///
/// This is the whole reason `console.log` no longer truncates: `printf("%s")`
/// stops at the first NUL byte, so a string holding one printed as a prefix of
/// itself. Writing `byte_len` bytes prints the value the program actually
/// holds.
///
/// It goes through the same libc `FILE*` that the generated code's
/// `printf`/`dprintf` calls use, rather than a raw `write` syscall or Rust's
/// own `io::stdout`. Both of those keep a separate buffer, and mixing buffers
/// reorders a line whose parts come from different calls -- `print("a", s)`
/// could emit the string before the literal.
#[no_mangle]
pub unsafe extern "C" fn tyrus_print_str(value: TyrusString, fd: i32) {
    let bytes = value.byte_len();
    if value.is_null() || bytes == 0 {
        return;
    }
    let stream = if fd == 2 { stderr } else { stdout };
    libc::fwrite(value.as_raw_ptr().cast(), 1, bytes, stream);
}

/// Write `text` to the process stdout through the very same libc `FILE*` the
/// generated code's `printf`/`fwrite` calls use.
///
/// The test reporter needs this for the same reason `tyrus_print_str` does:
/// Rust's `io::stdout` keeps a buffer of its own, so a reporter line written
/// through it and a `console.log` line written through libc come out ordered
/// by which buffer flushed first, not by when the program produced them. A
/// test that logs while running would have its output land after the summary.
pub(crate) fn write_stdout(text: &str) {
    if text.is_empty() {
        return;
    }
    unsafe { libc::fwrite(text.as_ptr().cast(), 1, text.len(), stdout) };
}

/// Flush the libc stdout stream, so output ordering is settled before the
/// process leaves an `atexit` handler by a path that skips libc's own flush.
pub(crate) fn flush_stdout() {
    unsafe { libc::fflush(stdout) };
}

extern "C" {
    // `stdout`/`stderr` are objects, not functions: glibc defines them as
    // pointers to `FILE`. Naming them here is what makes the runtime write
    // through the very same two streams the generated code's `printf` uses.
    static stdout: *mut libc::FILE;
    static stderr: *mut libc::FILE;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    /// The lock primitive itself, exercised directly (not through generated
    /// LLVM IR): many threads race to append to a shared buffer between
    /// `begin`/`end`, and the buffer must show one thread's whole
    /// contribution before the next thread's starts -- never interleaved.
    #[test]
    fn stdout_lock_serializes_concurrent_writers() {
        let buffer = Arc::new(Mutex::new(String::new()));
        let started = Arc::new(AtomicUsize::new(0));
        let threads: Vec<_> = (0..16)
            .map(|i| {
                let buffer = Arc::clone(&buffer);
                let started = Arc::clone(&started);
                std::thread::spawn(move || {
                    started.fetch_add(1, Ordering::SeqCst);
                    // Give every thread a chance to reach the lock before any
                    // of them proceeds, to maximize contention.
                    while started.load(Ordering::SeqCst) < 16 {
                        std::thread::yield_now();
                    }
                    tyrus_stdout_lock_begin();
                    let mut guard = buffer.lock().unwrap();
                    guard.push_str(&format!("[{i}-a]"));
                    std::thread::yield_now();
                    guard.push_str(&format!("[{i}-b]"));
                    drop(guard);
                    tyrus_stdout_lock_end();
                })
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }
        let result = buffer.lock().unwrap();
        for i in 0..16 {
            let a = result.find(&format!("[{i}-a]")).unwrap();
            let b = result.find(&format!("[{i}-b]")).unwrap();
            assert_eq!(
                b,
                a + format!("[{i}-a]").len(),
                "thread {i}'s two writes must be adjacent, not interleaved with another thread: {result}"
            );
        }
    }

    /// `tyrus_stdout_lock_end` without a preceding `begin` on this thread
    /// must not panic -- codegen only pairs them correctly, but the runtime
    /// primitive itself should not crash the process on a mismatched call.
    #[test]
    fn lock_end_without_begin_does_not_panic() {
        tyrus_stdout_lock_end();
        tyrus_stderr_lock_end();
    }
}
