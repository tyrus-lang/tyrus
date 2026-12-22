//! `tyrus lint` as a person runs it: what `--fix` leaves on disk, and the
//! status a script sees.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

fn project(name: &str, source: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tyrus-cli-lint-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(
        dir.join("tyrus.json"),
        r#"{ "project": { "name": "lint", "version": "0.1.0" } }"#,
    )
    .unwrap();
    fs::write(dir.join("src/main.tyr"), source).unwrap();
    dir
}

fn tyrus(dir: &PathBuf, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_tyrus"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

#[test]
fn fix_applies_every_fix_of_a_file() {
    let dir = project(
        "fix",
        "const main = (): void => {\n    let a: i32 = 1;\n    let b: i32 = 2;\n    let c: i32 = 3;\n    print(a + b + c);\n};\n",
    );
    let output = tyrus(&dir, &["lint", "--fix"]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        fs::read_to_string(dir.join("src/main.tyr")).unwrap(),
        "const main = (): void => {\n    const a: i32 = 1;\n    const b: i32 = 2;\n    const c: i32 = 3;\n    print(a + b + c);\n};\n"
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn an_error_fails_the_command_in_both_formats() {
    let dir = project(
        "status",
        "const main = (): void => {\n    const role: string = \"a\";\n    switch (role) {\n        case \"a\": { print(1); break; }\n        case \"a\": { print(2); break; }\n    }\n};\n",
    );
    for args in [&["lint"][..], &["lint", "--format", "json"]] {
        let output = tyrus(&dir, args);
        assert_eq!(output.status.code(), Some(1), "{args:?}: {output:?}");
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn help_and_unknown_options_leave_the_files_alone() {
    let source = "const   main = (): void => { let a: i32 = 1; print(a); };\n";
    let dir = project("help", source);
    for command in ["fmt", "lint", "check"] {
        let help = tyrus(&dir, &[command, "--help"]);
        assert!(help.status.success(), "{help:?}");
        assert!(String::from_utf8_lossy(&help.stderr).contains("Usage:"));
        let unknown = tyrus(&dir, &[command, "--fxi"]);
        assert_eq!(unknown.status.code(), Some(1), "{unknown:?}");
        assert!(
            String::from_utf8_lossy(&unknown.stderr)
                .contains(&format!("unknown option `--fxi` for `tyrus {command}`"))
        );
    }
    assert_eq!(
        fs::read_to_string(dir.join("src/main.tyr")).unwrap(),
        source
    );
    let _ = fs::remove_dir_all(dir);
}
