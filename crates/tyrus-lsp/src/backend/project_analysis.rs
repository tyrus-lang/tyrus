use super::*;
use crate::backend::*;
use tyrus_core::collections::HashMap;
use tyrus_core::doc_comments::DocComment;
use tyrus_core::module_types::{
    ImportedSymbols, ModuleExports, ModuleRegistry, PublishedModule, path_symbols,
};

/// The modules one analysis resolved, so that a module imported from several
/// places is analyzed once.
#[derive(Default)]
pub(crate) struct ResolvedModules {
    registry: ModuleRegistry,
    exports: HashMap<Url, Arc<ModuleExports>>,
}

pub(crate) struct ImportResolutionState<'a> {
    pub(crate) db_backend: Option<&'a tyrus_core::db::DatabaseBackend>,
    pub(crate) dependency_updates: &'a mut HashMap<Url, HashSet<Url>>,
    pub(crate) module_stack: &'a mut HashSet<Url>,
    pub(crate) modules: &'a mut ResolvedModules,
    pub(crate) cancellation: &'a Arc<std::sync::atomic::AtomicBool>,
}

fn indexed_parameters(parameters: &[tyrus_core::ast::Param]) -> Vec<IndexedParameter> {
    parameters
        .iter()
        .map(|parameter| IndexedParameter {
            pattern: parameter.pattern.clone(),
            ty: parameter.ty.clone(),
            optional: parameter.optional,
            rest: parameter.rest,
            validators: parameter.decorators.clone(),
        })
        .collect()
}

fn indexed_export_location(source: &str, uri: &Url, symbol: &Symbol) -> Location {
    Location {
        uri: uri.clone(),
        range: byte_range_to_lsp(source, symbol.declaration.clone()),
    }
}

fn indexed_export_metadata(analysis: &DocumentAnalysis, symbol: &Symbol) -> IndexedExportMetadata {
    let Some(program) = analysis.program.as_ref() else {
        return IndexedExportMetadata::Value {
            ty: symbol.semantic_type.clone(),
        };
    };
    let Some(item) = program.items.iter().find(|item| {
        let same_name = match item {
            tyrus_core::ast::Item::FnDecl { name, .. }
            | tyrus_core::ast::Item::InterfaceDecl { name, .. }
            | tyrus_core::ast::Item::BehaviorInterfaceDecl { name, .. }
            | tyrus_core::ast::Item::TypeAlias { name, .. }
            | tyrus_core::ast::Item::EnumDecl { name, .. } => name == &symbol.name,
            tyrus_core::ast::Item::Stmt(statement) => matches!(
                statement.kind(),
                tyrus_core::ast::StmtKind::VarDecl { name, .. } if name == &symbol.name
            ),
        };
        let item_range = item.span().to_range();
        same_name
            && item_range.start <= symbol.declaration.start
            && symbol.declaration.end <= item_range.end
    }) else {
        return IndexedExportMetadata::Value {
            ty: symbol.semantic_type.clone(),
        };
    };
    match item {
        tyrus_core::ast::Item::FnDecl {
            is_validator,
            type_params,
            params,
            ret_type,
            throws,
            ..
        } => IndexedExportMetadata::Function {
            is_validator: *is_validator,
            type_params: type_params.clone(),
            parameters: indexed_parameters(params),
            return_type: ret_type.clone(),
            throws: throws.clone(),
        },
        tyrus_core::ast::Item::InterfaceDecl {
            type_params,
            extends,
            fields,
            db_model,
            ..
        } => IndexedExportMetadata::Interface {
            type_params: type_params.clone(),
            extends: extends.clone(),
            fields: fields.clone(),
            db_model: db_model.clone(),
        },
        tyrus_core::ast::Item::BehaviorInterfaceDecl {
            type_params,
            targets,
            extends,
            methods,
            bindings,
            ..
        } => IndexedExportMetadata::Behavior {
            type_params: type_params.clone(),
            targets: targets.clone(),
            extends: extends.clone(),
            methods: methods
                .iter()
                .map(|method| IndexedBehaviorMethod {
                    name: method.name.clone(),
                    type_params: method.type_params.clone(),
                    parameters: indexed_parameters(&method.params),
                    return_type: method.ret_type.clone(),
                    throws: method.throws.clone(),
                })
                .collect(),
            bindings: bindings.clone(),
        },
        tyrus_core::ast::Item::TypeAlias {
            type_params,
            ty,
            merged_fields,
            ..
        } => IndexedExportMetadata::TypeAlias {
            type_params: type_params.clone(),
            ty: ty.clone(),
            merged_fields: merged_fields.clone(),
        },
        tyrus_core::ast::Item::EnumDecl { repr, members, .. } => IndexedExportMetadata::Enum {
            repr: repr.clone(),
            members: members.clone(),
        },
        tyrus_core::ast::Item::Stmt(_) => IndexedExportMetadata::Value {
            ty: symbol.semantic_type.clone(),
        },
    }
}

impl Backend {
    pub(super) async fn add_import_diagnostics(
        &self,
        uri: &Url,
        source_text: &str,
        analysis: &mut DocumentAnalysis,
        program: Option<&tyrus_core::ast::Program>,
        import_depth: usize,
        state: &mut ImportResolutionState<'_>,
    ) -> ImportedSymbols {
        state.dependency_updates.entry(uri.clone()).or_default();
        let mut imports = ImportedSymbols::default();
        let Ok(document_path) = uri.to_file_path() else {
            return imports;
        };
        for import in analysis
            .symbols
            .iter()
            .filter(|symbol| symbol.kind == SymbolKind::Import)
        {
            if state
                .cancellation
                .load(std::sync::atomic::Ordering::Acquire)
            {
                break;
            }
            let Some(source) = import.import_source.as_deref() else {
                continue;
            };
            let import_range = import_source_range(source_text, &import.declaration, source)
                .unwrap_or_else(|| import.declaration.clone());
            let imported = import.imported_name.as_deref().unwrap_or(&import.name);
            if source.starts_with("tyrus:") {
                if source == tyrus_core::test::MODULE
                    && !tyrus_core::test::is_test_file(&document_path)
                {
                    let name = document_path
                        .file_name()
                        .and_then(|name| name.to_str())
                        .unwrap_or("this file");
                    let stem = document_path
                        .file_stem()
                        .and_then(|stem| stem.to_str())
                        .unwrap_or("example");
                    analysis.diagnostics.push(AnalysisDiagnostic {
                        code: "E0434".to_string(),
                        range: import_range.clone(),
                        severity: DiagnosticSeverity::Error,
                        message: format!(
                            "`{source}` can only be imported by a test file, and `{name}` is not one"
                        ),
                        related: Vec::new(),
                        help: vec![format!(
                            "rename it to `{stem}.test.tyr`, or move the import into a `*.test.tyr` file such as `__tests__/{stem}.test.tyr`"
                        )],
                    });
                    continue;
                }
                if imported.is_empty() || (source == "tyrus:db" && imported == "db") {
                    imports.import_native_namespace(source, &import.name);
                } else if !imports.import_native(source, imported, &import.name) {
                    let problem =
                        tyrus_core::module_loader::missing_native_export(source, imported);
                    analysis.diagnostics.push(AnalysisDiagnostic {
                        code: problem.code.to_string(),
                        range: if problem.names_the_module() {
                            import_range.clone()
                        } else {
                            import.declaration.clone()
                        },
                        severity: DiagnosticSeverity::Error,
                        message: problem.message,
                        related: Vec::new(),
                        help: problem.help,
                    });
                }
                continue;
            }
            let alias_resolution = self.resolve_module_path(uri, &document_path, source).await;
            let target = match alias_resolution {
                Ok(Some(target)) => target,
                Ok(None) => {
                    analysis.diagnostics.push(AnalysisDiagnostic {
                        code: "E0432".to_string(),
                        range: import_range.clone(),
                        severity: DiagnosticSeverity::Error,
                        message: format!("unsupported module `{source}`"),
                        related: Vec::new(),
                        help: vec![
                            "use a relative module path such as `./module`, an import alias declared in tyrus.json, or a supported `tyrus:` module"
                                .to_string(),
                        ],
                    });
                    continue;
                }
                Err(message) => {
                    analysis.diagnostics.push(AnalysisDiagnostic {
                        code: "E0432".to_string(),
                        range: import_range.clone(),
                        severity: DiagnosticSeverity::Error,
                        message,
                        related: Vec::new(),
                        help: vec![
                            "declare the alias in tyrus.json or use a relative module path such as `./module`"
                                .to_string(),
                        ],
                    });
                    continue;
                }
            };
            let Ok(target_uri) = Url::from_file_path(&target) else {
                continue;
            };
            state
                .dependency_updates
                .entry(uri.clone())
                .or_default()
                .insert(target_uri.clone());
            let Some(target_source) = self.source(&target_uri).await else {
                analysis.diagnostics.push(AnalysisDiagnostic {
                    code: "E0583".to_string(),
                    range: import_range.clone(),
                    severity: DiagnosticSeverity::Error,
                    message: format!("could not find module `{source}`"),
                    related: Vec::new(),
                    help: Vec::new(),
                });
                continue;
            };
            if let Some(violation) = tyrus_core::module_loader::protected_import_violation(
                &document_path,
                &target,
                imported,
            ) {
                trace_lsp_event("protected_import_violation");
                analysis.diagnostics.push(AnalysisDiagnostic {
                    code: "E3308".to_string(),
                    range: import.declaration.clone(),
                    severity: DiagnosticSeverity::Error,
                    message: violation.message(imported, source),
                    related: Vec::new(),
                    help: violation.help(imported),
                });
                continue;
            }
            let exports = self
                .module_exports(&target_uri, &target, &target_source, import_depth, state)
                .await;
            if import_depth == 0
                && let Some(cycle) = import_cycle(state.dependency_updates, uri, &target_uri)
            {
                analysis.diagnostics.push(AnalysisDiagnostic {
                    code: "E3323".to_string(),
                    range: import_range.clone(),
                    severity: DiagnosticSeverity::Error,
                    message: format!("circular module import: {cycle}"),
                    related: Vec::new(),
                    help: vec![
                        "move what the files share into a module that imports neither of them"
                            .to_string(),
                    ],
                });
            }
            if imported.is_empty() {
                imports.import_namespace(
                    &import.name,
                    &exports,
                    &document_path,
                    &state.modules.registry,
                );
                continue;
            }
            if !imports.import(
                &import.name,
                &exports,
                imported,
                &document_path,
                &state.modules.registry,
            ) {
                let tyrus_core::module_loader::ImportProblem {
                    code,
                    message,
                    help,
                } = tyrus_core::module_loader::missing_export(&exports, source, imported);
                analysis.diagnostics.push(AnalysisDiagnostic {
                    code: code.to_string(),
                    range: import.declaration.clone(),
                    severity: DiagnosticSeverity::Error,
                    message,
                    related: Vec::new(),
                    help,
                });
            }
        }
        let Some(program) = program else {
            return imports;
        };
        self.reexported_modules(uri, &document_path, program, import_depth, state)
            .await;
        imports.finish(
            program,
            &document_path,
            &state.modules.registry,
            &path_symbols(&document_path),
        );
        if imports.db_models.values().any(|model| model.timestamps) {
            imports
                .reachable_interfaces
                .entry("Instant".to_string())
                .or_insert_with(tyrus_core::builtin_interfaces::instant_fields);
        }
        imports
    }

    async fn resolve_module_path(
        &self,
        uri: &Url,
        document_path: &Path,
        source: &str,
    ) -> std::result::Result<Option<PathBuf>, String> {
        if !source.starts_with('#') {
            return Ok(resolve_import_path(document_path, source));
        }
        match self.project_root_for(uri).await {
            Some(root) => self
                .import_map_for_root(&root)
                .await
                .and_then(|imports| imports.resolve(&root, source)),
            None => Err("project root is unavailable".to_string()),
        }
    }

    /// Everything a module exports, analyzed with its own imports.
    async fn module_exports(
        &self,
        uri: &Url,
        path: &Path,
        source: &str,
        import_depth: usize,
        state: &mut ImportResolutionState<'_>,
    ) -> Arc<ModuleExports> {
        if let Some(exports) = state.modules.exports.get(uri) {
            return Arc::clone(exports);
        }
        let complete = import_depth < 32 && state.module_stack.insert(uri.clone());
        let mut imports = ImportedSymbols::default();
        let mut analysis = None;
        if complete {
            let mut standalone = self
                .workspace_analysis_for(uri, source)
                .await
                .as_ref()
                .clone();
            let mut program = standalone.program.take();
            imports = Box::pin(self.add_import_diagnostics(
                uri,
                source,
                &mut standalone,
                program.as_ref(),
                import_depth + 1,
                state,
            ))
            .await;
            let contextual = program
                .as_mut()
                .is_some_and(|program| imports.adopt_http_context(path, program));
            if contextual && let Some(program) = program {
                analysis = Some(tyrus_core::analysis::analyze_parsed(
                    source,
                    std::mem::take(&mut standalone.tokens),
                    program,
                    tyrus_core::analysis::AnalyzeContext {
                        db_backend: state.db_backend,
                        ..imports.context()
                    },
                ));
            } else {
                standalone.program = program;
                if imports.is_empty() && state.db_backend.is_none() {
                    analysis = Some(standalone);
                }
            }
        } else if import_depth < 32 {
            trace_lsp_event("import_cycle_cutoff");
        }
        let analysis = analysis.unwrap_or_else(|| {
            tyrus_core::analysis::analyze_with_context_cancellable(
                source,
                tyrus_core::analysis::AnalyzeContext {
                    db_backend: state.db_backend,
                    ..imports.context()
                },
                Arc::clone(state.cancellation),
            )
            .unwrap_or_default()
        });
        let Some(mut program) = analysis.program else {
            if complete {
                state.module_stack.remove(uri);
            }
            return Arc::default();
        };
        tyrus_core::db::apply_backend_model_defaults(&mut program, state.db_backend);
        // What a module exports by mistake is reported when it is open.
        let mut exports = PublishedModule {
            path,
            program: &program,
            symbols: &analysis.symbols,
            imports: &imports,
        }
        .declared_exports(&mut state.modules.registry, &path_symbols(path))
        .unwrap_or_default();
        if !complete {
            return Arc::new(exports);
        }
        for (export, forwarded) in
            Box::pin(self.reexported_modules(uri, path, &program, import_depth, state)).await
        {
            let _ = exports.forward(export, &forwarded);
        }
        state.module_stack.remove(uri);
        let exports = Arc::new(exports);
        state
            .modules
            .exports
            .insert(uri.clone(), Arc::clone(&exports));
        exports
    }

    /// The modules `program` exports from, next to the export that names each.
    async fn reexported_modules<'program>(
        &self,
        uri: &Url,
        path: &Path,
        program: &'program tyrus_core::ast::Program,
        import_depth: usize,
        state: &mut ImportResolutionState<'_>,
    ) -> Vec<(&'program tyrus_core::ast::ExportDecl, Arc<ModuleExports>)> {
        let mut modules = Vec::new();
        for export in &program.exports {
            if state
                .cancellation
                .load(std::sync::atomic::Ordering::Acquire)
            {
                break;
            }
            let (tyrus_core::ast::ExportDecl::Re { source, .. }
            | tyrus_core::ast::ExportDecl::All { source, .. }) = export
            else {
                continue;
            };
            if source.starts_with("tyrus:") {
                if let Some(exports) = ModuleExports::of_native_module(source) {
                    modules.push((export, Arc::new(exports)));
                }
                continue;
            }
            let Ok(Some(target)) = self.resolve_module_path(uri, path, source).await else {
                continue;
            };
            let Ok(target_uri) = Url::from_file_path(&target) else {
                continue;
            };
            state
                .dependency_updates
                .entry(uri.clone())
                .or_default()
                .insert(target_uri.clone());
            let Some(target_source) = self.source(&target_uri).await else {
                continue;
            };
            let exports = Box::pin(self.module_exports(
                &target_uri,
                &target,
                &target_source,
                import_depth + 1,
                state,
            ))
            .await;
            modules.push((export, exports));
        }
        modules
    }

    pub(super) async fn exported_symbols(
        &self,
        for_file: Option<&Path>,
        prefix: Option<&str>,
        progress_token: Option<ProgressToken>,
    ) -> Vec<IndexedExport> {
        self.exported_symbols_inner(for_file, prefix, false, progress_token)
            .await
            .0
    }

    async fn workspace_root_for_export_index(&self, for_file: Option<&Path>) -> Option<PathBuf> {
        if let Some(path) = for_file {
            let uri = Url::from_file_path(path).ok()?;
            self.project_root_for(&uri).await
        } else {
            self.workspace_root.read().await.clone()
        }
    }

    async fn cached_workspace_exports(
        &self,
        root: &Path,
        generation: WorkspaceGeneration,
        prefix: Option<&str>,
        include_interfaces: bool,
    ) -> Option<(Vec<IndexedExport>, Vec<ObjectInterfaceCandidate>)> {
        let lock_wait_started = std::time::Instant::now();
        let cache = self.workspace_exports_cache.read().await;
        trace_lsp_stage("workspace_exports_cache_lock_wait", lock_wait_started);
        let lock_hold_started = std::time::Instant::now();
        let cached = cache
            .get(root)
            .filter(|entry| entry.generation == generation)
            .map(|entry| {
                (
                    Self::filter_indexed_exports_with_name_order(
                        &entry.exports,
                        &entry.export_name_order,
                        prefix,
                    ),
                    if include_interfaces {
                        entry.interfaces.clone()
                    } else {
                        Vec::new()
                    },
                )
            });
        drop(cache);
        trace_lsp_stage("workspace_exports_cache_lock_hold", lock_hold_started);
        cached
    }

    async fn exported_symbols_inner(
        &self,
        for_file: Option<&Path>,
        prefix: Option<&str>,
        include_interfaces: bool,
        progress_token: Option<ProgressToken>,
    ) -> (Vec<IndexedExport>, Vec<ObjectInterfaceCandidate>) {
        let index_started = std::time::Instant::now();
        let mut exports = Self::filter_indexed_exports(native_exports(), prefix);
        let workspace_root = self.workspace_root_for_export_index(for_file).await;
        let Some(root) = workspace_root else {
            return (exports, Vec::new());
        };
        let generation = self.workspace_index_generation_for(&root).await;
        let cached = self
            .cached_workspace_exports(&root, generation, prefix, include_interfaces)
            .await;
        let (workspace_exports, workspace_interfaces) = if let Some(cached) = cached {
            trace_lsp_stage("workspace_exports_cache_hit", index_started);
            cached
        } else {
            let files = self.workspace_files(&root, generation).await;
            let progress = self
                .begin_workspace_index_progress(progress_token, files.len())
                .await;
            let analysis_lock_wait_started = std::time::Instant::now();
            let analyses_cache = self.workspace_analysis_cache.read().await;
            trace_lsp_stage(
                "workspace_analysis_cache_lock_wait",
                analysis_lock_wait_started,
            );
            let analysis_lock_hold_started = std::time::Instant::now();
            let mut cached_analyses = HashMap::default();
            for path in &files {
                let Ok(uri) = Url::from_file_path(path) else {
                    continue;
                };
                if let Some((source, analysis)) = analyses_cache.get(&uri) {
                    cached_analyses.insert(uri, (source.clone(), Arc::clone(analysis)));
                }
            }
            drop(analyses_cache);
            trace_lsp_stage(
                "workspace_analysis_cache_lock_hold",
                analysis_lock_hold_started,
            );
            let Ok(permit) = Arc::clone(&self.workspace_index_semaphore)
                .acquire_owned()
                .await
            else {
                self.end_workspace_index_progress(progress).await;
                return (exports, Vec::new());
            };
            let documents = {
                let documents = self.documents.read().await;
                files
                    .iter()
                    .filter_map(|path| {
                        let uri = Url::from_file_path(path).ok()?;
                        documents
                            .get(&uri)
                            .map(|document| (uri, document.text.clone()))
                    })
                    .collect::<HashMap<_, _>>()
            };
            let (progress_sender, progress_reporter) = if let Some(token) = progress.clone() {
                let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel::<usize>();
                let client = self.client.clone();
                let total_files = files.len();
                let reporter = tokio::spawn(async move {
                    while let Some(completed) = receiver.recv().await {
                        let percentage = completed.saturating_mul(100) / total_files.max(1);
                        client
                            .send_notification::<notification::Progress>(ProgressParams {
                                token: token.clone(),
                                value: ProgressParamsValue::WorkDone(WorkDoneProgress::Report(
                                    WorkDoneProgressReport {
                                        cancellable: Some(false),
                                        message: Some(format!(
                                            "Indexing file {completed} of {total_files}"
                                        )),
                                        percentage: Some(percentage.min(99) as u32),
                                    },
                                )),
                            })
                            .await;
                    }
                });
                (Some(sender), Some(reporter))
            } else {
                (None, None)
            };
            let total_files = files.len();
            let mut import_maps = HashMap::default();
            let mut module_roots = HashMap::default();
            for path in &files {
                let Ok(uri) = Url::from_file_path(path) else {
                    continue;
                };
                let module_root = nearest_project_root(path).unwrap_or_else(|| root.clone());
                module_roots.insert(uri, module_root.clone());
                if !import_maps.contains_key(&module_root)
                    && let Ok(import_map) = self.import_map_for_root(&module_root).await
                {
                    import_maps.insert(module_root, import_map);
                }
            }
            let (built, interfaces, analyses, resolved_imports, module_fingerprints) =
                tokio::task::spawn_blocking(move || {
                    let _permit = permit;
                    let mut exports = Vec::new();
                    let mut interfaces = Vec::new();
                    let mut analyses = Vec::new();
                    let mut resolved_imports = std::collections::HashMap::new();
                    let mut module_fingerprints = std::collections::HashMap::new();
                    for (index, path) in files.into_iter().enumerate() {
                        if index % 32 == 0
                            && let Some(sender) = &progress_sender
                        {
                            let _ = sender.send(index + 1);
                        }
                        let Ok(uri) = Url::from_file_path(&path) else {
                            continue;
                        };
                        let source = read_workspace_source(&path, &uri, &documents);
                        let Some(source) = source else { continue };
                        let protected_names =
                            tyrus_core::module_loader::protected_export_names(&source);
                        let analysis = cached_analyses
                            .get(&uri)
                            .filter(|(cached_source, _)| cached_source == &source)
                            .map(|(_, analysis)| Arc::clone(analysis))
                            .unwrap_or_else(|| Arc::new(analyze(&source)));
                        module_fingerprints.insert(
                            uri.clone(),
                            WorkspaceModuleFingerprint {
                                canonical_path: std::fs::canonicalize(&path)
                                    .unwrap_or_else(|_| path.clone()),
                                content: workspace_content_fingerprint(&source),
                            },
                        );
                        for symbol in &analysis.symbols {
                            if symbol.kind == SymbolKind::Import
                                && let Some(import_source) = symbol.import_source.as_deref()
                            {
                                let target = if import_source.starts_with('#') {
                                    module_roots.get(&uri).and_then(|root| {
                                        import_maps.get(root).and_then(|map| {
                                            map.resolve(root, import_source).ok().flatten()
                                        })
                                    })
                                } else if import_source.starts_with("tyrus:") {
                                    None
                                } else {
                                    resolve_import_path(&path, import_source)
                                };
                                if let Some(target) = target
                                    && let Ok(target_uri) = Url::from_file_path(target)
                                {
                                    resolved_imports.insert(
                                        (uri.clone(), import_source.to_string()),
                                        target_uri,
                                    );
                                }
                            }
                            if symbol.kind == SymbolKind::Interface
                                && let Some(Type::Object(fields)) = symbol.semantic_type.as_ref()
                            {
                                interfaces.push(ObjectInterfaceCandidate {
                                    name: symbol.name.clone(),
                                    fields: fields.clone(),
                                    exported: symbol.exported,
                                    uri: uri.clone(),
                                });
                            }
                            if symbol.exported {
                                exports.push(IndexedExport {
                                    is_protected: protected_names.contains(&symbol.name),
                                    name: symbol.name.clone(),
                                    is_default: analysis.program.as_ref().is_some_and(|program| {
                                        program.exports.iter().any(|export| matches!(
                                            export,
                                            tyrus_core::ast::ExportDecl::Named { exported, local, .. }
                                                if exported == tyrus_core::ast::DEFAULT_EXPORT && local == &symbol.name
                                        ))
                                    }),
                                    module_source: None,
                                    ty: symbol.ty.clone(),
                                    parameters: symbol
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
                                        .collect(),
                                    kind: symbol.kind,
                                    uri: uri.clone(),
                                    definition: Some(indexed_export_location(
                                        &source, &uri, symbol,
                                    )),
                                    metadata: Arc::new(indexed_export_metadata(&analysis, symbol)),
                                });
                            }
                        }
                        analyses.push((uri, source, analysis));
                    }
                    if let Some(sender) = &progress_sender {
                        let _ = sender.send(total_files);
                    }
                    (
                        exports,
                        interfaces,
                        analyses,
                        resolved_imports,
                        module_fingerprints,
                    )
                })
                .await
                .unwrap_or_default();
            if let Some(reporter) = progress_reporter {
                let _ = reporter.await;
            }
            {
                let mut cache = self.workspace_analysis_cache.write().await;
                for (uri, source, analysis) in analyses {
                    insert_cached_workspace_analysis(&mut cache, uri, &source, analysis);
                }
            }
            let weight = estimated_workspace_export_weight(
                &built,
                &interfaces,
                &resolved_imports,
                &module_fingerprints,
            );
            trace_lsp_count("workspace_modules_indexed", module_fingerprints.len());
            trace_lsp_count("workspace_import_edges_indexed", resolved_imports.len());
            let returned_interfaces = if include_interfaces {
                interfaces.clone()
            } else {
                Vec::new()
            };
            let export_name_order = Self::indexed_export_name_order(&built);
            let filtered_exports =
                Self::filter_indexed_exports_with_name_order(&built, &export_name_order, prefix);
            self.end_workspace_index_progress(progress).await;
            let returned_interfaces = if self.workspace_index_generation_for(&root).await
                == generation
            {
                let mut cache = self.workspace_exports_cache.write().await;
                if weight <= MAX_CACHED_WORKSPACE_EXPORT_WEIGHT {
                    evict_workspace_root_cache_entries(&mut cache, &root);
                    let cached_weight = cache
                        .iter()
                        .filter(|(cached_root, _)| *cached_root != &root)
                        .fold(0usize, |total, (_, entry)| {
                            total.saturating_add(entry.estimated_weight)
                        });
                    if cached_weight.saturating_add(weight) <= MAX_CACHED_WORKSPACE_EXPORTS_WEIGHT {
                        cache.insert(
                            root.clone(),
                            WorkspaceExportCacheEntry {
                                generation,
                                estimated_weight: weight,
                                exports: built.clone(),
                                export_name_order,
                                interfaces,
                                resolved_imports,
                                module_fingerprints,
                            },
                        );
                    }
                }
                returned_interfaces
            } else {
                Vec::new()
            };
            trace_lsp_stage("workspace_exports_build", index_started);
            (filtered_exports, returned_interfaces)
        };
        for mut export in workspace_exports {
            if !workspace_export_is_visible(&export, for_file) {
                continue;
            }
            export.is_protected = false;
            exports.push(export);
        }
        (exports, workspace_interfaces)
    }

    pub(super) fn filter_indexed_exports(
        exports: &[IndexedExport],
        prefix: Option<&str>,
    ) -> Vec<IndexedExport> {
        exports
            .iter()
            .filter(|export| prefix.is_none_or(|prefix| export.name.starts_with(prefix)))
            .cloned()
            .collect()
    }

    pub(super) fn indexed_export_name_order(exports: &[IndexedExport]) -> Vec<usize> {
        let mut order = (0..exports.len()).collect::<Vec<_>>();
        order.sort_unstable_by(|left, right| {
            exports[*left]
                .name
                .cmp(&exports[*right].name)
                .then_with(|| left.cmp(right))
        });
        order
    }

    pub(super) fn filter_indexed_exports_with_name_order(
        exports: &[IndexedExport],
        name_order: &[usize],
        prefix: Option<&str>,
    ) -> Vec<IndexedExport> {
        let Some(prefix) = prefix else {
            return exports.to_vec();
        };
        if prefix.is_empty() {
            return exports.to_vec();
        }
        let start = name_order.partition_point(|index| exports[*index].name.as_str() < prefix);
        let mut matching_indices = Vec::new();
        for index in &name_order[start..] {
            if !exports[*index].name.starts_with(prefix) {
                break;
            }
            matching_indices.push(*index);
        }
        matching_indices.sort_unstable();
        matching_indices
            .into_iter()
            .map(|index| exports[index].clone())
            .collect()
    }

    pub(super) async fn add_object_interface_match_hints(
        &self,
        uri: &Url,
        source: &str,
        analysis: &mut DocumentAnalysis,
    ) {
        let Ok(current_path) = uri.to_file_path() else {
            return;
        };
        if !analysis.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "E0310"
                && diagnostic
                    .message
                    .contains("requires an explicit interface annotation")
        }) {
            return;
        }
        let matches_by_fields = self.object_interface_candidates(uri).await;
        for diagnostic in &mut analysis.diagnostics {
            if diagnostic.code != "E0310"
                || !diagnostic
                    .message
                    .contains("requires an explicit interface annotation")
            {
                continue;
            }
            let Some(actual_fields) = anonymous_object_binding_fields(source, diagnostic) else {
                continue;
            };
            let matches = matches_by_fields
                .iter()
                .filter(|candidate| exact_interface_match(&candidate.fields, &actual_fields))
                .collect::<Vec<_>>();
            if matches.is_empty() {
                continue;
            }
            let help = object_interface_help(&matches, &current_path);
            let Some(help) = help else { continue };
            if !diagnostic.help.contains(&help) {
                diagnostic.help.push(help);
            }
        }
    }

    async fn object_interface_candidates(
        &self,
        current_uri: &Url,
    ) -> Vec<ObjectInterfaceCandidate> {
        let Some(path) = current_uri.to_file_path().ok() else {
            return Vec::new();
        };
        self.exported_symbols_inner(Some(&path), None, true, None)
            .await
            .1
            .into_iter()
            .filter(|candidate| &candidate.uri != current_uri)
            .collect()
    }

    pub(super) async fn interface_info(
        &self,
        document_uri: &Url,
        symbol: &Symbol,
        source: &str,
    ) -> Option<InterfaceInfo> {
        if symbol.kind == SymbolKind::Interface
            && let Some(Type::Object(fields)) = &symbol.semantic_type
        {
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
        if symbol.kind == SymbolKind::Import {
            let imported = symbol.imported_name.as_deref().unwrap_or(&symbol.name);
            let location = self.imported_definition(document_uri, symbol).await?;
            let target_source = self.source(&location.uri).await?;
            let analysis = self
                .workspace_analysis_for(&location.uri, &target_source)
                .await;
            let target = analysis
                .symbols
                .iter()
                .find(|candidate| candidate.name == imported)?;
            if target.kind == SymbolKind::Interface
                && let Some(Type::Object(fields)) = &target.semantic_type
            {
                return Some(InterfaceInfo {
                    name: imported.to_string(),
                    fields: fields.clone(),
                    link: format!("{}#L{}", location.uri, location.range.start.line + 1),
                    documentation: target.documentation.clone(),
                });
            }
        }
        None
    }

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
            let analysis = self
                .workspace_analysis_for(&location.uri, &target_source)
                .await;
            let target = analysis
                .symbols
                .iter()
                .find(|candidate| candidate.name == imported)?;
            return object_fields(target);
        }
        None
    }

    pub(super) async fn interface_markdown(
        &self,
        document_uri: &Url,
        symbol: &Symbol,
        source: &str,
        current_program: Option<&tyrus_core::ast::Program>,
    ) -> Option<String> {
        if symbol.kind == SymbolKind::Import {
            let module = symbol.import_source.as_deref()?;
            if module.starts_with("tyrus:") {
                let name = symbol.imported_name.as_deref().unwrap_or(&symbol.name);
                if tyrus_core::module_loader::native_export_enum(module, name).is_some() {
                    return None;
                }
                let (ty, fields, alias) =
                    tyrus_core::module_loader::native_export_info(module, name)?;
                if let Some(fields) = fields {
                    return Some(interface_hover_markdown(name, &fields, None, None));
                }
                if let Some(alias) = alias {
                    return Some(format!("```tyrus\ntype {name} = {alias}\n```"));
                }
                if matches!(ty, Type::Named(_)) {
                    return Some(format!("```tyrus\ntype {name}\n```"));
                }
                return None;
            }
        }
        let (name, target_source, link, documentation, target_analysis) =
            if symbol.kind == SymbolKind::Import {
                let location = self.imported_definition(document_uri, symbol).await?;
                let target_source = self.source(&location.uri).await?;
                let target_analysis = self
                    .workspace_analysis_for(&location.uri, &target_source)
                    .await;
                (
                    symbol.imported_name.as_deref().unwrap_or(&symbol.name),
                    target_source,
                    format!("{}#L{}", location.uri, location.range.start.line + 1),
                    None,
                    Some(target_analysis),
                )
            } else {
                (
                    symbol.name.as_str(),
                    source.to_string(),
                    String::new(),
                    symbol.documentation.clone(),
                    None,
                )
            };
        let behavior_program = target_analysis
            .as_ref()
            .and_then(|analysis| analysis.program.as_ref())
            .or(current_program);
        let behavior = if let Some(program) = behavior_program {
            program.items.iter().find_map(|item| match item {
                tyrus_core::ast::Item::BehaviorInterfaceDecl {
                    name: item_name, ..
                } if item_name == name => {
                    tyrus_core::module_loader::behavior_interface_info(item, &program.items)
                }
                _ => None,
            })
        } else {
            Parser::from_source(&target_source)
                .ok()
                .and_then(|mut parser| parser.parse_program().ok())
                .and_then(|program| {
                    program.items.iter().find_map(|item| match item {
                        tyrus_core::ast::Item::BehaviorInterfaceDecl {
                            name: item_name, ..
                        } if item_name == name => {
                            tyrus_core::module_loader::behavior_interface_info(item, &program.items)
                        }
                        _ => None,
                    })
                })
        };
        if let Some(behavior) = behavior {
            return Some(Self::behavior_interface_hover_markdown(
                name,
                &behavior.methods,
                &behavior.binding_methods,
                documentation.as_ref(),
                (!link.is_empty()).then_some(link.as_str()),
            ));
        }
        let info = self.interface_info(document_uri, symbol, source).await?;
        Some(interface_hover_markdown(
            &info.name,
            &info.fields,
            info.documentation.as_ref(),
            Some(&info.link),
        ))
    }

    fn behavior_interface_hover_markdown(
        name: &str,
        methods: &[tyrus_core::ast::BehaviorMethod],
        binding_methods: &[tyrus_core::ast::BehaviorMethod],
        documentation: Option<&DocComment>,
        definition_link: Option<&str>,
    ) -> String {
        let mut sections = Vec::new();
        if let Some(doc) = documentation {
            let markdown = doc.to_markdown();
            if !markdown.is_empty() {
                sections.push(markdown);
            }
        }
        let mut body = format!("interface {name} {{");
        for method in methods.iter().chain(binding_methods) {
            let params = method
                .params
                .iter()
                .map(|param| {
                    let name = match &param.pattern {
                        tyrus_core::ast::ParamPattern::Name(name) => name.as_str(),
                        _ => "value",
                    };
                    format!("{name}: {}", param.ty)
                })
                .collect::<Vec<_>>()
                .join(", ");
            body.push_str(&format!(
                "\n    {}({}): {};",
                method.name, params, method.ret_type
            ));
        }
        body.push_str("\n}");
        sections.push(format!("```tyrus\n{body}\n```"));
        if let Some(link) = definition_link {
            sections.push(format!("[Go to definition]({link})"));
        }
        sections.join("\n\n")
    }
}

/// The files from `importer` through `imported` and back to `importer`, when
/// importing one leads back to the other.
fn import_cycle(
    dependencies: &HashMap<Url, HashSet<Url>>,
    importer: &Url,
    imported: &Url,
) -> Option<String> {
    let mut pending = vec![vec![imported.clone()]];
    let mut seen: HashSet<Url> = std::iter::once(imported.clone()).collect();
    while let Some(route) = pending.pop() {
        let last = route.last()?;
        if last == importer {
            let root = importer
                .to_file_path()
                .ok()
                .and_then(|file| tyrus_core::project::find_project_root(&file));
            let shown = |file: &Url| {
                let Ok(path) = file.to_file_path() else {
                    return file.to_string();
                };
                root.as_ref()
                    .and_then(|root| path.strip_prefix(root).ok())
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/")
            };
            return Some(
                std::iter::once(importer)
                    .chain(&route)
                    .map(shown)
                    .collect::<Vec<_>>()
                    .join(" -> "),
            );
        }
        let mut next = dependencies
            .get(last)
            .into_iter()
            .flatten()
            .collect::<Vec<_>>();
        next.sort_unstable();
        for file in next {
            if seen.insert(file.clone()) {
                let mut longer = route.clone();
                longer.push(file.clone());
                pending.push(longer);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indexed_export_location_uses_the_source_utf16_range() {
        let source = "const label = \"🦀\";\nexport const value = 1;";
        let uri = Url::parse("file:///workspace/module.tyr").unwrap();
        let analysis = tyrus_core::analysis::analyze(source);
        let symbol = analysis
            .symbols
            .iter()
            .find(|symbol| symbol.exported && symbol.name == "value")
            .expect("exported value exists");

        let location = indexed_export_location(source, &uri, symbol);

        assert_eq!(location.uri, uri);
        assert_eq!(location.range.start.line, 1);
        assert_eq!(location.range.start.character, 13);
        assert_eq!(location.range.end.character, 18);
    }

    #[test]
    fn indexed_exports_retain_type_checker_metadata() {
        let source = r#"
@model("users", { timestamps: false }) export interface User { name: string; }
export const displayName = (user: User): string => user.name;
export interface UserMethods at User {
    displayName(user: User): string { return user.name; }
}
export type UserId = string;
export enum UserState { Active = 0, Disabled = 1 }
export function loadUser(): User throws Error {}
"#;
        let analysis = tyrus_core::analysis::analyze(source);
        let metadata_for = |name: &str| {
            let symbol = analysis
                .symbols
                .iter()
                .find(|symbol| symbol.exported && symbol.name == name)
                .expect("exported symbol exists");
            indexed_export_metadata(&analysis, symbol)
        };

        assert!(matches!(
            metadata_for("loadUser"),
            IndexedExportMetadata::Function {
                is_validator: false,
                throws,
                ..
            } if !throws.is_empty()
        ));
        assert!(matches!(
            metadata_for("User"),
            IndexedExportMetadata::Interface {
                db_model: Some(_),
                fields,
                ..
            } if !fields.is_empty()
        ));
        assert!(matches!(
            metadata_for("UserMethods"),
            IndexedExportMetadata::Behavior { methods, .. } if !methods.is_empty()
        ));
        assert!(matches!(
            metadata_for("UserId"),
            IndexedExportMetadata::TypeAlias { .. }
        ));
        assert!(matches!(
            metadata_for("UserState"),
            IndexedExportMetadata::Enum { members, .. } if !members.is_empty()
        ));
    }
}
