use tyrus_core::parser::Parser;
use tyrus_core::span::Span;
use tyrus_core::type_checker::{CheckSeverity, TypeChecker};

#[test]
fn reports_precise_jsx_accessibility_diagnostics_and_help() {
    let source = r#"const view = <div aria-labelledby="missing" onClick={() => 1} />;"#;
    let program = Parser::from_source(source)
        .unwrap()
        .parse_program()
        .unwrap();
    let diagnostics = TypeChecker::new().check_program(&program);
    let accessibility = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code == "E3313")
        .collect::<Vec<_>>();
    let missing_reference = accessibility
        .iter()
        .find(|diagnostic| diagnostic.message.contains("missing id"))
        .expect("expected a missing aria-labelledby target diagnostic");
    assert_eq!(missing_reference.severity, CheckSeverity::Warning);
    let reference_span = source.find("aria-labelledby").unwrap();
    assert_eq!(
        missing_reference.span,
        Some(Span::new(
            reference_span,
            reference_span + "aria-labelledby=\"missing\"".len()
        ))
    );
    assert!(
        missing_reference
            .help
            .iter()
            .any(|help| help.contains("id=\"missing\""))
    );

    let keyboard_handler = accessibility
        .iter()
        .find(|diagnostic| diagnostic.message.contains("keyboard"))
        .expect("expected a missing keyboard interaction diagnostic");
    let handler_span = source.find("onClick").unwrap();
    assert_eq!(
        keyboard_handler.span,
        Some(Span::new(
            handler_span,
            handler_span + "onClick={() => 1}".len()
        ))
    );
    assert!(
        keyboard_handler
            .help
            .iter()
            .any(|help| help.contains("<button>"))
    );
}

#[test]
fn accepts_labelled_controls_and_keyboard_accessible_native_buttons() {
    let source = r#"const view = <div><label for="query">Search</label><input id="query" /><button onClick={() => 1}>Go</button></div>;"#;
    let program = Parser::from_source(source)
        .unwrap()
        .parse_program()
        .unwrap();
    let diagnostics = TypeChecker::new().check_program(&program);
    assert!(
        diagnostics
            .iter()
            .all(|diagnostic| diagnostic.code != "E3313"),
        "labelled controls and native buttons should not produce accessibility warnings: {diagnostics:?}"
    );
}

#[test]
fn checks_fragments_and_resolves_references_between_sibling_elements() {
    let source = r#"const view = <><input id="query" /><label for="query">Search</label><button aria-controls="panel" onClick={() => 1}>Open</button><section id="panel" /></>;"#;
    let program = Parser::from_source(source)
        .unwrap()
        .parse_program()
        .unwrap();
    let diagnostics = TypeChecker::new().check_program(&program);
    let accessibility = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code == "E3313")
        .collect::<Vec<_>>();
    assert_eq!(accessibility.len(), 0, "{accessibility:#?}");
}

#[test]
fn rejects_labels_pointing_to_non_labelable_elements() {
    let source = r#"const view = <div><label for="target">Name</label><div id="target">Value</div><input /></div>;"#;
    let program = Parser::from_source(source)
        .unwrap()
        .parse_program()
        .unwrap();
    let diagnostics = TypeChecker::new().check_program(&program);
    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "E3313" && diagnostic.message.contains("label for=\"target\"")
        }),
        "expected the label association warning: {diagnostics:#?}"
    );
    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "E3313" && diagnostic.message.contains("<input>")),
        "expected the unlabeled input warning: {diagnostics:#?}"
    );
}
