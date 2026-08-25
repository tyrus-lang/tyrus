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
    "description": "struct layout runtime test"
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

/// Every field of a padding-heavy interface, written and read back through
/// every path a field value can take.
///
/// This exists to be the net under any change to how fields are laid out. A
/// layout that reorders fields has to permute at every site that turns a field
/// name into a position — reads, writes, construction, nested structs, arrays
/// of structs, values crossing a function boundary — and a site that is missed
/// does not crash: it reads the wrong field and keeps going. So each field here
/// carries a value that could not be confused with any other, and every one is
/// checked after a round trip.
#[test]
fn every_field_survives_a_round_trip() {
    let root = project_root("struct-layout-round-trip");
    fs::write(
        root.join("src/main.tyr"),
        r#"interface Inner {
    tag: u8;
    weight: f64;
}

interface Padded {
    flag: boolean;
    id: i64;
    small: u8;
    amount: f64;
    ok: boolean;
    count: i32;
    label: string;
    inner: Inner;
}

function widen(value: Padded): i64 {
    return value.id + (value.count as i64) + (value.small as i64);
}

function main(): void {
    let row: Padded = {
        flag: true,
        id: 900000000001,
        small: 251,
        amount: 2.5,
        ok: false,
        count: 77,
        label: "edge",
        inner: { tag: 9, weight: 0.5 },
    };

    // Every field, read straight back.
    console.log(row.flag, row.id, row.small, row.amount);
    console.log(row.ok, row.count, row.label);
    console.log(row.inner.tag, row.inner.weight);

    // Through a call, so the value crosses a function boundary by value.
    console.log(widen(row));

    // Written, then read back.
    row.count = 5;
    row.small = 2;
    row.label = "written";
    row.flag = false;
    console.log(row.count, row.small, row.label, row.flag);
    console.log(row.id, row.amount, row.ok);

    // Inside an array, indexed back out.
    const rows: Padded[] = [row];
    console.log(rows[0].id, rows[0].label, rows[0].inner.tag);

    // Printing a struct renders the fields in the order they were declared,
    // whatever order they are stored in.
    console.log(row.inner);

    // Destructuring binds by name, so it has to find each field wherever it
    // is stored.
    const { id, count, label, flag } = row;
    console.log(id, count, label, flag);

    // A functional operation over structs reads fields inside a callback,
    // which is a different emission path from a plain field access.
    const many: Padded[] = [row, row];
    const ids: i64[] = many.map((item) => item.id);
    const labels: string[] = many.map((item) => item.label);
    console.log(ids[0], labels[1]);

    // A struct field read through a nested access inside a callback.
    const tags: u8[] = many.map((item) => item.inner.tag);
    console.log(tags[0]);
}
"#,
    )
    .unwrap();
    let output = build_and_run(&root, "struct-layout-round-trip");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "true 900000000001 251 2.5\n\
         false 77 edge\n\
         9 0.5\n\
         900000000329\n\
         5 2 written false\n\
         900000000001 2.5 false\n\
         900000000001 written 9\n\
         { tag: 9, weight: 0.5 }\n\
         900000000001 5 written false\n\
         900000000001 written\n\
         9\n"
    );
    fs::remove_dir_all(root).unwrap();
}
