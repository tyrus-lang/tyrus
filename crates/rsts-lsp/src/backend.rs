//! Document storage, semantic analysis, and workspace symbol indexing.

use super::*;
use rsts_core::doc_comments::DocComment;

/// A resolved interface, shared by hover and completion.
pub(super) struct InterfaceInfo {
    pub name: String,
    pub fields: Vec<Field>,
    /// `file://…#L<line>` link to the declaration.
    pub link: String,
    pub documentation: Option<DocComment>,
}

impl Backend {
    pub(super) fn new(client: Client) -> Self {
        Self {
            client,
            documents: Arc::new(RwLock::new(HashMap::new())),
            workspace_root: Arc::new(RwLock::new(None)),
        }
    }

    pub(super) async fn source(&self, uri: &Url) -> Option<String> {
        if let Some(source) = self.documents.read().await.get(uri) {
            return Some(source.clone());
        }
        fs::read_to_string(uri.to_file_path().ok()?).ok()
    }

    /// Analyze a document resolving its imports, so interface/type imports are
    /// known to the type checker (suppresses spurious W0001/E0308 and yields
    /// correct inferred types). Used by diagnostics, hover, and semantic tokens.
    pub(super) async fn analyze_document(&self, uri: &Url, source: &str) -> DocumentAnalysis {
        let mut analysis = analyze(source);
        let (import_types, import_interfaces, import_type_aliases) =
            self.add_import_diagnostics(uri, &mut analysis).await;
        if !import_types.is_empty()
            || !import_interfaces.is_empty()
            || !import_type_aliases.is_empty()
        {
            let import_diagnostics = analysis
                .diagnostics
                .iter()
                .filter(|diagnostic| matches!(diagnostic.code.as_str(), "E0432" | "E0583"))
                .cloned()
                .collect::<Vec<_>>();
            analysis = analyze_with_imports(
                source,
                &import_types,
                &import_interfaces,
                &import_type_aliases,
            );
            analysis.diagnostics.extend(import_diagnostics);
        }
        analysis
    }

    pub(super) async fn publish_analysis(&self, uri: Url, source: &str, version: Option<i32>) {
        let analysis = self.analyze_document(&uri, source).await;
        let mut diagnostics = analysis
            .diagnostics
            .iter()
            .filter(|diagnostic| !is_lint_owned_analysis_diagnostic(diagnostic))
            .map(|diagnostic| diagnostic_to_lsp(&uri, source, diagnostic))
            .collect::<Vec<_>>();
        let lint_config = self.lint_config_for(&uri).await;
        diagnostics.extend(
            rsts_lint::lint_source(source, &lint_config)
                .iter()
                .map(|diagnostic| lint_diagnostic_to_lsp(source, diagnostic)),
        );
        self.client
            .publish_diagnostics(uri, diagnostics, version)
            .await;
    }

    async fn lint_config_for(&self, uri: &Url) -> rsts_lint::LintConfig {
        let directory = self.workspace_root.read().await.clone().or_else(|| {
            uri.to_file_path()
                .ok()
                .and_then(|path| path.parent().map(Path::to_path_buf))
        });
        let Some(directory) = directory else {
            return rsts_lint::LintConfig::default();
        };
        match rsts_lint::LintConfig::load(&directory) {
            Ok(config) => config,
            Err(error) => {
                self.client
                    .log_message(
                        MessageType::WARNING,
                        format!("{error}; using default lint configuration"),
                    )
                    .await;
                rsts_lint::LintConfig::default()
            }
        }
    }

    pub(super) async fn add_import_diagnostics(
        &self,
        uri: &Url,
        analysis: &mut DocumentAnalysis,
    ) -> (
        HashMap<String, Type>,
        HashMap<String, Vec<Field>>,
        HashMap<String, Type>,
    ) {
        let mut import_types = HashMap::new();
        let mut import_interfaces = HashMap::new();
        let mut import_type_aliases = HashMap::new();
        let Ok(document_path) = uri.to_file_path() else {
            return (import_types, import_interfaces, import_type_aliases);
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
                        related: Vec::new(),
                        help: Vec::new(),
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
                    related: Vec::new(),
                    help: vec![
                        "use a relative module path such as `./module` or a supported `rsts:` module"
                            .to_string(),
                    ],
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
                    related: Vec::new(),
                    help: Vec::new(),
                });
                continue;
            };
            let target_analysis = analyze(&target_source);
            if let Some(target) = target_analysis
                .symbols
                .iter()
                .find(|symbol| symbol.exported && symbol.name == imported)
            {
                if target.kind == SymbolKind::Interface {
                    if let Some(Type::Object(fields)) = &target.semantic_type {
                        import_interfaces.insert(import.name.clone(), fields.clone());
                        import_types.insert(import.name.clone(), Type::Named(imported.to_string()));
                    }
                } else if target.kind == SymbolKind::TypeAlias {
                    if let Some(ty) = &target.semantic_type {
                        import_type_aliases.insert(import.name.clone(), ty.clone());
                        import_types.insert(import.name.clone(), Type::Named(imported.to_string()));
                    }
                } else if let Some(ty) = &target.semantic_type {
                    import_types.insert(import.name.clone(), ty.clone());
                }
            } else {
                analysis.diagnostics.push(AnalysisDiagnostic {
                    code: "E0432".to_string(),
                    range: import.declaration.clone(),
                    severity: DiagnosticSeverity::Error,
                    message: format!("module `{source}` does not export `{imported}`"),
                    related: Vec::new(),
                    help: Vec::new(),
                });
            }
        }
        (import_types, import_interfaces, import_type_aliases)
    }

    pub(super) async fn exported_symbols(&self) -> Vec<IndexedExport> {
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
                        .map(|parameter| {
                            parameter
                                .pattern
                                .binding_names()
                                .first()
                                .copied()
                                .unwrap_or("param")
                                .to_string()
                        })
                        .collect(),
                    kind: symbol.kind,
                    uri: uri.clone(),
                });
            }
        }
        exports
    }

    /// Resolve an interface symbol (declared locally or imported) to its name,
    /// fields, definition link, and doc-comment. Returns `None` when the symbol
    /// is not an interface. Shared by hover and completion so both agree.
    pub(super) async fn interface_info(
        &self,
        document_uri: &Url,
        symbol: &Symbol,
        source: &str,
    ) -> Option<InterfaceInfo> {
        if symbol.kind == SymbolKind::Interface {
            if let Some(Type::Object(fields)) = &symbol.semantic_type {
                let line = byte_range_to_lsp(source, symbol.declaration.clone())
                    .start
                    .line
                    + 1;
                return Some(InterfaceInfo {
                    name: symbol.name.clone(),
                    fields: fields.clone(),
                    link: format!("{document_uri}#L{line}"),
                    documentation: symbol.documentation.clone(),
                });
            }
        }
        if symbol.kind == SymbolKind::Import {
            let imported = symbol.imported_name.as_deref().unwrap_or(&symbol.name);
            let location = self.imported_definition(document_uri, symbol).await?;
            let target_source = self.source(&location.uri).await?;
            let analysis = analyze(&target_source);
            let target = analysis
                .symbols
                .iter()
                .find(|candidate| candidate.name == imported)?;
            if target.kind == SymbolKind::Interface {
                if let Some(Type::Object(fields)) = &target.semantic_type {
                    return Some(InterfaceInfo {
                        name: imported.to_string(),
                        fields: fields.clone(),
                        link: format!("{}#L{}", location.uri, location.range.start.line + 1),
                        documentation: target.documentation.clone(),
                    });
                }
            }
        }
        None
    }

    /// The object fields of a symbol usable as an object literal's type — an
    /// interface, a `type` alias to an object, or an import resolving to either.
    /// Returns `None` for anything else.
    pub(super) async fn object_type_fields(
        &self,
        document_uri: &Url,
        symbol: &Symbol,
    ) -> Option<Vec<Field>> {
        let object_fields = |symbol: &Symbol| match (&symbol.kind, &symbol.semantic_type) {
            (SymbolKind::Interface | SymbolKind::TypeAlias, Some(Type::Object(fields))) => {
                Some(fields.clone())
            }
            _ => None,
        };
        if let Some(fields) = object_fields(symbol) {
            return Some(fields);
        }
        if symbol.kind == SymbolKind::Import {
            let imported = symbol.imported_name.as_deref().unwrap_or(&symbol.name);
            let location = self.imported_definition(document_uri, symbol).await?;
            let target_source = self.source(&location.uri).await?;
            let analysis = analyze(&target_source);
            let target = analysis
                .symbols
                .iter()
                .find(|candidate| candidate.name == imported)?;
            return object_fields(target);
        }
        None
    }

    /// The full-declaration hover/completion markdown for an interface symbol.
    pub(super) async fn interface_markdown(
        &self,
        document_uri: &Url,
        symbol: &Symbol,
        source: &str,
    ) -> Option<String> {
        let info = self.interface_info(document_uri, symbol, source).await?;
        Some(interface_hover_markdown(
            &info.name,
            &info.fields,
            info.documentation.as_ref(),
            Some(&info.link),
        ))
    }

    pub(super) async fn imported_definition(
        &self,
        document_uri: &Url,
        symbol: &Symbol,
    ) -> Option<Location> {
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

    pub(super) async fn call_parameter_names(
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
                    .map(|parameter| {
                        parameter
                            .pattern
                            .binding_names()
                            .first()
                            .copied()
                            .unwrap_or("param")
                            .to_string()
                    })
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
                    .map(|parameter| {
                        parameter
                            .pattern
                            .binding_names()
                            .first()
                            .copied()
                            .unwrap_or("param")
                            .to_string()
                    })
                    .collect()
            })
    }
}

/// Analysis diagnostics that a `rsts-lint` rule re-surfaces. The editor would
/// otherwise show them twice (once from the compiler analysis, once from lint),
/// so they are dropped from the analysis set and published only via lint, which
/// also makes their severity configurable through `rsts-lint.json`.
pub(super) fn is_lint_owned_analysis_diagnostic(diagnostic: &AnalysisDiagnostic) -> bool {
    diagnostic.code == rsts_core::definite_assignment::USE_BEFORE_ASSIGN
        || (diagnostic.code == rsts_core::definite_assignment::NEVER_ASSIGNED
            && diagnostic
                .message
                .contains("declared but never assigned a value"))
        // Re-surfaced by Validator Decoration lint rules.
        || matches!(
            diagnostic.code.as_str(),
            "validator-decorations-failed" | "validator-decorations-redundant"
        )
}
