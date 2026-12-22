use crate::analysis::{AnalyzeContext, DiagnosticSeverity, analyze_with_context};

/// The diagnostics of `source` in a project for the browser: code, the text it
/// points at and its message.
fn diagnostics(source: &str) -> Vec<(String, String, String)> {
    analyze_with_context(
        source,
        AnalyzeContext {
            web_target: true,
            ..AnalyzeContext::default()
        },
    )
    .diagnostics
    .into_iter()
    .filter(|diagnostic| diagnostic.severity == DiagnosticSeverity::Error)
    .map(|diagnostic| {
        assert!(
            !diagnostic.code.starts_with("E33") || !diagnostic.help.is_empty(),
            "{}",
            diagnostic.message
        );
        (
            diagnostic.code,
            source[diagnostic.range].to_string(),
            diagnostic.message,
        )
    })
    .collect()
}

fn refused(source: &str) -> (String, String) {
    let found = diagnostics(source);
    let [(code, text, _)] = found.as_slice() else {
        panic!("expected one diagnostic in `{source}`, got {found:#?}");
    };
    (code.clone(), text.clone())
}

#[test]
fn a_native_module_is_refused_at_its_import() {
    let source = "import { hostname } from \"tyrus:os\";";
    let found = diagnostics(source);
    assert!(
        found.iter().any(|(code, text, message)| code == "E3318"
            && text.starts_with("import")
            && message.contains("tyrus:os")),
        "{found:#?}"
    );
}

#[test]
fn a_value_a_browser_does_not_have_is_refused_where_it_is_written() {
    let (code, text) = refused("const price = 1.5d;");
    assert_eq!((code.as_str(), text.as_str()), ("E3319", "1.5d"));
}

#[test]
fn a_decimal_is_refused_however_it_is_written() {
    let found = diagnostics(
        "const add = (left: decimal, right: decimal): void => { print(left); };\nadd(0.1, 0.2);",
    );
    assert!(!found.is_empty());
    assert!(
        found
            .iter()
            .all(|(code, _, message)| code == "E3319" && message.contains("`decimal`")),
        "{found:#?}"
    );
    assert!(
        found.iter().any(|(_, text, _)| text == "left"),
        "{found:#?}"
    );
}

#[test]
fn the_type_of_a_value_is_refused_when_two_variants_are_one_javascript_value() {
    let (code, text) =
        refused("const kind = (value: i32 | f64): string => typeof value;\nprint(kind(1));");
    assert_eq!((code.as_str(), text.as_str()), ("E3319", "typeof value"));
    assert_eq!(
        diagnostics(
            "const kind = (value: i32 | string | boolean[]): string => typeof value;\nprint(kind(1));"
        ),
        Vec::new()
    );
}

#[test]
fn writing_a_union_of_whole_and_fractional_numbers_is_refused() {
    let (code, text) =
        refused("const show = (value: i32 | f64): void => { print(value); };\nshow(1);");
    assert_eq!((code.as_str(), text.as_str()), ("E3319", "value"));
}

#[test]
fn a_native_program_keeps_what_the_web_refuses() {
    let analysis = crate::analysis::analyze("const price = 1.5d; print(price);");
    assert!(
        !analysis
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "E3319")
    );
}

#[test]
fn a_mutable_reference_to_a_plain_value_is_refused() {
    let (code, text) = refused(
        "const raise = (total: &mut i32): void => { total += 1; };\nlet count = 1;\nraise(&mut count);\nprint(count);",
    );
    assert_eq!((code.as_str(), text.as_str()), ("E3319", "&mut count"));
}

#[test]
fn what_the_checker_already_refuses_is_reported_once() {
    let source = "const price = 1.5d + true;";
    let found = diagnostics(source);
    assert_eq!(found.len(), 1, "{found:#?}");
}

#[test]
fn a_page_awaits_wherever_the_language_allows_it() {
    let source = "interface User { name: string, tags: string[] }
interface Button { press: () => void, user: User? }
const load = async (n: i32): Promise<i32> => { return n; };
const greet = async (user: User, button: Button): Promise<User> => {
    const sum = [await load(1), await load(2)];
    while (sum.length > 5 && (await load(1)) > 2) { print(1); }
    match (await load(1)) { 1 => { print(1); } _ => { print(2); } }
    try { for (const n of [1, 2]) { if (n > 1 && (await load(n)) > 1) { print(n); } } } catch (error) { print(1); }
    button.press();
    return user;
};
print(1);";
    assert_eq!(diagnostics(source), Vec::new());
    assert!(
        crate::analysis::analyze(source)
            .diagnostics
            .iter()
            .any(|diagnostic| super::only_limits_native_code(&diagnostic.code)),
        "the source should exercise at least one native limit"
    );
}
