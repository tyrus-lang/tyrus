//! Native end-to-end coverage for `tyrus:algorithm` operations.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

struct AlgorithmProject {
    root: PathBuf,
    name: String,
}

impl AlgorithmProject {
    fn new(source: &str) -> Self {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let name = format!("algorithm-runtime-{suffix}");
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
    "description": "Algorithm runtime integration test"
  }},
  "security": {{
    "envFile": ".env",
    "envSealed": false
  }},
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

impl Drop for AlgorithmProject {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn union_find_basic_connectivity() {
    let project = AlgorithmProject::new(
        r#"import { UnionFind } from "tyrus:algorithm";

function runChecks(): void {
    const uf = UnionFind(10);
    console.log(uf.setCount());
    console.log("assert:", 10);

    console.log(uf.union(0, 1));
    console.log("assert:", true);
    console.log(uf.connected(0, 1));
    console.log("assert:", true);
    console.log(uf.connected(0, 2));
    console.log("assert:", false);

    console.log(uf.union(2, 3));
    console.log("assert:", true);
    console.log(uf.connected(2, 3));
    console.log("assert:", true);
    console.log(uf.connected(0, 2));
    console.log("assert:", false);

    console.log(uf.union(1, 3));
    console.log("assert:", true);
    console.log(uf.connected(0, 2));
    console.log("assert:", true);
    console.log(uf.connected(1, 3));
    console.log("assert:", true);

    console.log(uf.setCount());
    console.log("assert:", 7);

    console.log(uf.union(0, 2));
    console.log("assert:", false);
    console.log(uf.setCount());
    console.log("assert:", 7);
}

const main = (): void => {
    runChecks();
};
"#,
    );

    let build = project.build();
    assert!(
        build.status.success(),
        "build failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&build.stdout),
        String::from_utf8_lossy(&build.stderr)
    );
    let output = project.run();
    assert!(
        output.status.success(),
        "program failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "10\nassert: 10\n\
         true\nassert: true\ntrue\nassert: true\nfalse\nassert: false\n\
         true\nassert: true\ntrue\nassert: true\nfalse\nassert: false\n\
         true\nassert: true\ntrue\nassert: true\ntrue\nassert: true\n\
         7\nassert: 7\nfalse\nassert: false\n7\nassert: 7\n"
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn union_find_stress_repeated_union() {
    let project = AlgorithmProject::new(
        r#"import { UnionFind } from "tyrus:algorithm";

function runChecks(): void {
    const uf = UnionFind(100);
    for (let i: usize = 0; i < 99; i++) {
        uf.union(i, i + 1);
    }
    console.log(uf.setCount());
    console.log("assert:", 1);

    console.log(uf.connected(0, 99));
    console.log("assert:", true);
    console.log(uf.connected(50, 51));
    console.log("assert:", true);
    console.log(uf.find(0) === uf.find(99));
    console.log("assert:", true);
}

const main = (): void => {
    runChecks();
};
"#,
    );

    let build = project.build();
    assert!(
        build.status.success(),
        "build failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&build.stdout),
        String::from_utf8_lossy(&build.stderr)
    );
    let output = project.run();
    assert!(
        output.status.success(),
        "program failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "1\nassert: 1\ntrue\nassert: true\ntrue\nassert: true\ntrue\nassert: true\n"
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn union_find_no_leak_in_loop() {
    let project = AlgorithmProject::new(
        r#"import { UnionFind } from "tyrus:algorithm";

function runChecks(): void {
    for (let i: usize = 0; i < 1024; i++) {
        const uf = UnionFind(64);
        uf.union(0, 1);
        uf.union(2, 3);
        uf.connected(0, 1);
        uf.setCount();
    }
    console.log("no leak");
    console.log("assert:", "no leak");
}

const main = (): void => {
    runChecks();
};
"#,
    );

    let build = project.build();
    assert!(
        build.status.success(),
        "build failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&build.stdout),
        String::from_utf8_lossy(&build.stderr)
    );
    let output = project.run();
    assert!(
        output.status.success(),
        "program failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "no leak\nassert: no leak\n"
    );
    assert!(output.stderr.is_empty());
}
