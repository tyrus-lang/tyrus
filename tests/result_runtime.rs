//! Native end-to-end coverage for Result success, error, propagation, and match.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

/// Tells this binary's scratch projects apart. A name built only from a
/// timestamp collided whenever two tests reached it inside the same tick, and
/// since `Drop` removes the whole directory, the loser's binary was gone by the
/// time it tried to run: `NotFound` from a build that had just succeeded. The
/// process id and this counter make the name unique by construction, and the
/// timestamp stays to keep a directory left behind by a crashed run, under a
/// process id the system later reused, from being adopted as if it were ours.
static PROJECT_SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

struct ResultProject {
    root: PathBuf,
    name: String,
}

impl ResultProject {
    fn new(source: &str) -> Self {
        let suffix = format!(
            "{}-{}-{}",
            std::process::id(),
            PROJECT_SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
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

#[test]
fn onfail_handles_a_result_error_then_propagates_it_implicitly() {
    let project = ResultProject::new(
        r#"
function load(ok: boolean): Result<i32, string> {
    console.log("load");
    if (ok) { return Ok(41); }
    return Err("failed".toUpperCase());
}

function work(ok: boolean): Result<i32, string> {
    defer console.log("defer");
    errdefer console.log("errdefer");
    const result = load(ok) onfail {
        console.log(result);
    };
    console.log(result);
    return Ok(result + 1);
}

function main(): void {
    match (work(true)) {
        Ok(value) => { console.log(value); }
        Err(error) => { console.log(error); }
    }
    match (work(false)) {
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
    assert_eq!(
        String::from_utf8_lossy(&run.stdout),
        "load\n41\ndefer\n42\nload\nFAILED\nerrdefer\ndefer\nFAILED\n"
    );
}

#[test]
fn onfail_returns_from_a_void_function_after_a_result_error() {
    let project = ResultProject::new(
        r#"
function load(ok: boolean): Result<i32, string> {
    console.log("load");
    if (ok) { return Ok(41); }
    return Err("failed".toUpperCase());
}

function work(ok: boolean): void {
    const value = load(ok) onfail {
        console.log(value);
    };
    console.log("after onfail", value + 1);
}

function main(): void {
    work(true);
    work(false);
    console.log("after work");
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
    assert_eq!(
        String::from_utf8_lossy(&run.stdout),
        "load\nafter onfail 42\nload\nFAILED\nafter work\n"
    );
}

#[test]
fn onfail_handles_a_synchronous_throwing_call_in_a_void_function() {
    let project = ResultProject::new(
        r#"
function load(ok: boolean): i32 throws string {
    console.log("load");
    if (ok) { return 41; }
    throw "failed".toUpperCase();
}

function work(ok: boolean): void {
    const value = load(ok) onfail {
        console.log(value);
    };
    console.log(value + 1);
}

function main(): void {
    work(true);
    work(false);
    console.log("after");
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
    assert_eq!(
        String::from_utf8_lossy(&run.stdout),
        "load\n42\nload\nFAILED\nafter\n"
    );
}

#[test]
fn onfail_rethrows_to_the_enclosing_exception_boundary() {
    let project = ResultProject::new(
        r#"
function load(ok: boolean): i32 throws string {
    if (ok) { return 7; }
    throw "failed".toUpperCase();
}

function work(ok: boolean): i32 throws string {
    const value = load(ok) onfail console.log(value);
    return value;
}

function main(): void {
    try {
        console.log(work(true));
        console.log(work(false));
    } catch (error: string) {
        console.log(error);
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
    assert_eq!(String::from_utf8_lossy(&run.stdout), "7\nFAILED\nFAILED\n");
}
