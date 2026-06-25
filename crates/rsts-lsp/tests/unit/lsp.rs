use super::*;
use crate::server::is_valid_inlay_argument_range;
use rsts_core::doc_comments::DocComment;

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
    assert!(markdown.contains("```rsts\ngreet: (name: string) => void\n```"));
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
    assert!(docs.contains("@param value — The input value"));
    assert!(docs.contains("@returns The same value plus one"));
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
    let uri = Url::parse("file:///test.rsts").unwrap();
    let lsp = diagnostic_to_lsp(&uri, source, diagnostic);
    assert!(lsp.message.contains("use of moved value: `name`"));
    assert!(lsp.message.contains("line "));
    assert!(lsp.message.contains("console.log(name);"));
    assert!(lsp.message.contains("^^^^"));
    assert!(lsp.message.contains("value moved here"));
    assert!(lsp.message.contains("help: borrow `name`"));
    assert!(lsp.message.contains("help: for example:\n```typescript"));
    assert!(lsp.message.contains("const moved: &string = &name;"));
    assert!(!lsp.message.contains(" --> "));
    assert!(!lsp.message.contains(" | "));
    let related = lsp.related_information.unwrap();
    assert_eq!(related.len(), 1);
    assert_eq!(related[0].location.uri, uri);
    assert!(related[0].message.contains("value moved here"));
}

#[test]
fn diagnostic_hover_uses_markdown_with_typescript_fix_example() {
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
    assert!(markdown.contains("```typescript\nconst moved: &string = &name;\n```"));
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
    let uri = Url::parse("file:///test.rsts").unwrap();
    let lsp = diagnostic_to_lsp(&uri, source, diagnostic);
    assert!(lsp.message.contains("change the annotation to `&string`"));
    assert!(lsp.message.contains("line "));
    assert!(lsp
        .message
        .contains("const copyBorrowedNewName: string = &copyNewName;"));
    assert!(lsp.message.contains("^^^^"));
    assert!(lsp.message.contains("this expression creates a borrow"));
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
    assert_eq!(items.len(), 13);
    let get = items.iter().find(|item| item.label == "get").unwrap();
    assert_eq!(get.kind, Some(CompletionItemKind::METHOD));
    assert_eq!(
        get.insert_text.as_deref(),
        Some("get(${1:path}, ${2:handler})")
    );
}

#[test]
fn completes_array_methods() {
    let items = array_completion_items();
    assert_eq!(items.len(), 30);
    let push = items.iter().find(|item| item.label == "push").unwrap();
    assert_eq!(push.kind, Some(CompletionItemKind::METHOD));
    assert_eq!(push.insert_text.as_deref(), Some("push(${1:item})"));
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
fn completes_keywords_literals_and_types() {
    let keywords = keyword_completion_items();
    for expected in ["type", "match", "when", "readonly", "of", "null", "true"] {
        assert!(
            keywords.iter().any(|item| item.label == expected),
            "missing keyword completion `{expected}`"
        );
    }

    let source = r#"
        interface User { name: string; }
        type Result = { ok: true } | { ok: false };
    "#;
    let types = type_completion_items(source);
    for expected in [
        "i32",
        "i128",
        "u32",
        "u64",
        "u128",
        "f128",
        "string",
        "unknown",
        "never",
        "Array",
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
    let current = Path::new("/workspace/src/main.rsts");
    let target = Path::new("/workspace/src/functions/greetings.rsts");
    assert_eq!(
        relative_module_source(current, target).as_deref(),
        Some("./functions/greetings")
    );
}

#[test]
fn exposes_native_module_signatures() {
    assert_eq!(
        native_import_type("rsts:fs", "writeFileSync")
            .unwrap()
            .to_string(),
        "(string, string, string) => void"
    );
    assert_eq!(
        native_import_detail("rsts:fs", "writeFileSync"),
        Some("(path: string, data: string, encoding: string) => void")
    );
    assert!(native_import_type("rsts:fs", "missing").is_none());
    assert_eq!(
        native_import_detail("rsts:http", "createRouter"),
        Some("() => HttpRouter")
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
        Some("rsts:fs")
    );
}

#[test]
fn builds_usage_examples_for_native_and_internal_functions() {
    assert_eq!(
        native_import_example("rsts:fs", "writeFileSync", "writeFileSync").as_deref(),
        Some("writeFileSync(\"file.txt\", \"Hello from rsts\", \"utf8\");")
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

    let mut native = CompletionItem {
        label: "writeFileSync".to_string(),
        kind: Some(CompletionItemKind::FUNCTION),
        ..CompletionItem::default()
    };
    apply_function_snippet(
        &mut native,
        "writeFileSync",
        &native_parameter_names("rsts:fs", "writeFileSync").unwrap(),
    );
    assert_eq!(
        native.insert_text.as_deref(),
        Some("writeFileSync(${1:path}, ${2:data}, ${3:encoding})")
    );
}

#[test]
fn creates_first_auto_import_with_a_blank_line() {
    let source = "writeFileSync(\"file.txt\", \"content\", \"utf8\");";
    let analysis = analyze(source);
    let edit = auto_import_edit(source, &analysis, "rsts:fs", "writeFileSync").unwrap();

    assert_eq!(
        edit.range,
        Range::new(Position::new(0, 0), Position::new(0, 0))
    );
    assert_eq!(
        edit.new_text,
        "import { writeFileSync } from \"rsts:fs\";\n\n"
    );
}

#[test]
fn merges_auto_imports_from_the_same_module() {
    let source = "import { writeFileSync } from \"rsts:fs\";\n\nwriteFileSync(\"file.txt\", \"content\", \"utf8\");";
    let analysis = analyze(source);
    let edit = auto_import_edit(source, &analysis, "rsts:fs", "readFileSync").unwrap();
    let start = position_to_byte_offset(source, edit.range.start);
    let end = position_to_byte_offset(source, edit.range.end);
    let mut updated = source.to_string();
    updated.replace_range(start..end, &edit.new_text);

    assert!(updated.starts_with("import { readFileSync, writeFileSync } from \"rsts:fs\";\n\n"));
}

#[test]
fn organizes_native_and_internal_auto_imports() {
    let source = r#"import { zebra } from "../../zebra/tools";
import { alpha } from "../alpha/math";
import { readFileSync } from "rsts:fs";

sum(1, 2);"#;
    let analysis = analyze(source);
    let edit = auto_import_edit(source, &analysis, "rsts:assert", "assert").unwrap();
    let start = position_to_byte_offset(source, edit.range.start);
    let end = position_to_byte_offset(source, edit.range.end);
    let mut updated = source.to_string();
    updated.replace_range(start..end, &edit.new_text);

    assert_eq!(
        updated,
        r#"import { assert } from "rsts:assert";
import { readFileSync } from "rsts:fs";

import { alpha } from "../alpha/math";
import { zebra } from "../../zebra/tools";

sum(1, 2);"#
    );
}
