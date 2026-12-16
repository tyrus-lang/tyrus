//! A type keeps its identity when it crosses modules, whatever name each module
//! gives it, from `check` through to the binary.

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

struct ModuleProject {
    root: PathBuf,
    name: String,
}

impl ModuleProject {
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
        let name = format!("module-types-runtime-{suffix}");
        let root = std::env::temp_dir().join(&name);
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(
            root.join("tyrus.json"),
            format!(
                r#"{{
  "project": {{ "name": "{name}", "version": "0.1.0", "authors": [], "description": "module types integration test" }},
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

    fn refused(&self) -> String {
        let build = self.build();
        assert!(!build.status.success(), "the program must be refused");
        String::from_utf8_lossy(&build.stderr).into_owned()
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

impl Drop for ModuleProject {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

const SHAPES: &str = r#"export interface Point { x: i32; label: string; }
export enum Kind { A, B }
export type Id = i64;
interface Hidden { v: string; }
export interface Line { a: Point; b: Point; }
export interface Box<T> { item: T; }
export type Pair<T> = [T, T];
export const origin = (): Point => ({ x: 1, label: "o".repeat(3) });
export const line = (): Line => ({ a: origin(), b: origin() });
export const kind = (): Kind => Kind.B;
export const hidden = (): Hidden => ({ v: "hid" });
export const show = (h: Hidden): string => h.v;
export const nid = (): Id => 7;
export const len = (p: Point): usize => p.label.length;
export const boxed = (): Box<i32> => ({ item: 9 });
export const two = (): Pair<string> => ["p", "q"];
export function id<T>(v: T): T { return v; }
export function pair<T>(v: T): T[] { return [v, id(v)]; }
export const arrow = <T>(v: T): T => v;
export function fail(): i32 throws Point { throw origin(); }
"#;

fn with_shapes(main: &str) -> ModuleProject {
    ModuleProject::new(main).with_module("shapes.tyr", SHAPES)
}

#[test]
fn a_type_imported_under_another_name_is_the_same_type() {
    let project = with_shapes(
        r#"import { Point as Q, Kind as K, Pair as Two, origin, kind, two } from "./shapes";
const main = (): void => {
    const a: Q = origin();
    const p: Two<string> = two();
    print(a.label);
    print(origin().x);
    print(kind() === K.B);
    print(p[1]);
};
"#,
    );
    assert_eq!(project.build_and_run(), "ooo\n1\ntrue\nq\n");
}

#[test]
fn two_modules_can_export_different_types_with_one_name() {
    let project = with_shapes(
        r#"import { Point as A, origin } from "./shapes";
import { Point as B, make } from "./other";
const main = (): void => {
    const a: A = origin();
    const b: B = make();
    print(a.label);
    print(b.z);
    print(origin().label);
    print(make().z);
};
"#,
    )
    .with_module(
        "other.tyr",
        r#"export interface Point { z: f64; } export const make = (): Point => ({ z: 3.5 });"#,
    );
    assert_eq!(project.build_and_run(), "ooo\n3.5\nooo\n3.5\n");
}

#[test]
fn a_module_hands_on_a_type_whose_name_it_uses_for_its_own() {
    let project = with_shapes(
        r#"import { theirs, mine } from "./middle";
import { Point } from "./shapes";
import { Point as Own } from "./middle";
const main = (): void => {
    const a: Point = theirs();
    const b: Own = mine();
    print(a.label);
    print(b.z);
};
"#,
    )
    .with_module(
        "middle.tyr",
        r#"import { origin } from "./shapes";
export interface Point { z: f64; }
export const mine = (): Point => ({ z: 2.5 });
export const theirs = () => origin();
"#,
    );
    assert_eq!(project.build_and_run(), "ooo\n2.5\n");
}

#[test]
fn a_value_of_an_unimported_type_can_be_held_and_passed_on() {
    let project = with_shapes(
        r#"import { origin, len, kind, hidden, show } from "./shapes";
interface Point { z: f64; }
const pause = async (): Promise<void> => {};
const later = async () => origin();
const main = async (): Promise<void> => {
    const own: Point = { z: 1.5 };
    const a = origin();
    const all = [origin(), a];
    const b = await later();
    const k = kind();
    await pause();
    print(own.z);
    print(len(all[0]));
    print(len(b));
    print(k === kind());
    print(show(hidden()));
};
"#,
    );
    assert_eq!(project.build_and_run(), "1.5\n3\n3\ntrue\nhid\n");
}

#[test]
fn generic_functions_can_be_called_from_another_module() {
    let project = with_shapes(
        r#"import { id, pair, arrow, origin, Point } from "./shapes";
import * as shapes from "./shapes";
import { same } from "./middle";
interface Local { s: string; }
const main = (): void => {
    const local: Local = { s: "hey" };
    print(id(4));
    print(id("s"));
    print(id<f64>(2.5));
    print(pair(local)[1].s);
    print(arrow(3));
    print(id(origin()).label);
    print(shapes.pair("q")[1]);
    print(same("x"));
};
"#,
    )
    .with_module("middle.tyr", r#"export { id as same } from "./shapes";"#);
    assert_eq!(project.build_and_run(), "4\ns\n2.5\nhey\n3\nooo\nq\nx\n");
}

#[test]
fn a_constraint_names_a_type_the_caller_never_imports() {
    let project = ModuleProject::new(
        r#"import { nameOf } from "./named";
interface User { name: string; age: i32; }
const main = (): void => {
    const user: User = { name: "Ana", age: 30 };
    print(nameOf(user));
};
"#,
    )
    .with_module("named.tyr", r#"export interface Named { name: string; } export function nameOf<T extends Named>(v: T): string { return v.name; }"#);
    assert_eq!(project.build_and_run(), "Ana\n");
}

#[test]
fn an_enum_payload_crosses_modules_with_its_interface() {
    let project = ModuleProject::new(
        r#"import { Shape as S, make } from "./shape";
const main = (): void => {
    match (make()) {
        S.Circle(c) => { print(c.r); }
        S.Empty => { print("empty"); }
    }
};
"#,
    )
    .with_module("shape.tyr", r#"export interface Circle { r: i32; } export enum Shape { Circle(Circle), Empty } export const make = (): Shape => Shape.Circle({ r: 4 });"#);
    assert_eq!(project.build_and_run(), "4\n");
}

#[test]
fn a_thrown_type_is_caught_by_the_name_of_the_importer() {
    let project = with_shapes(
        r#"import { fail, Point as Failure } from "./shapes";
const main = (): void => {
    try { print(fail()); } catch (error: Failure) { print(error.label); }
};
"#,
    );
    assert_eq!(project.build_and_run(), "ooo\n");
}

#[test]
fn a_type_of_the_standard_library_keeps_its_name_apart() {
    let project = ModuleProject::new(
        r#"import { me, named } from "./account";
interface UserInfo { z: f64; }
const main = (): void => {
    const own: UserInfo = { z: 1.5 };
    print(own.z);
    print(named(me()));
};
"#,
    )
    .with_module("account.tyr", r#"import { userInfo, UserInfo } from "tyrus:os"; export const me = () => userInfo(); export const named = (u: UserInfo): boolean => u.username.length > 0;"#);
    assert_eq!(project.build_and_run(), "1.5\ntrue\n");
}

#[test]
fn two_types_with_one_name_are_never_interchangeable() {
    let project = with_shapes(
        r#"import { origin } from "./shapes";
interface Point { z: f64; }
const main = (): void => {
    const a: Point = origin();
    print(a.z);
};
"#,
    );
    let error = project.refused();
    assert!(error.contains(r#"error[E0308]"#), "{error}");
    assert!(
        error.contains(r#"two different types are named `Point` here"#),
        "{error}"
    );
    assert!(
        error.contains(r#"`import { Point as OtherPoint } from "./shapes";`"#),
        "{error}"
    );
    assert!(!error.contains("__tyrus_"), "{error}");
}

#[test]
fn members_of_an_unimported_type_name_the_missing_import() {
    let project = with_shapes(
        r#"import { origin } from "./shapes";
const main = (): void => {
    const a = origin();
    print(a.label);
};
"#,
    );
    let error = project.refused();
    assert!(
        error.contains(r#"the members of `Point` are visible only where it is imported"#),
        "{error}"
    );
    assert!(
        error.contains(r#"`import { Point } from "./shapes";`"#),
        "{error}"
    );
    assert!(!error.contains("__tyrus_"), "{error}");
}

#[test]
fn an_object_passed_to_an_unimported_type_names_the_missing_import() {
    let project = with_shapes(
        r#"import { len } from "./shapes";
const main = (): void => {
    print(len({ x: 1, label: "ab" }));
};
"#,
    );
    let error = project.refused();
    assert!(
        error.contains(r#"error[E0412]: cannot find type `Point` in this scope"#),
        "{error}"
    );
    assert!(
        error.contains(r#"`import { Point } from "./shapes";`"#),
        "{error}"
    );
    assert!(!error.contains("__tyrus_"), "{error}");
}

#[test]
fn a_type_that_is_not_exported_says_where_to_export_it() {
    let project = with_shapes(
        r#"import { hidden } from "./shapes";
const main = (): void => {
    print(hidden().v);
};
"#,
    );
    let error = project.refused();
    assert!(
        error.contains(r#"write `export interface Hidden` there"#),
        "{error}"
    );
    assert!(!error.contains("__tyrus_"), "{error}");
}

#[test]
fn a_generic_function_takes_its_argument_out_of_a_wrapper_type() {
    let project = ModuleProject::new(
        r#"import { orThrow, apply, find } from "./generic";
interface Local { x: i32; }
const count = (): Result<i32, string> => Ok(3);
const done = (): Result<void, string> => Ok();
const main = (): void => {
    const local: Local = { x: 3 };
    const ages: Map<string, i32> = Map([["a", 2]]);
    try {
        print(orThrow(count()));
        orThrow(done());
    } catch (error: string) { print(error); }
    print(apply(local, (v: Local) => v.x + 1));
    print(find(ages) ?? 0);
};
"#,
    )
    .with_module(
        "generic.tyr",
        r#"export function orThrow<T>(result: Result<T, string>): T throws string {
    match (result) {
        Ok(value) => { return value; }
        Err(error) => { throw error; }
    }
}
export function apply<T, U>(v: T, f: (x: T) => U): U { return f(v); }
export function find<T>(m: Map<string, T>): T? { return m.get("a"); }
"#,
    );
    assert_eq!(project.build_and_run(), "3\n4\n2\n");
}
