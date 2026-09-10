//! End-to-end coverage for `tyrus:process` and its stream descriptors.

#![cfg(unix)]

use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn process_streams_reach_the_generated_native_program() {
    let suffix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let name = format!("process-stream-runtime-{suffix}");
    let root = std::env::temp_dir().join(&name);
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("tyrus.json"),
        format!(
            r#"{{
  "project": {{
    "name": "{name}",
    "version": "0.1.0",
    "authors": [],
    "description": "Process stream integration test"
  }},
  "dependencies": {{}}
}}
"#,
        ),
    )
    .unwrap();
    fs::write(
        root.join("src/main.tyr"),
        r#"import { ChildProcess, ProcessError, exec } from "tyrus:process";
import { ReadableStream, WritableStream } from "tyrus:stream";

async function main(): Promise<void> {
    try {
        const child: ChildProcess = exec("sh", ["-c", "printf stream; exit 3"]);
        const input: WritableStream<u8[]> = child.stdin;
        const output: ReadableStream<u8[]> = child.stdout;
        await input.close();
        const chunk: u8[]? = await output.read();
        console.log("length", chunk?.length ?? 0);
        console.log("assert:", 6);
        const code: i32 = await child.wait();
        console.log("exit", code);
        console.log("assert:", 3);
    } catch (error: ProcessError) {
        console.error(error.code);
    }
}
"#,
    )
    .unwrap();
    let build = Command::new(env!("CARGO_BIN_EXE_tyrus"))
        .arg("build")
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "build failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&build.stdout),
        String::from_utf8_lossy(&build.stderr)
    );
    let output = Command::new(root.join("target").join(&name))
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "run failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "length 6\nassert: 6\nexit 3\nassert: 3\n"
    );
    let _ = fs::remove_dir_all(root);
}
