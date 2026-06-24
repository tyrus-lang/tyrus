use super::*;

#[test]
fn reports_unused_import_and_unknown_function() {
    let analysis = analyze(
        r#"import { readFileSync } from "rsts:fs";
           missing();"#,
    );
    assert!(analysis
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.message == "unused import `readFileSync`"));
    assert!(analysis.diagnostics.iter().any(|diagnostic| diagnostic
        .message
        .contains("undeclared identifier `missing`")));
}

#[test]
fn exposes_types_for_hover() {
    let source = "const greet = (name: &string): void => { console.log(name); };";
    let analysis = analyze(source);
    let offset = source.rfind("name").unwrap();
    let symbol = analysis.symbol_at(offset).unwrap();
    assert_eq!(symbol.name, "name");
    assert_eq!(symbol.ty, "&string");
}

#[test]
fn exposes_contextually_inferred_callback_parameter_types() {
    let source = "const main = (): void => { const values: i32[] = [1]; const mapped: i32[] = values.map(value => value * 2); };";
    let analysis = analyze(source);
    let parameter = analysis
        .symbols
        .iter()
        .find(|symbol| symbol.kind == SymbolKind::Parameter && symbol.name == "value")
        .unwrap_or_else(|| panic!("symbols: {:#?}", analysis.symbols));
    assert_eq!(parameter.ty, "i32");
    assert_eq!(parameter.semantic_type, Some(Type::I32));
}

#[test]
fn attaches_documentation_to_declarations() {
    let source = r#"/**
 * Adds two integers.
 *
 * @param left First operand
 * @param right Second operand
 * @returns Sum of the operands
 */
const add = (left: i32, right: i32): i32 => left + right;"#;
    let analysis = analyze(source);
    let symbol = analysis.symbol_named("add").unwrap();
    let doc = symbol
        .documentation
        .as_ref()
        .expect("expected documentation");
    assert_eq!(doc.summary, "Adds two integers.");
    assert_eq!(
        doc.params.get("left").map(String::as_str),
        Some("First operand")
    );
    assert_eq!(
        doc.params.get("right").map(String::as_str),
        Some("Second operand")
    );
    assert_eq!(doc.returns.as_deref(), Some("Sum of the operands"));
}

#[test]
fn exposes_interface_documentation_symbols() {
    let source = r#"/**
 * User profile.
 */
interface User {
    name: string;
}"#;
    let analysis = analyze(source);
    let symbol = analysis.symbol_named("User").unwrap();
    assert_eq!(symbol.kind, SymbolKind::Interface);
    assert_eq!(
        symbol
            .documentation
            .as_ref()
            .map(|doc| doc.summary.as_str()),
        Some("User profile.")
    );
}

#[test]
fn preserves_function_parameter_names_in_symbol_details() {
    let analysis = analyze("export const sum = (left: i32, right: i32): i32 => left + right;");
    let symbol = analysis.symbol_named("sum").unwrap();

    assert_eq!(symbol.ty, "(left: i32, right: i32) => i32");
    assert!(matches!(symbol.semantic_type, Some(Type::Function { .. })));
}

#[test]
fn exposes_function_call_argument_ranges() {
    let source = "const sum = (left: i32, right: i32): i32 => left + right; sum(20, 22);";
    let analysis = analyze(source);
    let call = analysis.call_sites.first().unwrap();

    assert_eq!(call.callee, "sum");
    assert_eq!(&source[call.arguments[0].clone()], "20");
    assert_eq!(&source[call.arguments[1].clone()], "22");
}

#[test]
fn assigns_source_ranges_to_all_semantic_nodes() {
    let source = "const add = (left: i32, right: i32): i32 => left + right;";
    let analysis = analyze(source);
    assert!(analysis
        .node_spans
        .iter()
        .any(|node| node.kind == AstNodeKind::Program && node.range == (0..source.len())));
    assert!(
        analysis
            .node_spans
            .iter()
            .filter(|node| node.kind == AstNodeKind::Parameter)
            .count()
            >= 2
    );
    assert!(analysis
        .node_spans
        .iter()
        .all(|node| node.range.start <= node.range.end && node.range.end <= source.len()));
}

#[test]
fn positions_parser_diagnostics_at_the_offending_token() {
    let source = "const value: i32 = ;";
    let analysis = analyze(source);
    let diagnostic = analysis.diagnostics.first().unwrap();
    assert_eq!(diagnostic.code, "E0002");
    assert!(diagnostic.range.start > 0);
}

#[test]
fn positions_type_errors_at_the_declaration() {
    let source = "const age: i32 = \"twenty\";";
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E0308")
        .unwrap();
    assert_eq!(&source[diagnostic.range.clone()], "age");
}

#[test]
fn positions_missing_object_property_errors_at_the_declaration() {
    let source = r#"
        interface User {
            name: string;
            age: i32;
        }

        const user: User = { name: "Ada" };
        const renamed: User = {
            ...user,
            name: "Grace",
        };
    "#;
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E2741")
        .unwrap_or_else(|| panic!("diagnostics: {:#?}", analysis.diagnostics));
    assert_eq!(&source[diagnostic.range.clone()], "user");
    assert!(diagnostic.range.start < source.find("renamed").unwrap());
}

#[test]
fn positions_mutating_array_method_errors_at_the_receiver() {
    let source = r#"const words: string[] = ["rsts"]; words.push("test");"#;
    let analysis = analyze(source);
    let diagnostic = analysis
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "E0384")
        .unwrap();
    assert_eq!(&source[diagnostic.range.clone()], "words");
    assert!(diagnostic.range.start > source.find(';').unwrap());
}

#[test]
fn resolves_shadowed_names_to_their_lexical_scope() {
    let source = r#"
        const main = (): void => {
            const value: i32 = 1;
            if (true) {
                const value: i32 = 2;
                console.log(value);
            }
            console.log(value);
        };
    "#;
    let analysis = analyze(source);
    let declarations = analysis
        .symbols
        .iter()
        .filter(|symbol| symbol.name == "value")
        .collect::<Vec<_>>();
    let references = analysis
        .references
        .iter()
        .filter(|reference| reference.name == "value")
        .collect::<Vec<_>>();
    assert_eq!(declarations.len(), 2);
    assert_eq!(references.len(), 2);
    assert_eq!(
        references[0].definition,
        Some(declarations[1].declaration.clone())
    );
    assert_eq!(
        references[1].definition,
        Some(declarations[0].declaration.clone())
    );
}

#[test]
fn checks_calls_using_resolved_import_types() {
    let source = r#"
        import { add } from "./math";
        add("wrong", 2);
    "#;
    let imports = HashMap::from([(
        "add".to_string(),
        Type::Function {
            params: vec![Type::I32, Type::I32],
            ret: Box::new(Type::I32),
        },
    )]);
    let analysis = analyze_with_imports(source, &imports);
    assert!(analysis
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.code == "E0308"));
}

#[test]
fn exposes_inferred_expression_types_by_source_range() {
    let source = "const result: i32 = 20 + 22;";
    let analysis = analyze(source);
    let operator = source.find('+').unwrap();
    assert_eq!(analysis.type_at(operator).unwrap().ty, "i32");
    assert_eq!(
        analysis.expression_types.len(),
        analysis
            .node_spans
            .iter()
            .filter(|node| node.kind == AstNodeKind::Expression)
            .count()
    );
}

#[test]
fn keeps_template_interpolation_types_aligned_with_spans() {
    let source = "const message: string = `sum: ${1 + 2}`;";
    let analysis = analyze(source);
    assert_eq!(
        analysis.expression_types.len(),
        analysis
            .node_spans
            .iter()
            .filter(|node| node.kind == AstNodeKind::Expression)
            .count()
    );
    assert_eq!(
        analysis.type_at(source.find('`').unwrap()).unwrap().ty,
        "string"
    );
}
