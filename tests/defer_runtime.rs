//! Native end-to-end coverage for lexical `defer` and `errdefer` finalizers.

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

struct DeferProject {
    root: PathBuf,
    name: String,
}

impl DeferProject {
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
        let name = format!("defer-runtime-{suffix}");
        let root = std::env::temp_dir().join(&name);
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join("tyrus.json"), format!(r#"{{"project":{{"name":"{name}","version":"0.1.0","authors":[],"description":"defer integration test"}},"security":{{"envFile":".env","envSealed":false}},"dependencies":{{}}}}"#)).unwrap();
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

impl Drop for DeferProject {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn assert_program_output(source: &str, expected: &str) {
    let project = DeferProject::new(source);
    let build = project.build();
    assert!(
        build.status.success(),
        "build failed:\n{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let run = project.run();
    assert!(
        run.status.success(),
        "run failed:\n{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&run.stdout), expected);
}

#[test]
fn defer_runs_in_lifo_order_for_normal_nested_scope_exit_and_return() {
    assert_program_output(
        r#"
function value(): i32 {
    defer console.log("outer-a");
    defer { console.log("outer-b"); }
    if (true) {
        defer console.log("inner");
        console.log("body");
    }
    return 7;
}

function main(): void {
    console.log(value());
}
"#,
        "body\ninner\nouter-b\nouter-a\n7\n",
    );
}

#[test]
fn errdefer_precedes_defer_for_explicit_error_and_question_mark_propagation() {
    assert_program_output(
        r#"
function fail(now: boolean): Result<i32, i32> {
    if (now) { return Err(9); }
    return Ok(2);
}

function work(now: boolean): Result<i32, i32> {
    defer console.log("always-a");
    errdefer console.log("error");
    defer { console.log("always-b"); }
    const value = fail(now)?;
    return Ok(value);
}

function main(): void {
    match (work(false)) { value => { console.log(value); } error => { console.log(error); } }
    match (work(true)) { value => { console.log(value); } error => { console.log(error); } }
}
"#,
        "always-b\nalways-a\n2\nerror\nalways-b\nalways-a\n9\n",
    );
}

#[test]
fn defer_runs_for_break_and_continue_that_leave_a_nested_scope() {
    assert_program_output(
        r#"
function main(): void {
    for (let index: i32 = 0; index < 3; index = index + 1) {
        defer console.log(index);
        if (index === 0) { continue; }
        if (index === 1) { break; }
    }
}
"#,
        "0\n1\n",
    );
}
