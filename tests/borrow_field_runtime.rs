//! Borrowing a part of a value.
//!
//! `&order.items` borrows the field and keeps `order` borrowed: the reference
//! reads through that binding, so the binding is what has to stay put. Telling
//! two disjoint fields apart is a separate question this does not answer, and
//! the conservative answer is never wrong, only stricter than it needs to be.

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

struct BorrowProject {
    root: PathBuf,
    name: String,
}

impl BorrowProject {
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
        let name = format!("borrow-field-runtime-{suffix}");
        let root = std::env::temp_dir().join(&name);
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(
            root.join("tyrus.json"),
            format!(
                r#"{{
  "project": {{ "name": "{name}", "version": "0.1.0", "authors": [], "description": "field borrow integration test" }},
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

impl Drop for BorrowProject {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn a_field_can_be_borrowed_and_read_through() {
    let project = BorrowProject::new(
        r#"
interface Basket {
    label: string;
    items: i32[];
}

function describe(value: &string): void {
    console.log(value);
}

function main(): void {
    const basket: Basket = { label: "fruit", items: [1, 2, 3] };
    describe(&basket.label);
    const borrowed: &string = &basket.label;
    describe(borrowed);
    console.log(basket.items.length);
}
"#,
    );
    assert_eq!(project.build_and_run(), "fruit\nfruit\n3\n");
}

#[test]
fn a_field_borrow_without_an_annotation_has_the_type_of_the_field() {
    let project = BorrowProject::new(
        r##"
interface Place {
    pathname: string;
    hash: string;
}

const main = (): void => {
    const current: Place = { pathname: "/home", hash: "#top" };
    const path = &current.pathname;
    print(path);
    print(path.length);
    print(`${path}|${current.hash}`);
    print(current.pathname);
};
"##,
    );
    assert_eq!(project.build_and_run(), "/home\n5\n/home|#top\n/home\n");
}

#[test]
fn assigning_the_root_while_a_field_is_borrowed_is_refused() {
    // The reference reads through `basket`, so `basket` is what stays borrowed.
    let project = BorrowProject::new(
        r#"
interface Basket {
    label: string;
}

function describe(value: &string): void {
    console.log(value);
}

function main(): void {
    let basket: Basket = { label: "fruit" };
    const borrowed: &string = &basket.label;
    basket = { label: "other" };
    describe(borrowed);
}
"#,
    );
    let build = project.build();
    assert!(!build.status.success(), "the build should have failed");
    let stderr = String::from_utf8_lossy(&build.stderr);
    assert!(
        stderr.contains("E0506") && stderr.contains("while it is borrowed"),
        "unexpected diagnostic: {stderr}"
    );
}

#[test]
fn a_field_that_does_not_exist_is_reported_at_the_field() {
    let project = BorrowProject::new(
        r#"
interface Basket {
    label: string;
}

function describe(value: &string): void {
    console.log(value);
}

function main(): void {
    const basket: Basket = { label: "fruit" };
    describe(&basket.missing);
}
"#,
    );
    let build = project.build();
    assert!(!build.status.success(), "the build should have failed");
    let stderr = String::from_utf8_lossy(&build.stderr);
    assert!(
        stderr.contains("E0609") && stderr.contains("no field `missing`"),
        "unexpected diagnostic: {stderr}"
    );
}

#[test]
fn the_move_out_of_a_field_refusal_offers_the_borrow() {
    // A field of the same type moves; one narrowed out of its optional and bound
    // with the narrowed type would have to change shape where it stands, and
    // that refusal is where the borrow is offered.
    let project = BorrowProject::new(
        r#"
interface Basket {
    items?: i32[];
}

function main(): void {
    const basket: Basket = { items: [1, 2, 3] };
    if (basket.items) {
        const taken: i32[] = basket.items;
        console.log(taken.length);
    }
}
"#,
    );
    let build = project.build();
    assert!(!build.status.success(), "the build should have failed");
    let stderr = String::from_utf8_lossy(&build.stderr);
    assert!(
        stderr.contains("`&basket.items` to borrow it"),
        "the refusal does not offer the borrow: {stderr}"
    );
}

#[test]
fn writes_through_a_mut_reference_parameter_reach_the_caller() {
    let project = BorrowProject::new(
        r#"
interface User {
    name: string;
    age: i32;
}

const bump = (n: &mut i32): void => {
    n += 1;
};

const setFirst = (values: &mut i32[]): void => {
    values[0] = 40;
};

const rename = (user: &mut User): void => {
    user.name = `${user.name}!`;
    user.age += 1;
    bump(&mut user.age);
};

const forward = (user: &mut User): void => {
    rename(user);
};

const main = (): void => {
    let count: i32 = 1;
    bump(&mut count);
    bump(&mut count);
    print(count);
    let values: i32[] = [1, 2];
    setFirst(&mut values);
    print(values[0]);
    let user: User = { name: "ana", age: 30 };
    rename(&mut user);
    forward(&mut user);
    print(user.name);
    print(user.age);
    const double = (value: &mut i32): void => {
        value *= 2;
    };
    double(&mut count);
    print(count);
};
"#,
    );
    assert_eq!(project.build_and_run(), "3\n40\nana!!\n34\n6\n");
}

#[test]
fn a_mut_reference_replaces_grows_and_aliases_the_borrowed_value() {
    let project = BorrowProject::new(
        r#"
interface Account {
    owner: string;
    tags: string[];
}

const append = (names: &mut string[]): void => {
    names.push("z");
};

const reset = (account: &mut Account): void => {
    account = { owner: "reset", tags: ["fresh"] };
};

const apply = (step: (n: &mut i32) => void, n: &mut i32): void => {
    step(n);
};

const twice = (n: &mut i32): void => {
    n *= 2;
};

const main = (): void => {
    let names: string[] = ["a"];
    append(&mut names);
    print(names.length);
    let account: Account = { owner: "old", tags: [] };
    reset(&mut account);
    print(account.owner);
    print(account.tags[0]);
    let total: i32 = 5;
    const alias: &mut i32 = &mut total;
    alias += 5;
    print(total);
    apply(twice, &mut total);
    print(total);
};
"#,
    );
    assert_eq!(project.build_and_run(), "2\nreset\nfresh\n10\n20\n");
}

#[test]
fn methods_operators_and_closures_reach_the_borrowed_value() {
    let project = BorrowProject::new(
        r#"
interface Counter {
    value: i32;
    step: (n: &mut i32) => void;
}

const record = (seen: &mut Map<string, i32>, ids: &mut Set<i32>): void => {
    seen.set("b", 7);
    ids.add(9);
};

const known = (seen: &Map<string, i32>, ids: &Set<i32>): boolean => seen.has("b") && ids.has(9);

const shout = (text: &mut string): void => {
    text += "!";
    text = text.toUpperCase();
};

const orZero = (value: &i32?): i32 => value ?? 0;

const takeLast = (names: &mut string[]): string => {
    names.push("k".repeat(3));
    return names.pop() ?? "none";
};

const twice = (n: &mut i32): void => {
    n *= 2;
};

const makeStep = (): ((n: &mut i32) => void) => twice;

const main = (): void => {
    let seen: Map<string, i32> = Map<string, i32>();
    let ids: Set<i32> = Set<i32>();
    record(&mut seen, &mut ids);
    print(known(&seen, &ids));
    let text: string = "ab".repeat(2);
    shout(&mut text);
    print(text);
    let limit: i32?;
    print(orZero(&limit));
    limit = 5;
    print(orZero(&limit));
    let names: string[] = ["a", "b"];
    print(takeLast(&mut names));
    print(names.join(","));
    let counter: Counter = { value: 3, step: twice };
    let total: i32 = 4;
    counter.step(&mut total);
    makeStep()(&mut total);
    const alias = &mut total;
    alias += 1;
    const add = (): void => { total += 1; };
    add();
    print(total);
};
"#,
    );
    assert_eq!(project.build_and_run(), "true\nABAB!\n0\n5\nkkk\na,b\n18\n");
}

#[test]
fn replacing_a_field_leaves_the_binding_it_was_copied_from_untouched() {
    let project = BorrowProject::new(
        r#"
interface User {
    name: string;
    tags: string[];
}

const rename = (user: &mut User): void => {
    user.name = "y".repeat(2);
};

const main = (): void => {
    const base = "z".repeat(4);
    let first: User = { name: base, tags: [base] };
    first.name = "b".repeat(2);
    let second: User = { name: base, tags: [] };
    rename(&mut second);
    let third: User = { ...first, name: "k" };
    third.tags.push("t".repeat(2));
    print(first.name);
    print(second.name);
    print(third.tags.join(","));
    print(first.tags.join(","));
    print(base);
};
"#,
    );
    assert_eq!(project.build_and_run(), "bb\nyy\nzzzz,tt\nzzzz\nzzzz\n");
}

#[test]
fn a_field_read_through_a_mut_reference_stays_in_the_caller() {
    let project = BorrowProject::new(
        r#"
interface User {
    name: string;
}

const peek = (user: &mut User): string => {
    const old = user.name;
    return old;
};

const swap = (user: &mut User): string => {
    const old = user.name;
    user.name = "n".repeat(3);
    return old;
};

const firstLength = (values: &i32[]): i32 => values[0];

const measured = (): i32 => {
    const values: i32[] = [4];
    return firstLength(&values) + 1;
};

const main = (): void => {
    let user: User = { name: "o".repeat(3) };
    print(peek(&mut user));
    print(user.name);
    print(swap(&mut user));
    print(user.name);
    const part = "k".repeat(2);
    let text: string = "a";
    for (let round: i32 = 0; round < 2; round += 1) {
        text += part;
    }
    print(text);
    print(part);
    let total: i32 = 0;
    for (let round: i32 = 0; round < 2; round += 1) {
        const values: i32[] = [round + 1];
        total += firstLength(&values);
    }
    print(total);
    print(measured());
};
"#,
    );
    assert_eq!(
        project.build_and_run(),
        "ooo\nooo\nooo\nnnn\nakkkk\nkk\n3\n5\n"
    );
}
