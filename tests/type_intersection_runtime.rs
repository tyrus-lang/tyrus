use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

/// Same scheme the other runtime suites use: a name built only from a timestamp
/// collided whenever two tests reached it inside the same tick, and the loser
/// lost its binary to the winner's cleanup.
static PROJECT_SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn project_root(name: &str) -> std::path::PathBuf {
    let suffix = format!(
        "{}-{}-{}",
        std::process::id(),
        PROJECT_SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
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
    "description": "type intersection runtime test"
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

/// An intersection alias is a nominal type by the time codegen sees it, so the
/// three written forms have to reach the same flat layout: named operands, an
/// inline object as the first operand, and a chain longer than two.
#[test]
fn an_intersection_alias_lays_out_every_operand_field() {
    let root = project_root("type-intersection");
    fs::write(
        root.join("src/main.tyr"),
        r#"interface B {
    id: i32;
}

interface C {
    age: i32;
}

type Named = B & C;
type WithInline = { name: string; } & B;
type Chained = { name: string; } & B & C;

function main(): void {
    const named: Named = { id: 1, age: 30 };
    console.log(named.id, named.age);

    const inline: WithInline = { id: 2, name: "Ada" };
    console.log(inline.id, inline.name);

    const chained: Chained = { id: 3, name: "Grace", age: 45 };
    console.log(chained.id, chained.name, chained.age);
}
"#,
    )
    .unwrap();
    let output = build_and_run(&root, "type-intersection");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "1 30\n2 Ada\n3 Grace 45\n"
    );
    fs::remove_dir_all(root).unwrap();
}
