//! Types the program leaves to inference, from `check` through to the binary.
//!
//! Each program here passed `tyrus check` and then failed to build, or built
//! and printed a wrong value, before code generation read the types the checker
//! had inferred.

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

struct InferenceProject {
    root: PathBuf,
    name: String,
}

impl InferenceProject {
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
        let name = format!("inferred-types-runtime-{suffix}");
        let root = std::env::temp_dir().join(&name);
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(
            root.join("tyrus.json"),
            format!(
                r#"{{
  "project": {{ "name": "{name}", "version": "0.1.0", "authors": [], "description": "inferred types integration test" }},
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

    fn with_module(self, name: &str, source: &str) -> Self {
        fs::write(self.root.join("src").join(name), source).unwrap();
        self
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

impl Drop for InferenceProject {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn a_local_arrow_returns_the_value_its_body_infers() {
    let project = InferenceProject::new(
        r#"
interface Part {
    name: string;
    count: i32;
}

const main = (): void => {
    const twice = (text: string) => text + text;
    print(twice("ab"));
    const product = (left: i32, right: i32) => left * right;
    print(product(3, 4));
    const half = (value: f64) => {
        return value / 2.0;
    };
    print(half(3.0));
    const name = (part: Part) => part.name;
    print(name({ name: "bolt", count: 1 }));
    const widest = (large: boolean) => {
        if (large) {
            return 5000000000 as i64;
        }
        return 0;
    };
    print(widest(true));
    print(widest(false));
};
"#,
    );
    assert_eq!(
        project.build_and_run(),
        "abab\n12\n1.5\nbolt\n5000000000\n0\n"
    );
}

#[test]
fn array_callbacks_and_spreads_keep_the_element_type() {
    let project = InferenceProject::new(
        r#"
interface Part {
    name: string;
    count: i32;
}

const main = (): void => {
    const parts: Part[] = [{ name: "bolt", count: 3 }, { name: "nut", count: 5 }];
    const names = parts.map((part) => part.name);
    print(names[1]);
    const renamed = parts.map((part): Part => ({ name: part.name + "!", count: part.count + 1 }));
    print(renamed[0].name);
    const copies = [...parts, ...parts];
    print(copies[3].name);
    const greetings: (() => string)[] = [(): string => "hi"];
    const all = [...greetings];
    print(all[0]());
    for (const greet of greetings) {
        print(greet());
    }
};
"#,
    );
    assert_eq!(project.build_and_run(), "nut\nbolt!\nnut\nhi\nhi\n");
}

#[test]
fn a_map_or_set_is_filled_from_any_array() {
    let project = InferenceProject::new(
        r#"
const main = (): void => {
    const numbers: i32[] = [1, 1, 2];
    print(Set(numbers).size);
    print(Set<i32>(numbers).has(2));
    print(Set([...numbers, 7]).size);
    const entries: [string, i32][] = [["a", 1], ["b", 2]];
    const counts = Map(entries);
    print(counts.get("b") ?? 0);
    const typed = Map<string, i32>(entries);
    print(typed.size);
};
"#,
    );
    assert_eq!(project.build_and_run(), "2\ntrue\n3\n2\n2\n");
}

#[test]
fn an_async_function_keeps_a_map_across_an_await() {
    let project = InferenceProject::new(
        r#"
const tick = async (): Promise<i32> => 1;

const build = async (): Promise<Map<string, string>> => {
    const texts: Map<string, string> = Map();
    await tick();
    texts.set("a", "x".repeat(3));
    return texts;
};

const main = async (): Promise<void> => {
    let texts = await build();
    for (const text of texts.values()) {
        await tick();
        print(text);
    }
    texts = Map([["b", "y"]]);
    await tick();
    print(texts.has("a"));
    print(texts.size);
};
"#,
    );
    assert_eq!(project.build_and_run(), "xxx\nfalse\n1\n");
}

#[test]
fn a_type_the_module_never_imported_can_still_be_inferred() {
    let project = InferenceProject::new(
        r#"
import { Kind } from "./shapes";
import { copy, every, kind } from "./middle";

const main = (): void => {
    const again = () => copy();
    const point = again();
    print(every().length);
    const pair = () => {
        const first = copy();
        return [first, copy()];
    };
    print(pair().length);
    const chosen = () => kind();
    print(chosen() === Kind.Round);
};
"#,
    )
    .with_module(
        "shapes.tyr",
        r#"
export interface Point {
    x: i32;
    label: string;
}
export enum Kind { Flat, Round }
export const origin = (): Point => ({ x: 1, label: "o" });
export const pickKind = (): Kind => Kind.Round;
"#,
    )
    .with_module(
        "middle.tyr",
        r#"
import { origin, pickKind } from "./shapes";

export const copy = () => origin();
export const every = () => [origin(), copy(), origin()];
export const kind = () => pickKind();
"#,
    );
    assert_eq!(project.build_and_run(), "3\n2\ntrue\n");
}

#[test]
fn functions_listed_or_destructured_can_be_called() {
    let project = InferenceProject::new(
        r#"
interface Hooks {
    run: (value: i32) => i32;
}

const main = (): void => {
    const prefix = "a".repeat(2);
    for (const step of [() => prefix, () => "b"]) {
        print(step());
    }
    const hooks: Hooks = { run: (value) => value + 1 };
    const { run } = hooks;
    print(run(4));
};
"#,
    );
    assert_eq!(project.build_and_run(), "aa\nb\n5\n");
}

#[test]
fn a_collection_is_used_where_it_is_created() {
    let project = InferenceProject::new(
        r#"
const main = (): void => {
    const listed: i32[] = [1, 2, 2];
    print(Set<i32>(listed).size);
    print(Set(listed).has(2));
    print(Map([["a", 7]]).get("a") ?? 0);
};
"#,
    );
    assert_eq!(project.build_and_run(), "2\ntrue\n7\n");
}

#[test]
fn a_generic_call_passes_on_the_types_the_checker_inferred() {
    let project = InferenceProject::new(
        r#"
interface Failure {
    code: string;
}

function unwrap<T>(result: Result<T, Failure>): T throws Failure {
    match (result) {
        Ok(value) => { return value; }
        Err(error) => { throw error; }
    }
}

function same<T>(value: T): T {
    return value;
}

function pair<T>(value: T): T[] {
    const first = same(value);
    return [first, same(value)];
}

function contents<K, V>(entries: Map<K, V>): V[] {
    return entries.values();
}

function members<T>(items: Set<T>): T[] {
    return items.values();
}

const save = (): Result<void, Failure> => Ok();
const load = (): Result<string, Failure> => Ok("loaded");

const main = (): void => {
    try {
        unwrap(save());
        print(unwrap(load()));
    } catch (error: Failure) {
        print(error.code);
    }
    const failure: Failure = { code: "kept" };
    print(same(failure).code);
    print(same([1, 2])[1]);
    print(pair(2.5)[1]);
    const entries: Map<string, i32> = Map([["a", 5]]);
    print(contents(entries)[0]);
    const names: Set<string> = Set(["z"]);
    print(members(names)[0]);
};
"#,
    );
    assert_eq!(project.build_and_run(), "loaded\nkept\n2\n2.5\n5\nz\n");
}

#[test]
fn a_generic_body_does_not_run_in_the_state_of_its_caller() {
    let project = InferenceProject::new(
        r#"
function largest<T>(value: T, items: T[]): T {
    for (const item of items) {
        if (items.length > 1) {
            return item;
        }
    }
    return value;
}

const load = async (): Promise<i32> => {
    for (const step of [1, 2]) {
        try {
            const found = largest(step, [7, 8]);
            if (found > 6) {
                return found;
            }
        } catch (error) {
            print("caught");
        } finally {
            print(largest("x", ["finally", "y"]));
        }
    }
    return 0;
};

const main = async (): Promise<void> => {
    print(await load());
};
"#,
    );
    assert_eq!(project.build_and_run(), "finally\n7\n");
}
