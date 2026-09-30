use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DatabaseBackend {
    Sqlite,
    #[serde(alias = "postgres")]
    Postgresql,
    Mysql,
    Mongodb,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DatabaseConfig {
    pub backend: DatabaseBackend,
    #[serde(default)]
    pub path: String,
    #[serde(default, rename = "connectionEnv", alias = "urlEnv")]
    pub connection_env: Option<String>,
    #[serde(default = "default_schema_path")]
    pub schema: String,
}

impl DatabaseConfig {
    pub fn validate(&self) -> Result<(), String> {
        match self.backend {
            DatabaseBackend::Sqlite => {
                if self.connection_env.is_some() {
                    return Err(
                        "invalid tyrus.json: `database.connectionEnv` is only valid for server databases"
                            .to_string(),
                    );
                }
                validate_project_relative_path(&self.path, true, "database.path")?;
            }
            DatabaseBackend::Postgresql | DatabaseBackend::Mysql | DatabaseBackend::Mongodb => {
                if !self.path.is_empty() {
                    return Err(
                        "invalid tyrus.json: `database.path` is only valid for SQLite".to_string(),
                    );
                }
                let name = self.connection_env.as_deref().ok_or_else(|| {
                    "invalid tyrus.json: server databases require `database.connectionEnv` to name a connection variable".to_string()
                })?;
                if !is_environment_variable_name(name) {
                    return Err("invalid tyrus.json: `database.connectionEnv` must be a valid environment variable name".to_string());
                }
            }
        }
        validate_project_relative_path(&self.schema, false, "database.schema")?;
        Ok(())
    }

    pub fn resolve_database_path(&self, project_root: &Path) -> Result<PathBuf, String> {
        self.validate()?;
        if self.backend != DatabaseBackend::Sqlite {
            return Err("`database.path` is only available for the SQLite backend".to_string());
        }
        if self.path == ":memory:" {
            return Ok(PathBuf::from(":memory:"));
        }
        resolve_confined_path(project_root, Path::new(&self.path), "database.path")
    }

    pub fn runtime_target(&self, project_root: &Path) -> Result<String, String> {
        self.validate()?;
        let target = match self.backend {
            DatabaseBackend::Sqlite => serde_json::json!({
                "backend": "sqlite",
                "path": self.resolve_database_path(project_root)?.to_string_lossy(),
            }),
            DatabaseBackend::Postgresql => serde_json::json!({
                "backend": "postgresql",
                "connectionEnv": self.connection_env.as_deref(),
            }),
            DatabaseBackend::Mysql => serde_json::json!({
                "backend": "mysql",
                "connectionEnv": self.connection_env.as_deref(),
            }),
            DatabaseBackend::Mongodb => serde_json::json!({
                "backend": "mongodb",
                "connectionEnv": self.connection_env.as_deref(),
            }),
        };
        serde_json::to_string(&target)
            .map_err(|_| "could not encode the database runtime target".to_string())
    }

    pub fn resolve_schema_path(&self, project_root: &Path) -> Result<PathBuf, String> {
        self.validate()?;
        resolve_confined_path(project_root, Path::new(&self.schema), "database.schema")
    }
}

fn is_environment_variable_name(value: &str) -> bool {
    let mut chars = value.chars();
    matches!(chars.next(), Some('_' | 'A'..='Z' | 'a'..='z'))
        && chars.all(|character| matches!(character, '_' | 'A'..='Z' | 'a'..='z' | '0'..='9'))
}

pub fn validate_project_relative_path(
    value: &str,
    allow_memory: bool,
    field: &str,
) -> Result<(), String> {
    if allow_memory && value == ":memory:" {
        return Ok(());
    }
    if value.is_empty()
        || value.contains('\\')
        || value.contains('?')
        || value.contains('#')
        || value.contains("://")
        || value.starts_with("//")
        || Path::new(value).is_absolute()
        || Path::new(value).components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(format!(
            "invalid tyrus.json: `{field}` must be a project-relative path without parent traversal or URL credentials"
        ));
    }
    Ok(())
}

fn resolve_confined_path(root: &Path, relative: &Path, field: &str) -> Result<PathBuf, String> {
    let canonical_root = root.canonicalize().map_err(|_| {
        format!("could not resolve `{field}` because the project root is unavailable")
    })?;
    let candidate = canonical_root.join(relative);
    let mut existing = candidate.as_path();
    let mut missing = Vec::new();
    while fs::symlink_metadata(existing).is_err() {
        missing.push(
            existing
                .file_name()
                .ok_or_else(|| format!("invalid `{field}` path"))?
                .to_os_string(),
        );
        existing = existing
            .parent()
            .ok_or_else(|| format!("invalid `{field}` path"))?;
    }
    let mut canonical_candidate = existing
        .canonicalize()
        .map_err(|_| format!("could not resolve `{field}` inside the project"))?;
    for component in missing.into_iter().rev() {
        canonical_candidate.push(component);
    }
    if !canonical_candidate.starts_with(&canonical_root) {
        return Err(format!("`{field}` resolves outside the project root"));
    }
    Ok(canonical_candidate)
}

fn default_schema_path() -> String {
    "tyrus-db-schema.json".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_ROOT: AtomicU64 = AtomicU64::new(0);

    fn temp_root() -> PathBuf {
        let id = NEXT_ROOT.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("tyrus-db-config-{}-{id}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn deserializes_sqlite_configuration_without_credentials() {
        let config: DatabaseConfig =
            serde_json::from_str(r#"{"backend":"sqlite","path":"./data/app.db"}"#).unwrap();
        assert_eq!(config.schema, "tyrus-db-schema.json");
        assert!(config.validate().is_ok());
    }

    #[test]
    fn rejects_credential_fields_without_echoing_secret_values() {
        let raw = r#"{"backend":"sqlite","path":"./app.db","password":"ultra-secret"}"#;
        let error = serde_json::from_str::<DatabaseConfig>(raw)
            .unwrap_err()
            .to_string();
        assert!(error.contains("unknown field `password`"));
        assert!(!error.contains("ultra-secret"));
    }

    #[test]
    fn rejects_absolute_url_and_parent_paths_without_echoing_the_path() {
        for path in [
            "/etc/passwd",
            "../outside.db",
            "sqlite://user:secret@host/db",
        ] {
            let error = DatabaseConfig {
                backend: DatabaseBackend::Sqlite,
                path: path.to_string(),
                connection_env: None,
                schema: "tyrus-db-schema.json".to_string(),
            }
            .validate()
            .unwrap_err();
            assert!(error.contains("database.path"));
            assert!(!error.contains(path));
            assert!(!error.contains("secret"));
        }
    }

    #[test]
    fn resolves_only_paths_confined_to_the_project_even_through_symlinks() {
        let root = temp_root();
        fs::create_dir(root.join("data")).unwrap();
        let config = DatabaseConfig {
            backend: DatabaseBackend::Sqlite,
            path: "data/app.db".to_string(),
            connection_env: None,
            schema: "tyrus-db-schema.json".to_string(),
        };
        assert_eq!(
            config.resolve_database_path(&root).unwrap(),
            root.canonicalize().unwrap().join("data/app.db")
        );
        assert!(config.resolve_schema_path(&root).is_ok());

        let outside = root.with_extension("outside");
        fs::create_dir_all(&outside).unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&outside, root.join("escape")).unwrap();
            let escaping = DatabaseConfig {
                path: "escape/app.db".to_string(),
                ..config
            };
            assert!(escaping.resolve_database_path(&root).is_err());
        }
        let _ = fs::remove_dir_all(root);
        let _ = fs::remove_dir_all(outside);
    }

    #[test]
    fn allows_the_explicit_in_memory_database() {
        let config = DatabaseConfig {
            backend: DatabaseBackend::Sqlite,
            path: ":memory:".to_string(),
            connection_env: None,
            schema: "tyrus-db-schema.json".to_string(),
        };
        assert_eq!(
            config.resolve_database_path(Path::new(".")).unwrap(),
            PathBuf::from(":memory:")
        );
    }
}
