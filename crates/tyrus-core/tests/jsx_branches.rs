use tyrus_core::parser::Parser;
use tyrus_core::span::Span;
use tyrus_core::type_checker::{CheckDiagnostic, TypeChecker};

fn branch_diagnostics(source: &str, imports: &[(&str, &str)]) -> Vec<CheckDiagnostic> {
    let program = Parser::from_source(source)
        .unwrap()
        .parse_program()
        .unwrap();
    let mut checker = TypeChecker::new();
    checker.set_import_targets(
        imports
            .iter()
            .map(|(local, target)| (local.to_string(), target.to_string()))
            .collect(),
    );
    checker
        .check_program(&program)
        .into_iter()
        .filter(|diagnostic| matches!(diagnostic.code, "E3326" | "E3327"))
        .collect()
}

fn span_of(source: &str, needle: &str, nth: usize) -> Span {
    let start = source
        .match_indices(needle)
        .nth(nth)
        .map(|(index, _)| index)
        .expect("needle should occur");
    Span::new(start, start + needle.len())
}

const WEB: &[(&str, &str)] = &[("Switch", "Switch"), ("Match", "Match")];

#[test]
fn a_match_outside_a_switch_is_refused_at_its_tag() {
    let source = r#"const view = <main><Match when={true}><p>alone</p></Match></main>;"#;
    let diagnostics = branch_diagnostics(source, WEB);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    let diagnostic = &diagnostics[0];
    assert_eq!(diagnostic.code, "E3327");
    assert!(diagnostic.message.contains("`<Match>`"));
    assert_eq!(diagnostic.span, Some(span_of(source, "Match", 0)));
    assert!(
        diagnostic
            .help
            .iter()
            .any(|help| help.contains("<Show when={...}>"))
    );
}

#[test]
fn a_component_that_returns_a_match_is_refused_where_the_match_is_written() {
    let source = r#"const Ready = () => <Match when={true}>ready</Match>;
const view = <Switch fallback={<p>none</p>}><Ready /></Switch>;"#;
    let diagnostics = branch_diagnostics(source, WEB);
    let lone = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E3327")
        .expect("the Match returned by a component should be refused");
    assert_eq!(lone.span, Some(span_of(source, "Match", 0)));
    let child = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E3326")
        .expect("the component inside Switch should be refused");
    assert!(child.message.contains("`<Ready>`"));
    assert_eq!(child.span, Some(span_of(source, "Ready", 1)));
    assert_eq!(
        child.related.first().map(|(span, _)| *span),
        Some(span_of(source, "Switch", 0))
    );
    assert!(
        child
            .help
            .iter()
            .any(|help| help.contains("<Match when={...}>"))
    );
}

#[test]
fn an_expression_or_fragment_inside_a_switch_is_refused() {
    let source = r#"const on = true;
const view = <Switch>{on ? "a" : "b"}<></><Match when={on}>yes</Match></Switch>;"#;
    let diagnostics = branch_diagnostics(source, WEB);
    let spans = diagnostics
        .iter()
        .map(|diagnostic| (diagnostic.code, diagnostic.span))
        .collect::<Vec<_>>();
    assert_eq!(
        spans,
        vec![
            ("E3326", Some(span_of(source, r#"on ? "a" : "b""#, 0))),
            ("E3326", Some(span_of(source, "<></>", 0))),
        ]
    );
}

#[test]
fn branching_follows_import_aliases() {
    let source = r#"const view = <main><Choice><Branch when={true}>a</Branch></Choice><Branch when={true}>b</Branch></main>;"#;
    let diagnostics = branch_diagnostics(source, &[("Choice", "Switch"), ("Branch", "Match")]);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(diagnostics[0].code, "E3327");
    assert!(diagnostics[0].message.contains("`<Branch>`"));
    assert_eq!(diagnostics[0].span, Some(span_of(source, "Branch", 2)));
}

#[test]
fn switch_with_match_children_and_whitespace_is_accepted() {
    let source = r#"const on = true;
const view = <Switch fallback={<p>none</p>}>
    <Match when={on}><p>yes</p></Match>
    <Match when={!on}><p>no</p></Match>
</Switch>;"#;
    assert!(branch_diagnostics(source, WEB).is_empty());
}

#[test]
fn components_of_the_same_name_from_elsewhere_are_not_branching() {
    let source = r#"const Match = (): string => "mine";
const view = <main><Match /></main>;"#;
    assert!(branch_diagnostics(source, &[]).is_empty());
    let imported = r#"const view = <main><Match /></main>;"#;
    assert!(branch_diagnostics(imported, &[("Match", "__tyrus_module_ui_Match")]).is_empty());
}
