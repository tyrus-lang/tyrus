use super::*;
use crate::lexer::Token;
use crate::parser::Parser;
use logos::Logos;

fn warnings_for(source: &str) -> Vec<String> {
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert!(checker.check_program(&program).is_empty());
    checker.warnings().to_vec()
}

fn errors_for(source: &str) -> Vec<String> {
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    BorrowChecker::new().check_program(&program)
}

#[test]
fn narrows_optional_after_not_null_check() {
    let warnings = warnings_for(
        "const show = (value: string?): void => { if (value !== null) { console.log(value!); } };",
    );
    assert!(warnings.is_empty());
}

#[test]
fn narrows_optional_in_else_after_null_check() {
    let warnings = warnings_for(
        "const show = (value: string?): void => { if (value === null) { return; } else { console.log(value!); } };",
    );
    assert!(warnings.is_empty());
}

#[test]
fn warns_without_null_narrowing() {
    let warnings = warnings_for("const show = (value: string?): void => { console.log(value!); };");
    assert_eq!(warnings.len(), 1);
}

#[test]
fn assignment_invalidates_null_narrowing() {
    let warnings = warnings_for(
        "const show = (mut value: string?): void => { if (value !== null) { value = null; console.log(value!); } };",
    );
    assert_eq!(warnings.len(), 1);
}

#[test]
fn accepts_copy_capture_in_arrow_function_value() {
    let errors = errors_for(
        "const main = (): void => { const offset: i32 = 1; const add: (i32) => i32 = (value: i32): i32 => value + offset; };",
    );
    assert!(errors.is_empty(), "unexpected errors: {errors:?}");
}

#[test]
fn rejects_mismatched_arrow_function_type() {
    let errors = errors_for(
        "const main = (): void => { const convert: (i32) => bool = (value: i32): i32 => value; };",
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
