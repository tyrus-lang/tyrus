//! Process-level information for generated tyrus programs.
//!
//! Command-line arguments come from `std::env::args_os`, which works even
//! though the Rust runtime is not the program's entry point: on the supported
//! platforms the standard library captures `argc`/`argv` during process
//! startup, before `main` runs. That keeps the generated `main` signature
//! unchanged.
//!
//! Unlike Node.js, where `argv[0]` is the interpreter and `argv[1]` is the
//! script, a tyrus program is the executable, so `argv[0]` is the program's own
//! path and the user's arguments start at index 1, the C and Rust convention.

use super::abi::{CpuUsage, MemoryUsage, ProcessErrorTaken, TyrusArray, TyrusStringArray};
use super::strings::alloc_string;
use crate::stream::{self, TyrusReadableStream, TyrusWritableStream};
use std::ffi::CStr;
use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use tyrus_string::TyrusString;

const PROCESS_STREAM_CHUNK_BYTES: usize = 64 * 1024;
const PROCESS_STREAM_CAPACITY_BYTES: usize = 256 * 1024;

/// Opaque child-process handle. Each standard descriptor has its own bounded
/// stream capability, so one slow consumer cannot accumulate another
/// descriptor's output or make it writable by accident.
pub struct TyrusChildProcess {
    pid: u32,
    stdin: Arc<TyrusWritableStream>,
    stdout: Arc<TyrusReadableStream>,
    stderr: Arc<TyrusReadableStream>,
    child: Mutex<Option<Child>>,
    exit_code: Mutex<Option<i32>>,
}

impl Drop for TyrusChildProcess {
    fn drop(&mut self) {
        let Ok(mut slot) = self.child.lock() else {
            return;
        };
        let Some(mut child) = slot.take() else {
            return;
        };
        let _ = child.kill();
        if let Ok(status) = child.wait() {
            *self
                .exit_code
                .lock()
                .expect("process exit code mutex poisoned") = Some(status.code().unwrap_or(-1));
        }
    }
}

thread_local! {
    static LAST_PROCESS_ERROR: std::cell::Cell<Option<(&'static CStr, &'static CStr)>> =
        const { std::cell::Cell::new(None) };
}

fn set_process_error(code: &'static CStr, message: &'static CStr) {
    LAST_PROCESS_ERROR.with(|slot| slot.set(Some((code, message))));
}

fn reject_process_promise(
    promise: *mut crate::TyrusPromise,
    code: &'static str,
    message: &'static str,
) {
    unsafe {
        crate::tyrus_promise_reject_pending_structured(
            promise,
            TyrusString::literal(code),
            TyrusString::literal(message),
        );
    }
}

/// Takes the current thread's recoverable process error, if one is pending.
#[no_mangle]
pub unsafe extern "C" fn tyrus_process_take_error(out: *mut ProcessErrorTaken) {
    if out.is_null() {
        return;
    }
    LAST_PROCESS_ERROR.with(|slot| {
        if let Some((code, message)) = slot.take() {
            unsafe {
                (*out).code =
                    TyrusString::literal(code.to_str().expect("a static error literal is UTF-8"));
                (*out).message = TyrusString::literal(
                    message.to_str().expect("a static error literal is UTF-8"),
                );
            }
        }
    });
}

fn process_args(args: &TyrusStringArray) -> Option<Vec<String>> {
    if args.length == 0 {
        return Some(Vec::new());
    }
    if args.data.is_null() {
        return None;
    }
    let values = unsafe { std::slice::from_raw_parts(args.data, args.length) };
    values
        .iter()
        .map(|value| (!value.is_null()).then(|| unsafe { value.as_str().to_owned() }))
        .collect()
}

/// Starts a process without a shell and wires its standard descriptors to the
/// bounded byte-stream adapters. A null return denotes invalid input or a
/// spawn failure; the codegen error guard is added with the public module ABI.
#[no_mangle]
pub unsafe extern "C" fn tyrus_process_exec(
    command: TyrusString,
    args: *const TyrusStringArray,
) -> *const TyrusChildProcess {
    if command.is_null() {
        set_process_error(
            c"ERR_PROCESS_INVALID_COMMAND",
            c"command must be a valid string",
        );
        return std::ptr::null();
    }
    let Some(args) = (unsafe { args.as_ref() }).and_then(process_args) else {
        set_process_error(
            c"ERR_PROCESS_INVALID_ARGUMENT",
            c"arguments must be valid strings",
        );
        return std::ptr::null();
    };
    let mut child = match Command::new(unsafe { command.as_str() })
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        // A file the program may not execute is its own case: the command was
        // found, so retrying or fixing the name will not help, and the fix is a
        // permission on the file.
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
            set_process_error(
                c"ERR_PROCESS_PERMISSION_DENIED",
                c"permission denied to execute the command",
            );
            return std::ptr::null();
        }
        Err(_) => {
            set_process_error(c"ERR_PROCESS_SPAWN_FAILED", c"failed to start process");
            return std::ptr::null();
        }
    };
    let Some(child_stdin) = child.stdin.take() else {
        set_process_error(c"ERR_PROCESS_PIPE_FAILED", c"failed to open process stdin");
        return std::ptr::null();
    };
    let Some(child_stdout) = child.stdout.take() else {
        set_process_error(c"ERR_PROCESS_PIPE_FAILED", c"failed to open process stdout");
        return std::ptr::null();
    };
    let Some(child_stderr) = child.stderr.take() else {
        set_process_error(c"ERR_PROCESS_PIPE_FAILED", c"failed to open process stderr");
        return std::ptr::null();
    };
    let (stdout_stream, stdout_producer) =
        stream::byte_readable_stream(PROCESS_STREAM_CAPACITY_BYTES);
    let (stderr_stream, stderr_producer) =
        stream::byte_readable_stream(PROCESS_STREAM_CAPACITY_BYTES);
    let (stdin_stream, stdin_consumer) =
        stream::byte_writable_stream(PROCESS_STREAM_CAPACITY_BYTES);
    let stdout = unsafe { Arc::from_raw(stdout_stream) };
    let stderr = unsafe { Arc::from_raw(stderr_stream) };
    let stdin = unsafe { Arc::from_raw(stdin_stream) };
    crate::executor::executor().spawn(async move {
        let mut reader = child_stdout;
        loop {
            let read = tokio::task::spawn_blocking(move || {
                let mut chunk = vec![0; PROCESS_STREAM_CHUNK_BYTES];
                let result = reader.read(&mut chunk);
                (reader, chunk, result)
            })
            .await;
            let Ok((returned, mut chunk, result)) = read else {
                stdout_producer.fail();
                return;
            };
            reader = returned;
            match result {
                Ok(0) => {
                    stdout_producer.close();
                    return;
                }
                Ok(length) => {
                    chunk.truncate(length);
                    if stdout_producer.write(chunk).await.is_err() {
                        return;
                    }
                }
                Err(_) => {
                    stdout_producer.fail();
                    return;
                }
            }
        }
    });
    crate::executor::executor().spawn(async move {
        let mut reader = child_stderr;
        loop {
            let read = tokio::task::spawn_blocking(move || {
                let mut chunk = vec![0; PROCESS_STREAM_CHUNK_BYTES];
                let result = reader.read(&mut chunk);
                (reader, chunk, result)
            })
            .await;
            let Ok((returned, mut chunk, result)) = read else {
                stderr_producer.fail();
                return;
            };
            reader = returned;
            match result {
                Ok(0) => {
                    stderr_producer.close();
                    return;
                }
                Ok(length) => {
                    chunk.truncate(length);
                    if stderr_producer.write(chunk).await.is_err() {
                        return;
                    }
                }
                Err(_) => {
                    stderr_producer.fail();
                    return;
                }
            }
        }
    });
    crate::executor::executor().spawn(async move {
        let mut writer = child_stdin;
        loop {
            match stdin_consumer.read().await {
                Ok(Some(chunk)) => {
                    let written = tokio::task::spawn_blocking(move || {
                        let result = writer.write_all(&chunk);
                        (writer, result)
                    })
                    .await;
                    let Ok((returned, result)) = written else {
                        stdin_consumer.fail();
                        return;
                    };
                    writer = returned;
                    if result.is_err() {
                        stdin_consumer.fail();
                        return;
                    }
                }
                Ok(None) => {
                    let flushed = tokio::task::spawn_blocking(move || writer.flush()).await;
                    if !matches!(flushed, Ok(Ok(()))) {
                        stdin_consumer.fail();
                    } else {
                        stdin_consumer.close();
                    }
                    return;
                }
                Err(_) => return,
            }
        }
    });
    Arc::into_raw(Arc::new(TyrusChildProcess {
        pid: child.id(),
        stdin,
        stdout,
        stderr,
        child: Mutex::new(Some(child)),
        exit_code: Mutex::new(None),
    }))
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_child_process_wait(
    child: *const TyrusChildProcess,
) -> *mut crate::TyrusPromise {
    let promise = crate::tyrus_promise_pending();
    if child.is_null() {
        reject_process_promise(promise, "ERR_PROCESS_CLOSED", "process handle is closed");
        return promise;
    }
    let child = std::mem::ManuallyDrop::new(unsafe { Arc::from_raw(child) });
    let child = Arc::clone(&child);
    unsafe { crate::tyrus_promise_retain(promise) };
    let promise_address = promise as usize;
    crate::executor::executor().spawn(async move {
        let outcome = tokio::task::spawn_blocking(move || {
            if let Some(code) = *child
                .exit_code
                .lock()
                .expect("process exit code mutex poisoned")
            {
                return Ok(code);
            }
            loop {
                let status = {
                    let mut slot = child.child.lock().expect("process child mutex poisoned");
                    match slot.as_mut() {
                        Some(process) => process.try_wait().map_err(|_| ())?,
                        None => return Err(()),
                    }
                };
                if let Some(status) = status {
                    let code = status.code().unwrap_or(-1);
                    *child
                        .exit_code
                        .lock()
                        .expect("process exit code mutex poisoned") = Some(code);
                    return Ok(code);
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        })
        .await;
        let promise = promise_address as *mut crate::TyrusPromise;
        match outcome {
            Ok(Ok(code)) => unsafe {
                crate::tyrus_promise_fulfill_owned(
                    promise,
                    Box::into_raw(Box::new(code)).cast(),
                    Some(crate::async_payload::tyrus_drop_async_box),
                );
            },
            Ok(Err(())) => reject_process_promise(
                promise,
                "ERR_PROCESS_WAIT_FAILED",
                "failed to wait for process",
            ),
            Err(_) => reject_process_promise(
                promise,
                "ERR_PROCESS_WAIT_FAILED",
                "process wait task failed",
            ),
        }
        unsafe { crate::tyrus_promise_free(promise) };
    });
    promise
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_child_process_kill(
    child: *const TyrusChildProcess,
) -> *mut crate::TyrusPromise {
    let promise = crate::tyrus_promise_pending();
    if child.is_null() {
        reject_process_promise(promise, "ERR_PROCESS_CLOSED", "process handle is closed");
        return promise;
    }
    let child = std::mem::ManuallyDrop::new(unsafe { Arc::from_raw(child) });
    let child = Arc::clone(&child);
    unsafe { crate::tyrus_promise_retain(promise) };
    let promise_address = promise as usize;
    crate::executor::executor().spawn(async move {
        let outcome = tokio::task::spawn_blocking(move || {
            let mut slot = child.child.lock().expect("process child mutex poisoned");
            match slot.as_mut() {
                Some(process) => process.kill().map_err(|_| ()),
                None => Ok(()),
            }
        })
        .await;
        let promise = promise_address as *mut crate::TyrusPromise;
        match outcome {
            Ok(Ok(())) => unsafe {
                crate::tyrus_promise_fulfill_owned(promise, std::ptr::null_mut(), None);
            },
            Ok(Err(())) => reject_process_promise(
                promise,
                "ERR_PROCESS_KILL_FAILED",
                "failed to terminate process",
            ),
            Err(_) => reject_process_promise(
                promise,
                "ERR_PROCESS_KILL_FAILED",
                "process kill task failed",
            ),
        }
        unsafe { crate::tyrus_promise_free(promise) };
    });
    promise
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_child_process_retain(
    child: *const TyrusChildProcess,
) -> *const TyrusChildProcess {
    if !child.is_null() {
        unsafe { Arc::increment_strong_count(child) };
    }
    child
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_child_process_free(child: *const TyrusChildProcess) {
    if !child.is_null() {
        drop(unsafe { Arc::from_raw(child) });
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_child_process_pid(child: *const TyrusChildProcess) -> u32 {
    if child.is_null() {
        0
    } else {
        unsafe { (*child).pid }
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_child_process_stdin(
    child: *const TyrusChildProcess,
) -> *const TyrusWritableStream {
    if child.is_null() {
        std::ptr::null()
    } else {
        Arc::into_raw(Arc::clone(unsafe { &(*child).stdin }))
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_child_process_stdout(
    child: *const TyrusChildProcess,
) -> *const TyrusReadableStream {
    if child.is_null() {
        std::ptr::null()
    } else {
        Arc::into_raw(Arc::clone(unsafe { &(*child).stdout }))
    }
}

#[no_mangle]
pub unsafe extern "C" fn tyrus_child_process_stderr(
    child: *const TyrusChildProcess,
) -> *const TyrusReadableStream {
    if child.is_null() {
        std::ptr::null()
    } else {
        Arc::into_raw(Arc::clone(unsafe { &(*child).stderr }))
    }
}

/// Fills `out_array` with the process arguments as a tyrus `string[]`.
///
/// An argument that is not valid UTF-8 is replaced lossily rather than dropped,
/// so indexes still line up with what the shell passed.
///
/// # Safety
///
/// `out_array` must point at a writable `TyrusArray`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_process_argv(out_array: *mut TyrusArray) {
    if out_array.is_null() {
        return;
    }
    let args: Vec<String> = std::env::args_os()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    if args.is_empty() {
        unsafe {
            (*out_array).data = std::ptr::null_mut();
            (*out_array).length = 0;
            (*out_array).capacity = 0;
        }
        return;
    }
    let mut data: Vec<TyrusString> = Vec::with_capacity(args.len());
    for arg in &args {
        data.push(alloc_string(arg));
    }
    let ptr = data.as_mut_ptr();
    let len = data.len();
    let cap = data.capacity();
    std::mem::forget(data);
    unsafe {
        (*out_array).data = ptr as *mut u8;
        (*out_array).length = len;
        (*out_array).capacity = cap;
    }
}

/// Returns the current process's own PID.
#[no_mangle]
pub extern "C" fn tyrus_process_pid() -> u32 {
    std::process::id()
}

/// Returns the parent process's PID, or `0` if it cannot be determined.
#[no_mangle]
pub extern "C" fn tyrus_process_ppid() -> u32 {
    let Ok(pid) = sysinfo::get_current_pid() else {
        return 0;
    };
    let mut system = sysinfo::System::new();
    system.refresh_process(pid);
    system
        .process(pid)
        .and_then(sysinfo::Process::parent)
        .map(|parent| parent.as_u32())
        .unwrap_or(0)
}

/// Returns the current working directory as a freshly allocated C string the
/// caller owns, or an empty string if it cannot be determined.
#[no_mangle]
pub extern "C" fn tyrus_process_cwd() -> TyrusString {
    let cwd = std::env::current_dir()
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_default();
    alloc_string(&cwd)
}

/// Returns how many milliseconds this process has been running, or `0` if
/// its start time cannot be determined.
#[no_mangle]
pub extern "C" fn tyrus_process_uptime() -> u64 {
    let Ok(pid) = sysinfo::get_current_pid() else {
        return 0;
    };
    let mut system = sysinfo::System::new();
    system.refresh_process(pid);
    let Some(process) = system.process(pid) else {
        return 0;
    };
    let start_seconds = process.start_time();
    let now_seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(start_seconds);
    now_seconds.saturating_sub(start_seconds) * 1000
}

/// Field layout mirrors `MemoryInfo` (`crates/tyrus-core/src/type_checker/type_checker.rs`
/// built-in interfaces) exactly: codegen allocates a `MemoryInfo`-shaped
/// struct and passes its address here to fill in place.
///
/// Fills `out` with the process's resident set size, in bytes. Zeroed if it
/// cannot be determined.
///
/// # Safety
///
/// `out` must point at a writable `MemoryUsage`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_process_memory_usage(out: *mut MemoryUsage) {
    if out.is_null() {
        return;
    }
    let rss = sysinfo::get_current_pid()
        .ok()
        .map(|pid| {
            let mut system = sysinfo::System::new();
            system.refresh_process(pid);
            system
                .process(pid)
                .map(sysinfo::Process::memory)
                .unwrap_or(0)
        })
        .unwrap_or(0);
    unsafe {
        (*out).rss = rss;
    }
}

/// Field layout mirrors `CpuUsage` (`crates/tyrus-core/src/type_checker/type_checker.rs`
/// built-in interfaces) exactly.
///
/// Fills `out` with cumulative user/system CPU time consumed by this process
/// since it started, in microseconds. Zeroed on platforms without a cheap
/// single-read equivalent of POSIX `getrusage` (currently: non-Unix targets).
///
/// # Safety
///
/// `out` must point at a writable `CpuUsage`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_process_cpu_usage(out: *mut CpuUsage) {
    if out.is_null() {
        return;
    }
    let (user, system) = platform_cpu_usage_micros();
    unsafe {
        (*out).user = user;
        (*out).system = system;
    }
}

#[cfg(unix)]
fn platform_cpu_usage_micros() -> (u64, u64) {
    let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
    let result = unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut usage) };
    if result != 0 {
        return (0, 0);
    }
    let to_micros =
        |tv: libc::timeval| (tv.tv_sec as u64).saturating_mul(1_000_000) + tv.tv_usec as u64;
    (to_micros(usage.ru_utime), to_micros(usage.ru_stime))
}

#[cfg(not(unix))]
fn platform_cpu_usage_micros() -> (u64, u64) {
    (0, 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static CANCELLED_STDIN_WRITE_DROPS: AtomicUsize = AtomicUsize::new(0);

    unsafe extern "C" fn drop_cancelled_stdin_payload(value: *mut std::ffi::c_void) {
        CANCELLED_STDIN_WRITE_DROPS.fetch_add(1, Ordering::Relaxed);
        unsafe { crate::async_payload::tyrus_drop_async_copy_array(value) };
    }

    fn owned_byte_payload(length: usize) -> *mut std::ffi::c_void {
        let data = unsafe { libc::calloc(length, 1) }.cast::<u8>();
        assert!(!data.is_null(), "test byte allocation must succeed");
        Box::into_raw(Box::new(TyrusArray {
            data,
            length,
            capacity: length,
        }))
        .cast()
    }

    #[test]
    fn pid_is_this_process_own_id() {
        assert_eq!(tyrus_process_pid(), std::process::id());
    }

    #[test]
    fn ppid_is_a_different_process_than_pid() {
        let ppid = tyrus_process_ppid();
        assert_ne!(ppid, tyrus_process_pid());
    }

    #[test]
    fn cwd_matches_std_env_current_dir() {
        let expected = std::env::current_dir()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let pointer = tyrus_process_cwd();
        assert!(!pointer.is_null());
        let actual = unsafe { pointer.as_str() }.to_owned();
        unsafe { pointer.release() };
        assert_eq!(actual, expected);
    }

    #[test]
    fn uptime_is_a_small_but_non_negative_number_of_milliseconds() {
        // The test process itself just started, so this must be small, but
        // never negative/huge, which would mean start/now got swapped.
        assert!(tyrus_process_uptime() < 60_000);
    }

    #[test]
    fn memory_usage_reports_a_positive_rss() {
        let mut usage = MemoryUsage { rss: 0 };
        unsafe { tyrus_process_memory_usage(&mut usage) };
        assert!(usage.rss > 0);
    }

    #[test]
    fn cpu_usage_reports_non_negative_user_and_system_micros() {
        let mut usage = CpuUsage { user: 0, system: 0 };
        unsafe { tyrus_process_cpu_usage(&mut usage) };
        // Just running the test harness burns some user time; system may
        // legitimately be 0 for a short-lived, syscall-light test process.
        assert!(usage.user > 0 || usage.system > 0);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn exec_preserves_stdout_bytes_and_reports_the_exit_code() {
        let command = unsafe { TyrusString::lend("sh") }.expect("static command is valid");
        let arguments = [
            unsafe { TyrusString::lend("-c") }.expect("static argument is valid"),
            unsafe { TyrusString::lend("printf '\\000stream-bytes'; exit 7") }
                .expect("static argument is valid"),
        ];
        let child = unsafe {
            tyrus_process_exec(
                command,
                &TyrusStringArray {
                    data: arguments.as_ptr(),
                    length: arguments.len(),
                    capacity: arguments.len(),
                },
            )
        };
        assert!(!child.is_null());
        let stdout = unsafe { tyrus_child_process_stdout(child) };
        let mut output = Vec::new();
        while let Some(chunk) = unsafe { crate::stream::read_byte_stream(stdout).await.unwrap() } {
            output.extend_from_slice(&chunk);
        }
        let wait = unsafe { tyrus_child_process_wait(child) };
        unsafe {
            assert_eq!(crate::promise::wait_until_settled(wait), 1);
            let code = crate::tyrus_promise_await(wait).cast::<i32>();
            assert_eq!(*code, 7);
            crate::tyrus_promise_free(wait);
            crate::stream::tyrus_readable_stream_free(stdout);
            tyrus_child_process_free(child);
        }
        assert_eq!(output, b"\0stream-bytes");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn kill_unblocks_wait_for_a_running_process() {
        let command = unsafe { TyrusString::lend("sh") }.expect("static command is valid");
        let arguments = [
            unsafe { TyrusString::lend("-c") }.expect("static argument is valid"),
            unsafe { TyrusString::lend("sleep 30") }.expect("static argument is valid"),
        ];
        let child = unsafe {
            tyrus_process_exec(
                command,
                &TyrusStringArray {
                    data: arguments.as_ptr(),
                    length: arguments.len(),
                    capacity: arguments.len(),
                },
            )
        };
        assert!(!child.is_null());
        let kill = unsafe { tyrus_child_process_kill(child) };
        unsafe {
            assert_eq!(crate::promise::wait_until_settled(kill), 1);
            crate::tyrus_promise_free(kill);
        }
        let wait = unsafe { tyrus_child_process_wait(child) };
        unsafe {
            assert_eq!(crate::promise::wait_until_settled(wait), 1);
            let code = crate::tyrus_promise_await(wait).cast::<i32>();
            assert!(*code <= 0, "terminated process must not report success");
            crate::tyrus_promise_free(wait);
            tyrus_child_process_free(child);
        }
    }

    #[test]
    fn exec_reports_a_recoverable_error_for_an_unknown_command() {
        let command = unsafe { TyrusString::lend("tyrus-command-that-does-not-exist") }
            .expect("static command is valid");
        let child = unsafe {
            tyrus_process_exec(
                command,
                &TyrusStringArray {
                    data: std::ptr::null(),
                    length: 0,
                    capacity: 0,
                },
            )
        };
        assert!(child.is_null());

        let mut error = ProcessErrorTaken {
            code: TyrusString::null(),
            message: TyrusString::null(),
        };
        unsafe { tyrus_process_take_error(&mut error) };
        assert_eq!(unsafe { error.code.as_str() }, "ERR_PROCESS_SPAWN_FAILED");
        assert_eq!(unsafe { error.message.as_str() }, "failed to start process");
    }

    #[cfg(unix)]
    #[test]
    fn exec_reports_permission_denied_for_a_file_without_the_execute_bit() {
        use std::os::unix::fs::PermissionsExt;

        let path = std::env::temp_dir().join(format!(
            "tyrus-process-not-executable-{}",
            std::process::id()
        ));
        std::fs::write(&path, "#!/bin/sh\nexit 0\n").expect("the fixture script is writable");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644))
            .expect("the fixture permissions can be set");
        let path_text = path.to_str().expect("the temp path is UTF-8").to_owned();
        let command = unsafe { TyrusString::lend(&path_text) }.expect("the fixture path is valid");
        let child = unsafe {
            tyrus_process_exec(
                command,
                &TyrusStringArray {
                    data: std::ptr::null(),
                    length: 0,
                    capacity: 0,
                },
            )
        };
        let _ = std::fs::remove_file(&path);
        assert!(child.is_null());

        let mut error = ProcessErrorTaken {
            code: TyrusString::null(),
            message: TyrusString::null(),
        };
        unsafe { tyrus_process_take_error(&mut error) };
        assert_eq!(
            unsafe { error.code.as_str() },
            "ERR_PROCESS_PERMISSION_DENIED"
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn closing_stdin_delivers_eof_to_the_child() {
        let command = unsafe { TyrusString::lend("sh") }.expect("static command is valid");
        let arguments = [
            unsafe { TyrusString::lend("-c") }.expect("static argument is valid"),
            unsafe { TyrusString::lend("IFS= read -r line; printf 'received:%s' \"$line\"") }
                .expect("static argument is valid"),
        ];
        let child = unsafe {
            tyrus_process_exec(
                command,
                &TyrusStringArray {
                    data: arguments.as_ptr(),
                    length: arguments.len(),
                    capacity: arguments.len(),
                },
            )
        };
        assert!(!child.is_null());
        let stdin = unsafe { tyrus_child_process_stdin(child) };
        let stdout = unsafe { tyrus_child_process_stdout(child) };
        unsafe {
            crate::stream::write_byte_stream(stdin, b"payload\n".to_vec())
                .await
                .unwrap();
            crate::stream::close_byte_writable_stream(stdin)
                .await
                .unwrap();
        }
        let mut output = Vec::new();
        while let Some(chunk) = unsafe { crate::stream::read_byte_stream(stdout).await.unwrap() } {
            output.extend_from_slice(&chunk);
        }
        let wait = unsafe { tyrus_child_process_wait(child) };
        unsafe {
            assert_eq!(crate::promise::wait_until_settled(wait), 1);
            assert_eq!(*crate::tyrus_promise_await(wait).cast::<i32>(), 0);
            crate::tyrus_promise_free(wait);
            crate::stream::tyrus_writable_stream_free(stdin);
            crate::stream::tyrus_readable_stream_free(stdout);
            tyrus_child_process_free(child);
        }
        assert_eq!(output, b"received:payload");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn stdout_and_stderr_remain_independent_streams() {
        let command = unsafe { TyrusString::lend("sh") }.expect("static command is valid");
        let arguments = [
            unsafe { TyrusString::lend("-c") }.expect("static argument is valid"),
            unsafe { TyrusString::lend("printf output; printf diagnostic >&2") }
                .expect("static argument is valid"),
        ];
        let child = unsafe {
            tyrus_process_exec(
                command,
                &TyrusStringArray {
                    data: arguments.as_ptr(),
                    length: arguments.len(),
                    capacity: arguments.len(),
                },
            )
        };
        assert!(!child.is_null());
        let stdout = unsafe { tyrus_child_process_stdout(child) };
        let stderr = unsafe { tyrus_child_process_stderr(child) };
        let mut output = Vec::new();
        while let Some(chunk) = unsafe { crate::stream::read_byte_stream(stdout).await.unwrap() } {
            output.extend_from_slice(&chunk);
        }
        let mut diagnostics = Vec::new();
        while let Some(chunk) = unsafe { crate::stream::read_byte_stream(stderr).await.unwrap() } {
            diagnostics.extend_from_slice(&chunk);
        }
        unsafe {
            crate::stream::tyrus_readable_stream_free(stdout);
            crate::stream::tyrus_readable_stream_free(stderr);
            tyrus_child_process_free(child);
        }
        assert_eq!(output, b"output");
        assert_eq!(diagnostics, b"diagnostic");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn stdout_backpressure_preserves_output_larger_than_the_stream_capacity() {
        let command = unsafe { TyrusString::lend("dd") }.expect("static command is valid");
        let arguments = [
            unsafe { TyrusString::lend("if=/dev/zero") }.expect("static argument is valid"),
            unsafe { TyrusString::lend("bs=1024") }.expect("static argument is valid"),
            unsafe { TyrusString::lend("count=512") }.expect("static argument is valid"),
        ];
        let child = unsafe {
            tyrus_process_exec(
                command,
                &TyrusStringArray {
                    data: arguments.as_ptr(),
                    length: arguments.len(),
                    capacity: arguments.len(),
                },
            )
        };
        assert!(!child.is_null());
        let stdout = unsafe { tyrus_child_process_stdout(child) };
        let mut output = Vec::new();
        while let Some(chunk) = unsafe { crate::stream::read_byte_stream(stdout).await.unwrap() } {
            output.extend_from_slice(&chunk);
        }
        let wait = unsafe { tyrus_child_process_wait(child) };
        unsafe {
            assert_eq!(crate::promise::wait_until_settled(wait), 1);
            assert_eq!(*crate::tyrus_promise_await(wait).cast::<i32>(), 0);
            crate::tyrus_promise_free(wait);
            crate::stream::tyrus_readable_stream_free(stdout);
            tyrus_child_process_free(child);
        }
        assert_eq!(output.len(), PROCESS_STREAM_CAPACITY_BYTES * 2);
        assert!(output.iter().all(|byte| *byte == 0));
    }

    #[cfg(unix)]
    #[test]
    fn cancelling_a_blocked_stdout_read_keeps_the_child_lifecycle_usable() {
        let command = unsafe { TyrusString::lend("sleep") }.expect("static command is valid");
        let arguments = [unsafe { TyrusString::lend("30") }.expect("static argument is valid")];
        let child = unsafe {
            tyrus_process_exec(
                command,
                &TyrusStringArray {
                    data: arguments.as_ptr(),
                    length: arguments.len(),
                    capacity: arguments.len(),
                },
            )
        };
        assert!(!child.is_null());
        let stdout = unsafe { tyrus_child_process_stdout(child) };
        let read = unsafe { crate::stream::tyrus_readable_stream_read(stdout) };
        assert_eq!(
            unsafe {
                crate::tyrus_promise_request_cancel(
                    read,
                    TyrusString::literal("cancel process stdout read"),
                )
            },
            1
        );
        unsafe {
            crate::promise::wait_until_settled(read);
            assert_eq!(
                crate::tyrus_promise_state(read),
                crate::TYRUS_PROMISE_CANCELLED
            );
            crate::tyrus_promise_free(read);
        }

        let kill = unsafe { tyrus_child_process_kill(child) };
        unsafe {
            assert_eq!(crate::promise::wait_until_settled(kill), 1);
            crate::tyrus_promise_free(kill);
        }
        let wait = unsafe { tyrus_child_process_wait(child) };
        unsafe {
            assert_eq!(crate::promise::wait_until_settled(wait), 1);
            crate::tyrus_promise_free(wait);
            crate::stream::tyrus_readable_stream_free(stdout);
            tyrus_child_process_free(child);
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn cancelling_a_blocked_stdin_write_releases_its_unaccepted_chunk() {
        CANCELLED_STDIN_WRITE_DROPS.store(0, Ordering::Relaxed);
        let command = unsafe { TyrusString::lend("sleep") }.expect("static command is valid");
        let arguments = [unsafe { TyrusString::lend("30") }.expect("static argument is valid")];
        let child = unsafe {
            tyrus_process_exec(
                command,
                &TyrusStringArray {
                    data: arguments.as_ptr(),
                    length: arguments.len(),
                    capacity: arguments.len(),
                },
            )
        };
        assert!(!child.is_null());
        let stdin = unsafe { tyrus_child_process_stdin(child) };
        let full_chunk = vec![0; PROCESS_STREAM_CAPACITY_BYTES];
        tokio::time::timeout(std::time::Duration::from_secs(1), unsafe {
            crate::stream::write_byte_stream(stdin, full_chunk.clone())
        })
        .await
        .expect("the first stdin chunk must enter the stream")
        .unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(1), unsafe {
            crate::stream::write_byte_stream(stdin, full_chunk)
        })
        .await
        .expect("the adapter must dequeue the first stdin chunk")
        .unwrap();

        let blocked = unsafe {
            crate::stream::tyrus_writable_stream_write(
                stdin,
                owned_byte_payload(PROCESS_STREAM_CAPACITY_BYTES),
                PROCESS_STREAM_CAPACITY_BYTES,
                Some(drop_cancelled_stdin_payload),
            )
        };
        assert_eq!(
            unsafe {
                crate::tyrus_promise_request_cancel(
                    blocked,
                    TyrusString::literal("cancel process stdin write"),
                )
            },
            1
        );
        unsafe {
            crate::promise::wait_until_settled(blocked);
            assert_eq!(
                crate::tyrus_promise_state(blocked),
                crate::TYRUS_PROMISE_CANCELLED
            );
            crate::tyrus_promise_free(blocked);
        }
        assert_eq!(CANCELLED_STDIN_WRITE_DROPS.load(Ordering::Relaxed), 1);

        let kill = unsafe { tyrus_child_process_kill(child) };
        unsafe {
            assert_eq!(crate::promise::wait_until_settled(kill), 1);
            crate::tyrus_promise_free(kill);
            crate::stream::tyrus_writable_stream_free(stdin);
            tyrus_child_process_free(child);
        }
    }

    #[cfg(unix)]
    #[test]
    fn dropping_the_last_handle_terminates_and_reaps_the_child() {
        let command = unsafe { TyrusString::lend("sleep") }.expect("static command is valid");
        let arguments = [unsafe { TyrusString::lend("30") }.expect("static argument is valid")];
        let child = unsafe {
            tyrus_process_exec(
                command,
                &TyrusStringArray {
                    data: arguments.as_ptr(),
                    length: arguments.len(),
                    capacity: arguments.len(),
                },
            )
        };
        assert!(!child.is_null());
        let pid = unsafe { tyrus_child_process_pid(child) };
        unsafe { tyrus_child_process_free(child) };

        let status = Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stderr(Stdio::null())
            .status()
            .expect("kill utility must be available on Unix");
        assert!(
            !status.success(),
            "dropped child must not remain running or zombie"
        );
    }
}
