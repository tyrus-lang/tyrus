//! Native end-to-end coverage for Result success, error, propagation, and match.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

struct ResultProject {
    root: PathBuf,
    name: String,
}

impl ResultProject {
    fn new(source: &str) -> Self {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let name = format!("result-runtime-{suffix}");
        let root = std::env::temp_dir().join(&name);
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(
            root.join("tyrus.json"),
            format!(
                r#"{{
  "project": {{ "name": "{name}", "version": "0.1.0", "authors": [], "description": "Result integration test" }},
  "security": {{ "envFile": ".env", "envSealed": false }},
  "dependencies": {{}}
}}
"#
            ),
        )
        .unwrap();
        fs::write(root.join(".env"), "").unwrap();
        fs::write(root.join("src/main.tyr"), source).unwrap();
        Self { root, name }
    }

    fn build(&self) -> Output {
        Command::new(env!("CARGO_BIN_EXE_tyrus"))
            .arg("build")
            .current_dir(&self.root)
            .output()
            .unwrap()
    }

    fn run(&self) -> Output {
        Command::new(self.root.join("target").join(&self.name))
            .output()
            .unwrap()
    }
}

impl Drop for ResultProject {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn result_success_error_propagation_and_match_run_natively() {
    let project = ResultProject::new(
        r#"
function load(ok: boolean): Result<i32, i32> {
    if (ok) { return Ok(42); }
    return Err(7);
}

function propagate(ok: boolean): Result<i32, i32> {
    const value = load(ok)?;
    return Ok(value);
}

function main(): void {
    const success = propagate(true);
    match (success) {
        Ok(value) => { console.log(value); }
        Err(error) => { console.log(error); }
    }
    const failure = propagate(false);
    match (failure) {
        Ok(value) => { console.log(value); }
        Err(error) => { console.log(error); }
    }
}
"#,
    );
    let build = project.build();
    assert!(
        build.status.success(),
        "build failed: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    let run = project.run();
    assert!(
        run.status.success(),
        "run failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&run.stdout), "42\n7\n");
}

#[test]
fn question_mark_propagates_a_result_with_an_allocated_error() {
    let project = ResultProject::new(
        r#"
function loadNumber(ok: boolean): Result<i32, string> {
    if (ok) { return Ok(42); }
    return Err("failed");
}

function propagate(ok: boolean): Result<i32, string> {
    return Ok(loadNumber(ok)?);
}

function main(): void {
    match (propagate(true)) {
        Ok(value) => { console.log(value); }
        Err(error) => { console.log(error); }
    }
    match (propagate(false)) {
        Ok(value) => { console.log(value); }
        Err(error) => { console.log(error); }
    }
}
"#,
    );
    let build = project.build();
    assert!(
        build.status.success(),
        "build failed: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    let run = project.run();
    assert!(
        run.status.success(),
        "run failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&run.stdout), "42\nfailed\n");
}
