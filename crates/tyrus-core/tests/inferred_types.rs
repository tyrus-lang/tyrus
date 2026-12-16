//! What the checker settles, or refuses, when a program leaves a type out.

fn uninferred_return(source: &str) -> tyrus_core::analysis::AnalysisDiagnostic {
    let analysis = tyrus_core::analysis::analyze(source);
    let mut found = analysis
        .diagnostics
        .into_iter()
        .filter(|diagnostic| diagnostic.code == "E0283")
        .collect::<Vec<_>>();
    assert_eq!(found.len(), 1, "{found:#?}");
    found.remove(0)
}

#[test]
fn a_returned_object_literal_needs_an_explicit_return_type() {
    let source = "interface Part { name: string; }\nconst main = (): void => {\n const make = (name: string) => ({ name: name });\n const again = make;\n print(again(\"a\").name);\n};\n";
    let diagnostic = uninferred_return(source);
    let returned = &source[diagnostic.range.clone()];
    assert!(returned.contains("name: name"), "{returned}");
    assert_eq!(
        diagnostic.help,
        vec!["annotate the return type as `: Part`".to_string()]
    );
    assert_eq!(
        &source[diagnostic.related[0].range.clone()],
        "(name: string)"
    );
}

#[test]
fn returns_that_disagree_are_reported_instead_of_becoming_void() {
    let source = "const pick = (flag: boolean) => {\n if (flag) { return \"a\"; }\n return 1;\n};\nconst other = pick;\n";
    let diagnostic = uninferred_return(source);
    assert_eq!(&source[diagnostic.range.clone()], "1");
    assert!(
        diagnostic.message.contains("`i32`") && diagnostic.message.contains("`string`"),
        "{}",
        diagnostic.message
    );
}

#[test]
fn a_value_beside_an_empty_return_suggests_an_optional() {
    let sync = "const find = (flag: boolean) => {\n if (flag) { return \"a\"; }\n return;\n};\n";
    assert_eq!(
        uninferred_return(sync).help,
        vec!["annotate the return type as `: string?`".to_string()]
    );
    let asynchronous = sync.replace("= (flag", "= async (flag");
    assert_eq!(
        uninferred_return(&asynchronous).help,
        vec!["annotate the return type as `: Promise<string?>`".to_string()]
    );
}

#[test]
fn the_initial_contents_of_a_collection_are_checked() {
    for (argument, source) in [
        ("\"abc\"", "const items = Set<i32>(\"abc\");\n"),
        ("[1, 2]", "const items = Map<string, i32>([1, 2]);\n"),
    ] {
        let analysis = tyrus_core::analysis::analyze(source);
        let diagnostic = analysis
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.code == "E0308")
            .unwrap_or_else(|| panic!("expected E0308: {:#?}", analysis.diagnostics));
        assert_eq!(&source[diagnostic.range.clone()], argument);
    }
}

#[test]
fn a_call_of_a_value_that_is_not_a_function_is_refused_once() {
    for source in [
        "const value = 5;\nconst main = (): void => { print(value(3)); };\n",
        "const seven = (): i32 => 7;\nconst main = (): void => { const value = seven(); print(value(3)); };\n",
        "const main = (): void => { for (const value of [1, 2]) { print(value(3)); } };\n",
    ] {
        let analysis = tyrus_core::analysis::analyze(source);
        let refused = analysis
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.message.contains("is not callable"))
            .collect::<Vec<_>>();
        assert_eq!(refused.len(), 1, "{:#?}", analysis.diagnostics);
        assert_eq!(refused[0].code, "E0618");
    }
}

#[test]
fn a_function_read_from_an_array_or_an_object_can_be_called() {
    let source = "interface Hooks { run: () => string; }\nconst other = (): void => { const run = 5; print(run); };\nconst main = (): void => {\n const all: (() => string)[] = [(): string => \"a\"];\n for (const run of all) { print(run()); }\n const hooks: Hooks = { run: (): string => \"b\" };\n const { run } = hooks;\n print(run());\n other();\n};\n";
    let analysis = tyrus_core::analysis::analyze(source);
    let errors = analysis
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.severity == tyrus_core::analysis::DiagnosticSeverity::Error)
        .collect::<Vec<_>>();
    assert!(errors.is_empty(), "{errors:#?}");
}

#[test]
fn an_async_function_cannot_write_to_its_copy_of_a_collection() {
    let source = "const fill = async (items: Map<string, i32>): Promise<void> => {\n items.set(\"a\", 1);\n};\n";
    let analysis = tyrus_core::analysis::analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E0384")
        .unwrap_or_else(|| panic!("expected E0384: {:#?}", analysis.diagnostics));
    assert_eq!(&source[diagnostic.range.clone()], "items");
    assert_eq!(diagnostic.range.start, source.find("items.set").unwrap());
    assert!(diagnostic.help[0].contains("`items`"));
    let local = source
        .replace(
            " items.set",
            " const items: Map<string, i32> = Map();\n items.set",
        )
        .replace("(items:", "(given:");
    let analysis = tyrus_core::analysis::analyze(&local);
    assert!(
        !analysis
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "E0384"),
        "{:#?}",
        analysis.diagnostics
    );
}
