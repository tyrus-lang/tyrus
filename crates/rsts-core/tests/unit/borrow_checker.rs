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
