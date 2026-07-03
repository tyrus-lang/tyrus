use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[derive(Deserialize, Serialize, Debug)]
pub struct ProjectConfig {
    pub project: ProjectInfo,
    pub build: BuildConfig,
    #[serde(default)]
    pub scripts: ScriptsConfig,
    #[serde(default)]
    pub security: Option<SecurityConfig>,
}

#[derive(Deserialize, Serialize, Debug)]
pub struct ProjectInfo {
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub authors: Vec<String>,
    #[serde(default)]
    pub description: String,
    /// The project template `rsts new` scaffolded from (`script`, `cli`, `api`).
    /// Optional and informational for now; reserved for target-aware tooling.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
}

#[derive(Deserialize, Serialize, Debug)]
pub struct BuildConfig {
    pub entry: String,
    #[serde(default)]
    pub optimize: bool,
}

#[derive(Deserialize, Serialize, Debug, Default)]
pub struct SecurityConfig {
    #[serde(rename = "envFile", default)]
    pub env_file: Option<String>,
    #[serde(rename = "envSealed", default)]
    pub env_sealed: bool,
}

pub type ScriptsConfig = HashMap<String, String>;

pub fn load_project(dir: &Path) -> Result<ProjectConfig, String> {
    let config_path = dir.join("rsts.json");

    if !config_path.exists() {
        return Err(format!(
            "error: rsts.json not found in '{}'\nRun `rsts new <name>` to create a project.",
            dir.display()
        ));
    }

    let content = fs::read_to_string(&config_path)
        .map_err(|e| format!("error: could not read rsts.json: {e}"))?;

    serde_json::from_str(&content).map_err(|e| format!("error: invalid rsts.json: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env_sealed_defaults_to_false_when_missing() {
        let config: ProjectConfig = serde_json::from_str(
            r#"{
                "project": { "name": "app", "version": "0.1.0" },
                "build": { "entry": "src/main.rsts" },
                "security": { "envFile": ".env" }
            }"#,
        )
        .unwrap();
        assert!(!config.security.unwrap().env_sealed);
    }
}
