//! Completion items, snippets, and member completion helpers.

use super::*;
use logos::Logos;
use rsts_core::doc_comments::{
    declaration_doc_anchor, doc_comment_before_decl, extract_doc_comments,
};
use rsts_core::{ast::Item, lexer::Token, parser::Parser};

pub(super) fn completion_kind(kind: SymbolKind) -> CompletionItemKind {
    match kind {
        SymbolKind::Function => CompletionItemKind::FUNCTION,
        SymbolKind::Variable => CompletionItemKind::VARIABLE,
        SymbolKind::Parameter => CompletionItemKind::VALUE,
        SymbolKind::Import => CompletionItemKind::REFERENCE,
        SymbolKind::Interface => CompletionItemKind::INTERFACE,
        SymbolKind::TypeAlias => CompletionItemKind::STRUCT,
        SymbolKind::Property => CompletionItemKind::PROPERTY,
        SymbolKind::Enum => CompletionItemKind::ENUM,
        SymbolKind::EnumMember => CompletionItemKind::ENUM_MEMBER,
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

pub(super) fn member_completion_items(
    source: &str,
    offset: usize,
    analysis: &DocumentAnalysis,
) -> Option<Vec<CompletionItem>> {
    let receiver = member_completion_receiver(source, offset)?;
    // `EnumName.` completes with the enum's members.
    if analysis
        .symbols
        .iter()
        .any(|symbol| symbol.name == receiver && symbol.kind == SymbolKind::Enum)
    {
        let members = analysis
            .symbols
            .iter()
            .filter(|symbol| {
                symbol.kind == SymbolKind::EnumMember
                    && symbol.semantic_type == Some(Type::Named(receiver.clone()))
            })
            .map(|symbol| CompletionItem {
                label: symbol.name.clone(),
                kind: Some(CompletionItemKind::ENUM_MEMBER),
                detail: Some(symbol.ty.clone()),
                ..CompletionItem::default()
            })
            .collect();
        return Some(members);
    }
    let receiver_type = analysis
        .symbols
        .iter()
        .find(|symbol| symbol.name == receiver)
        .and_then(|symbol| symbol.semantic_type.clone())
        .or_else(|| declared_receiver_type(source, offset, &receiver));
    Some(
        receiver_type
            .as_ref()
            .and_then(member_completion_items_for_type)
            .unwrap_or_default(),
    )
}

fn member_completion_items_for_type(ty: &Type) -> Option<Vec<CompletionItem>> {
    match ty {
        Type::Named(name) if name == "HttpRouter" => Some(http_router_completion_items()),
        Type::Array(_) => Some(array_completion_items()),
        Type::Str => Some(string_completion_items()),
        Type::Lit(expr) if matches!(expr.as_ref(), rsts_core::ast::Expr::StrLit(_)) => {
            Some(string_completion_items())
        }
        _ => None,
    }
}

fn declared_receiver_type(source: &str, offset: usize, receiver: &str) -> Option<Type> {
    let prefix = source.get(..offset)?;
    for line in prefix.lines().rev() {
        let trimmed = line.trim_start();
        let Some(rest) = trimmed
            .strip_prefix("const ")
            .or_else(|| trimmed.strip_prefix("let "))
        else {
            continue;
        };
        let name_end = rest
            .char_indices()
            .find(|(_, character)| !character.is_ascii_alphanumeric() && *character != '_')
            .map(|(index, _)| index)?;
        if &rest[..name_end] != receiver {
            continue;
        }
        let after_name = rest[name_end..].trim_start();
        let declared = after_name.strip_prefix(':')?.trim_start();
        let type_end = declared
            .char_indices()
            .find(|(_, character)| matches!(character, '=' | ';' | ',' | ')'))
            .map_or(declared.len(), |(index, _)| index);
        return parse_completion_type(declared[..type_end].trim());
    }
    None
}

fn parse_completion_type(source: &str) -> Option<Type> {
    let source = source.trim();
    if let Some(inner) = source.strip_suffix("[]") {
        return parse_completion_type(inner).map(|ty| Type::Array(Box::new(ty)));
    }
    if let Some(inner) = source
        .strip_prefix("Array<")
        .and_then(|value| value.strip_suffix('>'))
    {
        return parse_completion_type(inner).map(|ty| Type::Array(Box::new(ty)));
    }
    if let Some(inner) = source.strip_suffix('?') {
        return parse_completion_type(inner).map(|ty| Type::Optional(Box::new(ty)));
    }
    Some(match source {
        "i32" => Type::I32,
        "i64" => Type::I64,
        "i128" => Type::I128,
        "u32" => Type::U32,
        "u64" => Type::U64,
        "u128" => Type::U128,
        "f32" => Type::F32,
        "f64" => Type::F64,
        "f128" => Type::F128,
        "bool" => Type::Bool,
        "string" => Type::Str,
        "void" => Type::Void,
        "unknown" => Type::Unknown,
        "never" => Type::Never,
        name if !name.is_empty() => Type::Named(name.to_string()),
        _ => return None,
    })
}

pub(super) fn keyword_completion_items() -> Vec<CompletionItem> {
    [
        ("const", "immutable declaration"),
        ("let", "mutable declaration"),
        ("if", "conditional"),
        ("else", "conditional branch"),
        ("while", "loop"),
        ("for", "loop"),
        ("of", "for...of iterator keyword"),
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
        ("enum", "enumeration of named constants"),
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
        ("i128", "128-bit signed integer"),
        ("u32", "32-bit unsigned integer"),
        ("u64", "64-bit unsigned integer"),
        ("u128", "128-bit unsigned integer"),
        ("f32", "32-bit floating-point number"),
        ("f64", "64-bit floating-point number"),
        ("f128", "128-bit floating-point number"),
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
    let docs = extract_doc_comments(source);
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
            Item::EnumDecl { name, .. } => Some((name, "enum", CompletionItemKind::ENUM)),
            _ => None,
        })
        .map(|(name, detail, kind)| {
            let decl_start = source
                .match_indices(name)
                .map(|(index, _)| index)
                .find(|index| {
                    source[..*index].trim_end().ends_with("interface ")
                        || source[..*index].trim_end().ends_with("type ")
                })
                .unwrap_or(0);
            let anchor = declaration_doc_anchor(source, decl_start);
            let mut item = CompletionItem {
                label: name.clone(),
                kind: Some(kind),
                detail: Some(detail.to_string()),
                sort_text: Some(format!("0_type_{name}")),
                ..CompletionItem::default()
            };
            if let Some(doc) = doc_comment_before_decl(source, anchor, &docs) {
                item.documentation = Some(Documentation::MarkupContent(MarkupContent {
                    kind: MarkupKind::Markdown,
                    value: doc.to_markdown(),
                }));
            }
            item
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
    if let Some(doc) = &symbol.documentation {
        item.documentation = Some(Documentation::MarkupContent(MarkupContent {
            kind: MarkupKind::Markdown,
            value: doc.to_markdown(),
        }));
    }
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
