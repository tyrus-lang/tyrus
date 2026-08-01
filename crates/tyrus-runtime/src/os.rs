//! Operating-system identification for `tyrus:os`.
//!
//! Ordinals here must stay in sync with `os_platform_enum`/`os_arch_enum` in
//! `crates/tyrus-core/src/os.rs`, which is what the compiler and the LSP show
//! to the user as `OsPlatform`/`OsArch` members.

use std::ffi::c_char;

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
}
