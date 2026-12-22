fn analyzed_errors(source: &str) -> Vec<tyrus_core::analysis::AnalysisDiagnostic> {
    tyrus_core::analysis::analyze(source)
        .diagnostics
        .into_iter()
        .filter(|diagnostic| diagnostic.code.starts_with('E'))
        .collect()
}

#[test]
fn a_try_on_a_promise_of_a_result_suggests_awaiting_first() {
    let source = "const load = async (): Promise<Result<i32, string>> => {\n    return Ok(1);\n};\n\nconst next = async (): Promise<Result<i32, string>> => {\n    const value = await (load()?);\n    return Ok(value);\n};\n\nconst main = async (): Promise<void> => {\n    const result = await next();\n};\n";
    let errors = analyzed_errors(source);
    let error = errors
        .iter()
        .find(|error| error.code == "E3076")
        .unwrap_or_else(|| panic!("expected E3076: {errors:#?}"));
    assert_eq!(&source[error.range.clone()], "load");
    assert_eq!(
        error.help,
        vec!["await the promise before propagating its result: `await load(...)?` awaits first, then applies `?` to the `Result`".to_string()]
    );
}

#[test]
fn an_awaited_value_the_frame_cannot_hold_is_reported_at_the_await() {
    let source = "import { Deque } from \"tyrus:algorithm\";\ninterface Line { waiting: Deque<string>; }\nconst make = async (): Promise<Line> => {\n    return { waiting: Deque<string>() };\n};\n\nconst consume = (value: Line): void => {\n    print(\"used\");\n};\n\nconst main = async (): Promise<void> => {\n    consume(await make());\n    consume(await make());\n};\n";
    let errors = analyzed_errors(source);
    let frame_errors: Vec<_> = errors
        .iter()
        .filter(|error| error.code == "E3088")
        .collect();
    assert_eq!(frame_errors.len(), 2, "{errors:#?}");
    for error in frame_errors {
        assert_eq!(
            error.message,
            "the result of this `await` has type `Line`, which requires owned frame storage that is not implemented yet"
        );
        assert_eq!(&source[error.range.clone()], "await make()");
        assert!(!error.message.contains('#'), "{}", error.message);
    }
}

#[test]
fn an_async_local_whose_type_did_not_resolve_is_not_blamed_on_the_frame() {
    let source = "const load = async (): Promise<i32> => {\n    return 1;\n};\n\nconst next = async (): Promise<Result<i32, string>> => {\n    const value = (await load())?;\n    await load();\n    return Ok(1);\n};\n\nconst main = async (): Promise<void> => {\n    const result = await next();\n};\n";
    let codes: Vec<String> = analyzed_errors(source)
        .into_iter()
        .map(|error| error.code)
        .collect();
    assert!(codes.contains(&"E3076".to_string()), "{codes:?}");
    assert!(!codes.contains(&"E3088".to_string()), "{codes:?}");
}
