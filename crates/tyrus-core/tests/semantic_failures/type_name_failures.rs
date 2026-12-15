use tyrus_core::parser::Parser;
use tyrus_core::type_checker::TypeChecker;

#[test]
fn the_any_type_explains_that_values_are_always_checked() {
    let source = "const describe = (value: any): string => {\n    return \"x\";\n};\n";
    let program = Parser::from_source(source)
        .unwrap()
        .parse_program()
        .unwrap();
    let diagnostics = TypeChecker::new().check_program(&program);
    let diagnostic = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E0412")
        .unwrap_or_else(|| panic!("`any` must report E0412, got: {diagnostics:?}"));
    assert_eq!(diagnostic.message, "cannot find type `any` in this scope");
    assert!(diagnostic.span.is_some());
    assert_eq!(diagnostic.help.len(), 1);
    assert!(diagnostic.help[0].contains("use `unknown` and narrow it"));
}
