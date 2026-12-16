use super::*;
use crate::lexer;
use crate::parser::Parser;

fn parse(source: &str) -> Program {
    let tokens = lexer::lex(source).expect("lexes");
    Parser::new(tokens).parse_program().expect("parses")
}

fn owned_names(source: &str) -> Vec<String> {
    let mut names = analyze(&parse(source)).names().to_vec();
    names.sort();
    names
}

fn in_main(body: &str) -> String {
    format!("const main = (): void => {{ {body} }};")
}

fn iteration(body: &str) -> Option<IterationChange> {
    analyze(&parse(&in_main(body)))
        .iterations
        .values()
        .copied()
        .max()
}

#[test]
fn an_element_of_an_unchanged_array_stays_an_alias() {
    assert!(
        owned_names(&in_main(
            "let rows: string[] = [\"a\"]; rows.push(\"b\"); const row = rows[0]; print(row);"
        ))
        .iter()
        .all(|name| name != "row")
    );
}

#[test]
fn an_element_read_before_its_array_changes_is_owned() {
    for change in [
        "rows[0] = \"b\";",
        "rows = [];",
        "rows.pop();",
        "take(&mut rows);",
        "if (ready) { rows.pop(); }",
        "const taken = rows;",
        "__tyrus_memory_drop(rows);",
    ] {
        let names = owned_names(&in_main(&format!(
            "const row = rows[0]; {change} print(row);"
        )));
        assert_eq!(names, ["row"], "{change}");
    }
}

#[test]
fn a_change_through_a_field_reaches_the_root_binding() {
    assert_eq!(
        owned_names(&in_main(
            "const item = box.items[0]; box.items = []; print(item);"
        )),
        ["item"]
    );
}

#[test]
fn a_binding_that_is_itself_changed_is_owned() {
    assert_eq!(
        owned_names(&in_main("let row = rows[0]; row.push(1); print(row);")),
        ["row"]
    );
}

#[test]
fn a_change_that_runs_after_the_block_does_not_count() {
    assert!(
        owned_names(&in_main(
            "while (ready) { const row = rows[0]; print(row); } rows.pop();"
        ))
        .is_empty()
    );
}

#[test]
fn a_change_inside_a_closure_counts() {
    assert_eq!(
        owned_names(&in_main(
            "const row = rows[0]; run(() => { rows.pop(); }); print(row);"
        )),
        ["row"]
    );
}

#[test]
fn a_call_may_change_a_module_variable() {
    let source = |call: &str| {
        format!(
            "let rows: string[] = [\"a\"]; const main = (): void => {{ const row = rows[0]; {call} }};"
        )
    };
    assert!(owned_names(&source("reset();")).contains(&"row".to_string()));
    assert!(!owned_names(&source("")).contains(&"row".to_string()));
}

#[test]
fn a_destructured_source_is_followed_too() {
    assert_eq!(
        owned_names(&in_main(
            "const { name } = user; user = other; print(name);"
        )),
        ["name"]
    );
}

#[test]
fn a_loop_reports_the_strongest_change_to_its_iterable() {
    assert_eq!(iteration("for (const row of rows) { print(row); }"), None);
    assert_eq!(
        iteration("for (const row of rows) { rows[0] = \"b\"; }"),
        Some(IterationChange::Elements)
    );
    assert_eq!(
        iteration("for (const row of rows) { rows[0] = \"b\"; rows.push(row); }"),
        Some(IterationChange::Buffer)
    );
}
