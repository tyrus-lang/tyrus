//! Formatting may change the layout of a program and nothing else.

use std::path::{Path, PathBuf};

use tyrus_fmt::config::Config;
use tyrus_fmt::try_format_source;

fn tyrus_files(dir: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            tyrus_files(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "tyr") {
            files.push(path);
        }
    }
}

/// Every Tyrus source of the repository, plus a directory given in
/// `TYRUS_FMT_CORPUS` to check the formatter against another project.
#[test]
fn every_source_of_the_repository_survives_formatting() {
    let mut files = Vec::new();
    tyrus_files(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests"),
        &mut files,
    );
    if let Ok(extra) = std::env::var("TYRUS_FMT_CORPUS") {
        tyrus_files(Path::new(&extra), &mut files);
    }
    assert!(files.len() > 200, "only {} sources were found", files.len());
    let config = Config::default();
    let mut failures = Vec::new();
    for file in files {
        let Ok(source) = std::fs::read_to_string(&file) else {
            continue;
        };
        match try_format_source(&source, &config) {
            Err(_) => failures.push(format!("{}: would change the program", file.display())),
            Ok(once) => match try_format_source(&once, &config) {
                Ok(twice) if twice == once => {}
                Ok(_) => failures.push(format!("{}: formats differently twice", file.display())),
                Err(_) => failures.push(format!("{}: refused the second time", file.display())),
            },
        }
    }
    assert!(
        failures.is_empty(),
        "{} sources:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// Forms that hold one operand, written as `_`.
const FORMS: &[&str] = &[
    "!_",
    "-_",
    "~_",
    "typeof _",
    "await _",
    "_?",
    "_!",
    "_.m",
    "_?.m",
    "_.m(a)",
    "_?.m(a)",
    "_[0]",
    "_(a)",
    "_ as i32",
    "_ as Foo",
    "_ as i32[]",
    "_ as const",
    "_ |> f",
    "a |> _",
    "_ ? a : b",
    "a ? _ : b",
    "a ? b : _",
    "_ in a",
    "a in _",
    "_ not in a",
    "_ is Foo",
    "_ not is Foo",
    "_..9",
    "0.._",
    "0..=_",
    "_ ?? a",
    "a ?? _",
    "_ || a",
    "a || _",
    "_ && a",
    "a && _",
    "_ | a",
    "a | _",
    "_ ^ a",
    "a ^ _",
    "_ & a",
    "a & _",
    "_ !== a",
    "a !== _",
    "_ === a",
    "a === _",
    "_ < a",
    "a < _",
    "a < _ < b",
    "a < b < _",
    "_ > a < b",
    "_ << a",
    "a << _",
    "_ >> a",
    "_ >>> a",
    "_ + a",
    "a + _",
    "_ - a",
    "a - _",
    "_ * a",
    "a * _",
    "_ / a",
    "_ % a",
    "a % _",
    "_ ** a",
    "a ** _",
    "f(_)",
    "[_, a]",
    "{ k: _ }",
    "{ ...a, k: _ }",
    "++_",
    "_++",
    "_--",
    "--_",
];

const LEAVES: &[&str] = &[
    "a",
    "5",
    "5u8",
    "1.5",
    "\"s\"",
    "`t ${a + b} \\n \\\" \\${x}`",
    "[a]",
    "{ k: a }",
    "f()",
    "a.b",
    "-a",
    "--a",
    "a!",
    "f()?",
    "await a",
    "a as Foo",
    "a is Foo",
    "(x: i32): i32 => x",
    "() => a",
    "a ? b : c",
    "a |> f",
    "&a",
    "Infinity",
    "<b>a</b>",
];

fn program_of(expressions: &[String]) -> String {
    let mut source = "const main = (): void => {\n".to_string();
    for (index, expression) in expressions.iter().enumerate() {
        source.push_str(&format!("    const v{index} = {expression};\n"));
    }
    source.push_str("};\n");
    source
}

fn parses(source: &str) -> bool {
    tyrus_core::parser::Parser::from_source(source)
        .is_ok_and(|mut parser| parser.parse_program().is_ok())
}

fn is_stable(source: &str, config: &Config) -> bool {
    try_format_source(source, config)
        .is_ok_and(|once| try_format_source(&once, config).is_ok_and(|twice| twice == once))
}

/// Every parse runs on a thread of its own, so many expressions are checked in
/// one program, which is halved until the ones that fail are alone.
fn collect_unstable(expressions: &[String], config: &Config, unstable: &mut Vec<String>) {
    let source = program_of(expressions);
    let parses = parses(&source);
    if parses && is_stable(&source, config) {
        return;
    }
    if let [expression] = expressions {
        if parses {
            unstable.push(expression.clone());
        }
        return;
    }
    let (left, right) = expressions.split_at(expressions.len() / 2);
    collect_unstable(left, config, unstable);
    collect_unstable(right, config, unstable);
}

fn assert_stable(expressions: &[String]) {
    let config = Config::default();
    let mut unstable = Vec::new();
    for batch in expressions.chunks(256) {
        collect_unstable(batch, &config, &mut unstable);
    }
    assert!(
        unstable.is_empty(),
        "{} of {} expressions:\n{}",
        unstable.len(),
        expressions.len(),
        unstable[..unstable.len().min(60)].join("\n")
    );
}

/// All of the combinations take half a minute in a debug build, so the suite
/// checks every seventh and `TYRUS_FMT_EXHAUSTIVE=1` checks the rest.
fn stride(usual: usize) -> usize {
    match std::env::var_os("TYRUS_FMT_EXHAUSTIVE") {
        Some(_) => 1,
        None => usual,
    }
}

#[test]
fn every_operand_keeps_the_parentheses_it_depends_on() {
    let mut expressions = Vec::new();
    for outer in FORMS {
        for inner in FORMS {
            for leaf in LEAVES {
                let operand = inner.replacen('_', &format!("({leaf})"), 1);
                let expression = outer.replacen('_', &format!("({operand})"), 1);
                expressions.push(expression);
            }
        }
    }
    let sampled = expressions
        .into_iter()
        .step_by(stride(7))
        .collect::<Vec<_>>();
    assert_stable(&sampled);
}

/// A regular expression literal is only read as one after some tokens.
#[test]
fn a_regular_expression_keeps_its_place() {
    let expressions = [
        "!(/x/g).test(a)",
        "!(/x/g.test(a))",
        "a && (/x/g).test(a)",
        "(/x/g).test(a) ? (/x/g) : (/y/)",
        "typeof (/x/g)",
        "a === (/x/g)",
        "a |> (/x/g).test",
        "a! / b / c",
        "(a?) / b / c",
        "[...(/x/g).matches(a)]",
    ]
    .map(str::to_string);
    for expression in &expressions {
        let source = program_of(std::slice::from_ref(expression));
        assert!(parses(&source), "{expression}");
    }
    assert_stable(&expressions);
}

/// One combination of three forms in 53. The number of forms is not a multiple
/// of 53, so every pair of neighbours still comes up.
#[test]
fn three_levels_of_operators_keep_their_parentheses() {
    let count = FORMS.len();
    let mut expressions = Vec::new();
    for combination in (0..count.pow(3)).step_by(stride(53)) {
        let third = FORMS[combination % count].replacen('_', "a", 1);
        let second = FORMS[combination / count % count].replacen('_', &format!("({third})"), 1);
        let first = FORMS[combination / count.pow(2)].replacen('_', &format!("({second})"), 1);
        expressions.push(first);
    }
    assert_stable(&expressions);
}

fn formatted(source: &str) -> String {
    let config = Config::default();
    let once = try_format_source(source, &config).expect("the program is the same");
    let twice = try_format_source(&once, &config).expect("the program is the same");
    assert_eq!(once, twice, "formatting a formatted file changes nothing");
    once
}

#[test]
fn a_ternary_inside_a_concatenation_keeps_its_parentheses() {
    let source = r#"const App = (): JsxElement => {
    return <main class={(theme === "dark" ? "app dark" : "app light") + (wallpaper === "" ? "" : " wall") + " end"}></main>;
};
"#;
    let output = formatted(source);
    assert!(
        output.contains(r#"{(theme === "dark" ? "app dark" : "app light") +"#),
        "{output}"
    );
    assert!(
        output.contains(r#"(wallpaper === "" ? "" : " wall") +"#),
        "{output}"
    );
}

#[test]
fn the_escapes_of_a_template_literal_stay_as_written() {
    let source = "const main = (): void => {\n    const text = `say \\\"hi\\\"\\n\\t\\${name} ${name} \\` \\u{41}`;\n};\n";
    assert_eq!(formatted(source), source);
}

#[test]
fn the_lines_of_a_template_literal_are_not_layout() {
    let source =
        "const text = `first\n\n\n  // not a comment  \nlast`; // a comment\n\nconst after = 1;\n";
    let output = formatted(source);
    assert!(
        output.contains("`first\n\n\n  // not a comment  \nlast`;"),
        "{output}"
    );
    assert!(output.contains("// a comment"), "{output}");
}

#[test]
fn an_import_that_may_be_a_type_is_kept() {
    let source = r#"import { http, HttpServer, unused } from "tyrus:http";

const server = http();
"#;
    let output = formatted(source);
    assert!(
        output.starts_with("import { HttpServer, http } from \"tyrus:http\";\n"),
        "{output}"
    );
}

#[test]
fn an_import_used_only_inside_an_interpolation_is_kept() {
    let source = "import { name } from \"./name\";\n\nconst text = `hello ${name}`;\n";
    assert_eq!(formatted(source), source);
}

#[test]
fn a_model_keeps_its_decorators_and_gains_no_fields() {
    let source = r#"@model("cards", { snakeCase: true })
export interface Card {
    @id({ strategy: "uuid" })
    id: Uuid;

    @minLength(1)
    @unique
    @column("card_title")
    title: string;

    @foreignKey("columns", "id")
    columnId: i64;

    @default("open")
    status: string;

    @belongsTo("columnId")
    column: Column?;
}
"#;
    assert_eq!(formatted(source), source);
}

#[test]
fn a_comment_is_never_lost() {
    let source = r"const main = (): void => {
    const total = add( // the first
        1, // one
        2, /* two */ // and more
    );
};
";
    let output = formatted(source);
    for comment in ["// the first", "// one", "/* two */", "// and more"] {
        assert!(output.contains(comment), "{comment} is missing:\n{output}");
    }
}

#[test]
fn a_text_next_to_an_element_gains_no_space() {
    let source = r#"const App = (): JsxElement => <p class="a class long enough to break the attributes" title="another attribute that is long">a<b>c</b> d &lt; e</p>;
"#;
    let output = formatted(source);
    assert!(output.contains(">a<b>c</b>\n"), "{output}");
    assert!(output.contains("d &lt; e</p>"), "{output}");
}

#[test]
fn a_type_keeps_the_parentheses_it_depends_on() {
    for annotation in [
        "(() => string)[]",
        "(() => string)?",
        "(string | i32)[]",
        "i32?[]",
        "(() => string) | string",
        "(readonly string[]) | i32",
    ] {
        let source = format!("type Value = {annotation};\n");
        assert_eq!(formatted(&source), source);
    }
    let source = "const make = (): (() => string) => {\n    return (): string => {\n        return \"a\";\n    };\n};\n";
    assert_eq!(formatted(source), source);
}

#[test]
fn a_long_chain_gains_no_parentheses_and_still_reads_back() {
    let operands = (0..40)
        .map(|index| format!("\"{index}\""))
        .collect::<Vec<_>>();
    let numbers = (0..200).map(|index| index.to_string()).collect::<Vec<_>>();
    for chain in [
        operands.join(" + "),
        numbers.join(" + "),
        numbers.join(" - "),
        vec!["ready"; 60].join(" && "),
        vec!["ready"; 60].join(" || "),
        vec!["name"; 60].join(" ?? "),
        format!("name{}", ".trim()".repeat(80)),
        format!("name{}", ".replace(\"a\", \"b\")".repeat(40)),
    ] {
        let output = formatted(&format!(
            "const main = (): void => {{\n    print({chain});\n}};\n"
        ));
        assert!(!output.contains("(("), "{output}");
        assert_eq!(formatted(&output), output);
    }
}

#[test]
fn a_long_chain_of_else_if_reads_back() {
    let branches = (0..80)
        .map(|index| format!("if (code === {index}) {{ print({index}); }}"))
        .collect::<Vec<_>>()
        .join(" else ");
    let output = formatted(&format!("const main = (): void => {{ {branches} }};\n"));
    assert_eq!(output.matches("} else if (").count(), 79, "{output}");
    assert_eq!(formatted(&output), output);
}

#[test]
fn a_space_between_children_stays_on_their_line() {
    let output = formatted(
        "const short = (a: string, b: string) => <p>{a} {b}</p>;\n\
         const long = (a: string, b: string) => <p class=\"a-class-that-fills-the-line and-another-one\">{a} {b} <b>x</b> <i>y</i></p>;\n",
    );
    assert!(output.contains("<p>{a} {b}</p>"), "{output}");
    assert!(output.contains("{a} {b} <b>x</b> <i>y</i>\n"), "{output}");
    assert_eq!(formatted(&output), output);
}

#[test]
fn a_match_stays_the_value_of_its_declaration() {
    let output = formatted(
        "export const size: i32 = match 3 > 2 { true => 5, false => 6 };\n\
         function f(n: i32): void { let name = match (n) { 1 => \"one\", other if (other > 2) => `${other}`, _ => { return; } }; name = \"x\"; print(name); }\n",
    );
    assert!(
        output.contains(
            "export const size: i32 = match 3 > 2 {\n    true => 5,\n    false => 6,\n};"
        ),
        "{output}"
    );
    assert!(
        output.contains("    let name = match (n) {\n        1 => \"one\",\n"),
        "{output}"
    );
    assert!(!output.contains("$match"), "{output}");
    assert_eq!(formatted(&output), output);
}
