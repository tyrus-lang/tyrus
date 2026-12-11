use std::fs;
use std::process::Command;

#[test]
fn repeated_glob_results_can_be_released_by_a_native_program() {
    let project = tempfile::Builder::new()
        .prefix("Tyrus Glob Smoke 東京 ")
        .tempdir()
        .unwrap();
    let root = project.path();
    fs::create_dir(root.join("src")).unwrap();
    fs::write(root.join("src/probe.txt"), "probe").unwrap();
    fs::write(
        root.join("tyrus.json"),
        r#"{"project":{"name":"tyrus-glob-smoke","version":"0.1.0"},"dependencies":{}}"#,
    )
    .unwrap();
    fs::write(
        root.join("src/main.tyr"),
        r#"import { FsError, glob } from "tyrus:fs";

function reportGlob(pattern: string): void {
    match (glob(pattern)) {
        Ok(files) => { print(files.length); }
        Err(error) => { printError(error.code); process.exit(91); }
    }
}

function main(): void {
    reportGlob("src/*.txt");
    reportGlob("./src/*.txt");
    reportGlob("src/*.missing");
    reportGlob("src/*.txt");
    printError("glob cleanup completed");
}
"#,
    )
    .unwrap();

    let binary = root
        .join("target/debug")
        .join(format!("tyrus-glob-smoke{}", std::env::consts::EXE_SUFFIX));
    let mut commands = [
        {
            let mut command = Command::new(env!("CARGO_BIN_EXE_tyrus"));
            command.arg("run");
            command
        },
        Command::new(&binary),
    ];
    for command in &mut commands {
        let output = command.current_dir(root).output().unwrap();
        assert!(
            output.status.success(),
            "native glob smoke failed with {}:\nstdout:\n{}\nstderr:\n{}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(String::from_utf8(output.stdout).unwrap(), "1\n1\n0\n1\n");
        assert!(
            String::from_utf8_lossy(&output.stderr)
                .trim_end()
                .ends_with("glob cleanup completed")
        );
    }
}
