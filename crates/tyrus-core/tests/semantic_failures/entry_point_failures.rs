use tyrus_core::parser::Parser;
use tyrus_core::type_checker::TypeChecker;

fn entry_diagnostics(source: &str) -> Vec<tyrus_core::type_checker::CheckDiagnostic> {
    let program = Parser::from_source(source)
        .unwrap()
        .parse_program()
        .unwrap();
    let mut checker = TypeChecker::new();
    checker.set_entry_point(true);
    checker.check_program(&program)
}

#[test]
fn rejects_a_top_level_call_to_the_entry_point_at_the_call() {
    for (source, call) in [
        (
            "const main = (): void => { console.log(1); };\nmain();\n",
            "main()",
        ),
        (
            "const main = async (): Promise<void> => { console.log(1); };\nawait main();\n",
            "await main()",
        ),
    ] {
        let diagnostics = entry_diagnostics(source);
        let diagnostic = diagnostics
            .iter()
            .find(|diagnostic| diagnostic.code == "E3314")
            .unwrap_or_else(|| panic!("`{source}` must report E3314, got: {diagnostics:?}"));
        let span = diagnostic.span.expect("E3314 must carry the call's span");
        assert_eq!(&source[span.start..span.end], call);
        assert_eq!(
            diagnostic.help,
            vec!["remove the top-level `main()` call".to_string()]
        );
    }
}

#[test]
fn top_level_declarations_after_main_are_not_calls_to_it() {
    let diagnostics = entry_diagnostics(
        "const main = (): void => { console.log(GREETING); };\nconst GREETING: string = \"hello\";\n",
    );
    assert!(diagnostics.is_empty(), "got: {diagnostics:?}");
}
