//! Completion items, snippets, and member completion helpers.

use super::*;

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
    let receiver = prefix.strip_suffix('.')?.trim_end();
    let start = receiver
        .char_indices()
        .rev()
        .find(|(_, character)| !character.is_ascii_alphanumeric() && *character != '_')
        .map_or(0, |(index, character)| index + character.len_utf8());
    let receiver = &receiver[start..];
    (!receiver.is_empty()).then(|| receiver.to_string())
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
