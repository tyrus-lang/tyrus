use rsts_core::analysis::{
    analyze, analyze_with_imports, resolve_import_path, AnalysisDiagnostic, DiagnosticSeverity,
    DocumentAnalysis, Symbol, SymbolKind,
};
use rsts_core::ast::Type;
use std::collections::HashMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use tokio::sync::RwLock;
use tower_lsp::jsonrpc::Result;
use tower_lsp::lsp_types::*;
use tower_lsp::{Client, LanguageServer, LspService, Server};

#[derive(Debug, Clone)]
struct IndexedExport {
    name: String,
    ty: String,
    parameters: Vec<String>,
    kind: SymbolKind,
    uri: Url,
}

struct Backend {
    client: Client,
    documents: Arc<RwLock<HashMap<Url, String>>>,
    workspace_root: Arc<RwLock<Option<PathBuf>>>,
}

impl Backend {
    fn new(client: Client) -> Self {
        Self {
            client,
            documents: Arc::new(RwLock::new(HashMap::new())),
            workspace_root: Arc::new(RwLock::new(None)),
        }
    }

    async fn source(&self, uri: &Url) -> Option<String> {
        if let Some(source) = self.documents.read().await.get(uri) {
            return Some(source.clone());
        }
        fs::read_to_string(uri.to_file_path().ok()?).ok()
    }

    async fn publish_analysis(&self, uri: Url, source: &str, version: Option<i32>) {
        let mut analysis = analyze(source);
        let import_types = self.add_import_diagnostics(&uri, &mut analysis).await;
        if !import_types.is_empty() {
            let import_diagnostics = analysis
                .diagnostics
                .iter()
                .filter(|diagnostic| matches!(diagnostic.code.as_str(), "E0432" | "E0583"))
                .cloned()
                .collect::<Vec<_>>();
            analysis = analyze_with_imports(source, &import_types);
            analysis.diagnostics.extend(import_diagnostics);
        }
        let diagnostics = analysis
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic_to_lsp(source, diagnostic))
            .collect();
        self.client
            .publish_diagnostics(uri, diagnostics, version)
            .await;
    }

    async fn add_import_diagnostics(
        &self,
        uri: &Url,
        analysis: &mut DocumentAnalysis,
    ) -> HashMap<String, Type> {
        let mut import_types = HashMap::new();
        let Ok(document_path) = uri.to_file_path() else {
            return import_types;
        };
        for import in analysis
            .symbols
            .iter()
            .filter(|symbol| symbol.kind == SymbolKind::Import)
        {
            let Some(source) = import.import_source.as_deref() else {
                continue;
            };
            let imported = import.imported_name.as_deref().unwrap_or(&import.name);
            if source.starts_with("rsts:") {
                if let Some(ty) = native_import_type(source, imported) {
                    import_types.insert(import.name.clone(), ty);
                } else {
                    analysis.diagnostics.push(AnalysisDiagnostic {
                        code: "E0432".to_string(),
                        range: import.declaration.clone(),
                        severity: DiagnosticSeverity::Error,
                        message: format!("module `{source}` does not export `{imported}`"),
                    });
                }
                continue;
            }
            let Some(target) = resolve_import_path(&document_path, source) else {
                analysis.diagnostics.push(AnalysisDiagnostic {
                    code: "E0432".to_string(),
                    range: import.declaration.clone(),
                    severity: DiagnosticSeverity::Error,
                    message: format!("unsupported module `{source}`"),
                });
                continue;
            };
            let Ok(target_uri) = Url::from_file_path(&target) else {
                continue;
            };
            let Some(target_source) = self.source(&target_uri).await else {
                analysis.diagnostics.push(AnalysisDiagnostic {
                    code: "E0583".to_string(),
                    range: import.declaration.clone(),
                    severity: DiagnosticSeverity::Error,
                    message: format!("cannot resolve module `{source}`"),
                });
                continue;
            };
            let target_analysis = analyze(&target_source);
            if let Some(target) = target_analysis
                .symbols
                .iter()
                .find(|symbol| symbol.exported && symbol.name == imported)
            {
                if let Some(ty) = &target.semantic_type {
                    import_types.insert(import.name.clone(), ty.clone());
                }
            } else {
                analysis.diagnostics.push(AnalysisDiagnostic {
                    code: "E0432".to_string(),
                    range: import.declaration.clone(),
                    severity: DiagnosticSeverity::Error,
                    message: format!("module `{source}` does not export `{imported}`"),
                });
            }
        }
        import_types
    }

    async fn exported_symbols(&self) -> Vec<IndexedExport> {
        let mut exports = native_exports();
        let Some(root) = self.workspace_root.read().await.clone() else {
            return exports;
        };
        let documents = self.documents.read().await.clone();
        let mut files = Vec::new();
        collect_rsts_files(&root, &mut files);
        for uri in documents.keys() {
            if let Ok(path) = uri.to_file_path() {
                if !files.contains(&path) {
                    files.push(path);
                }
            }
        }

        for path in files {
            let Ok(uri) = Url::from_file_path(&path) else {
                continue;
            };
            let source = documents
                .get(&uri)
                .cloned()
                .or_else(|| fs::read_to_string(&path).ok());
            let Some(source) = source else { continue };
            for symbol in analyze(&source)
                .symbols
                .into_iter()
                .filter(|symbol| symbol.exported)
            {
                exports.push(IndexedExport {
                    name: symbol.name,
                    ty: symbol.ty,
                    parameters: symbol
                        .parameters
                        .into_iter()
                        .map(|parameter| parameter.name)
                        .collect(),
                    kind: symbol.kind,
                    uri: uri.clone(),
                });
            }
        }
        exports
    }

    async fn imported_definition(&self, document_uri: &Url, symbol: &Symbol) -> Option<Location> {
        let source = symbol.import_source.as_deref()?;
        if source.starts_with("rsts:") {
            return None;
        }
        let document = document_uri.to_file_path().ok()?;
        let target = resolve_import_path(&document, source)?;
        let target_uri = Url::from_file_path(&target).ok()?;
        let target_source = self.source(&target_uri).await?;
        let imported = symbol.imported_name.as_deref().unwrap_or(&symbol.name);
        let analysis = analyze(&target_source);
        let target_symbol = analysis
            .symbols
            .iter()
            .find(|candidate| candidate.exported && candidate.name == imported)?;
        Some(Location {
            uri: target_uri,
            range: byte_range_to_lsp(&target_source, target_symbol.declaration.clone()),
        })
    }

    async fn call_parameter_names(
        &self,
        document_uri: &Url,
        analysis: &DocumentAnalysis,
        callee: &str,
    ) -> Option<Vec<String>> {
        let Some(symbol) = analysis.symbol_named(callee) else {
            return None;
        };
        if symbol.kind != SymbolKind::Import {
            return (symbol.kind == SymbolKind::Function).then(|| {
                symbol
                    .parameters
                    .iter()
                    .map(|parameter| parameter.name.clone())
                    .collect()
            });
        }

        let imported = symbol.imported_name.as_deref().unwrap_or(&symbol.name);
        if let Some(parameters) = symbol
            .import_source
            .as_deref()
            .and_then(|module| native_parameter_names(module, imported))
        {
            return Some(parameters);
        }
        let Some(location) = self.imported_definition(document_uri, symbol).await else {
            return None;
        };
        let Some(target_source) = self.source(&location.uri).await else {
            return None;
        };
        analyze(&target_source)
            .symbol_named(imported)
            .filter(|target| target.kind == SymbolKind::Function)
            .map(|target| {
                target
                    .parameters
                    .iter()
                    .map(|parameter| parameter.name.clone())
                    .collect()
            })
    }
}

#[tower_lsp::async_trait]
impl LanguageServer for Backend {
    async fn initialize(&self, params: InitializeParams) -> Result<InitializeResult> {
        let root = params
            .workspace_folders
            .as_ref()
            .and_then(|folders| folders.first())
            .and_then(|folder| folder.uri.to_file_path().ok())
            .or_else(|| params.root_uri.and_then(|uri| uri.to_file_path().ok()));
        *self.workspace_root.write().await = root;

        Ok(InitializeResult {
            capabilities: ServerCapabilities {
                text_document_sync: Some(TextDocumentSyncCapability::Kind(
                    TextDocumentSyncKind::FULL,
                )),
                hover_provider: Some(HoverProviderCapability::Simple(true)),
                definition_provider: Some(OneOf::Left(true)),
                completion_provider: Some(CompletionOptions {
                    resolve_provider: Some(false),
                    trigger_characters: Some(vec![".".to_string()]),
                    ..CompletionOptions::default()
                }),
                inlay_hint_provider: Some(OneOf::Left(true)),
                code_action_provider: Some(CodeActionProviderCapability::Simple(true)),
                ..ServerCapabilities::default()
            },
            server_info: Some(ServerInfo {
                name: "rsts-language-server".to_string(),
                version: Some(env!("CARGO_PKG_VERSION").to_string()),
            }),
        })
    }

    async fn initialized(&self, _: InitializedParams) {
        self.client
            .log_message(MessageType::INFO, "rsts Language Server initialized")
            .await;
    }

    async fn shutdown(&self) -> Result<()> {
        Ok(())
    }

    async fn did_open(&self, params: DidOpenTextDocumentParams) {
        let document = params.text_document;
        self.documents
            .write()
            .await
            .insert(document.uri.clone(), document.text.clone());
        self.publish_analysis(document.uri, &document.text, Some(document.version))
            .await;
    }

    async fn did_change(&self, params: DidChangeTextDocumentParams) {
        let Some(change) = params.content_changes.into_iter().last() else {
            return;
        };
        self.documents
            .write()
            .await
            .insert(params.text_document.uri.clone(), change.text.clone());
        self.publish_analysis(
            params.text_document.uri,
            &change.text,
            Some(params.text_document.version),
        )
        .await;
    }

    async fn did_close(&self, params: DidCloseTextDocumentParams) {
        self.documents
            .write()
            .await
            .remove(&params.text_document.uri);
        self.client
            .publish_diagnostics(params.text_document.uri, Vec::new(), None)
            .await;
    }

    async fn did_change_watched_files(&self, _: DidChangeWatchedFilesParams) {
        let documents = self.documents.read().await.clone();
        for (uri, source) in documents {
            self.publish_analysis(uri, &source, None).await;
        }
    }

    async fn hover(&self, params: HoverParams) -> Result<Option<Hover>> {
        let text_document = params.text_document_position_params;
        let Some(source) = self.source(&text_document.text_document.uri).await else {
            return Ok(None);
        };
        let offset = position_to_byte_offset(&source, text_document.position);
        let analysis = analyze(&source);
        let Some(symbol) = analysis.symbol_at(offset) else {
            return Ok(analysis.type_at(offset).map(|expression| Hover {
                contents: HoverContents::Markup(MarkupContent {
                    kind: MarkupKind::Markdown,
                    value: format!("```rsts\n{}\n```", expression.ty),
                }),
                range: Some(byte_range_to_lsp(&source, expression.range.clone())),
            }));
        };
        let mut detail = symbol.ty.clone();
        let mut example = function_usage_example(&symbol.name, symbol);
        if symbol.kind == SymbolKind::Import {
            let imported = symbol.imported_name.as_deref().unwrap_or(&symbol.name);
            if let Some(ty) = symbol
                .import_source
                .as_deref()
                .and_then(|module| native_import_type(module, imported))
            {
                detail = symbol
                    .import_source
                    .as_deref()
                    .and_then(|module| native_import_detail(module, imported))
                    .map(str::to_string)
                    .unwrap_or_else(|| ty.to_string());
                example = symbol
                    .import_source
                    .as_deref()
                    .and_then(|module| native_import_example(module, imported, &symbol.name));
            } else if let Some(location) = self
                .imported_definition(&text_document.text_document.uri, symbol)
                .await
            {
                if let Some(target_source) = self.source(&location.uri).await {
                    if let Some(target) = analyze(&target_source)
                        .symbols
                        .iter()
                        .find(|candidate| candidate.name == imported)
                    {
                        detail = target.ty.clone();
                        example = function_usage_example(&symbol.name, target);
                    }
                }
            }
        }
        Ok(Some(Hover {
            contents: HoverContents::Markup(MarkupContent {
                kind: MarkupKind::Markdown,
                value: hover_markdown(&symbol.name, &detail, example.as_deref()),
            }),
            range: Some(byte_range_to_lsp(&source, symbol.declaration.clone())),
        }))
    }

    async fn goto_definition(
        &self,
        params: GotoDefinitionParams,
    ) -> Result<Option<GotoDefinitionResponse>> {
        let text_document = params.text_document_position_params;
        let uri = text_document.text_document.uri;
        let Some(source) = self.source(&uri).await else {
            return Ok(None);
        };
        let offset = position_to_byte_offset(&source, text_document.position);
        let analysis = analyze(&source);
        let Some(symbol) = analysis.symbol_at(offset) else {
            return Ok(None);
        };
        let location = if symbol.kind == SymbolKind::Import {
            self.imported_definition(&uri, symbol).await
        } else {
            Some(Location {
                uri,
                range: byte_range_to_lsp(&source, symbol.declaration.clone()),
            })
        };
        Ok(location.map(GotoDefinitionResponse::Scalar))
    }

    async fn completion(&self, params: CompletionParams) -> Result<Option<CompletionResponse>> {
        let uri = params.text_document_position.text_document.uri;
        let Some(source) = self.source(&uri).await else {
            return Ok(None);
        };
        let analysis = analyze(&source);
        let offset = position_to_byte_offset(&source, params.text_document_position.position);
        if let Some(receiver) = member_completion_receiver(&source, offset) {
            let receiver_type = analysis
                .symbols
                .iter()
                .find(|symbol| symbol.name == receiver)
                .and_then(|symbol| symbol.semantic_type.as_ref());
            let is_http_router =
                matches!(receiver_type, Some(Type::Named(name)) if name == "HttpRouter");
            if is_http_router {
                return Ok(Some(CompletionResponse::Array(
                    http_router_completion_items(),
                )));
            }
            if matches!(receiver_type, Some(Type::Array(_))) {
                return Ok(Some(CompletionResponse::Array(array_completion_items())));
            }
        }
        let mut items = Vec::new();
        for symbol in &analysis.symbols {
            let mut item = symbol_completion_item(symbol);
            if symbol.kind == SymbolKind::Import {
                if let Some(parameters) = self
                    .call_parameter_names(&uri, &analysis, &symbol.name)
                    .await
                {
                    item.kind = Some(CompletionItemKind::FUNCTION);
                    apply_function_snippet(&mut item, &symbol.name, &parameters);
                }
            }
            items.push(item);
        }

        for (keyword, detail) in [
            ("const", "immutable declaration"),
            ("let", "mutable declaration"),
            ("if", "conditional"),
            ("else", "conditional branch"),
            ("while", "loop"),
            ("for", "loop"),
            ("return", "return from function"),
            ("interface", "structural object type"),
            ("console.log", "write to stdout"),
        ] {
            items.push(CompletionItem {
                label: keyword.to_string(),
                kind: Some(CompletionItemKind::KEYWORD),
                detail: Some(detail.to_string()),
                ..CompletionItem::default()
            });
        }

        let current_path = uri.to_file_path().ok();
        let declared = analysis
            .symbols
            .iter()
            .map(|symbol| symbol.name.as_str())
            .collect::<std::collections::HashSet<_>>();
        for export in self.exported_symbols().await {
            if declared.contains(export.name.as_str()) || export.uri == uri {
                continue;
            }
            let Some(module) = import_source_for_export(current_path.as_deref(), &export.uri)
            else {
                continue;
            };
            let Some(import_edit) = auto_import_edit(&source, &analysis, &module, &export.name)
            else {
                continue;
            };
            let mut item = CompletionItem {
                label: export.name.clone(),
                kind: Some(completion_kind(export.kind)),
                detail: Some(format!("{} — auto import from {module}", export.ty)),
                additional_text_edits: Some(vec![import_edit]),
                sort_text: Some(format!("1_{}", export.name)),
                ..CompletionItem::default()
            };
            apply_function_snippet(&mut item, &export.name, &export.parameters);
            items.push(item);
        }

        Ok(Some(CompletionResponse::Array(items)))
    }

    async fn inlay_hint(&self, params: InlayHintParams) -> Result<Option<Vec<InlayHint>>> {
        let uri = params.text_document.uri;
        let Some(source) = self.source(&uri).await else {
            return Ok(None);
        };
        let analysis = analyze(&source);
        let visible_start = position_to_byte_offset(&source, params.range.start);
        let visible_end = position_to_byte_offset(&source, params.range.end);
        let mut hints = Vec::new();

        for call in &analysis.call_sites {
            let Some(parameters) = self
                .call_parameter_names(&uri, &analysis, &call.callee)
                .await
            else {
                continue;
            };
            for (argument, parameter) in call.arguments.iter().zip(parameters) {
                if argument.start < visible_start || argument.start > visible_end {
                    continue;
                }
                hints.push(InlayHint {
                    position: byte_offset_to_position(&source, argument.start),
                    label: InlayHintLabel::String(format!("{parameter}:")),
                    kind: Some(InlayHintKind::PARAMETER),
                    text_edits: None,
                    tooltip: None,
                    padding_left: None,
                    padding_right: Some(true),
                    data: None,
                });
            }
        }
        Ok(Some(hints))
    }

    async fn code_action(&self, params: CodeActionParams) -> Result<Option<CodeActionResponse>> {
        let uri = params.text_document.uri;
        let Some(source) = self.source(&uri).await else {
            return Ok(None);
        };
        let analysis = analyze(&source);
        let Some(current_path) = uri.to_file_path().ok() else {
            return Ok(None);
        };
        let exports = self.exported_symbols().await;
        let mut actions = Vec::new();
        for diagnostic in params.context.diagnostics {
            let Some(name) = diagnostic
                .message
                .strip_prefix("use of undeclared identifier `")
                .and_then(|value| value.strip_suffix('`'))
            else {
                continue;
            };
            for export in exports.iter().filter(|export| export.name == name) {
                let Some(module) = import_source_for_export(Some(&current_path), &export.uri)
                else {
                    continue;
                };
                let Some(edit) = auto_import_edit(&source, &analysis, &module, name) else {
                    continue;
                };
                actions.push(CodeActionOrCommand::CodeAction(CodeAction {
                    title: format!("Import `{name}` from `{module}`"),
                    kind: Some(CodeActionKind::QUICKFIX),
                    diagnostics: Some(vec![diagnostic.clone()]),
                    edit: Some(WorkspaceEdit {
                        changes: Some(HashMap::from([(uri.clone(), vec![edit])])),
                        ..WorkspaceEdit::default()
                    }),
                    is_preferred: Some(true),
                    ..CodeAction::default()
                }));
            }
        }
        Ok(Some(actions))
    }
}

fn completion_kind(kind: SymbolKind) -> CompletionItemKind {
    match kind {
        SymbolKind::Function => CompletionItemKind::FUNCTION,
        SymbolKind::Variable => CompletionItemKind::VARIABLE,
        SymbolKind::Parameter => CompletionItemKind::VALUE,
        SymbolKind::Import => CompletionItemKind::REFERENCE,
    }
}

fn member_completion_receiver(source: &str, offset: usize) -> Option<String> {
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

fn http_router_completion_items() -> Vec<CompletionItem> {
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

fn array_completion_items() -> Vec<CompletionItem> {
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

fn symbol_completion_item(symbol: &Symbol) -> CompletionItem {
    let mut item = CompletionItem {
        label: symbol.name.clone(),
        kind: Some(completion_kind(symbol.kind)),
        detail: Some(symbol.ty.clone()),
        ..CompletionItem::default()
    };
    let parameters = symbol
        .parameters
        .iter()
        .map(|parameter| parameter.name.clone())
        .collect::<Vec<_>>();
    apply_function_snippet(&mut item, &symbol.name, &parameters);
    item
}

fn apply_function_snippet(item: &mut CompletionItem, name: &str, parameters: &[String]) {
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

fn native_import_type(module: &str, name: &str) -> Option<Type> {
    match (module, name) {
        ("rsts:fs", "readFileSync") => Some(Type::Function {
            params: vec![Type::Str, Type::Str],
            ret: Box::new(Type::Str),
        }),
        ("rsts:fs", "writeFileSync") => Some(Type::Function {
            params: vec![Type::Str, Type::Str, Type::Str],
            ret: Box::new(Type::Void),
        }),
        ("rsts:http", "createRouter") => Some(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Named("HttpRouter".to_string())),
        }),
        ("rsts:http", "serve") => Some(Type::Function {
            params: vec![
                Type::I32,
                Type::Function {
                    params: vec![Type::Ref(Box::new(Type::Named("HttpRequest".to_string())))],
                    ret: Box::new(Type::Named("HttpResponse".to_string())),
                },
            ],
            ret: Box::new(Type::Void),
        }),
        _ => None,
    }
}

fn native_import_detail(module: &str, name: &str) -> Option<&'static str> {
    match (module, name) {
        ("rsts:fs", "readFileSync") => Some("(path: string, encoding: string) => string"),
        ("rsts:fs", "writeFileSync") => {
            Some("(path: string, data: string, encoding: string) => void")
        }
        ("rsts:http", "createRouter") => Some("() => HttpRouter"),
        ("rsts:http", "serve") => {
            Some("(port: i32, handler: (request: &HttpRequest) => HttpResponse) => void")
        }
        _ => None,
    }
}

fn native_parameter_names(module: &str, name: &str) -> Option<Vec<String>> {
    let parameters = match (module, name) {
        ("rsts:fs", "readFileSync") => &["path", "encoding"][..],
        ("rsts:fs", "writeFileSync") => &["path", "data", "encoding"][..],
        ("rsts:http", "createRouter") => &[][..],
        ("rsts:http", "serve") => &["port", "handler"][..],
        _ => return None,
    };
    Some(
        parameters
            .iter()
            .map(|parameter| (*parameter).to_string())
            .collect(),
    )
}

fn native_import_example(module: &str, imported: &str, local: &str) -> Option<String> {
    match (module, imported) {
        ("rsts:fs", "readFileSync") => Some(format!(
            "const content: string = {local}(\"file.txt\", \"utf8\");"
        )),
        ("rsts:fs", "writeFileSync") => Some(format!(
            "{local}(\"file.txt\", \"Hello from rsts\", \"utf8\");"
        )),
        ("rsts:http", "createRouter") => Some(format!("const app: HttpRouter = {local}();")),
        ("rsts:http", "serve") => Some(format!("{local}(3000, handler);")),
        _ => None,
    }
}

fn function_usage_example(name: &str, symbol: &Symbol) -> Option<String> {
    if symbol.kind != SymbolKind::Function {
        return None;
    }
    let arguments = symbol
        .parameters
        .iter()
        .map(|parameter| match &parameter.ty {
            Type::I32 | Type::I64 => "0".to_string(),
            Type::F32 | Type::F64 => "0.0".to_string(),
            Type::Bool => "false".to_string(),
            Type::Str => "\"text\"".to_string(),
            Type::Optional(_) => "null".to_string(),
            Type::Ref(_) => format!("&{}", parameter.name),
            Type::MutRef(_) => format!("&mut {}", parameter.name),
            Type::Function { .. } => "callback".to_string(),
            Type::Named(name) => name.to_ascii_lowercase(),
            Type::Generic(name) => name.to_ascii_lowercase(),
            Type::GenericFunction { .. } => "callback".to_string(),
            Type::Array(_) => "[]".to_string(),
            Type::Void => "value".to_string(),
        })
        .collect::<Vec<_>>()
        .join(", ");
    Some(format!("{name}({arguments});"))
}

fn hover_markdown(name: &str, detail: &str, example: Option<&str>) -> String {
    let signature = format!("```rsts\n{name}: {detail}\n```");
    match example {
        Some(example) => format!("{signature}\n\nExample:\n\n```rsts\n{example}\n```"),
        None => signature,
    }
}

fn native_exports() -> Vec<IndexedExport> {
    [
        ("rsts:fs", "readFileSync"),
        ("rsts:fs", "writeFileSync"),
        ("rsts:http", "createRouter"),
        ("rsts:http", "serve"),
    ]
    .into_iter()
    .map(|(module, name)| IndexedExport {
        name: name.to_string(),
        ty: native_import_detail(module, name)
            .expect("native export must have signature details")
            .to_string(),
        parameters: native_parameter_names(module, name)
            .expect("native export must have parameter names"),
        kind: SymbolKind::Function,
        uri: Url::parse(module).expect("native module URI must be valid"),
    })
    .collect()
}

fn import_source_for_export(current_path: Option<&Path>, export_uri: &Url) -> Option<String> {
    if export_uri.scheme() == "rsts" {
        return Some(export_uri.as_str().to_string());
    }
    let current_path = current_path?;
    let export_path = export_uri.to_file_path().ok()?;
    relative_module_source(current_path, &export_path)
}

fn auto_import_edit(
    source: &str,
    analysis: &DocumentAnalysis,
    module: &str,
    name: &str,
) -> Option<TextEdit> {
    let imports = analysis
        .symbols
        .iter()
        .filter(|symbol| symbol.kind == SymbolKind::Import)
        .collect::<Vec<_>>();
    let mut grouped = HashMap::<String, Vec<String>>::new();
    for symbol in &imports {
        let source = symbol.import_source.as_ref()?;
        let imported = symbol.imported_name.as_deref().unwrap_or(&symbol.name);
        let specifier = if imported == symbol.name {
            imported.to_string()
        } else {
            format!("{imported} as {}", symbol.name)
        };
        grouped.entry(source.clone()).or_default().push(specifier);
    }
    grouped
        .entry(module.to_string())
        .or_default()
        .push(name.to_string());

    for specifiers in grouped.values_mut() {
        specifiers.sort_by_key(|specifier| specifier.to_ascii_lowercase());
        specifiers.dedup();
    }
    let mut native = grouped
        .iter()
        .filter(|(source, _)| source.starts_with("rsts:"))
        .collect::<Vec<_>>();
    native.sort_by_key(|(source, _)| source.trim_start_matches("rsts:").to_ascii_lowercase());
    let mut internal = grouped
        .iter()
        .filter(|(source, _)| !source.starts_with("rsts:"))
        .collect::<Vec<_>>();
    internal.sort_by_key(|(source, _)| internal_import_sort_key(source).to_ascii_lowercase());

    let render_group = |entries: &[(&String, &Vec<String>)]| {
        entries
            .iter()
            .map(|(source, specifiers)| {
                format!("import {{ {} }} from \"{source}\";", specifiers.join(", "))
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let mut groups = Vec::new();
    if !native.is_empty() {
        groups.push(render_group(&native));
    }
    if !internal.is_empty() {
        groups.push(render_group(&internal));
    }
    let new_text = format!("{}\n\n", groups.join("\n\n"));

    let statement_ranges = imports
        .iter()
        .filter_map(|symbol| import_statement_range(source, &symbol.declaration))
        .collect::<Vec<_>>();
    let (start, mut end) = match (
        statement_ranges.iter().map(|range| range.start).min(),
        statement_ranges.iter().map(|range| range.end).max(),
    ) {
        (Some(start), Some(end)) => (start, end),
        _ => (0, 0),
    };
    while end < source.len() && source.as_bytes()[end].is_ascii_whitespace() {
        end += 1;
    }
    Some(TextEdit {
        range: Range::new(
            byte_offset_to_position(source, start),
            byte_offset_to_position(source, end),
        ),
        new_text,
    })
}

fn internal_import_sort_key(source: &str) -> &str {
    let mut normalized = source;
    while let Some(rest) = normalized
        .strip_prefix("../")
        .or_else(|| normalized.strip_prefix("./"))
    {
        normalized = rest;
    }
    normalized
}

fn import_statement_range(
    source: &str,
    declaration: &std::ops::Range<usize>,
) -> Option<std::ops::Range<usize>> {
    let start = source[..declaration.start].rfind("import")?;
    let end = declaration.end + source[declaration.end..].find(';')? + 1;
    Some(start..end)
}

fn diagnostic_to_lsp(source: &str, diagnostic: &AnalysisDiagnostic) -> Diagnostic {
    Diagnostic {
        range: byte_range_to_lsp(source, diagnostic.range.clone()),
        severity: Some(match diagnostic.severity {
            DiagnosticSeverity::Error => tower_lsp::lsp_types::DiagnosticSeverity::ERROR,
            DiagnosticSeverity::Warning => tower_lsp::lsp_types::DiagnosticSeverity::WARNING,
        }),
        source: Some("rsts".to_string()),
        code: Some(NumberOrString::String(diagnostic.code.clone())),
        message: diagnostic.message.clone(),
        ..Diagnostic::default()
    }
}

fn byte_range_to_lsp(source: &str, range: std::ops::Range<usize>) -> Range {
    Range::new(
        byte_offset_to_position(source, range.start),
        byte_offset_to_position(source, range.end),
    )
}

fn byte_offset_to_position(source: &str, offset: usize) -> Position {
    let mut line = 0;
    let mut character = 0;
    for ch in source[..offset.min(source.len())].chars() {
        if ch == '\n' {
            line += 1;
            character = 0;
        } else {
            character += ch.len_utf16() as u32;
        }
    }
    Position::new(line, character)
}

fn position_to_byte_offset(source: &str, position: Position) -> usize {
    let mut line = 0;
    let mut utf16_column = 0;
    for (offset, ch) in source.char_indices() {
        if line == position.line && utf16_column >= position.character {
            return offset;
        }
        if ch == '\n' {
            if line == position.line {
                return offset;
            }
            line += 1;
            utf16_column = 0;
        } else if line == position.line {
            utf16_column += ch.len_utf16() as u32;
        }
    }
    source.len()
}

fn collect_rsts_files(directory: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let ignored = path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| matches!(name, ".git" | "target" | "node_modules"));
            if !ignored {
                collect_rsts_files(&path, files);
            }
        } else if path.extension().and_then(|extension| extension.to_str()) == Some("rsts") {
            files.push(path);
        }
    }
}

fn relative_module_source(current: &Path, target: &Path) -> Option<String> {
    let from = current.parent()?;
    let mut from_components = from.components().collect::<Vec<_>>();
    let mut target_components = target.components().collect::<Vec<_>>();
    while from_components.first() == target_components.first() {
        from_components.remove(0);
        target_components.remove(0);
    }
    let mut relative = PathBuf::new();
    for component in from_components {
        if !matches!(component, Component::CurDir) {
            relative.push("..");
        }
    }
    for component in target_components {
        relative.push(component.as_os_str());
    }
    relative.set_extension("");
    let mut source = relative.to_string_lossy().replace('\\', "/");
    if !source.starts_with('.') {
        source = format!("./{source}");
    }
    Some(source)
}

pub fn run() {
    let runtime = tokio::runtime::Runtime::new().expect("failed to create LSP runtime");
    runtime.block_on(async {
        let stdin = tokio::io::stdin();
        let stdout = tokio::io::stdout();
        let (service, socket) = LspService::new(Backend::new);
        Server::new(stdin, stdout, socket).serve(service).await;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn completes_http_router_methods() {
        assert_eq!(
            member_completion_receiver("app.", "app.".len()).as_deref(),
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
        assert_eq!(items.len(), 15);
        let push = items.iter().find(|item| item.label == "push").unwrap();
        assert_eq!(push.kind, Some(CompletionItemKind::METHOD));
        assert_eq!(push.insert_text.as_deref(), Some("push(${1:item})"));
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
}
