//! Workspace file discovery and relative module paths.

use super::*;

/// The nearest ancestor directory of `start` that holds an `tyrus.json` — the
/// real project boundary. Anchoring project-wide scans here (instead of the
/// editor's open folder) keeps them inside one project in a monorepo.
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
        let path = entry.path();
        if path.is_dir() {
            let ignored = path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| matches!(name, ".git" | "target" | "node_modules"));
            if !ignored {
                collect_tyrus_files(&path, files);
            }
        } else if path.extension().and_then(|extension| extension.to_str()) == Some("tyr") {
            files.push(path);
        }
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
