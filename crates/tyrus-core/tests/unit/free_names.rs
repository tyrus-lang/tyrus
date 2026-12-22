use super::closure_free_names;
use crate::ast::{ExprKind, Item, StmtKind};

/// The names the closure bound to `f` in `main` takes from outside, sorted.
fn taken_by(closure: &str) -> Vec<String> {
    let source = format!("const main = (): void => {{ const f = {closure}; }};\n");
    let program = crate::parser::Parser::from_source(&source)
        .unwrap()
        .parse_program()
        .unwrap();
    let Some(Item::FnDecl { body, .. }) = program.items.first() else {
        panic!("expected a function");
    };
    let StmtKind::VarDecl {
        value: Some(value), ..
    } = body[0].kind()
    else {
        panic!("expected a binding");
    };
    let ExprKind::ArrowFn { params, body, .. } = value.kind() else {
        panic!("expected a closure");
    };
    let mut names = closure_free_names(params, body)
        .into_iter()
        .collect::<Vec<_>>();
    names.sort();
    names
}

#[test]
fn an_inner_closure_takes_through_the_one_around_it() {
    assert_eq!(taken_by("(b) => { return (c) => a + b + c; }"), ["a"]);
    assert_eq!(
        taken_by("() => { return () => { return () => a.b + f(c); }; }"),
        ["a", "c", "f"]
    );
}

#[test]
fn a_name_declared_in_an_inner_scope_is_not_taken() {
    for closure in [
        "() => { for (const x of xs) { print(x); } }",
        "() => { for (let x = 0; x < xs.length; x += 1) { print(x); } }",
        "() => { if (xs.length > 0) { const x = 1; print(x); } }",
        "() => { try { xs.pop(); } catch (x) { print(x); } }",
        "() => { match (xs) { [x] => { print(x); } _ => {} } }",
        "() => { xs.forEach((x) => print(x)); }",
        "() => { const x = xs; print(x); }",
    ] {
        let names = taken_by(closure);
        assert!(names.contains(&"xs".to_string()), "{closure}: {names:?}");
        assert!(!names.contains(&"x".to_string()), "{closure}: {names:?}");
    }
}

#[test]
fn a_name_read_outside_the_scope_that_shadows_it_is_taken() {
    assert_eq!(
        taken_by("() => { for (const x of xs) { f(x); } f(x); }"),
        ["f", "x", "xs"]
    );
    assert_eq!(taken_by("() => { if (c) { x = 1; } }"), ["c", "x"]);
}

#[test]
fn a_component_and_what_its_attributes_read_are_taken() {
    assert_eq!(
        taken_by("() => { return <Badge label={text} onClick={() => save(id)}>{count}</Badge>; }"),
        ["Badge", "count", "id", "save", "text"]
    );
}
