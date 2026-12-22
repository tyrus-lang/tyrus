use super::signatures::callable;
use super::*;
use tyrus_core::module_types::ImportedSymbols;

#[test]
fn every_math_constant_is_visible_to_the_editor() {
    let indexed: Vec<String> = native_exports()
        .iter()
        .map(|export| export.name.clone())
        .collect();
    for constant in tyrus_core::module_loader::math_constant_names() {
        assert_eq!(
            native_import_type("tyrus:math", constant),
            Some(Type::F64),
            "`{constant}` has no type for the editor"
        );
        assert!(
            native_import_detail("tyrus:math", constant).is_some(),
            "`{constant}` has no hover detail"
        );
        assert!(
            native_import_example("tyrus:math", constant, "value").is_some(),
            "`{constant}` has no usage example"
        );
        assert!(
            indexed.iter().any(|name| name == constant),
            "`{constant}` is missing from the completion index"
        );
    }
}

#[test]
fn process_exec_exposes_its_result_contract_to_the_editor() {
    assert_eq!(
        native_import_type("tyrus:process", "exec"),
        Some(Type::Function {
            params: vec![
                Type::Str,
                Type::Optional(Box::new(Type::Array(Box::new(Type::Str)))),
            ],
            ret: Box::new(Type::Result {
                success: Box::new(Type::Named("ChildProcess".to_string())),
                error: Box::new(Type::Named("ProcessError".to_string())),
            }),
        })
    );
    assert_eq!(
        native_import_detail("tyrus:process", "exec").as_deref(),
        Some("(command: string, args?: string[]) => Result<ChildProcess, ProcessError>")
    );
}

/// A signature as the compiler reads it.
fn parsed_signature(signature: &str) -> Type {
    let (generics, signature) = match signature.split_once("(") {
        Some((generics, _)) => (generics, &signature[generics.len()..]),
        None => ("", signature),
    };
    let source = format!("type Signature{generics} = {signature};");
    let analysis = analyze(&source);
    analysis
        .symbols
        .iter()
        .find(|symbol| symbol.name == "Signature")
        .and_then(|symbol| symbol.semantic_type.clone())
        .unwrap_or_else(|| panic!("`{signature}` is not a type"))
}

#[test]
fn every_native_export_is_offered_with_the_type_the_compiler_checks() {
    let mut wrong = Vec::new();
    for export in native_exports() {
        let (module, name) = (export.uri.as_str(), export.name.as_str());
        let ty = native_import_type(module, name).unwrap();
        let count = match callable(&ty) {
            Some((_, params, _)) => params.len(),
            None => 0,
        };
        if let Some(names) = parameters::written_parameter_names(module, name)
            && names.len() != count
        {
            wrong.push(format!("{module} {name}: names {names:?} for {ty}"));
        }
        if let Some(signature) = written::named_callback_signature(module, name) {
            let shown = parsed_signature(signature).to_string();
            let real = ty.to_string();
            let real = real.split_once('(').map_or("", |(_, rest)| rest);
            if shown.strip_prefix('(') != Some(real) {
                wrong.push(format!("{module} {name}: shows {shown}, is {ty}"));
            }
        }
        if export.ty.contains("__") || export.ty.contains("<inferred>") {
            wrong.push(format!("{module} {name}: shows {}", export.ty));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn every_public_native_export_has_written_parameter_names() {
    let missing = native_exports()
        .iter()
        .filter(|export| {
            let (module, name) = (export.uri.as_str(), export.name.as_str());
            native_import_type(module, name)
                .as_ref()
                .and_then(callable)
                .is_some_and(|(_, params, _)| !params.is_empty())
                && written::named_callback_signature(module, name).is_none()
                && written::special_signature(module, name).is_none()
                && parameters::written_parameter_names(module, name).is_none()
        })
        .map(|export| format!("{} {}", export.uri, export.name))
        .collect::<Vec<_>>();
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}

#[test]
fn a_function_without_written_names_is_labelled_by_its_types() {
    let ty = parsed_signature("(string, i32[], (string) => void, i32, i32) => void");
    assert_eq!(
        signatures::labels_from_types(&ty),
        ["text", "values", "callback", "value4", "value5"]
    );
}

/// The values the examples mention without declaring them.
const EXAMPLE_VALUES: &[(&str, &str)] = &[
    ("a", "string"),
    ("app", "HttpRouter"),
    ("b", "string"),
    ("bytes", "u8[]"),
    ("source", "ReadableStream<u8[]>"),
    ("key", "u8[]"),
    ("newPost", "Post"),
    ("operation", "Promise<i32>"),
    ("output", "WritableStream<u8[]>"),
    ("packed", "u8[]"),
    ("payload", "Claims"),
    ("socket", "WebSocket"),
    ("timerId", "i32"),
];

const EXAMPLE_TYPES: &[(&str, &str)] = &[
    ("Claims", "interface Claims { sub: string; }"),
    (
        "MathModule",
        "interface MathModule { add: (a: i32, b: i32) => i32; }",
    ),
    ("Post", "interface Post { title: string; }"),
];

const EXAMPLE_SIGNALS: &[(&str, &str)] = &[
    ("count", "const [count, setCount] = signal<i32>(0);"),
    ("setCount", "const [count, setCount] = signal<i32>(0);"),
    ("setFlag", "const [flag, setFlag] = signal<boolean>(false);"),
    ("items", "const [items, setItems] = signal<string[]>([]);"),
];

fn mentions(text: &str, word: &str) -> bool {
    text.split(|character: char| !character.is_alphanumeric() && character != '_')
        .any(|piece| piece == word)
}

/// An example inside a file that declares what the example takes for granted.
fn example_file(module: &str, example: &str) -> (String, ImportedSymbols) {
    let plain = without_strings(example);
    let markup = example.starts_with('<') || example.contains("<App");
    let declaration = example.starts_with("type ") || example.starts_with("async function");
    let declares = |name: &str| {
        example.contains(&format!("const {name}")) || example.contains(&format!("({name}:"))
    };
    let values = EXAMPLE_VALUES
        .iter()
        .filter(|(name, _)| !declaration && mentions(&plain, name) && !declares(name))
        .filter(|(name, _)| !example.contains(&format!("{name}: ")))
        .collect::<Vec<_>>();
    let parameters = values
        .iter()
        .map(|(name, ty)| format!("{name}: {ty}"))
        .collect::<Vec<_>>()
        .join(", ");
    let types = EXAMPLE_TYPES
        .iter()
        .filter(|(name, _)| mentions(example, name) || mentions(&parameters, name))
        .map(|(_, declaration)| *declaration)
        .collect::<Vec<_>>()
        .join("\n");
    let signals = EXAMPLE_SIGNALS
        .iter()
        .filter(|(name, declaration)| {
            mentions(example, name) && !example.contains("let [") && !declaration.is_empty()
        })
        .map(|(_, declaration)| *declaration)
        .collect::<Vec<_>>()
        .join("\n");
    let body = if declaration {
        format!("export {example}")
    } else if markup && example.starts_with('<') {
        let components = ["activeComponent", "Home"]
            .into_iter()
            .filter(|name| mentions(example, name))
            .map(|name| format!("const {name} = (): VNode => <span>One</span>;"))
            .collect::<Vec<_>>()
            .join("\n");
        format!(
            "{components}\nexport function Example(): VNode {{\n{signals}\nreturn ({example});\n}}"
        )
    } else if example.contains(")?;") {
        let error = match module {
            "tyrus:archive" => "ArchiveError",
            "tyrus:compress" => "CompressError",
            "tyrus:crypto" => "CryptoError",
            "tyrus:fs" => "FsError",
            "tyrus:http" => "HttpError",
            _ => "OsError",
        };
        format!(
            "export async function example({parameters}): Promise<Result<i32, {error}>> {{\n{example}\nreturn Ok(0);\n}}"
        )
    } else {
        let app = if markup {
            "const App = (): VNode => <span>One</span>;\n"
        } else {
            ""
        };
        format!(
            "{app}export async function example({parameters}): Promise<void> {{\n{signals}\n{example}\n}}"
        )
    };
    let mut imports = std::collections::BTreeMap::<&str, Vec<&str>>::new();
    let mut symbols = ImportedSymbols::default();
    let program = format!("{types}\n{body}");
    let words = without_strings(&program);
    for export in native_exports() {
        let source = export.uri.as_str();
        let only_here = || {
            native_exports()
                .iter()
                .filter(|other| other.name == export.name)
                .count()
                == 1
        };
        // A program imports the types a call hands it, even unnamed.
        let brings_type = source == module && export.kind != SymbolKind::Function;
        if (mentions(&words, &export.name) || brings_type)
            && (source == module || only_here())
            && !program.contains(&format!(".{}(", export.name))
            && !values.iter().any(|(name, _)| *name == export.name)
        {
            imports.entry(source).or_default().push(&export.name);
            symbols.import_native(source, &export.name, &export.name);
        }
    }
    let imports = imports
        .into_iter()
        .map(|(source, names)| format!("import {{ {} }} from \"{source}\";\n", names.join(", ")))
        .collect::<String>();
    (format!("{imports}{program}\n"), symbols)
}

/// A program with the text of its strings blanked out.
fn without_strings(program: &str) -> String {
    let mut inside = false;
    program
        .chars()
        .filter(|character| {
            if *character == '"' {
                inside = !inside;
            }
            !inside
        })
        .collect()
}

#[test]
fn every_native_example_passes_the_checker() {
    let mut refused = Vec::new();
    for export in native_exports() {
        let module = export.uri.as_str();
        let Some(example) = native_import_example(module, &export.name, &export.name) else {
            continue;
        };
        let (source, mut symbols) = example_file(module, &example);
        let path = std::path::Path::new("/example.tyr");
        let program = analyze(&source)
            .program
            .unwrap_or_else(|| panic!("{source} does not parse"));
        symbols.finish(
            &program,
            path,
            &tyrus_core::module_types::ModuleRegistry::default(),
            &tyrus_core::module_types::path_symbols(path),
        );
        let context = tyrus_core::analysis::AnalyzeContext {
            web_target: module == "tyrus:web",
            ..symbols.context()
        };
        let errors = tyrus_core::analysis::analyze_with_context(&source, context)
            .diagnostics
            .into_iter()
            .filter(|diagnostic| diagnostic.severity == DiagnosticSeverity::Error)
            .map(|diagnostic| format!("{}: {}", diagnostic.code, diagnostic.message))
            .collect::<Vec<_>>();
        if !errors.is_empty() {
            refused.push(format!("{source}{}\n", errors.join("\n")));
        }
    }
    assert!(refused.is_empty(), "{}", refused.join("\n"));
}
