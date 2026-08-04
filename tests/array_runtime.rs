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
    "description": "array element ownership runtime test"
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

fn run_program(name: &str, source: &str) -> String {
    let root = project_root(name);
    fs::write(root.join("src/main.tyr"), source).unwrap();
    let output = build_and_run(&root, name);
    assert!(
        output.status.success(),
        "program failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

/// The reported crash: pushing a freshly computed string in a loop and reading
/// the elements back. `push` used to copy the argument's raw pointer bytes into
/// the array without taking ownership, so the temporary was released as an
/// ordinary statement temporary right after the call and every element became a
/// dangling pointer into recycled heap memory — printing punctuation from
/// whatever the allocator had written into the freed blocks, and segfaulting in
/// `strlen` under the HTTP dispatcher.
#[test]
fn push_of_a_computed_string_in_a_loop_keeps_every_element_readable() {
    let stdout = run_program(
        "array-push-computed-loop",
        r#"const main = (): void => {
    let parts: string[] = [];
    let i: i32 = 0;
    while (i < 5) {
        parts.push("item-" + i.toString());
        i = i + 1;
    }
    console.log(parts.join(","));
};
"#,
    );
    assert_eq!(stdout, "item-0,item-1,item-2,item-3,item-4\n");
}

/// The same ownership transfer, through a method call rather than a
/// concatenation, and read back by index instead of `join` — neither the loop
/// nor `join` was load-bearing for the crash.
#[test]
fn push_of_a_method_result_survives_the_statement_that_pushed_it() {
    let stdout = run_program(
        "array-push-method-result",
        r#"const main = (): void => {
    let parts: string[] = [];
    parts.push("last".toUpperCase());
    console.log(parts[0]);
};
"#,
    );
    assert_eq!(stdout, "LAST\n");
}

/// `unshift` shares `push`'s emission path and shared the same defect.
#[test]
fn unshift_of_a_computed_string_keeps_the_element_readable() {
    let stdout = run_program(
        "array-unshift-computed",
        r#"const main = (): void => {
    let parts: string[] = ["tail"];
    parts.unshift("item-" + 1.toString());
    console.log(parts.join(","));
};
"#,
    );
    assert_eq!(stdout, "item-1,tail\n");
}

/// An array reached through an object field takes a different receiver path in
/// the codegen (`emit_place_ptr`) than a bare identifier, and was equally
/// affected.
#[test]
fn push_of_a_computed_string_into_an_object_field_array() {
    let stdout = run_program(
        "array-push-object-field",
        r#"interface Bucket {
    labels: string[];
}

const main = (): void => {
    let bucket: Bucket = { labels: [] };
    bucket.labels.push("key".toUpperCase());
    console.log(bucket.labels[0]);
};
"#,
    );
    assert_eq!(stdout, "KEY\n");
}

/// Static string literals were never the broken case — they point at `.rodata`
/// and stayed valid — so this guards the fix against regressing them while the
/// array now stores a clone of each pushed element.
#[test]
fn push_of_static_string_literals_still_reads_back() {
    let stdout = run_program(
        "array-push-literals",
        r#"const main = (): void => {
    let parts: string[] = [];
    parts.push("alpha");
    parts.push("beta");
    console.log(parts.join(","));
};
"#,
    );
    assert_eq!(stdout, "alpha,beta\n");
}

/// Pushing a named binding must clone rather than alias it: the array's element
/// and the original binding are independent afterwards, so releasing the
/// binding at scope exit cannot leave the array dangling and cannot double-free.
#[test]
fn push_of_a_named_binding_clones_instead_of_aliasing_it() {
    let stdout = run_program(
        "array-push-named-binding",
        r#"const main = (): void => {
    let parts: string[] = [];
    const label: string = "item-" + 1.toString();
    parts.push(label);
    console.log(parts[0]);
    console.log(label);
};
"#,
    );
    assert_eq!(stdout, "item-1\nitem-1\n");
}
