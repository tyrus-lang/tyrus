//! Completion items, snippets, and member completion helpers.

use super::*;
use logos::Logos;
use rsts_core::{ast::Item, lexer::Token, parser::Parser};

pub(super) fn completion_kind(kind: SymbolKind) -> CompletionItemKind {
    match kind {
        SymbolKind::Function => CompletionItemKind::FUNCTION,
        SymbolKind::Variable => CompletionItemKind::VARIABLE,
        SymbolKind::Parameter => CompletionItemKind::VALUE,
        SymbolKind::Import => CompletionItemKind::REFERENCE,
    }
}

pub(super) fn member_completion_receiver(source: &str, offset: usize) -> Option<String> {
    let prefix = source.get(..offset)?.trim_end();
    let receiver = prefix
        .strip_suffix("?.")
        .or_else(|| prefix.strip_suffix('.'))?
        .trim_end();
    let start = receiver
        .char_indices()
        .rev()
        .find(|(_, character)| !character.is_ascii_alphanumeric() && *character != '_')
        .map_or(0, |(index, character)| index + character.len_utf8());
    let receiver = &receiver[start..];
    (!receiver.is_empty()).then(|| receiver.to_string())
}

pub(super) fn keyword_completion_items() -> Vec<CompletionItem> {
    [
        ("const", "immutable declaration"),
        ("let", "mutable declaration"),
        ("if", "conditional"),
        ("else", "conditional branch"),
        ("while", "loop"),
        ("for", "loop"),
        ("do", "post-condition loop"),
        ("break", "exit the current loop"),
        ("continue", "continue the current loop"),
        ("switch", "switch statement"),
        ("case", "switch case"),
        ("default", "switch default case"),
        ("match", "pattern match statement"),
        ("when", "match arm"),
        ("return", "return from function"),
        ("interface", "structural object type"),
        ("type", "type alias"),
        ("readonly", "readonly object field"),
        ("extends", "generic constraint"),
        ("import", "import named exports"),
        ("export", "export declaration"),
        ("from", "import source"),
        ("as", "import alias"),
        ("null", "null literal"),
        ("true", "boolean literal"),
        ("false", "boolean literal"),
        ("console.log", "write to stdout"),
    ]
    .into_iter()
    .map(|(label, detail)| CompletionItem {
        label: label.to_string(),
        kind: Some(CompletionItemKind::KEYWORD),
        detail: Some(detail.to_string()),
        ..CompletionItem::default()
    })
    .collect()
}

pub(super) fn type_completion_items(source: &str) -> Vec<CompletionItem> {
    let mut items = [
        ("i32", "32-bit signed integer"),
        ("i64", "64-bit signed integer"),
        ("f32", "32-bit floating-point number"),
        ("f64", "64-bit floating-point number"),
        ("bool", "boolean"),
        ("string", "UTF-8 string"),
        ("void", "no return value"),
        ("unknown", "top type"),
        ("never", "bottom type"),
        ("Array", "generic array type"),
        ("HttpRouter", "native HTTP router type"),
        ("HttpRequest", "native HTTP request type"),
        ("HttpResponse", "native HTTP response type"),
        ("CorsOptions", "native CORS options type"),
    ]
    .into_iter()
    .map(|(label, detail)| CompletionItem {
        label: label.to_string(),
        kind: Some(CompletionItemKind::TYPE_PARAMETER),
        detail: Some(detail.to_string()),
        sort_text: Some(format!("0_type_{label}")),
        ..CompletionItem::default()
    })
    .collect::<Vec<_>>();

    items.extend(declared_type_completion_items(source));
    items
}

fn declared_type_completion_items(source: &str) -> Vec<CompletionItem> {
    let tokens = match Token::lexer(source).collect::<std::result::Result<Vec<_>, _>>() {
        Ok(tokens) => tokens,
        Err(_) => return Vec::new(),
    };
    let program = match Parser::new(tokens).parse_program() {
        Ok(program) => program,
        Err(_) => return Vec::new(),
    };
    program
        .items
        .iter()
        .filter_map(|item| match item {
            Item::InterfaceDecl { name, .. } => {
                Some((name, "interface", CompletionItemKind::INTERFACE))
            }
            Item::TypeAlias { name, .. } => Some((name, "type alias", CompletionItemKind::STRUCT)),
            _ => None,
        })
        .map(|(name, detail, kind)| CompletionItem {
            label: name.clone(),
            kind: Some(kind),
            detail: Some(detail.to_string()),
            sort_text: Some(format!("0_type_{name}")),
            ..CompletionItem::default()
        })
        .collect()
}

pub(super) fn http_router_completion_items() -> Vec<CompletionItem> {
    [
        (
            "get",
            "(path: string, handler: HttpHandler) => void",
            &["path", "handler"][..],
        ),
        (
            "post",
            "(path: string, handler: HttpHandler) => void",
            &["path", "handler"][..],
        ),
        (
            "put",
            "(path: string, handler: HttpHandler) => void",
            &["path", "handler"][..],
        ),
        (
            "patch",
            "(path: string, handler: HttpHandler) => void",
            &["path", "handler"][..],
        ),
        (
            "delete",
            "(path: string, handler: HttpHandler) => void",
            &["path", "handler"][..],
        ),
        (
            "head",
            "(path: string, handler: HttpHandler) => void",
            &["path", "handler"][..],
        ),
        (
            "options",
            "(path: string, handler: HttpHandler) => void",
            &["path", "handler"][..],
        ),
        (
            "connect",
            "(path: string, handler: HttpHandler) => void",
            &["path", "handler"][..],
        ),
        (
            "trace",
            "(path: string, handler: HttpHandler) => void",
            &["path", "handler"][..],
        ),
        (
            "all",
            "(path: string, handler: HttpHandler) => void",
            &["path", "handler"][..],
        ),
        ("cors", "(options: CorsOptions) => void", &["options"][..]),
        (
            "fallback",
            "(handler: HttpHandler) => void",
            &["handler"][..],
        ),
        ("listen", "(port: i32) => void", &["port"][..]),
    ]
    .into_iter()
    .map(|(name, detail, parameters)| {
        let mut item = CompletionItem {
            label: name.to_string(),
            kind: Some(CompletionItemKind::METHOD),
            detail: Some(detail.to_string()),
            ..CompletionItem::default()
        };
        let parameters = parameters
            .iter()
            .map(|parameter| (*parameter).to_string())
            .collect::<Vec<_>>();
        apply_function_snippet(&mut item, name, &parameters);
        item
    })
    .collect()
}

pub(super) fn array_completion_items() -> Vec<CompletionItem> {
    let mut items = [
        ("push", "(...items: T[]) => i64", &["item"][..]),
        ("unshift", "(...items: T[]) => i64", &["item"][..]),
        ("reverse", "() => T[]", &[][..]),
        ("includes", "(value: T) => bool", &["value"][..]),
        ("indexOf", "(value: T) => i64", &["value"][..]),
        ("lastIndexOf", "(value: T) => i64", &["value"][..]),
        (
            "slice",
            "(start?: i64, end?: i64) => T[]",
            &["start", "end"][..],
        ),
        ("concat", "(other: T[]) => T[]", &["other"][..]),
        (
            "fill",
            "(value: T, start?: i64, end?: i64) => T[]",
            &["value", "start", "end"][..],
        ),
        (
            "copyWithin",
            "(target: i64, start: i64, end?: i64) => T[]",
            &["target", "start", "end"][..],
        ),
        ("toReversed", "() => T[]", &[][..]),
        (
            "with",
            "(index: i64, value: T) => T[]",
            &["index", "value"][..],
        ),
        ("join", "(separator?: string) => string", &["separator"][..]),
        (
            "map",
            "<U>(callback: (value: T, index: i64, array: T[]) => U) => U[]",
            &["callback"][..],
        ),
        (
            "filter",
            "(callback: (value: T, index: i64, array: T[]) => bool) => T[]",
            &["callback"][..],
        ),
        ("some", "(callback: (value: T, index: i64, array: T[]) => bool) => bool", &["callback"][..]),
        ("every", "(callback: (value: T, index: i64, array: T[]) => bool) => bool", &["callback"][..]),
        ("find", "(callback: (value: T, index: i64, array: T[]) => bool) => T?", &["callback"][..]),
        ("findLast", "(callback: (value: T, index: i64, array: T[]) => bool) => T?", &["callback"][..]),
        ("findIndex", "(callback: (value: T, index: i64, array: T[]) => bool) => i64", &["callback"][..]),
        ("findLastIndex", "(callback: (value: T, index: i64, array: T[]) => bool) => i64", &["callback"][..]),
        ("forEach", "(callback: (value: T, index: i64, array: T[]) => void) => void", &["callback"][..]),
        ("reduce", "<U>(callback: (accumulator: U, value: T, index: i64, array: T[]) => U, initialValue?: U) => U", &["callback", "initialValue"][..]),
        ("reduceRight", "<U>(callback: (accumulator: U, value: T, index: i64, array: T[]) => U, initialValue?: U) => U", &["callback", "initialValue"][..]),
        ("sort", "(compareFn?: (left: T, right: T) => i32) => T[]", &["compareFn"][..]),
        ("toSorted", "(compareFn?: (left: T, right: T) => i32) => T[]", &["compareFn"][..]),
        ("flat", "(depth?: i64) => FlatArray<T>[]", &["depth"][..]),
        ("flatMap", "<U>(callback: (value: T, index: i64, array: T[]) => U[]) => U[]", &["callback"][..]),
    ]
    .into_iter()
    .map(|(name, detail, parameters)| {
        let mut item = CompletionItem {
            label: name.to_string(),
            kind: Some(CompletionItemKind::METHOD),
            detail: Some(detail.to_string()),
            ..CompletionItem::default()
        };
        apply_function_snippet(
            &mut item,
            name,
            &parameters
                .iter()
                .map(|value| (*value).to_string())
                .collect::<Vec<_>>(),
        );
        item
    })
    .collect::<Vec<_>>();
    items.extend(
        ["length", "capacity"]
            .into_iter()
            .map(|name| CompletionItem {
                label: name.to_string(),
                kind: Some(CompletionItemKind::FIELD),
                detail: Some("i64".to_string()),
                ..CompletionItem::default()
            }),
    );
    items
}

pub(super) fn string_completion_items() -> Vec<CompletionItem> {
    let mut items = [
        ("charAt", "(index: i64) => string", &["index"][..]),
        ("charCodeAt", "(index: i64) => i32", &["index"][..]),
        ("includes", "(search: string) => bool", &["search"][..]),
        ("startsWith", "(search: string) => bool", &["search"][..]),
        ("endsWith", "(search: string) => bool", &["search"][..]),
        (
            "indexOf",
            "(search: string, fromIndex?: i64) => i64",
            &["search", "fromIndex"][..],
        ),
        (
            "lastIndexOf",
            "(search: string, fromIndex?: i64) => i64",
            &["search", "fromIndex"][..],
        ),
        (
            "slice",
            "(start?: i64, end?: i64) => string",
            &["start", "end"][..],
        ),
        (
            "substring",
            "(start: i64, end?: i64) => string",
            &["start", "end"][..],
        ),
        ("trim", "() => string", &[][..]),
        ("trimStart", "() => string", &[][..]),
        ("trimEnd", "() => string", &[][..]),
        ("toLowerCase", "() => string", &[][..]),
        ("toUpperCase", "() => string", &[][..]),
        (
            "replace",
            "(search: string, replacement: string) => string",
            &["search", "replacement"][..],
        ),
        ("repeat", "(count: i64) => string", &["count"][..]),
        (
            "padStart",
            "(targetLength: i64, padString?: string) => string",
            &["targetLength", "padString"][..],
        ),
        (
            "padEnd",
            "(targetLength: i64, padString?: string) => string",
            &["targetLength", "padString"][..],
        ),
        ("concat", "(...values: string[]) => string", &["value"][..]),
    ]
    .into_iter()
    .map(|(name, detail, parameters)| {
        let mut item = CompletionItem {
            label: name.to_string(),
            kind: Some(CompletionItemKind::METHOD),
            detail: Some(detail.to_string()),
            ..CompletionItem::default()
        };
        apply_function_snippet(
            &mut item,
            name,
            &parameters
                .iter()
                .map(|value| (*value).to_string())
                .collect::<Vec<_>>(),
        );
        item
    })
    .collect::<Vec<_>>();
    items.push(CompletionItem {
        label: "length".to_string(),
        kind: Some(CompletionItemKind::FIELD),
        detail: Some("i64".to_string()),
        ..CompletionItem::default()
    });
    items
}

pub(super) fn symbol_completion_item(symbol: &Symbol) -> CompletionItem {
    let mut item = CompletionItem {
        label: symbol.name.clone(),
        kind: Some(completion_kind(symbol.kind)),
        detail: Some(symbol.ty.clone()),
        ..CompletionItem::default()
    };
    let parameters = symbol
        .parameters
        .iter()
        .map(|parameter| {
            parameter
                .pattern
                .binding_names()
                .first()
                .copied()
                .unwrap_or("param")
                .to_string()
        })
        .collect::<Vec<_>>();
    apply_function_snippet(&mut item, &symbol.name, &parameters);
    item
}

pub(super) fn apply_function_snippet(item: &mut CompletionItem, name: &str, parameters: &[String]) {
    if !matches!(
        item.kind,
        Some(CompletionItemKind::FUNCTION | CompletionItemKind::METHOD)
    ) {
        return;
    }
    let arguments = parameters
        .iter()
        .enumerate()
        .map(|(index, parameter)| format!("${{{}:{parameter}}}", index + 1))
        .collect::<Vec<_>>()
        .join(", ");
    item.insert_text = Some(format!("{name}({arguments})"));
    item.insert_text_format = Some(InsertTextFormat::SNIPPET);
}
