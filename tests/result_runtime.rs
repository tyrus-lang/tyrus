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

/// `?` used to become a `Try` only before a fixed list of tokens, so any
/// operator after it sent the parser into a ternary and failed with `Expected
/// Colon`. The parser now reads the would-be ternary branch speculatively.
#[test]
fn question_mark_is_followed_by_a_binary_operator() {
    let project = ResultProject::new(
        r#"
function load(ok: boolean): Result<i32, string> {
    if (ok) { return Ok(40); }
    return Err("boom");
}

function plus(ok: boolean): Result<i32, string> { return Ok(load(ok)? + 1); }
function minus(ok: boolean): Result<i32, string> { return Ok(load(ok)? - 1); }
function times(ok: boolean): Result<i32, string> { return Ok(load(ok)? * 2); }
function same(ok: boolean): Result<boolean, string> { return Ok(load(ok)? === 40); }

function main(): void {
    match (plus(true)) { Ok(v) => { console.log(v); } Err(e) => { console.log(e); } }
    match (minus(true)) { Ok(v) => { console.log(v); } Err(e) => { console.log(e); } }
    match (times(true)) { Ok(v) => { console.log(v); } Err(e) => { console.log(e); } }
    match (same(true)) { Ok(v) => { console.log(v); } Err(e) => { console.log(e); } }
    match (plus(false)) { Ok(v) => { console.log(v); } Err(e) => { console.log(e); } }
    const c = true;
    console.log(c ? -1 : 2);
    console.log(c ? false ? 7 : 8 : 9);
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
        "41\n39\n80\ntrue\nboom\n-1\n8\n"
    );
}

/// A `?` inside a ternary arm produced invalid LLVM IR: the `Result` it
/// unwrapped was left pending and released after the merge, where it does not
/// dominate. It is now carried past the merge under an owned bit, so a heap
/// payload is neither leaked nor freed before the arm's value is used.
#[test]
fn question_mark_inside_a_ternary_arm() {
    let project = ResultProject::new(
        r#"
function name(ok: boolean): Result<string, string> {
    if (ok) { return Ok(`user-${40 + 2}`); }
    return Err("boom");
}

function inThen(ok: boolean, pick: boolean): Result<string, string> {
    return Ok(pick ? name(ok)? : "fallback");
}

function inElse(ok: boolean, pick: boolean): Result<string, string> {
    return Ok(pick ? "fallback" : name(ok)?);
}

function stolen(ok: boolean, wanted: boolean): Result<i32, string> {
    const next = number(ok)? + 1;
    return Ok(wanted ? number(ok)? - next : next);
}

function number(ok: boolean): Result<i32, string> {
    if (ok) { return Ok(42); }
    return Err("boom");
}

function showNumber(result: Result<i32, string>): void {
    match (result) { Ok(v) => { console.log(v); } Err(e) => { console.log(e); } }
}

function show(result: Result<string, string>): void {
    match (result) { Ok(v) => { console.log(v); } Err(e) => { console.log(e); } }
}

function main(): void {
    show(inThen(true, true));
    show(inThen(true, false));
    show(inThen(false, true));
    show(inElse(true, false));
    show(inElse(false, true));
    showNumber(stolen(true, true));
    showNumber(stolen(true, false));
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
        "user-42\nfallback\nboom\nuser-42\nfallback\n-1\n43\n"
    );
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
