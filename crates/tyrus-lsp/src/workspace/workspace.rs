use super::*;

pub(super) fn nearest_project_root(start: &Path) -> Option<PathBuf> {
    let mut directory = if start.is_dir() {
        Some(start)
    } else {
        start.parent()
    };
    while let Some(current) = directory {
        if current.join("tyrus.json").is_file() {
            return Some(current.to_path_buf());
        }
        directory = current.parent();
    }
    None
}

pub(super) fn collect_tyrus_files(directory: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_symlink() {
            continue;
        }
        let path = entry.path();
        if file_type.is_dir() {
            let ignored = path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| {
                    matches!(
                        name,
                        ".git" | "target" | "node_modules" | "dist" | "build" | ".cache"
                    )
                });
            if !ignored {
                collect_tyrus_files(&path, files);
            }
        } else if path.extension().and_then(|extension| extension.to_str()) == Some("tyr") {
            files.push(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::collect_tyrus_files;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_ROOT: AtomicU64 = AtomicU64::new(0);

    #[test]
    fn workspace_scan_skips_generated_and_dependency_directories() {
        let id = NEXT_ROOT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "tyrus-lsp-workspace-scan-{}-{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        for directory in ["src", "target/generated", "node_modules/pkg", "dist"] {
            fs::create_dir_all(root.join(directory)).unwrap();
            fs::write(root.join(directory).join("module.tyr"), "const value = 1;").unwrap();
        }
        let mut files = Vec::<PathBuf>::new();
        collect_tyrus_files(&root, &mut files);
        assert_eq!(files, vec![root.join("src/module.tyr")]);
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn workspace_scan_does_not_follow_symlinked_directories() {
        use std::os::unix::fs::symlink;

        let id = NEXT_ROOT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "tyrus-lsp-workspace-symlink-{}-{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join("src/module.tyr"), "const value = 1;").unwrap();
        symlink(&root, root.join("src/loop")).unwrap();

        let mut files = Vec::<PathBuf>::new();
        collect_tyrus_files(&root, &mut files);

        assert_eq!(files, vec![root.join("src/module.tyr")]);
        fs::remove_dir_all(root).unwrap();
    }
}

pub(super) fn relative_module_source(current: &Path, target: &Path) -> Option<String> {
    let from = current.parent()?;
    let mut from_components = from.components().collect::<Vec<_>>();
    let mut target_components = target.components().collect::<Vec<_>>();
    while from_components.first() == target_components.first() {
        from_components.remove(0);
        target_components.remove(0);
    }
    let mut relative = PathBuf::new();
    for component in from_components {
        if !matches!(component, Component::CurDir) {
            relative.push("..");
        }
    }
    for component in target_components {
        relative.push(component.as_os_str());
    }
    relative.set_extension("");
    let mut source = relative.to_string_lossy().replace('\\', "/");
    if !source.starts_with('.') {
        source = format!("./{source}");
    }
    Some(source)
}
