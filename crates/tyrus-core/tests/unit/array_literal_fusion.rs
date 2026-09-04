use super::*;
use crate::lexer;
use crate::parser::Parser;

/// The elements of the first `let` array in `main` after fusion, rendered as
/// source-ish text, or `None` when the declaration is not an array literal.
fn fused_elements(source: &str) -> Vec<String> {
    let tokens = lexer::lex(source).expect("lexes");
    let mut program = Parser::new(tokens).parse_program().expect("parses");
    fuse(&mut program);

    let body = program
        .items
        .iter()
        .find_map(|item| match item {
            Item::FnDecl { body, .. } => Some(body),
            _ => None,
        })
        .expect("a function declaration");

    for stmt in body {
        let StmtKind::VarDecl {
            value: Some(value), ..
        } = stmt.kind()
        else {
            continue;
        };
        if let ExprKind::ArrayLit(values) = value.kind() {
            return values.iter().map(render).collect();
        }
    }
    Vec::new()
}

/// How many `push` statements survive in the first function's top-level block.
fn surviving_pushes(source: &str) -> usize {
    let tokens = lexer::lex(source).expect("lexes");
    let mut program = Parser::new(tokens).parse_program().expect("parses");
    fuse(&mut program);

    let body = program
        .items
        .iter()
        .find_map(|item| match item {
            Item::FnDecl { body, .. } => Some(body),
            _ => None,
        })
        .expect("a function declaration");

    body.iter()
        .filter(|stmt| {
            matches!(
                stmt.kind(),
                StmtKind::Expr(Expr {
                    kind: ExprKind::MethodCall { method, .. },
                    ..
                }) if method == "push"
            )
        })
        .count()
}

/// Just enough of an expression to tell the test cases apart.
fn render(expr: &Expr) -> String {
    match expr.kind() {
        ExprKind::IntLit(value) => value.to_string(),
        ExprKind::Ident(name) => name.clone(),
        ExprKind::BinOp { left, right, .. } => format!("{}+{}", render(left), render(right)),
        ExprKind::FnCall { callee, .. } => format!("{callee}()"),
        ExprKind::IndexAccess { object, .. } => format!("{}[]", render(object)),
        other => format!("{other:?}"),
    }
}

#[test]
fn fuses_a_straight_run_of_pushes_into_the_literal() {
    // The shape the whole pass exists for, and the one measured at 12.7x.
    let source = r#"
        const main = (): void => {
            let values: i32[] = [];
            values.push(1);
            values.push(2);
            values.push(3);
            console.log(values[0]);
        };
    "#;
    assert_eq!(fused_elements(source), vec!["1", "2", "3"]);
    assert_eq!(surviving_pushes(source), 0);
}

#[test]
fn fuses_only_the_run_that_touches_the_declaration() {
    // A statement between the declaration and a `push` ends the run: the
    // element expressions may only move ahead of statements that cannot have
    // observed the array, and the safest reading of that is "none at all".
    let source = r#"
        const main = (): void => {
            let values: i32[] = [];
            values.push(1);
            console.log(values[0]);
            values.push(2);
        };
    "#;
    assert_eq!(fused_elements(source), vec!["1"]);
    assert_eq!(surviving_pushes(source), 1);
}

#[test]
fn refuses_an_element_that_reads_the_array() {
    // `values.push(values[0])` reads the array being built. Moving that read
    // into the literal would read an array that does not exist yet — this is
    // the case the exhaustive mention walk exists to catch.
    let source = r#"
        const main = (): void => {
            let values: i32[] = [];
            values.push(1);
            values.push(values[0]);
        };
    "#;
    assert_eq!(fused_elements(source), vec!["1"]);
    assert_eq!(surviving_pushes(source), 1);
}

#[test]
fn refuses_an_element_that_reads_the_array_from_inside_a_closure() {
    // The same read, hidden one level down. A walker that stopped at the
    // closure boundary would fuse this.
    let source = r#"
        const main = (): void => {
            let values: i32[] = [];
            values.push(later((): i32 => values[0]));
        };
    "#;
    assert_eq!(fused_elements(source), Vec::<String>::new());
    assert_eq!(surviving_pushes(source), 1);
}

#[test]
fn refuses_a_non_copy_element_type() {
    // A `string` element makes this a question about who owns the buffer on
    // each of the two paths. Out of scope on purpose.
    let source = r#"
        const main = (): void => {
            let values: string[] = [];
            values.push("a");
            values.push("b");
        };
    "#;
    assert_eq!(fused_elements(source), Vec::<String>::new());
    assert_eq!(surviving_pushes(source), 2);
}

#[test]
fn refuses_a_spread_element() {
    // A spread pushes an unknown number of elements, so it is not one literal
    // element and the rewrite would change the array's length.
    let source = r#"
        const main = (): void => {
            let values: i32[] = [];
            values.push(...other);
        };
    "#;
    assert_eq!(fused_elements(source), Vec::<String>::new());
    assert_eq!(surviving_pushes(source), 1);
}

#[test]
fn refuses_a_declaration_that_is_not_empty() {
    // Only a fresh empty array is fused; appending to an array that already has
    // elements is a different rewrite and is not attempted.
    let source = r#"
        const main = (): void => {
            let values: i32[] = [9];
            values.push(1);
        };
    "#;
    assert_eq!(fused_elements(source), vec!["9"]);
    assert_eq!(surviving_pushes(source), 1);
}

#[test]
fn refuses_a_push_onto_a_different_array() {
    let source = r#"
        const main = (): void => {
            let values: i32[] = [];
            other.push(1);
        };
    "#;
    assert_eq!(fused_elements(source), Vec::<String>::new());
    assert_eq!(surviving_pushes(source), 1);
}

#[test]
fn fuses_inside_a_nested_block() {
    // Reaching blocks held by expressions — a loop body here — is what the
    // traversal is for.
    let source = r#"
        const main = (): void => {
            let round: i32 = 0;
            while (round < 2) {
                let values: i32[] = [];
                values.push(round);
                values.push(round + 1);
                console.log(values[0]);
                round = round + 1;
            }
        };
    "#;
    let tokens = lexer::lex(source).expect("lexes");
    let mut program = Parser::new(tokens).parse_program().expect("parses");
    fuse(&mut program);
    let rendered = format!("{:?}", program.items);
    assert!(
        !rendered.contains("\"push\""),
        "expected the nested block's pushes to be fused"
    );
}
