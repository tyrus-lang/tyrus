use super::super::*;
use crate::parser::Parser;

fn refusals(source: &str) -> Vec<CheckDiagnostic> {
    let program = Parser::from_source(source)
        .unwrap()
        .parse_program()
        .unwrap();
    TypeChecker::new()
        .check_program(&program)
        .into_iter()
        .filter(|diagnostic| diagnostic.code == "E0277")
        .collect()
}

fn refused_text<'a>(source: &'a str, diagnostic: &CheckDiagnostic) -> &'a str {
    let span = diagnostic.span.expect("the refusal points at the argument");
    &source[span.start..span.end]
}

const TYPES: &str = "enum Event { Key(i32), Quit }\n\
     enum Level { Low, High }\n\
     interface Inner { event: Event }\n\
     interface Outer { id: i32, inner: Inner[] }\n\
     interface Node { value: i32, children: Node[], label?: string }\n\
     interface Action { run: () => void }\n";

#[test]
fn what_is_made_of_text_and_numbers_is_written() {
    let source = format!(
        "{TYPES}function show(node: Node, level: Level, pair: [i32, string], either: i32 | string, pattern: Regex): void {{\n\
             print(node, level, pair, either, pattern, [node], [1.5], [level]);\n\
             console.log(node);\n\
         }}"
    );
    assert!(refusals(&source).is_empty(), "{:#?}", refusals(&source));
}

#[test]
fn a_field_without_text_is_named_with_the_path_to_it() {
    let source = format!("{TYPES}function show(outer: Outer): void {{ print(1, outer); }}");
    let found = refusals(&source);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(refused_text(&source, &found[0]), "outer");
    assert_eq!(found[0].message, "`print` does not support type `Outer`");
    assert_eq!(
        found[0].help,
        [
            "the field `inner` of `Outer` is `Inner[]`, which has no text form; print the fields you want to see",
            "the field `event` of `Inner` is `Event`, which has no text form; print the fields you want to see",
            "a variant of `Event` carries values: `match` it and print the parts you want to see",
        ]
    );
}

#[test]
fn functions_and_absent_values_are_refused_where_they_are_written() {
    let source = format!(
        "{TYPES}function show(action: Action, name: string?): void {{\n    printError(action);\n    console.warn(name);\n}}"
    );
    let found = refusals(&source);
    assert_eq!(
        found
            .iter()
            .map(|diagnostic| refused_text(&source, diagnostic))
            .collect::<Vec<_>>(),
        ["action", "name"]
    );
    assert_eq!(
        found[1].help,
        ["say what to write when it is absent, as in `value ?? \"none\"`"]
    );
}

#[test]
fn a_literal_without_a_type_asks_for_a_binding() {
    let source = "function main(): void { print({ a: 1 }); print([]); }";
    let found = refusals(source);
    assert_eq!(
        found
            .iter()
            .map(|diagnostic| refused_text(source, diagnostic))
            .collect::<Vec<_>>(),
        ["{ a: 1 }", "[]"]
    );
}

#[test]
fn a_template_takes_one_value_at_a_time() {
    let source = format!(
        "{TYPES}function show(node: Node, pair: [i32, string], items: i32[], level: Level, either: i32 | string): string {{\n\
             return `${{node}} ${{pair}} ${{items}} ${{level}} ${{either}}`;\n\
         }}"
    );
    let found = refusals(&source);
    assert_eq!(
        found
            .iter()
            .map(|diagnostic| refused_text(&source, diagnostic))
            .collect::<Vec<_>>(),
        ["node", "pair", "items"]
    );
    assert_eq!(
        found[2].help,
        ["join its elements, as in `values.join(\", \")`"]
    );
}
