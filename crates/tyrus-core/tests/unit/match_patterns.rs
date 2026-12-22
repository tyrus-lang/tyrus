use super::super::*;
use crate::parser::Parser;

/// The errors of `source`: code, the text it points at, message and help.
fn errors(source: &str) -> Vec<(&'static str, String, String, Vec<String>)> {
    let program = Parser::from_source(source)
        .unwrap()
        .parse_program()
        .unwrap();
    TypeChecker::new()
        .check_program(&program)
        .into_iter()
        .filter(|diagnostic| !diagnostic.code.starts_with('W'))
        .map(|diagnostic| {
            let text = diagnostic
                .span
                .map(|span| source[span.start..span.end].to_string())
                .unwrap_or_default();
            (
                diagnostic.code,
                text,
                diagnostic.message.clone(),
                diagnostic.help.clone(),
            )
        })
        .collect()
}

fn matching(types: &str, subject: &str, arms: &str) -> String {
    format!("{types}\nfunction f(value: {subject}): i32 {{ match (value) {{ {arms} }} }}")
}

#[test]
fn a_literal_has_to_be_a_value_of_the_subject() {
    for (subject, literal, message) in [
        ("i32", "\"a\"", "this pattern must be `i32`, found `string`"),
        (
            "string",
            "1",
            "this pattern must be `string`, found `integer literal`",
        ),
        (
            "char",
            "\"ab\"",
            "this pattern must be `char`, found `string`",
        ),
        (
            "boolean",
            "1",
            "this pattern must be `boolean`, found `integer literal`",
        ),
    ] {
        let source = matching("", subject, &format!("{literal} => 1; _ => 2;"));
        let found = errors(&source);
        assert_eq!(found.len(), 1, "{source}: {found:#?}");
        assert_eq!((found[0].0, found[0].1.as_str()), ("E0308", literal));
        assert_eq!(found[0].2, message);
    }
    let found = errors(&matching("", "f64", "2 => 1; _ => 2;"));
    assert_eq!(found[0].0, "E0308");
    assert_eq!(found[0].3, ["write it as `2.0`"]);
    let found = errors(&matching("", "u8", "300 => 1; _ => 2;"));
    assert_eq!((found[0].0, found[0].1.as_str()), ("E0706", "300"));
}

#[test]
fn a_case_has_to_be_a_value_of_the_subject() {
    let source = "function f(value: i32, name: string): void { switch (value) { case 1: break; case \"a\": break; case name: break; } }";
    let found = errors(source);
    assert_eq!(found.len(), 2, "{found:#?}");
    assert_eq!((found[0].0, found[0].1.as_str()), ("E0308", "\"a\""));
    assert_eq!((found[1].0, found[1].1.as_str()), ("E0308", "name"));
}

#[test]
fn numbers_characters_and_booleans_are_matched_by_value() {
    for (subject, arms) in [
        ("f64", "1.5 => 1; -0.5 => 2; _ => 3;"),
        ("i64", "-2 => 1; 5 => 2; _ => 3;"),
        ("u64", "18446744073709551615 => 1; _ => 3;"),
        ("char", "'a' => 1; _ => 3;"),
        ("boolean", "true => 1; false => 2;"),
        (
            "string | i32 | boolean",
            "\"a\" => 1; -1 => 2; true => 3; _ => 4;",
        ),
        ("string?", "\"a\" => 1; (text) => 2; _ => 3;"),
    ] {
        let found = errors(&matching("", subject, arms));
        assert!(found.is_empty(), "{subject}: {found:#?}");
    }
}

#[test]
fn one_literal_does_not_cover_the_type_it_belongs_to() {
    for (subject, arms) in [
        ("string | i32", "\"a\" => 1; 1 => 2;"),
        ("string | boolean", "(true) => 1; \"a\" => 2;"),
    ] {
        let found = errors(&matching("", subject, arms));
        assert!(found.iter().any(|error| error.0 == "E0004"), "{found:#?}");
    }
}

const SHAPES: &str = "interface Point { x: i32, y: f64, name?: string }\n\
     interface Circle { kind: \"circle\", radius: i32 }\n\
     interface Square { kind: \"square\", side: i32 }\n\
     type Shape = Circle | Square;\n\
     type Reply = { tag: \"ok\", value: i32 } | { tag: \"failed\", code: i32, value: i32 };";

#[test]
fn an_object_pattern_reads_the_fields_of_an_interface() {
    for (subject, arms) in [
        ("Point", "({ x: 0, y }) if (y > 1.0) => 1; ({ x, y }) => x;"),
        ("Point?", "({ x }) => x; _ => 0;"),
        (
            "Shape",
            "({ kind: \"circle\", radius }) => radius; ({ kind: \"square\", side }) => side;",
        ),
        (
            "Reply",
            "({ tag: \"ok\", value }) => value; ({ tag: \"failed\", code: 404 }) => 0; ({ code }) => code;",
        ),
    ] {
        let found = errors(&matching(SHAPES, subject, arms));
        assert!(found.is_empty(), "{subject}: {found:#?}");
    }
}

#[test]
fn an_object_pattern_is_checked_where_it_is_written() {
    for (subject, arms, code, text) in [
        ("Point", "({ x, z }) => 1; _ => 2;", "E0609", "z"),
        ("Point", "({ x: \"a\" }) => 1; _ => 2;", "E0308", "\"a\""),
        ("i32", "({ x }) => 1; _ => 2;", "E0529", "({ x })"),
        (
            "Reply",
            "({ value }) => value; _ => 2;",
            "E0658",
            "({ value })",
        ),
        (
            "Shape",
            "({ radius, side }) => 1; _ => 2;",
            "E0529",
            "({ radius, side })",
        ),
    ] {
        let found = errors(&matching(SHAPES, subject, arms));
        assert_eq!(found.len(), 1, "{arms}: {found:#?}");
        assert_eq!((found[0].0, found[0].1.as_str()), (code, text), "{arms}");
    }
    let found = errors(&matching(SHAPES, "Point", "({ z }) => 1; _ => 2;"));
    assert_eq!(found[0].3, ["the fields are `x`, `y`, `name`"]);
}

fn declaring(declaration: &str) -> String {
    format!(
        "function parse(): Result<i32, string> {{ return Ok(1); }}\nfunction f(n: i32): void throws string {{ {declaration} print(value); }}"
    )
}

#[test]
fn a_match_gives_its_value_to_a_declaration() {
    for declaration in [
        "const value = match parse() { Ok(value) => value, Err(error) => { return; } };",
        "const value: string = match (n) { 1 => \"one\", _ => \"many\", };",
        "let value = match n { 1 => 1, other if (other > 4) => other, _ => { throw \"no\"; } }; value += 1;",
        "for (let i = 0; i < n; i++) { const value = match i { 1 => \"one\", _ => { continue; } }; print(value); } const value = 1;",
    ] {
        assert_eq!(errors(&declaring(declaration)), Vec::new(), "{declaration}");
    }
}

#[test]
fn a_declaration_needs_a_value_from_every_arm() {
    let refused = |declaration: &str| {
        let mut errors = errors(&declaring(declaration));
        assert_eq!(errors.len(), 1, "{declaration}: {errors:?}");
        let (code, text, message, help) = errors.remove(0);
        assert!(!help.is_empty() || code == "E0308", "{declaration}");
        (code, text, message)
    };
    assert_eq!(
        refused("const value = match n { 1 => \"a\", 2 => \"b\" };"),
        (
            "E0004",
            "const value".to_string(),
            "this `match` can leave `value` without a value: no arm takes what the others do not"
                .to_string()
        )
    );
    assert_eq!(
        refused("const value = match n { 1 => \"a\", other => { print(other); } };"),
        (
            "E3322",
            "other".to_string(),
            "this arm of the `match` gives no value to `value`".to_string()
        )
    );
    assert_eq!(
        refused("const value = match n { 1 => \"a\", _ => 5 };"),
        (
            "E0308",
            "5".to_string(),
            "type mismatch for `value`: expected `string`, found `integer literal`".to_string()
        )
    );
    assert_eq!(
        refused("const value = match n { 1 => 1, _ => 5 }; value = 3;"),
        (
            "E0384",
            "value = 3;".to_string(),
            "cannot assign to immutable variable `value`".to_string()
        )
    );
}

#[test]
fn a_missing_result_arm_is_named_as_it_is_written() {
    let errors = errors(
        "function parse(): Result<i32, string> { return Ok(1); }\nfunction f(): void { match (parse()) { Ok(value) => { print(value); } } }",
    );
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(
        errors[0].2,
        "non-exhaustive match: missing pattern(s) for `Err(error)`"
    );
}

#[test]
fn a_match_that_always_assigns_settles_a_late_binding() {
    assert_eq!(
        errors(
            "function parse(): Result<i32, string> { return Ok(1); }\nfunction f(): void { let value: i32; match (parse()) { Ok(v) => { value = v; } Err(e) => { value = 0; } } print(value); }"
        ),
        Vec::new()
    );
}
