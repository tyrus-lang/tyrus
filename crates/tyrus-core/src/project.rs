use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[derive(Deserialize, Serialize, Debug)]
pub struct ProjectConfig {
    pub project: ProjectInfo,
    #[serde(default)]
    pub build: BuildConfig,
    #[serde(default)]
    pub scripts: ScriptsConfig,
    #[serde(default)]
    pub security: Option<SecurityConfig>,
    #[serde(default)]
    pub runtime: RuntimeConfig,
}

#[derive(Deserialize, Serialize, Debug)]
pub struct ProjectInfo {
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub authors: Vec<String>,
    #[serde(default)]
    pub description: String,
    /// The project template `tyrus new` scaffolded from (`script`, `cli`, `api`).
    /// Optional and informational for now; reserved for target-aware tooling.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
}

#[derive(Deserialize, Serialize, Debug, Default)]
#[serde(deny_unknown_fields)]
pub struct BuildConfig {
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

/// Asynchronous runtime settings baked into the compiled program.
///
/// `workerThreads` is the only knob for now. It is deliberately a plain count
/// and not a scheduler description: the executor's internals are not a public
/// contract, so a project can say how much of the machine it may use without
/// depending on how the work is distributed.
#[derive(Deserialize, Serialize, Debug, Default)]
#[serde(deny_unknown_fields)]
pub struct RuntimeConfig {
    #[serde(rename = "workerThreads", default)]
    pub worker_threads: Option<u32>,
}

pub type ScriptsConfig = HashMap<String, String>;

pub fn load_project(dir: &Path) -> Result<ProjectConfig, String> {
    let config_path = dir.join("tyrus.json");

    if !config_path.exists() {
        return Err(format!(
            "error: tyrus.json not found in '{}'\nRun `tyrus new <name>` to create a project.",
            dir.display()
        ));
    }

    let content = fs::read_to_string(&config_path)
        .map_err(|e| format!("error: could not read tyrus.json: {e}"))?;

    serde_json::from_str(&content).map_err(|e| format!("error: invalid tyrus.json: {e}"))
}

pub fn default_project_config_json(project_name: &str) -> String {
    project_config_json(project_name, None)
}

pub fn project_config_json(project_name: &str, target: Option<&str>) -> String {
    let target = target
        .map(|target| format!(",\n    \"target\": {}", json_string(target)))
        .unwrap_or_default();
    format!(
        concat!(
            "{{\n",
            "  \"project\": {{\n",
            "    \"name\": {},\n",
            "    \"version\": \"0.1.0\",\n",
            "    \"authors\": [],\n",
            "    \"description\": \"\"{}\n",
            "  }},\n",
            "  \"scripts\": {{\n",
            "    \"fmt\": \"tyrus fmt\",\n",
            "    \"lint\": \"tyrus lint\"\n",
            "  }},\n",
            "  \"security\": {{\n",
            "    \"envFile\": \".env\",\n",
            "    \"envSealed\": false\n",
            "  }},\n",
            "  \"dependencies\": {{}}\n",
            "}}\n"
        ),
        json_string(project_name),
        target,
    )
}

pub fn merge_project_config_json(existing: &str, project_name: &str) -> Result<String, String> {
    let mut value: serde_json::Value =
        serde_json::from_str(existing).map_err(|error| format!("invalid tyrus.json: {error}"))?;
    let defaults: serde_json::Value =
        serde_json::from_str(&default_project_config_json(project_name)).unwrap();
    merge_missing_json(&mut value, &defaults);
    Ok(render_project_config_json(&value))
}

fn merge_missing_json(target: &mut serde_json::Value, defaults: &serde_json::Value) {
    let (Some(target), Some(defaults)) = (target.as_object_mut(), defaults.as_object()) else {
        return;
    };
    for (key, default_value) in defaults {
        match target.get_mut(key) {
            Some(existing_value) if existing_value.is_object() && default_value.is_object() => {
                merge_missing_json(existing_value, default_value);
            }
            Some(_) => {}
            None => {
                target.insert(key.clone(), default_value.clone());
            }
        }
    }
}

fn render_project_config_json(value: &serde_json::Value) -> String {
    let project = value.get("project").and_then(|value| value.as_object());
    let scripts = value.get("scripts").and_then(|value| value.as_object());
    let security = value.get("security").and_then(|value| value.as_object());

    let project_name = project
        .and_then(|project| project.get("name"))
        .and_then(|value| value.as_str())
        .unwrap_or("tyrus-app");
    let version = project
        .and_then(|project| project.get("version"))
        .and_then(|value| value.as_str())
        .unwrap_or("0.1.0");
    let authors = project
        .and_then(|project| project.get("authors"))
        .cloned()
        .unwrap_or_else(|| serde_json::json!([]));
    let description = project
        .and_then(|project| project.get("description"))
        .and_then(|value| value.as_str())
        .unwrap_or("");
    let target = project
        .and_then(|project| project.get("target"))
        .and_then(|value| value.as_str());
    let fmt = scripts
        .and_then(|scripts| scripts.get("fmt"))
        .and_then(|value| value.as_str())
        .unwrap_or("tyrus fmt");
    let lint = scripts
        .and_then(|scripts| scripts.get("lint"))
        .and_then(|value| value.as_str())
        .unwrap_or("tyrus lint");
    let env_file = security
        .and_then(|security| security.get("envFile"))
        .and_then(|value| value.as_str())
        .unwrap_or(".env");
    let env_sealed = security
        .and_then(|security| security.get("envSealed"))
        .and_then(|value| value.as_bool())
        .unwrap_or(false);
    let dependencies = value
        .get("dependencies")
        .cloned()
        .unwrap_or_else(|| serde_json::json!({}));

    let mut rendered = String::new();
    rendered.push_str("{\n");
    rendered.push_str("  \"project\": {\n");
    rendered.push_str(&format!("    \"name\": {},\n", json_string(project_name)));
    rendered.push_str(&format!("    \"version\": {},\n", json_string(version)));
    rendered.push_str(&format!("    \"authors\": {},\n", compact_json(&authors)));
    rendered.push_str(&format!(
        "    \"description\": {}",
        json_string(description)
    ));
    if let Some(target) = target {
        rendered.push_str(&format!(",\n    \"target\": {}", json_string(target)));
    }
    rendered.push_str("\n  },\n");
    rendered.push_str("  \"scripts\": {\n");
    rendered.push_str(&format!("    \"fmt\": {},\n", json_string(fmt)));
    rendered.push_str(&format!("    \"lint\": {}\n", json_string(lint)));
    rendered.push_str("  },\n");
    rendered.push_str("  \"security\": {\n");
    rendered.push_str(&format!("    \"envFile\": {},\n", json_string(env_file)));
    rendered.push_str(&format!("    \"envSealed\": {env_sealed}\n"));
    rendered.push_str("  },\n");
    let extras = value
        .as_object()
        .map(|object| {
            object
                .iter()
                .filter(|(key, _)| {
                    !matches!(
                        key.as_str(),
                        "project" | "scripts" | "security" | "dependencies"
                    )
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    rendered.push_str(&format!(
        "  \"dependencies\": {}",
        compact_json(&dependencies)
    ));
    if extras.is_empty() {
        rendered.push('\n');
    } else {
        rendered.push_str(",\n");
        for (index, (key, value)) in extras.iter().enumerate() {
            rendered.push_str(&format!(
                "  {}: {}",
                json_string(key),
                indented_json(value, 2)
            ));
            if index + 1 < extras.len() {
                rendered.push(',');
            }
            rendered.push('\n');
        }
    }
    rendered.push_str("}\n");
    rendered
}

fn json_string(value: &str) -> String {
    serde_json::to_string(value).unwrap()
}

fn compact_json(value: &serde_json::Value) -> String {
    serde_json::to_string(value).unwrap()
}

fn indented_json(value: &serde_json::Value, spaces: usize) -> String {
    let json = serde_json::to_string_pretty(value).unwrap();
    let indent = " ".repeat(spaces);
    json.replace('\n', &format!("\n{indent}"))
}

/// Whether `file` is the entry module of the project it belongs to.
///
/// The entry-point rule (`main` must exist with a supported signature) applies
/// only there. The linter and the Language Server analyse one file at a time
/// and need this to report the rule the command reports, so the editor does
/// not stay silent about a `main` that will fail the build.
pub fn is_entry_module(file: &Path) -> bool {
    let mut directory = file.parent();
    while let Some(current) = directory {
        if current.join("tyrus.json").is_file() {
            return file == current.join("src").join("main.tyr");
        }
        directory = current.parent();
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env_sealed_defaults_to_false_when_missing() {
        let config: ProjectConfig = serde_json::from_str(
            r#"{
                "project": { "name": "app", "version": "0.1.0" },
                "security": { "envFile": ".env" }
            }"#,
        )
        .unwrap();
        assert!(!config.security.unwrap().env_sealed);
    }

    #[test]
    fn rejects_the_removed_build_entry_property() {
        let error = serde_json::from_str::<ProjectConfig>(
            r#"{
                "project": { "name": "app", "version": "0.1.0" },
                "build": { "entry": "main.tyr" }
            }"#,
        )
        .expect_err("build.entry must no longer be accepted");
        assert!(error.to_string().contains("unknown field `entry`"));
    }

    #[test]
    fn ignores_the_removed_project_manifest_name() {
        let root = std::env::temp_dir().join(format!(
            "tyrus-removed-manifest-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let removed_name = format!("{}.json", ["rs", "ts"].concat());
        fs::write(
            root.join(removed_name),
            default_project_config_json("removed-manifest"),
        )
        .unwrap();

        let error = load_project(&root).expect_err("the removed manifest must be ignored");
        assert!(error.contains("tyrus.json not found"), "got: {error}");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn project_init_adds_missing_defaults_without_overwriting_existing_values() {
        let merged = merge_project_config_json(
            r#"{
                "project": { "name": "app", "version": "1.2.3" },
                "security": { "envSealed": true }
            }"#,
            "fallback",
        )
        .unwrap();
        let value: serde_json::Value = serde_json::from_str(&merged).unwrap();

        assert_eq!(value["project"]["name"], "app");
        assert_eq!(value["project"]["version"], "1.2.3");
        assert_eq!(value["project"]["authors"], serde_json::json!([]));
        assert_eq!(value["scripts"]["lint"], "tyrus lint");
        assert_eq!(value["security"]["envFile"], ".env");
        assert_eq!(value["security"]["envSealed"], true);
        assert_eq!(value["dependencies"], serde_json::json!({}));
    }

    #[test]
    fn project_config_json_uses_boilerplate_order_without_build() {
        let config = project_config_json("app", Some("cli"));
        let project = config.find("\"project\"").unwrap();
        let scripts = config.find("\"scripts\"").unwrap();
        let security = config.find("\"security\"").unwrap();
        let dependencies = config.find("\"dependencies\"").unwrap();

        assert!(project < scripts);
        assert!(scripts < security);
        assert!(security < dependencies);
        assert!(!config.contains("\"build\""));
        assert!(config.contains("\"lint\": \"tyrus lint\""));
        assert!(config.contains("\"target\": \"cli\""));
    }
}
