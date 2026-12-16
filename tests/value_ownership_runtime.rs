//! What a binding, a loop or a `Map` keeps when its source changes.
//!
//! Every program here read memory that had been released before the values were
//! owned. The expected output is what catches a wrong value; the corpus cases
//! `map-values-owned-by-the-map` and `rebound-bindings-own-their-value` catch
//! the release itself, under Valgrind.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

/// Tells this binary's scratch projects apart. A name built only from a
/// timestamp collided whenever two tests reached it inside the same tick, and
/// since `Drop` removes the whole directory, the loser's binary was gone by the
/// time it tried to run: `NotFound` from a build that had just succeeded. The
/// process id and this counter make the name unique by construction, and the
/// timestamp stays to keep a directory left behind by a crashed run, under a
/// process id the system later reused, from being adopted as if it were ours.
static PROJECT_SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

struct OwnershipProject {
    root: PathBuf,
    name: String,
}

impl OwnershipProject {
    fn new(source: &str) -> Self {
        let suffix = format!(
            "{}-{}-{}",
            std::process::id(),
            PROJECT_SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let name = format!("value-ownership-runtime-{suffix}");
        let root = std::env::temp_dir().join(&name);
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(
            root.join("tyrus.json"),
            format!(
                r#"{{
  "project": {{ "name": "{name}", "version": "0.1.0", "authors": [], "description": "value ownership integration test" }},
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
        Command::new(self.root.join("target/debug").join(&self.name))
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

impl Drop for OwnershipProject {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn a_map_owns_the_values_it_stores() {
    let project = OwnershipProject::new(
        r#"
interface Item {
    name: string;
    tags: string[];
}

const build = (): Map<string, Item> => {
    const items: Map<string, Item> = Map<string, Item>();
    const name = "a".repeat(3);
    items.set("first", { name, tags: ["t".repeat(2)] });
    return items;
};

const main = (): void => {
    const items = build();
    const first = items.get("first");
    items.set("first", { name: "b".repeat(3), tags: [] });
    print(first?.name ?? "none");
    print(items.get("first")?.name ?? "none");
    print(items.delete("first"));
    print((first?.tags ?? [])[0]);

    const groups: Map<string, string[]> = Map<string, string[]>();
    print(groups.getOrInsert("all", ["x".repeat(2)])[0]);
    groups.get("all")?.push("ignored");
    print((groups.get("all") ?? []).length);

    const nested: Map<string, Map<string, i32>> = Map<string, Map<string, i32>>();
    nested.set("inner", Map<string, i32>());
    nested.get("inner")?.set("a", 1);
    print(nested.get("inner")?.get("a") ?? 7);
};
"#,
    );
    assert_eq!(project.build_and_run(), "aaa\nbbb\ntrue\ntt\nxx\n1\n7\n");
}

#[test]
fn an_assigned_binding_outlives_the_block_its_value_came_from() {
    let project = OwnershipProject::new(
        r#"
interface Item {
    name: string;
}

const main = (): void => {
    let text: string = "static";
    let list: string[] = [];
    let item: Item = { name: "static" };
    let maybe: string?;
    let either: string | i32 = 0;
    for (let round = 0; round < 2; round++) {
        const innerText = `text-${round}`;
        const innerList: string[] = [`list-${round}`];
        const innerItem: Item = { name: `item-${round}` };
        const innerMaybe = `maybe-${round}`;
        const innerEither = `either-${round}`;
        text = innerText;
        list = innerList;
        item = innerItem;
        maybe = innerMaybe;
        either = innerEither;
    }
    print(text);
    print(list[0]);
    print(item.name);
    print(maybe ?? "none");
    if (either is string) {
        print(either);
    }
};
"#,
    );
    assert_eq!(
        project.build_and_run(),
        "text-1\nlist-1\nitem-1\nmaybe-1\neither-1\n"
    );
}

#[test]
fn a_binding_keeps_the_element_it_read() {
    let project = OwnershipProject::new(
        r#"
interface Item {
    name: string;
}

const item = (round: i32): Item => {
    return { name: `item-${round}` };
};

const main = (): void => {
    let items: Item[] = [item(0), item(1)];
    const first = items[0];
    const [head] = items;
    const found = items.find((candidate) => candidate.name === "item-1");
    items[0] = item(2);
    items.pop();
    print(first.name);
    print(head.name);
    print(found?.name ?? "none");
    print(items[0].name);
    items = [];
    print(items.length);
};
"#,
    );
    assert_eq!(
        project.build_and_run(),
        "item-0\nitem-0\nitem-1\nitem-2\n0\n"
    );
}

#[test]
fn a_loop_may_change_the_array_it_iterates() {
    let project = OwnershipProject::new(
        r#"
const main = (): void => {
    let words: string[] = [`a${1}`, `b${1}`];
    for (const word of words) {
        words.push(`${word}!`);
        print(word);
    }
    print(words.length);
    let names: string[] = [`c${1}`, `d${1}`];
    for (const name of names) {
        names[1] = `e${1}`;
        print(name);
    }
};
"#,
    );
    assert_eq!(project.build_and_run(), "a1\nb1\n4\nc1\ne1\n");
}

#[test]
fn an_interface_may_reach_itself_through_its_fields() {
    let project = OwnershipProject::new(
        r#"
interface Node {
    name: string;
    next?: Node;
    children: Node[];
    byName: Map<string, Node>;
}

const node = (name: string): Node => {
    return { name, children: [], byName: Map<string, Node>() };
};

const main = (): void => {
    const root: Node = { name: "root", next: node("next"), children: [node("child")], byName: Map<string, Node>() };
    root.byName.set("named", node("named"));
    const nodes: Node[] = [root];
    print(nodes[0].next?.name ?? "none");
    print(nodes[0].children[0].name);
    print(nodes[0].byName.get("named")?.name ?? "none");
};
"#,
    );
    assert_eq!(project.build_and_run(), "next\nchild\nnamed\n");
}

#[test]
fn a_long_loop_does_not_grow_the_stack() {
    let project = OwnershipProject::new(
        r#"
const main = (): void => {
    let total: usize = 0;
    for (let turn = 0; turn < 1000000; turn++) {
        let text: string = "a";
        text = "bc";
        const words: string[] = ["x", "y"];
        for (const word of words) {
            total += word.length;
        }
        total += text.length;
    }
    print(total);
};
"#,
    );
    assert_eq!(project.build_and_run(), "4000000\n");
}

#[test]
fn a_union_assigned_in_a_block_is_read_by_its_tag() {
    let project = OwnershipProject::new(
        r#"
const main = (): void => {
    let value: string | i32 = 0;
    const rounds: i32 = 2;
    if (rounds > 1) {
        value = "x".repeat(2);
    }
    if (value is string) {
        print(value);
    } else {
        print("wrong variant");
    }
    let next: string | i32 = 0;
    for (let round = 0; round < rounds; round++) {
        if (next is string) {
            print(next);
        } else {
            print("number");
        }
        next = `round-${round}`;
    }
};
"#,
    );
    assert_eq!(project.build_and_run(), "xx\nnumber\nround-0\n");
}
