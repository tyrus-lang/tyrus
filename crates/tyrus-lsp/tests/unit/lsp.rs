use super::*;
use crate::backend::{
    attach_import_alias_related_information, import_source_range, is_entry_point_uri,
    is_lint_owned_analysis_diagnostic, InitializationOptions,
};
use crate::server::{
    inferred_type_inlay_hint, is_valid_inlay_argument_range, parameter_inlay_label,
    quick_fix_code_lenses, quick_fixes_for_diagnostics,
};
use tyrus_core::doc_comments::DocComment;
use tyrus_core::span::Span;

/// Builds one QUICKFIX code action carrying an edit and bound to a diagnostic
/// at `range`, the shape every `push_*_code_action` helper produces.
fn synthetic_quickfix_action(title: &str, range: Range, is_preferred: bool) -> CodeActionOrCommand {
    CodeActionOrCommand::CodeAction(CodeAction {
        title: title.to_string(),
        kind: Some(CodeActionKind::QUICKFIX),
        diagnostics: Some(vec![Diagnostic {
            range,
            message: format!("diagnostic behind {title}"),
            ..Diagnostic::default()
        }]),
        edit: Some(WorkspaceEdit {
            changes: Some(HashMap::from([(
                Url::parse("file:///workspace/src/main.tyr").unwrap(),
                vec![TextEdit {
                    range,
                    new_text: "fixed".to_string(),
                }],
            )])),
            ..WorkspaceEdit::default()
        }),
        is_preferred: Some(is_preferred),
        ..CodeAction::default()
    })
}

#[test]
fn quick_fix_code_lenses_mirror_action_titles_and_diagnostic_ranges() {
    let fixed_range = Range {
        start: Position {
            line: 2,
            character: 4,
        },
        end: Position {
            line: 2,
            character: 7,
        },
    };
    let actions = vec![
        // Non-QUICKFIX actions never become lenses.
        CodeActionOrCommand::CodeAction(CodeAction {
            title: "refactor suggestion".to_string(),
            kind: Some(CodeActionKind::REFACTOR),
            edit: Some(WorkspaceEdit::default()),
            ..CodeAction::default()
        }),
        synthetic_quickfix_action("replace `let` with `const`", fixed_range, false),
    ];
    let lenses = quick_fix_code_lenses(&actions);
    assert_eq!(lenses.len(), 1);
    assert_eq!(lenses[0].range, fixed_range);
    let command = lenses[0]
        .command
        .as_ref()
        .expect("lens carries its command");
    assert_eq!(command.title, "replace `let` with `const`");
    assert_eq!(command.command, "tyrus.applyFix");
    let arguments = command.arguments.as_deref().expect("edit argument present");
    assert_eq!(arguments.len(), 1);
    assert!(arguments[0].get("changes").is_some());
}

#[test]
fn quick_fix_code_lenses_prefer_is_preferred_and_collapse_duplicate_titles() {
    let shared = Range {
        start: Position {
            line: 0,
            character: 0,
        },
        end: Position {
            line: 0,
            character: 5,
        },
    };
    let actions = vec![
        synthetic_quickfix_action("second option", shared, false),
        synthetic_quickfix_action("preferred fix", shared, true),
    ];
    let lenses = quick_fix_code_lenses(&actions);
    assert_eq!(lenses.len(), 2);
    assert_eq!(
        lenses[0].command.as_ref().expect("command").title,
        "preferred fix"
    );
    assert_eq!(
        lenses[1].command.as_ref().expect("command").title,
        "second option"
    );

    // Identical titles over the same diagnostic range collapse into one lens.
    let duplicated = vec![
        synthetic_quickfix_action("same fix", shared, false),
        synthetic_quickfix_action("same fix", shared, false),
    ];
    assert_eq!(quick_fix_code_lenses(&duplicated).len(), 1);
}

#[test]
fn quick_fix_code_lenses_serve_the_real_dispatch_with_multiple_fixes() {
    let source = "const main = (): void => {\n    let x = 10;\n};\n";
    let lints = tyrus_lint::lint_rules_source(source, &tyrus_lint::LintConfig::default());
    let lint = lints
        .iter()
        .find(|lint| lint.code == "prefer-const")
        .expect("prefer-const should fire for the never-reassigned binding");
    let uri = Url::parse("file:///workspace/src/main.tyr").unwrap();
    let lsp_diagnostic = lint_diagnostic_to_lsp(source, lint);

    let current_path = std::path::PathBuf::from("/workspace/src/main.tyr");
    let actions = quick_fixes_for_diagnostics(
        &uri,
        source,
        &current_path,
        &[],
        &lints,
        std::slice::from_ref(&lsp_diagnostic),
    );
    let lenses = quick_fix_code_lenses(&actions);
    assert_eq!(lenses.len(), 1);
    assert_eq!(lenses[0].range, lsp_diagnostic.range);
    assert_eq!(
        lenses[0].command.as_ref().expect("command").title,
        lint.fix.as_ref().expect("prefer-const is fixable").message
    );

    // A diagnostic that no dispatch branch recognizes yields neither actions
    // nor lenses.
    let unknown = Diagnostic {
        range: Range {
            start: Position {
                line: 0,
                character: 0,
            },
            end: Position {
                line: 0,
                character: 1,
            },
        },
        message: "something no quick fix covers".to_string(),
        ..Diagnostic::default()
    };
    let actions = quick_fixes_for_diagnostics(&uri, source, &current_path, &[], &lints, &[unknown]);
    assert!(quick_fix_code_lenses(&actions).is_empty());
}

/// A CORS origin written with a path never matches, because a browser sends the
/// origin without one. Cutting the path is the one deterministic answer among
/// the `E2743` shapes, so it is the only one that gets an edit.
#[test]
fn a_cors_origin_with_a_path_offers_to_lose_it() {
    let source = "const main = (): void => {\n    app.cors({ origin: [\"https://example.com/api\"] });\n};\n";
    let uri = Url::parse("file:///workspace/src/main.tyr").unwrap();
    let current_path = std::path::PathBuf::from("/workspace/src/main.tyr");
    let start = source.find("\"https").expect("the origin literal");
    let end = start + "\"https://example.com/api\"".len();
    let diagnostic = Diagnostic {
        range: byte_range_to_lsp(source, start..end),
        code: Some(NumberOrString::String("E2743".to_string())),
        message: "`https://example.com/api` is not a valid CORS origin".to_string(),
        ..Diagnostic::default()
    };

    let actions = quick_fixes_for_diagnostics(
        &uri,
        source,
        &current_path,
        &[],
        &[],
        std::slice::from_ref(&diagnostic),
    );
    let action = actions
        .iter()
        .find_map(|action| match action {
            CodeActionOrCommand::CodeAction(action) => Some(action),
            _ => None,
        })
        .expect("a quick fix for the origin");
    assert_eq!(action.title, "Trim the origin to `https://example.com`");
    let edits = action
        .edit
        .as_ref()
        .and_then(|edit| edit.changes.as_ref())
        .and_then(|changes| changes.get(&uri))
        .expect("one edit");
    assert_eq!(edits.len(), 1);
    assert_eq!(edits[0].new_text, "\"https://example.com\"");
    assert_eq!(edits[0].range, diagnostic.range);

    // An origin missing its scheme has no deterministic fix: `http` and `https`
    // are different origins, and guessing would produce a rule that looks right
    // and matches nothing.
    let start = source.find("\"https").expect("the origin literal");
    let no_scheme = Diagnostic {
        range: byte_range_to_lsp(source, start..start + 1),
        code: Some(NumberOrString::String("E2743".to_string())),
        message: "`example.com` is not a valid CORS origin".to_string(),
        ..Diagnostic::default()
    };
    let actions = quick_fixes_for_diagnostics(&uri, source, &current_path, &[], &[], &[no_scheme]);
    assert!(
        quick_fix_code_lenses(&actions).is_empty(),
        "a guessed scheme must not be offered as a fix"
    );
}

/// A native type used without its import is a name that exists, just not here,
/// so the fix is one deterministic edit and belongs in the editor rather than
/// only in the `help:` text.
#[test]
fn an_unimported_native_type_offers_its_import_as_a_quick_fix() {
    let source = "const main = (): void => {\n    try {\n        openUrl(\"https://example.com\");\n    } catch (error: OsError) {\n        console.log(error.code);\n    }\n};\n";
    let uri = Url::parse("file:///workspace/src/main.tyr").unwrap();
    let current_path = std::path::PathBuf::from("/workspace/src/main.tyr");
    let diagnostic = Diagnostic {
        range: Range {
            start: Position {
                line: 3,
                character: 20,
            },
            end: Position {
                line: 3,
                character: 27,
            },
        },
        code: Some(tower_lsp::lsp_types::NumberOrString::String(
            "E0412".to_string(),
        )),
        message: "cannot find type `OsError` in this scope".to_string(),
        ..Diagnostic::default()
    };

    let actions = quick_fixes_for_diagnostics(
        &uri,
        source,
        &current_path,
        &[],
        &[],
        std::slice::from_ref(&diagnostic),
    );
    let action = actions
        .iter()
        .find_map(|action| match action {
            CodeActionOrCommand::CodeAction(action) => Some(action),
            _ => None,
        })
        .expect("the missing native type offers its import");
    assert_eq!(action.title, "Import `OsError` from `tyrus:os`");
    let edit = action
        .edit
        .as_ref()
        .and_then(|edit| edit.changes.as_ref())
        .and_then(|changes| changes.get(&uri))
        .expect("the fix edits this file");
    assert_eq!(edit.len(), 1);
    assert!(
        edit[0]
            .new_text
            .contains("import { OsError } from \"tyrus:os\";"),
        "unexpected edit: {}",
        edit[0].new_text
    );

    // A name no native module exports has no deterministic import to offer.
    let unknown = Diagnostic {
        message: "cannot find type `NotAnyModulesType` in this scope".to_string(),
        ..diagnostic
    };
    let actions = quick_fixes_for_diagnostics(&uri, source, &current_path, &[], &[], &[unknown]);
    assert!(actions.is_empty());
}

fn initialization_options(json: &str) -> Option<serde_json::Value> {
    Some(serde_json::from_str(json).unwrap())
}

#[test]
fn initialization_options_default_to_enabled_when_missing() {
    let options = InitializationOptions::parse(&None);
    assert!(options.format_enable);
    assert!(options.code_lens_quick_fixes_enable);
}

#[test]
fn initialization_options_parse_each_toggle_independently() {
    let options =
        InitializationOptions::parse(&initialization_options(r#"{"formatEnable": false}"#));
    assert!(!options.format_enable);
    assert!(options.code_lens_quick_fixes_enable);

    let options = InitializationOptions::parse(&initialization_options(
        r#"{"codeLensQuickFixesEnable": false}"#,
    ));
    assert!(options.format_enable);
    assert!(!options.code_lens_quick_fixes_enable);
}

#[test]
fn initialization_options_ignore_non_boolean_values() {
    let options = InitializationOptions::parse(&initialization_options(
        r#"{"formatEnable": "no", "codeLensQuickFixesEnable": 0}"#,
    ));
    assert!(options.format_enable);
    assert!(options.code_lens_quick_fixes_enable);
}

#[test]
fn quick_fixes_for_diagnostics_dispatches_lint_fixes_and_skips_unknown_codes() {
    let source = "const main = (): void => {\n    let x = 10;\n};\n";
    let lints = tyrus_lint::lint_rules_source(source, &tyrus_lint::LintConfig::default());
    let lint = lints
        .iter()
        .find(|lint| lint.code == "prefer-const")
        .expect("prefer-const should fire for the never-reassigned binding");
    let uri = Url::parse("file:///workspace/src/main.tyr").unwrap();
    let lsp_diagnostic = lint_diagnostic_to_lsp(source, lint);

    let current_path = std::path::PathBuf::from("/workspace/src/main.tyr");
    let actions =
        quick_fixes_for_diagnostics(&uri, source, &current_path, &[], &lints, &[lsp_diagnostic]);
    assert_eq!(actions.len(), 1);
    let CodeActionOrCommand::CodeAction(action) = &actions[0] else {
        panic!("expected a code action, got {actions:?}");
    };
    assert_eq!(
        action.title,
        lint.fix.as_ref().expect("prefer-const is fixable").message
    );
    assert_eq!(action.kind, Some(CodeActionKind::QUICKFIX));
    assert!(action.edit.is_some());

    // A diagnostic that no dispatch branch recognizes produces no action.
    let unknown = Diagnostic {
        range: Range {
            start: Position {
                line: 0,
                character: 0,
            },
            end: Position {
                line: 0,
                character: 1,
            },
        },
        message: "something no quick fix covers".to_string(),
        ..Diagnostic::default()
    };
    assert!(
        quick_fixes_for_diagnostics(&uri, source, &current_path, &[], &lints, &[unknown],)
            .is_empty()
    );
}

#[test]
fn defer_control_flow_diagnostics_publish_related_information_without_unsafe_quick_fixes() {
    let source = "const run = (): void => { defer { return; } };";
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E0D02")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let uri = Url::parse("file:///workspace/src/main.tyr").unwrap();
    let lsp_diagnostic = diagnostic_to_lsp(&uri, source, diagnostic);
    assert!(lsp_diagnostic.related_information.is_some());
    let actions = quick_fixes_for_diagnostics(
        &uri,
        source,
        std::path::Path::new("/workspace/src/main.tyr"),
        &[],
        &[],
        &[lsp_diagnostic],
    );
    assert!(
        actions.is_empty(),
        "removing control flow would change behavior"
    );
}

#[test]
fn publishes_an_out_of_bounds_index_after_a_constant_control_flow_reassignment() {
    let source = r#"const index = 1;
let array = [1, 2, 3, 4, 5];

if (index === 1) {
    array = [];
}

print(array[2]);
"#;
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E0606")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let uri = Url::parse("file:///workspace/src/main.tyr").unwrap();
    let lsp_diagnostic = diagnostic_to_lsp(&uri, source, diagnostic);
    let index_access = source
        .find("array[2]")
        .expect("array index access is present");
    assert_eq!(
        lsp_diagnostic.range,
        byte_range_to_lsp(source, index_access..index_access + "array[2]".len())
    );
    assert_eq!(
        lsp_diagnostic.code,
        Some(NumberOrString::String("E0606".to_string()))
    );
}

/// Creates a scratch project (`tyrus.json` + `src/main.tyr`) on disk under a
/// unique temp directory, so `is_entry_point_uri` can walk the filesystem the
/// same way it does for a real workspace. Returns the project root; the
/// caller builds `<root>/src/main.tyr`'s `Url` from it.
fn scratch_project(unique: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("tyrus-lsp-entry-point-test-{unique}"));
    let src = root.join("src");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(root.join("tyrus.json"), "{}\n").unwrap();
    std::fs::write(src.join("main.tyr"), "const main = (): void => {};\n").unwrap();
    root
}

#[test]
fn is_entry_point_uri_recognizes_the_project_entry_module() {
    let root = scratch_project("recognizes");
    let uri = Url::from_file_path(root.join("src").join("main.tyr")).unwrap();
    assert!(is_entry_point_uri(&uri));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn is_entry_point_uri_rejects_a_non_entry_module_in_the_same_project() {
    let root = scratch_project("rejects");
    std::fs::write(root.join("src").join("helper.tyr"), "export const x = 1;\n").unwrap();
    let uri = Url::from_file_path(root.join("src").join("helper.tyr")).unwrap();
    assert!(!is_entry_point_uri(&uri));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn validator_failed_is_language_owned_not_lint_owned() {
    let source = "const divide = (a: i32, @notEqual(0) b: i32): i32 => a / b;\n\
                  const main = (): void => {\n    console.log(divide(10, 0));\n};\n";
    let analysis = analyze(source);
    let count = |code: &str| {
        analysis
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code == code)
            .count()
    };
    assert_eq!(count("E3165"), 1);

    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E3165")
        .unwrap();
    assert!(!is_lint_owned_analysis_diagnostic(diagnostic));

    assert_eq!(
        tyrus_lint::lint_rules_source(source, &tyrus_lint::LintConfig::default())
            .iter()
            .filter(|diagnostic| diagnostic.code == "E3165")
            .count(),
        0
    );
}

#[test]
fn validator_redundant_is_language_owned_not_lint_owned() {
    let source = "interface ProductFilter { @min(1) @min(5) pageSize: i32; }\n";
    let analysis = analyze(source);
    let count = |code: &str| {
        analysis
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code == code)
            .count()
    };
    assert_eq!(count("E3164"), 1);

    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E3164")
        .unwrap();
    assert!(!is_lint_owned_analysis_diagnostic(diagnostic));

    assert_eq!(
        tyrus_lint::lint_rules_source(source, &tyrus_lint::LintConfig::default())
            .iter()
            .filter(|diagnostic| diagnostic.code == "E3164")
            .count(),
        0
    );
}

#[test]
fn undeclared_initializer_identifier_publishes_its_own_lsp_range() {
    let source = "const u8MIN = u8MIN;\nconsole.log(u8MIN);\n";
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E0425")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let uri = Url::parse("file:///test.tyr").unwrap();
    let lsp_diagnostic = diagnostic_to_lsp(&uri, source, diagnostic);
    let initializer = source.find("u8MIN;").unwrap();
    assert_eq!(
        lsp_diagnostic.range,
        byte_range_to_lsp(source, initializer..initializer + "u8MIN".len())
    );
}

#[test]
fn credentialed_wildcard_cors_publishes_the_wildcard_range_to_lsp() {
    let source = "interface CorsOptions { origin: string[]; methods: string[]; allowedHeaders: string[]; exposedHeaders: string[]; credentials: boolean; maxAge: i32; }\ninterface HttpRouter {}\nconst app: HttpRouter = __tyrus_http_createRouter();\napp.cors({ origin: [\"*\"], methods: [\"GET\"], allowedHeaders: [], exposedHeaders: [], credentials: true, maxAge: 0 });\n";
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E2742")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let uri = Url::parse("file:///test.tyr").unwrap();
    let lsp_diagnostic = diagnostic_to_lsp(&uri, source, diagnostic);
    let wildcard = source.rfind("\"*\"").expect("wildcard origin is present");
    assert_eq!(
        lsp_diagnostic.range,
        byte_range_to_lsp(source, wildcard..wildcard + "\"*\"".len())
    );
    assert!(diagnostic
        .help
        .iter()
        .any(|help| help.contains("list the exact origins instead")));
}

#[test]
fn array_match_subject_diagnostic_publishes_the_pattern_range_to_lsp() {
    let source = "const value: i32 = 1;\nmatch (value) {\n    [] => { return; }\n}\n";
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E0529")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let uri = Url::parse("file:///test.tyr").unwrap();
    let lsp_diagnostic = diagnostic_to_lsp(&uri, source, diagnostic);
    let pattern = source.find("[]").expect("array pattern is present");
    assert_eq!(
        lsp_diagnostic.range,
        byte_range_to_lsp(source, pattern..pattern + "[]".len())
    );
}

#[test]
fn array_match_literal_diagnostic_publishes_the_literal_range_to_lsp() {
    let source = "const values: i32[] = [1];\nmatch (values) {\n    [\"one\"] => { return; }\n}\n";
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E0308")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let uri = Url::parse("file:///test.tyr").unwrap();
    let lsp_diagnostic = diagnostic_to_lsp(&uri, source, diagnostic);
    let literal = source.find("\"one\"").expect("literal is present");
    assert_eq!(
        lsp_diagnostic.range,
        byte_range_to_lsp(source, literal..literal + "\"one\"".len())
    );
}

#[test]
fn array_match_rest_parser_diagnostic_publishes_range_and_help_to_lsp() {
    let source =
        "const values: i32[] = [1];\nmatch (values) {\n    [...rest, last] => { return; }\n}\n";
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E0792")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let uri = Url::parse("file:///test.tyr").unwrap();
    let lsp_diagnostic = diagnostic_to_lsp(&uri, source, diagnostic);
    let rest = source.find("...rest").expect("rest pattern is present");
    assert_eq!(
        lsp_diagnostic.range,
        byte_range_to_lsp(source, rest..rest + "...rest".len())
    );
    assert!(diagnostic
        .help
        .iter()
        .any(|help| help == "move the rest pattern to the end of the array pattern"));
}

#[test]
fn hover_markdown_includes_documentation() {
    let doc = DocComment {
        range: 0..1,
        summary: "Greets the caller.".to_string(),
        description: "Greets the caller.".to_string(),
        ..Default::default()
    };
    let markdown = hover_markdown("greet", "(name: string) => void", None, Some(&doc));
    assert!(markdown.starts_with("Greets the caller."));
    assert!(markdown.contains("```tyrus\ngreet: (name: string) => void\n```"));
}

#[test]
fn parse_decimal_builtin_has_completion_hover_and_signature_metadata() {
    use crate::backend::global_builtin_call_signature;
    use crate::completion::global_builtin_completion_items;
    use crate::server::global_builtin_hover_at;

    let completion = global_builtin_completion_items()
        .into_iter()
        .find(|item| item.label == "parseDecimal")
        .unwrap();
    assert_eq!(
        completion.detail.as_deref(),
        Some("(text: string) => decimal?")
    );
    assert_eq!(
        completion.insert_text.as_deref(),
        Some("parseDecimal(${1:text})")
    );
    let signature = global_builtin_call_signature("parseDecimal").unwrap();
    assert_eq!(signature.parameters, ["text"]);
    assert_eq!(
        signature.detail.as_deref(),
        Some("(text: string) => decimal?")
    );
    let source = "const value = parseDecimal(\"19.3\");";
    let (range, markdown) = global_builtin_hover_at(source, 18).unwrap();
    assert_eq!(&source[range], "parseDecimal");
    assert!(markdown.contains("decimal?"));
}

#[test]
fn is_nan_builtin_has_completion_hover_and_signature_metadata() {
    use crate::backend::global_builtin_call_signature;
    use crate::completion::global_builtin_completion_items;
    use crate::server::global_builtin_hover_at;

    let completion = global_builtin_completion_items()
        .into_iter()
        .find(|item| item.label == "isNaN")
        .unwrap();
    assert_eq!(
        completion.detail.as_deref(),
        Some("(value: f32 | f64 | f128) => boolean")
    );
    assert_eq!(completion.insert_text.as_deref(), Some("isNaN(${1:value})"));
    let signature = global_builtin_call_signature("isNaN").unwrap();
    assert_eq!(signature.parameters, ["value"]);
    assert_eq!(
        signature.detail.as_deref(),
        Some("(value: f32 | f64 | f128) => boolean")
    );
    let source = "const invalid = isNaN(NaN);";
    let (range, markdown) = global_builtin_hover_at(source, 18).unwrap();
    assert_eq!(&source[range], "isNaN");
    assert!(markdown.contains("boolean"));
}

#[test]
fn print_builtins_have_global_completion_items() {
    use crate::completion::global_builtin_completion_items;

    let items = global_builtin_completion_items();
    for (name, detail) in [
        ("print", "write a line to stdout"),
        ("printError", "write an error line to stderr"),
        ("printWarn", "write a warning line to stderr"),
        ("printRaw", "write to stdout without a newline"),
        ("printCR", "update the current stdout line"),
    ] {
        let item = items
            .iter()
            .find(|item| item.label == name)
            .unwrap_or_else(|| panic!("missing completion for `{name}`"));
        let expected_insert_text = format!("{name}($0);");
        assert_eq!(item.detail.as_deref(), Some(detail));
        assert_eq!(
            item.insert_text.as_deref(),
            Some(expected_insert_text.as_str())
        );
    }
}

#[test]
fn async_hover_markdown_shows_inferred_promise_return() {
    let source = "async function load(value: i32) { return value + 1; }\n";
    let analysis = analyze(source);
    let symbol = analysis.symbol_named("load").unwrap();
    let markdown = hover_markdown(
        &symbol.name,
        &symbol.ty,
        None,
        symbol.documentation.as_ref(),
    );
    assert!(markdown.contains("```tyrus\nload: (value: i32) => Promise<i32>\n```"));
}

#[test]
fn auto_import_skips_already_imported_even_when_file_is_broken() {
    // Mid-edit: the body does not parse, but the existing import must still be
    // detected so no duplicate is added.
    let source = "import { Account } from \"./interfaces/examples\";\n\nconst a: Account = {\n    Account\n};\n";
    assert!(imported_names(source).contains("Account"));
    let edit = auto_import_edit(source, "./interfaces/examples", "Account");
    assert!(
        edit.is_none(),
        "should not re-import an already-imported name"
    );
}

#[test]
fn auto_import_merges_into_existing_statement() {
    let source = "import { Account } from \"./interfaces/examples\";\n\nconst x = 1;\n";
    let edit = auto_import_edit(source, "./interfaces/examples", "Role")
        .expect("a new name from the same module produces an edit");
    // The single merged statement holds both names, not a second import line.
    assert!(edit
        .new_text
        .contains("import { Account, Role } from \"./interfaces/examples\";"));
    assert_eq!(edit.new_text.matches("import {").count(), 1);
}

#[test]
fn anonymous_object_diagnostic_finds_literal_fields() {
    let source = r#"
        const isAdmin = { a: 1, b: "yes", c: true };
        console.log(isAdmin);
    "#;
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E0310")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let fields = backend::anonymous_object_binding_fields(source, diagnostic)
        .expect("anonymous object fields should be recovered");
    assert_eq!(fields.len(), 3);
    assert!(backend::exact_interface_match(
        &[
            Field {
                name: "a".to_string(),
                ty: Type::I32,
                readonly: false,
                optional: false,
                decorators: Vec::new(),
                span: Span::DUMMY,
            },
            Field {
                name: "b".to_string(),
                ty: Type::Str,
                readonly: false,
                optional: false,
                decorators: Vec::new(),
                span: Span::DUMMY,
            },
            Field {
                name: "c".to_string(),
                ty: Type::Bool,
                readonly: false,
                optional: false,
                decorators: Vec::new(),
                span: Span::DUMMY,
            },
        ],
        &fields
    ));
}

#[test]
fn object_interface_help_suggests_import_for_exported_match() {
    let candidate = backend::ObjectInterfaceCandidate {
        name: "AdminStatus".to_string(),
        fields: Vec::new(),
        exported: true,
        uri: Url::parse("file:///workspace/src/types.tyr").unwrap(),
    };
    let help = backend::object_interface_help(&[&candidate], Path::new("/workspace/src/main.tyr"))
        .expect("exported interface should produce import help");
    assert!(help.contains("import `{ AdminStatus }` from `./types`"));
    assert!(help.contains("`: AdminStatus`"));

    let parsed = crate::server::diagnostic_object_import_help(&format!(
        "object literal `isAdmin` requires an explicit interface annotation; {help}"
    ))
    .expect("diagnostic help should be parsed for quick fix");
    assert_eq!(parsed, ("AdminStatus".to_string(), "./types".to_string()));
}

#[test]
fn object_binding_annotation_edit_inserts_type_before_initializer() {
    let source = "const isAdmin = { a: 1, b: \"yes\", c: true };\n";
    let binding_end = source.find("isAdmin").unwrap() + "isAdmin".len();
    let edit = crate::server::object_binding_annotation_edit(source, binding_end, "AdminStatus")
        .expect("annotation edit should be created");
    let start = position_to_byte_offset(source, edit.range.start);
    let end = position_to_byte_offset(source, edit.range.end);
    let mut fixed = source.to_string();
    fixed.replace_range(start..end, &edit.new_text);
    assert_eq!(
        fixed,
        "const isAdmin: AdminStatus = { a: 1, b: \"yes\", c: true };\n"
    );
}

#[test]
fn object_interface_help_suggests_export_for_private_match() {
    let candidate = backend::ObjectInterfaceCandidate {
        name: "AdminStatus".to_string(),
        fields: Vec::new(),
        exported: false,
        uri: Url::parse("file:///workspace/src/types.tyr").unwrap(),
    };
    let help = backend::object_interface_help(&[&candidate], Path::new("/workspace/src/main.tyr"))
        .expect("private interface should produce export help");
    assert!(help.contains("interface `AdminStatus`"));
    assert!(help.contains("is not exported"));
    assert!(help.contains("add `export`"));

    let parsed = crate::server::diagnostic_object_export_help(&help)
        .expect("private interface help should be parsed for quick fix");
    assert_eq!(
        parsed,
        (
            "AdminStatus".to_string(),
            "/workspace/src/types.tyr".to_string()
        )
    );
}

#[test]
fn diagnostic_to_lsp_keeps_help_out_of_message() {
    let source = "const isAdmin = { a: 1 };\n";
    let diagnostic = AnalysisDiagnostic {
        code: "E0310".to_string(),
        range: source.find("isAdmin").unwrap()..source.find("isAdmin").unwrap() + "isAdmin".len(),
        severity: DiagnosticSeverity::Error,
        message: "object literal `isAdmin` requires an explicit interface annotation".to_string(),
        related: Vec::new(),
        help: vec![
            "import `{ AdminStatus }` from `./types` or annotate the binding as `: AdminStatus`"
                .to_string(),
        ],
    };
    let uri = Url::parse("file:///workspace/src/main.tyr").unwrap();
    let lsp = diagnostic_to_lsp(&uri, source, &diagnostic);
    assert!(!lsp.message.contains("help:"));
    let help = lsp
        .data
        .as_ref()
        .and_then(|data| data.get("help"))
        .and_then(|help| help.as_array())
        .expect("help should be stored in diagnostic data");
    assert_eq!(
        help[0],
        "import `{ AdminStatus }` from `./types` or annotate the binding as `: AdminStatus`"
    );
}

#[test]
fn callback_parameter_type_help_supports_quick_fix_replacement() {
    let source = "const main = (): void => {\n\
                  const values: i32[] = [1, 2, 3];\n\
                  const filtered: i32[] = values.filter((value: i32, index: i64) => {\n\
                      return index >= 1;\n\
                  });\n\
                  };\n";
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| {
            diagnostic.code == "E0308"
                && diagnostic
                    .message
                    .contains("callback parameter `index` of `filter`")
        })
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let uri = Url::parse("file:///workspace/src/main.tyr").unwrap();
    let lsp = diagnostic_to_lsp(&uri, source, diagnostic);
    let replacement = lsp
        .data
        .as_ref()
        .and_then(|data| data.get("help"))
        .and_then(|help| help.as_array())
        .into_iter()
        .flatten()
        .filter_map(|help| help.as_str())
        .find_map(crate::server::diagnostic_change_callback_parameter_type_help)
        .expect("callback parameter type help should be parsed");

    let start = position_to_byte_offset(source, lsp.range.start);
    let end = position_to_byte_offset(source, lsp.range.end);
    let mut fixed = source.to_string();
    fixed.replace_range(start..end, &replacement);
    assert!(fixed.contains("index: usize"));
}

#[test]
fn async_return_type_help_supports_quick_fix_replacement() {
    let source = "async function load(): i32 { return 42; }\n";
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E3003")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let uri = Url::parse("file:///workspace/src/main.tyr").unwrap();
    let lsp = diagnostic_to_lsp(&uri, source, diagnostic);
    let replacement = lsp
        .data
        .as_ref()
        .and_then(|data| data.get("help"))
        .and_then(|help| help.as_array())
        .into_iter()
        .flatten()
        .filter_map(|help| help.as_str())
        .find_map(crate::server::diagnostic_change_async_return_type_help)
        .expect("async return type help should be parsed");

    let start = position_to_byte_offset(source, lsp.range.start);
    let end = position_to_byte_offset(source, lsp.range.end);
    let mut fixed = source.to_string();
    fixed.replace_range(start..end, &replacement);
    assert!(fixed.contains("async function load(): Promise<i32>"));
}

#[test]
fn moved_value_quick_fix_offers_borrow_and_annotated_declaration() {
    let source = "const main = (): void => {\n    const a = \"a\";\n    const b = a;\n\n    console.log(a);\n    console.log(b);\n};\n";
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E0382")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let uri = Url::parse("file:///workspace/src/main.tyr").unwrap();
    let lsp = diagnostic_to_lsp(&uri, source, diagnostic);
    let actions = quick_fixes_for_diagnostics(
        &uri,
        source,
        std::path::Path::new("/workspace/src/main.tyr"),
        &[],
        &[],
        &[lsp],
    );
    assert_eq!(actions.len(), 2, "actions: {actions:#?}");

    let apply = |action: &CodeAction| -> String {
        let edits = action
            .edit
            .as_ref()
            .and_then(|edit| edit.changes.as_ref())
            .and_then(|changes| changes.get(&uri))
            .expect("action should carry workspace edits");
        let mut fixed = source.to_string();
        for edit in edits {
            let start = position_to_byte_offset(source, edit.range.start);
            let end = position_to_byte_offset(source, edit.range.end);
            fixed.replace_range(start..end, &edit.new_text);
        }
        fixed
    };

    // Preferred minimal fix: borrow exactly at the published move-site range.
    let CodeActionOrCommand::CodeAction(borrow) = &actions[0] else {
        panic!("expected a code action, got {:#?}", actions[0]);
    };
    assert_eq!(borrow.title, "Borrow `a` instead of moving it");
    assert_eq!(borrow.is_preferred, Some(true));
    let borrow_edits = borrow
        .edit
        .as_ref()
        .and_then(|edit| edit.changes.as_ref())
        .and_then(|changes| changes.get(&uri))
        .expect("borrow action should carry workspace edits");
    let move_site_start = source.find("= a;").unwrap() + 2;
    assert_eq!(
        borrow_edits[0].range,
        byte_range_to_lsp(source, move_site_start..move_site_start + 1)
    );
    assert_eq!(
        borrow_edits[0].new_text, "&a",
        "the borrow edit must anchor on `a`, not on another token"
    );
    assert!(
        apply(borrow).contains("const b = &a;"),
        "fixed: {}",
        apply(borrow)
    );

    // Full fix: adopt the compiler's own annotated example verbatim.
    let CodeActionOrCommand::CodeAction(annotated) = &actions[1] else {
        panic!("expected a code action, got {:#?}", actions[1]);
    };
    assert_eq!(
        annotated.title,
        "Replace the declaration with `const b: &string = &a;`"
    );
    assert!(annotated.is_preferred.is_none());
    let replaced = apply(annotated);
    assert!(
        replaced.contains("\n    const b: &string = &a;\n"),
        "replaced: {replaced}"
    );
}

#[test]
fn numeric_mismatch_quick_fix_inserts_the_cast_at_the_value_expression() {
    let source = "const main = (): void => {\n    let sum = 0;\n    const values = [0, 1, 2, 3];\n    for (let i = 0; i < values.length; i += 1) {\n        sum += values[i];\n        sum += i;\n    }\n    console.log(sum);\n};\n";
    let uri = Url::parse("file:///workspace/src/main.tyr").unwrap();
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| {
            diagnostic.code == "E0308" && diagnostic.message.contains("type mismatch for `sum`")
        })
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let lsp = diagnostic_to_lsp(&uri, source, diagnostic);
    assert_eq!(
        lsp.message,
        "type mismatch for `sum`: expected `i32`, found `usize`"
    );
    let actions = quick_fixes_for_diagnostics(
        &uri,
        source,
        std::path::Path::new("/workspace/src/main.tyr"),
        &[],
        &[],
        std::slice::from_ref(&lsp),
    );
    assert_eq!(actions.len(), 1, "actions: {actions:#?}");
    let CodeActionOrCommand::CodeAction(action) = &actions[0] else {
        panic!("expected a code action, got {:#?}", actions[0]);
    };
    assert_eq!(action.title, "Cast the expression to `i32`");
    assert_eq!(action.is_preferred, Some(true));
    let edits = action
        .edit
        .as_ref()
        .and_then(|edit| edit.changes.as_ref())
        .and_then(|changes| changes.get(&uri))
        .expect("the action should carry an edit for this document");
    assert_eq!(edits.len(), 1);
    let value_start = source.rfind("sum += i;").unwrap() + "sum += ".len();
    assert_eq!(
        edits[0].range,
        byte_range_to_lsp(source, value_start..value_start + 1),
        "the cast must anchor on the value expression, not on the whole statement"
    );
    assert_eq!(edits[0].new_text, "i as i32");

    // The Quick Fix code lens mirrors the exact same action and edit.
    let lenses = quick_fix_code_lenses(&actions);
    assert_eq!(lenses.len(), 1);
    assert_eq!(lenses[0].range, lsp.range);
    assert_eq!(
        lenses[0]
            .command
            .as_ref()
            .expect("lens carries its command")
            .title,
        "Cast the expression to `i32`"
    );
}

#[test]
fn numeric_mismatch_quick_fix_wraps_compound_value_expressions_in_parentheses() {
    let source = "const main = (): void => {\n    let total: u32 = 0;\n    let offset: i64 = 1;\n    total = offset + 1;\n    console.log(total);\n};\n";
    let uri = Url::parse("file:///workspace/src/main.tyr").unwrap();
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| {
            diagnostic.code == "E0308" && diagnostic.message.contains("type mismatch for `total`")
        })
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let lsp = diagnostic_to_lsp(&uri, source, diagnostic);
    let actions = quick_fixes_for_diagnostics(
        &uri,
        source,
        std::path::Path::new("/workspace/src/main.tyr"),
        &[],
        &[],
        std::slice::from_ref(&lsp),
    );
    assert_eq!(actions.len(), 1, "actions: {actions:#?}");
    let CodeActionOrCommand::CodeAction(action) = &actions[0] else {
        panic!("expected a code action, got {:#?}", actions[0]);
    };
    assert_eq!(action.title, "Cast the expression to `u32`");
    let edits = action
        .edit
        .as_ref()
        .and_then(|edit| edit.changes.as_ref())
        .and_then(|changes| changes.get(&uri))
        .expect("the action should carry an edit for this document");
    assert_eq!(edits.len(), 1);
    assert_eq!(edits[0].new_text, "(offset + 1) as u32");
    let start = position_to_byte_offset(source, edits[0].range.start);
    let end = position_to_byte_offset(source, edits[0].range.end);
    assert_eq!(&source[start..end], "offset + 1");
}

#[test]
fn non_numeric_mismatch_offers_no_cast_quick_fix() {
    let source = "const main = (): void => {\n    const result: i32 = \"not a number\";\n    console.log(result);\n};\n";
    let uri = Url::parse("file:///workspace/src/main.tyr").unwrap();
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E0308")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let lsp = diagnostic_to_lsp(&uri, source, diagnostic);
    let actions = quick_fixes_for_diagnostics(
        &uri,
        source,
        std::path::Path::new("/workspace/src/main.tyr"),
        &[],
        &[],
        std::slice::from_ref(&lsp),
    );
    assert!(actions.is_empty(), "actions: {actions:#?}");
}

#[test]
fn signature_return_type_parser_keeps_promise_payload() {
    assert_eq!(
        crate::server::signature_return_type_from_detail("(value: i32) => Promise<i32>").as_deref(),
        Some("Promise<i32>")
    );
}

/// The quick fix acts on the range the analyzer publishes, so a new diagnostic
/// only inherits it if it anchors on the decorator. Both diagnostics added with
/// the integer-only targets and the `@unique` element rule claim to, and this
/// is the proof rather than the assumption.
#[test]
fn the_new_invalid_target_diagnostics_can_be_fixed_by_removing_the_decorator() {
    for (source, fixed) in [
        (
            "interface Conf { @port() value: f64; }\n",
            "interface Conf { value: f64; }\n",
        ),
        (
            "interface Conf { @powerOfTwo() value: f64; }\n",
            "interface Conf { value: f64; }\n",
        ),
        (
            "interface Conf { @statusCode() value: f64; }\n",
            "interface Conf { value: f64; }\n",
        ),
        (
            "interface Grid { @unique() rows: i32[][]; }\n",
            "interface Grid { rows: i32[][]; }\n",
        ),
    ] {
        let analysis = tyrus_core::analysis::analyze(source);
        let diagnostic = analysis
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.code == "E3161")
            .unwrap_or_else(|| panic!("expected an invalid-target diagnostic for `{source}`"));

        let range = Range::new(
            byte_offset_to_position(source, diagnostic.range.start),
            byte_offset_to_position(source, diagnostic.range.end),
        );
        let edit = crate::server::remove_validator_decorator_edit(source, range)
            .unwrap_or_else(|| panic!("expected a removal edit for `{source}`"));

        let mut applied = source.to_string();
        let start = position_to_byte_offset(source, edit.range.start);
        let end = position_to_byte_offset(source, edit.range.end);
        applied.replace_range(start..end, &edit.new_text);
        assert_eq!(applied, fixed);
        // The fix has to actually fix it, not just delete text.
        assert!(tyrus_core::analysis::analyze(&applied)
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.code != "E3161"));
    }
}

#[test]
fn validator_quick_fix_removes_full_decorator() {
    let source = "interface User { @email() @email(\"invalid e-mail\") email: string; }\n";
    let start = source.rfind("@email").unwrap();
    let range = Range::new(
        byte_offset_to_position(source, start),
        byte_offset_to_position(source, start + "@email".len()),
    );
    let edit = crate::server::remove_validator_decorator_edit(source, range)
        .expect("redundant validator should produce removal edit");
    let mut fixed = source.to_string();
    let edit_start = position_to_byte_offset(source, edit.range.start);
    let edit_end = position_to_byte_offset(source, edit.range.end);
    fixed.replace_range(edit_start..edit_end, &edit.new_text);
    assert_eq!(fixed, "interface User { @email() email: string; }\n");
}

#[test]
fn validator_quick_fix_replaces_obvious_invalid_target() {
    let source = "interface User { @min(3) name: string; }\n";
    let start = source.find("@min").unwrap();
    let range = Range::new(
        byte_offset_to_position(source, start),
        byte_offset_to_position(source, start + "@min".len()),
    );
    let replacement =
        crate::server::invalid_target_validator_replacement("`@min` cannot be used with `string`")
            .expect("string min has minLength replacement");
    assert_eq!(replacement, ("min".to_string(), "minLength".to_string()));
    let edit =
        crate::server::replace_validator_name_edit(source, range, &replacement.0, &replacement.1)
            .expect("validator name should be replaced");
    let mut fixed = source.to_string();
    let edit_start = position_to_byte_offset(source, edit.range.start);
    let edit_end = position_to_byte_offset(source, edit.range.end);
    fixed.replace_range(edit_start..edit_end, &edit.new_text);
    assert_eq!(fixed, "interface User { @minLength(3) name: string; }\n");
}

#[test]
fn validator_quick_fix_adds_custom_message() {
    let source = "interface User { @minLength(3) name: string; @email email: string; }\n";
    let min_start = source.find("@minLength").unwrap();
    let min_range = Range::new(
        byte_offset_to_position(source, min_start),
        byte_offset_to_position(source, min_start + "@minLength".len()),
    );
    let email_start = source.find("@email").unwrap();
    let email_range = Range::new(
        byte_offset_to_position(source, email_start),
        byte_offset_to_position(source, email_start + "@email".len()),
    );

    let min_edit = crate::server::add_validator_message_edit(source, min_range)
        .expect("validator with args should receive appended message");
    let email_edit = crate::server::add_validator_message_edit(source, email_range)
        .expect("validator without args should receive message args");

    let mut fixed = source.to_string();
    let email_insert = position_to_byte_offset(source, email_edit.range.start);
    fixed.replace_range(email_insert..email_insert, &email_edit.new_text);
    let min_insert = position_to_byte_offset(source, min_edit.range.start);
    fixed.replace_range(min_insert..min_insert, &min_edit.new_text);

    assert_eq!(
        fixed,
        "interface User { @minLength(3, \"Validation failed\") name: string; @email(\"Validation failed\") email: string; }\n"
    );
}

#[test]
fn export_interface_edit_inserts_export_before_private_interface() {
    let source = "interface AdminStatus {\n    a: i32;\n}\n";
    let edit = crate::server::export_interface_edit(source, "AdminStatus")
        .expect("private interface should produce export edit");
    let start = position_to_byte_offset(source, edit.range.start);
    let end = position_to_byte_offset(source, edit.range.end);
    let mut fixed = source.to_string();
    fixed.replace_range(start..end, &edit.new_text);
    assert_eq!(fixed, "export interface AdminStatus {\n    a: i32;\n}\n");
}

#[test]
fn inferred_type_hints_only_for_omitted_annotations() {
    let source = concat!(
        "const count = 42;\n",
        "const big = 5000000000;\n",
        "const huge = 3_000_000_000_000_000_000_000;\n",
        "const ratio = 3.14;\n",
        "const label = \"tyrus\";\n",
        "const active = true;\n",
        "const names = [\"a\"];\n",
        "const maybeNames = \"a\".match(/(a)/);\n",
        "const re = /a+/;\n",
        "const annotated: i32 = 7;\n",
    );
    let analysis = analyze(source);
    let hints = inferred_type_hints(source, &analysis);
    let types: Vec<&str> = hints.iter().map(|(_, ty)| ty.as_str()).collect();
    // One hint per inferred binding, in source order, with the right types.
    assert_eq!(
        types,
        vec![
            "i32",
            "i64",
            "i128",
            "f64",
            "string",
            "boolean",
            "string[]",
            "string[]?",
            "Regex"
        ]
    );
    // The explicitly annotated binding gets no hint.
    assert!(!hints.iter().any(|(offset, _)| {
        let prefix = &source[..*offset];
        prefix.ends_with("annotated")
    }));
    // Each hint is anchored just after the binding name.
    let count_offset = source.find("count").unwrap() + "count".len();
    assert!(hints
        .iter()
        .any(|(offset, ty)| *offset == count_offset && ty == "i32"));
}

#[test]
fn fn_return_type_hints_show_the_inferred_return_type_including_void() {
    let source = concat!(
        "function hello() {\n",
        "    console.log(\"hi\");\n",
        "}\n",
        "function double(x: i32) {\n",
        "    return x * 2;\n",
        "}\n",
        "function annotated(): string {\n",
        "    return \"x\";\n",
        "}\n",
    );
    let analysis = analyze(source);
    let hints = fn_return_type_hints(source, &analysis);
    let types: Vec<&str> = hints.iter().map(|(_, ty)| ty.as_str()).collect();
    // Unlike `inferred_type_hints`, `void` is not filtered out here -- seeing
    // it confirms the omitted return type actually resolved, instead of the
    // author having to run the compiler to find out.
    assert_eq!(types, vec!["void", "i32"]);
    // Each hint is anchored just after the parameter list's closing `)`.
    let hello_paren = source.find("hello()").unwrap() + "hello(".len() + 1;
    assert!(hints
        .iter()
        .any(|(offset, ty)| *offset == hello_paren && ty == "void"));
    // A function with an explicit return type gets no hint.
    assert!(!hints.iter().any(|(offset, _)| {
        let prefix = &source[..*offset];
        prefix.ends_with("annotated()")
    }));
}

#[test]
fn inferred_type_hints_use_pipeline_initializer_types() {
    let source = concat!(
        "const double = (value: i32): i32 => value * 2;\n",
        "const increment = (value: i32): i32 => value + 1;\n",
        "const range = (value: i32, max: i32): i32 => value > max ? max : value;\n",
        "const result = 5 |> double |> increment |> double;\n",
        "const ranged = 100 |> range(50);\n",
        "42 |> double |> console.log;\n",
    );
    let analysis = analyze(source);
    let hints = inferred_type_hints(source, &analysis);

    for expected in ["result", "ranged"] {
        let offset = source.find(expected).unwrap() + expected.len();
        assert!(
            hints
                .iter()
                .any(|(hint_offset, ty)| *hint_offset == offset && ty == "i32"),
            "missing inferred pipeline type hint for `{expected}`"
        );
    }
}

#[test]
fn inferred_type_hints_skip_arrow_function_initializers() {
    // An arrow function initializer already spells out its own parameter and
    // return types, so a variable-level hint here would just repeat them:
    // `const load: (value: i32) => Promise<i32> = async (value: i32) => value + 1;`.
    let source = "const load = async (value: i32) => value + 1;\n";
    let analysis = analyze(source);
    let hints = inferred_type_hints(source, &analysis);
    let offset = source.find("load").unwrap() + "load".len();
    assert!(!hints.iter().any(|(hint_offset, _)| *hint_offset == offset));
}

#[test]
fn inferred_type_hints_skip_arrow_function_with_explicit_return_type() {
    let source = "const main = async (): Promise<void> => {};\n";
    let analysis = analyze(source);
    let hints = inferred_type_hints(source, &analysis);
    let offset = source.find("main").unwrap() + "main".len();
    assert!(!hints.iter().any(|(hint_offset, _)| *hint_offset == offset));
}

#[test]
fn inferred_type_hints_skip_bindings_rejected_by_e0310() {
    // An object literal the checker rejects (ambiguous or missing interface
    // match) leaves the binding's type unresolved. The fallback that recovers
    // a type from the initializer's raw expression used to surface the
    // pre-error type (`object`) here instead of showing no hint at all.
    let source = concat!(
        "interface User {\n",
        "    name: string;\n",
        "}\n",
        "\n",
        "export function main() {\n",
        "    const user = { name: \"Eu\" };\n",
        "    console.log(user);\n",
        "}\n",
    );
    let analysis = analyze(source);
    let hints = inferred_type_hints(source, &analysis);
    let offset = source.find("user").unwrap() + "user".len();
    assert!(
        !hints.iter().any(|(hint_offset, _)| *hint_offset == offset),
        "unexpected inlay hint for a binding the checker rejected: {hints:?}"
    );
}

#[test]
fn inferred_type_hints_use_imported_pipeline_function_types() {
    let source = concat!(
        "import { double, range, clamp } from \"./pipe/examples\";\n",
        "const result = 5 |> double |> double;\n",
        "const ranged = 100 |> range(50);\n",
        "const clamped = 80 |> clamp(30, 100);\n",
    );
    let mut import_types = std::collections::HashMap::new();
    import_types.insert(
        "double".to_string(),
        Type::Function {
            params: vec![Type::I64],
            ret: Box::new(Type::I64),
        },
    );
    import_types.insert(
        "range".to_string(),
        Type::Function {
            params: vec![Type::I64, Type::I64],
            ret: Box::new(Type::I64),
        },
    );
    import_types.insert(
        "clamp".to_string(),
        Type::Function {
            params: vec![Type::I64, Type::I64, Type::I64],
            ret: Box::new(Type::I64),
        },
    );
    let analysis = tyrus_core::analysis::analyze_with_imports(
        source,
        &import_types,
        &std::collections::HashMap::new(),
        &std::collections::HashMap::new(),
    );
    let hints = inferred_type_hints(source, &analysis);

    for expected in ["result", "ranged", "clamped"] {
        let offset = source.find(expected).unwrap() + expected.len();
        assert!(
            hints
                .iter()
                .any(|(hint_offset, ty)| *hint_offset == offset && ty == "i64"),
            "missing imported pipeline type hint for `{expected}`"
        );
    }
}

#[test]
fn inferred_type_inlay_hints_keep_space_before_following_tokens() {
    let source = "const array = [\"a\"];\n";
    let offset = source.find("array").unwrap() + "array".len();
    let hint = inferred_type_inlay_hint(source, offset, "string[]");

    match hint.label {
        InlayHintLabel::String(label) => assert_eq!(label, ": string[]"),
        other => panic!("expected string inlay hint label, got {other:?}"),
    }
    assert_eq!(hint.kind, Some(InlayHintKind::TYPE));
    assert_eq!(hint.padding_right, Some(true));
}

#[test]
fn interface_hover_renders_fields_and_link() {
    let source = r#"export interface Account {
    id: i32;
    name: string;
    email: string?;
}"#;
    let analysis = analyze(source);
    let symbol = analysis.symbol_named("Account").unwrap();
    let fields = match symbol.semantic_type.as_ref() {
        Some(tyrus_core::ast::Type::Object(fields)) => fields.clone(),
        other => panic!("expected interface object type, got {other:?}"),
    };
    let markdown = interface_hover_markdown("Account", &fields, None, Some("file:///acc.tyr#L1"));
    assert!(markdown.contains("interface Account {"));
    assert!(markdown.contains("id: i32;"));
    assert!(markdown.contains("name: string;"));
    assert!(markdown.contains("email: string?;"));
    assert!(markdown.contains("[Go to definition](file:///acc.tyr#L1)"));
}

#[test]
fn detects_object_literal_interface_context() {
    let source = "import { Account } from \"./x\";\n\nconst main = (): void => {\n    const account: Account = {\n        \n    };\n};\n";
    // Cursor on the blank line inside the braces.
    let offset = source.find("= {").unwrap() + "= {\n        ".len();
    let (name, existing) = object_literal_context(source, offset).expect("object literal context");
    assert_eq!(name, "Account");
    assert!(existing.is_empty());
}

#[test]
fn object_literal_context_collects_existing_keys() {
    let source = "const a: Account = {\n    id: 1,\n    \n};\n";
    let offset = source.find("id: 1,").unwrap() + "id: 1,\n    ".len();
    let (name, existing) = object_literal_context(source, offset).expect("context");
    assert_eq!(name, "Account");
    assert!(existing.contains("id"));
}

#[test]
fn object_literal_context_ignored_outside_typed_literal() {
    // A bare block is not a typed object literal.
    let source = "const main = (): void => {\n    \n};\n";
    let offset = source.find("=> {").unwrap() + "=> {\n    ".len();
    assert!(object_literal_context(source, offset).is_none());
}

#[test]
fn object_field_items_show_modifiers_types_and_all() {
    let source = "interface Account { readonly id: i32; name: string; nickname?: string; }";
    let analysis = analyze(source);
    let fields = match analysis
        .symbol_named("Account")
        .unwrap()
        .semantic_type
        .as_ref()
    {
        Some(tyrus_core::ast::Type::Object(fields)) => fields.clone(),
        other => panic!("expected object type, got {other:?}"),
    };
    let items = object_field_completion_items(&fields, &std::collections::HashSet::new());
    let labels: Vec<_> = items.iter().map(|item| item.label.clone()).collect();
    // `all` comes first, then each field; optional shows `?` in the label.
    assert_eq!(labels, vec!["all", "id", "name", "nickname?"]);

    let all = &items[0];
    assert_eq!(all.kind, Some(CompletionItemKind::SNIPPET));
    let all_text = all.insert_text.clone().unwrap();
    assert!(all_text.contains("id: ${1},"));
    assert!(all_text.contains("nickname: ${3},"));

    let id = &items[1];
    assert_eq!(id.detail.as_deref(), Some("readonly i32")); // readonly + type
    assert_eq!(id.insert_text.as_deref(), Some("id: "));
    let nickname = items.last().unwrap();
    assert_eq!(nickname.detail.as_deref(), Some("string"));
    assert_eq!(nickname.filter_text.as_deref(), Some("nickname"));
}

#[test]
fn object_field_items_skip_existing_keys() {
    let source = "interface Account { id: i32; name: string; }";
    let analysis = analyze(source);
    let fields = match analysis
        .symbol_named("Account")
        .unwrap()
        .semantic_type
        .as_ref()
    {
        Some(tyrus_core::ast::Type::Object(fields)) => fields.clone(),
        other => panic!("expected object type, got {other:?}"),
    };
    let mut existing = std::collections::HashSet::new();
    existing.insert("id".to_string());
    let items = object_field_completion_items(&fields, &existing);
    // Only one field missing, so no `all` item.
    let labels: Vec<_> = items.iter().map(|item| item.label.clone()).collect();
    assert_eq!(labels, vec!["name"]);
}

#[test]
fn structural_object_completion_exposes_fields_and_projection_methods() {
    let source = "interface Account { readonly id: i32; nickname?: string; }";
    let analysis = analyze(source);
    let fields = match analysis
        .symbol_named("Account")
        .unwrap()
        .semantic_type
        .as_ref()
    {
        Some(Type::Object(fields)) => fields.clone(),
        other => panic!("expected object type, got {other:?}"),
    };
    let items = member_completion_items_for_type(&Type::Object(fields)).unwrap();
    let id = items.iter().find(|item| item.label == "id").unwrap();
    assert_eq!(id.kind, Some(CompletionItemKind::FIELD));
    assert_eq!(id.detail.as_deref(), Some("readonly i32"));
    let nickname = items.iter().find(|item| item.label == "nickname").unwrap();
    assert_eq!(nickname.detail.as_deref(), Some("string?"));
    for method in ["pick", "omit"] {
        let item = items.iter().find(|item| item.label == method).unwrap();
        assert_eq!(item.kind, Some(CompletionItemKind::METHOD));
        assert!(item.detail.as_deref().unwrap().contains("\"id\""));
        assert_eq!(item.insert_text_format, Some(InsertTextFormat::SNIPPET));
    }

    let source = "interface Account { id: i32; nickname?: string; }\nconst account: Account = { id: 1 };\naccount.";
    let analysis = analyze(source);
    let items = member_completion_items(source, source.len(), &analysis).unwrap();
    assert!(items.iter().any(|item| item.label == "id"));
    assert!(items.iter().any(|item| item.label == "pick"));
}

#[test]
fn object_projection_key_completion_recognizes_only_a_direct_receiver() {
    use crate::completion::{
        object_projection_key_completion_receiver, object_projection_type_key_completion_receiver,
    };

    assert_eq!(
        object_projection_key_completion_receiver("account.pick([\"", "account.pick([\"".len()),
        Some("account".to_string())
    );
    assert_eq!(
        object_projection_key_completion_receiver("account.omit([", "account.omit([".len()),
        Some("account".to_string())
    );
    assert!(object_projection_key_completion_receiver(
        "account.pick([\"id\"])",
        "account.pick([\"id\"])".len()
    )
    .is_none());
    assert!(object_projection_key_completion_receiver(
        "makeAccount().pick([",
        "makeAccount().pick([".len()
    )
    .is_none());
    assert_eq!(
        object_projection_type_key_completion_receiver(
            "type Public = Pick<Account, \"",
            "type Public = Pick<Account, \"".len()
        ),
        Some("Account".to_string())
    );
    assert_eq!(
        object_projection_type_key_completion_receiver(
            "type Stored = Optional<Account, ",
            "type Stored = Optional<Account, ".len()
        ),
        Some("Account".to_string())
    );
}

#[test]
fn object_projection_diagnostic_keeps_the_key_range_in_lsp() {
    let source = "interface Account { id: i32; }\nconst run = (account: Account): void => { account.pick([\"missing\"]); };\n";
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E0609")
        .expect("missing projection key diagnostic");
    let uri = Url::parse("file:///workspace/src/main.tyr").unwrap();
    let lsp = diagnostic_to_lsp(&uri, source, diagnostic);
    assert_eq!(lsp.range.start.line, 1);
    assert_eq!(lsp.range.start.character, 56);
    assert_eq!(lsp.range.end.character, 65);
}

#[test]
fn interface_object_snippet_fills_fields() {
    let source = r#"export interface Account {
    id: i32;
    name: string;
}"#;
    let analysis = analyze(source);
    let symbol = analysis.symbol_named("Account").unwrap();
    let fields = match symbol.semantic_type.as_ref() {
        Some(tyrus_core::ast::Type::Object(fields)) => fields.clone(),
        other => panic!("expected interface object type, got {other:?}"),
    };
    let item = interface_object_snippet_item("Account", &fields);
    assert_eq!(item.filter_text.as_deref(), Some("Account"));
    assert_eq!(item.insert_text_format, Some(InsertTextFormat::SNIPPET));
    let text = item.insert_text.unwrap();
    assert!(text.contains("const ${1:value}: Account = {"));
    assert!(text.contains("id: ${2},"));
    assert!(text.contains("name: ${3},"));
}

#[test]
fn interface_object_snippet_handles_empty_interface() {
    let item = interface_object_snippet_item("Empty", &[]);
    assert_eq!(
        item.insert_text.as_deref(),
        Some("const ${1:value}: Empty = {};$0")
    );
}

#[test]
fn interface_hover_without_link_omits_it() {
    let markdown = interface_hover_markdown("Empty", &[], None, None);
    assert!(markdown.contains("interface Empty {}"));
    assert!(!markdown.contains("Go to definition"));
}

#[test]
fn completion_includes_documentation_for_symbols() {
    let source = r#"/**
 * Returns a constant.
 *
 * @param value The input value
 * @returns The same value plus one
 */
const answer = (value: i32): i32 => value + 1;"#;
    let analysis = analyze(source);
    let symbol = analysis.symbol_named("answer").unwrap();
    let item = symbol_completion_item(symbol);
    let docs = match item.documentation {
        Some(Documentation::MarkupContent(content)) => content.value,
        _ => panic!("expected markup documentation"),
    };
    assert!(docs.contains("Returns a constant."));
    assert!(docs.contains("@param value, The input value"));
    assert!(docs.contains("@returns The same value plus one"));
}

#[test]
fn validator_completion_offers_decorators_after_at_sign() {
    let source = "interface UserInput {\n    @em\n    email: string;\n}\n";
    let offset = source.find("@em").unwrap() + "@em".len();
    let items = validator_completion_items(source, offset).expect("validator completions");
    let email = items
        .iter()
        .find(|item| item.label == "email")
        .expect("email completion");
    assert_eq!(email.kind, Some(CompletionItemKind::FUNCTION));
    assert_eq!(email.insert_text.as_deref(), Some("email($0)"));
    assert!(email
        .detail
        .as_deref()
        .is_some_and(|detail| detail.starts_with("@email(")));
}

#[test]
fn validator_hover_renders_signature_and_description() {
    let source = "interface UserInput { @email(\"invalid e-mail\") email: string; }";
    let offset = source.find("email").unwrap();
    let (_, markdown) = validator_hover_at(source, offset).expect("validator hover");
    assert!(markdown.contains("Validates a practical ASCII e-mail address string."));
    assert!(markdown.contains("@email("));
    assert!(markdown.contains("Default message: `value must be a valid e-mail address`"));
    assert!(markdown.contains("Concrete message: `invalid e-mail`"));
}

#[test]
fn validator_hover_renders_concrete_default_message_with_arguments() {
    let source = "interface ProductFilter { @min(5) pageSize: i32; }";
    let offset = source.find("min").unwrap();
    let (_, markdown) = validator_hover_at(source, offset).expect("validator hover");
    assert!(markdown.contains("Concrete message: `value must be greater than or equal to 5`"));
}

#[test]
fn handles_utf16_positions() {
    let source = "Hello, name";
    assert_eq!(
        byte_offset_to_position(source, source.find("name").unwrap()),
        Position::new(0, 7)
    );
    assert_eq!(
        position_to_byte_offset(source, Position::new(0, 7)),
        source.find("name").unwrap()
    );
}

#[test]
fn diagnostics_include_related_information() {
    let source = r#"
        const main = (): void => {
            const name: string = "Ada";
            const moved: string = name;
            console.log(moved);
            console.log(name);
        };
    "#;
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E0382")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let uri = Url::parse("file:///test.tyr").unwrap();
    let lsp = diagnostic_to_lsp(&uri, source, diagnostic);
    assert_eq!(lsp.message, "use of moved value: `name`");
    assert!(!lsp.message.contains("line "));
    assert!(!lsp.message.contains("console.log(name);"));
    assert!(!lsp.message.contains("^^^^"));
    assert!(!lsp.message.contains(" --> "));
    assert!(!lsp.message.contains(" | "));
    let related = lsp.related_information.unwrap();
    assert_eq!(related.len(), 1);
    assert_eq!(related[0].location.uri, uri);
    assert!(related[0].message.contains("value moved here"));
}

#[test]
fn import_alias_diagnostics_point_to_the_module_specifier_and_manifest_entry() {
    let source = "import { value } from \"#missing/value\";\n";
    let declaration_start = source.find("value").unwrap();
    let range = import_source_range(
        source,
        &(declaration_start..declaration_start + 5),
        "#missing/value",
    )
    .expect("the import source literal must have a precise range");
    assert_eq!(&source[range.clone()], "\"#missing/value\"");

    let root = std::env::temp_dir().join(format!(
        "tyrus-lsp-import-alias-related-test-{}",
        std::process::id()
    ));
    let src = root.join("src");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(
        root.join("tyrus.json"),
        r##"{ "imports": { "#missing": "./src/missing" } }"##,
    )
    .unwrap();
    let uri = Url::from_file_path(src.join("main.tyr")).unwrap();
    let analysis = AnalysisDiagnostic {
        code: "E0432".to_string(),
        range,
        severity: DiagnosticSeverity::Error,
        message: "import alias `#missing/value` is not defined in tyrus.json".to_string(),
        related: Vec::new(),
        help: Vec::new(),
    };
    let mut diagnostic = diagnostic_to_lsp(&uri, source, &analysis);
    attach_import_alias_related_information(&mut diagnostic, &uri, source, &analysis);
    let related = diagnostic
        .related_information
        .expect("manifest entry related info");
    assert_eq!(related.len(), 1);
    assert_eq!(
        related[0].location.uri,
        Url::from_file_path(root.join("tyrus.json")).unwrap()
    );
    assert_eq!(
        related[0].message,
        "import alias `#missing` is declared here"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn await_non_promise_diagnostic_exposes_await_range_and_related_expression() {
    let source = "async function load(value: i32): Promise<i32> { return await value; }\n";
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E3001")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let uri = Url::parse("file:///test.tyr").unwrap();
    let lsp = diagnostic_to_lsp(&uri, source, diagnostic);
    let await_start = source.find("await").unwrap();
    let value_start = source.rfind("value").unwrap();
    assert_eq!(
        lsp.range,
        byte_range_to_lsp(source, await_start..await_start + "await".len())
    );
    let related = lsp.related_information.unwrap();
    assert_eq!(related.len(), 1);
    assert_eq!(related[0].location.uri, uri);
    assert_eq!(
        related[0].location.range,
        byte_range_to_lsp(source, value_start..value_start + "value".len())
    );
    assert!(related[0].message.contains("not a `Promise<T>`"));
}

#[test]
fn nested_switch_for_of_await_is_accepted_by_lsp_analysis() {
    let source = "async function step(): Promise<void> { return; }\nasync function run(flag: boolean): Promise<void> { const values: i32[] = [1]; switch (flag) { case true: { for (const value of values) { await step(); console.log(value); } break; } default: { break; } } }\n";
    let analysis = analyze(source);
    assert!(
        !analysis
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "E3002"),
        "diagnostics: {:#?}",
        analysis.diagnostics
    );
}

#[test]
fn nested_if_loop_awaits_are_accepted_by_lsp_analysis() {
    let source = "async function step(): Promise<void> { return; }\nasync function run(values: i32[]): Promise<void> { let index: i32 = 0; while (index < 1) { if (index === 0) { await step(); } index += 1; } do { if (index === 1) { await step(); } index += 1; } while (index < 2); for (let current: i32 = 0; current < 1; current += 1) { if (current === 0) { await step(); } } for (const value of values) { if (value > 0) { await step(); } } }\n";
    let analysis = analyze(source);
    assert!(
        !analysis
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "E3002"),
        "diagnostics: {:#?}",
        analysis.diagnostics
    );
}

#[test]
fn recursively_nested_sibling_await_paths_are_accepted_by_lsp_analysis() {
    let source = "async function step(): Promise<void> { return; }\nasync function run(flag: boolean): Promise<void> { let outer: i32 = 0; while (outer < 2) { outer += 1; let inner: i32 = 0; while (inner < 3) { inner += 1; if (inner === 1) { await step(); continue; } if (inner === 2) { await step(); } } } while (flag) { if (outer > 0) { await step(); break; } else { await step(); break; } } }\n";
    let analysis = analyze(source);
    assert!(
        !analysis
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "E3002"),
        "diagnostics: {:#?}",
        analysis.diagnostics
    );
}

#[test]
fn independent_multi_suspend_branches_are_accepted_by_lsp_analysis() {
    let source = "async function run(flag: boolean): Promise<void> { while (flag) { await Promise.resolve(); if (flag) { const number: i32 = await Promise.resolve<i32>(7); await Promise.resolve(); const text: string = await Promise.resolve<string>(\"then\"); console.log(number); console.log(text); } else { const text: string = await Promise.resolve<string>(\"else\"); const number: i32 = await Promise.resolve<i32>(9); console.log(text); console.log(number); } await Promise.resolve(); break; } }\n";
    let analysis = analyze(source);
    assert!(
        !analysis
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "E3002"),
        "diagnostics: {:#?}",
        analysis.diagnostics
    );
}

#[test]
fn recursive_switch_try_awaits_are_accepted_by_lsp_analysis() {
    let source = "async function step(): Promise<void> { return; }\nasync function run(values: i32[]): Promise<void> { for (const value of values) { try { switch (value) { case 1: { await step(); break; } default: { await step(); } } } catch (error: Error) { console.log(error.message); } finally { console.log(\"cleanup\"); } } }\n";
    let analysis = analyze(source);
    assert!(
        !analysis
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "E3002"),
        "diagnostics: {:#?}",
        analysis.diagnostics
    );
}

#[test]
fn recursive_suspending_catches_are_accepted_by_lsp_analysis() {
    let source = "async function step(shouldFail: boolean): Promise<void> throws Error { if (shouldFail) { const failure: Error = { message: \"boom\", code: \"ERR_BOOM\" }; throw failure; } }\nasync function pause(): Promise<void> { return; }\nasync function run(): Promise<void> { let index: i32 = 0; while (index < 1) { index += 1; try { await step(true); } catch (error: Error) { await pause(); await pause(); console.log(error.message); } finally { console.log(\"cleanup\"); } } }\n";
    let analysis = analyze(source);
    assert!(
        !analysis
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "E3002"),
        "diagnostics: {:#?}",
        analysis.diagnostics
    );
}

#[test]
fn recursive_suspending_finally_is_accepted_by_lsp_analysis() {
    let source = r#"
async function pause(): Promise<void> {}
async function run(): Promise<void> {
    while (true) {
        try { await pause(); break; }
        catch (error: Error) { await pause(); }
        finally { await pause(); }
    }
}
"#;
    assert!(analyze(source).diagnostics.is_empty());
}

#[test]
fn abrupt_completions_through_suspending_finally_are_accepted_by_lsp_analysis() {
    let source = "async function pause(): Promise<void> { return; }\nasync function selected(): Promise<i32> { try { return 7; } catch (error: Error) { return 0; } finally { await pause(); } }\nasync function transferred(flag: boolean): Promise<void> { while (flag) { try { if (flag) { continue; } break; } catch (error: Error) {} finally { await pause(); } } }\n";
    let analysis = analyze(source);
    assert!(
        !analysis
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "E3002"),
        "diagnostics: {:#?}",
        analysis.diagnostics
    );
}

#[test]
fn a_direct_await_inside_switch_is_accepted_by_lsp_analysis() {
    let source = "async function step(): Promise<void> { return; }\nasync function select(flag: boolean): Promise<boolean> { return flag; }\nasync function run(flag: boolean): Promise<void> { if (flag) { switch (await select(flag)) { case await select(flag): { await step(); await step(); break; } default: { await step(); break; } } } }\n";
    let analysis = analyze(source);
    assert!(
        !analysis
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "E3002"),
        "diagnostics: {:#?}",
        analysis.diagnostics
    );
}

#[test]
fn external_thenable_diagnostic_is_shared_with_the_lsp() {
    let source = "interface Thenable { then: (value: i32) => void; } async function load(value: Thenable): Promise<void> { await value; }\n";
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E3008")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let uri = Url::parse("file:///test.tyr").unwrap();
    let lsp = diagnostic_to_lsp(&uri, source, diagnostic);
    let value = source.rfind("value").unwrap();
    assert_eq!(
        lsp.range,
        byte_range_to_lsp(source, value..value + "value".len())
    );
}

#[test]
fn async_return_diagnostics_publish_precise_ranges_and_related_information() {
    let source = "async function load(): Promise<i32> { return \"wrong\"; }\n";
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E3296")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let uri = Url::parse("file:///test.tyr").unwrap();
    let lsp = diagnostic_to_lsp(&uri, source, diagnostic);
    let value_start = source.find("\"wrong\"").unwrap();
    let annotation_start = source.find("Promise<i32>").unwrap();
    assert_eq!(
        lsp.range,
        byte_range_to_lsp(source, value_start..value_start + "\"wrong\"".len())
    );
    let related = lsp.related_information.unwrap();
    assert!(related.iter().any(|information| {
        information.location.range
            == byte_range_to_lsp(
                source,
                annotation_start..annotation_start + "Promise<i32>".len(),
            )
            && information.message.contains("declared here")
    }));
}

#[test]
fn unused_promise_diagnostic_publishes_the_discarded_call_range() {
    let source = "async function load(): Promise<void> {}\nasync function main(): Promise<void> { load(); }\n";
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E3005")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let uri = Url::parse("file:///test.tyr").unwrap();
    let lsp = diagnostic_to_lsp(&uri, source, diagnostic);
    let call_start = source.rfind("load()").unwrap();
    assert_eq!(
        lsp.range,
        byte_range_to_lsp(source, call_start..call_start + "load()".len())
    );
}

#[test]
fn async_try_is_accepted_by_the_lsp_analysis() {
    let source = "async function load(): Promise<void> { try { return; } catch (error: Error) { console.log(error.message); } }\n";
    let analysis = analyze(source);
    assert!(
        analysis.diagnostics.is_empty(),
        "{:#?}",
        analysis.diagnostics
    );
}

#[test]
fn await_missing_expression_diagnostic_exposes_await_range() {
    let source = "async function load(): Promise<void> { await; }\n";
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "async-await-missing-expression")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let uri = Url::parse("file:///test.tyr").unwrap();
    let lsp = diagnostic_to_lsp(&uri, source, diagnostic);
    let await_start = source.find("await").unwrap();
    assert_eq!(
        lsp.range,
        byte_range_to_lsp(source, await_start..await_start + "await".len())
    );
    assert_eq!(lsp.message, "`await` must be followed by an expression");
}

#[test]
fn async_borrow_across_await_diagnostic_exposes_related_await() {
    let source = r#"
        async function main(ready: Promise<void>): Promise<void> {
            const name: string = "Ada";
            const borrowed: &string = &name;
            await ready;
            console.log(borrowed);
        }
    "#;
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E3082")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let uri = Url::parse("file:///test.tyr").unwrap();
    let lsp = diagnostic_to_lsp(&uri, source, diagnostic);
    let await_start = source.find("await").unwrap();
    let related = lsp.related_information.unwrap();
    assert_eq!(related.len(), 1);
    assert_eq!(
        related[0].location.range,
        byte_range_to_lsp(source, await_start..await_start + "await".len())
    );
    assert!(related[0].message.contains("suspension point"));
}

#[test]
fn async_closure_capture_diagnostic_exposes_precise_reference_and_declaration() {
    let source = "function setup(): void {\nconst values: Set<i32> = Set<i32>();\nconst calculate = async (): Promise<i32> => values.size;\nconsole.log(values.size);\n}\n";
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E3085")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let uri = Url::parse("file:///test.tyr").unwrap();
    let lsp = diagnostic_to_lsp(&uri, source, diagnostic);
    let closure_start = source.find("async").unwrap();
    let captured_start = source[closure_start..].find("values").unwrap() + closure_start;
    assert_eq!(
        lsp.range,
        byte_range_to_lsp(source, captured_start..captured_start + "values".len())
    );
    let related = lsp.related_information.unwrap();
    assert_eq!(related.len(), 1);
    let declaration_start = source.find("values").unwrap();
    assert_eq!(
        related[0].location.range,
        byte_range_to_lsp(
            source,
            declaration_start..declaration_start + "values".len()
        )
    );
    assert!(related[0].message.contains("declared here"));
}

#[test]
fn deeply_cloned_string_array_rebind_is_accepted_by_lsp_analysis() {
    let source = "async function load(): Promise<void> {}\nasync function main(): Promise<void> {\nlet values: string[] = [\"before\"];\nawait load();\nvalues = values.concat([\"after\"]);\nconsole.log(values[0]);\n}\n";
    let analysis = analyze(source);
    assert!(
        !analysis
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "E3088"),
        "diagnostics: {:#?}",
        analysis.diagnostics
    );
}

#[test]
fn owned_async_object_field_replacement_is_accepted_by_lsp_analysis() {
    let source = "interface Snapshot { label: string; tags: string[]; }\nasync function load(): Promise<void> {}\nasync function main(): Promise<void> {\nlet snapshot: Snapshot = { label: \"first\", tags: [\"static\"] };\nawait load();\nsnapshot.label = snapshot.label.toUpperCase();\nsnapshot.tags = \"owned,array\".split(\",\");\nsnapshot.tags.push(\"tail\");\nconsole.log(snapshot.tags[2]);\n}\n";
    let analysis = analyze(source);
    assert!(
        analysis.diagnostics.is_empty(),
        "diagnostics: {:#?}",
        analysis.diagnostics
    );
}

#[test]
fn recursively_owned_promise_payload_delegation_is_accepted_by_lsp_analysis() {
    let source = "interface Metadata { label: string; aliases: string[]; note?: string; }\ninterface Result { status: i32; metadata: Metadata; }\nasync function source(label: string): Promise<Result> { return { status: 200, metadata: { label: label.toUpperCase(), aliases: \"ready,done\".split(\",\"), note: label } }; }\nasync function delegated(label: string): Promise<Result> { return await source(label); }\nasync function adopted(label: string): Promise<Result> { return delegated(label); }\nasync function main(): Promise<void> { const result: Result = await adopted(\"value\"); console.log(result.metadata.aliases[1]); await source(\"discarded\"); }\n";
    let analysis = analyze(source);
    assert!(
        analysis.diagnostics.is_empty(),
        "diagnostics: {:#?}",
        analysis.diagnostics
    );
}

#[test]
fn recursive_async_parameter_forms_are_accepted_by_lsp_analysis() {
    let source = "interface Profile { name: string; aliases: string[]; }\nasync function pause(): Promise<void> {}\nasync function defaultProfile(value: Profile = { name: \"Default\", aliases: [\"D\"] }): Promise<string> { await pause(); return value.name; }\nasync function optionalProfile(value?: Profile): Promise<string> { await pause(); return value?.name ?? \"missing\"; }\nasync function arrayPattern([left, right]: string[]): Promise<string> { await pause(); return left + right; }\nasync function objectPattern({ name, aliases }: Profile): Promise<string> { await pause(); return name + aliases[0]; }\nasync function objectRest(...values: Profile[]): Promise<string> { await pause(); return values[0].name; }\n";
    let analysis = analyze(source);
    assert!(
        analysis.diagnostics.is_empty(),
        "diagnostics: {:#?}",
        analysis.diagnostics
    );
}

#[test]
fn multiple_async_closures_with_owned_captures_are_accepted_by_lsp_analysis() {
    let source = "async function pause(): Promise<void> {}\nasync function main(): Promise<void> { const firstPrefix: string = \"first\".toUpperCase(); const secondPrefix: string = \"second\".toUpperCase(); const first = async (suffix: string): Promise<string> => { await pause(); return firstPrefix + suffix; }; const second = async (suffix: string): Promise<string> => { await pause(); return secondPrefix + suffix; }; console.log(await first(\"!\")); console.log(await second(\"?\")); }\n";
    let analysis = analyze(source);
    assert!(
        analysis.diagnostics.is_empty(),
        "diagnostics: {:#?}",
        analysis.diagnostics
    );
}

#[test]
fn null_literal_diagnostic_is_exposed_in_lsp() {
    let source = "const value = null;\n";
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E3080")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let uri = Url::parse("file:///test.tyr").unwrap();
    let lsp = diagnostic_to_lsp(&uri, source, diagnostic);

    assert_eq!(lsp.code, Some(NumberOrString::String("E3080".to_string())));
    assert_eq!(lsp.source.as_deref(), Some("tyrus"));
    assert_eq!(
        lsp.severity,
        Some(tower_lsp::lsp_types::DiagnosticSeverity::ERROR)
    );
}

#[test]
fn lint_diagnostics_publish_warning_severity() {
    let source = "const main = (): void => {\n    const unused: string = \"x\";\n};\n";
    let diagnostics = tyrus_lint::lint_source(source, &tyrus_lint::LintConfig::default());
    let diagnostic = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "no-unused-vars")
        .unwrap_or_else(|| panic!("diagnostics: {diagnostics:#?}"));
    let lsp = lint_diagnostic_to_lsp(source, diagnostic);

    assert_eq!(
        lsp.severity,
        Some(tower_lsp::lsp_types::DiagnosticSeverity::WARNING)
    );
    assert_eq!(lsp.source.as_deref(), Some("tyrus-lint"));
    assert_eq!(
        lsp.code,
        Some(NumberOrString::String("no-unused-vars".to_string()))
    );
}

#[test]
fn return_await_publishes_the_safe_direct_adoption_fix() {
    let source = "async function load(value: Promise<i32>): Promise<i32> { return await value; }\n";
    let diagnostics = tyrus_lint::lint_source(source, &tyrus_lint::LintConfig::default());
    let diagnostic = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "no-unnecessary-await")
        .unwrap_or_else(|| panic!("diagnostics: {diagnostics:#?}"));
    let fix = diagnostic
        .fix
        .as_ref()
        .expect("expected safe direct-adoption fix");
    assert_eq!(&source[fix.range.clone()], "await");
    assert_eq!(fix.replacement, "");
}

#[test]
fn await_outside_async_quick_fix_adds_async_to_enclosing_function() {
    let source = "function load(value: Promise<i32>): Promise<i32> { return await value; }\n";
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E3000")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let uri = Url::parse("file:///test.tyr").unwrap();
    let lsp_diagnostic = diagnostic_to_lsp(&uri, source, diagnostic);
    let mut actions = Vec::new();
    crate::server::push_add_async_code_action(&mut actions, &uri, source, &lsp_diagnostic);
    let [CodeActionOrCommand::CodeAction(action)] = actions.as_slice() else {
        panic!("expected one code action");
    };
    assert_eq!(action.title, "Add `async` to enclosing function");
    let edit = action
        .edit
        .as_ref()
        .and_then(|edit| edit.changes.as_ref())
        .and_then(|changes| changes.get(&uri))
        .and_then(|edits| edits.first())
        .expect("expected edit");
    assert_eq!(edit.new_text, "async ");
    assert_eq!(edit.range, byte_range_to_lsp(source, 0..0));
}

#[test]
fn ambiguous_result_return_offers_ok_and_err_quick_fixes() {
    let source = "function choose(): Result<string, string> { return \"value\"; }\n";
    let uri = Url::parse("file:///test.tyr").unwrap();
    let value_start = source.find("\"value\"").unwrap();
    let diagnostic = Diagnostic::new_simple(
        byte_range_to_lsp(source, value_start..value_start + "\"value\"".len()),
        "ambiguous Result return".to_string(),
    );
    let mut actions = Vec::new();
    crate::server::push_result_variant_code_actions(&mut actions, &uri, source, &diagnostic);
    assert_eq!(actions.len(), 2);
    let titles: Vec<&str> = actions
        .iter()
        .filter_map(|action| match action {
            CodeActionOrCommand::CodeAction(action) => Some(action.title.as_str()),
            CodeActionOrCommand::Command(_) => None,
        })
        .collect();
    assert!(titles.contains(&"Return this value as `Ok(...)`"));
    assert!(titles.contains(&"Return this value as `Err(...)`"));
}

#[test]
fn result_return_constructor_quick_fix_wraps_the_precise_payload_range() {
    let source = "function choose(): Result<string, boolean> { return \"value\"; }\n";
    let uri = Url::parse("file:///test.tyr").unwrap();
    let value_start = source.find("\"value\"").unwrap();
    let diagnostic = Diagnostic::new_simple(
        byte_range_to_lsp(source, value_start..value_start + "\"value\"".len()),
        "Result return requires Ok".to_string(),
    );
    let mut actions = Vec::new();
    crate::server::push_result_constructor_code_action(
        &mut actions,
        &uri,
        source,
        &diagnostic,
        "Ok",
    );
    let CodeActionOrCommand::CodeAction(action) = &actions[0] else {
        panic!("expected a code action");
    };
    let edits = action
        .edit
        .as_ref()
        .and_then(|edit| edit.changes.as_ref())
        .and_then(|changes| changes.get(&uri))
        .expect("expected edits");
    assert_eq!(edits[0].new_text, "Ok(");
    assert_eq!(
        edits[0].range,
        byte_range_to_lsp(source, value_start..value_start)
    );
    assert_eq!(edits[1].new_text, ")");
    assert_eq!(
        edits[1].range,
        byte_range_to_lsp(
            source,
            value_start + "\"value\"".len()..value_start + "\"value\"".len()
        )
    );
}

#[test]
fn void_result_return_quick_fix_replaces_the_bare_return() {
    let source = "function done(): Result<void, string> { return; }\n";
    let uri = Url::parse("file:///test.tyr").unwrap();
    let return_start = source.find("return;").unwrap();
    let diagnostic = Diagnostic::new_simple(
        byte_range_to_lsp(source, return_start..return_start + "return;".len()),
        "Result return requires Ok".to_string(),
    );
    let mut actions = Vec::new();
    crate::server::push_result_void_ok_code_action(&mut actions, &uri, &diagnostic);
    let CodeActionOrCommand::CodeAction(action) = &actions[0] else {
        panic!("expected a code action");
    };
    let edit = action
        .edit
        .as_ref()
        .and_then(|edit| edit.changes.as_ref())
        .and_then(|changes| changes.get(&uri))
        .and_then(|edits| edits.first())
        .expect("expected edit");
    assert_eq!(
        edit.range,
        byte_range_to_lsp(source, return_start..return_start + "return;".len())
    );
    assert_eq!(edit.new_text, "return Ok();");
}

#[test]
fn comptime_dynamic_value_publishes_range_related_help_and_wrapper_fix() {
    let source = "let dynamic: i32 = 21;\nconst result: i32 = comptime(dynamic + 1);\n";
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == tyrus_core::comptime::NON_CONSTANT)
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let dynamic_use = source.rfind("dynamic").unwrap();
    assert_eq!(diagnostic.range, dynamic_use..dynamic_use + "dynamic".len());
    assert!(!diagnostic.related.is_empty());
    assert!(!diagnostic.help.is_empty());

    let uri = Url::parse("file:///test.tyr").unwrap();
    let lsp_diagnostic = diagnostic_to_lsp(&uri, source, diagnostic);
    assert_eq!(
        lsp_diagnostic.range,
        byte_range_to_lsp(source, diagnostic.range.clone())
    );
    assert!(lsp_diagnostic
        .related_information
        .as_ref()
        .is_some_and(|related| !related.is_empty()));
    let mut actions = Vec::new();
    crate::server::push_remove_comptime_wrapper_code_action(
        &mut actions,
        &uri,
        source,
        &lsp_diagnostic,
    );
    let [CodeActionOrCommand::CodeAction(action)] = actions.as_slice() else {
        panic!("expected one comptime code action");
    };
    assert_eq!(action.title, "Evaluate this expression at runtime");
    let edits = action
        .edit
        .as_ref()
        .and_then(|edit| edit.changes.as_ref())
        .and_then(|changes| changes.get(&uri))
        .expect("expected wrapper edits");
    assert_eq!(edits.len(), 2);
    assert_eq!(
        edits[0].range,
        byte_range_to_lsp(
            source,
            source.find("comptime(").unwrap()
                ..source.find("comptime(").unwrap() + "comptime(".len()
        )
    );
    let closing = source.rfind(')').unwrap();
    assert_eq!(
        edits[1].range,
        byte_range_to_lsp(source, closing..closing + 1)
    );
    assert!(edits.iter().all(|edit| edit.new_text.is_empty()));
}

#[test]
fn comptime_evaluation_failure_publishes_the_cause_range_related_info_and_help() {
    let source = "const result: i32 = comptime(42 / 0);\n";
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == tyrus_core::comptime::UNSUPPORTED_VALUE)
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let zero = source.rfind('0').unwrap();
    assert_eq!(diagnostic.range, zero..zero + 1);
    assert!(diagnostic.message.contains("division by zero"));
    assert!(diagnostic
        .related
        .iter()
        .any(|related| related.message.contains("wrapper")));
    assert!(diagnostic.help.iter().any(|help| help.contains("non-zero")));

    let uri = Url::parse("file:///test.tyr").unwrap();
    let lsp_diagnostic = diagnostic_to_lsp(&uri, source, diagnostic);
    assert_eq!(
        lsp_diagnostic.range,
        byte_range_to_lsp(source, zero..zero + 1)
    );
    assert!(lsp_diagnostic
        .related_information
        .as_ref()
        .is_some_and(|related| !related.is_empty()));
}

#[test]
fn comptime_hover_shows_the_evaluated_type_and_bounded_value() {
    let source = "comptime function build(): i32[] { return [20, 22]; }\nconst result: i32[] = comptime(build());\n";
    let analysis = analyze(source);
    assert!(
        analysis.diagnostics.is_empty(),
        "{:#?}",
        analysis.diagnostics
    );
    let start = source.rfind("comptime").unwrap();
    let (range, markdown) =
        crate::positions::comptime_hover_at(&analysis, start + 2).expect("expected comptime hover");
    assert_eq!(range, start..start + "comptime".len());
    assert!(markdown.contains("Evaluated at compile time."));
    assert!(markdown.contains("```tyrus\ni32[]\n```"), "{markdown}");
    assert!(markdown.contains("Value: `[20, 22]`"));
    assert!(
        crate::positions::comptime_hover_at(&analysis, source.rfind("build").unwrap()).is_none()
    );
}

#[test]
fn comptime_hover_truncates_large_values() {
    let value = "a".repeat(200);
    let source = format!("const result: string = comptime(\"{value}\");\n");
    let analysis = analyze(&source);
    assert!(
        analysis.diagnostics.is_empty(),
        "{:#?}",
        analysis.diagnostics
    );
    let start = source.find("comptime").unwrap();
    let (_, markdown) =
        crate::positions::comptime_hover_at(&analysis, start).expect("expected comptime hover");
    assert!(markdown.contains('…'), "{markdown}");
    assert!(markdown.chars().count() < 180, "{markdown}");
}

#[test]
fn unhandled_validation_error_offers_catch_and_propagation_quick_fixes() {
    let source = "const accept = (@min(18) age: i32): void => {};\nconst run = (age: i32): void => {\n    accept(age);\n};\n";
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E3011")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let uri = Url::parse("file:///test.tyr").unwrap();
    let lsp_diagnostic = diagnostic_to_lsp(&uri, source, diagnostic);
    let mut actions = Vec::new();
    crate::server::push_unhandled_throw_code_actions(&mut actions, &uri, source, &lsp_diagnostic);
    assert_eq!(actions.len(), 2);
    let titles = actions
        .iter()
        .map(|action| match action {
            CodeActionOrCommand::CodeAction(action) => action.title.as_str(),
            _ => "",
        })
        .collect::<Vec<_>>();
    assert!(titles.contains(&"Wrap in try/catch for `ValidationError`"));
    assert!(titles.contains(&"Add `throws ValidationError` to enclosing function"));
}

#[test]
fn unhandled_validation_error_in_main_only_offers_catch_quick_fix() {
    let source = "const accept = (@min(18) age: i32): void => {};\nconst main = (): void => {\n    accept(readAge());\n};\n";
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E3011")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let uri = Url::parse("file:///test.tyr").unwrap();
    let lsp_diagnostic = diagnostic_to_lsp(&uri, source, diagnostic);
    let mut actions = Vec::new();
    crate::server::push_unhandled_throw_code_actions(&mut actions, &uri, source, &lsp_diagnostic);
    assert_eq!(actions.len(), 1);
}

#[test]
fn lint_rules_reuse_resolved_editor_analysis_for_native_imports() {
    let source = "import { styleText } from \"tyrus:utils\";\n\n\
                  export const runStyleTextExamples = (): void => {\n\
                      const banner: string = \"Ready\" |> styleText.greenBright.bold;\n\
                      console.log(banner);\n\
                  };\n";
    let mut import_types = std::collections::HashMap::new();
    import_types.insert(
        "styleText".to_string(),
        Type::Named(tyrus_core::style_text::STYLE_TEXT_MARKER.to_string()),
    );
    let analysis = tyrus_core::analysis::analyze_with_imports(
        source,
        &import_types,
        &std::collections::HashMap::new(),
        &std::collections::HashMap::new(),
    );
    assert!(
        !analysis
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "E0599"),
        "analysis diagnostics: {:#?}",
        analysis.diagnostics
    );

    let diagnostics = tyrus_lint::lint_rules_source_with_analysis(
        source,
        &analysis,
        &tyrus_lint::LintConfig::default(),
    );
    assert!(diagnostics.is_empty(), "lint diagnostics: {diagnostics:#?}");
}

#[test]
fn definite_assignment_diagnostics_are_lint_owned_in_lsp() {
    let source =
        "const main = (): void => {\n    let message: string;\n    console.log(message);\n};\n";
    let analysis = analyze(source);
    let core = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E0381")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    assert!(backend::is_lint_owned_analysis_diagnostic(core));

    let diagnostics = tyrus_lint::lint_source(source, &tyrus_lint::LintConfig::default());
    let lint = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "no-uninitialized-variable")
        .unwrap_or_else(|| panic!("diagnostics: {diagnostics:#?}"));
    let lsp = lint_diagnostic_to_lsp(source, lint);

    assert_eq!(lsp.source.as_deref(), Some("tyrus-lint"));
    assert_eq!(
        lsp.code,
        Some(NumberOrString::String(
            "no-uninitialized-variable".to_string()
        ))
    );
    assert_eq!(
        lsp.severity,
        Some(tower_lsp::lsp_types::DiagnosticSeverity::WARNING)
    );
}

#[test]
fn prefer_const_quick_fix_rewrites_let_to_const() {
    let source =
        "const main = (): void => {\n    let retries: i32 = 3;\n    console.log(retries);\n};\n";
    let diagnostics = tyrus_lint::lint_source(source, &tyrus_lint::LintConfig::default());
    let lint = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "prefer-const")
        .unwrap_or_else(|| panic!("diagnostics: {diagnostics:#?}"));
    let fix = lint
        .fix
        .as_ref()
        .expect("expected safe `let` to `const` fix");
    assert_eq!(&source[fix.range.clone()], "let");
    assert_eq!(fix.replacement, "const");

    let uri = Url::parse("file:///test.tyr").unwrap();
    let lsp = lint_diagnostic_to_lsp(source, lint);
    let matched = crate::server::matching_lint_fix(&diagnostics, source, &lsp)
        .expect("expected the published diagnostic to match the lint fix");
    let mut actions = Vec::new();
    crate::server::push_lint_fix_code_action(&mut actions, &uri, source, &lsp, matched);
    let [CodeActionOrCommand::CodeAction(action)] = actions.as_slice() else {
        panic!("expected one code action");
    };
    assert_eq!(action.title, "replace `let` with `const`");
    assert_eq!(action.kind, Some(CodeActionKind::QUICKFIX));
    assert_eq!(action.is_preferred, Some(true));
    assert!(action
        .diagnostics
        .as_ref()
        .is_some_and(|diagnostics| diagnostics.iter().any(|d| d == &lsp)));
    let edit = action
        .edit
        .as_ref()
        .and_then(|edit| edit.changes.as_ref())
        .and_then(|changes| changes.get(&uri))
        .and_then(|edits| edits.first())
        .expect("expected edit");
    assert_eq!(edit.new_text, "const");
    assert_eq!(edit.range, byte_range_to_lsp(source, fix.range.clone()));
}

#[test]
fn reassigned_let_offers_no_prefer_const_quick_fix() {
    let source = "const main = (): void => {\n    let counter: i32 = 0;\n    counter += 1;\n    console.log(counter);\n};\n";
    let diagnostics = tyrus_lint::lint_source(source, &tyrus_lint::LintConfig::default());
    assert!(
        diagnostics
            .iter()
            .all(|diagnostic| diagnostic.code != "prefer-const"),
        "diagnostics: {diagnostics:#?}"
    );
}

#[test]
fn lint_rule_without_fix_offers_no_quick_fix() {
    let source = "const main = (): void => {\n    const unused: string = \"x\";\n};\n";
    let diagnostics = tyrus_lint::lint_source(source, &tyrus_lint::LintConfig::default());
    let lint = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "no-unused-vars")
        .unwrap_or_else(|| panic!("diagnostics: {diagnostics:#?}"));
    let lsp = lint_diagnostic_to_lsp(source, lint);
    assert!(crate::server::matching_lint_fix(&diagnostics, source, &lsp).is_none());
}

#[test]
fn optional_presence_comparison_offers_a_quick_fix() {
    let source = "const check = (value: string?): boolean => value === None;\n";
    let none_start = source.find("None").unwrap();
    let range = byte_range_to_lsp(source, none_start..none_start + 4);
    let edit = crate::server::optional_presence_comparison_edit(source, range)
        .expect("expected optional comparison quick fix");
    assert_eq!(edit.new_text, "!value");
    assert_eq!(
        edit.range,
        byte_range_to_lsp(
            source,
            source.find("value === None").unwrap()..source.find("None").unwrap() + 4
        )
    );

    let source = "const check = (value: string?): boolean => None !== value;\n";
    let none_start = source.find("None").unwrap();
    let range = byte_range_to_lsp(source, none_start..none_start + 4);
    let edit = crate::server::optional_presence_comparison_edit(source, range)
        .expect("expected reversed optional comparison quick fix");
    assert_eq!(edit.new_text, "value");
}

#[test]
fn moved_value_diagnostics_remain_compiler_owned_in_lsp() {
    let source = r#"
        const main = (): void => {
            const name: string = "Ada";
            const moved: string = name;
            console.log(moved);
            console.log(name);
        };
    "#;
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| {
            diagnostic.code == "E0382" && diagnostic.message.contains("use of moved value")
        })
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));

    assert!(!backend::is_lint_owned_analysis_diagnostic(diagnostic));
}

#[test]
fn dropped_value_diagnostic_uses_the_invalid_use_range_in_lsp() {
    let source = r#"
        import { drop } from "tyrus:memory";
        const main = (): void => {
            const token: string = "secret";
            drop(token);
            console.log(token);
        };
    "#;
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.message.contains("use of dropped value: `token`"))
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let uri = Url::parse("file:///workspace/src/main.tyr").unwrap();
    let lsp = diagnostic_to_lsp(&uri, source, diagnostic);
    let invalid_use = source.rfind("token").unwrap();
    assert_eq!(
        lsp.range,
        byte_range_to_lsp(source, invalid_use..invalid_use + "token".len())
    );
    assert_eq!(lsp.related_information.as_ref().map(Vec::len), Some(1));
}

#[test]
fn diagnostic_hover_uses_markdown_with_tyrus_fix_example() {
    let source = r#"
        const main = (): void => {
            const name: string = "Ada";
            const moved: string = name;
            console.log(moved);
            console.log(name);
        };
    "#;
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E0382")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let markdown = diagnostic_hover_markdown(source, diagnostic);
    assert!(markdown.contains("**use of moved value: `name`**"));
    assert!(markdown.contains("`E0382`"));
    assert!(markdown.contains("```\n            console.log(name);"));
    assert!(markdown.contains("^^^^"));
    assert!(markdown.contains("value moved here"));
    assert!(markdown.contains("help: borrow `name` at the move site"));
    assert!(markdown.contains("```tyrus\nconst moved: &string = &name;\n```"));
}

#[test]
fn reference_type_mismatch_diagnostics_include_related_information() {
    let source = r#"
        const copyNewName: string = "TitenQ";
        const copyBorrowedNewName: string = &copyNewName;
    "#;
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| {
            diagnostic.code == "E0308" && diagnostic.message.contains("copyBorrowedNewName")
        })
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let uri = Url::parse("file:///test.tyr").unwrap();
    let lsp = diagnostic_to_lsp(&uri, source, diagnostic);
    assert_eq!(
        lsp.message,
        "mismatched types for `copyBorrowedNewName`: expected `string`, found `&string`"
    );
    assert!(!lsp.message.contains("change the annotation to `&string`"));
    assert!(!lsp.message.contains("line "));
    assert!(!lsp
        .message
        .contains("const copyBorrowedNewName: string = &copyNewName;"));
    assert!(!lsp.message.contains("^^^^"));
    assert!(!lsp.message.contains(" --> "));
    assert!(!lsp.message.contains(" | "));
    let related = lsp.related_information.unwrap();
    assert_eq!(related.len(), 1);
    assert_eq!(related[0].location.uri, uri);
    assert!(related[0].message.contains("creates a borrow"));
}

#[test]
fn completes_http_router_methods() {
    assert_eq!(
        member_completion_receiver("app.", "app.".len()).as_deref(),
        Some("app")
    );
    assert_eq!(
        member_completion_receiver("app?.", "app?.".len()).as_deref(),
        Some("app")
    );
    let items = http_router_completion_items();
    assert_eq!(items.len(), 18);
    // `ws` went unlisted for a while after WebSocket routes shipped, so both
    // later additions are named here rather than only counted.
    for method in ["ws", "docs"] {
        assert!(
            items.iter().any(|item| item.label == method),
            "`{method}` is a router method and must be offered"
        );
    }
    // The server policies are router methods, which is what makes the router
    // the one place a reader consults for what a server enforces. `fetchPolicy`
    // is the odd one and is written here by choice: it governs requests going
    // out rather than coming in, and its effect is the process's, not the
    // router's.
    for policy in ["cors", "fetchPolicy", "rateLimit", "trustedProxies"] {
        assert!(
            items.iter().any(|item| item.label == policy),
            "`{policy}` is a server policy and belongs on the router"
        );
    }
    assert!(
        !items.iter().any(|item| item.label == "securityHeaders"),
        "security headers are written with `reply.header`, not by a router method"
    );
    let start = items
        .iter()
        .find(|item| item.label == "start")
        .expect("`start` is part of the router surface");
    assert_eq!(
        start.detail.as_deref(),
        Some("(port: i32, options?: ServerOptions) => HttpServer")
    );
    let trusted = items
        .iter()
        .find(|item| item.label == "trustedProxies")
        .expect("trustedProxies is part of the router surface");
    assert_eq!(
        trusted.detail.as_deref(),
        Some("(proxies: string[], identityHeader?: string) => void")
    );
    let fetch_policy = items
        .iter()
        .find(|item| item.label == "fetchPolicy")
        .expect("fetchPolicy is part of the router surface");
    assert_eq!(
        fetch_policy.detail.as_deref(),
        Some("(options: FetchPolicyOptions) => void")
    );
    let get = items.iter().find(|item| item.label == "get").unwrap();
    assert_eq!(get.kind, Some(CompletionItemKind::METHOD));
    assert_eq!(
        get.detail.as_deref(),
        Some("(path: string, options: HttpRouteOptions) => void")
    );
    assert_eq!(
        get.insert_text.as_deref(),
        Some("get(${1:path}, ${2:options})")
    );
    let query = items.iter().find(|item| item.label == "query").unwrap();
    assert_eq!(query.kind, Some(CompletionItemKind::METHOD));
    assert_eq!(
        query.detail.as_deref(),
        Some("(path: string, options: HttpRouteOptions) => void")
    );
    assert_eq!(
        query.insert_text.as_deref(),
        Some("query(${1:path}, ${2:options})")
    );
}

#[test]
fn completes_console_methods_as_statement_snippets() {
    let source = "console.";
    let analysis = analyze(source);
    let items = member_completion_items(source, source.len(), &analysis).unwrap();
    let log = items.iter().find(|item| item.label == "log").unwrap();
    assert_eq!(log.kind, Some(CompletionItemKind::METHOD));
    assert_eq!(log.insert_text.as_deref(), Some("log($0);"));
    assert_eq!(log.insert_text_format, Some(InsertTextFormat::SNIPPET));
}

#[test]
fn completes_array_methods() {
    let items = array_completion_items();
    assert_eq!(items.len(), 46);
    let equals = items.iter().find(|item| item.label == "equals").unwrap();
    assert_eq!(equals.detail.as_deref(), Some("(other: T[]) => boolean"));
    assert_eq!(equals.insert_text.as_deref(), Some("equals(${1:other})"));
    let push = items.iter().find(|item| item.label == "push").unwrap();
    assert_eq!(push.kind, Some(CompletionItemKind::METHOD));
    assert_eq!(push.insert_text.as_deref(), Some("push(${1:item})"));
    let zip = items.iter().find(|item| item.label == "zip").unwrap();
    assert_eq!(zip.detail.as_deref(), Some("<U>(other: U[]) => [T, U][]"));
    assert_eq!(zip.insert_text.as_deref(), Some("zip(${1:other})"));
    for removal in ["pop", "shift"] {
        let item = items.iter().find(|item| item.label == removal).unwrap();
        assert_eq!(item.detail.as_deref(), Some("() => T?"));
        let expected = format!("{removal}()");
        assert_eq!(item.insert_text.as_deref(), Some(expected.as_str()));
    }
    let random = items.iter().find(|item| item.label == "random").unwrap();
    assert_eq!(random.detail.as_deref(), Some("() => T?"));
    assert_eq!(random.insert_text.as_deref(), Some("random()"));
    let shuffle = items.iter().find(|item| item.label == "shuffle").unwrap();
    assert_eq!(shuffle.detail.as_deref(), Some("() => T[]"));
    assert_eq!(shuffle.insert_text.as_deref(), Some("shuffle()"));
    let sample = items.iter().find(|item| item.label == "sample").unwrap();
    assert_eq!(
        sample.detail.as_deref(),
        Some("(count: usize, options?: { repeat?: boolean }) => T[]")
    );
    assert_eq!(
        sample.insert_text.as_deref(),
        Some("sample(${1:count}, ${2:options})")
    );
    let map = items.iter().find(|item| item.label == "map").unwrap();
    assert!(map.detail.as_deref().unwrap().contains("<U>"));
    assert_eq!(map.insert_text.as_deref(), Some("map(${1:callback})"));
    assert_eq!(
        items
            .iter()
            .find(|item| item.label == "capacity")
            .unwrap()
            .kind,
        Some(CompletionItemKind::FIELD)
    );
}

#[test]
fn hides_mutating_methods_on_readonly_arrays() {
    let items = non_mutating_array_completion_items();
    // In-place mutators are gone.
    for mutating in [
        "push",
        "pop",
        "shift",
        "unshift",
        "splice",
        "sort",
        "reverse",
        "fill",
        "copyWithin",
    ] {
        assert!(
            !items.iter().any(|item| item.label == mutating),
            "readonly array completion should not offer `{mutating}`"
        );
    }
    // Read-only and fresh-array methods remain.
    for keep in [
        "includes",
        "map",
        "filter",
        "toReversed",
        "toSorted",
        "slice",
    ] {
        assert!(
            items.iter().any(|item| item.label == keep),
            "readonly array completion should still offer `{keep}`"
        );
    }
}

#[test]
fn offers_the_non_mutating_array_surface_on_a_uniform_tuple() {
    let items = member_completion_items_for_type(&Type::Tuple(vec![Type::I32, Type::I32])).unwrap();
    assert!(items.iter().any(|item| item.label == "includes"));
    assert!(items.iter().any(|item| item.label == "map"));
    // Its length is fixed by its type, so nothing may grow or shrink it.
    assert!(!items.iter().any(|item| item.label == "push"));
    assert!(!items.iter().any(|item| item.label == "sort"));
}

#[test]
fn offers_no_surface_on_a_mixed_tuple() {
    // No single element type, so the array surface does not apply.
    assert!(member_completion_items_for_type(&Type::Tuple(vec![Type::I32, Type::Str])).is_none());
}

#[test]
fn completes_segment_tree_lazy_methods() {
    let items = member_completion_items_for_type(&Type::SegmentTreeLazy).unwrap();
    let update_range = items
        .iter()
        .find(|item| item.label == "updateRange")
        .unwrap();
    assert_eq!(
        update_range.detail.as_deref(),
        Some("(from: usize, to: usize, delta: i32) => void")
    );
    assert_eq!(
        update_range.insert_text.as_deref(),
        Some("updateRange(${1:from}, ${2:to}, ${3:delta})")
    );
    assert!(items.iter().any(|item| item.label == "query"));
    assert!(items.iter().any(|item| item.label == "len"));
    assert!(items.iter().any(|item| item.label == "isEmpty"));
}

#[test]
fn completes_sparse_table_methods() {
    let items = member_completion_items_for_type(&Type::SparseTable).unwrap();
    let query = items.iter().find(|item| item.label == "query").unwrap();
    assert_eq!(
        query.detail.as_deref(),
        Some("(from: usize, to: usize) => i32")
    );
    assert_eq!(
        query.insert_text.as_deref(),
        Some("query(${1:from}, ${2:to})")
    );
    assert!(items.iter().any(|item| item.label == "len"));
    assert!(items.iter().any(|item| item.label == "isEmpty"));
    assert!(!items.iter().any(|item| item.label == "update"));
}

#[test]
fn completes_trie_methods() {
    let items = member_completion_items_for_type(&Type::Trie).unwrap();
    let insert = items.iter().find(|item| item.label == "insert").unwrap();
    assert_eq!(insert.detail.as_deref(), Some("(word: string) => void"));
    assert_eq!(insert.insert_text.as_deref(), Some("insert(${1:word})"));
    let starts_with = items
        .iter()
        .find(|item| item.label == "startsWith")
        .unwrap();
    assert_eq!(
        starts_with.detail.as_deref(),
        Some("(prefix: string) => boolean")
    );
    assert_eq!(
        starts_with.insert_text.as_deref(),
        Some("startsWith(${1:prefix})")
    );
    assert!(items.iter().any(|item| item.label == "search"));
    assert!(items.iter().any(|item| item.label == "len"));
    assert!(items.iter().any(|item| item.label == "isEmpty"));
    assert!(items.iter().any(|item| item.label == "clear"));
}

#[test]
fn completes_suffix_tree_methods() {
    let items = member_completion_items_for_type(&Type::SuffixTree).unwrap();
    let get_suffix_array = items
        .iter()
        .find(|item| item.label == "getSuffixArray")
        .unwrap();
    assert_eq!(get_suffix_array.detail.as_deref(), Some("() => usize[]"));
    assert_eq!(
        get_suffix_array.insert_text.as_deref(),
        Some("getSuffixArray()")
    );
    assert_eq!(items.len(), 1);
}

#[test]
fn completes_lca_methods() {
    let items = member_completion_items_for_type(&Type::Lca).unwrap();
    let query = items.iter().find(|item| item.label == "query").unwrap();
    assert_eq!(
        query.detail.as_deref(),
        Some("(u: usize, v: usize) => usize")
    );
    assert_eq!(query.insert_text.as_deref(), Some("query(${1:u}, ${2:v})"));
    assert_eq!(items.len(), 1);
}

#[test]
fn completes_hld_methods() {
    let items = member_completion_items_for_type(&Type::Hld).unwrap();
    let query_path = items.iter().find(|item| item.label == "queryPath").unwrap();
    assert_eq!(
        query_path.detail.as_deref(),
        Some("(u: usize, v: usize) => [usize, usize][]")
    );
    assert_eq!(
        query_path.insert_text.as_deref(),
        Some("queryPath(${1:u}, ${2:v})")
    );
    let position = items.iter().find(|item| item.label == "position").unwrap();
    assert_eq!(position.detail.as_deref(), Some("(v: usize) => usize"));
    assert_eq!(position.insert_text.as_deref(), Some("position(${1:v})"));
    let head = items.iter().find(|item| item.label == "head").unwrap();
    assert_eq!(head.detail.as_deref(), Some("(v: usize) => usize"));
    assert_eq!(head.insert_text.as_deref(), Some("head(${1:v})"));
    assert_eq!(items.len(), 3);
}

#[test]
fn completes_centroid_methods() {
    let items = member_completion_items_for_type(&Type::Centroid).unwrap();
    let parent_of = items.iter().find(|item| item.label == "parentOf").unwrap();
    assert_eq!(parent_of.detail.as_deref(), Some("(v: usize) => usize?"));
    assert_eq!(parent_of.insert_text.as_deref(), Some("parentOf(${1:v})"));
    let depth = items.iter().find(|item| item.label == "depth").unwrap();
    assert_eq!(depth.detail.as_deref(), Some("(v: usize) => usize"));
    assert_eq!(depth.insert_text.as_deref(), Some("depth(${1:v})"));
    assert_eq!(items.len(), 2);
}

#[test]
fn completes_array_static_methods() {
    let source = "const result = Array.";
    let analysis = analyze(source);
    let items = member_completion_items(source, source.len(), &analysis).unwrap();
    let is_array = items.iter().find(|item| item.label == "isArray").unwrap();
    assert_eq!(is_array.kind, Some(CompletionItemKind::METHOD));
    assert_eq!(is_array.detail.as_deref(), Some("(value) => boolean"));
    assert_eq!(is_array.insert_text.as_deref(), Some("isArray(${1:value})"));
}

#[test]
fn completes_array_methods_for_inferred_array_literals() {
    let source = "const values = [1, 2, 3];\nvalues.";
    let analysis = analyze(source);
    let items = member_completion_items(source, source.len(), &analysis).unwrap();

    for expected in ["map", "filter", "reduce", "find"] {
        assert!(
            items.iter().any(|item| item.label == expected),
            "missing array method completion `{expected}`"
        );
    }
}

#[test]
fn array_static_completion_respects_local_shadowing() {
    let source = "const Array: string = \"local\"; Array.";
    let analysis = analyze(source);
    let items = member_completion_items(source, source.len(), &analysis).unwrap();
    assert!(!items.iter().any(|item| item.label == "isArray"));
}

#[test]
fn completes_string_members() {
    let items = string_completion_items();
    let length = items.iter().find(|item| item.label == "length").unwrap();
    assert_eq!(length.kind, Some(CompletionItemKind::FIELD));
    assert_eq!(length.detail.as_deref(), Some("i64"));

    let replace = items.iter().find(|item| item.label == "replace").unwrap();
    assert_eq!(replace.kind, Some(CompletionItemKind::METHOD));
    assert_eq!(
        replace.insert_text.as_deref(),
        Some("replace(${1:search}, ${2:replacement})")
    );
    let trim = items.iter().find(|item| item.label == "trim").unwrap();
    assert_eq!(trim.insert_text.as_deref(), Some("trim()"));

    let match_item = items.iter().find(|item| item.label == "match").unwrap();
    assert_eq!(
        match_item.detail.as_deref(),
        Some("(pattern: Regex) => string[]?")
    );
    assert_eq!(
        match_item.insert_text.as_deref(),
        Some("match(${1:pattern})")
    );
    let split = items.iter().find(|item| item.label == "split").unwrap();
    assert_eq!(
        split.detail.as_deref(),
        Some("(separator: string | Regex) => string[]")
    );
}

#[test]
fn completes_regexp_members() {
    let items = regex_completion_items();
    let exec = items.iter().find(|item| item.label == "exec").unwrap();
    assert_eq!(exec.kind, Some(CompletionItemKind::METHOD));
    assert_eq!(exec.detail.as_deref(), Some("(input: string) => string[]?"));
    assert_eq!(exec.insert_text.as_deref(), Some("exec(${1:input})"));

    let source = items.iter().find(|item| item.label == "source").unwrap();
    assert_eq!(source.kind, Some(CompletionItemKind::FIELD));
    assert_eq!(source.detail.as_deref(), Some("string"));
    let last_index = items.iter().find(|item| item.label == "lastIndex").unwrap();
    assert_eq!(last_index.detail.as_deref(), Some("i32"));
}

#[test]
fn member_completion_does_not_fall_back_to_globals_for_dangling_dot() {
    let source = r#"
        const message: string = "Hello";

        console.log(message.
    "#;
    let analysis = analyze(source);
    let items = member_completion_items(source, source.len(), &analysis).unwrap();

    assert!(items.iter().any(|item| item.label == "charAt"));
    assert!(items.iter().any(|item| item.label == "length"));
    assert!(!items.iter().any(|item| item.label == "import"));
    assert!(!items.iter().any(|item| item.label == "i32"));
}

#[test]
fn member_completion_offers_regexp_members() {
    let source = r#"
        const pattern: Regex = /tyrus/i;

        console.log(pattern.
    "#;
    let analysis = analyze(source);
    let items = member_completion_items(source, source.len(), &analysis).unwrap();

    assert!(items.iter().any(|item| item.label == "test"));
    assert!(items.iter().any(|item| item.label == "exec"));
    assert!(items.iter().any(|item| item.label == "source"));
    assert!(items.iter().any(|item| item.label == "lastIndex"));
    assert!(!items.iter().any(|item| item.label == "charAt"));
}

#[test]
fn completes_keywords_literals_and_types() {
    let keywords = keyword_completion_items();
    for expected in [
        "type",
        "match",
        "ifelse",
        "forof",
        "forin",
        "trycatch",
        "readonly",
        "of",
        "new",
        "None",
        "true",
        "async",
        "await",
        "asyncfn",
        "asyncconst",
    ] {
        assert!(
            keywords.iter().any(|item| item.label == expected),
            "missing keyword completion `{expected}`"
        );
    }
    let if_item = keywords.iter().find(|item| item.label == "if").unwrap();
    assert_eq!(if_item.kind, Some(CompletionItemKind::SNIPPET));
    assert_eq!(
        if_item.insert_text.as_deref(),
        Some("if (${1:condition}) {\n    $0\n}")
    );
    let ifelse = keywords.iter().find(|item| item.label == "ifelse").unwrap();
    assert_eq!(ifelse.kind, Some(CompletionItemKind::SNIPPET));
    assert!(ifelse
        .insert_text
        .as_deref()
        .is_some_and(|text| text.contains("} else {")));
    let forin = keywords.iter().find(|item| item.label == "forin").unwrap();
    assert_eq!(
        forin.insert_text.as_deref(),
        Some("for (const ${1:key} in ${2:object}) {\n    $0\n}")
    );
    let match_item = keywords.iter().find(|item| item.label == "match").unwrap();
    assert_eq!(match_item.kind, Some(CompletionItemKind::SNIPPET));
    assert_eq!(
        match_item.insert_text.as_deref(),
        Some(
            "match (${1:value}) {\n    ${2:case} => {\n        ${3}\n    }\n    _ => {\n        $0\n    }\n}"
        )
    );
    let asyncfn = keywords
        .iter()
        .find(|item| item.label == "asyncfn")
        .unwrap();
    assert_eq!(asyncfn.kind, Some(CompletionItemKind::SNIPPET));
    assert_eq!(
        asyncfn.insert_text.as_deref(),
        Some("async function ${1:name}(${2}): Promise<${3:void}> {\n    $0\n}")
    );
    let asyncconst = keywords
        .iter()
        .find(|item| item.label == "asyncconst")
        .unwrap();
    assert_eq!(asyncconst.kind, Some(CompletionItemKind::SNIPPET));
    assert_eq!(
        asyncconst.insert_text.as_deref(),
        Some("const ${1:name} = async (${2}): Promise<${3:void}> => {\n    $0\n};")
    );
    let console = keywords
        .iter()
        .find(|item| item.label == "console.log")
        .unwrap();
    assert_eq!(console.kind, Some(CompletionItemKind::FUNCTION));
    assert_eq!(console.insert_text.as_deref(), Some("console.log($0);"));

    let source = r#"
        interface User { name: string; }
    "#;
    let types = type_completion_items(source);
    let result = types.iter().find(|item| item.label == "Result").unwrap();
    assert_eq!(
        result.detail.as_deref(),
        Some("success-or-error result type")
    );
    for expected in [
        "i32",
        "i128",
        "u32",
        "u64",
        "u128",
        "f128",
        "decimal",
        "string",
        "unknown",
        "never",
        "Array",
        "Promise",
        "Error",
        "AggregateError",
        "HttpRouter",
        "User",
        "Result",
    ] {
        assert!(
            types.iter().any(|item| item.label == expected),
            "missing type completion `{expected}`"
        );
    }
}

#[test]
fn native_promise_hover_describes_current_support() {
    let source = "const value: Promise<i32> = getValue();\n";
    let offset = source.find("Promise").unwrap();
    let (range, markdown) = crate::server::native_promise_hover_at(source, offset).unwrap();
    assert_eq!(range, offset..offset + "Promise".len());
    assert!(markdown.contains("Promise<T>"));
    assert!(markdown.contains("native asynchronous result type"));
    assert!(markdown.contains("failure propagation"));
}

#[test]
fn result_hover_describes_success_and_error_payloads() {
    let source = "const value: Result<i32, string> = load();\n";
    let offset = source.find("Result").unwrap();
    let (range, markdown) = crate::server::native_promise_hover_at(source, offset).unwrap();
    assert_eq!(range, offset..offset + "Result".len());
    assert!(markdown.contains("Result<T, E>"));
    assert!(markdown.contains("success value"));
    assert!(markdown.contains("`match`"));
}

#[test]
fn native_async_error_hovers_show_public_fields() {
    let source = "type Failure = Error | AggregateError;\n";
    let error_offset = source.find("Error").unwrap();
    let (_, error) = crate::server::native_promise_hover_at(source, error_offset).unwrap();
    assert!(error.contains("readonly message: string"));
    let aggregate_offset = source.find("AggregateError").unwrap();
    let (_, aggregate) = crate::server::native_promise_hover_at(source, aggregate_offset).unwrap();
    assert!(aggregate.contains("readonly errors: Error[]"));
}

#[test]
fn promise_static_completion_lists_native_methods() {
    let source = "const value = Promise.";
    let analysis = analyze(source);
    let items = member_completion_items(source, source.len(), &analysis).unwrap();
    for expected in [
        "resolve",
        "reject",
        "all",
        "allSettled",
        "any",
        "race",
        "withResolvers",
    ] {
        assert!(
            items.iter().any(|item| item.label == expected),
            "missing Promise static completion `{expected}`"
        );
    }
    assert!(items
        .iter()
        .find(|item| item.label == "all")
        .and_then(|item| item.documentation.as_ref())
        .is_some());
}

#[test]
fn promise_instance_completion_lists_native_methods() {
    let source = "const task: Promise<i32> = getTask();\ntask.";
    let analysis = analyze(source);
    let items = member_completion_items(source, source.len(), &analysis).unwrap();
    for expected in ["then", "catch", "finally"] {
        assert!(
            items.iter().any(|item| item.label == expected),
            "missing Promise instance completion `{expected}`"
        );
    }
    let then = items.iter().find(|item| item.label == "then").unwrap();
    assert!(then
        .detail
        .as_deref()
        .is_some_and(|detail| detail.contains("value: i32")));
}

#[test]
fn promise_calls_expose_native_signature_help_metadata() {
    let source = "const failure: Error = { message: \"boom\", code: \"ERR_BOOM\" }; Promise.reject(failure);";
    let analysis = analyze(source);
    let call = analysis
        .call_sites
        .iter()
        .find(|call| call.callee == "Promise.reject")
        .unwrap();
    assert_eq!(call.arguments.len(), 1);
    let signature = crate::backend::native_promise_call_signature(&call.callee).unwrap();
    assert_eq!(signature.parameters, vec!["reason"]);
    assert!(signature.detail.unwrap().contains("reason: Error"));
    let then = crate::backend::native_promise_call_signature("then").unwrap();
    assert_eq!(then.parameters, vec!["onFulfilled"]);
    assert!(then.detail.unwrap().contains("Promise<U>"));
}

#[test]
fn task_sleep_native_metadata_exposes_synchronous_signature() {
    assert_eq!(
        crate::native::native_import_detail("tyrus:task", "sleep"),
        Some("(ms: u64) => void")
    );
    assert_eq!(
        crate::native::native_parameter_names("tyrus:task", "sleep"),
        Some(vec!["ms".to_string()])
    );
    assert_eq!(
        crate::native::native_import_example("tyrus:task", "sleep", "delay"),
        Some("delay(500);".to_string())
    );
}

#[test]
fn task_sleep_async_native_metadata_exposes_promise_signature() {
    assert_eq!(
        crate::native::native_import_detail("tyrus:task", "sleepAsync"),
        Some("(ms: u64) => Promise<void>")
    );
    assert_eq!(
        crate::native::native_parameter_names("tyrus:task", "sleepAsync"),
        Some(vec!["ms".to_string()])
    );
    assert_eq!(
        crate::native::native_import_example("tyrus:task", "sleepAsync", "delay"),
        Some("await delay(500);".to_string())
    );
}

#[test]
fn tasks_cancel_native_metadata_exposes_generic_promise_signature() {
    assert_eq!(
        crate::native::native_import_detail("tyrus:task", "cancel"),
        Some("<T>(promise: Promise<T>, reason: string) => boolean")
    );
    assert_eq!(
        crate::native::native_parameter_names("tyrus:task", "cancel"),
        Some(vec!["promise".to_string(), "reason".to_string()])
    );
    assert_eq!(
        crate::native::native_import_example("tyrus:task", "cancel", "stop"),
        Some("const cancelled: boolean = stop(operation, \"Cancelled by caller\");".to_string())
    );
}

#[test]
fn tasks_spawn_native_metadata_exposes_generic_join_handle_signature() {
    assert_eq!(
        crate::native::native_import_detail("tyrus:task", "spawn"),
        Some("<T>(task: () => Promise<T>) => JoinHandle<T>")
    );
    assert_eq!(
        crate::native::native_parameter_names("tyrus:task", "spawn"),
        Some(vec!["task".to_string()])
    );
    assert!(
        crate::native::native_import_example("tyrus:task", "spawn", "run")
            .unwrap()
            .contains("run(async")
    );
}

#[test]
fn join_handle_completion_exposes_join_and_abort() {
    let items = crate::completion::join_handle_completion_items(&Type::I32);
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].label, "join");
    assert_eq!(items[0].detail.as_deref(), Some("() => Promise<i32>"));
    assert_eq!(items[1].label, "abort");
    assert_eq!(items[1].detail.as_deref(), Some("() => void"));
}

#[test]
fn rejects_empty_or_synthetic_inlay_argument_ranges() {
    let source = "const main = (): void => {\n    formatMessage(message);\n};";
    let valid = source.find("message").unwrap()..source.find("message").unwrap() + "message".len();
    let synthetic = source.len()..source.len();

    assert!(is_valid_inlay_argument_range(
        source,
        &valid,
        0,
        source.len()
    ));
    assert!(!is_valid_inlay_argument_range(
        source,
        &synthetic,
        0,
        source.len()
    ));
    assert!(!is_valid_inlay_argument_range(
        source,
        &(10..10),
        0,
        source.len()
    ));

    let closing_brace = source.find("};").unwrap()..source.find("};").unwrap() + 1;
    assert!(!is_valid_inlay_argument_range(
        source,
        &closing_brace,
        0,
        source.len()
    ));
}

#[test]
fn builds_relative_module_paths() {
    let current = Path::new("/workspace/src/main.tyr");
    let target = Path::new("/workspace/src/functions/greetings.tyr");
    assert_eq!(
        relative_module_source(current, target).as_deref(),
        Some("./functions/greetings")
    );
}

#[test]
fn exposes_native_module_signatures() {
    assert_eq!(
        native_import_type("tyrus:fs", "writeFileSync")
            .unwrap()
            .to_string(),
        "(string, string, string) => void"
    );
    assert_eq!(
        native_import_detail("tyrus:fs", "writeFileSync"),
        Some("(path: string, data: string, encoding: string) => void")
    );
    assert!(native_import_type("tyrus:fs", "missing").is_none());
    assert_eq!(
        native_import_detail("tyrus:http", "createRouter"),
        Some("() => HttpRouter")
    );
    assert_eq!(
        native_import_type("tyrus:http", "HttpStatus")
            .unwrap()
            .to_string(),
        "HttpStatus"
    );
    assert_eq!(
        native_import_detail("tyrus:http", "HttpStatus"),
        Some("enum HttpStatus")
    );
    assert_eq!(
        native_import_type("tyrus:http", "HttpReply")
            .unwrap()
            .to_string(),
        "HttpReply"
    );
    assert_eq!(
        native_import_detail("tyrus:http", "HttpReply"),
        Some("type HttpReply<T>")
    );
    assert_eq!(
        native_import_type("tyrus:http", "HttpRouter")
            .unwrap()
            .to_string(),
        "HttpRouter"
    );
    assert_eq!(
        native_import_detail("tyrus:http", "HttpRouter"),
        Some("type HttpRouter")
    );
    for name in [
        "HttpRequest",
        "HttpResponse",
        "CorsOptions",
        "CookieOptions",
    ] {
        let detail = format!("interface {name}");
        assert_eq!(
            native_import_type("tyrus:http", name).unwrap().to_string(),
            name
        );
        assert_eq!(
            native_import_detail("tyrus:http", name),
            Some(detail.as_str())
        );
    }
    assert!(native_import_type("tyrus:http", "ErrorResponse").is_none());
    assert!(native_import_detail("tyrus:http", "ErrorResponse").is_none());
    assert!(native_import_type("tyrus:http", "serve").is_none());
    assert!(native_import_detail("tyrus:http", "serve").is_none());
    assert_eq!(
        native_import_type("tyrus:net", "ping").unwrap().to_string(),
        "(string, u64?) => Promise<u64>"
    );
    assert_eq!(
        native_import_detail("tyrus:net", "UdpSocket"),
        Some("type UdpSocket")
    );
    assert_eq!(
        native_import_detail("tyrus:net", "ping"),
        Some("(address: string, timeoutMs?: u64) => Promise<u64> throws NetError")
    );
    assert_eq!(
        crate::native::native_parameter_names("tyrus:net", "ping"),
        Some(vec!["address".to_string(), "timeoutMs".to_string()])
    );
    assert_eq!(
        native_import_type("tyrus:net", "NetError")
            .unwrap()
            .to_string(),
        "NetError"
    );
    assert_eq!(
        native_import_type("tyrus:temporal", "PlainDate")
            .unwrap()
            .to_string(),
        "PlainDate"
    );
    assert_eq!(
        native_import_detail("tyrus:temporal", "plainDateFrom"),
        Some("(value: string) => PlainDate throws TemporalError")
    );
    assert_eq!(
        native_import_type("tyrus:temporal", "plainDateAddDays")
            .unwrap()
            .to_string(),
        "(PlainDate, i64) => PlainDate"
    );
    assert_eq!(
        native_import_detail("tyrus:temporal", "plainDateDaysUntil"),
        Some("(start: PlainDate, end: PlainDate) => i64 throws TemporalError")
    );
    assert_eq!(
        native_import_detail("tyrus:temporal", "plainDateDayOfWeek"),
        Some("(date: PlainDate) => u32 throws TemporalError")
    );
    assert_eq!(
        native_import_type("tyrus:temporal", "PlainTime")
            .unwrap()
            .to_string(),
        "PlainTime"
    );
    assert_eq!(
        native_import_detail("tyrus:temporal", "plainTimeFrom"),
        Some("(value: string) => PlainTime throws TemporalError")
    );
    assert_eq!(
        native_import_detail("tyrus:temporal", "plainTimeSecondsUntil"),
        Some("(start: PlainTime, end: PlainTime) => i64 throws TemporalError")
    );
    assert_eq!(
        native_import_detail("tyrus:temporal", "plainTimeAddNanoseconds"),
        Some("(time: PlainTime, nanoseconds: i64) => PlainTime throws TemporalError")
    );
    assert!(native_enum_member_names("tyrus:temporal", "TimeZone")
        .unwrap()
        .iter()
        .any(|name| name == "Europe_Paris"));
    // tyrus:cli prompts resolve to their options-object function signatures.
    assert_eq!(
        native_import_type("tyrus:cli", "multiselect")
            .unwrap()
            .to_string(),
        "(MultiSelectOptions) => string[]"
    );
    assert_eq!(
        native_import_detail("tyrus:cli", "confirm"),
        Some("(options: ConfirmOptions) => boolean")
    );
    assert_eq!(
        native_import_type("tyrus:cli", "isTTY")
            .unwrap()
            .to_string(),
        "() => boolean"
    );
    assert_eq!(
        native_import_detail("tyrus:cli", "isTTY"),
        Some("() => boolean - true when stdout is an interactive terminal")
    );
    assert_eq!(
        native_import_type("tyrus:utils", "figlet")
            .unwrap()
            .to_string(),
        "__Figlet"
    );
    assert_eq!(
        native_import_detail("tyrus:utils", "figlet"),
        Some("(text: string, font?: \"standard\" | \"small\" | \"big\" | \"slant\") => string")
    );
    assert_eq!(
        native_import_type("tyrus:algorithm", "suffixArray")
            .unwrap()
            .to_string(),
        "(string) => usize[]"
    );
    assert_eq!(
        native_import_detail("tyrus:algorithm", "suffixArray"),
        Some(
            "(text: string) => usize[], starting indices of every suffix sorted lexicographically (direct O(n² log n) construction)"
        )
    );
    assert_eq!(
        native_import_example("tyrus:algorithm", "suffixArray", "suffixArray").as_deref(),
        Some("const indices: usize[] = suffixArray(\"banana\");")
    );
    assert_eq!(
        native_import_type("tyrus:algorithm", "suffixTreeUkkonen")
            .unwrap()
            .to_string(),
        "(string) => SuffixTree"
    );
    assert_eq!(
        native_import_detail("tyrus:algorithm", "suffixTreeUkkonen"),
        Some(
            "(text: string) => SuffixTree, suffix tree over a string built with Ukkonen's linear-time algorithm (getSuffixArray)"
        )
    );
    assert_eq!(
        native_import_type("tyrus:algorithm", "SuffixTree")
            .unwrap()
            .to_string(),
        "SuffixTree"
    );
    assert_eq!(
        native_import_example("tyrus:algorithm", "suffixTreeUkkonen", "suffixTreeUkkonen")
            .as_deref(),
        Some("const tree: SuffixTree = suffixTreeUkkonen(\"banana\");")
    );
    assert_eq!(
        native_import_type("tyrus:algorithm", "lcaBinaryLifting")
            .unwrap()
            .to_string(),
        "(usize[][], usize) => Lca"
    );
    assert_eq!(
        native_import_detail("tyrus:algorithm", "lcaBinaryLifting"),
        Some(
            "(adj: usize[][], root: usize) => Lca, lowest common ancestor tables built with binary lifting (query)"
        )
    );
    assert_eq!(
        native_import_type("tyrus:algorithm", "Lca")
            .unwrap()
            .to_string(),
        "Lca"
    );
    assert_eq!(
        native_import_example("tyrus:algorithm", "lcaBinaryLifting", "lcaBinaryLifting").as_deref(),
        Some("const lca: Lca = lcaBinaryLifting([[1], [0, 2], [1]], 0);")
    );
    assert_eq!(
        native_import_type("tyrus:algorithm", "heavyLightDecomposition")
            .unwrap()
            .to_string(),
        "(usize[][], usize) => Hld"
    );
    assert_eq!(
        native_import_detail("tyrus:algorithm", "heavyLightDecomposition"),
        Some(
            "(adj: usize[][], root: usize) => Hld, heavy-light decomposition over a tree (queryPath, position, head)"
        )
    );
    assert_eq!(
        native_import_type("tyrus:algorithm", "Hld")
            .unwrap()
            .to_string(),
        "Hld"
    );
    assert_eq!(
        native_import_example(
            "tyrus:algorithm",
            "heavyLightDecomposition",
            "heavyLightDecomposition"
        )
        .as_deref(),
        Some("const hld: Hld = heavyLightDecomposition([[1], [0, 2], [1]], 0);")
    );
    assert_eq!(
        native_import_type("tyrus:algorithm", "centroidDecomposition")
            .unwrap()
            .to_string(),
        "(usize[][]) => Centroid"
    );
    assert_eq!(
        native_import_detail("tyrus:algorithm", "centroidDecomposition"),
        Some("(adj: usize[][]) => Centroid, centroid decomposition over a tree (parentOf, depth)")
    );
    assert_eq!(
        native_import_type("tyrus:algorithm", "Centroid")
            .unwrap()
            .to_string(),
        "Centroid"
    );
    assert_eq!(
        native_import_example(
            "tyrus:algorithm",
            "centroidDecomposition",
            "centroidDecomposition"
        )
        .as_deref(),
        Some("const ct: Centroid = centroidDecomposition([[1], [0, 2], [1]]);")
    );
    // Data-structure types resolve through the compiler's native export table
    // (single source of truth), not the editor-specific signature map.
    assert_eq!(
        native_import_type("tyrus:algorithm", "Graph")
            .unwrap()
            .to_string(),
        "() => Graph"
    );
    assert_eq!(
        native_import_type("tyrus:algorithm", "UnionFind")
            .unwrap()
            .to_string(),
        "(usize) => UnionFind"
    );
    assert!(native_import_type("tyrus:cli", "missing").is_none());
    assert!(native_exports()
        .iter()
        .any(|export| export.name == "select"));
    assert!(native_exports()
        .iter()
        .any(|export| export.name == "suffixArray" && export.kind == SymbolKind::Function));
    assert!(native_exports()
        .iter()
        .any(|export| export.name == "suffixTreeUkkonen" && export.kind == SymbolKind::Function));
    assert!(native_exports()
        .iter()
        .any(|export| export.name == "lcaBinaryLifting" && export.kind == SymbolKind::Function));
    assert!(native_exports()
        .iter()
        .any(|export| export.name == "Lca" && export.kind == SymbolKind::TypeAlias));
    assert!(native_exports()
        .iter()
        .any(|export| export.name == "heavyLightDecomposition"
            && export.kind == SymbolKind::Function));
    assert!(native_exports()
        .iter()
        .any(|export| export.name == "Hld" && export.kind == SymbolKind::TypeAlias));
    assert!(native_exports().iter().any(
        |export| export.name == "centroidDecomposition" && export.kind == SymbolKind::Function
    ));
    assert!(native_exports()
        .iter()
        .any(|export| export.name == "Centroid" && export.kind == SymbolKind::TypeAlias));
    assert!(native_exports()
        .iter()
        .any(|export| export.name == "HttpStatus" && export.kind == SymbolKind::Enum));
    assert!(native_exports()
        .iter()
        .any(|export| export.name == "HttpReply" && export.kind == SymbolKind::TypeAlias));
    assert!(native_exports()
        .iter()
        .any(|export| export.name == "HttpRouter" && export.kind == SymbolKind::TypeAlias));
    for name in [
        "HttpRequest",
        "HttpResponse",
        "CorsOptions",
        "CookieOptions",
    ] {
        assert!(native_exports()
            .iter()
            .any(|export| export.name == name && export.kind == SymbolKind::Interface));
    }
    assert!(!native_exports()
        .iter()
        .any(|export| export.name == "ErrorResponse"));
}

#[test]
fn exposes_stream_capability_types() {
    for (name, detail, example) in [
        (
            "ReadableStream",
            "type ReadableStream<T>",
            "type Input = ReadableStream<u8[]>;",
        ),
        (
            "WritableStream",
            "type WritableStream<T>",
            "type Output = WritableStream<u8[]>;",
        ),
        (
            "DuplexStream",
            "type DuplexStream<TRead, TWrite>",
            "type Connection = DuplexStream<u8[], u8[]>;",
        ),
        (
            "TransformStream",
            "type TransformStream<TInput, TOutput>",
            "type Codec = TransformStream<string, u8[]>;",
        ),
    ] {
        assert_eq!(
            native_import_type("tyrus:stream", name)
                .unwrap()
                .to_string(),
            name
        );
        assert_eq!(native_import_detail("tyrus:stream", name), Some(detail));
        assert_eq!(
            native_parameter_names("tyrus:stream", name),
            Some(Vec::new())
        );
        assert_eq!(
            native_import_example("tyrus:stream", name, name).as_deref(),
            Some(example)
        );
        assert!(native_exports()
            .iter()
            .any(|export| export.uri.as_str() == "tyrus:stream"
                && export.name == name
                && export.kind == SymbolKind::TypeAlias));
    }
    assert_eq!(
        native_import_detail("tyrus:stream", "StreamError"),
        Some("interface StreamError { readonly code: string, readonly message: string }")
    );
    assert!(native_exports()
        .iter()
        .any(|export| export.uri.as_str() == "tyrus:stream"
            && export.name == "StreamError"
            && export.kind == SymbolKind::Interface));
}

#[test]
fn completes_stream_capability_members_with_substituted_types() {
    let readable = member_completion_items_for_type(&Type::Apply {
        name: "ReadableStream".to_string(),
        args: vec![Type::Array(Box::new(Type::U8))],
    })
    .unwrap();
    assert!(
        readable
            .iter()
            .any(|item| item.label == "read"
                && item.detail.as_deref() == Some("() => Promise<u8[]?>"))
    );
    assert!(readable.iter().any(|item| item.label == "pipeTo"
        && item.detail.as_deref() == Some("(destination: WritableStream<u8[]>) => Promise<void>")));

    let transform = member_completion_items_for_type(&Type::Apply {
        name: "TransformStream".to_string(),
        args: vec![Type::Str, Type::Array(Box::new(Type::U8))],
    })
    .unwrap();
    assert!(transform
        .iter()
        .any(|item| item.label == "writable"
            && item.detail.as_deref() == Some("WritableStream<string>")));
    assert!(transform
        .iter()
        .any(|item| item.label == "readable"
            && item.detail.as_deref() == Some("ReadableStream<u8[]>")));
}

// `add_import_diagnostics` treats a `tyrus:` import's object type as a usable
// type name only when the type checker also receives its interface fields,
// giving it just `import_types` (a bare `Type::Named("Duration")`) leaves
// `check_type_name` with no interface to find, so the editor raised a
// spurious E0412 on code the CLI compiles cleanly (`tyrus check` resolves
// these fields through the same `native_export_info` data).
#[test]
fn temporal_object_annotation_needs_interface_fields_to_avoid_e0412() {
    let source = r#"
        import { Duration } from "tyrus:temporal";

        const oneDay: Duration = {
            years: 0,
            months: 0,
            weeks: 0,
            days: 1,
            hours: 0,
            minutes: 0,
            seconds: 0,
            milliseconds: 0,
            microseconds: 0,
            nanoseconds: 0,
        };
    "#;
    let import_types: HashMap<String, Type> =
        HashMap::from([("Duration".to_string(), Type::Named("Duration".to_string()))]);

    let (_, fields, _) =
        tyrus_core::module_loader::native_export_info("tyrus:temporal", "Duration")
            .expect("tyrus:temporal should export `Duration`");
    let fields = fields.expect("`Duration` should carry interface fields");

    // Without the fields (the pre-fix state), the annotation is unresolved.
    let without_fields = tyrus_core::analysis::analyze_with_imports(
        source,
        &import_types,
        &HashMap::new(),
        &HashMap::new(),
    );
    assert!(
        without_fields
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "E0412"
                && diagnostic.message.contains("Duration")),
        "expected E0412 without interface fields: {:#?}",
        without_fields.diagnostics
    );

    // With the fields wired in (what the fix in add_import_diagnostics does
    // for every `tyrus:` object export), the annotation resolves cleanly.
    let import_interfaces: HashMap<String, Vec<Field>> =
        HashMap::from([("Duration".to_string(), fields)]);
    let with_fields = tyrus_core::analysis::analyze_with_imports(
        source,
        &import_types,
        &import_interfaces,
        &HashMap::new(),
    );
    assert!(
        !with_fields
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "E0412"),
        "unexpected E0412 with interface fields: {:#?}",
        with_fields.diagnostics
    );
}

#[test]
fn indexes_native_exports_for_auto_import() {
    let exports = native_exports();
    let write_file = exports
        .iter()
        .find(|export| export.name == "writeFileSync")
        .unwrap();

    assert_eq!(
        write_file.ty,
        "(path: string, data: string, encoding: string) => void"
    );
    assert_eq!(
        import_source_for_export(None, &write_file.uri).as_deref(),
        Some("tyrus:fs")
    );
}

#[test]
fn native_algorithm_study_result_metadata_exposes_fields() {
    let source = "import { BubbleSortInfo, bubbleSortInfo } from \"tyrus:algorithm\";\nconst run = (): void => { const info: BubbleSortInfo = bubbleSortInfo([4, 1, 3, 2]); console.log(info.comparisonCount, info.passCount); };\n";
    let names = ["BubbleSortInfo", "bubbleSortInfo"];
    let mut types = std::collections::HashMap::new();
    let mut interfaces = std::collections::HashMap::new();
    for name in names {
        types.insert(
            name.to_string(),
            native_import_type("tyrus:algorithm", name).expect("native export type"),
        );
        if let Some((_, Some(fields), _)) =
            tyrus_core::module_loader::native_export_info("tyrus:algorithm", name)
        {
            interfaces.insert(name.to_string(), fields);
        }
    }
    let analysis = tyrus_core::analysis::analyze_with_context(
        source,
        tyrus_core::analysis::AnalyzeContext {
            import_types: Some(&types),
            import_interfaces: Some(&interfaces),
            ..tyrus_core::analysis::AnalyzeContext::default()
        },
    );
    assert!(
        analysis.diagnostics.is_empty(),
        "analysis diagnostics: {:#?}",
        analysis.diagnostics
    );
    assert_eq!(
        native_import_detail("tyrus:algorithm", "bubbleSortInfo"),
        Some(
            "(values: i32[]) => BubbleSortInfo, sorted and original snapshots with deterministic Bubble Sort metrics"
        )
    );
    assert!(native_exports()
        .iter()
        .any(|export| { export.name == "BubbleSortInfo" && export.kind == SymbolKind::Interface }));
    assert!(!native_exports()
        .iter()
        .any(|export| export.name == "SortInfoMethods" || export.name == "BubbleSortInfoMethods"));
    for (function, interface, detail, parameters) in [
        (
            "kmpSearchInfo",
            "KmpSearchInfo",
            "(text: string, pattern: string) => KmpSearchInfo, prefix-function search metrics",
            vec!["text".to_string(), "pattern".to_string()],
        ),
        (
            "zAlgorithmInfo",
            "ZAlgorithmInfo",
            "(input: string) => ZAlgorithmInfo, Z-table construction metrics",
            vec!["input".to_string()],
        ),
        (
            "rabinKarpInfo",
            "RabinKarpInfo",
            "(text: string, pattern: string) => RabinKarpInfo, rolling-hash search metrics",
            vec!["text".to_string(), "pattern".to_string()],
        ),
    ] {
        assert_eq!(
            native_import_detail("tyrus:algorithm", function),
            Some(detail)
        );
        assert_eq!(
            native_parameter_names("tyrus:algorithm", function),
            Some(parameters)
        );
        assert!(native_import_example("tyrus:algorithm", function, function).is_some());
        assert!(native_exports()
            .iter()
            .any(|export| { export.name == function && export.kind == SymbolKind::Function }));
        assert!(native_exports()
            .iter()
            .any(|export| { export.name == interface && export.kind == SymbolKind::Interface }));
    }
    assert!(native_exports().iter().any(|export| {
        export.name == "StringSearchInfo" && export.kind == SymbolKind::Interface
    }));
    assert_eq!(
        native_import_detail("tyrus:algorithm", "boyerMooreInfo"),
        Some("(text: string, pattern: string) => BoyerMooreInfo, bad-character search metrics")
    );
    assert!(native_exports()
        .iter()
        .any(|export| { export.name == "BoyerMooreInfo" && export.kind == SymbolKind::Interface }));
    assert_eq!(
        native_import_detail("tyrus:algorithm", "ahoCorasickInfo"),
        Some(
            "(text: string, patterns: string[]) => AhoCorasickInfo, multi-pattern automaton metrics"
        )
    );
    assert!(native_exports().iter().any(|export| {
        export.name == "AhoCorasickInfo" && export.kind == SymbolKind::Interface
    }));
    assert_eq!(
        native_import_detail("tyrus:algorithm", "suffixArrayInfo"),
        Some(
            "(text: string) => SuffixArrayInfo, deterministic suffix sorting rounds and comparison metrics"
        )
    );
    assert!(native_exports().iter().any(|export| {
        export.name == "SuffixArrayInfo" && export.kind == SymbolKind::Interface
    }));

    let invalid_source = "import { SuffixArrayInfo, suffixArrayInfo } from \"tyrus:algorithm\";\nconst run = (): void => { const info: SuffixArrayInfo = suffixArrayInfo(\"banana\"); console.log(info.unknownMetric); };\n";
    let mut invalid_types = std::collections::HashMap::new();
    let mut invalid_interfaces = std::collections::HashMap::new();
    for name in ["SuffixArrayInfo", "suffixArrayInfo"] {
        invalid_types.insert(
            name.to_string(),
            native_import_type("tyrus:algorithm", name).expect("native export type"),
        );
        if let Some((_, Some(fields), _)) =
            tyrus_core::module_loader::native_export_info("tyrus:algorithm", name)
        {
            invalid_interfaces.insert(name.to_string(), fields);
        }
    }
    let invalid_analysis = tyrus_core::analysis::analyze_with_context(
        invalid_source,
        tyrus_core::analysis::AnalyzeContext {
            import_types: Some(&invalid_types),
            import_interfaces: Some(&invalid_interfaces),
            ..tyrus_core::analysis::AnalyzeContext::default()
        },
    );
    assert!(invalid_analysis.diagnostics.iter().any(|diagnostic| {
        diagnostic.code == "E0609"
            && diagnostic
                .message
                .contains("no field `unknownMetric` on type `SuffixArrayInfo`")
    }));
}

#[test]
fn builds_usage_examples_for_native_and_internal_functions() {
    assert_eq!(
        native_import_example("tyrus:fs", "writeFileSync", "writeFileSync").as_deref(),
        Some("writeFileSync(\"file.txt\", \"Hello from tyrus\", \"utf8\");")
    );
    assert_eq!(
        native_import_example("tyrus:utils", "figlet", "figlet").as_deref(),
        Some("const banner: string = figlet(\"HELLO\", \"slant\");")
    );

    let analysis = analyze("const sum = (left: i32, right: i32): i32 => left + right;");
    assert_eq!(
        function_usage_example("sum", analysis.symbol_named("sum").unwrap()).as_deref(),
        Some("sum(0, 0);")
    );
}

#[test]
fn inserts_function_calls_as_snippets() {
    let analysis = analyze("const sum = (left: i32, right: i32): i32 => left + right;");
    let item = symbol_completion_item(analysis.symbol_named("sum").unwrap());

    assert_eq!(
        item.insert_text.as_deref(),
        Some("sum(${1:left}, ${2:right})")
    );
    assert_eq!(item.insert_text_format, Some(InsertTextFormat::SNIPPET));

    let analysis = analyze("const readPair = ([first, second]: i32[]): i32 => first + second;");
    let item = symbol_completion_item(analysis.symbol_named("readPair").unwrap());
    assert_eq!(
        item.insert_text.as_deref(),
        Some("readPair(${1:[first, second]})")
    );

    let analysis = analyze("const readPoint = ({x, y}: Point): i32 => x + y;");
    let item = symbol_completion_item(analysis.symbol_named("readPoint").unwrap());
    assert_eq!(item.insert_text.as_deref(), Some("readPoint(${1:{x, y}})"));

    let mut native = CompletionItem {
        label: "writeFileSync".to_string(),
        kind: Some(CompletionItemKind::FUNCTION),
        ..CompletionItem::default()
    };
    apply_function_snippet(
        &mut native,
        "writeFileSync",
        &native_parameter_names("tyrus:fs", "writeFileSync").unwrap(),
    );
    assert_eq!(
        native.insert_text.as_deref(),
        Some("writeFileSync(${1:path}, ${2:data}, ${3:encoding})")
    );

    apply_function_snippet_with_terminator(
        &mut native,
        "writeFileSync",
        &native_parameter_names("tyrus:fs", "writeFileSync").unwrap(),
        true,
    );
    assert_eq!(
        native.insert_text.as_deref(),
        Some("writeFileSync(${1:path}, ${2:data}, ${3:encoding});$0")
    );
}

#[test]
fn suppresses_parameter_inlay_hints_for_destructuring_patterns() {
    assert_eq!(parameter_inlay_label("value"), Some("value"));
    assert_eq!(parameter_inlay_label("[first, second]"), None);
    assert_eq!(parameter_inlay_label("{x, y}"), None);
}

#[test]
fn detects_statement_completion_context() {
    assert!(completion_starts_statement(
        "const main = (): void => {\n    run",
        "const main = (): void => {\n    run".len()
    ));
    assert!(completion_starts_statement(
        "foo();\nrun",
        "foo();\nrun".len()
    ));
    assert!(!completion_starts_statement(
        "const result = run",
        "const result = run".len()
    ));
    assert!(!completion_starts_statement(
        "return run",
        "return run".len()
    ));
}

#[test]
fn creates_first_auto_import_with_a_blank_line() {
    let source = "writeFileSync(\"file.txt\", \"content\", \"utf8\");";
    let edit = auto_import_edit(source, "tyrus:fs", "writeFileSync").unwrap();

    assert_eq!(
        edit.range,
        Range::new(Position::new(0, 0), Position::new(0, 0))
    );
    assert_eq!(
        edit.new_text,
        "import { writeFileSync } from \"tyrus:fs\";\n\n"
    );
}

#[test]
fn merges_auto_imports_from_the_same_module() {
    let source = "import { writeFileSync } from \"tyrus:fs\";\n\nwriteFileSync(\"file.txt\", \"content\", \"utf8\");";
    let edit = auto_import_edit(source, "tyrus:fs", "readFileSync").unwrap();
    let start = position_to_byte_offset(source, edit.range.start);
    let end = position_to_byte_offset(source, edit.range.end);
    let mut updated = source.to_string();
    updated.replace_range(start..end, &edit.new_text);

    assert!(updated.starts_with("import { readFileSync, writeFileSync } from \"tyrus:fs\";\n\n"));
}

#[test]
fn organizes_native_and_internal_auto_imports() {
    let source = r#"import { zebra } from "../../zebra/tools";
import { alpha } from "../alpha/math";
import { readFileSync } from "tyrus:fs";

sum(1, 2);"#;
    let edit = auto_import_edit(source, "tyrus:assert", "assert").unwrap();
    let start = position_to_byte_offset(source, edit.range.start);
    let end = position_to_byte_offset(source, edit.range.end);
    let mut updated = source.to_string();
    updated.replace_range(start..end, &edit.new_text);

    assert_eq!(
        updated,
        r#"import { assert } from "tyrus:assert";
import { readFileSync } from "tyrus:fs";

import { alpha } from "../alpha/math";
import { zebra } from "../../zebra/tools";

sum(1, 2);"#
    );
}

#[test]
fn env_schema_diagnostic_maps_to_lsp_range_on_the_env_file() {
    // A value that violates the declared type is reported against the value
    // token, so the editor squiggle lands on the `.env` value, not the key.
    let env_source = "@type(u32)\nPORT=not-a-number\n";
    let (vars, parse_diagnostics) = tyrus_core::env::parse_env_source(env_source);
    assert!(parse_diagnostics.is_empty());
    let diagnostics = tyrus_core::env::check_env_schema(&vars);
    let diagnostic = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E3143")
        .expect("expected E3143");
    let env_uri = Url::parse("file:///project/.env").unwrap();
    let lsp = diagnostic_to_lsp(&env_uri, env_source, diagnostic);
    // `not-a-number` starts on line 1 (0-based) after `PORT=`.
    assert_eq!(lsp.range.start.line, 1);
    assert_eq!(lsp.range.start.character, 5);
    assert_eq!(lsp.range.end.character, 5 + "not-a-number".len() as u32);
    assert_eq!(lsp.code, Some(NumberOrString::String("E3143".to_string())));
}

#[test]
fn env_undeclared_variable_publishes_precise_range() {
    // The typed `process.env` access anchors on the accessed variable token,
    // even with a later reference to the same identifier in the document.
    let env_source = "PORT=3000\n";
    let (vars, _) = tyrus_core::env::parse_env_source(env_source);
    let schema = tyrus_core::env::EnvSchema {
        env_file: ".env".to_string(),
        file_path: std::path::PathBuf::from("/project/.env"),
        source: env_source.to_string(),
        vars,
    };
    let source = "const HOST = process.env.HOST;\nconsole.log(HOST);\n";
    let analysis = analyze_with_context(
        source,
        AnalyzeContext {
            env_schema: Some(&schema),
            ..AnalyzeContext::default()
        },
    );
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E3141")
        .expect("expected E3141");
    let uri = Url::parse("file:///project/src/main.tyr").unwrap();
    let lsp = diagnostic_to_lsp(&uri, source, diagnostic);
    let start = source.find("process.env.HOST").unwrap() + "process.env.".len();
    assert_eq!(
        lsp.range.start.character,
        "const HOST = process.env.".len() as u32
    );
    assert_eq!(lsp.range.start.character as usize, start);
    assert!(lsp
        .data
        .and_then(|data| data.get("help").cloned())
        .is_some());
}

#[test]
fn env_file_missing_diagnostic_anchors_on_the_env_file_value() {
    let dir = std::env::temp_dir().join(format!("tyrus-env-missing-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let config = "{\n  \"project\": { \"name\": \"x\", \"version\": \"0.1.0\" },\n  \"build\": { \"entry\": \"src/main.tyr\" },\n  \"security\": { \"envFile\": \".env\" }\n}\n";
    std::fs::write(dir.join("tyrus.json"), config).unwrap();
    let diagnostic =
        crate::backend::env_file_missing_diagnostic(&dir, "env file `.env` was not found")
            .expect("expected E3083 diagnostic");
    let value_start = config.find("\".env\"").unwrap() + 1;
    let before = &config[..value_start];
    let line = before.matches('\n').count() as u32;
    let character = (value_start - before.rfind('\n').map(|i| i + 1).unwrap_or(0)) as u32;
    assert_eq!(diagnostic.range.start.line, line);
    assert_eq!(diagnostic.range.start.character, character);
    assert_eq!(
        diagnostic.code,
        Some(NumberOrString::String("E3083".to_string()))
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn env_completion_offers_type_and_validators() {
    // At an `@` prefix on a decorator line, `.env` completion offers the
    // env-only `@type` plus the standard validators.
    let source = "@t\nPORT=3000\n";
    let offset = source.find("@t").unwrap() + "@t".len();
    let items = crate::completion::env_completion_items(source, offset)
        .expect("expected env completions at an `@` prefix");
    assert!(items.iter().any(|item| item.label == "type"));
    assert!(items.iter().any(|item| item.label == "min"));
    assert!(items.iter().any(|item| item.label == "email"));
    let type_item = items.iter().find(|item| item.label == "type").unwrap();
    assert_eq!(type_item.insert_text.as_deref(), Some("type(${1:string})"));
}

#[test]
fn env_completion_absent_without_an_at_prefix() {
    assert!(crate::completion::env_completion_items("PORT=3000\n", 4).is_none());
}

#[test]
fn env_completion_suggests_type_names_inside_type_decorator() {
    let source = "@type(\nPORT=3000\n";
    let offset = source.find("@type(").unwrap() + "@type(".len();
    let items = crate::completion::env_completion_items(source, offset)
        .expect("expected type-name completions inside @type(");
    let labels: Vec<&str> = items.iter().map(|item| item.label.as_str()).collect();
    assert!(labels.contains(&"string"));
    assert!(labels.contains(&"u32"));
    assert!(labels.contains(&"boolean"));
    // Not validator/decorator entries here.
    assert!(!labels.contains(&"type"));
    assert!(!labels.contains(&"min"));
}

#[test]
fn env_export_quick_fix_comments_every_raw_decorator() {
    use crate::server::comment_all_raw_decorators_action;
    // Raw decorators on two different variables; one decorator already
    // commented. The fix comments every raw decorator in the whole file.
    let source = "@type(string)\nHOST=localhost\n\n# @type(u32)\n@port()\nexport PORT=3000\n";
    let uri = Url::parse("file:///project/.env").unwrap();
    let action =
        comment_all_raw_decorators_action(&uri, source, Vec::new()).expect("expected a quick fix");
    assert_eq!(action.kind, Some(CodeActionKind::QUICKFIX));
    let edits = action
        .edit
        .and_then(|edit| edit.changes)
        .and_then(|mut changes| changes.remove(&uri))
        .expect("expected edits for the .env");
    assert!(edits.iter().all(|edit| edit.new_text == "# "));
    let lines: Vec<u32> = edits.iter().map(|edit| edit.range.start.line).collect();
    // Line 0 (`@type(string)` on HOST) and line 4 (`@port()` on PORT) are raw;
    // line 3 (`# @type(u32)`) is already commented and is left alone.
    assert_eq!(edits.len(), 2);
    assert!(lines.contains(&0) && lines.contains(&4));
    assert!(!lines.contains(&3));
}

#[test]
fn style_text_arity_error_points_at_the_call() {
    // Missing the text argument: the error must anchor on the `styleText(...)`
    // call, not fall back to line 1 column 1. A later reference to `text` guards
    // against the range drifting to the last use of the identifier.
    // Earlier valid calls must not steal the range: a plain Node call, a valid
    // array-format call (whose inner commas must not inflate the arg count) and a
    // valid pipeline all precede the single malformed call on the last line.
    let source = "import { styleText } from \"tyrus:utils\";\n\
                  const ok = styleText(\"bold\", \"hi\");\n\
                  const arr = styleText([\"bold\", \"white\", \"bgRed\"], \" CRITICAL \");\n\
                  const piped: string = \"data\" |> styleText([\"cyan\"]);\n\
                  const text = styleText([\"yellow\", \"bold\", \"blink\"]);\n\
                  console.log(ok);\n\
                  console.log(arr);\n\
                  console.log(piped);\n\
                  console.log(text);\n";
    let mut import_types = std::collections::HashMap::new();
    import_types.insert(
        "styleText".to_string(),
        Type::Named("__StyleText".to_string()),
    );
    let analysis = tyrus_core::analysis::analyze_with_imports(
        source,
        &import_types,
        &std::collections::HashMap::new(),
        &std::collections::HashMap::new(),
    );
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E3270")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let slice = &source[diagnostic.range.clone()];
    assert_eq!(slice, "styleText([\"yellow\", \"bold\", \"blink\"])");
}

#[test]
fn style_text_non_literal_and_incomplete_pick_the_erroring_call() {
    let mut import_types = std::collections::HashMap::new();
    import_types.insert(
        "styleText".to_string(),
        Type::Named("__StyleText".to_string()),
    );
    let empty_interfaces = std::collections::HashMap::new();
    let empty_aliases = std::collections::HashMap::new();
    let range_of = |source: &str, code: &str| -> String {
        let analysis = tyrus_core::analysis::analyze_with_imports(
            source,
            &import_types,
            &empty_interfaces,
            &empty_aliases,
        );
        let diagnostic = analysis
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.code == code)
            .unwrap_or_else(|| panic!("no {code} in: {:#?}", analysis.diagnostics));
        source[diagnostic.range.clone()].to_string()
    };
    // A valid call precedes the one with a non-literal format argument.
    let non_literal = "import { styleText } from \"tyrus:utils\";\n\
                       const fmt: string = \"green\";\n\
                       const ok = styleText(\"bold\", \"hi\");\n\
                       const bad = styleText(fmt, \"hi\");\n\
                       console.log(ok);\n\
                       console.log(bad);\n";
    assert_eq!(range_of(non_literal, "E3272"), "styleText(fmt, \"hi\")");
    // A valid chain call precedes the uninvoked (incomplete) chain.
    let incomplete = "import { styleText } from \"tyrus:utils\";\n\
                      const ok = styleText.green(\"hi\");\n\
                      const bad = styleText.red.bold;\n\
                      console.log(ok);\n\
                      console.log(bad);\n";
    assert_eq!(range_of(incomplete, "E3271"), "styleText.red.bold");
}

#[test]
fn figlet_diagnostics_point_at_the_erroring_source() {
    let mut import_types = std::collections::HashMap::new();
    import_types.insert("figlet".to_string(), Type::Named("__Figlet".to_string()));
    let empty_interfaces = std::collections::HashMap::new();
    let empty_aliases = std::collections::HashMap::new();
    let range_of = |source: &str, code: &str| -> String {
        let analysis = tyrus_core::analysis::analyze_with_imports(
            source,
            &import_types,
            &empty_interfaces,
            &empty_aliases,
        );
        let diagnostic = analysis
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.code == code)
            .unwrap_or_else(|| panic!("no {code} in: {:#?}", analysis.diagnostics));
        source[diagnostic.range.clone()].to_string()
    };
    let unknown = "import { figlet } from \"tyrus:utils\";\n\
                   const ok = figlet(\"banner\", \"small\");\n\
                   const bad = figlet(\"banner\", \"wide\");\n\
                   console.log(bad);\n";
    assert_eq!(range_of(unknown, "E3277"), "\"wide\"");

    let non_literal = "import { figlet } from \"tyrus:utils\";\n\
                       const font: string = \"slant\";\n\
                       const bad = figlet(\"banner\", font);\n\
                       console.log(font);\n\
                       console.log(bad);\n";
    assert_eq!(range_of(non_literal, "E3276"), "font");

    let arity = "import { figlet } from \"tyrus:utils\";\n\
                 const bad = figlet(\"banner\", \"small\", \"extra\");\n\
                 console.log(bad);\n";
    assert_eq!(
        range_of(arity, "E3274"),
        "figlet(\"banner\", \"small\", \"extra\")"
    );
}

#[test]
fn style_text_completion_offers_all_styles() {
    use crate::completion::style_text_completion_items;
    let inserts = |source: &str| -> Vec<String> {
        style_text_completion_items(source, source.len())
            .expect("expected style completions")
            .into_iter()
            .filter(|item| item.label == "green")
            .map(|item| item.insert_text.unwrap_or(item.label))
            .collect()
    };
    // Chalk chain: bare identifiers, and it covers every style.
    let src = "const a = styleText.";
    let items = style_text_completion_items(src, src.len()).expect("styles after styleText.");
    let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
    assert!(labels.contains(&"green") && labels.contains(&"bold") && labels.contains(&"bgRed"));
    assert_eq!(inserts("const a = styleText."), ["green"]); // bare
    assert_eq!(inserts("const a = styleText.green."), ["green"]); // deeper chain, bare
                                                                  // Right after `(`, no quote yet: insert quoted.
    assert_eq!(inserts("const a = styleText("), ["\"green\""]);
    // Inside a string/array quote: bare.
    assert_eq!(inserts("const a = styleText(\""), ["green"]);
    assert_eq!(inserts("const a = styleText([\"bold\", \""), ["green"]);
    // Inside the array before a quote: quoted.
    assert_eq!(inserts("const a = styleText([\"bold\", "), ["\"green\""]);
    // NOT on the text argument, nor unrelated members.
    let text_arg = "const a = styleText(\"green\", \"";
    assert!(style_text_completion_items(text_arg, text_arg.len()).is_none());
    let member = "const a = foo.";
    assert!(style_text_completion_items(member, member.len()).is_none());
}

/// Security headers are written like any other header, so the editor is where
/// a program learns which ones exist and what they are for.
#[test]
fn response_header_completion_offers_the_security_headers() {
    use crate::completion::response_header_completion_items;
    let source = "reply.header(\"";
    let items = response_header_completion_items(source, source.len())
        .expect("header names inside `reply.header(\"`");
    let labels: Vec<&str> = items.iter().map(|item| item.label.as_str()).collect();
    for header in [
        "x-content-type-options",
        "referrer-policy",
        "x-frame-options",
        "cross-origin-resource-policy",
    ] {
        assert!(labels.contains(&header), "`{header}` is not offered");
    }
    // The security set leads: it is the part a program is most likely to get
    // wrong by leaving out.
    assert_eq!(labels[0], "x-content-type-options");

    // Inside the quotes the name goes in bare; before them it brings its own,
    // and the value the header almost always takes comes with it.
    let inside = |source: &str, label: &str| -> String {
        response_header_completion_items(source, source.len())
            .expect("header names")
            .into_iter()
            .find(|item| item.label == label)
            .and_then(|item| item.insert_text)
            .expect("an insert text")
    };
    assert_eq!(
        inside("reply.header(\"", "x-frame-options"),
        "x-frame-options"
    );
    assert_eq!(
        inside("reply.header(", "x-frame-options"),
        "\"x-frame-options\", \"DENY\""
    );
    // A policy this server would have invented is offered with no value: what
    // it should say is the application's to decide.
    assert_eq!(
        inside("reply.header(", "content-security-policy"),
        "\"content-security-policy\""
    );

    // `appendHeader` and `removeHeader` name headers too.
    for method in ["appendHeader", "removeHeader"] {
        let source = format!("reply.{method}(\"");
        assert!(
            response_header_completion_items(&source, source.len()).is_some(),
            "`{method}` offers no header names"
        );
    }
    // The second argument is a value, not a name.
    let value = "reply.header(\"etag\", \"";
    assert!(response_header_completion_items(value, value.len()).is_none());
    // A closed call is not a place for a header name either.
    let closed = "reply.header(\"etag\") ";
    assert!(response_header_completion_items(closed, closed.len()).is_none());
}

#[test]
fn figlet_completion_offers_builtin_fonts() {
    use crate::completion::figlet_font_completion_items;
    let inserts = |source: &str| -> Vec<String> {
        figlet_font_completion_items(source, source.len())
            .expect("expected font completions")
            .into_iter()
            .filter(|item| item.label == "slant")
            .map(|item| item.insert_text.unwrap_or(item.label))
            .collect()
    };
    let source = "const a = figlet(\"hi\", ";
    let items = figlet_font_completion_items(source, source.len()).expect("fonts after comma");
    let labels: Vec<&str> = items.iter().map(|item| item.label.as_str()).collect();
    assert_eq!(labels, ["standard", "small", "big", "slant"]);
    assert_eq!(inserts("const a = figlet(\"hi\", "), ["\"slant\""]);
    assert_eq!(inserts("const a = figlet(\"hi\", \""), ["slant"]);
    assert_eq!(
        inserts("const a = figlet(\"hello, world\", "),
        ["\"slant\""]
    );
    let no_font = "const a = figlet(\"hi\"";
    assert!(figlet_font_completion_items(no_font, no_font.len()).is_none());
    let style_text = "const a = styleText(\"";
    assert!(figlet_font_completion_items(style_text, style_text.len()).is_none());
}

#[test]
fn format_document_edits_replaces_whole_document_when_unformatted() {
    let config = tyrus_fmt::config::Config::default();
    let source = "const   x:i32   =1;\n";
    let expected = tyrus_fmt::format_source(source, &config);
    assert_ne!(expected, source, "sample must be reformatted by tyrus-fmt");
    let edits = crate::positions::format_document_edits(source, &config)
        .expect("unformatted input should produce an edit");
    assert_eq!(edits.len(), 1);
    assert_eq!(
        edits[0].range.start,
        tower_lsp::lsp_types::Position::new(0, 0)
    );
    assert_eq!(edits[0].new_text, expected);
}

#[test]
fn format_document_edits_is_noop_when_already_formatted() {
    let config = tyrus_fmt::config::Config::default();
    let formatted = tyrus_fmt::format_source("const x: i32 = 1;\n", &config);
    assert!(crate::positions::format_document_edits(&formatted, &config).is_none());
}

#[test]
fn reserved_keyword_ranges_marks_reserved_words_outside_member_position() {
    // `class` used as a name is reserved and highlighted.
    let source = "const class = 1;\n";
    let ranges = crate::positions::reserved_keyword_ranges(source);
    let start = source.find("class").unwrap();
    assert_eq!(ranges, vec![start..start + "class".len()]);

    // A plain identifier is not reserved.
    assert!(crate::positions::reserved_keyword_ranges("const value = 1;\n").is_empty());
}

#[test]
fn reserved_keyword_ranges_skips_member_access() {
    // `get`/`set` are reserved but valid as member names; not highlighted.
    let source = "const x = obj.get;\nconst y = obj?.set;\n";
    assert!(crate::positions::reserved_keyword_ranges(source).is_empty());
}

#[test]
fn comptime_keyword_ranges_marks_expressions_functions_and_arrow_declarations() {
    let source = "comptime function build(): i32 { return 42; }\ncomptime const arrow = (): i32 => 42;\nconst result = comptime(build());\n";
    let ranges = crate::positions::comptime_keyword_ranges(source);
    let words = ranges
        .iter()
        .map(|range| &source[range.clone()])
        .collect::<Vec<_>>();
    assert_eq!(words, ["comptime", "comptime", "const", "comptime"]);
}

#[test]
fn encode_semantic_tokens_delta_encodes_by_type() {
    // Two keywords on the same line: `class` (0..5) and `public` (6..12).
    let source = "class public\n";
    let entries = vec![
        (0usize..5usize, crate::positions::SEMANTIC_TOKEN_KEYWORD),
        (6usize..12usize, crate::positions::SEMANTIC_TOKEN_KEYWORD),
    ];
    let tokens = crate::positions::encode_semantic_tokens(source, entries);
    assert_eq!(tokens.len(), 2);
    assert_eq!(tokens[0].delta_line, 0);
    assert_eq!(tokens[0].delta_start, 0);
    assert_eq!(tokens[0].length, 5);
    assert_eq!(
        tokens[0].token_type,
        crate::positions::SEMANTIC_TOKEN_KEYWORD
    );
    // Second token is delta-encoded from the first's start (6 - 0 = 6).
    assert_eq!(tokens[1].delta_line, 0);
    assert_eq!(tokens[1].delta_start, 6);
    assert_eq!(tokens[1].length, 6);
}

#[test]
fn symbol_occurrence_ranges_includes_declaration_and_references() {
    let source = "const greeting = 1;\nconsole.log(greeting);\nconsole.log(greeting);\n";
    let analysis = analyze(source);
    let decl = source.find("greeting").unwrap();
    let symbol = analysis.symbol_at(decl).expect("symbol at declaration");
    let ranges = crate::positions::symbol_occurrence_ranges(&analysis, symbol);
    let expected: Vec<_> = source
        .match_indices("greeting")
        .map(|(index, _)| index..index + "greeting".len())
        .collect();
    assert_eq!(expected.len(), 3, "declaration + two uses");
    assert_eq!(ranges, expected);
}

#[test]
fn signature_active_parameter_tracks_the_cursor() {
    let source = "const run = (): void => { greet(x, y); };\n";
    let analysis = analyze(source);
    let call = analysis
        .call_sites
        .iter()
        .find(|call| call.callee == "greet")
        .expect("call site");
    let first_arg = source.find("(x").unwrap() + 1;
    assert_eq!(
        crate::positions::signature_active_parameter(call, first_arg, 2),
        0
    );
    let second_arg = source.find("y)").unwrap();
    assert_eq!(
        crate::positions::signature_active_parameter(call, second_arg, 2),
        1
    );
}

#[test]
fn symbol_occurrence_ranges_covers_parameter_uses() {
    // Parameters resolve through `references` like any other symbol, so rename
    // and find-references work from a parameter too.
    let source = "const add = (amount: i32): i32 => amount + amount;\n";
    let analysis = analyze(source);
    let decl = source.find("amount").unwrap();
    let symbol = analysis.symbol_at(decl).expect("parameter symbol");
    let ranges = crate::positions::symbol_occurrence_ranges(&analysis, symbol);
    let expected: Vec<_> = source
        .match_indices("amount")
        .map(|(index, _)| index..index + "amount".len())
        .collect();
    assert_eq!(expected.len(), 3, "declaration + two uses");
    assert_eq!(ranges, expected);
}

#[test]
fn cross_file_rename_renames_non_aliased_imports_everywhere() {
    let math_uri = Url::from_file_path("/proj/math.tyr").unwrap();
    let main_uri = Url::from_file_path("/proj/main.tyr").unwrap();
    let math_src = "export const add = (a: i32, b: i32): i32 => a + b;\n";
    let main_src = "import { add } from \"./math\";\nconst r: i32 = add(1, 2);\nconsole.log(r);\n";
    let files = vec![
        (math_uri.clone(), math_src.to_string()),
        (main_uri.clone(), main_src.to_string()),
    ];
    let occ = crate::positions::cross_file_occurrences_in(&files, &math_uri, "add", true);
    let texts = |uri: &Url, src: &str| -> Vec<String> {
        occ.iter()
            .find(|(candidate, _)| candidate == uri)
            .map(|(_, ranges)| ranges.iter().map(|r| src[r.clone()].to_string()).collect())
            .unwrap_or_default()
    };
    assert_eq!(texts(&math_uri, math_src), vec!["add"]);
    assert_eq!(texts(&main_uri, main_src), vec!["add", "add"]);
}

#[test]
fn cross_file_rename_splits_aliased_imports() {
    let math_uri = Url::from_file_path("/proj/math.tyr").unwrap();
    let main_uri = Url::from_file_path("/proj/main.tyr").unwrap();
    let math_src = "export const add = (a: i32, b: i32): i32 => a + b;\n";
    let main_src =
        "import { add as plus } from \"./math\";\nconst r: i32 = plus(1, 2);\nconsole.log(r);\n";
    let files = vec![
        (math_uri.clone(), math_src.to_string()),
        (main_uri.clone(), main_src.to_string()),
    ];
    let main_texts = |rename: bool| -> Vec<String> {
        crate::positions::cross_file_occurrences_in(&files, &math_uri, "add", rename)
            .iter()
            .find(|(uri, _)| uri == &main_uri)
            .map(|(_, ranges)| {
                ranges
                    .iter()
                    .map(|r| main_src[r.clone()].to_string())
                    .collect()
            })
            .unwrap_or_default()
    };
    // Rename touches only the imported specifier; the alias `plus` stays.
    assert_eq!(main_texts(true), vec!["add"]);
    // References also surface the alias binding and its uses.
    assert_eq!(main_texts(false), vec!["add", "plus", "plus"]);
}

#[test]
fn nearest_project_root_walks_up_to_tyrus_json() {
    let base = std::env::temp_dir().join(format!("tyrus-proj-{}", std::process::id()));
    let nested = base.join("src").join("feature");
    std::fs::create_dir_all(&nested).unwrap();
    std::fs::write(base.join("tyrus.json"), "{}").unwrap();

    let file = nested.join("mod.tyr");
    assert_eq!(
        crate::workspace::nearest_project_root(&file),
        Some(base.clone())
    );
    // No tyrus.json above a bare temp path.
    assert_eq!(
        crate::workspace::nearest_project_root(&std::env::temp_dir().join("loose.tyr")),
        None
    );

    std::fs::remove_dir_all(&base).ok();
}

#[test]
fn out_of_range_integer_literal_quick_fix_widens_the_annotation() {
    let source =
        "const main = (): void => {\n    const byte: u8 = 300;\n    console.log(byte);\n};\n";
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E0706")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let uri = Url::parse("file:///test.tyr").unwrap();
    let lsp_diagnostic = diagnostic_to_lsp(&uri, source, diagnostic);
    let mut actions = Vec::new();
    crate::server::push_widen_integer_annotation_code_action(
        &mut actions,
        &uri,
        source,
        &lsp_diagnostic,
    );
    let [CodeActionOrCommand::CodeAction(action)] = actions.as_slice() else {
        panic!("expected one code action");
    };
    assert_eq!(action.title, "Change type annotation to `u16`");
    let edit = action
        .edit
        .as_ref()
        .and_then(|edit| edit.changes.as_ref())
        .and_then(|changes| changes.get(&uri))
        .and_then(|edits| edits.first())
        .expect("expected edit");
    // The caret sits on the literal, but the edit lands on the annotation.
    assert_eq!(edit.new_text, "u16");
    let annotation = source.find("u8").unwrap();
    assert_eq!(
        edit.range,
        byte_range_to_lsp(source, annotation..annotation + 2)
    );
}

#[test]
fn constant_integer_overflow_publishes_the_operation_range_and_widens_the_annotation() {
    let source = "const main = (): void => {\n    const numberOverflow: i32 = i32.MAX + 1;\n    console.log(numberOverflow);\n};\n";
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E0706")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let uri = Url::parse("file:///test.tyr").unwrap();
    let lsp_diagnostic = diagnostic_to_lsp(&uri, source, diagnostic);
    let operation = source.find("i32.MAX + 1").unwrap();
    assert_eq!(
        lsp_diagnostic.range,
        byte_range_to_lsp(source, operation..operation + "i32.MAX + 1".len())
    );

    let mut actions = Vec::new();
    crate::server::push_widen_integer_annotation_code_action(
        &mut actions,
        &uri,
        source,
        &lsp_diagnostic,
    );
    let [CodeActionOrCommand::CodeAction(action)] = actions.as_slice() else {
        panic!("expected one code action");
    };
    assert_eq!(action.title, "Change type annotation to `i64`");
}

#[test]
fn out_of_range_integer_literal_offers_no_quick_fix_without_an_annotation() {
    // A reassignment has no annotation to widen, so there is nothing
    // deterministic to offer.
    let source = "const main = (): void => {\n    let byte: u8 = 1;\n    byte = 300;\n    console.log(byte);\n};\n";
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E0706")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let uri = Url::parse("file:///test.tyr").unwrap();
    let lsp_diagnostic = diagnostic_to_lsp(&uri, source, diagnostic);
    let mut actions = Vec::new();
    crate::server::push_widen_integer_annotation_code_action(
        &mut actions,
        &uri,
        source,
        &lsp_diagnostic,
    );
    assert!(actions.is_empty());
}

#[test]
fn crypto_member_hover_exposes_security_contract_for_aliased_imports() {
    let source = r#"import { jwt as tokens } from "tyrus:crypto";
const claims: string = tokens.decodeUnverified(token);
"#;
    let offset = source.find("decodeUnverified").unwrap() + 3;
    let (range, markdown) = native_namespace_member_hover_at(source, offset).unwrap();
    let start = source.find("decodeUnverified").unwrap();
    assert_eq!(range, start..start + "decodeUnverified".len());
    assert!(markdown.contains("does not authenticate"));
    assert!(markdown.contains("must never be used for authorization"));
}

#[test]
fn encoding_member_hover_and_completion_support_aliased_imports() {
    let source = r#"import { utf16 as windowsText } from "tyrus:encoding";
const bytes: u8[] = windowsText.encodeLE("A😀");
windowsText.
"#;
    let offset = source.find("encodeLE").unwrap() + 3;
    let (range, markdown) = native_namespace_member_hover_at(source, offset).unwrap();
    let start = source.find("encodeLE").unwrap();
    assert_eq!(range, start..start + "encodeLE".len());
    assert!(markdown.contains("explicitly selected byte order"));
    let analysis = analyze(source);
    let items = member_completion_items(source, source.len(), &analysis).unwrap();
    let decode_le = items.iter().find(|item| item.label == "decodeLE").unwrap();
    assert!(decode_le.detail.as_deref().unwrap().contains("u8[]"));
    let Some(Documentation::String(documentation)) = &decode_le.documentation else {
        panic!("expected UTF-16 completion documentation");
    };
    assert!(documentation.contains("EncodingError"));
}

#[test]
fn hex_namespace_hover_and_completion_document_members() {
    let source = r#"import { hex } from "tyrus:encoding";
const text: string = hex.decode("deadbeef");
hex.
"#;
    let offset = source.find("decode").unwrap() + 3;
    let (range, markdown) = native_namespace_member_hover_at(source, offset).unwrap();
    let start = source.find("decode").unwrap();
    assert_eq!(range, start..start + "decode".len());
    assert!(markdown.contains("EncodingError"));
    let analysis = analyze(source);
    let items = member_completion_items(source, source.len(), &analysis).unwrap();
    let encode = items.iter().find(|item| item.label == "encode").unwrap();
    assert!(encode.detail.as_deref().unwrap().contains("string"));
    let Some(Documentation::String(documentation)) = &encode.documentation else {
        panic!("expected hex encode completion documentation");
    };
    assert!(documentation.contains("lowercase hexadecimal"));
}

#[test]
fn crypto_member_completion_documents_md5_as_legacy_only() {
    let source = "import { digest as hashes } from \"tyrus:crypto\";\nhashes.";
    let analysis = analyze(source);
    let items = member_completion_items(source, source.len(), &analysis).unwrap();
    let md5 = items.iter().find(|item| item.label == "md5").unwrap();
    let Some(Documentation::String(documentation)) = &md5.documentation else {
        panic!("expected MD5 completion documentation");
    };
    assert!(documentation.contains("cryptographically broken"));
    assert!(documentation.contains("Legacy compatibility"));
}

#[test]
fn crypto_argon2_completion_documents_pepper_storage_and_limits() {
    let source = "import { argon2 as passwords } from \"tyrus:crypto\";\npasswords.";
    let analysis = analyze(source);
    let items = member_completion_items(source, source.len(), &analysis).unwrap();
    let hash = items.iter().find(|item| item.label == "hash").unwrap();
    assert!(hash.detail.as_deref().unwrap().contains("secret"));
    let Some(Documentation::String(documentation)) = &hash.documentation else {
        panic!("expected Argon2 completion documentation");
    };
    assert!(documentation.contains("bounded blocking pool"));
    assert!(documentation.contains("rejects a missing `secret`"));
    assert!(documentation.contains("stored separately"));
    let algorithm = items.iter().find(|item| item.label == "argon2id").unwrap();
    assert!(algorithm.detail.as_deref().unwrap().contains("string"));
}

#[test]
fn crypto_jwt_completion_uses_compiler_metadata_for_jwks_methods() {
    let source = "import { jwt as tokens } from \"tyrus:crypto\";\ntokens.";
    let analysis = analyze(source);
    let items = member_completion_items(source, source.len(), &analysis).unwrap();
    for expected in ["fetchJwks", "sign", "verify", "verifyWithJwks"] {
        assert!(
            items.iter().any(|item| item.label == expected),
            "missing `{expected}`"
        );
    }
    let fetch = items.iter().find(|item| item.label == "fetchJwks").unwrap();
    assert!(fetch.detail.as_deref().unwrap().contains("Promise<string>"));
    let Some(Documentation::String(documentation)) = &fetch.documentation else {
        panic!("expected JWKS fetch documentation");
    };
    assert!(documentation.contains("HTTPS"));
    assert!(documentation.contains("DNS"));
    assert!(documentation.contains("single-flight"));
}

#[test]
fn crypto_method_signature_help_preserves_aliases_and_parameter_names() {
    let source = r#"import { jwt as tokens } from "tyrus:crypto";
interface Claims { sub: string; }
const key: string = "0123456789abcdef0123456789abcdef";
const claims: Claims = { sub: "user-42" };
const token: string = tokens.sign(claims, key);
"#;
    let analysis = analyze(source);
    let sign = crate::backend::native_crypto_call_signature(&analysis, "tokens.sign").unwrap();
    assert_eq!(sign.parameters, ["payload", "key", "options"]);
    assert!(sign.detail.unwrap().contains("<T>"));
    let fetch =
        crate::backend::native_crypto_call_signature(&analysis, "tokens.fetchJwks").unwrap();
    assert_eq!(fetch.parameters, ["url", "options"]);
    assert!(fetch.detail.unwrap().contains("Promise<string>"));
}

#[test]
fn encoding_method_signature_help_preserves_aliases_and_parameter_names() {
    let source = r#"import { utf16 as windowsText } from "tyrus:encoding";
const bytes: u8[] = windowsText.encodeLE("A😀");
const text: string = windowsText.decodeLE(bytes);
"#;
    let analysis = analyze(source);
    let encode =
        crate::backend::native_crypto_call_signature(&analysis, "windowsText.encodeLE").unwrap();
    assert_eq!(encode.parameters, ["text"]);
    assert!(encode.detail.unwrap().contains("u8[]"));
    let decode =
        crate::backend::native_crypto_call_signature(&analysis, "windowsText.decodeLE").unwrap();
    assert_eq!(decode.parameters, ["bytes"]);
    assert!(decode.detail.unwrap().contains("string"));
}

#[test]
fn hex_signature_help_uses_byte_and_text_parameter_names() {
    let source = r#"import { hex } from "tyrus:encoding";
const text: string = hex.encode([0xde, 0xad]);
const bytes: u8[] = hex.decode(text);
"#;
    let analysis = analyze(source);
    let encode = crate::backend::native_crypto_call_signature(&analysis, "hex.encode").unwrap();
    assert_eq!(encode.parameters, ["bytes"]);
    assert!(encode.detail.unwrap().contains("string"));
    let decode = crate::backend::native_crypto_call_signature(&analysis, "hex.decode").unwrap();
    assert_eq!(decode.parameters, ["text"]);
    assert!(decode.detail.unwrap().contains("u8[]"));
}

/// The diagnostic is built by hand rather than produced by `analyze`: a
/// single-file analysis does not resolve `tyrus:task`, and what is under test
/// here is the edit the Quick Fix derives from a range and a message.
fn spawn_quick_fix_edit(
    source: &str,
    call: &str,
    message: &str,
) -> Option<(String, tower_lsp::lsp_types::Range)> {
    let start = source
        .find(call)
        .expect("the call must appear in the source");
    let uri = Url::parse("file:///test.tyr").unwrap();
    let diagnostic = Diagnostic {
        range: byte_range_to_lsp(source, start..start + call.len()),
        severity: Some(tower_lsp::lsp_types::DiagnosticSeverity::ERROR),
        code: Some(NumberOrString::String("E3031".to_string())),
        message: message.to_string(),
        ..Diagnostic::default()
    };
    let mut actions = Vec::new();
    crate::server::push_call_task_directly_code_action(&mut actions, &uri, source, &diagnostic);
    let action = match actions.first()? {
        CodeActionOrCommand::CodeAction(action) => action,
        CodeActionOrCommand::Command(_) => panic!("expected a code action"),
    };
    assert_eq!(
        action.title,
        "Call the task directly instead of spawning it"
    );
    let edit = action
        .edit
        .as_ref()
        .and_then(|edit| edit.changes.as_ref())
        .and_then(|changes| changes.get(&uri))
        .and_then(|edits| edits.first())
        .expect("expected edit");
    Some((edit.new_text.clone(), edit.range))
}

const AWAIT_SPAWN_DIRECTLY: &str =
    "awaiting `spawn(...)` directly defeats the purpose of running it in the background";

#[test]
fn awaiting_spawn_of_a_named_task_offers_calling_it_directly() {
    let source = "async function main(): Promise<void> { const value = await spawn(work); }\n";
    let (new_text, range) =
        spawn_quick_fix_edit(source, "spawn(work)", AWAIT_SPAWN_DIRECTLY).expect("expected a fix");
    assert_eq!(new_text, "work()");
    assert_eq!(
        &source[position_to_byte_offset(source, range.start)
            ..position_to_byte_offset(source, range.end)],
        "spawn(work)"
    );
}

#[test]
fn awaiting_spawn_of_a_literal_task_parenthesises_it_before_calling() {
    let source = "async function main(): Promise<void> { const value = await spawn(async (): Promise<i32> => { return 1; }); }\n";
    let (new_text, _) = spawn_quick_fix_edit(
        source,
        "spawn(async (): Promise<i32> => { return 1; })",
        AWAIT_SPAWN_DIRECTLY,
    )
    .expect("expected a fix");
    assert_eq!(new_text, "(async (): Promise<i32> => { return 1; })()");
}

/// The `.join()` form is the same diagnostic, but its correction is a decision
/// about what work belongs between the spawn and the join, so it gets the
/// `help:` text and no Quick Fix.
#[test]
fn awaiting_a_spawn_join_chain_offers_no_quick_fix() {
    let source =
        "async function main(): Promise<void> { const value = await spawn(work).join(); }\n";
    assert!(spawn_quick_fix_edit(
        source,
        "spawn(work).join()",
        "awaiting `spawn(...).join()` in the same expression defeats the purpose of running it in the background",
    )
    .is_none());
}

#[test]
fn tasks_method_calls_record_their_receiver_for_signature_help() {
    let source = concat!(
        "async function main(): Promise<void> {\n",
        "    const numbers: i32[] = [1, 2];\n",
        "    console.log(numbers.join(\", \"));\n",
        "}\n",
    );
    let analysis = analyze(source);
    let call = analysis
        .call_sites
        .iter()
        .find(|call| call.callee == "join")
        .expect("expected a `join` call site");
    assert_eq!(call.receiver.as_deref(), Some("numbers"));
}

/// The collision the receiver check exists for: `join` is a method on both
/// `JoinHandle<T>` and an array, and only the receiver's type separates them.
#[test]
fn join_signature_help_follows_the_receiver_type() {
    let handle = Type::Apply {
        name: "JoinHandle".to_string(),
        args: vec![Type::I32],
    };
    let signature = crate::backend::tasks_instance_call_signature(&handle, "join")
        .expect("expected a `JoinHandle<T>.join()` signature");
    assert!(signature.parameters.is_empty());
    assert_eq!(signature.detail.as_deref(), Some("() => Promise<i32>"));

    assert!(
        crate::backend::tasks_instance_call_signature(&Type::Array(Box::new(Type::I32)), "join")
            .is_none(),
        "an array must keep `Array.prototype.join`'s own signature"
    );
}

#[test]
fn tasks_instance_signature_help_names_payload_parameters() {
    let sender = Type::Apply {
        name: "Sender".to_string(),
        args: vec![Type::Str],
    };
    let send = crate::backend::tasks_instance_call_signature(&sender, "send")
        .expect("expected a `Sender<T>.send()` signature");
    assert_eq!(send.parameters, vec!["value"]);
    assert_eq!(
        send.detail.as_deref(),
        Some("(value: string) => Promise<void>")
    );

    let semaphore = Type::Named("Semaphore".to_string());
    let acquire = crate::backend::tasks_instance_call_signature(&semaphore, "acquire")
        .expect("expected a `Semaphore.acquire()` signature");
    assert!(acquire.parameters.is_empty());

    assert!(
        crate::backend::tasks_instance_call_signature(&semaphore, "release").is_none(),
        "a method the type does not have has no signature"
    );
}

#[test]
fn signature_parameter_names_reads_a_rendered_parameter_list() {
    assert_eq!(
        crate::backend::signature_parameter_names("(value: T, retries: i32) => void"),
        vec!["value", "retries"]
    );
    assert!(crate::backend::signature_parameter_names("() => Promise<i32>").is_empty());
    assert_eq!(
        crate::backend::signature_parameter_names("(capacity?: usize) => Semaphore"),
        vec!["capacity"]
    );
}

/// The minimal "borrow it" fix is only a fix while the binding's type follows
/// from its initializer. Against an explicit `: string` the borrow contradicts
/// the annotation and the edit trades `E0382` for `E0308`, so only the
/// annotated declaration is offered, and it becomes the preferred one.
#[test]
fn moved_value_with_an_explicit_annotation_only_offers_the_annotated_declaration() {
    let source = "const main = (): void => {\n    const a = \"a\";\n    const b: string = a;\n\n    console.log(a);\n    console.log(b);\n};\n";
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E0382")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let uri = Url::parse("file:///workspace/src/main.tyr").unwrap();
    let lsp = diagnostic_to_lsp(&uri, source, diagnostic);
    let actions = quick_fixes_for_diagnostics(
        &uri,
        source,
        std::path::Path::new("/workspace/src/main.tyr"),
        &[],
        &[],
        &[lsp],
    );
    assert_eq!(actions.len(), 1, "actions: {actions:#?}");
    let CodeActionOrCommand::CodeAction(action) = &actions[0] else {
        panic!("expected a code action, got {:#?}", actions[0]);
    };
    assert_eq!(
        action.title,
        "Replace the declaration with `const b: &string = &a;`"
    );
    assert_eq!(action.is_preferred, Some(true));

    let edits = action
        .edit
        .as_ref()
        .and_then(|edit| edit.changes.as_ref())
        .and_then(|changes| changes.get(&uri))
        .expect("action should carry workspace edits");
    let mut fixed = source.to_string();
    for edit in edits {
        let start = position_to_byte_offset(source, edit.range.start);
        let end = position_to_byte_offset(source, edit.range.end);
        fixed.replace_range(start..end, &edit.new_text);
    }
    assert!(fixed.contains("const b: &string = &a;"), "fixed: {fixed}");
    // The whole point: the result compiles.
    let repaired = analyze(&fixed);
    assert!(
        repaired.diagnostics.is_empty(),
        "the applied fix must leave no diagnostics: {:#?}",
        repaired.diagnostics
    );
}

/// The compiler's `help:` names the exact replacement and the diagnostic's own
/// range is the annotation, so the correction is a straight replacement.
#[test]
fn a_binding_annotated_without_a_borrow_offers_changing_the_annotation() {
    let source = "const main = (): void => {\n    const a = \"a\";\n    const b: string = &a;\n\n    console.log(a);\n    console.log(b);\n};\n";
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E0308")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let uri = Url::parse("file:///workspace/src/main.tyr").unwrap();
    let lsp = diagnostic_to_lsp(&uri, source, diagnostic);
    let actions = quick_fixes_for_diagnostics(
        &uri,
        source,
        std::path::Path::new("/workspace/src/main.tyr"),
        &[],
        &[],
        &[lsp],
    );
    let CodeActionOrCommand::CodeAction(action) = actions
        .iter()
        .find(|action| match action {
            CodeActionOrCommand::CodeAction(action) => {
                action.title == "Change the annotation to `&string`"
            }
            CodeActionOrCommand::Command(_) => false,
        })
        .unwrap_or_else(|| panic!("actions: {actions:#?}"))
    else {
        unreachable!()
    };

    let edits = action
        .edit
        .as_ref()
        .and_then(|edit| edit.changes.as_ref())
        .and_then(|changes| changes.get(&uri))
        .expect("action should carry workspace edits");
    let mut fixed = source.to_string();
    for edit in edits {
        let start = position_to_byte_offset(source, edit.range.start);
        let end = position_to_byte_offset(source, edit.range.end);
        fixed.replace_range(start..end, &edit.new_text);
    }
    assert!(fixed.contains("const b: &string = &a;"), "fixed: {fixed}");
    let repaired = analyze(&fixed);
    assert!(
        repaired.diagnostics.is_empty(),
        "the applied fix must leave no diagnostics: {:#?}",
        repaired.diagnostics
    );
}

#[test]
fn borrow_annotation_help_is_only_read_from_its_own_message() {
    assert_eq!(
        crate::server::diagnostic_change_annotation_to_borrow_help(
            "change the annotation to `&string` if this binding should store a borrow"
        )
        .as_deref(),
        Some("&string")
    );
    assert!(crate::server::diagnostic_change_annotation_to_borrow_help(
        "change the return type to `Promise<i32>`"
    )
    .is_none());
}

#[test]
fn inferred_type_hint_shows_a_for_counter_as_its_bound_type() {
    // The counter takes its type from the loop bound, so the inlay hint has to
    // show `usize` and not the `i32` a bare integer literal would infer.
    let source = concat!(
        "const items = [1, 2, 3];\n",
        "for (let i = 0; i < items.length; i++) {\n",
        "    print(items[i]);\n",
        "}\n",
    );
    let analysis = analyze(source);
    let hints = inferred_type_hints(source, &analysis);
    let types: Vec<&str> = hints.iter().map(|(_, ty)| ty.as_str()).collect();
    assert_eq!(types, vec!["i32[]", "usize"]);
}

#[test]
fn inferred_type_hint_keeps_a_signed_for_counter_as_i32() {
    let source = concat!(
        "const limit: i32 = 3;\n",
        "for (let i = 0; i < limit; i++) {\n",
        "    print(i);\n",
        "}\n",
    );
    let analysis = analyze(source);
    let hints = inferred_type_hints(source, &analysis);
    let types: Vec<&str> = hints.iter().map(|(_, ty)| ty.as_str()).collect();
    assert_eq!(types, vec!["i32"]);
}

/// A `tyrus:test` registrar modifier error reaches the editor anchored at the
/// member, with its `help:`, when the document resolves the import the way the
/// module loader does.
#[test]
fn test_modifier_diagnostic_publishes_the_member_range_and_help_to_lsp() {
    use std::collections::HashMap;
    use tyrus_core::analysis::{analyze_with_context, AnalyzeContext};
    use tyrus_core::test::{test_type, TEST_TARGET};

    let source = "import { test } from \"tyrus:test\";\n\ntest.wat(\"unknown\", () => {});\ntest(\"later\", () => {});\n";
    let import_types = HashMap::from([("test".to_string(), test_type())]);
    let import_targets = HashMap::from([("test".to_string(), TEST_TARGET.to_string())]);
    let analysis = analyze_with_context(
        source,
        AnalyzeContext {
            import_types: Some(&import_types),
            import_targets: Some(&import_targets),
            ..AnalyzeContext::default()
        },
    );
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E0599")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    assert_eq!(diagnostic.message, "no modifier named `wat` on `test`");
    let uri = Url::parse("file:///suite.test.tyr").unwrap();
    let lsp_diagnostic = diagnostic_to_lsp(&uri, source, diagnostic);
    let member = source.find("wat").expect("member is present");
    assert_eq!(
        lsp_diagnostic.range,
        byte_range_to_lsp(source, member..member + "wat".len())
    );
    assert_eq!(
        diagnostic.help,
        ["the available modifiers are `test.skip`, `test.only`, `test.todo` or `test.each`"]
    );
}

/// Native imports must preserve their runtime target during editor analysis.
/// Their function type alone is insufficient to recognize registrar modifiers.
#[test]
fn test_registrar_modifiers_are_valid_with_lsp_import_targets() {
    use std::collections::HashMap;
    use tyrus_core::analysis::{analyze_with_context, AnalyzeContext};
    use tyrus_core::test::{test_type, IT_TARGET, TEST_TARGET};

    let source = concat!(
        "import { it, test } from \"tyrus:test\";\n\n",
        "it.skip(\"later\", () => {});\n",
        "test.todo(\"unicode initials\");\n",
        "test.each(\"clamps\", [-5, 0, 5], (value: i32) => {});\n",
    );
    let import_types = HashMap::from([
        ("it".to_string(), test_type()),
        ("test".to_string(), test_type()),
    ]);
    let import_targets = HashMap::from([
        ("it".to_string(), IT_TARGET.to_string()),
        ("test".to_string(), TEST_TARGET.to_string()),
    ]);
    let analysis = analyze_with_context(
        source,
        AnalyzeContext {
            import_types: Some(&import_types),
            import_targets: Some(&import_targets),
            ..AnalyzeContext::default()
        },
    );
    assert!(
        !analysis
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "E0599"),
        "diagnostics: {:#?}",
        analysis.diagnostics
    );
}

/// Hovering a matcher, a chain modifier, or a registrar modifier shows its
/// signature and what it does, from the same catalog completion reads.
#[test]
fn test_framework_hover_describes_matchers_and_modifiers() {
    let source = "import { describe, test, expect } from \"tyrus:test\";\n\ntest.skip(\"later\", () => {\n    expect(2).not.toBeCloseTo(3);\n});\n";
    let at = |needle: &str| {
        let start = source.find(needle).expect("fragment is present");
        start + 1
    };

    let (range, markdown) = test_framework_hover_at(source, at("skip(")).expect("modifier hover");
    assert_eq!(&source[range], "skip");
    assert!(markdown.contains("test.skip(name, callback)"), "{markdown}");
    assert!(markdown.contains("Test modifier."), "{markdown}");

    let (range, markdown) =
        test_framework_hover_at(source, at("toBeCloseTo(")).expect("matcher hover");
    assert_eq!(&source[range], "toBeCloseTo");
    assert!(markdown.contains("toBeCloseTo(expected)"), "{markdown}");
    assert!(markdown.contains("within `0.005`"), "{markdown}");

    let (range, markdown) = test_framework_hover_at(source, at("not.")).expect("not hover");
    assert_eq!(&source[range], "not");
    assert!(markdown.contains("Inverts the matcher"), "{markdown}");

    // The two promise modifiers say which outcome they assert, so hovering one
    // tells the reader whether the matcher sees the promise or its value.
    let settling = "import { expect } from \"tyrus:test\";\n\nexpect(load()).rejects.toThrow();\nexpect(load()).resolves.toBe(1);\n";
    let (range, markdown) =
        test_framework_hover_at(settling, settling.find("rejects").unwrap() + 1)
            .expect("rejects hover");
    assert_eq!(&settling[range], "rejects");
    assert!(markdown.contains("asserts that it failed"), "{markdown}");
    let (range, markdown) =
        test_framework_hover_at(settling, settling.find("resolves").unwrap() + 1)
            .expect("resolves hover");
    assert_eq!(&settling[range], "resolves");
    assert!(markdown.contains("the value it resolved to"), "{markdown}");

    // Without the import, none of it is the test framework.
    let plain = "const value = 1;\nvalue.toBe(2);\n";
    assert!(test_framework_hover_at(plain, plain.find("toBe").unwrap() + 1).is_none());
}

/// Applies `edits` to `source`, right to left so earlier offsets stay valid.
fn apply_edits(source: &str, edits: &[tower_lsp::lsp_types::TextEdit]) -> String {
    let mut text = source.to_string();
    let mut ranges: Vec<_> = edits
        .iter()
        .map(|edit| {
            (
                crate::positions::position_to_byte_offset(source, edit.range.start),
                crate::positions::position_to_byte_offset(source, edit.range.end),
                edit.new_text.clone(),
            )
        })
        .collect();
    ranges.sort_by_key(|(start, ..)| std::cmp::Reverse(*start));
    for (start, end, new_text) in ranges {
        text.replace_range(start..end, &new_text);
    }
    text
}

/// The Quick Fixes for a promise modifier that contradicts what follows it.
///
/// The edits are applied here rather than only inspected: what matters is the
/// source the user is left with, and an off-by-one in the range that keeps or
/// eats a dot is invisible in the range alone.
#[test]
fn promise_modifier_quick_fixes_repair_the_chain() {
    let uri = Url::parse("file:///suite.test.tyr").unwrap();
    let diagnostic_for = |source: &str, member: &str, message: &str| {
        let start = source.find(member).expect("member is present");
        Diagnostic {
            range: byte_range_to_lsp(source, start..start + member.len()),
            severity: Some(tower_lsp::lsp_types::DiagnosticSeverity::ERROR),
            code: Some(NumberOrString::String("E0599".to_string())),
            message: message.to_string(),
            ..Diagnostic::default()
        }
    };
    let edits_of = |action: &CodeActionOrCommand, uri: &Url| match action {
        CodeActionOrCommand::CodeAction(action) => (
            action.title.clone(),
            action
                .edit
                .as_ref()
                .and_then(|edit| edit.changes.as_ref())
                .and_then(|changes| changes.get(uri))
                .cloned()
                .expect("expected edits"),
        ),
        CodeActionOrCommand::Command(_) => panic!("expected a code action"),
    };

    // `toThrow` after `.resolves` has exactly one reading: the author meant to
    // assert a failure, so the modifier is retyped and the matcher stays.
    let source = "expect(load()).resolves.toThrow(\"boom\");\n";
    let mut actions = Vec::new();
    crate::server::push_promise_modifier_code_actions(
        &mut actions,
        &uri,
        source,
        &diagnostic_for(
            source,
            "toThrow",
            "`.toThrow()` does not follow `.resolves`",
        ),
    );
    assert_eq!(actions.len(), 1, "{actions:#?}");
    let (title, edits) = edits_of(&actions[0], &uri);
    assert_eq!(title, "Change `.resolves` to `.rejects`");
    assert_eq!(
        apply_edits(source, &edits),
        "expect(load()).rejects.toThrow(\"boom\");\n"
    );

    // Both modifiers written: which one was meant is not in the code, so both
    // outcomes are offered and each one drops the other, dot included.
    let source = "expect(load()).resolves.rejects.toThrow();\n";
    let mut actions = Vec::new();
    crate::server::push_promise_modifier_code_actions(
        &mut actions,
        &uri,
        source,
        &diagnostic_for(
            source,
            "toThrow",
            "`.resolves` and `.rejects` ask opposite questions of the same promise",
        ),
    );
    assert_eq!(actions.len(), 2, "{actions:#?}");
    let (first, first_edits) = edits_of(&actions[0], &uri);
    assert_eq!(first, "Keep `.resolves` and drop `.rejects`");
    assert_eq!(
        apply_edits(source, &first_edits),
        "expect(load()).resolves.toThrow();\n"
    );
    let (second, second_edits) = edits_of(&actions[1], &uri);
    assert_eq!(second, "Keep `.rejects` and drop `.resolves`");
    assert_eq!(
        apply_edits(source, &second_edits),
        "expect(load()).rejects.toThrow();\n"
    );

    // Nothing to repair when no modifier precedes the matcher.
    let source = "expect(load()).toThrow();\n";
    let mut actions = Vec::new();
    crate::server::push_promise_modifier_code_actions(
        &mut actions,
        &uri,
        source,
        &diagnostic_for(
            source,
            "toThrow",
            "`.toThrow()` does not follow `.resolves`",
        ),
    );
    assert!(actions.is_empty(), "{actions:#?}");
}

#[test]
fn invalid_typeof_category_quick_fix_replaces_only_an_unambiguous_literal() {
    let source = "const main = (): void => {\n    const value: unknown = 1;\n    if (typeof value === \"String\") {\n        console.log(value);\n    }\n    if (typeof value === \"number\") {\n        console.log(value);\n    }\n};\n";
    let analysis = analyze(source);
    let uri = Url::parse("file:///workspace/src/main.tyr").unwrap();
    let diagnostics = analysis
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code == "E0795")
        .map(|diagnostic| diagnostic_to_lsp(&uri, source, diagnostic))
        .collect::<Vec<_>>();
    assert_eq!(
        diagnostics.len(),
        2,
        "diagnostics: {:#?}",
        analysis.diagnostics
    );

    let actions = quick_fixes_for_diagnostics(
        &uri,
        source,
        std::path::Path::new("/workspace/src/main.tyr"),
        &[],
        &[],
        &diagnostics,
    );
    assert_eq!(
        actions.len(),
        1,
        "`\"number\"` must not get a guessed fix: {actions:#?}"
    );
    let CodeActionOrCommand::CodeAction(action) = &actions[0] else {
        panic!("expected a code action, got {:#?}", actions[0]);
    };
    assert_eq!(action.title, "Replace with `\"string\"`");
    assert_eq!(action.kind, Some(CodeActionKind::QUICKFIX));
    let edits = action
        .edit
        .as_ref()
        .and_then(|edit| edit.changes.as_ref())
        .and_then(|changes| changes.get(&uri))
        .expect("action should carry workspace edits");
    let mut fixed = source.to_string();
    for edit in edits {
        let start = position_to_byte_offset(source, edit.range.start);
        let end = position_to_byte_offset(source, edit.range.end);
        fixed.replace_range(start..end, &edit.new_text);
    }
    assert!(
        fixed.contains("if (typeof value === \"string\") {"),
        "{fixed}"
    );
    assert!(
        fixed.contains("if (typeof value === \"number\") {"),
        "{fixed}"
    );
}

/// Applies single-line or multi-line LSP edits to an ASCII source, last edit
/// first so earlier offsets stay valid.
fn apply_quick_fix_edits(source: &str, edits: &[TextEdit]) -> String {
    let offset = |position: Position| {
        let line_start = source
            .split_inclusive('\n')
            .take(position.line as usize)
            .map(str::len)
            .sum::<usize>();
        line_start + position.character as usize
    };
    let mut ordered = edits.to_vec();
    ordered.sort_by_key(|edit| std::cmp::Reverse(offset(edit.range.start)));
    let mut fixed = source.to_string();
    for edit in ordered {
        fixed.replace_range(
            offset(edit.range.start)..offset(edit.range.end),
            &edit.new_text,
        );
    }
    fixed
}

fn type_name_diagnostic(source: &str, name: &str) -> Diagnostic {
    let start = source.find(name).unwrap();
    let line = source[..start].matches('\n').count() as u32;
    let character = (start - source[..start].rfind('\n').map_or(0, |index| index + 1)) as u32;
    Diagnostic {
        range: Range {
            start: Position { line, character },
            end: Position {
                line,
                character: character + name.len() as u32,
            },
        },
        code: Some(NumberOrString::String("E0412".to_string())),
        message: format!("cannot find type `{name}` in this scope"),
        ..Diagnostic::default()
    }
}

#[test]
fn unknown_native_interface_type_offers_an_import_quick_fix() {
    let source = "import { utf8 } from \"tyrus:encoding\";\n\nconst main = (): void => {\n    try {\n        console.log(utf8.decode([255]));\n    } catch (error: EncodingError) {\n        console.log(error.code);\n    }\n};\n";
    let uri = Url::parse("file:///workspace/src/main.tyr").unwrap();
    let current_path = std::path::PathBuf::from("/workspace/src/main.tyr");
    let actions = quick_fixes_for_diagnostics(
        &uri,
        source,
        &current_path,
        &[],
        &[],
        &[type_name_diagnostic(source, "EncodingError")],
    );
    let action = actions
        .iter()
        .find_map(|action| match action {
            CodeActionOrCommand::CodeAction(action)
                if action.title == "Import `EncodingError` from `tyrus:encoding`" =>
            {
                Some(action)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing import quick fix: {actions:#?}"));
    assert_eq!(action.is_preferred, Some(true));
    let edits = &action.edit.as_ref().unwrap().changes.as_ref().unwrap()[&uri];
    let fixed = apply_quick_fix_edits(source, edits);
    assert!(
        fixed.lines().any(|line| line.starts_with("import")
            && line.contains("EncodingError")
            && line.contains("\"tyrus:encoding\"")),
        "fixed source:\n{fixed}"
    );
    assert!(fixed.contains("catch (error: EncodingError)"), "{fixed}");

    let unknown = "const main = (): void => {\n    try {\n        console.log(1);\n    } catch (error: Bogus) {\n        console.log(error);\n    }\n};\n";
    let actions = quick_fixes_for_diagnostics(
        &uri,
        unknown,
        &current_path,
        &[],
        &[],
        &[type_name_diagnostic(unknown, "Bogus")],
    );
    assert!(
        !actions.iter().any(|action| matches!(
            action,
            CodeActionOrCommand::CodeAction(action) if action.title.starts_with("Import")
        )),
        "a type no module exports must not get an import fix: {actions:#?}"
    );
}

/// Editor support keeps its own tables of a module's exports, and a name that
/// is in the module but not in those tables fails silently: no hover, no
/// completion, no import example, and a build that still succeeds. That is how
/// `HttpCacheOptions` and `HttpReplyOptions` shipped invisible.
#[test]
fn every_http_export_is_known_to_editor_support() {
    let indexed = crate::native::native_exports()
        .into_iter()
        .map(|export| export.name)
        .collect::<Vec<_>>();

    for name in tyrus_core::module_loader::native_export_names("tyrus:http") {
        assert!(
            crate::native::native_import_type("tyrus:http", &name).is_some(),
            "`{name}` is exported by `tyrus:http` but has no type for hover or completion"
        );
        assert!(
            crate::native::native_import_detail("tyrus:http", &name).is_some(),
            "`{name}` is exported by `tyrus:http` but has no signature detail"
        );
        assert!(
            crate::native::native_import_example("tyrus:http", &name, &name).is_some(),
            "`{name}` is exported by `tyrus:http` but has no import example"
        );
        assert!(
            indexed.contains(&name),
            "`{name}` is exported by `tyrus:http` but is missing from the export index"
        );
    }
}

/// `Sender`, `Receiver` and `JoinHandle` are exported by `tyrus:task`, so an
/// annotation naming one without the import gets the same one-edit fix as any
/// other native type.
#[test]
fn an_unimported_task_handle_type_offers_its_import_as_a_quick_fix() {
    let source = "import { channel } from \"tyrus:task\";\n\nasync function produce(tx: Sender<u64>): Promise<void> {\n    await tx.send(1);\n}\n";
    let uri = Url::parse("file:///workspace/src/main.tyr").unwrap();
    let current_path = std::path::PathBuf::from("/workspace/src/main.tyr");
    let diagnostic = Diagnostic {
        range: Range {
            start: Position {
                line: 2,
                character: 27,
            },
            end: Position {
                line: 2,
                character: 38,
            },
        },
        code: Some(tower_lsp::lsp_types::NumberOrString::String(
            "E0412".to_string(),
        )),
        message: "cannot find type `Sender` in this scope".to_string(),
        ..Diagnostic::default()
    };

    let actions = quick_fixes_for_diagnostics(
        &uri,
        source,
        &current_path,
        &[],
        &[],
        std::slice::from_ref(&diagnostic),
    );
    let action = actions
        .iter()
        .find_map(|action| match action {
            CodeActionOrCommand::CodeAction(action) => Some(action),
            _ => None,
        })
        .expect("the missing task handle type offers its import");
    assert_eq!(action.title, "Import `Sender` from `tyrus:task`");
    let edit = action
        .edit
        .as_ref()
        .and_then(|edit| edit.changes.as_ref())
        .and_then(|changes| changes.get(&uri))
        .expect("the fix edits this file");
    assert_eq!(edit.len(), 1);
    assert!(
        edit[0].new_text.contains("Sender"),
        "unexpected edit: {}",
        edit[0].new_text
    );
}

#[test]
fn a_throwing_function_argument_offers_to_declare_throws_on_the_parameter_type() {
    let source = "function failText(): void throws string {\n    throw \"boom\";\n}\nconst run = (action: () => void): void => {\n    action();\n};\nconst main = (): void => {\n    run(failText);\n};\n";
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E3298")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let uri = Url::parse("file:///test.tyr").unwrap();
    let lsp_diagnostic = diagnostic_to_lsp(&uri, source, diagnostic);
    let mut actions = Vec::new();
    crate::server::push_function_type_throws_code_action(
        &mut actions,
        &uri,
        source,
        &lsp_diagnostic,
    );
    let action = actions
        .iter()
        .find_map(|action| match action {
            CodeActionOrCommand::CodeAction(action) => Some(action),
            _ => None,
        })
        .expect("the parameter annotation is in this file");
    assert_eq!(action.title, "Declare `throws string` in the function type");
    let edit = action
        .edit
        .as_ref()
        .and_then(|edit| edit.changes.as_ref())
        .and_then(|changes| changes.get(&uri))
        .expect("the fix edits this file");
    assert_eq!(edit.len(), 1);
    assert_eq!(edit[0].new_text, " throws string");
    let annotation_end = source.find("() => void").unwrap() + "() => void".len();
    assert_eq!(
        edit[0].range,
        crate::positions::byte_range_to_lsp(source, annotation_end..annotation_end)
    );
}

#[test]
fn a_throwing_function_initializer_adds_its_effect_to_a_type_that_already_throws() {
    let source = "function failText(): void throws string {\n    throw \"boom\";\n}\nfunction failNumber(): void throws i32 {\n    throw 1;\n}\nconst main = (): void => {\n    const first: () => void throws string = failText;\n    const second: () => void throws string = failNumber;\n};\n";
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E3298")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    let uri = Url::parse("file:///test.tyr").unwrap();
    let lsp_diagnostic = diagnostic_to_lsp(&uri, source, diagnostic);
    let mut actions = Vec::new();
    crate::server::push_function_type_throws_code_action(
        &mut actions,
        &uri,
        source,
        &lsp_diagnostic,
    );
    let CodeActionOrCommand::CodeAction(action) = actions.first().expect("an action") else {
        panic!("expected a code action");
    };
    let edit = &action.edit.as_ref().unwrap().changes.as_ref().unwrap()[&uri];
    assert_eq!(edit[0].new_text, " | i32");
    let second = source.find("const second").unwrap();
    let annotation_end = second + source[second..].find(" = failNumber").unwrap();
    assert_eq!(
        edit[0].range,
        crate::positions::byte_range_to_lsp(source, annotation_end..annotation_end)
    );
}
