//! Decoding a value back out of JSON, end to end.
//!
//! These run the produced binary. The decode path had only IR-level coverage,
//! which is how a stack overwrite in the narrowed binding went unnoticed: the
//! IR asserted the right runtime calls were emitted, and the program still
//! crashed the moment it ran.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

struct JsonProject {
    root: PathBuf,
    name: String,
}

impl JsonProject {
    fn new(source: &str) -> Self {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let name = format!("json-decode-runtime-{suffix}");
        let root = std::env::temp_dir().join(&name);
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(
            root.join("tyrus.json"),
            format!(
                r#"{{
  "project": {{ "name": "{name}", "version": "0.1.0", "authors": [], "description": "json decode integration test" }},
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

    fn build_and_run(&self) -> String {
        let build = self.build();
        assert!(
            build.status.success(),
            "build failed: {}",
            String::from_utf8_lossy(&build.stderr)
        );
        let run = self.run();
        assert!(
            run.status.success(),
            "run failed: {}",
            String::from_utf8_lossy(&run.stderr)
        );
        String::from_utf8_lossy(&run.stdout).into_owned()
    }
}

impl Drop for JsonProject {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn a_narrowed_result_binds_its_payload_and_not_the_whole_tagged_value() {
    // `const parsed: User = decoded;` inside `if (decoded)` used to store every
    // byte of the `Result` into a slot sized for the payload. That is a stack
    // overwrite: the function returned into whatever it left behind, and the
    // program died with SIGSEGV before printing anything.
    let project = JsonProject::new(
        r#"
interface User {
    name: string;
    count: i32;
}

function main(): void {
    const decoded = User.fromJson("{\"name\":\"Ada\",\"count\":3}");
    if (decoded) {
        const parsed: User = decoded;
        console.log(parsed.name);
        console.log(parsed.count);
    } else {
        console.log("failed");
    }
}
"#,
    );
    assert_eq!(project.build_and_run(), "Ada\n3\n");
}

#[test]
fn a_round_trip_through_json_preserves_every_field() {
    let project = JsonProject::new(
        r#"
interface Snapshot {
    name: string;
    nickname?: string;
    balance: decimal;
}

function main(): void {
    const original: Snapshot = { name: "Ada", balance: 12.50d };
    const decoded = Snapshot.fromJson(original.toJson());
    if (decoded) {
        const parsed: Snapshot = decoded;
        console.log(parsed.name);
        console.log(parsed.balance);
    } else {
        console.log("failed");
    }
}
"#,
    );
    assert_eq!(project.build_and_run(), "Ada\n12.5\n");
}

#[test]
fn a_nested_array_survives_the_round_trip() {
    let project = JsonProject::new(
        r#"
interface Address {
    city: string;
}

interface Directory {
    entries: Address[];
}

function main(): void {
    const original: Directory = { entries: [{ city: "Ada" }, { city: "Grace" }] };
    const decoded = Directory.fromJson(original.toJson());
    if (decoded) {
        const parsed: Directory = decoded;
        console.log(parsed.entries[1].city);
    } else {
        console.log("failed");
    }
}
"#,
    );
    assert_eq!(project.build_and_run(), "Grace\n");
}

#[test]
fn a_decimal_is_written_in_the_same_notation_it_prints_in() {
    // The wire used to carry `125e-1` for a value that printed as `12.5`: legal
    // JSON, read back as the same number, but the same value spelled two ways
    // depending on where you looked at it.
    let project = JsonProject::new(
        r#"
interface Priced {
    balance: decimal;
    big: decimal;
    small: decimal;
    whole: decimal;
}

function main(): void {
    const value: Priced = { balance: 12.50d, big: 1200d, small: 0.005d, whole: 7d };
    console.log(value.toJson());
    const decoded = Priced.fromJson(value.toJson());
    if (decoded) {
        const parsed: Priced = decoded;
        console.log(parsed.balance);
        console.log(parsed.small);
    } else {
        console.log("failed");
    }
}
"#,
    );
    assert_eq!(
        project.build_and_run(),
        "{\"balance\": 12.5,\"big\": 1200,\"small\": 0.005,\"whole\": 7}\n12.5\n0.005\n"
    );
}

#[test]
fn a_decode_failure_takes_the_error_branch_without_crashing() {
    let project = JsonProject::new(
        r#"
interface User {
    name: string;
    count: i32;
}

function main(): void {
    const decoded = User.fromJson("{}");
    if (decoded) {
        console.log("unexpected");
    } else {
        console.log("refused");
    }
}
"#,
    );
    assert_eq!(project.build_and_run(), "refused\n");
}
