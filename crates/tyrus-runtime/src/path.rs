//! Cross-platform path resolution for `tyrus:fs`.
//!
//! Every path handed to a native filesystem function is normalized before it
//! reaches a syscall: backslashes written by a developer testing on Windows
//! are neutralized on POSIX targets (Windows itself accepts both natively, so
//! nothing needs to change there), and the path is resolved against the
//! current working directory so `./`/`../` behave the same regardless of
//! where the compiled binary is invoked from.
//!
//! This is a *lexical* resolution — the same semantics as Node's
//! `path.resolve` — not `std::fs::canonicalize`: it never touches the
//! filesystem and never requires the path to already exist. Requiring
//! existence would break every call that creates a new file, which is the
//! common case for `writeFileSync`.

use tyrus_string::TyrusString;

fn resolve(raw: &str) -> String {
    let separators_fixed = if cfg!(windows) {
        raw.to_string()
    } else {
        raw.replace('\\', "/")
    };
    let path = std::path::Path::new(&separators_fixed);
    let mut resolved = if path.is_absolute() {
        std::path::PathBuf::new()
    } else {
        std::env::current_dir().unwrap_or_default()
    };
    for component in path.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                resolved.pop();
            }
            std::path::Component::Normal(_)
            | std::path::Component::RootDir
            | std::path::Component::Prefix(_) => resolved.push(component.as_os_str()),
        }
    }
    resolved.to_string_lossy().into_owned()
}

fn path_text(value: &TyrusString) -> Result<String, ()> {
    if value.is_null() {
        return Err(());
    }
    Ok(unsafe { value.as_str() }.to_owned())
}

/// Normalizes and resolves `path` for a native filesystem call. Returns a
/// freshly allocated C string the caller owns, or null on invalid UTF-8 (in
/// practice unreachable: a tyrus `string` is already valid UTF-8 by
/// construction).
///
/// # Safety
///
/// `path` must be a valid `TyrusString` — the absent value, or one whose buffer stays live for the duration of the call. The buffer is not NUL-terminated and must not be read as a C string.
#[no_mangle]
pub unsafe extern "C" fn tyrus_fs_resolve_path(path: TyrusString) -> TyrusString {
    let Ok(text) = path_text(&path) else {
        return TyrusString::null();
    };
    crate::strings::alloc_string(&resolve(&text))
}

#[cfg(test)]
mod tests {
    use super::resolve;
    use std::sync::{Mutex, OnceLock};

    /// `std::env::current_dir` is process-wide state; serialize every test
    /// that depends on it so they cannot observe each other's directory.
    fn cwd_lock() -> &'static Mutex<()> {
        static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        LOCK.get_or_init(|| Mutex::new(()))
    }

    fn with_cwd<T>(dir: &std::path::Path, run: impl FnOnce() -> T) -> T {
        let _guard = cwd_lock().lock().unwrap();
        let original = std::env::current_dir().unwrap();
        std::env::set_current_dir(dir).unwrap();
        let result = run();
        std::env::set_current_dir(original).unwrap();
        result
    }

    #[test]
    fn absolute_path_is_unchanged_besides_separators() {
        assert_eq!(resolve("/usr/local/bin"), "/usr/local/bin");
    }

    #[test]
    fn relative_path_resolves_against_the_current_directory() {
        let tmp = std::env::temp_dir().join("tyrus-path-resolve-relative");
        std::fs::create_dir_all(&tmp).unwrap();
        let resolved = with_cwd(&tmp, || resolve("data/message.txt"));
        assert_eq!(
            resolved,
            tmp.join("data/message.txt").to_string_lossy().into_owned()
        );
    }

    #[test]
    fn current_dir_segments_are_dropped() {
        let tmp = std::env::temp_dir().join("tyrus-path-resolve-curdir");
        std::fs::create_dir_all(&tmp).unwrap();
        let resolved = with_cwd(&tmp, || resolve("./data/./message.txt"));
        assert_eq!(
            resolved,
            tmp.join("data/message.txt").to_string_lossy().into_owned()
        );
    }

    #[test]
    fn parent_dir_segments_walk_up_one_level_each() {
        let tmp = std::env::temp_dir().join("tyrus-path-resolve-parentdir/nested");
        std::fs::create_dir_all(&tmp).unwrap();
        let resolved = with_cwd(&tmp, || resolve("../sibling/message.txt"));
        assert_eq!(
            resolved,
            tmp.parent()
                .unwrap()
                .join("sibling/message.txt")
                .to_string_lossy()
                .into_owned()
        );
    }

    #[test]
    fn parent_dir_beyond_root_does_not_overflow() {
        assert_eq!(resolve("/../../etc/passwd"), "/etc/passwd");
    }

    #[test]
    fn backslashes_become_forward_slashes_off_windows() {
        if cfg!(windows) {
            return;
        }
        assert_eq!(resolve("/usr\\local\\bin"), "/usr/local/bin");
    }
}
