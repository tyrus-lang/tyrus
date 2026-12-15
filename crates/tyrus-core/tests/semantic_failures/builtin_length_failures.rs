use tyrus_core::parser::Parser;
use tyrus_core::type_checker::{CheckDiagnostic, TypeChecker};

fn assignment_diagnostics(source: &str) -> Vec<CheckDiagnostic> {
    let program = Parser::from_source(source)
        .unwrap()
        .parse_program()
        .unwrap();
    TypeChecker::new()
        .check_program(&program)
        .into_iter()
        .filter(|diagnostic| diagnostic.code == "E2542")
        .collect()
}

#[test]
fn assigning_the_length_of_an_array_points_to_splice() {
    let source = "interface Row {\n    id: i32;\n    name: string;\n}\nconst main = (): void => {\n    let rows: Row[] = [{ id: 1, name: \"a\" }];\n    rows.length = 0;\n    print(rows.length);\n};\n";
    let diagnostics = assignment_diagnostics(source);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    let diagnostic = &diagnostics[0];
    assert_eq!(
        diagnostic.message,
        "cannot assign to readonly property `length` of an array"
    );
    let span = diagnostic.span.expect("the assignment has a range");
    assert_eq!(&source[span.start..span.end], "rows.length = 0;");
    assert_eq!(
        diagnostic.help,
        vec!["an array has no empty slots, so `length` follows its elements; to remove the elements from index `n` on, call `rows.splice(n)`".to_string()]
    );
}

#[test]
fn assigning_builtin_sizes_is_rejected_for_every_owner() {
    let source = "const main = (): void => {\n    let numbers: i32[] = [1, 2, 3];\n    numbers.capacity = 1;\n    let text = \"abc\";\n    text.length = 1;\n    let pair: [i32, i32] = [1, 2];\n    pair.length = 1;\n};\n";
    let messages = assignment_diagnostics(source)
        .into_iter()
        .map(|diagnostic| diagnostic.message)
        .collect::<Vec<_>>();
    assert_eq!(
        messages,
        vec![
            "cannot assign to readonly property `capacity` of an array".to_string(),
            "cannot assign to readonly property `length` of a `string`".to_string(),
            "cannot assign to readonly property `length` of a tuple".to_string(),
        ]
    );
}
