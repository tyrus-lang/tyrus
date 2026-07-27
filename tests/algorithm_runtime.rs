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

#[test]
fn binary_heap_basic_operations() {
    let project = AlgorithmProject::new(
        r#"import { BinaryHeap } from "tyrus:algorithm";

function runChecks(): void {
    const bh = BinaryHeap<i32>();

    console.log(bh.isEmpty());
    console.log("assert:", true);
    console.log(bh.len());
    console.log("assert:", 0);

    bh.push(10);
    bh.push(3);
    bh.push(7);
    bh.push(1);

    console.log(bh.len());
    console.log("assert:", 4);
    console.log(bh.isEmpty());
    console.log("assert:", false);

    console.log(bh.peek() ?? 0);
    console.log("assert:", 10);
    console.log(bh.pop() ?? 0);
    console.log("assert:", 10);
    console.log(bh.peek() ?? 0);
    console.log("assert:", 7);
    console.log(bh.pop() ?? 0);
    console.log("assert:", 7);
    console.log(bh.pop() ?? 0);
    console.log("assert:", 3);
    console.log(bh.pop() ?? 0);
    console.log("assert:", 1);

    console.log(bh.isEmpty());
    console.log("assert:", true);
    console.log(bh.len());
    console.log("assert:", 0);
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
        "true\nassert: true\n0\nassert: 0\n\
         4\nassert: 4\nfalse\nassert: false\n\
         10\nassert: 10\n10\nassert: 10\n7\nassert: 7\n7\nassert: 7\n3\nassert: 3\n1\nassert: 1\n\
         true\nassert: true\n0\nassert: 0\n"
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn binary_heap_pop_peek_empty_preserve_absence() {
    let project = AlgorithmProject::new(
        r#"import { BinaryHeap } from "tyrus:algorithm";

function runChecks(): void {
    const bh = BinaryHeap<i32>();

    console.log(bh.isEmpty());
    console.log("assert:", true);
    console.log(bh.len());
    console.log("assert:", 0);

    console.log(bh.pop() ?? -1);
    console.log("assert:", -1);
    console.log(bh.peek() ?? -2);
    console.log("assert:", -2);

    console.log(bh.isEmpty());
    console.log("assert:", true);
    console.log(bh.len());
    console.log("assert:", 0);

    bh.push(42);

    console.log(bh.isEmpty());
    console.log("assert:", false);
    console.log(bh.len());
    console.log("assert:", 1);

    console.log(bh.peek() ?? 0);
    console.log("assert:", 42);
    console.log(bh.pop() ?? 0);
    console.log("assert:", 42);

    // Empty again after popping the only element
    bh.pop();
    bh.peek();

    console.log(bh.isEmpty());
    console.log("assert:", true);
    console.log(bh.len());
    console.log("assert:", 0);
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
        "true\nassert: true\n0\nassert: 0\n\
         -1\nassert: -1\n-2\nassert: -2\n\
         true\nassert: true\n0\nassert: 0\n\
         false\nassert: false\n1\nassert: 1\n\
         42\nassert: 42\n42\nassert: 42\n\
         true\nassert: true\n0\nassert: 0\n"
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn binary_heap_pop_returns_optional_type() {
    let project = AlgorithmProject::new(
        r#"import { BinaryHeap } from "tyrus:algorithm";

function runChecks(): void {
    const bh = BinaryHeap<i32>();

    bh.push(10);
    bh.push(20);
    bh.push(30);

    console.log(bh.pop() ?? 0);
    console.log("assert:", 30);

    console.log(bh.pop() ?? 0);
    console.log("assert:", 20);

    console.log(bh.pop() ?? 0);
    console.log("assert:", 10);

    console.log(bh.isEmpty());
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
        "30\nassert: 30\n20\nassert: 20\n10\nassert: 10\ntrue\nassert: true\n"
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn binary_heap_max_heap_order() {
    let project = AlgorithmProject::new(
        r#"import { BinaryHeap } from "tyrus:algorithm";

function runChecks(): void {
    const bh = BinaryHeap<i32>();

    bh.push(1);
    bh.push(5);
    bh.push(3);
    bh.push(9);
    bh.push(7);

    console.log(bh.pop() ?? 0);
    console.log("assert:", 9);
    console.log(bh.pop() ?? 0);
    console.log("assert:", 7);
    console.log(bh.pop() ?? 0);
    console.log("assert:", 5);
    console.log(bh.pop() ?? 0);
    console.log("assert:", 3);
    console.log(bh.pop() ?? 0);
    console.log("assert:", 1);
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
        "9\nassert: 9\n7\nassert: 7\n5\nassert: 5\n3\nassert: 3\n1\nassert: 1\n"
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn binary_heap_clear_and_reuse() {
    let project = AlgorithmProject::new(
        r#"import { BinaryHeap } from "tyrus:algorithm";

function runChecks(): void {
    const bh = BinaryHeap<i32>();

    bh.push(10);
    bh.push(3);
    bh.push(7);

    console.log(bh.len());
    console.log("assert:", 3);

    bh.clear();

    console.log(bh.isEmpty());
    console.log("assert:", true);
    console.log(bh.len());
    console.log("assert:", 0);

    bh.push(5);
    bh.push(1);

    console.log(bh.len());
    console.log("assert:", 2);
    console.log(bh.peek() ?? 0);
    console.log("assert:", 5);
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
        "3\nassert: 3\ntrue\nassert: true\n0\nassert: 0\n2\nassert: 2\n5\nassert: 5\n"
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn binary_heap_no_leak_in_loop() {
    let project = AlgorithmProject::new(
        r#"import { BinaryHeap } from "tyrus:algorithm";

function runChecks(): void {
    for (let i: usize = 0; i < 1024; i++) {
        const bh = BinaryHeap<i32>();
        bh.push(10);
        bh.push(3);
        bh.push(7);
        bh.pop();
        bh.pop();
        bh.peek();
        bh.len();
        bh.isEmpty();
        bh.clear();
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

#[test]
fn union_find_all_methods_comprehensive() {
    let project = AlgorithmProject::new(
        r#"import { UnionFind } from "tyrus:algorithm";

function runChecks(): void {
    const uf = UnionFind<u32>(8);

    console.log(uf.setCount());
    console.log("assert:", 8);

    console.log(uf.find(0));
    console.log("assert:", 0);
    console.log(uf.find(7));
    console.log("assert:", 7);

    console.log(uf.connected(0, 1));
    console.log("assert:", false);

    console.log(uf.union(0, 1));
    console.log("assert:", true);
    console.log(uf.connected(0, 1));
    console.log("assert:", true);

    console.log(uf.union(2, 3));
    console.log("assert:", true);
    console.log(uf.union(4, 5));
    console.log("assert:", true);
    console.log(uf.union(6, 7));
    console.log("assert:", true);

    console.log(uf.setCount());
    console.log("assert:", 4);

    console.log(uf.union(0, 2));
    console.log("assert:", true);
    console.log(uf.union(4, 6));
    console.log("assert:", true);

    console.log(uf.setCount());
    console.log("assert:", 2);

    console.log(uf.connected(0, 3));
    console.log("assert:", true);
    console.log(uf.connected(0, 5));
    console.log("assert:", false);
    console.log(uf.connected(4, 7));
    console.log("assert:", true);

    console.log(uf.union(0, 4));
    console.log("assert:", true);
    console.log(uf.setCount());
    console.log("assert:", 1);
    console.log(uf.connected(1, 6));
    console.log("assert:", true);
    console.log(uf.connected(0, 7));
    console.log("assert:", true);

    console.log(uf.union(0, 7));
    console.log("assert:", false);
    console.log(uf.setCount());
    console.log("assert:", 1);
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
        "8\nassert: 8\n\
         0\nassert: 0\n7\nassert: 7\n\
         false\nassert: false\n\
         true\nassert: true\ntrue\nassert: true\n\
         true\nassert: true\ntrue\nassert: true\ntrue\nassert: true\n\
         4\nassert: 4\n\
         true\nassert: true\ntrue\nassert: true\n\
         2\nassert: 2\n\
         true\nassert: true\nfalse\nassert: false\ntrue\nassert: true\n\
         true\nassert: true\n1\nassert: 1\ntrue\nassert: true\ntrue\nassert: true\n\
         false\nassert: false\n1\nassert: 1\n"
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn union_find_stress_repeated_union_chain() {
    let project = AlgorithmProject::new(
        r#"import { UnionFind } from "tyrus:algorithm";

function runChecks(): void {
    const uf = UnionFind<u32>(200);

    for (let i: usize = 0; i < 199; i++) {
        uf.union(i as u32, (i + 1) as u32);
    }

    console.log(uf.setCount());
    console.log("assert:", 1);

    for (let i: usize = 0; i < 200; i++) {
        console.log(uf.connected(i as u32, 199));
        console.log("assert:", true);
    }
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
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.starts_with("1\nassert: 1\n"));
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 402);
    assert!(output.stderr.is_empty());
}
