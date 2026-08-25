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
    "description": "literal property access runtime test"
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

/// `obj["name"]` is `obj.name`: the key is written in the source, so it names a
/// field and compiles to the same fixed offset the dot form uses.
///
/// The dynamic form stays refused (`obj[key]` is `E0608`) and `Record<string, T>`
/// keeps its run-time lookup, which is why both appear here — the rule has to
/// tell a struct apart from a hash map, and getting that wrong in either
/// direction is silent.
#[test]
fn a_literal_key_reads_and_writes_a_struct_field() {
    let root = project_root("literal-property-access");
    fs::write(
        root.join("src/main.tyr"),
        r#"interface Person {
    name: string;
    age: i32;
}

function main(): void {
    let person: Person = { name: "Ada", age: 36 };
    console.log(person["name"], person["age"]);

    person["age"] = 42;
    person["name"] = "Grace";
    console.log(person.name, person.age);

    const inline: { title: string; year: i32 } = { title: "Book", year: 1999 };
    console.log(inline["title"], inline["year"]);

    const lookup: Record<string, i32> = { a: 1 };
    console.log(lookup["a"] ?? -1);
    console.log(lookup["missing"] ?? -1);
}
"#,
    )
    .unwrap();
    let output = build_and_run(&root, "literal-property-access");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "Ada 36\nGrace 42\nBook 1999\n1\n-1\n"
    );
    fs::remove_dir_all(root).unwrap();
}
