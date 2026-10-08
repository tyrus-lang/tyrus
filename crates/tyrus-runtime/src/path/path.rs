use tyrus_string::TyrusString;

pub(crate) fn resolve(raw: &str) -> String {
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

#[unsafe(no_mangle)]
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
