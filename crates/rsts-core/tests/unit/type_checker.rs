use super::*;
use crate::lexer::Token;
use crate::parser::Parser;
use logos::Logos;

fn diagnostics(source: &str) -> Vec<CheckDiagnostic> {
    let tokens = Token::lexer(source).collect::<Result<Vec<_>, _>>().unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    TypeChecker::new().check_program(&program)
}

fn assert_error(source: &str, code: &str) {
    let diagnostics = diagnostics(source);
    assert!(
        diagnostics.iter().any(|diagnostic| diagnostic.code == code),
        "expected {code}, got {diagnostics:#?}"
    );
}

#[test]
fn accepts_well_typed_program() {
    let source = r#"
        const add = (left: i32, right: i32): i32 => left + right;
        const result: i32 = add(20, 22);
        console.log(result);
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn rejects_variable_type_mismatch() {
    assert_error("const age: i32 = \"twenty\";", "E0308");
}

#[test]
fn rejects_invalid_binary_operands() {
    assert_error("const result: bool = 10 + false;", "E0369");
}

#[test]
fn rejects_wrong_call_arity_and_argument_type() {
    let source = r#"
        const add = (a: i32, b: i32): i32 => a + b;
        add("10");
    "#;
    assert_error(source, "E0061");
    assert_error(source, "E0308");
}

#[test]
fn rejects_wrong_return_type() {
    assert_error("const greet = (): i32 => { return \"hello\"; };", "E0308");
}

#[test]
fn rejects_missing_return_path() {
    assert_error("const value = (): i32 => { const x: i32 = 1; };", "E0310");
}

#[test]
fn rejects_undeclared_identifier() {
    assert_error("missing();", "E0425");
}

#[test]
fn rejects_duplicate_declaration_in_scope() {
    assert_error(
        "const main = (): void => { const x: i32 = 1; const x: i32 = 2; };",
        "E0428",
    );
}

#[test]
fn accepts_for_of_over_array() {
    let source = r#"
        const main = (): void => {
            const values: i32[] = [1, 2, 3];
            let total: i32 = 0;
            for (const value of values) {
                total += value;
            }
            console.log(total);
        };
    "#;
    assert_eq!(diagnostics(source), Vec::<CheckDiagnostic>::new());
}

#[test]
fn rejects_for_of_over_non_array() {
    let source = r#"
        const main = (): void => {
            const value: i32 = 1;
            for (const item of value) {
                console.log(item);
            }
        };
    "#;
    assert_error(source, "E0308");
}
