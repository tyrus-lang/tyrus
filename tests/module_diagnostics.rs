//! What `tyrus check` answers about values that come from a native module.

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

struct Project(PathBuf);

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn report(name: &str, source: &str) -> String {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "tyrus-report-{name}-{}-{stamp}",
        std::process::id()
    ));
    let project = Project(root);
    fs::create_dir_all(project.0.join("src")).unwrap();
    fs::write(
        project.0.join("tyrus.json"),
        format!(r#"{{ "project": {{ "name": "{name}", "version": "0.1.0", "target": "cli" }} }}"#),
    )
    .unwrap();
    fs::write(project.0.join("src/main.tyr"), source).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_tyrus"))
        .arg("check")
        .env("NO_COLOR", "1")
        .current_dir(&project.0)
        .output()
        .unwrap();
    assert!(!output.status.success(), "`{name}` was accepted");
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn assert_reports(name: &str, source: &str, expected: &[&str]) {
    let output = report(name, source);
    for text in expected {
        assert!(output.contains(text), "missing `{text}` in:\n{output}");
    }
    assert_eq!(output.matches("error[").count(), 1, "{output}");
}

#[test]
fn a_lock_captured_by_a_task_suggests_a_module_constant() {
    assert_reports(
        "captured-lock",
        r#"import { Mutex, spawn } from "tyrus:task";

const main = async (): Promise<void> => {
    const total = Mutex<i32>(0);
    const task = spawn(async (): Promise<void> => {
        const guard = await total.lock();
        guard.value += 1;
    });
    await task.join();
    const seen = await total.lock();
    print(seen.value);
};
"#,
        &[
            "error[E0382]: use of moved value: `total`",
            "main.tyr:10:24",
            "declare `total` outside the function",
        ],
    );
}

#[test]
fn request_options_name_the_type_they_need_imported() {
    assert_reports(
        "unimported-options",
        r#"import { fetch, HttpClientResponse, HttpError } from "tyrus:http";

const main = async (): Promise<void> => {
    const response = await fetch.post("http://localhost/", { body: "text" }) onfail {
        return;
    };
    print(response.status());
};
"#,
        &[
            "error[E0412]: cannot find type `FetchOptions` in this scope",
            "main.tyr:4:60",
            "import { FetchOptions } from \"tyrus:http\"",
        ],
    );
}

#[test]
fn a_method_called_on_a_result_says_how_to_take_its_value() {
    assert_reports(
        "method-on-result",
        r#"import { fetch, HttpClientResponse, HttpError } from "tyrus:http";

const main = async (): Promise<void> => {
    const response = await fetch("http://localhost/");
    print(response.status());
};
"#,
        &[
            "error[E0599]: no method named `status` for type",
            "take the value with `match`, `?` or `onfail` before reading `status(...)`",
        ],
    );
}
