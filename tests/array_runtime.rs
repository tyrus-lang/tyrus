use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn project_root(name: &str) -> std::path::PathBuf {
    let suffix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("tyrus-{name}-{suffix}"));
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("tyrus.json"),
        format!(
            r#"{{
  "project": {{
    "name": "{name}",
    "version": "0.1.0",
    "authors": [],
    "description": "array method runtime test"
  }},
  "dependencies": {{}}
}}
"#
        ),
    )
    .unwrap();
    root
}

fn build_and_run(root: &std::path::Path, binary_name: &str) -> std::process::Output {
    let build = Command::new(env!("CARGO_BIN_EXE_tyrus"))
        .arg("build")
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "build failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&build.stdout),
        String::from_utf8_lossy(&build.stderr)
    );
    Command::new(root.join("target").join(binary_name))
        .output()
        .unwrap()
}

/// `windows` used to reserve capacity on a freshly `alloca`ed window before
/// filling it, so `tyrus_array_reserve` read whatever the stack happened to
/// hold and called `realloc` on a garbage pointer. The IR verified and the
/// markers were all in place — only running it showed the crash.
#[test]
fn windows_produces_every_window_without_reading_uninitialized_memory() {
    let root = project_root("array-windows");
    fs::write(
        root.join("src/main.tyr"),
        r#"const main = (): void => {
    const readings: i32[] = [2, 4, 6, 8];
    const threes: i32[][] = readings.windows(3);
    const ones: i32[][] = readings.windows(1);
    const whole: i32[][] = readings.windows(4);
    console.log(threes);
    console.log(ones);
    console.log(whole);
    const words: string[] = ["a", "b", "c"];
    const pairs: string[][] = words.windows(2);
    console.log(pairs);
};
"#,
    )
    .unwrap();

    let output = build_and_run(&root, "array-windows");
    assert!(
        output.status.success(),
        "program failed: {:?}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "[[2, 4, 6], [4, 6, 8]]\n[[2], [4], [6], [8]]\n[[2, 4, 6, 8]]\n[[\"a\", \"b\"], [\"b\", \"c\"]]\n"
    );
    let _ = fs::remove_dir_all(root);
}

/// The window slot is reused across iterations rather than `alloca`ed inside
/// the loop, so the stack stays flat however many windows the input produces.
#[test]
fn windows_over_a_long_array_keeps_the_stack_flat() {
    let root = project_root("array-windows-long");
    fs::write(
        root.join("src/main.tyr"),
        r#"const main = (): void => {
    let readings: i32[] = [];
    for (let i = 0; i < 300000; i++) {
        readings.push(i);
    }
    const windowed: i32[][] = readings.windows(2);
    console.log(windowed.length);
    console.log(windowed[299998][1]);
};
"#,
    )
    .unwrap();

    let output = build_and_run(&root, "array-windows-long");
    assert!(
        output.status.success(),
        "program failed: {:?}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "299999\n299999\n"
    );
    let _ = fs::remove_dir_all(root);
}
