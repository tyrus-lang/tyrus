//! The invariant behind `tyrus check`: **whatever the checker approves, code
//! generation must be able to emit.**
//!
//! `tyrus check` exists to be the fast, trustworthy validation of a change. A
//! program it accepts and the backend then rejects breaks that contract twice:
//! the user is told the code is fine, and the failure that follows arrives as
//! `error[codegen]: internal: ...`, with no range and no `help:`.
//!
//! Auditing the backend's hundreds of bail-outs by hand is neither complete nor
//! stable. This corpus turns the property into something executable instead:
//! every program below is checked first, and any program the checker approves
//! must also generate. A backend restriction that has no matching front-end
//! diagnostic fails here, which is what makes the gap visible before a user
//! finds it.
//!
//! Adding a program here is the cheapest way to lock a fixed gap shut.

use std::path::PathBuf;

/// Writes `source` as the entry point of a throwaway project, so the test walks
/// the same path `tyrus build` walks: module resolution, then the full
/// front-end analysis, then code generation. Checking an in-memory `Program`
/// directly would skip import resolution and make any program with an `import`
/// untestable here.
fn project_with(label: &str, source: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "tyrus-invariant-{label}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("tyrus.json"), "{}").unwrap();
    std::fs::write(root.join("src/main.tyr"), source).unwrap();
    root
}

/// Asserts the invariant for one program: what the front end approves, the
/// backend must be able to emit.
///
/// Returns whether code generation actually ran. A program the front end
/// rejects never reaches the backend, so it holds the invariant without
/// exercising it — the healthy corpus asserts this is `true` so the suite
/// cannot start passing merely because everything is rejected.
#[must_use]
fn check_implies_codegen(label: &str, source: &str) -> bool {
    let root = project_with(label, source);
    // `load_program` resolves the modules and runs the same analysis the
    // command does, returning the rendered diagnostics when it fails. An error
    // here means the front end rejected the program, which is a valid outcome:
    // the backend is never reached and the invariant does not apply.
    let Ok(program) = tyrus_core::module_loader::load_program(&root.join("src/main.tyr"), None)
    else {
        let _ = std::fs::remove_dir_all(&root);
        return false;
    };
    let output = root.join("out");
    let result = tyrus_codegen::compile(&program, "invariant", output.to_str().unwrap(), false);
    let _ = std::fs::remove_dir_all(&root);
    if let Err(error) = result {
        panic!(
            "`{label}`: the front end approved this program but code generation rejected it.\n\
             This is the `tyrus check` contract being broken: the restriction below belongs in \
             the front end, with a stable code, a precise range and a `help:`.\n\
             backend said: {error}"
        );
    }
    true
}

#[test]
fn a_closure_capturing_two_levels_out_is_diagnosed_by_the_front_end() {
    // `a` is captured by the innermost closure, two levels above it. Closure
    // conversion does not support that, and used to report
    // `internal: 'a' not in codegen scope` after `tyrus check` reported success.
    let _ = check_implies_codegen(
        "transitive-capture",
        r#"
            const triple = (a: i32): (i32) => (i32) => i32 => {
                return (b: i32): (i32) => i32 => {
                    return (c: i32): i32 => a + b + c;
                };
            };

            const main = (): void => {
                console.log(triple(1)(2)(3));
            };
        "#,
    );
}

#[test]
fn native_module_arguments_resolved_at_compile_time_are_checked_by_the_front_end() {
    // The `encoding` argument of `tyrus:fs` is resolved during code generation,
    // and its validation used to live only there: `readFileSync(path, "latin1")`
    // passed `tyrus check` and then failed the build. The alias form matters
    // too, because the check has to key on what the import resolves to rather
    // than on the local name.
    for (label, source) in [
        (
            "fs-encoding-literal",
            r#"
                import { readFileSync } from "tyrus:fs";
                const main = (): void => {
                    console.log(readFileSync("a.txt", "latin1"));
                };
            "#,
        ),
        (
            "fs-encoding-variable",
            r#"
                import { readFileSync as rf } from "tyrus:fs";
                const main = (): void => {
                    const encoding: string = "utf8";
                    console.log(rf("a.txt", encoding));
                };
            "#,
        ),
    ] {
        let _ = check_implies_codegen(label, source);
    }
}

#[test]
fn cli_is_tty_generates_after_check_approves() {
    // `isTTY` is a zero-argument boolean query lowering to a plain libc call.
    // The checker approves the call, so the backend must emit it; any argument
    // passed is a front-end E0061 that never reaches codegen.
    let _ = check_implies_codegen(
        "cli-is-tty",
        r#"
            import { isTTY } from "tyrus:cli";
            const main = (): void => {
                const interactive: boolean = isTTY();
                console.log(interactive);
            };
        "#,
    );
}

#[test]
fn ordinary_programs_hold_the_invariant() {
    let corpus: &[(&str, &str)] = &[
        (
            "closure-one-level",
            r#"
                const makeAdder = (base: i32): (i32) => i32 => {
                    return (value: i32): i32 => base + value;
                };
                const main = (): void => {
                    console.log(makeAdder(5)(3));
                };
            "#,
        ),
        (
            "strings-and-arrays",
            r#"
                const main = (): void => {
                    const parts: string[] = "a,b,c".split(",");
                    const upper: string = parts[0].toUpperCase();
                    const doubled: i32[] = [1, 2, 3].map((v: i32): i32 => v * 2);
                    const widened: i64[] = [1, 2];
                    console.log(upper);
                    console.log(doubled.length);
                    console.log(widened[0]);
                };
            "#,
        ),
        (
            "interfaces-and-optionals",
            r#"
                interface User { id: i32; nickname?: string }
                const main = (): void => {
                    const user: User = { id: 1 };
                    console.log(user.nickname ?? "anonymous");
                };
            "#,
        ),
        (
            "at-least-one-object-union",
            r#"
                interface Form { name: string; email?: string; phone?: string; }
                type ValidForm = AtLeastOne<Form, "email" | "phone">;
                const main = (): void => {
                    const byEmail: ValidForm = { name: "Ada", email: "ada@example.com" };
                    const byBoth: ValidForm = { name: "Grace", email: "grace@example.com", phone: "555-0100" };
                    console.log(byEmail.name);
                    console.log(byBoth.name);
                };
            "#,
        ),
        (
            "switch-and-loops",
            r#"
                const classify = (n: i32): string => {
                    let label: string = "";
                    switch (n) {
                        case 0:
                            label = "zero";
                            break;
                        default:
                            label = "other";
                    }
                    return label;
                };
                const main = (): void => {
                    for (let i: i32 = 0; i < 3; i += 1) {
                        console.log(classify(i));
                    }
                };
            "#,
        ),
        (
            "generics-and-tuples",
            r#"
                function first<T>(values: T[]): T {
                    return values[0];
                }
                const main = (): void => {
                    const pair: [i32, string] = [1, "one"];
                    console.log(first<i32>([10, 20]));
                    console.log(pair[1]);
                };
            "#,
        ),
        (
            "error-handling",
            r#"
                const divide = (a: f64, b: f64): f64 throws string => {
                    if (b === 0.0) {
                        throw "division by zero";
                    }
                    return a / b;
                };
                const main = (): void => {
                    try {
                        console.log(divide(1.0, 0.0));
                    } catch (error: string) {
                        console.log(error);
                    }
                };
            "#,
        ),
        (
            "closures-over-owned-values",
            r#"
                interface User { id: i32 }
                const holdString = (text: string): () => string => {
                    return (): string => text;
                };
                const holdObject = (user: User): () => i32 => {
                    return (): i32 => user.id;
                };
                const main = (): void => {
                    const user: User = { id: 1 };
                    console.log(holdString("a")());
                    console.log(holdObject(user)());
                };
            "#,
        ),
        (
            "collections-of-composites",
            r#"
                interface User { id: i32 }
                const main = (): void => {
                    const users = Map<string, User>();
                    const user: User = { id: 1 };
                    users.set("a", user);
                    const names = Set<string>();
                    names.add("a");
                    for (const name of names) {
                        console.log(name);
                    }
                    const pairs: [i32, string][] = [[1, "a"]];
                    const grid: i32[][] = [[1], [2]];
                    console.log(users.size);
                    console.log(pairs.length);
                    console.log(grid.length);
                };
            "#,
        ),
        (
            "async-over-owned-payloads",
            r#"
                interface User { id: i32 }
                const loadUser = async (): Promise<User> => {
                    const user: User = { id: 1 };
                    return user;
                };
                const loadNames = async (): Promise<string[]> => {
                    return "a,b".split(",");
                };
                const main = async (): Promise<void> => {
                    const user: User = await loadUser();
                    const names: string[] = await loadNames();
                    console.log(user.id);
                    console.log(names.length);
                };
            "#,
        ),
        (
            "generics-over-arrays-and-tuples",
            r#"
                function firstOf<T>(values: T[]): T {
                    return values[0];
                }
                function pairOf<A, B>(left: A, right: B): [A, B] {
                    return [left, right];
                }
                const main = (): void => {
                    const pair: [i32, string] = pairOf<i32, string>(1, "a");
                    console.log(firstOf<string>(["a", "b"]));
                    console.log(pair[0]);
                };
            "#,
        ),
        (
            "numeric-conversions-both-forms",
            r#"
                const main = (): void => {
                    const wide: i64 = 42;
                    const narrow: i32 = wide as i32;
                    const missing: i32? = u64.MAX as i32?;
                    console.log(narrow);
                    console.log(missing ?? -1);
                };
            "#,
        ),
        (
            "math-constants",
            r#"
                import { PI, TAU } from "tyrus:math";
                const main = (): void => {
                    console.log(TAU * 3.0);
                };
            "#,
        ),
    ];
    for (label, source) in corpus {
        assert!(
            check_implies_codegen(label, source),
            "`{label}` is a valid program, so it must reach code generation. \
             Being rejected by the front end would make this suite pass without \
             ever exercising the backend."
        );
    }
}

/// Whether the front end is the one that rejects `source`.
///
/// `Some(true)` means the front end reported it, `Some(false)` means only the
/// backend did, and `None` means the program compiled.
fn rejected_by_front_end(label: &str, source: &str) -> Option<bool> {
    let root = project_with(label, source);
    let loaded = tyrus_core::module_loader::load_program(&root.join("src/main.tyr"), None);
    let answer = match loaded {
        Err(_) => Some(true),
        Ok(program) => {
            let output = root.join("out");
            match tyrus_codegen::compile(&program, "invariant", output.to_str().unwrap(), false) {
                Err(_) => Some(false),
                Ok(()) => None,
            }
        }
    };
    let _ = std::fs::remove_dir_all(&root);
    answer
}

#[test]
fn invalid_programs_are_rejected_by_the_front_end_and_not_by_the_backend() {
    // The mirror of the invariant above. That one asks "does everything the
    // front end approves compile?"; this one asks "is the front end the one
    // doing the rejecting?". A restriction that only the backend enforces
    // reaches the user as `error[codegen]: ...` with no range and no `help:`,
    // and `tyrus check` says the program is fine right up until the build.
    //
    // Every program here is invalid on purpose. Each one that moves from the
    // backend to the front end should stay locked here.
    let invalid: &[(&str, &str)] = &[
        (
            "tuple-index-out-of-bounds",
            r#"const main = (): void => { const t: [i32, string] = [1, "a"]; console.log(t[5]); };"#,
        ),
        (
            "tuple-index-not-a-literal",
            r#"const main = (): void => { const t: [i32, i32] = [1, 2]; const i: i32 = 0; console.log(t[i]); };"#,
        ),
        (
            "index-into-a-non-array",
            r#"const main = (): void => { const n: i32 = 5; console.log(n[0]); };"#,
        ),
        (
            "optional-chain-on-a-non-optional",
            r#"const main = (): void => { const s: string = "a"; console.log(s?.length); };"#,
        ),
        (
            "call-a-non-function",
            r#"const main = (): void => { const n: i32 = 5; console.log(n(1)); };"#,
        ),
        (
            "mixed-numeric-operands",
            r#"const main = (): void => { const a: i32 = 5; const b: i64 = 2; console.log(a % b); };"#,
        ),
        (
            "unknown-field",
            r#"interface U { id: i32 }
               const main = (): void => { const u: U = { id: 1 }; console.log(u.nope); };"#,
        ),
        (
            "array-interpolated-into-a-string",
            r#"const main = (): void => { const a: i32[] = [1]; console.log(`${a}`); };"#,
        ),
        (
            "async-main-with-a-parameter",
            r#"const main = async (x: i32): Promise<void> => { console.log(x); };"#,
        ),
        (
            "main-returning-a-value",
            r#"const main = (): i32 => { return 1; };"#,
        ),
        (
            "entry-module-without-main",
            r#"const helper = (): void => {};"#,
        ),
        (
            "unsupported-file-encoding",
            r#"import { readFileSync } from "tyrus:fs";
               const main = (): void => { console.log(readFileSync("a.txt", "latin1")); };"#,
        ),
        (
            "file-encoding-from-a-variable",
            r#"import { readFileSync } from "tyrus:fs";
               const main = (): void => { const e: string = "utf8"; console.log(readFileSync("a.txt", e)); };"#,
        ),
        (
            "capture-from-two-functions-out",
            r#"const triple = (a: i32): (i32) => (i32) => i32 => {
                   return (b: i32): (i32) => i32 => {
                       return (c: i32): i32 => a + b + c;
                   };
               };
               const main = (): void => { console.log(triple(1)(2)(3)); };"#,
        ),
    ];
    for (label, source) in invalid {
        match rejected_by_front_end(label, source) {
            Some(true) => {}
            Some(false) => panic!(
                "`{label}`: only code generation rejected this program. The restriction belongs \
                 in the front end, with a stable code, a precise range and a `help:`, so that \
                 `tyrus check` does not report success on a program that cannot be built."
            ),
            None => panic!(
                "`{label}` is meant to be invalid but compiled. Either the program is no longer \
                 a good example of the restriction, or a check was lost."
            ),
        }
    }
}
