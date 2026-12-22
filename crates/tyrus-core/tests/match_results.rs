//! A declaration initialized by a `match` is three statements in the tree, and
//! nothing a person sees may show the binding in the middle.

use tyrus_core::analysis::analyze;

const SOURCE: &str = "function parse(): Result<i32, string> { return Ok(1); }\nconst main = (): void => {\n    const total = match parse() { Ok(value) => value, Err(error) => { return; } };\n    print(total);\n};\n";

#[test]
fn the_declaration_is_the_only_symbol() {
    let analysis = analyze(SOURCE);
    assert!(
        analysis.diagnostics.is_empty(),
        "{:?}",
        analysis.diagnostics
    );
    assert!(
        analysis
            .symbols
            .iter()
            .all(|symbol| !symbol.name.contains('$')),
        "{:?}",
        analysis.symbols
    );
    let total = analysis
        .symbols
        .iter()
        .filter(|symbol| symbol.name == "total")
        .collect::<Vec<_>>();
    assert_eq!(total.len(), 1, "{total:?}");
    assert_eq!(&SOURCE[total[0].declaration.clone()], "total");
    assert!(
        format!("{:?}", total[0].semantic_type).contains("I32"),
        "{:?}",
        total[0]
    );
}

#[test]
fn every_name_in_an_arm_refers_to_its_declaration() {
    let analysis = analyze(SOURCE);
    let value = SOURCE.find("=> value").unwrap() + 3;
    let reference = analysis
        .references
        .iter()
        .find(|reference| reference.range.start == value)
        .expect("the value of the arm is a reference");
    assert_eq!(
        reference.definition.clone().map(|range| range.start),
        SOURCE.find("value) =>")
    );
}

/// The type and the uses of the binding declared at `declaration`.
fn uses(source: &str, declaration: usize) -> (String, Vec<usize>) {
    let analysis = analyze(source);
    assert!(
        analysis.diagnostics.is_empty(),
        "{:?}",
        analysis.diagnostics
    );
    let symbol = analysis
        .symbols
        .iter()
        .find(|symbol| symbol.declaration.start == declaration)
        .expect("the pattern declares a symbol");
    let uses = analysis
        .references
        .iter()
        .filter(|reference| reference.definition.as_ref() == Some(&symbol.declaration))
        .map(|reference| reference.range.start)
        .collect();
    (symbol.ty.clone(), uses)
}

#[test]
fn a_pattern_declares_its_names_for_its_own_arm() {
    let source = "interface User { id: i64; name: string; }\nfunction find(): Result<User, string> { return Ok({ id: 1, name: \"Ana\" }); }\nconst show = (value: i32): void => {\n    match (find()) {\n        Ok(value) => { print(value.name); }\n        Err(error) => { print(error, value); }\n    }\n    print(value);\n};\n";
    let outer = source.find("value: i32").unwrap();
    let inner = source.find("value) =>").unwrap();
    assert_eq!(uses(source, inner).1, [source.find("value.name").unwrap()]);
    assert_eq!(
        uses(source, outer).1,
        [
            source.find("value); }\n    }").unwrap(),
            source.rfind("value").unwrap()
        ]
    );
    let error = source.find("error) =>").unwrap();
    assert_eq!(
        uses(source, error),
        (
            "string".to_string(),
            vec![source.find("error, value").unwrap()]
        )
    );
}

#[test]
fn a_renamed_field_of_a_pattern_declares_the_new_name() {
    let source = "interface User { id: i64; name: string; }\nconst show = (user: User): void => {\n    match (user) { { id: key, name } => { print(key, name); } }\n};\n";
    let key = source.find("key, name }").unwrap();
    assert_eq!(
        uses(source, key),
        ("i64".to_string(), vec![source.find("key, name);").unwrap()])
    );
    let name = source.find("name }").unwrap();
    assert_eq!(
        uses(source, name),
        ("string".to_string(), vec![source.find("name);").unwrap()])
    );
}

#[test]
fn a_catch_clause_declares_its_error() {
    let source = "function fail(): void throws string { throw \"no\"; }\nconst main = (): void => {\n    try { fail(); } catch (error: string) { print(error); }\n};\n";
    let error = source.find("error: string").unwrap();
    assert_eq!(
        uses(source, error),
        ("string".to_string(), vec![source.find("error);").unwrap()])
    );
}

#[test]
fn the_code_after_a_match_keeps_its_types() {
    let source = format!(
        "const before = (): void => {{ match (parse()) {{ Ok(value) => {{ print(value); }} Err(error) => {{ print(error); }} }} }};\n{SOURCE}const after = (count: i64): i64 => {{ return count + 1; }};\n"
    );
    let analysis = analyze(&source);
    let start = source.find("count + 1").unwrap();
    assert!(
        analysis
            .expression_types
            .iter()
            .any(
                |expression| expression.range == (start..start + "count + 1".len())
                    && expression.ty == "i64"
            ),
        "{:?}",
        analysis.expression_types
    );
}
