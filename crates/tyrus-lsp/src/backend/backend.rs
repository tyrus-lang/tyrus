use super::*;
use tyrus_core::ast::ExprKind;
use tyrus_core::ast::StmtKind;
use tyrus_core::collections::HashMap;
use tyrus_core::doc_comments::DocComment;
use tyrus_core::span::Span;

const MAX_CACHED_ANALYSES: usize = 256;

fn insert_cached_analysis(
    cache: &mut std::collections::HashMap<Url, CachedAnalysis>,
    uri: Url,
    analysis: CachedAnalysis,
) {
    if cache.len() >= MAX_CACHED_ANALYSES && !cache.contains_key(&uri) {
        if let Some(evicted_uri) = cache.keys().next().cloned() {
            cache.remove(&evicted_uri);
        }
    }
    cache.insert(uri, analysis);
}

fn imported_db_model_metadata(
    source: &str,
    name: &str,
    backend: Option<&tyrus_core::db::DatabaseBackend>,
) -> Option<tyrus_core::ast::DbModelMetadata> {
    let mut program = Parser::from_source(source).ok()?.parse_program().ok()?;
    tyrus_core::db::apply_backend_model_defaults(&mut program, backend);
    program.items.into_iter().find_map(|item| match item {
        tyrus_core::ast::Item::InterfaceDecl {
            name: item_name,
            db_model: Some(model),
            ..
        } if item_name == name => Some(model),
        _ => None,
    })
}

fn register_implicit_db_error_fields(
    imported_db_models: &HashMap<String, tyrus_core::ast::DbModelMetadata>,
    import_interfaces: &mut HashMap<String, Vec<Field>>,
) {
    if imported_db_models.is_empty() {
        return;
    }
    import_interfaces
        .entry("DbError".to_string())
        .or_insert_with(tyrus_core::db::db_error_fields);
}

pub(super) fn import_source_range(
    source_text: &str,
    declaration: &std::ops::Range<usize>,
    module: &str,
) -> Option<std::ops::Range<usize>> {
    let tokens = tyrus_core::lexer::lex_spanned(source_text).ok()?;
    let declaration_token = tokens
        .iter()
        .position(|(_, range)| range.start <= declaration.start && declaration.start < range.end)?;
    tokens[declaration_token..]
        .iter()
        .take_while(|(token, _)| !matches!(token, tyrus_core::lexer::Token::Semicolon))
        .find_map(|(token, range)| match token {
            tyrus_core::lexer::Token::StringLit(value) if value == module => Some(range.clone()),
            _ => None,
        })
}

pub(super) fn attach_import_alias_related_information(
    diagnostic: &mut Diagnostic,
    uri: &Url,
    source_text: &str,
    analysis_diagnostic: &AnalysisDiagnostic,
) {
    if analysis_diagnostic.code != "E0432" {
        return;
    }
    let Some(specifier) = source_text
        .get(analysis_diagnostic.range.clone())
        .and_then(|value| value.strip_prefix('"'))
        .and_then(|value| value.strip_suffix('"'))
        .filter(|value| value.starts_with('#'))
    else {
        return;
    };
    let Ok(document) = uri.to_file_path() else {
        return;
    };
    let Some(root) = tyrus_core::project::find_project_root(&document) else {
        return;
    };
    let config_path = root.join("tyrus.json");
    let Ok(config_source) = fs::read_to_string(&config_path) else {
        return;
    };
    let Ok(manifest) = serde_json::from_str::<serde_json::Value>(&config_source) else {
        return;
    };
    let Some(imports) = manifest
        .get("imports")
        .and_then(serde_json::Value::as_object)
    else {
        return;
    };
    let Some(alias) = imports
        .keys()
        .filter(|key| {
            specifier == key.as_str()
                || specifier
                    .strip_prefix(key.as_str())
                    .is_some_and(|subpath| subpath.starts_with('/'))
        })
        .max_by_key(|key| key.len())
    else {
        return;
    };
    let Ok(key) = serde_json::to_string(alias) else {
        return;
    };
    let Some(start) = config_source.find(&key).map(|offset| offset + 1) else {
        return;
    };
    let Ok(config_uri) = Url::from_file_path(config_path) else {
        return;
    };
    diagnostic
        .related_information
        .get_or_insert_with(Vec::new)
        .push(DiagnosticRelatedInformation {
            location: Location {
                uri: config_uri,
                range: byte_range_to_lsp(&config_source, start..start + alias.len()),
            },
            message: format!("import alias `{alias}` is declared here"),
        });
}

fn function_throws_from_source(source: &str, name: &str) -> Option<Vec<Type>> {
    let program = tyrus_core::parser::Parser::from_source(source)
        .ok()?
        .parse_program()
        .ok()?;
    let tyrus_core::ast::Item::FnDecl { params, throws, .. } = program.items.iter().find(|item| matches!(item, tyrus_core::ast::Item::FnDecl { name: item_name, .. } if item_name == name))? else {
        return None;
    };
    let mut effects = throws.clone();
    if params.iter().any(|param| !param.decorators.is_empty())
        && !effects
            .iter()
            .any(|ty| ty == &Type::Named("ValidationError".to_string()))
    {
        effects.push(Type::Named("ValidationError".to_string()));
    }
    Some(effects)
}

pub(super) fn is_entry_point_uri(uri: &Url) -> bool {
    uri.to_file_path()
        .is_ok_and(|path| tyrus_core::project::is_entry_module(&path))
}

pub(super) struct InitializationOptions {
    pub(super) format_enable: bool,
    pub(super) code_lens_quick_fixes_enable: bool,
    pub(super) diagnostic_debounce_ms: u64,
}

impl InitializationOptions {
    pub(super) fn parse(options: &Option<serde_json::Value>) -> Self {
        let flag = |key: &str| {
            options
                .as_ref()
                .and_then(|options| options.get(key))
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(true)
        };
        Self {
            format_enable: flag("formatEnable"),
            code_lens_quick_fixes_enable: flag("codeLensQuickFixesEnable"),
            diagnostic_debounce_ms: options
                .as_ref()
                .and_then(|options| options.get("diagnosticDebounceMs"))
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(120)
                .min(1_000),
        }
    }
}

pub(super) struct InterfaceInfo {
    pub name: String,
    pub fields: Vec<Field>,
    pub link: String,
    pub documentation: Option<DocComment>,
}

pub(super) struct ObjectInterfaceCandidate {
    pub(super) name: String,
    pub(super) fields: Vec<Field>,
    pub(super) exported: bool,
    pub(super) uri: Url,
}

pub(super) struct CallSignature {
    pub(super) parameters: Vec<String>,
    pub(super) detail: Option<String>,
}

impl Backend {
    pub(super) fn new(client: Client) -> Self {
        Self {
            client,
            documents: Arc::new(RwLock::new(std::collections::HashMap::new())),
            document_versions: Arc::new(RwLock::new(std::collections::HashMap::new())),
            analysis_cache: Arc::new(RwLock::new(std::collections::HashMap::new())),
            workspace_analysis_cache: Arc::new(RwLock::new(std::collections::HashMap::new())),
            workspace_exports_cache: Arc::new(RwLock::new(None)),
            workspace_index_generation: Arc::new(std::sync::atomic::AtomicU64::new(0)),
            workspace_index_semaphore: Arc::new(tokio::sync::Semaphore::new(2)),
            analysis_locks: Arc::new(RwLock::new(std::collections::HashMap::new())),
            context_generation: Arc::new(std::sync::atomic::AtomicU64::new(0)),
            analysis_semaphore: Arc::new(tokio::sync::Semaphore::new(4)),
            diagnostic_debounce_ms: Arc::new(std::sync::atomic::AtomicU64::new(120)),
            formatting_semaphore: Arc::new(tokio::sync::Semaphore::new(2)),
            format_config_cache: Arc::new(std::sync::RwLock::new(std::collections::HashMap::new())),
            lint_config_cache: Arc::new(std::sync::RwLock::new(std::collections::HashMap::new())),
            workspace_root: Arc::new(RwLock::new(None)),
            project_roots: Arc::new(RwLock::new(std::collections::HashMap::new())),
            env_state: Arc::new(RwLock::new(None)),
            env_config: Arc::new(RwLock::new(None)),
            published_diagnostics: Arc::new(RwLock::new(std::collections::HashMap::new())),
        }
    }

    pub(super) async fn env_schema(&self) -> Option<tyrus_core::env::EnvSchema> {
        self.env_state
            .read()
            .await
            .as_ref()
            .map(|state| state.schema.clone())
    }

    pub(super) async fn is_env_document(&self, uri: &Url) -> bool {
        self.env_config
            .read()
            .await
            .as_ref()
            .is_some_and(|config| &config.uri == uri)
    }

    pub(super) async fn reload_env_from_buffer(&self, uri: &Url, source: &str) {
        let Some(config) = self.env_config.read().await.clone() else {
            return;
        };
        let (vars, mut diagnostics) = tyrus_core::env::parse_env_source(source);
        diagnostics.extend(tyrus_core::env::check_env_schema(&vars));
        let Ok(file_path) = uri.to_file_path() else {
            return;
        };
        let schema = tyrus_core::env::EnvSchema {
            env_file: config.env_file.clone(),
            file_path,
            source: source.to_string(),
            vars,
        };
        if let Err(error) = tyrus_core::env::sync_env_example(&schema) {
            self.client
                .log_message(
                    MessageType::WARNING,
                    format!("could not write the .env.example mirror: {error}"),
                )
                .await;
        }
        let lsp_diagnostics = diagnostics
            .iter()
            .map(|diagnostic| diagnostic_to_lsp(uri, source, diagnostic))
            .collect::<Vec<_>>();
        *self.env_state.write().await = Some(EnvState {
            schema,
            env_uri: uri.clone(),
        });
        self.client
            .publish_diagnostics(uri.clone(), lsp_diagnostics, None)
            .await;
        self.reanalyze_open_documents().await;
    }

    pub(super) async fn reanalyze_open_documents(&self) {
        self.invalidate_analysis_cache().await;
        let documents = self.documents.read().await.clone();
        for (uri, source) in documents {
            if !is_tyrus_uri(&uri) {
                continue;
            }
            self.publish_analysis(uri, &source, None).await;
        }
    }

    pub(super) async fn reload_env(&self) {
        let previous_uri = self
            .env_state
            .read()
            .await
            .as_ref()
            .map(|state| state.env_uri.clone());
        let root = self.workspace_root.read().await.clone();

        let mut next: Option<EnvState> = None;
        let mut env_config: Option<EnvConfig> = None;
        let mut env_diagnostics: Vec<Diagnostic> = Vec::new();
        let mut config_diagnostics: Vec<Diagnostic> = Vec::new();
        let config_uri = root
            .as_ref()
            .and_then(|root| Url::from_file_path(root.join("tyrus.json")).ok());
        if let Some(root) = root {
            if let Ok(config) = tyrus_core::project::load_project(&root) {
                if let Some(env_file) = config
                    .security
                    .as_ref()
                    .and_then(|security| security.env_file.as_deref())
                {
                    if let Ok(uri) = Url::from_file_path(root.join(env_file)) {
                        env_config = Some(EnvConfig {
                            env_file: env_file.to_string(),
                            uri,
                        });
                    }
                }
                match tyrus_core::env::load_env_schema(&root, &config) {
                    Ok(Some((schema, diagnostics))) => {
                        if let Err(error) = tyrus_core::env::sync_env_example(&schema) {
                            self.client
                                .log_message(
                                    MessageType::WARNING,
                                    format!("could not write the .env.example mirror: {error}"),
                                )
                                .await;
                        }
                        if let Ok(env_uri) = Url::from_file_path(&schema.file_path) {
                            env_diagnostics = diagnostics
                                .iter()
                                .map(|diagnostic| {
                                    diagnostic_to_lsp(&env_uri, &schema.source, diagnostic)
                                })
                                .collect();
                            next = Some(EnvState { schema, env_uri });
                        }
                    }
                    Ok(None) => {}
                    Err(error) => {
                        if let Some(diagnostic) = env_file_missing_diagnostic(&root, &error) {
                            config_diagnostics.push(diagnostic);
                        }
                    }
                }
            }
        }

        let next_uri = next.as_ref().map(|state| state.env_uri.clone());
        *self.env_state.write().await = next;
        *self.env_config.write().await = env_config;
        if let Some(previous) = previous_uri.filter(|previous| Some(previous) != next_uri.as_ref())
        {
            self.client
                .publish_diagnostics(previous, Vec::new(), None)
                .await;
        }
        if let Some(env_uri) = next_uri {
            self.client
                .publish_diagnostics(env_uri, env_diagnostics, None)
                .await;
        }
        if let Some(config_uri) = config_uri {
            self.client
                .publish_diagnostics(config_uri, config_diagnostics, None)
                .await;
        }
    }

    pub(super) async fn source(&self, uri: &Url) -> Option<String> {
        if let Some(source) = self.documents.read().await.get(uri) {
            return Some(source.clone());
        }
        fs::read_to_string(uri.to_file_path().ok()?).ok()
    }

    pub(super) async fn invalidate_analysis_cache(&self) {
        self.context_generation
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        self.analysis_cache.write().await.clear();
    }

    pub(super) async fn invalidate_workspace_index(&self) {
        self.workspace_index_generation
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        *self.workspace_exports_cache.write().await = None;
    }

    pub(super) async fn analysis_for(&self, uri: &Url, source: &str) -> Arc<DocumentAnalysis> {
        let analysis_lock = if let Some(lock) = self.analysis_locks.read().await.get(uri).cloned() {
            lock
        } else {
            Arc::clone(
                self.analysis_locks
                    .write()
                    .await
                    .entry(uri.clone())
                    .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(()))),
            )
        };
        let _analysis_guard = analysis_lock.lock().await;
        let version = self.document_versions.read().await.get(uri).copied();
        let context_generation = self
            .context_generation
            .load(std::sync::atomic::Ordering::Acquire);
        let cached = self
            .analysis_cache
            .read()
            .await
            .get(uri)
            .filter(|cached| cached.matches_document(source, version, context_generation))
            .cloned();
        if let Some(cached) = cached
            && self.document_matches(uri, source, version).await
            && self
                .context_generation
                .load(std::sync::atomic::Ordering::Acquire)
                == context_generation
        {
            return Arc::clone(&cached.analysis);
        }

        let (analysis, import_behaviors) = self.analyze_document(uri, source).await;
        let analysis = Arc::new(analysis);
        if self.document_matches(uri, source, version).await {
            let mut cache = self.analysis_cache.write().await;
            if self
                .context_generation
                .load(std::sync::atomic::Ordering::Acquire)
                == context_generation
            {
                insert_cached_analysis(
                    &mut cache,
                    uri.clone(),
                    CachedAnalysis {
                        source: source.to_string(),
                        version,
                        context_generation,
                        analysis: Arc::clone(&analysis),
                        import_behaviors: Arc::new(import_behaviors),
                        lint_diagnostics: None,
                        semantic_tokens: None,
                    },
                );
            }
        }
        analysis
    }

    pub(super) async fn import_behaviors_for(
        &self,
        uri: &Url,
        source: &str,
    ) -> Option<Arc<HashMap<String, tyrus_core::ast::BehaviorInterfaceInfo>>> {
        let version = self.document_versions.read().await.get(uri).copied();
        let context_generation = self
            .context_generation
            .load(std::sync::atomic::Ordering::Acquire);
        let behaviors = self
            .analysis_cache
            .read()
            .await
            .get(uri)
            .filter(|cached| cached.matches_document(source, version, context_generation))
            .map(|cached| Arc::clone(&cached.import_behaviors));
        if self.document_matches(uri, source, version).await
            && self
                .context_generation
                .load(std::sync::atomic::Ordering::Acquire)
                == context_generation
        {
            behaviors
        } else {
            None
        }
    }

    pub(super) async fn cached_lint_diagnostics(
        &self,
        uri: &Url,
        source: &str,
    ) -> Option<Arc<Vec<tyrus_lint::LintDiagnostic>>> {
        let version = self.document_versions.read().await.get(uri).copied();
        let context_generation = self
            .context_generation
            .load(std::sync::atomic::Ordering::Acquire);
        let cached = self
            .analysis_cache
            .read()
            .await
            .get(uri)
            .filter(|cached| cached.matches_document(source, version, context_generation))
            .and_then(|cached| cached.lint_diagnostics.as_ref().map(Arc::clone));
        if self.document_matches(uri, source, version).await
            && self
                .context_generation
                .load(std::sync::atomic::Ordering::Acquire)
                == context_generation
        {
            cached
        } else {
            None
        }
    }

    pub(super) async fn cached_semantic_tokens(
        &self,
        uri: &Url,
        source: &str,
    ) -> Option<Arc<Vec<SemanticToken>>> {
        let version = self.document_versions.read().await.get(uri).copied();
        let context_generation = self
            .context_generation
            .load(std::sync::atomic::Ordering::Acquire);
        let tokens = self
            .analysis_cache
            .read()
            .await
            .get(uri)
            .filter(|cached| cached.matches_document(source, version, context_generation))
            .and_then(|cached| cached.semantic_tokens.as_ref().map(Arc::clone));
        if self.document_matches(uri, source, version).await
            && self
                .context_generation
                .load(std::sync::atomic::Ordering::Acquire)
                == context_generation
        {
            tokens
        } else {
            None
        }
    }

    pub(super) async fn store_semantic_tokens(
        &self,
        uri: &Url,
        source: &str,
        tokens: Arc<Vec<SemanticToken>>,
    ) {
        let version = self.document_versions.read().await.get(uri).copied();
        let context_generation = self
            .context_generation
            .load(std::sync::atomic::Ordering::Acquire);
        if !self.document_matches(uri, source, version).await {
            return;
        }
        let mut cache = self.analysis_cache.write().await;
        if self
            .context_generation
            .load(std::sync::atomic::Ordering::Acquire)
            == context_generation
            && let Some(cached) = cache.get_mut(uri)
            && cached.matches_document(source, version, context_generation)
        {
            cached.semantic_tokens = Some(tokens);
        }
    }

    pub(super) async fn lint_diagnostics_for(
        &self,
        uri: &Url,
        source: &str,
    ) -> Vec<tyrus_lint::LintDiagnostic> {
        if let Some(cached) = self.cached_lint_diagnostics(uri, source).await {
            return cached.as_ref().clone();
        }
        let context_generation = self
            .context_generation
            .load(std::sync::atomic::Ordering::Acquire);
        let analysis = self.analysis_for(uri, source).await;
        let config = self.lint_config_for(uri).await;
        let diagnostics = Arc::new(tyrus_lint::lint_rules_source_with_analysis(
            source, &analysis, &config,
        ));
        let version = self.document_versions.read().await.get(uri).copied();
        if self.document_matches(uri, source, version).await {
            let mut cache = self.analysis_cache.write().await;
            if self
                .context_generation
                .load(std::sync::atomic::Ordering::Acquire)
                == context_generation
                && let Some(cached) = cache.get_mut(uri)
                && cached.matches_document(source, version, context_generation)
            {
                cached.lint_diagnostics = Some(Arc::clone(&diagnostics));
            }
        }
        diagnostics.as_ref().clone()
    }

    pub(super) async fn document_matches(
        &self,
        uri: &Url,
        source: &str,
        version: Option<i32>,
    ) -> bool {
        let current_source = self.documents.read().await.get(uri).cloned();
        let current_version = self.document_versions.read().await.get(uri).copied();
        match current_source {
            Some(current) => current == source && current_version == version,
            None => version.is_none(),
        }
    }

    pub(super) async fn db_schema_for_uri(
        &self,
        uri: &Url,
    ) -> std::result::Result<Arc<tyrus_core::db::DbSchemaSnapshot>, String> {
        let root = self
            .project_root_for(uri)
            .await
            .ok_or_else(|| "project root is unavailable".to_string())?;
        let project = tyrus_core::project::load_project(&root)?;
        let config = project
            .database
            .ok_or_else(|| "configure `database` in tyrus.json".to_string())?;
        tyrus_core::db::DbSchemaCache::default().load_configured(&root, &config)
    }

    pub(super) async fn db_backend_for_uri(
        &self,
        uri: &Url,
    ) -> std::result::Result<tyrus_core::db::DatabaseBackend, String> {
        let root = self
            .project_root_for(uri)
            .await
            .ok_or_else(|| "project root is unavailable".to_string())?;
        let project = tyrus_core::project::load_project(&root)?;
        project
            .database
            .map(|config| config.backend)
            .ok_or_else(|| "configure `database` in tyrus.json".to_string())
    }

    pub(super) async fn analyze_document(
        &self,
        uri: &Url,
        source: &str,
    ) -> (
        DocumentAnalysis,
        HashMap<String, tyrus_core::ast::BehaviorInterfaceInfo>,
    ) {
        let Ok(permit) = Arc::clone(&self.analysis_semaphore).acquire_owned().await else {
            return (DocumentAnalysis::default(), HashMap::default());
        };
        let backend = self.clone();
        let uri = uri.clone();
        let source = source.to_string();
        let runtime = tokio::runtime::Handle::current();
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            runtime.block_on(backend.analyze_document_inner(&uri, &source))
        })
        .await
        .unwrap_or_else(|_| (DocumentAnalysis::default(), HashMap::default()))
    }

    async fn analyze_document_inner(
        &self,
        uri: &Url,
        source: &str,
    ) -> (
        DocumentAnalysis,
        HashMap<String, tyrus_core::ast::BehaviorInterfaceInfo>,
    ) {
        let env_schema = self.env_schema().await;
        let entry_point = is_entry_point_uri(uri);
        let db_backend = self.db_backend_for_uri(uri).await.ok();
        let (db_schema, db_schema_error) = match self.db_schema_for_uri(uri).await {
            Ok(snapshot) => (Some(snapshot), None),
            Err(error) => (None, Some(error)),
        };
        let parsed = tyrus_core::analysis::parse_for_analysis(source).ok();
        let initial_context = AnalyzeContext {
            entry_point,
            env_schema: env_schema.as_ref(),
            db_schema: db_schema.as_deref(),
            db_schema_error: db_schema_error.as_deref(),
            db_backend: db_backend.as_ref(),
            ..AnalyzeContext::default()
        };
        let mut analysis = if let Some((tokens, program)) = parsed.as_ref() {
            tyrus_core::analysis::analyze_parsed(
                source,
                tokens.clone(),
                program.clone(),
                initial_context,
            )
        } else {
            analyze_with_context(source, initial_context)
        };
        let (
            mut import_types,
            mut import_interfaces,
            import_behaviors,
            import_type_aliases,
            import_enums,
            import_throws,
            import_db_models,
            import_validators,
            import_targets,
            reachable_interfaces,
        ) = self
            .add_import_diagnostics(uri, source, db_backend.as_ref(), &mut analysis, 0)
            .await;
        register_implicit_db_error_fields(&import_db_models, &mut import_interfaces);
        let mut reachable_interfaces = reachable_interfaces;
        let has_automatic_model_timestamps = parsed.as_ref().is_some_and(|(_, program)| {
            program.items.iter().any(|item| {
                matches!(
                    item,
                    tyrus_core::ast::Item::InterfaceDecl {
                        db_model: Some(model),
                        ..
                    } if model.timestamps
                )
            })
        });
        if has_automatic_model_timestamps {
            import_types
                .entry("Instant".to_string())
                .or_insert_with(|| tyrus_core::ast::Type::Named("Instant".to_string()));
            import_interfaces
                .entry("Instant".to_string())
                .or_insert_with(tyrus_core::builtin_interfaces::instant_fields);
        }
        if import_db_models.values().any(|model| model.timestamps) {
            reachable_interfaces
                .entry("Instant".to_string())
                .or_insert_with(tyrus_core::builtin_interfaces::instant_fields);
        }
        let contextual_program = uri.to_file_path().ok().and_then(|path| {
            let (tokens, mut program) = parsed.clone()?;
            let Some(interfaces) =
                tyrus_core::module_loader::contextualize_http_controller(&path, &mut program)
                    .ok()?
            else {
                return None;
            };
            for (name, fields) in interfaces {
                import_types
                    .entry(name.clone())
                    .or_insert_with(|| tyrus_core::ast::Type::Named(name.clone()));
                import_interfaces.entry(name).or_insert(fields);
            }
            if let Some((ty, fields, _)) =
                tyrus_core::module_loader::native_export_info("tyrus:http", "HttpReply")
            {
                import_types.entry("HttpReply".to_string()).or_insert(ty);
                if let Some(fields) = fields {
                    import_interfaces
                        .entry("HttpReply".to_string())
                        .or_insert(fields);
                }
            }
            Some((tokens, program))
        });
        if !import_types.is_empty()
            || !import_interfaces.is_empty()
            || !import_behaviors.is_empty()
            || !import_type_aliases.is_empty()
            || !import_enums.is_empty()
            || !import_throws.is_empty()
            || !import_db_models.is_empty()
            || !import_validators.is_empty()
            || !import_targets.is_empty()
            || contextual_program.is_some()
        {
            let import_diagnostics = analysis
                .diagnostics
                .iter()
                .filter(|diagnostic| matches!(diagnostic.code.as_str(), "E0432" | "E0583"))
                .cloned()
                .collect::<Vec<_>>();
            let context = AnalyzeContext {
                import_types: Some(&import_types),
                import_targets: Some(&import_targets),
                entry_point,
                import_interfaces: Some(&import_interfaces),
                import_behaviors: Some(&import_behaviors),
                import_type_aliases: Some(&import_type_aliases),
                import_enums: Some(&import_enums),
                import_throws: Some(&import_throws),
                import_db_models: Some(&import_db_models),
                import_validators: Some(&import_validators),
                reachable_interfaces: Some(&reachable_interfaces),
                env_schema: env_schema.as_ref(),
                db_schema: db_schema.as_deref(),
                db_schema_error: db_schema_error.as_deref(),
                db_backend: db_backend.as_ref(),
            };
            analysis =
                if let Some((tokens, program)) = contextual_program.or_else(|| parsed.clone()) {
                    tyrus_core::analysis::analyze_parsed(source, tokens, program, context)
                } else {
                    analyze_with_context(source, context)
                };
            analysis.diagnostics.extend(import_diagnostics);
        }
        self.add_object_interface_match_hints(uri, source, &mut analysis)
            .await;
        (analysis, import_behaviors)
    }

    pub(super) async fn publish_analysis(&self, uri: Url, source: &str, version: Option<i32>) {
        let context_generation = self
            .context_generation
            .load(std::sync::atomic::Ordering::Acquire);
        let analysis = self.analysis_for(&uri, source).await;
        let current_version = self.document_versions.read().await.get(&uri).copied();
        if version.is_some_and(|version| Some(version) != current_version)
            || !self.document_matches(&uri, source, current_version).await
            || self
                .context_generation
                .load(std::sync::atomic::Ordering::Acquire)
                != context_generation
        {
            return;
        }
        let import_behaviors = self
            .import_behaviors_for(&uri, source)
            .await
            .map(|behaviors| behaviors.as_ref().clone())
            .unwrap_or_default();
        let mut diagnostics = analysis
            .diagnostics
            .iter()
            .filter(|diagnostic| !is_lint_owned_analysis_diagnostic(diagnostic))
            .map(|diagnostic| {
                let mut lsp_diagnostic = diagnostic_to_lsp(&uri, source, diagnostic);
                attach_import_alias_related_information(
                    &mut lsp_diagnostic,
                    &uri,
                    source,
                    diagnostic,
                );
                lsp_diagnostic
            })
            .collect::<Vec<_>>();
        let lint_config = self.lint_config_for(&uri).await;
        let lint_source = source.to_string();
        let lint_analysis = Arc::clone(&analysis);
        let Ok(permit) = Arc::clone(&self.analysis_semaphore).acquire_owned().await else {
            return;
        };
        let lint_diagnostics = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            Arc::new(tyrus_lint::lint_rules_source_with_analysis(
                &lint_source,
                &lint_analysis,
                &lint_config,
            ))
        })
        .await
        .unwrap_or_else(|_| Arc::new(Vec::new()));
        diagnostics.extend(
            lint_diagnostics
                .iter()
                .map(|diagnostic| lint_diagnostic_to_lsp(source, diagnostic)),
        );
        let current_version = self.document_versions.read().await.get(&uri).copied();
        if version.is_some_and(|version| Some(version) != current_version)
            || !self.document_matches(&uri, source, current_version).await
            || self
                .context_generation
                .load(std::sync::atomic::Ordering::Acquire)
                != context_generation
        {
            return;
        }
        let mut cache = self.analysis_cache.write().await;
        if self
            .context_generation
            .load(std::sync::atomic::Ordering::Acquire)
            != context_generation
        {
            return;
        }
        insert_cached_analysis(
            &mut cache,
            uri.clone(),
            CachedAnalysis {
                source: source.to_string(),
                version: current_version,
                context_generation,
                analysis,
                import_behaviors: Arc::new(import_behaviors),
                lint_diagnostics: Some(lint_diagnostics),
                semantic_tokens: None,
            },
        );
        drop(cache);
        self.published_diagnostics
            .write()
            .await
            .insert(uri.clone(), diagnostics.clone());
        self.client
            .publish_diagnostics(uri, diagnostics, version)
            .await;
    }

    pub(super) async fn lint_config_for(&self, uri: &Url) -> tyrus_lint::LintConfig {
        let directory = self.workspace_root.read().await.clone().or_else(|| {
            uri.to_file_path()
                .ok()
                .and_then(|path| path.parent().map(Path::to_path_buf))
        });
        let Some(directory) = directory else {
            return tyrus_lint::LintConfig::default();
        };
        let config_path = directory.join("tyrus-lint.json");
        let metadata = std::fs::metadata(&config_path).ok();
        let modified = metadata
            .as_ref()
            .and_then(|metadata| metadata.modified().ok());
        let len = metadata.as_ref().map_or(0, std::fs::Metadata::len);
        if let Some(config) = self
            .lint_config_cache
            .read()
            .ok()
            .as_ref()
            .and_then(|cache| cache.get(&config_path))
            .filter(|entry| entry.modified == modified && entry.len == len)
            .map(|entry| entry.config.clone())
        {
            return config;
        }
        let config = match tyrus_lint::LintConfig::load(&directory) {
            Ok(config) => config,
            Err(error) => {
                self.client
                    .log_message(
                        MessageType::WARNING,
                        format!("{error}; using default lint configuration"),
                    )
                    .await;
                tyrus_lint::LintConfig::default()
            }
        };
        if let Ok(mut cache) = self.lint_config_cache.write() {
            if cache.len() >= 32 {
                cache.clear();
            }
            cache.insert(
                config_path,
                LintConfigCacheEntry {
                    modified,
                    len,
                    config: config.clone(),
                },
            );
        }
        config
    }

    pub(super) async fn add_import_diagnostics(
        &self,
        uri: &Url,
        source_text: &str,
        db_backend: Option<&tyrus_core::db::DatabaseBackend>,
        analysis: &mut DocumentAnalysis,
        import_depth: usize,
    ) -> (
        HashMap<String, Type>,
        HashMap<String, Vec<Field>>,
        HashMap<String, tyrus_core::ast::BehaviorInterfaceInfo>,
        HashMap<String, Type>,
        HashMap<String, tyrus_core::ast::ResolvedEnum>,
        HashMap<String, Vec<Type>>,
        HashMap<String, tyrus_core::ast::DbModelMetadata>,
        HashMap<String, Type>,
        HashMap<String, String>,
        HashMap<String, Vec<Field>>,
    ) {
        let mut reachable_interfaces = HashMap::default();
        let mut import_types = HashMap::default();
        let mut import_interfaces = HashMap::default();
        let mut import_behaviors = HashMap::default();
        let mut import_type_aliases = HashMap::default();
        let mut import_enums = HashMap::default();
        let mut import_throws = HashMap::default();
        let mut import_db_models = HashMap::default();
        let mut import_validators = HashMap::default();
        let mut import_targets = HashMap::default();
        let Ok(document_path) = uri.to_file_path() else {
            return (
                import_types,
                import_interfaces,
                import_behaviors,
                import_type_aliases,
                import_enums,
                import_throws,
                import_db_models,
                import_validators,
                import_targets,
                reachable_interfaces,
            );
        };
        for import in analysis
            .symbols
            .iter()
            .filter(|symbol| symbol.kind == SymbolKind::Import)
        {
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
                if let Some(ty) = native_import_type(source, imported) {
                    if let Some(target) =
                        tyrus_core::module_loader::native_export_target(source, imported)
                    {
                        import_targets.insert(import.name.clone(), target);
                    }
                    let ty = if tyrus_core::module_loader::native_export_enum(source, imported)
                        .is_some()
                    {
                        Type::Named(import.name.clone())
                    } else {
                        ty
                    };
                    import_types.insert(import.name.clone(), ty);
                    if source == "tyrus:db" && imported == "db" {
                        for member in ["query"] {
                            let binding = tyrus_core::module_loader::namespace_member_binding(
                                &import.name,
                                member,
                            );
                            if let Some(member_ty) = native_import_type(source, member) {
                                import_types.insert(binding.clone(), member_ty);
                            }
                            if let Some(target) =
                                tyrus_core::module_loader::native_export_target(source, member)
                            {
                                import_targets.insert(binding, target);
                            }
                        }
                        if let Some((_, Some(fields), _)) =
                            tyrus_core::module_loader::native_export_info(source, "DbError")
                        {
                            import_interfaces.insert("DbError".to_string(), fields);
                        }
                    }
                    if let Some((_, interface_fields, type_alias)) =
                        tyrus_core::module_loader::native_export_info(source, imported)
                    {
                        if let Some(fields) = interface_fields {
                            import_interfaces.insert(import.name.clone(), fields.clone());
                            import_interfaces
                                .entry(imported.to_string())
                                .or_insert(fields);
                            if import.name != imported {
                                import_type_aliases
                                    .insert(import.name.clone(), Type::Named(imported.to_string()));
                            }
                        }
                        if let Some(alias) = type_alias {
                            import_type_aliases.insert(import.name.clone(), alias);
                        }
                    }
                    if let Some(behavior) =
                        tyrus_core::module_loader::native_export_behavior(source, imported)
                    {
                        import_behaviors.insert(import.name.clone(), behavior);
                    }
                    if let Some(enum_info) =
                        tyrus_core::module_loader::native_export_enum(source, imported)
                    {
                        import_enums.insert(import.name.clone(), enum_info);
                    }
                    if let Some((_, Some(fields), _)) =
                        tyrus_core::module_loader::native_export_info(source, imported)
                    {
                        import_interfaces.insert(import.name.clone(), fields);
                    }
                } else {
                    analysis.diagnostics.push(AnalysisDiagnostic {
                        code: "E0432".to_string(),
                        range: import_range.clone(),
                        severity: DiagnosticSeverity::Error,
                        message: format!("module `{source}` does not export `{imported}`"),
                        related: Vec::new(),
                        help: Vec::new(),
                    });
                }
                continue;
            }
            let alias_resolution = if source.starts_with('#') {
                tyrus_core::project::resolve_import_path(&document_path, source)
            } else {
                Ok(resolve_import_path(&document_path, source))
            };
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
            let Some(target_source) = self.source(&target_uri).await else {
                analysis.diagnostics.push(AnalysisDiagnostic {
                    code: "E0583".to_string(),
                    range: import_range.clone(),
                    severity: DiagnosticSeverity::Error,
                    message: format!("cannot resolve module `{source}`"),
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
            let mut transitive_interfaces = HashMap::default();
            let target_analysis = if import_depth < 32 {
                let mut dependency_analysis = self
                    .workspace_analysis_for(&target_uri, &target_source)
                    .await
                    .as_ref()
                    .clone();
                let (
                    dependency_types,
                    dependency_interfaces,
                    dependency_behaviors,
                    dependency_type_aliases,
                    dependency_enums,
                    dependency_throws,
                    dependency_db_models,
                    dependency_validators,
                    dependency_targets,
                    dependency_reachable_interfaces,
                ) = Box::pin(self.add_import_diagnostics(
                    &target_uri,
                    &target_source,
                    db_backend,
                    &mut dependency_analysis,
                    import_depth + 1,
                ))
                .await;
                transitive_interfaces.extend(dependency_interfaces.clone());
                transitive_interfaces.extend(dependency_reachable_interfaces.clone());
                tyrus_core::analysis::analyze_with_context(
                    &target_source,
                    tyrus_core::analysis::AnalyzeContext {
                        import_types: Some(&dependency_types),
                        import_targets: Some(&dependency_targets),
                        entry_point: false,
                        import_interfaces: Some(&dependency_interfaces),
                        import_behaviors: Some(&dependency_behaviors),
                        import_type_aliases: Some(&dependency_type_aliases),
                        import_enums: Some(&dependency_enums),
                        import_throws: Some(&dependency_throws),
                        import_db_models: Some(&dependency_db_models),
                        import_validators: Some(&dependency_validators),
                        reachable_interfaces: Some(&dependency_reachable_interfaces),
                        env_schema: None,
                        db_schema: None,
                        db_schema_error: None,
                        db_backend,
                    },
                )
            } else {
                tyrus_core::analysis::analyze_with_context(
                    &target_source,
                    tyrus_core::analysis::AnalyzeContext {
                        db_backend,
                        ..tyrus_core::analysis::AnalyzeContext::default()
                    },
                )
            };
            if let Some(target) = target_analysis
                .symbols
                .iter()
                .find(|symbol| symbol.exported && symbol.name == imported)
            {
                if target.kind == SymbolKind::Interface {
                    if let Some(Type::Object(fields)) = &target.semantic_type {
                        import_interfaces.insert(import.name.clone(), fields.clone());
                        import_types.insert(import.name.clone(), Type::Named(imported.to_string()));
                        tyrus_core::analysis::collect_reachable_interfaces(
                            std::slice::from_ref(fields),
                            &|name| {
                                transitive_interfaces
                                    .get(name)
                                    .cloned()
                                    .or_else(|| exported_interface_fields(&target_analysis, name))
                            },
                            &mut reachable_interfaces,
                        );
                    }
                } else if target.kind == SymbolKind::TypeAlias {
                    if let Some(ty) = &target.semantic_type {
                        import_type_aliases.insert(import.name.clone(), ty.clone());
                        import_types.insert(import.name.clone(), Type::Named(imported.to_string()));
                    }
                } else if let Some(ty) = &target.semantic_type {
                    import_types.insert(import.name.clone(), ty.clone());
                }
                if target.kind == SymbolKind::Interface {
                    if let Some(model) =
                        imported_db_model_metadata(&target_source, imported, db_backend)
                    {
                        import_db_models.insert(import.name.clone(), model);
                    }
                    if let Some(program) = Parser::from_source(&target_source)
                        .ok()
                        .and_then(|mut parser| parser.parse_program().ok())
                    {
                        if let Some(item) = program.items.iter().find(|item| {
                            matches!(item, Item::BehaviorInterfaceDecl { name, .. } if name == imported)
                        })
                        {
                            if let Some(behavior) =
                                tyrus_core::module_loader::behavior_interface_info(
                                    item,
                                    &program.items,
                                )
                            {
                                import_types.insert(
                                    import.name.clone(),
                                    Type::Named(imported.to_string()),
                                );
                                import_behaviors.insert(import.name.clone(), behavior);
                            }
                        }
                    }
                }
                if let Some(ty) = target.semantic_type.as_ref() {
                    let is_validator = Parser::from_source(&target_source)
                        .ok()
                        .and_then(|mut parser| parser.parse_program().ok())
                        .is_some_and(|program| {
                            program.items.iter().any(|item| matches!(
                                item,
                                Item::FnDecl { name, is_validator: true, .. } if name == imported
                            ))
                        });
                    if is_validator {
                        import_validators.insert(import.name.clone(), ty.clone());
                    }
                }
                if let Some(effects) = function_throws_from_source(&target_source, imported) {
                    if !effects.is_empty() {
                        import_throws.insert(import.name.clone(), effects);
                    }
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
        if import_db_models.values().any(|model| model.timestamps) {
            reachable_interfaces
                .entry("Instant".to_string())
                .or_insert_with(tyrus_core::builtin_interfaces::instant_fields);
        }
        (
            import_types,
            import_interfaces,
            import_behaviors,
            import_type_aliases,
            import_enums,
            import_throws,
            import_db_models,
            import_validators,
            import_targets,
            reachable_interfaces,
        )
    }

    pub(super) async fn exported_symbols(&self, for_file: Option<&Path>) -> Vec<IndexedExport> {
        let mut exports = native_exports();
        let Some(root) = self.workspace_root.read().await.clone() else {
            return exports;
        };
        let generation = self
            .workspace_index_generation
            .load(std::sync::atomic::Ordering::Acquire);
        let cached = self
            .workspace_exports_cache
            .read()
            .await
            .as_ref()
            .filter(|entry| entry.root == root && entry.generation == generation)
            .map(|entry| entry.exports.clone());
        let workspace_exports = if let Some(cached) = cached {
            cached
        } else {
            let Ok(permit) = Arc::clone(&self.workspace_index_semaphore)
                .acquire_owned()
                .await
            else {
                return exports;
            };
            let documents = self.documents.read().await.clone();
            let index_root = root.clone();
            let built = tokio::task::spawn_blocking(move || {
                let _permit = permit;
                let mut files = Vec::new();
                collect_tyrus_files(&index_root, &mut files);
                for uri in documents.keys() {
                    if let Ok(path) = uri.to_file_path() {
                        if !files.contains(&path) {
                            files.push(path);
                        }
                    }
                }
                let mut built = Vec::new();
                for path in files {
                    let Ok(uri) = Url::from_file_path(&path) else {
                        continue;
                    };
                    let source = documents
                        .get(&uri)
                        .cloned()
                        .or_else(|| fs::read_to_string(&path).ok());
                    let Some(source) = source else { continue };
                    let protected_names =
                        tyrus_core::module_loader::protected_export_names(&source);
                    for symbol in analyze(&source)
                        .symbols
                        .into_iter()
                        .filter(|symbol| symbol.exported)
                    {
                        built.push(IndexedExport {
                            is_protected: protected_names.contains(&symbol.name),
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
                built
            })
            .await
            .unwrap_or_default();
            if self
                .workspace_index_generation
                .load(std::sync::atomic::Ordering::Acquire)
                == generation
            {
                *self.workspace_exports_cache.write().await = Some(WorkspaceExportCacheEntry {
                    root: root.clone(),
                    generation,
                    exports: built.clone(),
                });
            }
            built
        };
        for mut export in workspace_exports {
            if !workspace_export_is_visible(&export, for_file) {
                continue;
            }
            export.is_protected = false;
            exports.push(export);
        }
        exports
    }

    async fn add_object_interface_match_hints(
        &self,
        uri: &Url,
        source: &str,
        analysis: &mut DocumentAnalysis,
    ) {
        let Ok(current_path) = uri.to_file_path() else {
            return;
        };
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
        let mut candidates = Vec::new();
        let Some(root) = self.workspace_root.read().await.clone() else {
            return candidates;
        };
        let documents = self.documents.read().await.clone();
        let mut files = Vec::new();
        collect_tyrus_files(&root, &mut files);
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
            if &uri == current_uri {
                continue;
            }
            let source = documents
                .get(&uri)
                .cloned()
                .or_else(|| fs::read_to_string(&path).ok());
            let Some(source) = source else { continue };
            let analysis = analyze(&source);
            for symbol in analysis
                .symbols
                .into_iter()
                .filter(|symbol| symbol.kind == SymbolKind::Interface)
            {
                let Some(Type::Object(fields)) = symbol.semantic_type else {
                    continue;
                };
                candidates.push(ObjectInterfaceCandidate {
                    name: symbol.name,
                    fields,
                    exported: symbol.exported,
                    uri: uri.clone(),
                });
            }
        }
        candidates
    }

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

    pub(super) async fn interface_markdown(
        &self,
        document_uri: &Url,
        symbol: &Symbol,
        source: &str,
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
        let (name, target_source, link, documentation) = if symbol.kind == SymbolKind::Import {
            let location = self.imported_definition(document_uri, symbol).await?;
            let target_source = self.source(&location.uri).await?;
            (
                symbol.imported_name.as_deref().unwrap_or(&symbol.name),
                target_source,
                format!("{}#L{}", location.uri, location.range.start.line + 1),
                None,
            )
        } else {
            (
                symbol.name.as_str(),
                source.to_string(),
                String::new(),
                symbol.documentation.clone(),
            )
        };
        if let Some(behavior) = Parser::from_source(&target_source)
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
        {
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

    pub(super) async fn imported_definition(
        &self,
        document_uri: &Url,
        symbol: &Symbol,
    ) -> Option<Location> {
        let source = symbol.import_source.as_deref()?;
        if source.starts_with("tyrus:") {
            return None;
        }
        let document = document_uri.to_file_path().ok()?;
        let target = resolve_import_path(&document, source)?;
        let target_uri = Url::from_file_path(&target).ok()?;
        let target_source = self.source(&target_uri).await?;
        let imported = symbol.imported_name.as_deref().unwrap_or(&symbol.name);
        let analysis = self.analysis_for(&target_uri, &target_source).await;
        let target_symbol = analysis
            .symbols
            .iter()
            .find(|candidate| candidate.exported && candidate.name == imported)?;
        Some(Location {
            uri: target_uri,
            range: byte_range_to_lsp(&target_source, target_symbol.declaration.clone()),
        })
    }

    pub(super) async fn project_root_for(&self, uri: &Url) -> Option<PathBuf> {
        if let Some(root) = self.project_roots.read().await.get(uri).cloned() {
            return Some(root);
        }
        if let Ok(path) = uri.to_file_path() {
            let root = nearest_project_root(&path)
                .or(self.workspace_root.read().await.clone())
                .or_else(|| path.parent().map(Path::to_path_buf));
            if let Some(root) = &root {
                let mut roots = self.project_roots.write().await;
                if roots.len() >= 512 {
                    roots.clear();
                }
                roots.insert(uri.clone(), root.clone());
            }
            return root;
        }
        self.workspace_root.read().await.clone()
    }

    pub(super) async fn resolve_symbol_target(
        &self,
        uri: &Url,
        symbol: &Symbol,
    ) -> Option<(Url, String)> {
        if symbol.kind == SymbolKind::Import {
            let source = symbol.import_source.as_deref()?;
            if source.starts_with("tyrus:") {
                return None;
            }
            let document = uri.to_file_path().ok()?;
            let target = resolve_import_path(&document, source)?;
            let target_uri = Url::from_file_path(target).ok()?;
            let exported = symbol
                .imported_name
                .clone()
                .unwrap_or_else(|| symbol.name.clone());
            return Some((target_uri, exported));
        }
        if symbol.exported {
            return Some((uri.clone(), symbol.name.clone()));
        }
        None
    }

    pub(super) async fn cross_file_occurrences(
        &self,
        defining_uri: &Url,
        exported_name: &str,
        rename: bool,
    ) -> Vec<(Url, Vec<std::ops::Range<usize>>)> {
        let Some(root) = self.project_root_for(defining_uri).await else {
            return Vec::new();
        };
        let mut paths = Vec::new();
        collect_tyrus_files(&root, &mut paths);
        let mut files = Vec::new();
        let mut analyses = HashMap::default();
        for path in paths {
            let Ok(file_uri) = Url::from_file_path(&path) else {
                continue;
            };
            if let Some(source) = self.source(&file_uri).await {
                let analysis = self.workspace_analysis_for(&file_uri, &source).await;
                analyses.insert(file_uri.clone(), analysis);
                files.push((file_uri, source));
            }
        }
        cross_file_occurrences_with_analyses(&files, &analyses, defining_uri, exported_name, rename)
    }

    pub(super) async fn workspace_analysis_for(
        &self,
        uri: &Url,
        source: &str,
    ) -> Arc<DocumentAnalysis> {
        if let Some(analysis) = self
            .workspace_analysis_cache
            .read()
            .await
            .get(uri)
            .filter(|(cached_source, _)| cached_source == source)
            .map(|(_, analysis)| Arc::clone(analysis))
        {
            return analysis;
        }
        let analysis = Arc::new(analyze(source));
        let mut cache = self.workspace_analysis_cache.write().await;
        if cache.len() >= 512 {
            cache.clear();
        }
        cache.insert(uri.clone(), (source.to_string(), Arc::clone(&analysis)));
        analysis
    }

    pub(super) async fn call_parameter_names(
        &self,
        document_uri: &Url,
        analysis: &DocumentAnalysis,
        callee: &str,
    ) -> Option<Vec<String>> {
        self.call_signature(document_uri, analysis, callee)
            .await
            .map(|signature| signature.parameters)
    }

    pub(super) async fn call_signature(
        &self,
        document_uri: &Url,
        analysis: &DocumentAnalysis,
        callee: &str,
    ) -> Option<CallSignature> {
        self.call_signature_with_receiver(document_uri, analysis, callee, None)
            .await
    }

    pub(super) async fn call_signature_with_receiver(
        &self,
        document_uri: &Url,
        analysis: &DocumentAnalysis,
        callee: &str,
        receiver: Option<&str>,
    ) -> Option<CallSignature> {
        if let Some(signature) = receiver
            .and_then(|receiver| receiver_semantic_type(analysis, receiver))
            .and_then(|ty| tasks_instance_call_signature(&ty, callee))
        {
            return Some(signature);
        }
        if let Some(signature) = receiver
            .and_then(|receiver| receiver_semantic_type(analysis, receiver))
            .and_then(|ty| automatic_data_call_signature(&ty, callee))
        {
            return Some(signature);
        }
        if let Some(signature) = receiver
            .and_then(|receiver| automatic_data_static_call_signature(analysis, receiver, callee))
        {
            return Some(signature);
        }
        if analysis.symbol_named(callee).is_none() {
            if let Some(signature) = global_builtin_call_signature(callee) {
                return Some(signature);
            }
        }
        if let Some(signature) = native_promise_call_signature(callee) {
            return Some(signature);
        }
        if let Some(signature) = native_crypto_call_signature(analysis, callee) {
            return Some(signature);
        }
        let symbol = analysis.symbol_named(callee)?;
        if symbol.kind != SymbolKind::Import {
            return (symbol.kind == SymbolKind::Function).then(|| CallSignature {
                parameters: parameter_names(symbol),
                detail: Some(symbol.ty.clone()),
            });
        }

        let imported = symbol.imported_name.as_deref().unwrap_or(&symbol.name);
        if let Some(parameters) = symbol
            .import_source
            .as_deref()
            .and_then(|module| native_parameter_names(module, imported))
        {
            return Some(CallSignature {
                parameters,
                detail: symbol
                    .import_source
                    .as_deref()
                    .and_then(|module| native_import_detail(module, imported))
                    .map(str::to_string),
            });
        }
        let location = self.imported_definition(document_uri, symbol).await?;
        let target_source = self.source(&location.uri).await?;
        analyze(&target_source)
            .symbol_named(imported)
            .filter(|target| target.kind == SymbolKind::Function)
            .map(|target| CallSignature {
                parameters: parameter_names(target),
                detail: Some(target.ty.clone()),
            })
    }
}

pub(super) fn global_builtin_call_signature(callee: &str) -> Option<CallSignature> {
    match callee {
        "parseDecimal" => Some(CallSignature {
            parameters: vec!["text".to_string()],
            detail: Some("(text: string) => decimal?".to_string()),
        }),
        "isNaN" => Some(CallSignature {
            parameters: vec!["value".to_string()],
            detail: Some("(value: f32 | f64 | f128) => boolean".to_string()),
        }),
        _ => None,
    }
}

pub(super) fn native_crypto_call_signature(
    analysis: &DocumentAnalysis,
    callee: &str,
) -> Option<CallSignature> {
    let (receiver, rest) = callee.split_once('.')?;
    let method = rest.rsplit_once('.').map_or(rest, |(_, method)| method);
    let symbol = analysis.symbol_named(receiver).filter(|symbol| {
        symbol.kind == SymbolKind::Import
            && matches!(
                symbol.import_source.as_deref(),
                Some("tyrus:crypto" | "tyrus:encoding")
            )
    })?;
    let module = symbol.import_source.as_deref()?;
    let imported = symbol.imported_name.as_deref().unwrap_or(&symbol.name);
    let namespace = if module == "tyrus:crypto" && callee.contains(".aes.") {
        "cipher.aes"
    } else {
        imported
    };
    let fields = if module == "tyrus:crypto" && namespace == "cipher.aes" {
        Some(tyrus_core::crypto::cipher_aes_namespace_fields())
    } else {
        tyrus_core::module_loader::native_export_info(module, imported)
            .and_then(|(_, fields, _)| fields)
    }?;
    let names = if module == "tyrus:encoding" {
        match namespace {
            "hex" => match method {
                "encode" => vec!["bytes"],
                "decode" => vec!["text"],
                _ => return None,
            },
            "base64" | "base64Url" | "base32" => match method {
                "encode" => vec!["bytes"],
                "decode" => vec!["text"],
                _ => return None,
            },
            "radix" => match method {
                "format" => vec!["value", "base"],
                "parseI64" | "parseU64" => vec!["text", "base"],
                _ => return None,
            },
            _ => match method {
                "encode" | "encodeLE" | "encodeBE" => vec!["text"],
                "decode" | "decodeLossy" | "decodeLE" | "decodeLELossy" | "decodeBE"
                | "decodeBELossy" => vec!["bytes"],
                _ => return None,
            },
        }
    } else {
        tyrus_core::crypto::crypto_method_parameter_names(namespace, method)?.to_vec()
    };
    let field = fields.into_iter().find(|field| field.name == method)?;
    Some(CallSignature {
        parameters: names.into_iter().map(str::to_string).collect(),
        detail: Some(field.ty.to_string()),
    })
}

fn receiver_semantic_type(analysis: &DocumentAnalysis, receiver: &str) -> Option<Type> {
    analysis
        .symbols
        .iter()
        .find(|symbol| symbol.name == receiver)
        .and_then(|symbol| symbol.semantic_type.clone())
}

pub(super) fn tasks_instance_call_signature(
    receiver: &Type,
    method: &str,
) -> Option<CallSignature> {
    if !is_tasks_native_type(receiver) {
        return None;
    }
    let detail = crate::completion::member_completion_items_for_type(receiver)?
        .into_iter()
        .find(|item| item.label == method)?
        .detail?;
    Some(CallSignature {
        parameters: signature_parameter_names(&detail),
        detail: Some(detail),
    })
}

pub(super) fn automatic_data_call_signature(
    receiver: &Type,
    method: &str,
) -> Option<CallSignature> {
    let Type::Named(name) = receiver else {
        return None;
    };
    let (parameters, detail) = match method {
        "copy" => (Vec::new(), format!("() => {name}")),
        "toString" => (Vec::new(), "() => string".to_string()),
        "toJson" => (
            vec!["options?: { pretty: boolean }".to_string()],
            "(options?: { pretty: boolean }) => string".to_string(),
        ),
        "equals" => (
            vec!["other".to_string()],
            format!("(other: {name}) => boolean"),
        ),
        _ => return None,
    };
    Some(CallSignature {
        parameters,
        detail: Some(detail),
    })
}

fn automatic_data_static_call_signature(
    analysis: &DocumentAnalysis,
    receiver: &str,
    method: &str,
) -> Option<CallSignature> {
    if method != "fromJson"
        || !analysis.symbols.iter().any(|symbol| {
            symbol.name == receiver
                && symbol.kind == SymbolKind::Interface
                && matches!(symbol.semantic_type, Some(Type::Object(_)))
        })
    {
        return None;
    }
    Some(CallSignature {
        parameters: vec!["text".to_string()],
        detail: Some(format!("(text: string) => Result<{receiver}, JsonError>")),
    })
}

fn is_tasks_native_type(ty: &Type) -> bool {
    match ty {
        Type::Apply { name, args } if args.len() == 1 => matches!(
            name.as_str(),
            "JoinHandle" | "Sender" | "Receiver" | "Mutex" | "RwLock"
        ),
        Type::Named(name) => name == "Semaphore",
        _ => false,
    }
}

pub(super) fn signature_parameter_names(detail: &str) -> Vec<String> {
    let Some(open) = detail.find('(') else {
        return Vec::new();
    };
    let Some(close) = detail[open..].find(')').map(|offset| open + offset) else {
        return Vec::new();
    };
    detail[open + 1..close]
        .split(',')
        .filter_map(|parameter| {
            let name = parameter
                .split(':')
                .next()
                .map(str::trim)
                .unwrap_or_default()
                .trim_end_matches('?');
            (!name.is_empty()).then(|| name.to_string())
        })
        .collect()
}

pub(super) fn native_promise_call_signature(callee: &str) -> Option<CallSignature> {
    let (parameters, detail) = match callee {
        "Promise.resolve" => (vec!["value"], "(value: T) => Promise<T>"),
        "Promise.reject" => (vec!["reason"], "(reason: Error) => Promise<unknown>"),
        "Promise.all" => (vec!["values"], "(values: Promise<T>[]) => Promise<T[]>"),
        "Promise.allSettled" => (
            vec!["values"],
            "(values: Promise<T>[]) => Promise<PromiseSettledResult<T>[]>",
        ),
        "Promise.any" | "Promise.race" => (vec!["values"], "(values: Promise<T>[]) => Promise<T>"),
        "Promise.withResolvers" => (Vec::new(), "() => PromiseWithResolvers<T>"),
        "then" => (
            vec!["onFulfilled"],
            "(onFulfilled: (value: T) => U | Promise<U>) => Promise<U>",
        ),
        "catch" => (
            vec!["onRejected"],
            "(onRejected: (reason: Error) => T | Promise<T>) => Promise<T>",
        ),
        "finally" => (
            vec!["onFinally"],
            "(onFinally: () => void | Promise<void>) => Promise<T>",
        ),
        _ => return None,
    };
    Some(CallSignature {
        parameters: parameters.into_iter().map(str::to_string).collect(),
        detail: Some(detail.to_string()),
    })
}

fn parameter_names(symbol: &Symbol) -> Vec<String> {
    symbol
        .parameters
        .iter()
        .map(|parameter| crate::completion::parameter_pattern_argument(&parameter.pattern))
        .collect()
}

pub(super) fn anonymous_object_binding_fields(
    source: &str,
    diagnostic: &AnalysisDiagnostic,
) -> Option<Vec<Field>> {
    let name = source.get(diagnostic.range.clone())?;
    let tokens = tyrus_core::lexer::lex(source).ok()?;
    let program = Parser::new(tokens).parse_program().ok()?;
    find_object_binding_fields_in_items(&program.items, name)
}

fn find_object_binding_fields_in_items(items: &[Item], name: &str) -> Option<Vec<Field>> {
    for item in items {
        match item {
            Item::Stmt(statement) => {
                if let Some(fields) = find_object_binding_fields_in_stmt(statement, name) {
                    return Some(fields);
                }
            }
            Item::FnDecl { body, .. } => {
                if let Some(fields) = find_object_binding_fields_in_stmts(body, name) {
                    return Some(fields);
                }
            }
            _ => {}
        }
    }
    None
}

fn find_object_binding_fields_in_stmts(statements: &[Stmt], name: &str) -> Option<Vec<Field>> {
    for statement in statements {
        if let Some(fields) = find_object_binding_fields_in_stmt(statement, name) {
            return Some(fields);
        }
    }
    None
}

fn find_object_binding_fields_in_stmt(statement: &Stmt, name: &str) -> Option<Vec<Field>> {
    match statement.kind() {
        StmtKind::VarDecl {
            name: binding,
            ty,
            value:
                Some(Expr {
                    kind: ExprKind::ObjectLit(fields),
                    ..
                }),
            ..
        } if binding == name && matches!(ty, Type::Infer) => infer_object_literal_fields(fields),
        StmtKind::While { body, .. }
        | StmtKind::DoWhile { body, .. }
        | StmtKind::ForOf { body, .. }
        | StmtKind::ForIn { body, .. }
        | StmtKind::For { body, .. } => find_object_binding_fields_in_stmts(body, name),
        StmtKind::TryCatch {
            try_body,
            catch_body,
            finally_body,
            ..
        } => find_object_binding_fields_in_stmts(try_body, name)
            .or_else(|| find_object_binding_fields_in_stmts(catch_body, name))
            .or_else(|| {
                finally_body
                    .as_deref()
                    .and_then(|body| find_object_binding_fields_in_stmts(body, name))
            }),
        StmtKind::Switch { cases, default, .. } => cases
            .iter()
            .find_map(|case| find_object_binding_fields_in_stmts(&case.body, name))
            .or_else(|| {
                default
                    .as_deref()
                    .and_then(|body| find_object_binding_fields_in_stmts(body, name))
            }),
        StmtKind::Match { arms, default, .. } => arms
            .iter()
            .find_map(|arm| find_object_binding_fields_in_stmts(&arm.body, name))
            .or_else(|| {
                default
                    .as_deref()
                    .and_then(|body| find_object_binding_fields_in_stmts(body, name))
            }),
        _ => None,
    }
}

fn infer_object_literal_fields(fields: &[(String, Expr)]) -> Option<Vec<Field>> {
    fields
        .iter()
        .map(|(name, value)| {
            infer_literal_type(value).map(|ty| Field {
                name: name.clone(),
                ty,
                readonly: false,
                optional: false,
                decorators: Vec::new(),
                span: Span::DUMMY,
            })
        })
        .collect()
}

fn infer_literal_type(expr: &Expr) -> Option<Type> {
    match expr.kind() {
        ExprKind::StrLit(_) | ExprKind::TemplateLit(_) => Some(Type::Str),
        ExprKind::RegexLit { .. } => Some(Type::Regex),
        ExprKind::BoolLit(_) => Some(Type::Bool),
        ExprKind::IntLit(value) => {
            if *value < i128::from(i32::MIN) || *value > i128::from(i32::MAX) {
                Some(Type::I64)
            } else {
                Some(Type::I32)
            }
        }
        ExprKind::FloatLit(_) => Some(Type::F64),
        ExprKind::ArrayLit(values) => {
            let mut inferred = values
                .iter()
                .filter_map(|value| match value {
                    Expr {
                        kind: ExprKind::Spread(_),
                        ..
                    } => None,
                    other => infer_literal_type(other),
                })
                .collect::<Vec<_>>();
            if inferred.is_empty() {
                return None;
            }
            let first = inferred.remove(0);
            inferred
                .iter()
                .all(|ty| ty == &first)
                .then(|| Type::Array(Box::new(first)))
        }
        _ => None,
    }
}

pub(super) fn exact_interface_match(expected_fields: &[Field], actual_fields: &[Field]) -> bool {
    expected_fields.len() == actual_fields.len()
        && expected_fields.iter().all(|expected| {
            !expected.optional
                && !expected.readonly
                && actual_fields
                    .iter()
                    .find(|actual| actual.name == expected.name)
                    .is_some_and(|actual| {
                        !actual.optional && !actual.readonly && actual.ty == expected.ty
                    })
        })
        && actual_fields.iter().all(|actual| {
            expected_fields
                .iter()
                .any(|expected| expected.name == actual.name)
        })
}

pub(super) fn object_interface_help(
    matches: &[&ObjectInterfaceCandidate],
    current_path: &Path,
) -> Option<String> {
    let exported = matches
        .iter()
        .copied()
        .filter(|candidate| candidate.exported)
        .collect::<Vec<_>>();
    if exported.len() == 1 {
        let candidate = exported[0];
        let module = import_source_for_export(Some(current_path), &candidate.uri)?;
        return Some(format!(
            "import `{{ {} }}` from `{}` or annotate the binding as `: {}`",
            candidate.name, module, candidate.name
        ));
    }
    if exported.len() > 1 {
        return Some(format!(
            "multiple exported interfaces match this object; add an explicit annotation such as `: {}`",
            exported[0].name
        ));
    }
    if matches.len() == 1 {
        let candidate = matches[0];
        return Some(format!(
            "interface `{}` in `{}` matches this object but is not exported; add `export` before the interface or annotate with a local interface",
            candidate.name,
            candidate.uri.path()
        ));
    }
    (!matches.is_empty()).then(|| {
        "multiple private interfaces match this object; export the intended interface and add an explicit annotation"
            .to_string()
    })
}

pub(super) fn env_file_missing_diagnostic(root: &Path, message: &str) -> Option<Diagnostic> {
    let config_path = root.join("tyrus.json");
    let source = fs::read_to_string(&config_path).ok()?;
    let key = source.find("\"envFile\"")?;
    let colon = source[key..].find(':')? + key;
    let value_start = source[colon + 1..].find('"')? + colon + 2;
    let value_end = source[value_start..].find('"')? + value_start;
    Some(Diagnostic {
        range: byte_range_to_lsp(&source, value_start..value_end),
        severity: Some(tower_lsp::lsp_types::DiagnosticSeverity::ERROR),
        source: Some("tyrus".to_string()),
        code: Some(NumberOrString::String("E3083".to_string())),
        message: message.to_string(),
        related_information: None,
        data: Some(serde_json::json!({
            "help": ["create the env file or update `security.envFile` in tyrus.json"],
        })),
        ..Diagnostic::default()
    })
}

pub(super) fn is_lint_owned_analysis_diagnostic(diagnostic: &AnalysisDiagnostic) -> bool {
    diagnostic.code == tyrus_core::definite_assignment::USE_BEFORE_ASSIGN
        || (diagnostic.code == tyrus_core::definite_assignment::NEVER_ASSIGNED
            && diagnostic
                .message
                .contains("declared but never assigned a value"))
}

fn exported_interface_fields(analysis: &DocumentAnalysis, name: &str) -> Option<Vec<Field>> {
    analysis
        .symbols
        .iter()
        .find(|symbol| symbol.kind == SymbolKind::Interface && symbol.name == name)
        .and_then(|symbol| match &symbol.semantic_type {
            Some(Type::Object(fields)) => Some(fields.clone()),
            _ => None,
        })
}

fn workspace_export_is_visible(export: &IndexedExport, for_file: Option<&Path>) -> bool {
    if !export.is_protected {
        return true;
    }
    let Some(importer) = for_file else {
        return true;
    };
    export.uri.to_file_path().is_ok_and(|declaring_module| {
        tyrus_core::module_loader::protect_scope_allows(importer, &declaring_module)
    })
}

#[cfg(test)]
mod tests {
    use super::{
        IndexedExport, automatic_data_call_signature, register_implicit_db_error_fields,
        workspace_export_is_visible,
    };
    use std::path::Path;
    use tower_lsp::lsp_types::Url;
    use tyrus_core::ast::{DbModelMetadata, Type};
    use tyrus_core::collections::HashMap;

    #[test]
    fn protected_workspace_exports_stay_within_their_declaring_folder() {
        let export = IndexedExport {
            name: "internalValue".to_string(),
            ty: "number".to_string(),
            parameters: Vec::new(),
            kind: tyrus_core::analysis::SymbolKind::Variable,
            uri: Url::from_file_path("/tmp/workspace/src/private/module.tyr").unwrap(),
            is_protected: true,
        };
        assert!(workspace_export_is_visible(
            &export,
            Some(Path::new("/tmp/workspace/src/private/consumer.tyr"))
        ));
        assert!(!workspace_export_is_visible(
            &export,
            Some(Path::new("/tmp/workspace/src/public/main.tyr"))
        ));
        assert!(workspace_export_is_visible(&export, None));
    }

    #[test]
    fn imported_orm_models_make_inferred_db_error_fields_available() {
        let model = DbModelMetadata {
            table: "users".to_string(),
            span: tyrus_core::span::Span::new(0, 0),
            timestamps: true,
            snake_case: false,
            fields: Vec::new(),
            relations: Vec::new(),
        };
        let mut imported_models = HashMap::default();
        imported_models.insert("User".to_string(), model);
        let mut interfaces = HashMap::default();

        register_implicit_db_error_fields(&imported_models, &mut interfaces);

        let fields = interfaces
            .get("DbError")
            .expect("ORM imports should expose inferred DbError fields");
        assert!(fields.iter().any(|field| field.name == "code"));
        assert!(fields.iter().any(|field| field.name == "message"));
    }

    #[test]
    fn files_without_orm_imports_do_not_receive_implicit_db_error_fields() {
        let mut interfaces = HashMap::default();

        register_implicit_db_error_fields(&HashMap::default(), &mut interfaces);

        assert!(!interfaces.contains_key("DbError"));
    }

    #[test]
    fn automatic_data_signatures_use_the_concrete_receiver_type() {
        let receiver = Type::Named("User".to_string());
        assert_eq!(
            automatic_data_call_signature(&receiver, "copy").and_then(|signature| signature.detail),
            Some("() => User".to_string())
        );
        assert_eq!(
            automatic_data_call_signature(&receiver, "equals")
                .and_then(|signature| signature.detail),
            Some("(other: User) => boolean".to_string())
        );
        assert_eq!(
            automatic_data_call_signature(&receiver, "toJson")
                .and_then(|signature| signature.detail),
            Some("(options?: { pretty: boolean }) => string".to_string())
        );
    }
}
