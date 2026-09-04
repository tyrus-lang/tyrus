use super::*;
use crate::lexer::Token;
use crate::parser::Parser;
use logos::Logos;

fn errors_for(source: &str) -> Vec<String> {
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    BorrowChecker::new().check_program(&program)
}

#[test]
fn optional_force_unwrap_is_not_a_borrow_checker_warning() {
    let tokens = Token::lexer(
        "const show = (mut value: string?): void => { value = \"updated\"; console.log(value!); };",
    )
    .filter_map(Result::ok)
    .collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert!(checker.check_program(&program).is_empty());
    assert!(checker.warnings().is_empty());
}

#[test]
fn accepts_copy_capture_in_arrow_function_value() {
    let errors = errors_for(
        "const main = (): void => { const offset: i32 = 1; const add: (i32) => i32 = (value: i32): i32 => value + offset; };",
    );
    assert!(errors.is_empty(), "unexpected errors: {errors:?}");
}

#[test]
fn accepts_reading_an_inferred_copy_binding_after_aliasing_it() {
    let errors = errors_for(
        "const main = (): void => { const number = 40; const copyNumber = number; console.log(number); console.log(copyNumber); };",
    );
    assert!(errors.is_empty(), "unexpected errors: {errors:?}");
}

#[test]
fn accepts_reading_inferred_copy_bindings_of_every_literal_kind_after_aliasing_them() {
    let errors = errors_for(
        "const main = (): void => { \
            const flag = true; const copyFlag = flag; console.log(flag); console.log(copyFlag); \
            const ratio = 3.14; const copyRatio = ratio; console.log(ratio); console.log(copyRatio); \
        };",
    );
    assert!(errors.is_empty(), "unexpected errors: {errors:?}");
}

#[test]
fn rejects_mismatched_arrow_function_type() {
    let errors = errors_for(
        "const main = (): void => { const convert: (i32) => boolean = (value: i32): i32 => value; };",
    );
    assert!(errors
        .iter()
        .any(|error| error.contains("arrow function has type")));
}

#[test]
fn accepts_contextually_typed_arrow_function_value() {
    let errors = errors_for(
        "const main = (): void => { const factor: i32 = 2; const transform: (i32) => i32 = value => value * factor; const values: i32[] = [1, 2]; const mapped: i32[] = values.map(transform); };",
    );
    assert!(errors.is_empty(), "unexpected errors: {errors:?}");
}

#[test]
fn function_calls_do_not_move_non_copy_arguments() {
    let errors = errors_for(
        r#"
            interface User {
                name: string;
            }

            const greet = (name: string): void => {
                console.log(name);
            };

            const showUser = (user: User): void => {
                console.log(user.name);
            };

            const main = (): void => {
                const name: string = "Ada";
                greet(name);
                console.log(name);

                const user: User = { name: "Grace" };
                showUser(user);
                console.log(user.name);
            };
        "#,
    );
    assert!(errors.is_empty(), "unexpected errors: {errors:?}");
}

#[test]
fn rejects_returning_reference_to_local_variable() {
    let errors = errors_for(
        r#"
            const bad = (): &string => {
                const name: string = "Ada";
                return &name;
            };
        "#,
    );
    assert!(
        errors
            .iter()
            .any(|error| error.contains("cannot return reference to local variable `name`")),
        "expected local reference return error, got {errors:?}"
    );
}

#[test]
fn rejects_returning_stored_reference_to_local_variable() {
    let errors = errors_for(
        r#"
            const bad = (): &string => {
                const name: string = "Ada";
                const borrowed: &string = &name;
                return borrowed;
            };
        "#,
    );
    assert!(
        errors
            .iter()
            .any(|error| error.contains("cannot return reference to local variable `name`")),
        "expected stored local reference return error, got {errors:?}"
    );
}

#[test]
fn accepts_returning_reference_parameter() {
    let errors = errors_for(
        r#"
            const identity = (name: &string): &string => {
                return name;
            };
        "#,
    );
    assert!(errors.is_empty(), "unexpected errors: {errors:?}");
}

#[test]
fn rejects_assigning_inner_reference_to_outer_binding() {
    let errors = errors_for(
        r#"
            const main = (): void => {
                const owner: string = "owner";
                let current: &string = &owner;
                if (true) {
                    const local: string = "local";
                    current = &local;
                }
                console.log(current);
            };
        "#,
    );
    assert!(
        errors
            .iter()
            .any(|error| error.contains("borrowed value `local` does not live long enough")),
        "expected escaped inner borrow error, got {errors:?}"
    );
}

#[test]
fn releases_temporary_borrows_after_statement() {
    let errors = errors_for(
        r#"
            const main = (): void => {
                let name: string = "Ada";
                console.log(&name);
                name = "Grace";
            };
        "#,
    );
    assert!(errors.is_empty(), "unexpected errors: {errors:?}");
}

#[test]
fn keeps_stored_borrows_until_binding_leaves_scope() {
    let errors = errors_for(
        r#"
            const main = (): void => {
                let name: string = "Ada";
                const borrowed: &string = &name;
                name = "Grace";
                console.log(borrowed);
            };
        "#,
    );
    assert!(
        errors
            .iter()
            .any(|error| error.contains("while it is borrowed")),
        "expected stored borrow error, got {errors:?}"
    );
}

#[test]
fn releases_stored_borrows_after_their_last_use() {
    // Non-lexical lifetimes: the borrow ends where `borrowed` stops being
    // mentioned, not at the closing brace. Nothing reads the reference after
    // the assignment, so nothing can observe a stale one.
    let errors = errors_for(
        r#"
            const main = (): void => {
                let name: string = "Ada";
                const borrowed: &string = &name;
                console.log(borrowed);
                name = "Grace";
            };
        "#,
    );
    assert!(errors.is_empty(), "unexpected errors: {errors:?}");
}

#[test]
fn keeps_a_borrow_alive_through_a_later_loop() {
    // The last mention is inside the loop body, and the body runs again after
    // the assignment. Shortening the borrow to "the assignment comes after the
    // declaration textually" would accept this; liveness must see the whole
    // loop as one statement of the enclosing block, which keeps the borrow live
    // across it.
    let errors = errors_for(
        r#"
            const main = (): void => {
                let name: string = "Ada";
                const borrowed: &string = &name;
                let index: i32 = 0;
                while (index < 2) {
                    name = "Grace";
                    console.log(borrowed);
                    index = index + 1;
                }
            };
        "#,
    );
    assert!(
        errors
            .iter()
            .any(|error| error.contains("while it is borrowed")),
        "expected the borrow to outlive the loop, got {errors:?}"
    );
}

#[test]
fn keeps_a_borrow_alive_while_a_closure_still_captures_it() {
    // The only mention after the assignment is inside a closure body. A walker
    // that stopped at the closure boundary would end the borrow too early and
    // accept this.
    let errors = errors_for(
        r#"
            const main = (): void => {
                let name: string = "Ada";
                const borrowed: &string = &name;
                name = "Grace";
                const show: () => void = (): void => {
                    console.log(borrowed);
                };
                show();
            };
        "#,
    );
    assert!(
        errors
            .iter()
            .any(|error| error.contains("while it is borrowed")),
        "expected the capture to keep the borrow alive, got {errors:?}"
    );
}

#[test]
fn keeps_a_borrow_alive_while_a_closure_declared_earlier_still_holds_it() {
    // The mirror of the test above, and the one that catches the harder bug:
    // here the closure is created *before* the assignment, so the last textual
    // mention of `borrowed` comes first and a purely textual liveness would
    // have released the borrow and accepted this. `show` carries the reference
    // to its own last use, and the borrow has to live that far.
    let errors = errors_for(
        r#"
            const main = (): void => {
                let name: string = "Ada";
                const borrowed: &string = &name;
                const show: () => void = (): void => {
                    console.log(borrowed);
                };
                name = "Grace";
                show();
            };
        "#,
    );
    assert!(
        errors
            .iter()
            .any(|error| error.contains("while it is borrowed")),
        "expected the closure to carry the borrow to its own last use, got {errors:?}"
    );
}

#[test]
fn accepts_borrow_that_ends_before_await_without_a_nested_block() {
    // The same shortening applies to the `await` rule: a borrow whose last
    // mention precedes the suspension point is not held across it, so the
    // borrow checker no longer objects to it.
    //
    // This is about the borrow checker alone. The program above still does not
    // compile end to end, because a separate rule in the type checker
    // (`async-owned-local-unsupported`) rejects any non-Copy local declared
    // before the last lowerable `await` on the grounds that the async frame has
    // nowhere to store it — a positional rule that shares a contract with code
    // generation and knows nothing about liveness. Relaxing it the same way is
    // a change to that contract, not to this file.
    let errors = errors_for(
        r#"
            async function main(ready: Promise<void>): Promise<void> {
                const name: string = "Ada";
                const borrowed: &string = &name;
                console.log(borrowed);
                await ready;
                console.log(name);
            }
        "#,
    );
    assert!(errors.is_empty(), "unexpected errors: {errors:?}");
}

#[test]
fn releases_stored_borrows_after_branch_scope() {
    let errors = errors_for(
        r#"
            const main = (): void => {
                let name: string = "Ada";
                if (true) {
                    const borrowed: &string = &name;
                    console.log(borrowed);
                }
                name = "Grace";
            };
        "#,
    );
    assert!(errors.is_empty(), "unexpected errors: {errors:?}");
}

#[test]
fn rejects_stored_borrow_across_await() {
    let errors = errors_for(
        r#"
            async function main(ready: Promise<void>): Promise<void> {
                const name: string = "Ada";
                const borrowed: &string = &name;
                await ready;
                console.log(borrowed);
            }
        "#,
    );
    assert!(
        errors
            .iter()
            .any(|error| error.contains("borrow `borrowed` of `name` crosses `await`")),
        "expected async borrow crossing error, got {errors:?}"
    );
}

#[test]
fn rejects_reference_parameter_across_await() {
    let errors = errors_for(
        r#"
            async function main(name: &string, ready: Promise<void>): Promise<void> {
                await ready;
                console.log(name);
            }
        "#,
    );
    assert!(
        errors
            .iter()
            .any(|error| error.contains("borrow `name` of `name` crosses `await`")),
        "expected async reference parameter crossing error, got {errors:?}"
    );
}

#[test]
fn rejects_async_closure_capturing_reference_across_await() {
    let errors = errors_for(
        r#"
            const main = (ready: Promise<void>): void => {
                const name: string = "Ada";
                const borrowed: &string = &name;
                const run: () => Promise<void> = async (): Promise<void> => {
                    await ready;
                    console.log(borrowed);
                };
            };
        "#,
    );
    assert!(
        errors
            .iter()
            .any(|error| error.contains("borrow `borrowed` of `borrowed` crosses `await`")),
        "expected async closure capture crossing error, got {errors:?}"
    );
}

#[test]
fn accepts_owned_and_copy_values_across_await() {
    let errors = errors_for(
        r#"
            async function main(ready: Promise<void>): Promise<void> {
                const name: string = "Ada";
                const count: i32 = 1;
                await ready;
                console.log(name);
                console.log(count);
            }
        "#,
    );
    assert!(errors.is_empty(), "unexpected errors: {errors:?}");
}

#[test]
fn accepts_borrow_that_ends_before_await() {
    let errors = errors_for(
        r#"
            async function main(ready: Promise<void>): Promise<void> {
                const name: string = "Ada";
                if (true) {
                    const borrowed: &string = &name;
                    console.log(borrowed);
                }
                await ready;
                console.log(name);
            }
        "#,
    );
    assert!(errors.is_empty(), "unexpected errors: {errors:?}");
}

#[test]
fn rejects_use_after_conditional_move() {
    let errors = errors_for(
        r#"
            const main = (): void => {
                const name: string = "Ada";
                if (true) {
                    const moved: string = name;
                    console.log(moved);
                }
                console.log(name);
            };
        "#,
    );
    assert!(
        errors
            .iter()
            .any(|error| error.contains("use of moved value: `name`")),
        "expected conditional move error, got {errors:?}"
    );
}

#[test]
fn rejects_move_after_switch_branch_move() {
    let errors = errors_for(
        r#"
            const main = (): void => {
                const name: string = "Ada";
                switch (1) {
                    case 1: {
                        const moved: string = name;
                        console.log(moved);
                    }
                    default:
                        console.log("default");
                }
                console.log(name);
            };
        "#,
    );
    assert!(
        errors
            .iter()
            .any(|error| error.contains("use of moved value: `name`")),
        "expected switch branch move error, got {errors:?}"
    );
}

#[test]
fn rejects_use_after_move_across_switch_fallthrough() {
    let errors = errors_for(
        r#"
            const main = (): void => {
                const name: string = "Ada";
                switch (1) {
                    case 1: {
                        const moved: string = name;
                        console.log(moved);
                    }
                    case 2: {
                        console.log(name);
                        break;
                    }
                }
            };
        "#,
    );
    assert!(
        errors
            .iter()
            .any(|error| error.contains("use of moved value: `name`")),
        "expected fallthrough move error, got {errors:?}"
    );
}

#[test]
fn switch_break_prevents_a_false_fallthrough_move_error() {
    let errors = errors_for(
        r#"
            const main = (): void => {
                const name: string = "Ada";
                switch (1) {
                    case 1: {
                        const moved: string = name;
                        console.log(moved);
                        break;
                    }
                    case 2: {
                        console.log(name);
                        break;
                    }
                }
            };
        "#,
    );
    assert!(errors.is_empty(), "unexpected errors: {errors:?}");
}

// ── Closure capture tests ─────────────────────────────────────────────────────

#[test]
fn rejects_use_of_non_copy_after_escaping_closure_capture() {
    let errors = errors_for(
        r#"
            const main = (): void => {
                const label: string = "hello";
                const f: () => void = (): void => {
                    console.log(label);
                };
                console.log(label);
            };
        "#,
    );
    assert!(
        errors
            .iter()
            .any(|error| error.contains("use of moved value: `label`")),
        "expected move error for non-Copy capture, got {errors:?}"
    );
}

#[test]
fn accepts_copy_type_after_escaping_closure_capture() {
    let errors = errors_for(
        r#"
            const main = (): void => {
                const count: i32 = 42;
                const f: () => i32 = (): i32 => {
                    return count;
                };
                const again: i32 = count;
            };
        "#,
    );
    assert!(errors.is_empty(), "unexpected errors: {errors:?}");
}

#[test]
fn accepts_non_copy_capture_in_sync_array_callback() {
    let errors = errors_for(
        r#"
            const main = (): void => {
                const prefix: string = "item";
                const numbers: i32[] = [1, 2, 3];
                numbers.forEach((n: i32): void => {
                    console.log(prefix);
                });
                console.log(prefix);
            };
        "#,
    );
    assert!(
        errors.is_empty(),
        "sync callback must not move non-Copy captures: {errors:?}"
    );
}

#[test]
fn accepts_non_copy_capture_in_map_callback() {
    let errors = errors_for(
        r#"
            const main = (): void => {
                const suffix: string = "px";
                const values: i32[] = [1, 2, 3];
                const result: string[] = values.map((n: i32): string => {
                    return suffix;
                });
                console.log(suffix);
            };
        "#,
    );
    assert!(
        errors.is_empty(),
        "map callback must not move non-Copy captures: {errors:?}"
    );
}

#[test]
fn rejects_capture_of_already_moved_value_in_closure() {
    let errors = errors_for(
        r#"
            const main = (): void => {
                const name: string = "Ada";
                const moved: string = name;
                const f: () => void = (): void => {
                    console.log(name);
                };
            };
        "#,
    );
    assert!(
        errors
            .iter()
            .any(|error| error.contains("use of moved value: `name`")),
        "expected error capturing already-moved value, got {errors:?}"
    );
}

#[test]
fn allows_copy_type_capture_across_multiple_closures() {
    let errors = errors_for(
        r#"
            const main = (): void => {
                const x: i32 = 10;
                const add: (i32) => i32 = (n: i32): i32 => n + x;
                const mul: (i32) => i32 = (n: i32): i32 => n * x;
            };
        "#,
    );
    assert!(errors.is_empty(), "unexpected errors: {errors:?}");
}

#[test]
fn closure_body_can_use_captured_non_copy_value() {
    let errors = errors_for(
        r#"
            const main = (): void => {
                const greeting: string = "hello";
                const f: () => void = (): void => {
                    console.log(greeting);
                };
            };
        "#,
    );
    assert!(
        errors.is_empty(),
        "closure body should access captured value without errors: {errors:?}"
    );
}

#[test]
fn throw_inside_try_does_not_consume_catch_binding() {
    let errors = errors_for(
        r#"
            const main = (): void => {
                try {
                    throw "something went wrong";
                } catch (e: string) {
                    console.log(e);
                }
            };
        "#,
    );
    assert!(errors.is_empty(), "unexpected borrow errors: {errors:?}");
}

#[test]
fn finally_body_is_checked() {
    let errors = errors_for(
        r#"
            const main = (): void => {
                try {
                    throw "err";
                } catch (e: string) {
                    console.log(e);
                } finally {
                    console.log("cleanup");
                }
            };
        "#,
    );
    assert!(errors.is_empty(), "unexpected borrow errors: {errors:?}");
}

#[test]
fn tuple_of_copy_types_is_copy_not_moved() {
    // `[i32, i32]` is Copy (like Rust `(i32, i32)`): the source stays usable.
    let errors = errors_for(
        "const a: [i32, i32] = [1, 2]; const b: [i32, i32] = a; console.log(a[0]); console.log(b[0]);",
    );
    assert!(errors.is_empty(), "unexpected borrow errors: {errors:?}");
}

#[test]
fn tuple_with_non_copy_element_moves() {
    // A tuple containing a `string` moves; using it after the move is an error.
    let errors = errors_for(
        "const a: [i32, string] = [1, \"x\"]; const b: [i32, string] = a; console.log(a[1]);",
    );
    assert!(
        errors
            .iter()
            .any(|error| error.contains("use of moved value")),
        "expected a move error, got: {errors:?}"
    );
}

#[test]
fn result_propagation_moves_non_copy_source() {
    let errors = errors_for(
        "function load(): Result<string, string> { return \"value\"; } function main(): Result<string, string> { const result: Result<string, string> = load(); const value: string = result?; console.log(result); return value; }",
    );
    assert!(
        errors
            .iter()
            .any(|error| error.contains("use of moved value: `result`")),
        "expected Result propagation to move its source, got: {errors:?}"
    );
}

#[test]
fn result_match_moves_non_copy_subject() {
    let errors = errors_for(
        "function load(): Result<string, string> { return \"value\"; } function main(): void { const result: Result<string, string> = load(); match (result) { value => { console.log(value); } error => { console.log(error); } } console.log(result); }",
    );
    assert!(
        errors
            .iter()
            .any(|error| error.contains("use of moved value: `result`")),
        "expected Result match to move its subject, got: {errors:?}"
    );
}

#[test]
fn returning_non_copy_result_moves_parameter() {
    let errors = errors_for(
        "function identity(result: Result<string, string>): Result<string, string> { return result; console.log(result); } function main(): void { const result: Result<string, string> = identity(\"value\"); console.log(result); }",
    );
    assert!(
        errors
            .iter()
            .any(|error| error.contains("use of moved value: `result`")),
        "expected returning Result to move its parameter, got: {errors:?}"
    );
}

#[test]
fn call_returning_a_function_stays_callable_without_an_annotation() {
    // `const add5 = makeAdder(5)` used to be rejected as "not callable": the
    // binding inferred no function type from the call, so invoking it failed.
    let errors = errors_for(
        "const makeAdder = (base: i32): (value: i32) => i32 => { return (value: i32): i32 => base + value; };\
         const main = (): void => { const add5 = makeAdder(5); console.log(add5(3)); };",
    );
    assert!(errors.is_empty(), "unexpected errors: {errors:?}");
}

#[test]
fn call_returning_a_non_function_is_still_not_callable() {
    let errors = errors_for(
        "const getNumber = (): i32 => 7;\
         const main = (): void => { const value = getNumber(); console.log(value(3)); };",
    );
    assert!(
        errors.iter().any(|error| error.contains("is not callable")),
        "expected a not-callable error, got: {errors:?}"
    );
}

#[test]
fn native_promise_static_methods_are_not_treated_as_undeclared_variables() {
    let errors = errors_for(
        "async function main(): Promise<void> { const failure: Error = { message: \"boom\" }; await Promise.reject(failure); }",
    );
    assert!(errors.is_empty(), "unexpected errors: {errors:?}");
}

#[test]
fn chained_comparison_reads_a_non_copy_middle_term_only_once() {
    // `b` (a non-Copy `string`) takes part in both `a === b` and `b === c`.
    // Codegen emits it exactly once and reuses the value for both
    // comparisons, so the borrow checker must not treat the second use as a
    // read-after-move just because `b` appears twice in the chain.
    let errors = errors_for(
        "const main = (): void => { \
            const a: string = \"x\"; \
            const b: string = \"x\"; \
            const c: string = \"x\"; \
            console.log(a === b === c); \
            console.log(b); \
        };",
    );
    assert!(errors.is_empty(), "unexpected errors: {errors:?}");
}
