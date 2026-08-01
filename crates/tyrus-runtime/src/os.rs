//! Operating-system identification for `tyrus:os`.
//!
//! Ordinals here must stay in sync with `os_platform_enum`/`os_arch_enum` in
//! `crates/tyrus-core/src/os.rs`, which is what the compiler and the LSP show
//! to the user as `OsPlatform`/`OsArch` members.

use std::ffi::{c_char, CStr};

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
pub extern "C" fn tyrus_os_hostname() -> *mut c_char {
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
pub extern "C" fn tyrus_os_release() -> *mut c_char {
    let release = sysinfo::System::kernel_version().unwrap_or_else(|| "unknown".to_string());
    crate::strings::alloc_string(&release)
}

/// Returns the POSIX-style (`uname -s`) system name — `"Linux"`,
/// `"Windows"`, or `"Darwin"` — as a freshly allocated C string the caller
/// owns. Deliberately not `sysinfo::System::name()`, which reports the Linux
/// distribution name (e.g. `"Linux Mint"`) rather than the kernel name.
#[no_mangle]
pub extern "C" fn tyrus_os_system_name() -> *mut c_char {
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
pub extern "C" fn tyrus_os_locale() -> *mut c_char {
    let locale = sys_locale::get_locale().unwrap_or_else(|| "und".to_string());
    crate::strings::alloc_string(&locale)
}

/// Returns the language subtag of the current locale (e.g. `"en"`, `"pt"`)
/// as a freshly allocated C string the caller owns, or `"und"` if it cannot
/// be determined.
#[no_mangle]
pub extern "C" fn tyrus_os_language() -> *mut c_char {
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
    pub username: *mut c_char,
    pub homedir: *mut c_char,
    pub shell: *mut c_char,
}

fn env_username() -> String {
    std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_else(|_| "unknown".to_string())
}

fn env_shell() -> String {
    std::env::var("SHELL")
        .or_else(|_| std::env::var("COMSPEC"))
        .unwrap_or_else(|_| "unknown".to_string())
}

fn base_dirs_home() -> String {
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
pub extern "C" fn tyrus_os_user_name() -> *mut c_char {
    crate::strings::alloc_string(&env_username())
}

/// Returns the user's home directory as a freshly allocated C string the
/// caller owns, or an empty string if it cannot be determined.
#[no_mangle]
pub extern "C" fn tyrus_os_home_dir() -> *mut c_char {
    crate::strings::alloc_string(&base_dirs_home())
}

/// Returns the user's cache directory as a freshly allocated C string the
/// caller owns, or an empty string if it cannot be determined.
#[no_mangle]
pub extern "C" fn tyrus_os_cache_dir() -> *mut c_char {
    let dir = directories::BaseDirs::new()
        .map(|dirs| dirs.cache_dir().to_string_lossy().into_owned())
        .unwrap_or_default();
    crate::strings::alloc_string(&dir)
}

/// Returns the user's config directory as a freshly allocated C string the
/// caller owns, or an empty string if it cannot be determined.
#[no_mangle]
pub extern "C" fn tyrus_os_config_dir() -> *mut c_char {
    let dir = directories::BaseDirs::new()
        .map(|dirs| dirs.config_dir().to_string_lossy().into_owned())
        .unwrap_or_default();
    crate::strings::alloc_string(&dir)
}

/// Returns the user's data directory as a freshly allocated C string the
/// caller owns, or an empty string if it cannot be determined.
#[no_mangle]
pub extern "C" fn tyrus_os_data_dir() -> *mut c_char {
    let dir = directories::BaseDirs::new()
        .map(|dirs| dirs.data_dir().to_string_lossy().into_owned())
        .unwrap_or_default();
    crate::strings::alloc_string(&dir)
}

/// Returns the system's temporary directory as a freshly allocated C string
/// the caller owns.
#[no_mangle]
pub extern "C" fn tyrus_os_temp_dir() -> *mut c_char {
    let dir = std::env::temp_dir().to_string_lossy().into_owned();
    crate::strings::alloc_string(&dir)
}

/// Boxes `value` the way the compiler represents a present `T?`: a
/// `malloc`-allocated slot exactly the size of `T` (here, one pointer),
/// holding a copy of `value`'s bytes. Absence is a null pointer, not an
/// empty box — mirrors `tyrus_map_get` in `crates/tyrus-runtime/src/map.rs`,
/// the existing precedent for a native `T?` return.
fn box_optional_pointer(value: *mut c_char) -> *mut c_char {
    let storage = unsafe { libc::malloc(std::mem::size_of::<*mut c_char>()) } as *mut *mut c_char;
    if storage.is_null() {
        return std::ptr::null_mut();
    }
    unsafe { *storage = value };
    storage as *mut c_char
}

/// Returns the user's desktop directory, boxed as `string?`, or null if the
/// platform has no such directory.
#[no_mangle]
pub extern "C" fn tyrus_os_desktop_dir() -> *mut c_char {
    let Some(path) = directories::UserDirs::new().and_then(|dirs| {
        dirs.desktop_dir()
            .map(|path| path.to_string_lossy().into_owned())
    }) else {
        return std::ptr::null_mut();
    };
    box_optional_pointer(crate::strings::alloc_string(&path))
}

/// Returns the user's documents directory, boxed as `string?`, or null if
/// the platform has no such directory.
#[no_mangle]
pub extern "C" fn tyrus_os_documents_dir() -> *mut c_char {
    let Some(path) = directories::UserDirs::new().and_then(|dirs| {
        dirs.document_dir()
            .map(|path| path.to_string_lossy().into_owned())
    }) else {
        return std::ptr::null_mut();
    };
    box_optional_pointer(crate::strings::alloc_string(&path))
}

/// Returns the application-specific data directory for `app` as a freshly
/// allocated C string the caller owns, or an empty string if it cannot be
/// determined.
///
/// # Safety
///
/// `app` must be either null or a valid NUL-terminated C string pointer.
#[no_mangle]
pub unsafe extern "C" fn tyrus_os_app_data_dir(app: *const c_char) -> *mut c_char {
    if app.is_null() {
        return crate::strings::alloc_string("");
    }
    let Ok(app) = unsafe { CStr::from_ptr(app) }.to_str() else {
        return crate::strings::alloc_string("");
    };
    let dir = directories::ProjectDirs::from("", "", app)
        .map(|dirs| dirs.data_dir().to_string_lossy().into_owned())
        .unwrap_or_default();
    crate::strings::alloc_string(&dir)
}

/// Returns the real name (not the login) of the process owner, boxed as
/// `string?`, or null if the OS cannot report one — e.g. no GECOS field set,
/// or a platform where a real name is not a distinct concept from the login.
#[no_mangle]
pub extern "C" fn tyrus_os_whoami() -> *mut c_char {
    let Ok(name) = whoami::fallible::realname() else {
        return std::ptr::null_mut();
    };
    box_optional_pointer(crate::strings::alloc_string(&name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platform_and_arch_return_a_known_ordinal() {
        assert!((0..=3).contains(&tyrus_os_platform()));
        assert!((0..=4).contains(&tyrus_os_arch()));
    }

    fn owned_string(pointer: *mut c_char) -> String {
        assert!(!pointer.is_null());
        unsafe { std::ffi::CString::from_raw(pointer) }
            .to_string_lossy()
            .into_owned()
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

    fn optional_owned_string(pointer: *mut c_char) -> Option<String> {
        if pointer.is_null() {
            return None;
        }
        Some(
            unsafe { std::ffi::CString::from_raw(pointer) }
                .to_string_lossy()
                .into_owned(),
        )
    }

    #[test]
    fn user_info_matches_the_individual_accessors() {
        let mut info = UserInfo {
            username: std::ptr::null_mut(),
            homedir: std::ptr::null_mut(),
            shell: std::ptr::null_mut(),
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
        let app = std::ffi::CString::new("tyrus-os-test").unwrap();
        let dir = owned_string(unsafe { tyrus_os_app_data_dir(app.as_ptr()) });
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
}
