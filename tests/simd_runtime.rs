use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

static PROJECT_SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

struct SimdProject {
    root: PathBuf,
    name: String,
}

impl SimdProject {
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
        let name = format!("simd-runtime-{suffix}");
        let root = std::env::temp_dir().join(&name);
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(
            root.join("tyrus.json"),
            format!(
                "{{\"project\":{{\"name\":\"{name}\",\"version\":\"0.1.0\",\"authors\":[],\"description\":\"SIMD runtime test\"}},\"dependencies\":{{}}}}"
            ),
        )
        .unwrap();
        fs::write(root.join("src/main.tyr"), source).unwrap();
        Self { root, name }
    }

    fn build_and_run(&self) -> Output {
        let build = Command::new(env!("CARGO_BIN_EXE_tyrus"))
            .arg("build")
            .current_dir(&self.root)
            .output()
            .unwrap();
        assert!(
            build.status.success(),
            "build failed:\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&build.stdout),
            String::from_utf8_lossy(&build.stderr)
        );
        Command::new(self.root.join("target").join(&self.name))
            .output()
            .unwrap()
    }
}

impl Drop for SimdProject {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn integer_add_supports_signed_unsigned_lanes_and_scalar_tails() {
    let project = SimdProject::new(
        r#"
import * as simd from "tyrus:simd";
import { SimdError } from "tyrus:simd";

const main = (): void => {
    const i8Left: i8[] = [1; 17];
    const i8Right: i8[] = [2; 17];
    const i8Result: Result<i8[], SimdError> = simd.add(i8Left, i8Right);
    match (i8Result) { Ok(values) => { print(values[16]); } Err(error) => { print(error.code); } }

    const i16Left: i16[] = [1; 9];
    const i16Right: i16[] = [2; 9];
    const i16Result: Result<i16[], SimdError> = simd.add(i16Left, i16Right);
    match (i16Result) { Ok(values) => { print(values[8]); } Err(error) => { print(error.code); } }

    const i32Left: i32[] = [1; 5];
    const i32Right: i32[] = [2; 5];
    const i32Result: Result<i32[], SimdError> = simd.add(i32Left, i32Right);
    match (i32Result) { Ok(values) => { print(values[4]); } Err(error) => { print(error.code); } }

    const i64Left: i64[] = [1; 3];
    const i64Right: i64[] = [2; 3];
    const i64Result: Result<i64[], SimdError> = simd.add(i64Left, i64Right);
    match (i64Result) { Ok(values) => { print(values[2]); } Err(error) => { print(error.code); } }

    const u8Left: u8[] = [255; 17];
    const u8Right: u8[] = [1; 17];
    const u8Result: Result<u8[], SimdError> = simd.add(u8Left, u8Right);
    match (u8Result) { Ok(values) => { print(values[16]); } Err(error) => { print(error.code); } }

    const u16Left: u16[] = [65535; 9];
    const u16Right: u16[] = [1; 9];
    const u16Result: Result<u16[], SimdError> = simd.add(u16Left, u16Right);
    match (u16Result) { Ok(values) => { print(values[8]); } Err(error) => { print(error.code); } }

    const u32Left: u32[] = [4294967295; 5];
    const u32Right: u32[] = [1; 5];
    const u32Result: Result<u32[], SimdError> = simd.add(u32Left, u32Right);
    match (u32Result) { Ok(values) => { print(values[4]); } Err(error) => { print(error.code); } }

    const u64Left: u64[] = [18446744073709551615; 3];
    const u64Right: u64[] = [1; 3];
    const u64Result: Result<u64[], SimdError> = simd.add(u64Left, u64Right);
    match (u64Result) { Ok(values) => { print(values[2]); } Err(error) => { print(error.code); } }
};
"#,
    );
    let output = project.build_and_run();
    assert!(
        output.status.success(),
        "program failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "3\n3\n3\n3\n0\n0\n0\n0\n"
    );

    let negative = SimdProject::new(
        r#"
import * as simd from "tyrus:simd";
import { SimdError } from "tyrus:simd";

const main = (): void => {
    const left: i8[] = [-100; 16];
    const right: i8[] = [-20; 16];
    const result: Result<i8[], SimdError> = simd.add(left, right);
    match (result) { Ok(values) => { print(values[0]); } Err(error) => { print(error.code); } }
};
"#,
    );
    let output = negative.build_and_run();
    assert!(output.status.success());
    assert_eq!(String::from_utf8(output.stdout).unwrap(), "-120\n");
}

#[test]
fn signed_vector_and_tail_add_preserve_overflow_panic_semantics() {
    for (left, right) in [
        ("[127; 17]", "[1; 17]"),
        ("[-128; 17]", "[-1; 17]"),
        ("[127; 1]", "[1; 1]"),
    ] {
        let source = format!(
            r#"
import * as simd from "tyrus:simd";
import {{ SimdError }} from "tyrus:simd";

const main = (): void => {{
    const left: i8[] = {left};
    const right: i8[] = {right};
    const result: Result<i8[], SimdError> = simd.add(left, right);
    match (result) {{ Ok(values) => {{ print(values[0]); }} Err(error) => {{ print(error.code); }} }}
}};
"#
        );
        let project = SimdProject::new(&source);
        let output = project.build_and_run();
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("integer overflow in `+`"));
    }
}

#[test]
fn hello_tyrus_simd_example_runs_and_prints_expected_integer_values() {
    let example_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../hello-tyrus/src/simd/examples.tyr");
    let mut source = fs::read_to_string(example_path).unwrap();
    source.push_str("\nconst main = (): void => { runSimdArrayAddExamples(); };\n");
    let project = SimdProject::new(&source);
    let output = project.build_and_run();
    assert!(
        output.status.success(),
        "program failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("assert: 11"));
    assert!(stdout.contains("assert: 55"));
    assert!(stdout.contains("assert: 0"));
    assert!(stdout.contains("ERR_SIMD_LENGTH_MISMATCH"));
}
