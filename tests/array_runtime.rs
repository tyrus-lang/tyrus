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
    "description": "array method runtime test"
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

/// `windows` used to reserve capacity on a freshly `alloca`ed window before
/// filling it, so `tyrus_array_reserve` read whatever the stack happened to
/// hold and called `realloc` on a garbage pointer. The IR verified and the
/// markers were all in place — only running it showed the crash.
#[test]
fn windows_produces_every_window_without_reading_uninitialized_memory() {
    let root = project_root("array-windows");
    fs::write(
        root.join("src/main.tyr"),
        r#"const main = (): void => {
    const readings: i32[] = [2, 4, 6, 8];
    const threes: i32[][] = readings.windows(3);
    const ones: i32[][] = readings.windows(1);
    const whole: i32[][] = readings.windows(4);
    console.log(threes);
    console.log(ones);
    console.log(whole);
    const words: string[] = ["a", "b", "c"];
    const pairs: string[][] = words.windows(2);
    console.log(pairs);
};
"#,
    )
    .unwrap();

    let output = build_and_run(&root, "array-windows");
    assert!(
        output.status.success(),
        "program failed: {:?}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "[[2, 4, 6], [4, 6, 8]]\n[[2], [4], [6], [8]]\n[[2, 4, 6, 8]]\n[[\"a\", \"b\"], [\"b\", \"c\"]]\n"
    );
    let _ = fs::remove_dir_all(root);
}

/// The window slot is reused across iterations rather than `alloca`ed inside
/// the loop, so the stack stays flat however many windows the input produces.
#[test]
fn windows_over_a_long_array_keeps_the_stack_flat() {
    let root = project_root("array-windows-long");
    fs::write(
        root.join("src/main.tyr"),
        r#"const main = (): void => {
    let readings: i32[] = [];
    for (let i = 0; i < 300000; i++) {
        readings.push(i);
    }
    const windowed: i32[][] = readings.windows(2);
    console.log(windowed.length);
    console.log(windowed[299998][1]);
};
"#,
    )
    .unwrap();

    let output = build_and_run(&root, "array-windows-long");
    assert!(
        output.status.success(),
        "program failed: {:?}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "299999\n299999\n"
    );
    let _ = fs::remove_dir_all(root);
}

/// Every index in the string API counts characters. `.length` used to report
/// bytes (`strlen`), slicing across a multi-byte character panicked in the
/// runtime, a one-argument `slice` dropped the last character, and a negative
/// index was zero-extended into a huge positive one.
#[test]
fn string_indices_count_characters_end_to_end() {
    let root = project_root("string-char-indices");
    fs::write(
        root.join("src/main.tyr"),
        r#"const main = (): void => {
    const accented: string = "héllo";
    const launch: string = "a🚀b";
    console.log(accented.length);
    console.log(launch.length);
    console.log(accented.charAt(1));
    console.log(launch.charAt(1));
    console.log(accented.slice(0, 2));
    console.log(accented.slice(1));
    console.log(accented.slice(-2));
    console.log(accented.substring(1, 3));
    console.log(accented.indexOf("l"));
    console.log(accented.lastIndexOf("l"));
    console.log(accented.padStart(7, "."));
    console.log(launch.padEnd(5, "."));
};
"#,
    )
    .unwrap();

    let output = build_and_run(&root, "string-char-indices");
    assert!(
        output.status.success(),
        "program failed: {:?}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "5\n3\né\n🚀\nhé\néllo\nlo\nél\n2\n3\n..héllo\na🚀b..\n"
    );
    let _ = fs::remove_dir_all(root);
}

/// A byte copy of an array whose elements own memory left the source and the
/// copy sharing one allocation, and both freed it at scope exit: printing the
/// result aborted with `free(): double free detected`.
#[test]
fn copying_methods_give_owning_elements_their_own_allocation() {
    let root = project_root("array-owning-copies");
    fs::write(
        root.join("src/main.tyr"),
        r#"interface Item { name: string; }

const main = (): void => {
    const nested: i32[][] = [[1, 2], [3, 4]];
    console.log(nested.toReversed());
    console.log(nested.slice(0, 1));
    console.log(nested.concat(nested));
    console.log(nested.with(0, [9, 9]));
    console.log(nested.values());
    console.log(nested);

    const items: Item[] = [{ name: "a" }, { name: "b" }];
    const reversed: Item[] = items.toReversed();
    console.log(reversed[0].name);
    console.log(items[0].name);
};
"#,
    )
    .unwrap();

    let output = build_and_run(&root, "array-owning-copies");
    assert!(
        output.status.success(),
        "program failed: {:?}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "[[3, 4], [1, 2]]\n[[1, 2]]\n[[1, 2], [3, 4], [1, 2], [3, 4]]\n[[9, 9], [3, 4]]\n\
         [[1, 2], [3, 4]]\n[[1, 2], [3, 4]]\nb\na\n"
    );
    let _ = fs::remove_dir_all(root);
}

/// `console.log` dispatches on the argument's inferred type. The functional
/// array methods were missing from that table, so their results were typed
/// `Unknown` and printed as nothing at all.
#[test]
fn functional_method_results_print_without_being_bound_first() {
    let root = project_root("array-temporary-print");
    fs::write(
        root.join("src/main.tyr"),
        r#"const main = (): void => {
    const values: i32[] = [1, 2, 3, 4];
    const nested: i32[][] = [[1, 2], [3, 4]];
    console.log(values.windows(3));
    console.log(values.partition(value % 2 === 0));
    console.log(values.scan(0, (sum, value) => sum + value));
    console.log(values.unique());
    console.log(values.cartesianProduct([10, 20]));
    console.log(nested.transpose());
    console.log(values.first() ?? 0);
    console.log(values.last() ?? 0);
    console.log(values.avg() ?? 0.0);
};
"#,
    )
    .unwrap();

    let output = build_and_run(&root, "array-temporary-print");
    assert!(
        output.status.success(),
        "program failed: {:?}\nstderr:\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "[[1, 2, 3], [2, 3, 4]]\n[[2, 4], [1, 3]]\n[0, 1, 3, 6, 10]\n[1, 2, 3, 4]\n\
         [[1, 10], [1, 20], [2, 10], [2, 20], [3, 10], [3, 20], [4, 10], [4, 20]]\n\
         [[1, 3], [2, 4]]\n1\n4\n2.5\n"
    );
    let _ = fs::remove_dir_all(root);
}
