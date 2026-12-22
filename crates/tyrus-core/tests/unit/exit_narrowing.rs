use super::ExitNarrowing;
use crate::ast::{ExprKind, Item, Stmt, StmtKind};
use crate::parser::Parser;

fn body(source: &str) -> Vec<Stmt> {
    let program = Parser::from_source(source)
        .expect("lexes")
        .parse_program()
        .expect("parses");
    program
        .items
        .iter()
        .find_map(|item| match item {
            Item::FnDecl { body, .. } => Some(body.clone()),
            _ => None,
        })
        .expect("function exists")
}

/// What the first `if` of the function settles for the rest of its block.
fn after_first_if(statements: &str) -> Option<bool> {
    let body = body(&format!(
        "const run = (value: string | i32): void => {{ {statements} }};"
    ));
    let mut narrowing = ExitNarrowing::default();
    narrowing.learn(&[], &body);
    body.iter()
        .find_map(|statement| match statement.kind() {
            StmtKind::Expr(expr) if matches!(expr.kind(), ExprKind::If { .. }) => Some(expr.span),
            _ => None,
        })
        .and_then(|span| narrowing.after(span))
}

#[test]
fn a_branch_that_leaves_settles_the_condition_for_the_rest() {
    let test = "typeof value === \"string\"";
    assert_eq!(
        after_first_if(&format!("if ({test}) {{ return; }} print(value);")),
        Some(false)
    );
    assert_eq!(
        after_first_if(&format!(
            "if ({test}) {{ print(1); }} else {{ process.exit(1); }} print(value);"
        )),
        Some(true)
    );
    assert_eq!(
        after_first_if(&format!("if ({test}) {{ print(1); }} print(value);")),
        None
    );
}

#[test]
fn a_binding_that_may_be_assigned_later_settles_nothing() {
    let test = "if (typeof value === \"string\") { return; }";
    for later in [
        "value = 3;",
        "while (true) { value = 3; }",
        "const change = (): void => { value = 3; }; change();",
        "alter(&mut value);",
    ] {
        assert_eq!(after_first_if(&format!("{test} {later}")), None, "{later}");
    }
    assert_eq!(
        after_first_if(&format!(
            "const change = (): void => {{ value = \"a\"; }}; {test} change(); print(value);"
        )),
        None
    );
}

#[test]
fn every_statement_after_the_exit_knows_the_condition() {
    let body = body(
        "const run = (value: string | i32): void => { if (typeof value === \"string\") { return; } while (true) { print(value); } };",
    );
    let mut narrowing = ExitNarrowing::default();
    narrowing.learn(&[], &body);
    assert!(narrowing.within(body[0].span).is_none());
    let known = narrowing.within(body[1].span).expect("the loop knows");
    assert_eq!((known.len(), known[0].holds), (1, false));
    let StmtKind::While { body: inner, .. } = body[1].kind() else {
        panic!("expected the loop");
    };
    assert!(narrowing.within(inner[0].span).is_some());
}

#[test]
fn both_sides_of_a_compound_condition_are_settled() {
    let body = body(
        "const run = (a: i32?, b: string?): void => { if (!a || !b) { return; } print(a); if (a > 1 && b) { print(b); } };",
    );
    let mut narrowing = ExitNarrowing::default();
    narrowing.learn(&[], &body);
    let known = narrowing.within(body[1].span).expect("both are present");
    assert_eq!(known.len(), 2);
    let StmtKind::Expr(branch) = body[2].kind() else {
        panic!("expected the second `if`");
    };
    let ExprKind::If { then_block, .. } = branch.kind() else {
        panic!("expected the second `if`");
    };
    let known = narrowing
        .within(then_block[0].span)
        .expect("the branch knows");
    assert_eq!(known.len(), 4);
}

#[test]
fn writing_a_field_leaves_the_binding_present() {
    assert_eq!(
        after_first_if("if (!value) { return; } value.n = 3; print(value);"),
        Some(false)
    );
    assert_eq!(
        after_first_if("if (value.kind === \"a\") { return; } value.kind = \"a\"; print(value);"),
        None
    );
}

#[test]
fn only_the_fields_of_a_binding_that_may_change_are_changeable() {
    let body = body(
        "const run = (given: Point): void => { let own: Point = given; if (own.x) { print(1); } if (given.x) { print(2); } };",
    );
    let mut narrowing = ExitNarrowing::default();
    narrowing.learn(&[], &body);
    let tested = |statement: &Stmt| match statement.kind() {
        StmtKind::Expr(expr) => match expr.kind() {
            ExprKind::If { cond, .. } => cond.span,
            _ => panic!("expected an `if`"),
        },
        _ => panic!("expected an `if`"),
    };
    assert!(narrowing.is_changeable(tested(&body[1])));
    assert!(!narrowing.is_changeable(tested(&body[2])));
}
