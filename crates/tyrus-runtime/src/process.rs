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
//! path and the user's arguments start at index 1 — the C and Rust convention.

use super::strings::alloc_string;
use super::types::TyrusArray;
use std::ffi::c_char;
use tyrus_string::TyrusString;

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
    let mut data: Vec<*const c_char> = Vec::with_capacity(args.len());
    for arg in &args {
        data.push(alloc_string(arg) as *const c_char);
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

/// Field layout mirrors `MemoryInfo` (`crates/tyrus-core/src/type_checker.rs`
/// built-in interfaces) exactly: codegen allocates a `MemoryInfo`-shaped
/// struct and passes its address here to fill in place.
#[repr(C)]
pub struct MemoryUsage {
    pub rss: u64,
}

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

/// Field layout mirrors `CpuUsage` (`crates/tyrus-core/src/type_checker.rs`
/// built-in interfaces) exactly.
#[repr(C)]
pub struct CpuUsage {
    pub user: u64,
    pub system: u64,
}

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
        let actual = unsafe { std::ffi::CString::from_raw(pointer) }
            .to_string_lossy()
            .into_owned();
        assert_eq!(actual, expected);
    }

    #[test]
    fn uptime_is_a_small_but_non_negative_number_of_milliseconds() {
        // The test process itself just started, so this must be small — but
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
}
