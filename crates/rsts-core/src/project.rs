use serde::Deserialize;
use std::fs;
use std::path::Path;

#[derive(Deserialize, Debug)]
pub struct ProjectConfig {
    pub project: ProjectInfo,
    pub build: BuildConfig,
}

#[derive(Deserialize, Debug)]
pub struct ProjectInfo {
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub authors: Vec<String>,
    #[serde(default)]
    pub description: String,
}

#[derive(Deserialize, Debug)]
pub struct BuildConfig {
    pub entry: String,
    #[serde(default)]
    pub optimize: bool,
}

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
