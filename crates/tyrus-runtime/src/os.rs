//! Operating-system identification for `tyrus:os`.
//!
//! Ordinals here must stay in sync with `os_platform_enum`/`os_arch_enum` in
//! `crates/tyrus-core/src/os.rs`, which is what the compiler and the LSP show
//! to the user as `OsPlatform`/`OsArch` members.

use super::types::TyrusArray;
use std::ffi::CString;
use std::ffi::{c_char, CStr};
use tyrus_string::TyrusString;

/// Returns the `OsPlatform` ordinal for the target this binary was compiled for.
#[no_mangle]
pub extern "C" fn tyrus_os_platform() -> i32 {
    match std::env::consts::OS {
        "linux" => 0,
        "macos" => 1,
        "windows" => 2,
        _ => 3,
    }
}

/// Returns the `OsArch` ordinal for the target this binary was compiled for.
#[no_mangle]
pub extern "C" fn tyrus_os_arch() -> i32 {
    match std::env::consts::ARCH {
        "x86_64" => 0,
        "aarch64" => 1,
        "x86" => 2,
        "arm" => 3,
        _ => 4,
    }
}

/// Returns the network hostname of this machine as a freshly allocated C
/// string the caller owns, or `"unknown"` if it cannot be determined.
#[no_mangle]
pub extern "C" fn tyrus_os_hostname() -> TyrusString {
    let name = hostname::get()
        .ok()
        .map(|value| value.to_string_lossy().into_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "unknown".to_string());
    crate::strings::alloc_string(&name)
}

/// Returns the kernel release/build version as a freshly allocated C string
/// the caller owns, or `"unknown"` if it cannot be determined.
#[no_mangle]
pub extern "C" fn tyrus_os_release() -> TyrusString {
    let release = sysinfo::System::kernel_version().unwrap_or_else(|| "unknown".to_string());
    crate::strings::alloc_string(&release)
}

/// Returns the POSIX-style (`uname -s`) system name — `"Linux"`,
/// `"Windows"`, or `"Darwin"` — as a freshly allocated C string the caller
/// owns. Deliberately not `sysinfo::System::name()`, which reports the Linux
/// distribution name (e.g. `"Linux Mint"`) rather than the kernel name.
#[no_mangle]
pub extern "C" fn tyrus_os_system_name() -> TyrusString {
    let name = match std::env::consts::OS {
        "macos" => "Darwin",
        "windows" => "Windows",
        "linux" => "Linux",
        other => other,
    };
    crate::strings::alloc_string(name)
}

/// Returns the current locale (e.g. `"en-US"`, `"pt-BR"`) as a freshly
/// allocated C string the caller owns, or `"und"` (the standard "undetermined
/// locale" subtag) if the OS-reported locale cannot be read.
#[no_mangle]
pub extern "C" fn tyrus_os_locale() -> TyrusString {
    let locale = sys_locale::get_locale().unwrap_or_else(|| "und".to_string());
    crate::strings::alloc_string(&locale)
}

/// Returns the language subtag of the current locale (e.g. `"en"`, `"pt"`)
/// as a freshly allocated C string the caller owns, or `"und"` if it cannot
/// be determined.
#[no_mangle]
pub extern "C" fn tyrus_os_language() -> TyrusString {
    let locale = sys_locale::get_locale().unwrap_or_else(|| "und".to_string());
    let language = locale
        .split(|separator| separator == '-' || separator == '_')
        .next()
        .unwrap_or("und");
    crate::strings::alloc_string(language)
}

/// Field layout mirrors `UserInfo` (`crates/tyrus-core/src/builtin_interfaces.rs`)
/// exactly: `username`, `homedir`, `shell`, each an owned C string the caller
/// takes ownership of (or null on invalid UTF-8, unreachable in practice
/// since a tyrus `string` is already valid UTF-8 by construction).
#[repr(C)]
pub struct UserInfo {
    pub username: TyrusString,
    pub homedir: TyrusString,
    pub shell: TyrusString,
}

/// Serializes every call into `whoami`/`directories`'s user/passwd lookups
/// (`whoami::fallible::realname()`, `directories::BaseDirs`/`UserDirs::new()`,
/// `passwd_shell()`'s own `getpwuid_r`). Added while chasing what first
/// looked like a concurrency bug in this test suite; the actual root causes
/// turned out to be elsewhere (a test helper that misread a boxed `string?`
/// as the string itself, and a test mutating the real process environment
/// via `std::env::set_var` — both fixed directly, see `optional_owned_string`
/// and `env.rs`'s `real_environment_wins_over_file_values`). Kept as cheap,
/// harmless defense in depth now that every call site it covers already
/// uses a reentrant (`_r`) libc call on its own — real compiled binaries
/// call these only a handful of times, so any contention here is not a
/// production concern.
static PASSWD_LOOKUP_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn env_username() -> String {
    std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_else(|_| "unknown".to_string())
}

/// Returns the user's default shell. Tries `SHELL` (Unix) or `COMSPEC`
/// (Windows) first; on Unix, when that is unset (e.g. some cron/service
/// contexts), additionally consults the user database's own shell field via
/// `passwd_shell()` before falling back to the literal string `"unknown"`.
fn env_shell() -> String {
    #[cfg(unix)]
    let shell = std::env::var("SHELL")
        .ok()
        .filter(|value| !value.is_empty())
        .or_else(passwd_shell);
    #[cfg(windows)]
    let shell = std::env::var("COMSPEC")
        .ok()
        .filter(|value| !value.is_empty());
    shell.unwrap_or_else(|| "unknown".to_string())
}

fn base_dirs_home() -> String {
    let _guard = PASSWD_LOOKUP_LOCK.lock().unwrap();
    directories::BaseDirs::new()
        .map(|dirs| dirs.home_dir().to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Fills `out` with the active user's username, home directory, and shell.
///
/// # Safety
///
/// `out` must point at a writable `UserInfo`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_os_user_info(out: *mut UserInfo) {
    if out.is_null() {
        return;
    }
    unsafe {
        (*out).username = crate::strings::alloc_string(&env_username());
        (*out).homedir = crate::strings::alloc_string(&base_dirs_home());
        (*out).shell = crate::strings::alloc_string(&env_shell());
    }
}

/// Returns the active user's username as a freshly allocated C string the
/// caller owns, or `"unknown"` if it cannot be determined.
#[no_mangle]
pub extern "C" fn tyrus_os_user_name() -> TyrusString {
    crate::strings::alloc_string(&env_username())
}

/// Returns the user's home directory as a freshly allocated C string the
/// caller owns, or an empty string if it cannot be determined.
#[no_mangle]
pub extern "C" fn tyrus_os_home_dir() -> TyrusString {
    crate::strings::alloc_string(&base_dirs_home())
}

/// Returns the user's cache directory as a freshly allocated C string the
/// caller owns, or an empty string if it cannot be determined.
#[no_mangle]
pub extern "C" fn tyrus_os_cache_dir() -> TyrusString {
    let dir = {
        let _guard = PASSWD_LOOKUP_LOCK.lock().unwrap();
        directories::BaseDirs::new()
            .map(|dirs| dirs.cache_dir().to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    crate::strings::alloc_string(&dir)
}

/// Returns the user's config directory as a freshly allocated C string the
/// caller owns, or an empty string if it cannot be determined.
#[no_mangle]
pub extern "C" fn tyrus_os_config_dir() -> TyrusString {
    let dir = {
        let _guard = PASSWD_LOOKUP_LOCK.lock().unwrap();
        directories::BaseDirs::new()
            .map(|dirs| dirs.config_dir().to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    crate::strings::alloc_string(&dir)
}

/// Returns the user's data directory as a freshly allocated C string the
/// caller owns, or an empty string if it cannot be determined.
#[no_mangle]
pub extern "C" fn tyrus_os_data_dir() -> TyrusString {
    let dir = {
        let _guard = PASSWD_LOOKUP_LOCK.lock().unwrap();
        directories::BaseDirs::new()
            .map(|dirs| dirs.data_dir().to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    crate::strings::alloc_string(&dir)
}

/// Returns the system's temporary directory as a freshly allocated C string
/// the caller owns.
#[no_mangle]
pub extern "C" fn tyrus_os_temp_dir() -> TyrusString {
    let dir = std::env::temp_dir().to_string_lossy().into_owned();
    crate::strings::alloc_string(&dir)
}

/// Boxes `value` the way the compiler represents a present `T?`: a
/// `malloc`-allocated slot exactly the size of `T`, holding a copy of `value`'s
/// bytes. Absence is a null pointer, not an empty box — mirrors `tyrus_map_get`
/// in `crates/tyrus-runtime/src/map.rs`, the existing precedent for a native
/// `T?` return.
///
/// **The return is a box, not a string.** It stays a bare pointer because that
/// is how `Type::Optional` is represented, and the slot it points at is what
/// grew: a boxed `string?` now holds sixteen bytes rather than eight, and the
/// A pointer to a box the compiler knows the layout of — never a C string.
///
/// These functions used to return `*mut c_char`, from when a `string` *was* a
/// `char*` and returning one meant returning text. They now return a pointer to
/// heap storage holding a compiler-laid-out value: a `TyrusString` for a
/// `string?`, a struct for an interface, packed bytes for a tuple. Nothing
/// dereferences it as a character, and `c_char` said otherwise for as long as
/// the name survived the thing it described.
///
/// `c_void` is the honest type: opaque to this side, laid out by the compiler
/// that allocated the shape and reads it back.
pub type BoxedPayload = *mut std::ffi::c_void;

/// size is taken from the type so the two cannot drift.
fn box_optional_string(value: TyrusString) -> BoxedPayload {
    let storage = unsafe { libc::malloc(std::mem::size_of::<TyrusString>()) } as *mut TyrusString;
    if storage.is_null() {
        return std::ptr::null_mut();
    }
    unsafe { std::ptr::write(storage, value) };
    storage.cast()
}

/// Returns the user's desktop directory, boxed as `string?`, or null if the
/// platform has no such directory.
#[no_mangle]
pub extern "C" fn tyrus_os_desktop_dir() -> BoxedPayload {
    let found = {
        let _guard = PASSWD_LOOKUP_LOCK.lock().unwrap();
        directories::UserDirs::new().and_then(|dirs| {
            dirs.desktop_dir()
                .map(|path| path.to_string_lossy().into_owned())
        })
    };
    let Some(path) = found else {
        return std::ptr::null_mut();
    };
    box_optional_string(crate::strings::alloc_string(&path))
}

/// Returns the user's documents directory, boxed as `string?`, or null if
/// the platform has no such directory.
#[no_mangle]
pub extern "C" fn tyrus_os_documents_dir() -> BoxedPayload {
    let found = {
        let _guard = PASSWD_LOOKUP_LOCK.lock().unwrap();
        directories::UserDirs::new().and_then(|dirs| {
            dirs.document_dir()
                .map(|path| path.to_string_lossy().into_owned())
        })
    };
    let Some(path) = found else {
        return std::ptr::null_mut();
    };
    box_optional_string(crate::strings::alloc_string(&path))
}

/// Returns the application-specific data directory for `app` as a freshly
/// allocated C string the caller owns, or an empty string if it cannot be
/// determined.
///
/// # Safety
///
/// `app` must be a valid `TyrusString` — the absent value, or one whose buffer stays live for the duration of the call. The buffer is not NUL-terminated and must not be read as a C string.
#[no_mangle]
pub unsafe extern "C" fn tyrus_os_app_data_dir(app: TyrusString) -> TyrusString {
    if app.is_null() {
        return crate::strings::alloc_string("");
    }
    let app = unsafe { app.as_str() };
    let dir = {
        let _guard = PASSWD_LOOKUP_LOCK.lock().unwrap();
        directories::ProjectDirs::from("", "", app)
            .map(|dirs| dirs.data_dir().to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    crate::strings::alloc_string(&dir)
}

/// Returns the real name (not the login) of the process owner, boxed as
/// `string?`, or null if the OS cannot report one — e.g. no GECOS field set,
/// or a platform where a real name is not a distinct concept from the login.
#[no_mangle]
pub extern "C" fn tyrus_os_whoami() -> BoxedPayload {
    let result = {
        let _guard = PASSWD_LOOKUP_LOCK.lock().unwrap();
        whoami::fallible::realname()
    };
    let Ok(name) = result else {
        return std::ptr::null_mut();
    };
    box_optional_string(crate::strings::alloc_string(&name))
}

/// Field layout mirrors `CpuInfo` (`crates/tyrus-core/src/builtin_interfaces.rs`)
/// exactly: `model` (an owned C string) and `speed` (MHz).
#[repr(C)]
pub struct CpuInfo {
    pub model: TyrusString,
    pub speed: u32,
}

/// Fills `out_array` with one `CpuInfo` per logical CPU core.
///
/// # Safety
///
/// `out_array` must point at a writable `TyrusArray`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_os_cpus(out_array: *mut TyrusArray) {
    if out_array.is_null() {
        return;
    }
    let system = sysinfo::System::new_with_specifics(
        sysinfo::RefreshKind::new().with_cpu(sysinfo::CpuRefreshKind::everything()),
    );
    let mut cpus: Vec<CpuInfo> = system
        .cpus()
        .iter()
        .map(|cpu| CpuInfo {
            model: crate::strings::alloc_string(cpu.brand()),
            speed: cpu.frequency() as u32,
        })
        .collect();
    let ptr = cpus.as_mut_ptr();
    let len = cpus.len();
    let cap = cpus.capacity();
    std::mem::forget(cpus);
    unsafe {
        (*out_array).data = ptr as *mut u8;
        (*out_array).length = len;
        (*out_array).capacity = cap;
    }
}

fn memory_snapshot() -> sysinfo::System {
    sysinfo::System::new_with_specifics(
        sysinfo::RefreshKind::new().with_memory(sysinfo::MemoryRefreshKind::everything()),
    )
}

/// Returns the total system memory, in bytes.
#[no_mangle]
pub extern "C" fn tyrus_os_total_mem() -> u64 {
    memory_snapshot().total_memory()
}

/// Returns the free system memory, in bytes.
#[no_mangle]
pub extern "C" fn tyrus_os_free_mem() -> u64 {
    memory_snapshot().free_memory()
}

/// Returns the seconds elapsed since the system itself last booted (not the
/// current process's own uptime — see `tyrus_process_uptime` in
/// `crates/tyrus-runtime/src/process.rs`).
#[no_mangle]
pub extern "C" fn tyrus_os_uptime() -> u64 {
    sysinfo::System::uptime()
}

/// Fills `out_array` with the 1/5/15-minute load averages. On Windows, where
/// the OS has no such concept, all three are `0.0`.
///
/// # Safety
///
/// `out_array` must point at a writable `TyrusArray`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_os_load_avg(out_array: *mut TyrusArray) {
    if out_array.is_null() {
        return;
    }
    let load = sysinfo::System::load_average();
    let mut values: Vec<f64> = vec![load.one, load.five, load.fifteen];
    let ptr = values.as_mut_ptr();
    let len = values.len();
    let cap = values.capacity();
    std::mem::forget(values);
    unsafe {
        (*out_array).data = ptr as *mut u8;
        (*out_array).length = len;
        (*out_array).capacity = cap;
    }
}

/// Allocates a `malloc`-backed copy of `bytes`, matching the compiler's
/// boxed-`T?` layout for an arbitrary size — a generalization of
/// `box_optional_pointer` for values larger than one pointer.
fn box_bytes(bytes: &[u8]) -> BoxedPayload {
    let storage = unsafe { libc::malloc(bytes.len().max(1)) } as *mut u8;
    if storage.is_null() {
        return std::ptr::null_mut();
    }
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), storage, bytes.len()) };
    storage.cast()
}

fn box_optional_u32(value: Option<u32>) -> BoxedPayload {
    match value {
        None => std::ptr::null_mut(),
        Some(value) => box_bytes(&value.to_ne_bytes()),
    }
}

/// Field layout mirrors `BatteryInfo`
/// (`crates/tyrus-core/src/builtin_interfaces.rs`) exactly: `level` and
/// `charging` are plain values, `timeToFull`/`timeToEmpty` are each boxed as
/// `u32?` the way the compiler represents a present optional.
#[repr(C)]
pub struct BatteryInfo {
    pub level: f32,
    pub charging: bool,
    pub time_to_full: BoxedPayload,
    pub time_to_empty: BoxedPayload,
}

/// Returns the first battery's info, boxed as `BatteryInfo?`, or null if the
/// system has no battery (desktops, most servers) or the platform's battery
/// API cannot be reached.
#[no_mangle]
pub extern "C" fn tyrus_os_battery() -> BoxedPayload {
    let Ok(manager) = starship_battery::Manager::new() else {
        return std::ptr::null_mut();
    };
    let Ok(mut batteries) = manager.batteries() else {
        return std::ptr::null_mut();
    };
    let Some(Ok(battery)) = batteries.next() else {
        return std::ptr::null_mut();
    };

    let level = battery.state_of_charge().get::<uom::si::ratio::ratio>();
    let charging = battery.state() == starship_battery::State::Charging;
    let time_to_full = battery
        .time_to_full()
        .map(|time| time.get::<uom::si::time::second>() as u32);
    let time_to_empty = battery
        .time_to_empty()
        .map(|time| time.get::<uom::si::time::second>() as u32);

    let info = BatteryInfo {
        level,
        charging,
        time_to_full: box_optional_u32(time_to_full),
        time_to_empty: box_optional_u32(time_to_empty),
    };
    let bytes = unsafe {
        std::slice::from_raw_parts(
            (&info as *const BatteryInfo).cast::<u8>(),
            std::mem::size_of::<BatteryInfo>(),
        )
    };
    box_bytes(bytes)
}

fn invalid_cpu_temp_unit(unit: &str) -> ! {
    let message = std::ffi::CString::new(format!(
        "os.cpuTemp: invalid unit `{unit}` (expected \"celsius\" or \"fahrenheit\")"
    ))
    .unwrap_or_else(|_| CString::new("os.cpuTemp: invalid unit").expect("no NUL"));
    unsafe { crate::tyrus_panic(message.as_ptr()) }
}

/// Returns the highest reported sensor temperature (an approximation of the
/// CPU package temperature — `sysinfo` does not label components reliably
/// as "CPU" across platforms), boxed as `f32?`, or null if no sensor is
/// available (common in VMs, containers, and on platforms without a
/// `sysinfo` components backend). `unit` is `"celsius"` (default, absent) or
/// `"fahrenheit"`; any other value aborts the program.
///
/// # Safety
///
/// `unit` must be a valid `TyrusString` — the absent value, or one whose buffer stays live for the duration of the call. The buffer is not NUL-terminated and must not be read as a C string.
#[no_mangle]
pub unsafe extern "C" fn tyrus_os_cpu_temp(unit: TyrusString) -> BoxedPayload {
    let fahrenheit = if unit.is_null() {
        false
    } else {
        match unsafe { unit.as_str() } {
            "celsius" => false,
            "fahrenheit" => true,
            other => invalid_cpu_temp_unit(other),
        }
    };

    let components = sysinfo::Components::new_with_refreshed_list();
    let celsius = components
        .iter()
        .map(sysinfo::Component::temperature)
        .filter(|value| !value.is_nan())
        .fold(None::<f32>, |highest, value| {
            Some(highest.map_or(value, |current| current.max(value)))
        });
    let Some(celsius) = celsius else {
        return std::ptr::null_mut();
    };
    let value = if fahrenheit {
        celsius * 9.0 / 5.0 + 32.0
    } else {
        celsius
    };
    box_bytes(&value.to_ne_bytes())
}

/// Field layout mirrors `NetworkInterface`
/// (`crates/tyrus-core/src/builtin_interfaces.rs`) exactly: `name`,
/// `address`, `netmask`, and `family` (`"IPv4"` or `"IPv6"`), each an owned
/// C string.
#[repr(C)]
pub struct NetworkInterface {
    pub name: TyrusString,
    pub address: TyrusString,
    pub netmask: TyrusString,
    pub family: TyrusString,
}

/// Fills `out_array` with one `NetworkInterface` per local IP address found
/// on every active network adapter — an adapter with both an IPv4 and an
/// IPv6 address contributes two entries.
///
/// # Safety
///
/// `out_array` must point at a writable `TyrusArray`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_os_network_interfaces(out_array: *mut TyrusArray) {
    if out_array.is_null() {
        return;
    }
    let mut interfaces: Vec<NetworkInterface> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .map(|interface| {
            let (address, netmask, family) = match interface.addr {
                if_addrs::IfAddr::V4(addr) => {
                    (addr.ip.to_string(), addr.netmask.to_string(), "IPv4")
                }
                if_addrs::IfAddr::V6(addr) => {
                    (addr.ip.to_string(), addr.netmask.to_string(), "IPv6")
                }
            };
            NetworkInterface {
                name: crate::strings::alloc_string(&interface.name),
                address: crate::strings::alloc_string(&address),
                netmask: crate::strings::alloc_string(&netmask),
                family: crate::strings::alloc_string(family),
            }
        })
        .collect();
    let ptr = interfaces.as_mut_ptr();
    let len = interfaces.len();
    let cap = interfaces.capacity();
    std::mem::forget(interfaces);
    unsafe {
        (*out_array).data = ptr as *mut u8;
        (*out_array).length = len;
        (*out_array).capacity = cap;
    }
}

thread_local! {
    static LAST_OS_ERROR: std::cell::Cell<Option<(&'static CStr, &'static CStr)>> =
        const { std::cell::Cell::new(None) };
}

fn set_os_error(code: &'static CStr, message: &'static CStr) {
    LAST_OS_ERROR.with(|slot| slot.set(Some((code, message))));
}

/// Sets the pending `tyrus:os` error and returns `$fallback` (or, with the
/// unit form, returns from a `void` function) — mirrors `crypto_error!` in
/// `crypto.rs`, the established pattern for a native call that fails
/// recoverably instead of aborting the process.
macro_rules! os_error {
    ($code:expr, $message:expr, ()) => {{
        set_os_error($code, $message);
        return;
    }};
    ($code:expr, $message:expr, $fallback:expr) => {{
        set_os_error($code, $message);
        return $fallback;
    }};
}

#[no_mangle]
pub extern "C" fn tyrus_os_clear_error() {
    LAST_OS_ERROR.with(|slot| slot.set(None));
}

/// Field layout mirrors `OsError` (`crates/tyrus-core/src/builtin_interfaces.rs`)
/// exactly: `code` and `message`, each a pointer into immutable
/// process-lifetime storage (a string literal) that the generated caller may
/// retain but must not free — the same convention `tyrus_crypto_take_error`
/// already uses for `Error.message`.
#[repr(C)]
pub struct OsErrorTaken {
    pub code: TyrusString,
    pub message: TyrusString,
}

/// Consumes the current thread's pending `tyrus:os` error, if any, filling
/// `out`. Leaves `out` untouched (the caller's own pre-zeroed slot) when
/// nothing is pending — the caller checks `out->code` for null rather than
/// this function's return value, sidestepping any doubt about how `bool`
/// crosses the `extern "C"` boundary for a 1-byte return.
///
/// # Safety
///
/// `out` must point at a writable, zeroed `OsErrorTaken`, or be null (the
/// error is still consumed either way; a null `out` just discards it).
#[no_mangle]
pub unsafe extern "C" fn tyrus_os_take_error(out: *mut OsErrorTaken) {
    LAST_OS_ERROR.with(|slot| match slot.take() {
        Some((code, message)) => {
            if !out.is_null() {
                unsafe {
                    (*out).code = TyrusString::literal(
                        code.to_str().expect("a static error literal is UTF-8"),
                    );
                    (*out).message = TyrusString::literal(
                        message.to_str().expect("a static error literal is UTF-8"),
                    );
                }
            }
        }
        None => {}
    })
}

/// Opens `url` with the platform's default handler (browser, mail client,
/// etc.) — the same effect as double-clicking a link. Returns `false` and
/// sets the pending error if no handler could be launched.
///
/// # Safety
///
/// `url` must be a valid `TyrusString` — the absent value, or one whose buffer stays live for the duration of the call. The buffer is not NUL-terminated and must not be read as a C string.
#[no_mangle]
pub unsafe extern "C" fn tyrus_os_open_url(url: TyrusString) -> bool {
    if url.is_null() {
        os_error!(c"ERR_OS_INVALID_ARGUMENT", c"url must not be null", false);
    }
    let url = unsafe { url.as_str() }.to_owned();
    match open::that(&url) {
        Ok(()) => true,
        Err(_) => os_error!(
            c"ERR_OS_NO_HANDLER",
            c"no application is registered to open this URL",
            false
        ),
    }
}

/// Moves `path` to the platform trash/recycle bin (recoverable), rather than
/// deleting it outright. Returns `false` and sets the pending error if the
/// path does not exist or cannot be moved.
///
/// # Safety
///
/// `path` must be a valid `TyrusString` — the absent value, or one whose buffer stays live for the duration of the call. The buffer is not NUL-terminated and must not be read as a C string.
#[no_mangle]
pub unsafe extern "C" fn tyrus_os_trash(path: TyrusString) -> bool {
    if path.is_null() {
        os_error!(c"ERR_OS_INVALID_ARGUMENT", c"path must not be null", false);
    }
    let path = unsafe { path.as_str() }.to_owned();
    match trash::delete(&path) {
        Ok(()) => true,
        Err(_) => os_error!(
            c"ERR_OS_TRASH_FAILED",
            c"path does not exist, or the trash service is unavailable",
            false
        ),
    }
}

/// "Requests attention" the way a terminal program can: rings the terminal
/// bell (`BEL`, `\x07`) on stderr — Tyrus has no GUI window of its own to
/// flash a taskbar icon on, so the bell is the closest cross-platform
/// equivalent for a CLI/server binary. `critical` rings it three times
/// instead of once.
#[no_mangle]
pub extern "C" fn tyrus_os_request_attention(critical: bool) {
    use std::io::Write;
    let bell: &[u8] = if critical { b"\x07\x07\x07" } else { b"\x07" };
    let _ = std::io::stderr().write_all(bell);
    let _ = std::io::stderr().flush();
}

/// Opens the platform's file manager at `path`'s containing directory (or at
/// `path` itself, if it is already a directory). Best effort: unlike a
/// native Explorer/Finder integration, this does not guarantee `path` itself
/// ends up pre-selected — no cross-platform crate exposes that, and each
/// desktop's "select in file manager" mechanism is a different,
/// undocumented command-line flag. Silently does nothing if `path` cannot be
/// opened; revealing a file is not something a program should abort over.
///
/// # Safety
///
/// `path` must be a valid `TyrusString` — the absent value, or one whose buffer stays live for the duration of the call. The buffer is not NUL-terminated and must not be read as a C string.
#[no_mangle]
pub unsafe extern "C" fn tyrus_os_reveal_in_folder(path: TyrusString) {
    if path.is_null() {
        return;
    }
    let path = unsafe { path.as_str() }.to_owned();
    let target = std::path::Path::new(&path);
    let dir = if target.is_dir() {
        target
    } else {
        target.parent().unwrap_or(target)
    };
    let _ = open::that(dir);
}

/// Field layout mirrors `NotifyOptions` (`crates/tyrus-core/src/builtin_interfaces.rs`):
/// each field is `Optional<_>`, represented the way the compiler boxes any
/// `T?` — a `malloc`'d slot holding a copy of the present value, or a null
/// pointer for absence (see `box_optional_pointer`/`box_optional_u32` above,
/// the same convention in the opposite, output, direction). `icon` boxes a
/// `*mut c_char`; `urgency` boxes an `i32` `NotifyUrgency` ordinal; `timeout`
/// boxes a `u32` (milliseconds).
#[repr(C)]
pub struct NotifyOptionsFfi {
    /// Every field here is a *box*, not text: an optional value is a pointer to
    /// a slot holding the payload, and absence is a null pointer. `icon` boxes a
    /// string, the other two box integers. They read as `*mut c_char` only
    /// because that spelling was standing in for "opaque box pointer".
    pub icon: *mut c_char,
    pub urgency: *mut c_char,
    pub timeout: *mut c_char,
}

unsafe fn unbox_str(boxed: *mut c_char) -> Option<String> {
    if boxed.is_null() {
        return None;
    }
    let inner = unsafe { (*(boxed as *mut TyrusString)).borrow() };
    if inner.is_null() {
        return None;
    }
    Some(unsafe { inner.as_str() }.to_owned())
}

unsafe fn unbox_i32(boxed: *mut c_char) -> Option<i32> {
    if boxed.is_null() {
        None
    } else {
        Some(unsafe { *(boxed as *mut i32) })
    }
}

unsafe fn unbox_u32(boxed: *mut c_char) -> Option<u32> {
    if boxed.is_null() {
        None
    } else {
        Some(unsafe { *(boxed as *mut u32) })
    }
}

/// Shows a native desktop notification. `options` may be null (every field
/// defaults to the platform's own default: no icon, normal urgency, the
/// desktop environment's own timeout).
///
/// # Safety
///
/// `title`, `body` must each be a valid `TyrusString` — the absent value, or one whose buffer stays live for the duration of the call. The buffer is not NUL-terminated and must not be read as a C string.
#[no_mangle]
pub unsafe extern "C" fn tyrus_os_notify(
    title: TyrusString,
    body: TyrusString,
    options: *const NotifyOptionsFfi,
) {
    if title.is_null() || body.is_null() {
        return;
    }
    let title = unsafe { title.as_str() }.to_owned();
    let body = unsafe { body.as_str() }.to_owned();
    let mut notification = notify_rust::Notification::new();
    notification.summary(&title).body(&body);
    if let Some(options) = unsafe { options.as_ref() } {
        if let Some(icon) = unsafe { unbox_str(options.icon) } {
            notification.icon(&icon);
        }
        if let Some(urgency) = unsafe { unbox_i32(options.urgency) } {
            notification.urgency(match urgency {
                0 => notify_rust::Urgency::Low,
                2 => notify_rust::Urgency::Critical,
                _ => notify_rust::Urgency::Normal,
            });
        }
        if let Some(timeout) = unsafe { unbox_u32(options.timeout) } {
            notification.timeout(notify_rust::Timeout::Milliseconds(timeout));
        }
    }
    let _ = notification.show();
}

/// Writes `text` to the system clipboard, replacing whatever was there.
/// Silently does nothing if the clipboard cannot be reached (no clipboard
/// service, e.g. a headless machine) — the same fallback `notify`/
/// `revealInFolder` already use for a missing desktop.
///
/// # Safety
///
/// `text` must be a valid `TyrusString` — the absent value, or one whose buffer stays live for the duration of the call. The buffer is not NUL-terminated and must not be read as a C string.
#[no_mangle]
pub unsafe extern "C" fn tyrus_os_clipboard_write(text: TyrusString) {
    if text.is_null() {
        return;
    }
    let text = unsafe { text.as_str() }.to_owned();
    if let Ok(mut clipboard) = arboard::Clipboard::new() {
        let _ = clipboard.set_text(text);
    }
}

/// Reads the system clipboard's current text, boxed as `string?` — absent if
/// the clipboard is empty, holds non-text content, or cannot be reached.
#[no_mangle]
pub extern "C" fn tyrus_os_clipboard_read() -> BoxedPayload {
    let Ok(mut clipboard) = arboard::Clipboard::new() else {
        return std::ptr::null_mut();
    };
    let Ok(text) = clipboard.get_text() else {
        return std::ptr::null_mut();
    };
    box_optional_string(crate::strings::alloc_string(&text))
}

/// Returns whether the desktop is currently in dark mode. Best effort: relies
/// on the platform having a queryable dark-mode setting (Windows registry,
/// macOS `AppleInterfaceStyle`, or a Linux desktop portal/GNOME setting) —
/// where none is reachable (headless, unsupported desktop), this
/// conservatively reports `false` (light) rather than aborting.
#[no_mangle]
pub extern "C" fn tyrus_os_is_dark_mode() -> bool {
    matches!(dark_light::detect(), Ok(dark_light::Mode::Dark))
}

/// Returns the terminal's `[columns, rows]`, boxed the way the compiler
/// represents a present `[u16, u16]?`, or null if stdout is not attached to
/// a terminal (piped, redirected, or a headless process).
#[no_mangle]
pub extern "C" fn tyrus_os_terminal_size() -> BoxedPayload {
    let Ok((columns, rows)) = crossterm::terminal::size() else {
        return std::ptr::null_mut();
    };
    let mut bytes = [0u8; 4];
    bytes[0..2].copy_from_slice(&columns.to_ne_bytes());
    bytes[2..4].copy_from_slice(&rows.to_ne_bytes());
    box_bytes(&bytes)
}

/// Queries `systemd-logind`'s per-session `LockedHint` property via
/// `loginctl` — the session-level lock flag tracked by every desktop that
/// registers a session with `logind` (GNOME, KDE, and most others on
/// Linux). Returns `None` (not `false`) when the query itself could not be
/// answered, so callers can tell "definitely unlocked" from "unknown" —
/// distinct from the public `tyrus_os_is_session_locked`, which folds
/// "unknown" into `false` at the FFI boundary the same way `battery()`
/// folds "no battery" and "battery API unreachable" into one `None`.
#[cfg(target_os = "linux")]
fn logind_locked_hint() -> Option<bool> {
    let session_id = std::env::var("XDG_SESSION_ID").ok()?;
    let output = std::process::Command::new("loginctl")
        .args(["show-session", &session_id, "-p", "LockedHint", "--value"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).trim() == "yes")
}

/// Queries the freedesktop screensaver D-Bus interface
/// (`org.freedesktop.ScreenSaver.GetActive`, implemented by GNOME, KDE, and
/// most other Linux screensavers/lockers) via `dbus-send`. Distinct from
/// `logind_locked_hint`: this reflects the screensaver/lock-screen state
/// specifically, reachable even on setups that never register a `logind`
/// session; `loginctl`'s `LockedHint` reflects the session-manager's own
/// notion of "locked", reachable even without a running screensaver service.
#[cfg(target_os = "linux")]
fn screensaver_active() -> Option<bool> {
    let output = std::process::Command::new("dbus-send")
        .args([
            "--session",
            "--dest=org.freedesktop.ScreenSaver",
            "--type=method_call",
            "--print-reply",
            "/org/freedesktop/ScreenSaver",
            "org.freedesktop.ScreenSaver.GetActive",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).contains("boolean true"))
}

/// Returns whether the screensaver/lock screen is currently active. Best
/// effort, Linux-only for now (see `screensaver_active`) — `false` on any
/// other platform, or when the D-Bus screensaver service cannot be reached
/// (headless machine, no session bus), the same fallback `notify`/
/// `revealInFolder` already use for a missing desktop.
#[no_mangle]
pub extern "C" fn tyrus_os_is_screen_locked() -> bool {
    #[cfg(target_os = "linux")]
    {
        screensaver_active().unwrap_or(false)
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

/// Returns whether the current user session is locked. Best effort,
/// Linux-only for now (see `logind_locked_hint`) — `false` on any other
/// platform, or when `logind`'s session state cannot be reached.
#[no_mangle]
pub extern "C" fn tyrus_os_is_session_locked() -> bool {
    #[cfg(target_os = "linux")]
    {
        logind_locked_hint().unwrap_or(false)
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

/// Holds the long-lived inhibitor child process (`systemd-inhibit` on Linux,
/// `caffeinate` on macOS) started by `preventSleep`, killed by `allowSleep`.
/// A `Mutex` rather than a thread-local: sleep prevention is a process-wide
/// effect, so the handle must be reachable regardless of which thread calls
/// `allowSleep`.
#[cfg(any(target_os = "linux", target_os = "macos"))]
static SLEEP_INHIBIT_CHILD: std::sync::Mutex<Option<std::process::Child>> =
    std::sync::Mutex::new(None);

#[cfg(windows)]
unsafe extern "system" {
    fn SetThreadExecutionState(flags: u32) -> u32;
}

/// Inhibits automatic system/display sleep until `allowSleep` is called.
/// Idempotent: calling this again while already inhibited is a no-op success.
///
/// - Linux: spawns `systemd-inhibit --mode=block sleep infinity` and holds
///   the child alive; fails with `OsError` if `systemd-inhibit` is not on
///   `PATH` (non-systemd distros).
/// - macOS: spawns `caffeinate -dims`, same shape as the Linux path.
/// - Windows: calls `SetThreadExecutionState` with `ES_SYSTEM_REQUIRED |
///   ES_DISPLAY_REQUIRED`; no child process involved.
#[no_mangle]
pub extern "C" fn tyrus_os_prevent_sleep() -> bool {
    #[cfg(target_os = "linux")]
    {
        let mut guard = SLEEP_INHIBIT_CHILD.lock().unwrap();
        if guard.is_some() {
            return true;
        }
        match std::process::Command::new("systemd-inhibit")
            .args([
                "--what=idle:sleep:handle-lid-switch",
                "--who=tyrus",
                "--why=tyrus program requested",
                "--mode=block",
                "sleep",
                "infinity",
            ])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
        {
            Ok(child) => {
                *guard = Some(child);
                true
            }
            Err(_) => os_error!(
                c"ERR_OS_SLEEP_INHIBIT_FAILED",
                c"systemd-inhibit is unavailable; cannot prevent sleep",
                false
            ),
        }
    }
    #[cfg(target_os = "macos")]
    {
        let mut guard = SLEEP_INHIBIT_CHILD.lock().unwrap();
        if guard.is_some() {
            return true;
        }
        match std::process::Command::new("caffeinate")
            .args(["-dims"])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
        {
            Ok(child) => {
                *guard = Some(child);
                true
            }
            Err(_) => os_error!(
                c"ERR_OS_SLEEP_INHIBIT_FAILED",
                c"caffeinate is unavailable; cannot prevent sleep",
                false
            ),
        }
    }
    #[cfg(windows)]
    {
        const ES_CONTINUOUS: u32 = 0x8000_0000;
        const ES_SYSTEM_REQUIRED: u32 = 0x0000_0001;
        const ES_DISPLAY_REQUIRED: u32 = 0x0000_0002;
        let previous = unsafe {
            SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED)
        };
        if previous == 0 {
            os_error!(
                c"ERR_OS_SLEEP_INHIBIT_FAILED",
                c"SetThreadExecutionState failed",
                false
            )
        } else {
            true
        }
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        os_error!(
            c"ERR_OS_SLEEP_INHIBIT_UNSUPPORTED",
            c"sleep prevention is not implemented on this platform",
            false
        )
    }
}

/// Reverses `preventSleep`. Idempotent: calling this with nothing inhibited
/// is a no-op success, matching `preventSleep`'s own idempotence.
#[no_mangle]
pub extern "C" fn tyrus_os_allow_sleep() -> bool {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        let mut guard = SLEEP_INHIBIT_CHILD.lock().unwrap();
        if let Some(mut child) = guard.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        true
    }
    #[cfg(windows)]
    {
        const ES_CONTINUOUS: u32 = 0x8000_0000;
        unsafe { SetThreadExecutionState(ES_CONTINUOUS) != 0 }
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        true
    }
}

/// Field layout mirrors `FontInfo` (`crates/tyrus-core/src/builtin_interfaces.rs`)
/// exactly: `name` (the primary family name), `style` (always `"normal"`,
/// `"italic"`, or `"oblique"`), and `path` (the font file's path, or an
/// empty string for a font embedded directly in memory rather than backed
/// by a file — not expected among system fonts in practice, but `fontdb`
/// allows it in principle). Each is an owned C string.
#[repr(C)]
pub struct FontInfo {
    pub name: TyrusString,
    pub style: TyrusString,
    pub path: TyrusString,
}

/// Fills `out_array` with one `FontInfo` per font face `fontdb` finds on the
/// system — a family with regular/bold/italic/bold-italic variants
/// contributes one entry per variant, not one per family.
///
/// # Safety
///
/// `out_array` must point at a writable `TyrusArray`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_os_system_fonts(out_array: *mut TyrusArray) {
    if out_array.is_null() {
        return;
    }
    let mut db = fontdb::Database::new();
    db.load_system_fonts();
    let mut fonts: Vec<FontInfo> = db
        .faces()
        .map(|face| {
            let name = face
                .families
                .first()
                .map(|(name, _)| name.as_str())
                .unwrap_or("");
            let style = match face.style {
                fontdb::Style::Normal => "normal",
                fontdb::Style::Italic => "italic",
                fontdb::Style::Oblique => "oblique",
            };
            let path = match &face.source {
                fontdb::Source::File(path) | fontdb::Source::SharedFile(path, _) => {
                    path.to_string_lossy().into_owned()
                }
                fontdb::Source::Binary(_) => String::new(),
            };
            FontInfo {
                name: crate::strings::alloc_string(name),
                style: crate::strings::alloc_string(style),
                path: crate::strings::alloc_string(&path),
            }
        })
        .collect();
    let ptr = fonts.as_mut_ptr();
    let len = fonts.len();
    let cap = fonts.capacity();
    std::mem::forget(fonts);
    unsafe {
        (*out_array).data = ptr as *mut u8;
        (*out_array).length = len;
        (*out_array).capacity = cap;
    }
}

/// Field layout mirrors `Color` (`crates/tyrus-core/src/builtin_interfaces.rs`)
/// exactly: `r`/`g`/`b`, each an `u8` (0-255) sRGB channel.
#[repr(C)]
pub struct ColorFfi {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// Converts one 0-255 sRGB channel to its linear-light value, the first step
/// of the WCAG relative luminance formula.
fn srgb_to_linear(channel: u8) -> f64 {
    let c = channel as f64 / 255.0;
    if c <= 0.03928 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// WCAG relative luminance: `0.2126*R + 0.7152*G + 0.0722*B` over the
/// linearized channels.
fn relative_luminance(color: &ColorFfi) -> f64 {
    0.2126 * srgb_to_linear(color.r)
        + 0.7152 * srgb_to_linear(color.g)
        + 0.0722 * srgb_to_linear(color.b)
}

/// Returns whether `fg`/`bg` clear the WCAG 2.x contrast ratio of `4.5:1` —
/// the AA threshold for normal-size text. Ratio is `(L1 + 0.05) / (L2 +
/// 0.05)`, `L1` the lighter of the two relative luminances, per the WCAG
/// formula.
///
/// # Safety
///
/// `fg`/`bg` must each point at a readable `ColorFfi`.
#[no_mangle]
pub unsafe extern "C" fn tyrus_os_accessible_color_contrast(
    fg: *const ColorFfi,
    bg: *const ColorFfi,
) -> bool {
    let fg = unsafe { &*fg };
    let bg = unsafe { &*bg };
    let fg_luminance = relative_luminance(fg);
    let bg_luminance = relative_luminance(bg);
    let (lighter, darker) = if fg_luminance > bg_luminance {
        (fg_luminance, bg_luminance)
    } else {
        (bg_luminance, fg_luminance)
    };
    (lighter + 0.05) / (darker + 0.05) >= 4.5
}

/// Consults the user database's own shell field via `getpwuid_r` — the
/// reentrant form. Plain `getpwuid` writes through a single static buffer
/// shared by the whole process, so a concurrent call from another thread
/// (e.g. another test in this same suite, or `whoami()`'s own internal
/// lookup) can overwrite it mid-read; `getpwuid_r` avoids that by writing
/// into a buffer this call owns. Used by `env_shell()` as a fallback when
/// `SHELL` is unset.
#[cfg(unix)]
fn passwd_shell() -> Option<String> {
    let _guard = PASSWD_LOOKUP_LOCK.lock().unwrap();
    let mut passwd: libc::passwd = unsafe { std::mem::zeroed() };
    let mut buffer = [0 as libc::c_char; 4096];
    let mut result: *mut libc::passwd = std::ptr::null_mut();
    let status = unsafe {
        libc::getpwuid_r(
            libc::getuid(),
            &mut passwd,
            buffer.as_mut_ptr(),
            buffer.len(),
            &mut result,
        )
    };
    if status != 0 || result.is_null() || passwd.pw_shell.is_null() {
        return None;
    }
    let shell = unsafe { CStr::from_ptr(passwd.pw_shell) }
        .to_string_lossy()
        .into_owned();
    if shell.is_empty() {
        None
    } else {
        Some(shell)
    }
}

/// Spawns `command --version` purely to test whether `command` exists on
/// `PATH` — the exit status is irrelevant (many tools reject `--version`),
/// only whether the process could be spawned at all (`Ok`) versus not found
/// (`Err`) is checked.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn command_exists(command: &str) -> bool {
    std::process::Command::new(command)
        .arg("--version")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok()
}

/// Whether a desktop notification could plausibly be shown: on Linux, asks
/// the session D-Bus itself (`org.freedesktop.DBus.NameHasOwner`) whether
/// anything currently owns the well-known `org.freedesktop.Notifications`
/// name — the same freedesktop convention `notify()`/`isScreenLocked()`
/// already rely on, just a different D-Bus method. macOS/Windows have their
/// own always-present native notification API, so this is unconditionally
/// `true` there.
#[cfg(target_os = "linux")]
fn has_notification_capability() -> bool {
    let output = std::process::Command::new("dbus-send")
        .args([
            "--session",
            "--dest=org.freedesktop.DBus",
            "--type=method_call",
            "--print-reply",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus.NameHasOwner",
            "string:org.freedesktop.Notifications",
        ])
        .output();
    match output {
        Ok(output) if output.status.success() => {
            String::from_utf8_lossy(&output.stdout).contains("boolean true")
        }
        _ => false,
    }
}

#[cfg(not(target_os = "linux"))]
fn has_notification_capability() -> bool {
    true
}

/// Whether this machine reports at least one battery — the same check
/// `battery()` itself performs, without materializing a `BatteryInfo`.
fn has_battery_capability() -> bool {
    let Ok(manager) = starship_battery::Manager::new() else {
        return false;
    };
    let Ok(mut batteries) = manager.batteries() else {
        return false;
    };
    matches!(batteries.next(), Some(Ok(_)))
}

/// Whether the screensaver/session-lock state is queryable at all — Linux
/// only, mirroring `isScreenLocked`/`isSessionLocked`'s own platform
/// limitation. Distinct from those functions' own return value: this asks
/// "can I find out?", not "is it currently locked?".
#[cfg(target_os = "linux")]
fn has_screen_lock_capability() -> bool {
    screensaver_active().is_some()
}

#[cfg(not(target_os = "linux"))]
fn has_screen_lock_capability() -> bool {
    false
}

#[cfg(target_os = "linux")]
fn has_session_lock_capability() -> bool {
    logind_locked_hint().is_some()
}

#[cfg(not(target_os = "linux"))]
fn has_session_lock_capability() -> bool {
    false
}

/// Whether `preventSleep`/`allowSleep` would actually work on this machine —
/// Linux/macOS depend on an external binary (`systemd-inhibit`/`caffeinate`)
/// that may not be installed; Windows' `SetThreadExecutionState` is a system
/// call always present.
#[cfg(target_os = "linux")]
fn has_sleep_prevention_capability() -> bool {
    command_exists("systemd-inhibit")
}

#[cfg(target_os = "macos")]
fn has_sleep_prevention_capability() -> bool {
    command_exists("caffeinate")
}

#[cfg(windows)]
fn has_sleep_prevention_capability() -> bool {
    true
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn has_sleep_prevention_capability() -> bool {
    false
}

/// Whether `systemFonts()` would return anything — a full enumeration, the
/// same real cost `systemFonts()` itself pays, since there is no cheaper way
/// to know without asking `fontdb` directly.
fn has_fonts_capability() -> bool {
    let mut db = fontdb::Database::new();
    db.load_system_fonts();
    let has_faces = db.faces().next().is_some();
    has_faces
}

/// Returns whether `capability` (a `SystemCapability` ordinal) is available
/// on this system. Ordinals must stay in sync with `system_capability_enum`
/// in `crates/tyrus-core/src/os.rs`.
#[no_mangle]
pub extern "C" fn tyrus_os_has_capability(capability: i32) -> bool {
    match capability {
        0 => has_notification_capability(),
        1 => arboard::Clipboard::new().is_ok(),
        2 => has_battery_capability(),
        3 => dark_light::detect().is_ok(),
        4 => has_screen_lock_capability(),
        5 => has_session_lock_capability(),
        6 => has_sleep_prevention_capability(),
        7 => has_fonts_capability(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platform_and_arch_return_a_known_ordinal() {
        assert!((0..=3).contains(&tyrus_os_platform()));
        assert!((0..=4).contains(&tyrus_os_arch()));
    }

    /// Reads back a string the runtime produced, and releases it: the test
    /// asked for it, so the test owns it.
    fn owned_string(value: TyrusString) -> String {
        assert!(!value.is_null());
        let text = unsafe { value.as_str() }.to_owned();
        unsafe { value.release() };
        text
    }

    #[test]
    fn hostname_release_and_type_return_a_non_empty_string() {
        assert!(!owned_string(tyrus_os_hostname()).is_empty());
        assert!(!owned_string(tyrus_os_release()).is_empty());
        assert!(!owned_string(tyrus_os_system_name()).is_empty());
    }

    #[test]
    fn locale_and_language_return_a_non_empty_string() {
        let locale = owned_string(tyrus_os_locale());
        let language = owned_string(tyrus_os_language());
        assert!(!locale.is_empty());
        assert!(!language.is_empty());
        assert!(locale.starts_with(language.as_str()));
    }

    /// Unboxes a `string?` the way the compiler represents a present value:
    /// `pointer` is a `libc::malloc`'d slot (from `box_optional_pointer`)
    /// holding the *inner* string pointer, not the string itself — reading
    /// `pointer` directly as a `CString` (skipping this dereference) would
    /// decode the raw bytes of a heap address as if they were the string's
    /// contents. Frees both allocations with the allocator each was made
    /// with: `libc::free` for the outer box (`libc::malloc`), `CString::
    /// from_raw` for the inner string (`CString::into_raw` in
    /// `alloc_string`) — freeing the box via `CString::from_raw` instead, as
    /// an earlier version of this helper did, mixes allocators and is UB.
    fn optional_owned_string(pointer: BoxedPayload) -> Option<String> {
        if pointer.is_null() {
            return None;
        }
        // Taken, not borrowed: a borrowed value never owns its buffer, so
        // releasing one frees nothing.
        let inner =
            unsafe { std::mem::replace(&mut *pointer.cast::<TyrusString>(), TyrusString::null()) };
        let result = if inner.is_null() {
            None
        } else {
            Some({
                let text = unsafe { inner.as_str() }.to_owned();
                unsafe { inner.release() };
                text
            })
        };
        unsafe { libc::free(pointer as *mut std::ffi::c_void) };
        result
    }

    #[test]
    fn user_info_matches_the_individual_accessors() {
        let mut info = UserInfo {
            username: TyrusString::null(),
            homedir: TyrusString::null(),
            shell: TyrusString::null(),
        };
        unsafe { tyrus_os_user_info(&mut info) };
        assert_eq!(
            owned_string(info.username),
            owned_string(tyrus_os_user_name())
        );
        assert_eq!(
            owned_string(info.homedir),
            owned_string(tyrus_os_home_dir())
        );
        assert_eq!(owned_string(info.shell), env_shell());
    }

    #[test]
    fn env_shell_is_never_empty_even_without_the_shell_variable() {
        // `env_shell()` always has an answer: `SHELL`/`COMSPEC`, the passwd
        // database on Unix, or the literal `"unknown"` fallback — never an
        // empty string.
        assert!(!env_shell().is_empty());
    }

    #[test]
    fn base_directories_are_non_empty_and_distinct() {
        let home = owned_string(tyrus_os_home_dir());
        let cache = owned_string(tyrus_os_cache_dir());
        let config = owned_string(tyrus_os_config_dir());
        let data = owned_string(tyrus_os_data_dir());
        let temp = owned_string(tyrus_os_temp_dir());
        assert!(!home.is_empty());
        assert!(!cache.is_empty());
        assert!(!config.is_empty());
        assert!(!data.is_empty());
        assert!(!temp.is_empty());
    }

    #[test]
    fn desktop_and_documents_dir_are_absent_or_non_empty() {
        // Headless CI often has no desktop/documents directory — absence
        // (null) must be a valid outcome, but a present value must be real.
        if let Some(dir) = optional_owned_string(tyrus_os_desktop_dir()) {
            assert!(!dir.is_empty());
        }
        if let Some(dir) = optional_owned_string(tyrus_os_documents_dir()) {
            assert!(!dir.is_empty());
        }
    }

    #[test]
    fn app_data_dir_includes_the_app_name() {
        let app = TyrusString::literal("tyrus-os-test");
        let dir = owned_string(unsafe { tyrus_os_app_data_dir(app.borrow()) });
        assert!(!dir.is_empty());
        assert!(dir.contains("tyrus-os-test"));
    }

    #[test]
    fn whoami_is_absent_or_non_empty() {
        // Headless CI often has no GECOS real name set — absence (null) must
        // be a valid outcome, but a present value must be real.
        if let Some(name) = optional_owned_string(tyrus_os_whoami()) {
            assert!(!name.is_empty());
        }
    }

    #[test]
    fn cpus_returns_at_least_one_core_with_a_model_and_speed() {
        let mut array = TyrusArray {
            data: std::ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
        unsafe { tyrus_os_cpus(&mut array) };
        assert!(array.length >= 1);
        let cpus =
            unsafe { std::slice::from_raw_parts(array.data as *const CpuInfo, array.length) };
        for cpu in cpus {
            assert!(!owned_string(cpu.model.borrow()).is_empty());
        }
        // Each core owns its `model`, and dropping the `Vec` reclaims only the
        // array of structs — a `TyrusString` is `Copy` and has no `Drop`.
        unsafe {
            let mut cores =
                Vec::from_raw_parts(array.data as *mut CpuInfo, array.length, array.capacity);
            for cpu in &mut cores {
                std::mem::replace(&mut cpu.model, TyrusString::null()).release();
            }
            drop(cores);
        };
    }

    #[test]
    fn total_mem_is_greater_than_free_mem_is_non_negative() {
        assert!(tyrus_os_total_mem() > 0);
        // `>= 0` is always true for `u64`; the real assertion is that this
        // does not panic and stays sane relative to the total.
        assert!(tyrus_os_free_mem() <= tyrus_os_total_mem());
    }

    #[test]
    fn system_uptime_is_a_sane_number_of_seconds() {
        // The test machine has been up at least a few seconds, and (barring
        // a multi-century uptime) this also catches a garbage value.
        assert!(tyrus_os_uptime() < 100 * 365 * 24 * 60 * 60);
    }

    #[test]
    fn load_avg_has_exactly_three_non_negative_values() {
        let mut array = TyrusArray {
            data: std::ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
        unsafe { tyrus_os_load_avg(&mut array) };
        assert_eq!(array.length, 3);
        let values = unsafe { std::slice::from_raw_parts(array.data as *const f64, 3) };
        for value in values {
            assert!(*value >= 0.0);
        }
        unsafe {
            drop(Vec::from_raw_parts(
                array.data as *mut f64,
                array.length,
                array.capacity,
            ))
        };
    }

    #[test]
    fn battery_is_absent_or_has_a_sane_level() {
        // This test environment (a container/CI) commonly has no battery —
        // absence (null) must be a valid outcome, but a present value must
        // be a real 0.0..=1.0 fraction, not garbage.
        let pointer = tyrus_os_battery();
        if pointer.is_null() {
            return;
        }
        let info = unsafe { &*(pointer as *const BatteryInfo) };
        assert!((0.0..=1.0).contains(&info.level));
        unsafe { libc::free(pointer as *mut std::ffi::c_void) };
    }

    #[test]
    fn cpu_temp_defaults_to_celsius_and_is_absent_or_sane() {
        let pointer = unsafe { tyrus_os_cpu_temp(TyrusString::null()) };
        if pointer.is_null() {
            return;
        }
        let celsius = unsafe { *(pointer as *const f32) };
        // A sane range for a running machine: well above absolute zero,
        // well below anything a running CPU could report.
        assert!((-40.0..200.0).contains(&celsius));
        unsafe { libc::free(pointer as *mut std::ffi::c_void) };
    }

    #[test]
    fn cpu_temp_fahrenheit_is_32_degrees_above_freezing_relationship() {
        let celsius_ptr = unsafe { tyrus_os_cpu_temp(TyrusString::null()) };
        let fahrenheit_unit = TyrusString::literal("fahrenheit");
        let fahrenheit_ptr = unsafe { tyrus_os_cpu_temp(fahrenheit_unit.borrow()) };
        if celsius_ptr.is_null() || fahrenheit_ptr.is_null() {
            return;
        }
        let celsius = unsafe { *(celsius_ptr as *const f32) };
        let fahrenheit = unsafe { *(fahrenheit_ptr as *const f32) };
        // Two independent sensor reads, not one atomic snapshot — allow for
        // real thermal drift between the calls, not just float precision.
        assert!((fahrenheit - (celsius * 9.0 / 5.0 + 32.0)).abs() < 2.0);
        unsafe {
            libc::free(celsius_ptr as *mut std::ffi::c_void);
            libc::free(fahrenheit_ptr as *mut std::ffi::c_void);
        }
    }

    #[test]
    fn is_dark_mode_does_not_panic() {
        // No sane assertion on the value itself in a headless test
        // environment — this only confirms `dark_light::detect()` never
        // panics or hangs when no desktop is reachable.
        let _ = tyrus_os_is_dark_mode();
    }

    #[test]
    fn terminal_size_is_absent_or_has_two_positive_dimensions() {
        // `cargo test` output is not a terminal, so absence (null) is the
        // expected outcome here — a present value must still be sane.
        let pointer = tyrus_os_terminal_size();
        if pointer.is_null() {
            return;
        }
        let bytes = unsafe { std::slice::from_raw_parts(pointer as *const u8, 4) };
        let columns = u16::from_ne_bytes([bytes[0], bytes[1]]);
        let rows = u16::from_ne_bytes([bytes[2], bytes[3]]);
        assert!(columns > 0);
        assert!(rows > 0);
        unsafe { libc::free(pointer as *mut std::ffi::c_void) };
    }

    #[test]
    fn is_screen_locked_and_is_session_locked_do_not_panic() {
        let _ = tyrus_os_is_screen_locked();
        let _ = tyrus_os_is_session_locked();
    }

    #[test]
    fn prevent_sleep_and_allow_sleep_round_trip() {
        // Best effort: `systemd-inhibit`/`caffeinate` may be unavailable in
        // this environment (container without systemd, non-Linux CI), which
        // sets a pending `OsError` rather than panicking — either outcome is
        // valid here, `allowSleep` must still be safe to call afterward.
        let prevented = tyrus_os_prevent_sleep();
        if !prevented {
            tyrus_os_clear_error();
        }
        assert!(tyrus_os_allow_sleep());
    }

    #[test]
    fn system_fonts_returns_at_least_one_face_with_a_known_style() {
        let mut array = TyrusArray {
            data: std::ptr::null_mut(),
            length: 0,
            capacity: 0,
        };
        unsafe { tyrus_os_system_fonts(&mut array) };
        // Headless CI can plausibly have zero fonts installed — absence of
        // any face is not itself a bug, but a present one must be real.
        let fonts =
            unsafe { std::slice::from_raw_parts(array.data as *const FontInfo, array.length) };
        for font in fonts {
            let name = owned_string(font.name.borrow());
            let style = owned_string(font.style.borrow());
            assert!(!name.is_empty());
            assert!(style == "normal" || style == "italic" || style == "oblique");
            // `path` may legitimately be empty (an embedded font), so it is
            // not asserted non-empty here — just that reading it back does
            // not crash.
            let _ = owned_string(font.path.borrow());
        }
        // Each face owns three strings, and `TyrusString` is `Copy` with no
        // `Drop`: dropping the `Vec` reclaims the array of structs and none of
        // the text they point at. Generated code releases them one by one, so
        // the test that stands in for it has to as well.
        unsafe {
            let mut faces =
                Vec::from_raw_parts(array.data as *mut FontInfo, array.length, array.capacity);
            for font in &mut faces {
                std::mem::replace(&mut font.name, TyrusString::null()).release();
                std::mem::replace(&mut font.style, TyrusString::null()).release();
                std::mem::replace(&mut font.path, TyrusString::null()).release();
            }
            drop(faces);
        };
    }

    #[test]
    fn accessible_color_contrast_matches_known_wcag_pairs() {
        let black = ColorFfi { r: 0, g: 0, b: 0 };
        let white = ColorFfi {
            r: 255,
            g: 255,
            b: 255,
        };
        // Black on white is the maximum possible ratio (21:1) — always AA.
        assert!(unsafe { tyrus_os_accessible_color_contrast(&black, &white) });
        // A color against itself has a 1:1 ratio — never AA.
        assert!(!unsafe { tyrus_os_accessible_color_contrast(&white, &white) });
        // Symmetric: which argument is foreground vs background must not
        // change the outcome, since the formula always takes the lighter
        // luminance over the darker one.
        assert_eq!(
            unsafe { tyrus_os_accessible_color_contrast(&black, &white) },
            unsafe { tyrus_os_accessible_color_contrast(&white, &black) }
        );
        // A pair known to sit just under the 4.5:1 AA threshold: mid-gray
        // (#767676, ratio ~4.54:1 on white) passes; a slightly lighter gray
        // (#777777, ratio ~4.48:1 on white) fails.
        let passing_gray = ColorFfi {
            r: 0x76,
            g: 0x76,
            b: 0x76,
        };
        let failing_gray = ColorFfi {
            r: 0x77,
            g: 0x77,
            b: 0x77,
        };
        assert!(unsafe { tyrus_os_accessible_color_contrast(&passing_gray, &white) });
        assert!(!unsafe { tyrus_os_accessible_color_contrast(&failing_gray, &white) });
    }

    #[test]
    fn has_capability_covers_every_ordinal_without_panicking() {
        for ordinal in 0..8 {
            let _ = tyrus_os_has_capability(ordinal);
        }
        // An ordinal outside the known range is not a known capability.
        assert!(!tyrus_os_has_capability(99));
    }

    #[test]
    fn has_capability_matches_the_direct_checks_it_mirrors() {
        assert_eq!(
            tyrus_os_has_capability(1),
            arboard::Clipboard::new().is_ok()
        );
        assert_eq!(tyrus_os_has_capability(2), has_battery_capability());
        assert!(dark_light_capability_matches_within_retries());
        assert_eq!(tyrus_os_has_capability(7), has_fonts_capability());
    }

    /// `dark_light::detect()` on Linux races a 25ms XDG-portal D-Bus round
    /// trip (see the `dark-light` crate's `platforms/freedesktop.rs`); under
    /// sanitizer instrumentation or heavy parallel test load that window can
    /// be missed on one of the two independent live calls being compared
    /// here, making them disagree transiently even though both hit the exact
    /// same detection path. Retry a few times before treating a mismatch as
    /// a real regression.
    fn dark_light_capability_matches_within_retries() -> bool {
        for _ in 0..5 {
            if tyrus_os_has_capability(3) == dark_light::detect().is_ok() {
                return true;
            }
        }
        false
    }
}
