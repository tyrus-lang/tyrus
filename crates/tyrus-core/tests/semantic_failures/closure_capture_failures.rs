#[test]
fn a_capture_from_two_functions_out_explains_how_to_bring_it_closer() {
    let source = "const triple = (a: i32): (i32) => (i32) => i32 => {\n    return (b: i32): (i32) => i32 => {\n        return (c: i32): i32 => a + b + c;\n    };\n};\n";
    let program = tyrus_core::parser::Parser::from_source(source)
        .unwrap()
        .parse_program()
        .unwrap();
    let diagnostics: Vec<_> = tyrus_core::type_checker::TypeChecker::new()
        .check_program(&program)
        .into_iter()
        .filter(|diagnostic| diagnostic.code == "E0435")
        .collect();
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(
        diagnostics[0].help,
        vec!["read `a` into a binding of the function directly around this closure, such as `const own = a.copy();` for a value that is not Copy, and capture that binding instead".to_string()]
    );
}
