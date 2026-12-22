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

#[test]
fn a_closure_stays_where_it_was_read_from() {
    let project = OwnershipProject::new(
        r#"interface Button {
    press: () => string;
}

interface Form {
    submit: [() => string, i32];
}

const shout = (text: string): (() => string) => {
    const held: string = text.toUpperCase();
    return (): string => held;
};

const main = (): void => {
    const button: Button = { press: shout("press") };
    const press = button.press;
    print(press());
    print(button.press());

    const pair: [() => string, i32] = [press, 1];
    if (pair[1] === 1) {
        const copy = pair;
        print(copy[0]());
    }
    print(pair[0]());

    const form: Form = { submit: pair };
    const submit = form.submit;
    print(submit[0]());
    print(form.submit[0]());
    print(press());
};
"#,
    );
    assert_eq!(project.build_and_run(), "PRESS\n".repeat(7));
}

#[test]
fn a_function_with_an_optional_parameter_is_called_with_or_without_it() {
    let project = OwnershipProject::new(
        r#"interface Counter {
    show: (count: i32, unit?: string) => string;
}

const counter: Counter = {
    show: (count: i32, unit?: string): string => count.toString() + (unit ?? "-")
};

const main = (): void => {
    const unit = "u".repeat(2);
    print(counter.show(1));
    print(counter.show(2, unit));
    print(counter.show(3, "x".repeat(2)));
    const shown = counter.show(4, unit);
    print(shown);
    const show = counter.show;
    print(show(5));
    print([counter.show][0](6, unit));
};
"#,
    );
    assert_eq!(project.build_and_run(), "1-\n2uu\n3xx\n4uu\n5-\n6uu\n");
}

#[test]
fn a_union_may_start_with_a_function_type() {
    let project = OwnershipProject::new(
        r#"const shout = (text: string): (() => string) => {
    const held: string = text.toUpperCase();
    return (): string => held;
};

const pick = (lazy: boolean): (() => string) | string => {
    if (lazy) {
        return shout("later");
    }
    return "now".repeat(2);
};

const main = (): void => {
    const first = pick(true);
    if (typeof first === "string") {
        print(first);
    } else {
        const say = first;
        print(say());
    }
    const second = pick(false);
    if (typeof second === "string") {
        print(second);
    }
};
"#,
    );
    assert_eq!(project.build_and_run(), "LATER\nnownow\n");
}

#[test]
fn deferred_promises_and_callbacks_own_their_payload() {
    let project = OwnershipProject::new(
        r#"interface Part {
    name: string;
    tags: string[];
}

const part = (name: string): Part => ({ name: name.repeat(2), tags: [name] });

const settle = (name: string): Promise<Part> => {
    const { promise, resolve } = Promise.withResolvers<Part>();
    const again = resolve;
    const value = part(name);
    resolve(value);
    again(part("ignored"));
    return promise;
};

const suffix = (text: string): ((value: string) => string) => {
    const held = text.repeat(2);
    return (value: string): string => value + held;
};

const main = async (): Promise<void> => {
    const settled = await settle("a");
    print(settled.name + settled.tags[0]);
    const made = await Promise.resolve("b").then((name: string): Part => part(name));
    print(made.name);
    const decorated = await Promise.resolve("c").then(suffix("!"));
    print(decorated);
};
"#,
    );
    assert_eq!(project.build_and_run(), "aaa\nbb\nc!!\n");
}

#[test]
fn a_value_is_rebuilt_when_it_is_stored_as_a_wider_type() {
    let project = OwnershipProject::new(
        r#"interface Sorted {
    name: string;
    count: i32;
}

interface Wide {
    tags: (string?)[];
    sorted: Sorted;
    note?: string;
}

const first = (values: (string?)[]): string => values[0] ?? "none";

const widen = (values: string[]): (string | i32)[] => values;

const pick = (left: boolean): (string?)[] => {
    const a = ["left"];
    const b = ["right"];
    return left ? a : b;
};

const parse = (valid: boolean): Result<string, string> => {
    if (valid) {
        return Ok("parsed".toUpperCase());
    }
    return Err("broken".toUpperCase());
};

const main = (): void => {
    const words = ["a".repeat(2), "b".repeat(2)];
    print(first(words));
    const optional: (string?)[] = [...words];
    print(optional[1] ?? "none");
    const wide = widen(words);
    const last = wide[1];
    if (typeof last === "string") {
        print(last);
    }
    const written: { count: i32, name: string } = { count: 3, name: "c".repeat(2) };
    const value: Wide = { tags: ["d".repeat(2)], sorted: written };
    print(`${value.sorted.name} ${value.sorted.count} ${value.tags[0] ?? "none"} ${value.note ?? "none"}`);
    print(pick(false)[0] ?? "none");
    const parsed: Result<string?, string> = parse(true);
    match (parsed) {
        Ok(text) => { print(text ?? "none"); }
        Err(error) => { print(error); }
    }
    const pair: [string, i32] = ["e".repeat(2), 1];
    const loose: [string?, i32] = pair;
    print(loose[0] ?? "none");
    const numbers: (i32?)[] = [1, 2].map((item) => item + 1);
    print(numbers[1] ?? 0);
};
"#,
    );
    assert_eq!(
        project.build_and_run(),
        "aa\nbb\nbb\ncc 3 dd none\nright\nPARSED\nee\n3\n"
    );
}

#[test]
fn an_awaited_value_is_rebuilt_and_an_optional_survives_an_await() {
    let project = OwnershipProject::new(
        r#"interface Sorted {
    name: string;
    count: i32;
}

const text = async (): Promise<string> => "a".repeat(3);
const list = async (): Promise<string[]> => ["b".repeat(2)];
const written = async (): Promise<{ count: i32, name: string }> => ({ count: 4, name: "c".repeat(2) });
const passed = async (): Promise<string?> => text();

const main = async (): Promise<void> => {
    let kept: string? = "start";
    kept = await text();
    print(kept ?? "none");
    const local = "d".repeat(2);
    const boxed: string? = local;
    const items: (string?)[] = await list();
    print(items[0] ?? "none");
    const sorted: Sorted = await written();
    print(`${sorted.name} ${sorted.count} ${boxed ?? "none"}`);
    let either: string | i32 = 1;
    either = await text();
    if (typeof either === "string") {
        print(either);
    }
    let empty: string?;
    print((await passed()) ?? "none");
    empty = "e".repeat(2);
    print(empty ?? "none");
};
"#,
    );
    assert_eq!(project.build_and_run(), "aaa\nbb\ncc 4 dd\naaa\naaa\nee\n");
}

#[test]
fn a_branch_that_leaves_narrows_the_rest_of_the_block() {
    let project = OwnershipProject::new(
        r#"interface Part {
    name: string;
}

type Shape = { kind: "point", x: i32 } | { kind: "text", text: string };

const describe = (value: Part | string | i32): string => {
    if (typeof value === "string") {
        return value.toUpperCase();
    }
    if (typeof value === "i32") {
        return `${value + 1}`;
    }
    return value.name;
};

const shape = (value: Shape): string => {
    if (value.kind === "point") {
        return `${value.x}`;
    }
    return value.text;
};

const shout = (value: string?): string => {
    if (!value) {
        return "nothing";
    }
    return value.toUpperCase();
};

const total = (values: (Part | string)[]): usize => {
    let length = 0 as usize;
    for (const value of values) {
        if (typeof value === "string") {
            continue;
        }
        length += value.name.length;
    }
    return length;
};

const made = (asText: boolean): (() => string) | string => {
    if (asText) {
        return "text";
    }
    const held = "z".repeat(3);
    return (): string => held;
};

const pause = async (): Promise<void> => {};

const later = async (value: Part | string): Promise<string> => {
    if (typeof value === "string") {
        await pause();
        return value;
    }
    await pause();
    const name = value.name;
    await pause();
    return name + value.name;
};

const main = async (): Promise<void> => {
    print(describe("a"), describe(1), describe({ name: "b".repeat(2) }));
    print(shape({ kind: "point", x: 3 }), shape({ kind: "text", text: "t".repeat(2) }));
    print(shout("c"), total(["skipped", { name: "four" }]));
    const call = made(false);
    if (typeof call === "string") {
        return;
    }
    print(call());
    print(await later("d"), await later({ name: "e".repeat(2) }));
};
"#,
    );
    assert_eq!(project.build_and_run(), "A 2 bb\n3 tt\nC 4\nzzz\nd eeee\n");
}

#[test]
fn both_arms_of_a_ternary_own_what_they_yield() {
    let project = OwnershipProject::new(
        r#"interface Part {
    name: string;
}

const text = (count: i32): string => "ab".repeat(count as usize);

const missing = (): string? => {
    return;
};

const main = (): void => {
    const two = 2;
    let value: string | i32 = 3;
    for (let index = 0; index < 3; index += 1) {
        value = two > index ? text(index + 1) : 4;
    }
    print(value);
    const part: Part = two > 1 ? { name: text(2) } : { name: "x" };
    print(part.name);
    const either: Part | string = two > 1 ? { name: text(1) } : "x";
    print(either);
    const maybe: string? = two > 1 ? missing() : text(1);
    print(maybe ?? "none");
    const inferred = two > 1 ? text(1) : missing();
    print(inferred ?? "none");
    const words: string[] = two > 1 ? ["a", text(1)] : ["b"];
    print(words);
    const present: string? = text(2);
    print(present ? present.length : 0);
    const mixed: (string | i32 | Part)[] = [text(1), 2, { name: "p" }];
    print(mixed);
};
"#,
    );
    assert_eq!(
        project.build_and_run(),
        "4\nabab\n{ name: \"ab\" }\nnone\nab\n[\"a\", \"ab\"]\n4\n[\"ab\", 2, { name: \"p\" }]\n"
    );
}

#[test]
fn an_enum_owns_what_its_variants_carry() {
    let project = OwnershipProject::new(
        r#"enum Event {
    Text(string),
    Batch { name: string, tags: string[] },
    Quit,
}

const describe = (event: Event): string => {
    match (event) {
        Event.Text(text) => {
            return text;
        }
        Event.Batch({ name, tags }) => {
            return name + tags.join("+");
        }
        Event.Quit => {
            return "quit";
        }
    }
};

const main = (): void => {
    let current = Event.Quit;
    for (let index = 0; index < 3; index += 1) {
        current = Event.Text(`${index}`.repeat(4));
    }
    print(describe(current), describe(current));
    const events = [current, Event.Batch({ name: "n".repeat(3), tags: ["a".repeat(2), "b"] })];
    for (const event of events) {
        print(describe(event));
    }
};
"#,
    );
    assert_eq!(project.build_and_run(), "2222 2222\n2222\nnnnaa+b\n");
}

#[test]
fn a_closure_that_stays_in_its_function_writes_to_the_outer_bindings() {
    let project = OwnershipProject::new(
        r#"const main = (): void => {
    let text = "t".repeat(5);
    let seen: string[] = [];
    const add = (part: string): void => {
        text += part;
        seen.push(part);
    };
    add("a".repeat(3));
    const list = ["l".repeat(4)];
    text = list[0];
    add("b");
    ["x", "y"].forEach((part) => {
        text += part;
    });
    print(text, seen, list);
};
"#,
    );
    assert_eq!(
        project.build_and_run(),
        "llllbxy [\"aaa\", \"b\"] [\"llll\"]\n"
    );
}
