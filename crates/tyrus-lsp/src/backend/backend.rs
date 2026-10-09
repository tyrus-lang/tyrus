use super::*;
use tyrus_core::ast::ExprKind;
use tyrus_core::ast::StmtKind;
use tyrus_core::collections::HashMap;
use tyrus_core::doc_comments::DocComment;
use tyrus_core::span::Span;

#[path = "analyze_document.rs"]
mod analyze_document;
#[path = "imported_symbols.rs"]
mod imported_symbols;
use imported_symbols::imported_symbols_from_program;
#[path = "document_snapshot.rs"]
mod document_snapshot;

const MAX_CACHED_ANALYSES: usize = 256;
const MAX_CACHED_ANALYSIS_WEIGHT: usize = 128 * 1024 * 1024;
const MAX_CACHED_WORKSPACE_ANALYSIS_WEIGHT: usize = 64 * 1024 * 1024;
const MAX_CACHED_OCCURRENCES_WEIGHT: usize = 32 * 1024 * 1024;
const MAX_CACHED_OCCURRENCES_ENTRY_WEIGHT: usize = 64 * 1024;
const WORKSPACE_INDEX_CONCURRENCY: usize = 2;

fn estimated_occurrences_weight(occurrences: &[(Url, Vec<std::ops::Range<usize>>)]) -> usize {
    occurrences.iter().fold(0usize, |total, (uri, ranges)| {
        total.saturating_add(uri.as_str().len()).saturating_add(
            ranges
                .len()
                .saturating_mul(std::mem::size_of::<std::ops::Range<usize>>()),
        )
    })
}

pub(super) async fn acquire_cancellable_permit(
    semaphore: Arc<tokio::sync::Semaphore>,
    cancellation: Arc<CancellationSignal>,
) -> Option<tokio::sync::OwnedSemaphorePermit> {
    if cancellation.is_cancelled() {
        return None;
    }
    let permit = tokio::select! {
        biased;
        _ = cancellation.notify.notified() => return None,
        permit = semaphore.acquire_owned() => permit.ok()?,
    };
    (!cancellation.is_cancelled()).then_some(permit)
}

fn normalized_file_uri(path: &Path) -> Option<Url> {
    let normalized = path.canonicalize().unwrap_or_else(|_| {
        path.parent()
            .and_then(|parent| parent.canonicalize().ok())
            .zip(path.file_name())
            .map(|(parent, name)| parent.join(name))
            .unwrap_or_else(|| path.to_path_buf())
    });
    Url::from_file_path(normalized).ok()
}

fn estimated_analysis_weight(analysis: &CachedAnalysis, source_len: usize) -> usize {
    let inlay_weight = analysis.inlay_hints.values().fold(0usize, |total, hints| {
        hints.iter().fold(total, |total, hint| {
            let label_weight = match &hint.label {
                InlayHintLabel::String(label) => label.len(),
                InlayHintLabel::LabelParts(parts) => {
                    parts.iter().map(|part| part.value.len()).sum()
                }
            };
            total
                .saturating_add(std::mem::size_of::<InlayHint>())
                .saturating_add(label_weight)
        })
    });
    let semantic_weight = analysis.semantic_tokens.as_ref().map_or(0, |tokens| {
        tokens
            .len()
            .saturating_mul(std::mem::size_of::<SemanticToken>())
    });
    let call_parameter_weight =
        analysis
            .call_parameters
            .iter()
            .fold(0usize, |total, (callee, parameters)| {
                let parameter_weight = parameters
                    .as_ref()
                    .map_or(0, |parameters| parameters.iter().map(String::len).sum());
                total
                    .saturating_add(std::mem::size_of::<(String, Option<Vec<String>>)>())
                    .saturating_add(callee.len())
                    .saturating_add(parameter_weight)
            });
    source_len
        .saturating_mul(8)
        .saturating_add(inlay_weight)
        .saturating_add(semantic_weight)
        .saturating_add(call_parameter_weight)
        .max(1024)
}

pub(crate) fn enforce_analysis_cache_limits(
    documents: &mut std::collections::HashMap<Url, DocumentState>,
) {
    loop {
        let cached_count = documents
            .values()
            .filter(|document| document.analysis.is_some())
            .count();
        let weight = documents.values().fold(0usize, |total, document| {
            total.saturating_add(document.analysis.as_ref().map_or(0, |analysis| {
                estimated_analysis_weight(analysis, document.text.len())
            }))
        });
        if cached_count <= MAX_CACHED_ANALYSES && weight <= MAX_CACHED_ANALYSIS_WEIGHT {
            return;
        }
        let Some(document) = documents
            .values_mut()
            .find(|document| document.analysis.is_some())
        else {
            return;
        };
        document.analysis = None;
    }
}

fn insert_cached_analysis(
    documents: &mut std::collections::HashMap<Url, DocumentState>,
    uri: Url,
    source: &str,
    version: Option<i32>,
    analysis: CachedAnalysis,
) {
    let Some(document) = documents.get_mut(&uri) else {
        return;
    };
    if document.text != source || Some(document.version) != version {
        return;
    }
    if estimated_analysis_weight(&analysis, source.len()) > MAX_CACHED_ANALYSIS_WEIGHT {
        return;
    }
    document.analysis = Some(analysis);
    enforce_analysis_cache_limits(documents);
}

fn insert_cached_workspace_analysis(
    cache: &mut std::collections::HashMap<Url, (String, Arc<DocumentAnalysis>)>,
    uri: Url,
    source: &str,
    analysis: Arc<DocumentAnalysis>,
) {
    let entry_weight = source.len().saturating_mul(8).max(1024);
    if entry_weight > MAX_CACHED_WORKSPACE_ANALYSIS_WEIGHT {
        return;
    }
    cache.remove(&uri);
    let mut weight = cache.values().fold(0usize, |total, (source, _)| {
        total.saturating_add(source.len().saturating_mul(8).max(1024))
    });
    while cache.len() >= MAX_CACHED_ANALYSES
        || weight.saturating_add(entry_weight) > MAX_CACHED_WORKSPACE_ANALYSIS_WEIGHT
    {
        let Some(victim) = cache.keys().next().cloned() else {
            break;
        };
        if let Some((source, _)) = cache.remove(&victim) {
            weight = weight.saturating_sub(source.len().saturating_mul(8).max(1024));
        }
    }
    cache.insert(uri, (source.to_string(), analysis));
}

fn imported_db_model_metadata(
    program: &tyrus_core::ast::Program,
    name: &str,
    backend: Option<&tyrus_core::db::DatabaseBackend>,
) -> Option<tyrus_core::ast::DbModelMetadata> {
    let mut program = program.clone();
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

fn function_throws_from_program(
    program: &tyrus_core::ast::Program,
    name: &str,
) -> Option<Vec<Type>> {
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
    pub(super) workspace_max_files: usize,
    pub(super) workspace_max_depth: usize,
    pub(super) workspace_exclude_directories: HashSet<String>,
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
        let bounded_limit = |key: &str, default: usize, maximum: usize| {
            options
                .as_ref()
                .and_then(|options| options.get(key))
                .and_then(serde_json::Value::as_u64)
                .and_then(|value| usize::try_from(value).ok())
                .unwrap_or(default)
                .clamp(1, maximum)
        };
        let mut workspace_exclude_directories = IGNORED_WORKSPACE_DIRECTORIES
            .iter()
            .map(|directory| (*directory).to_string())
            .collect::<HashSet<_>>();
        if let Some(directories) = options
            .as_ref()
            .and_then(|options| options.get("workspaceExcludeDirectories"))
            .and_then(serde_json::Value::as_array)
        {
            workspace_exclude_directories.extend(directories.iter().filter_map(|directory| {
                let directory = directory.as_str()?.trim();
                (!directory.is_empty()
                    && directory.len() <= 128
                    && directory != "."
                    && directory != ".."
                    && !directory.contains('/')
                    && !directory.contains('\\'))
                .then(|| directory.to_string())
            }));
        }
        Self {
            format_enable: flag("formatEnable"),
            code_lens_quick_fixes_enable: flag("codeLensQuickFixesEnable"),
            diagnostic_debounce_ms: options
                .as_ref()
                .and_then(|options| options.get("diagnosticDebounceMs"))
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(120)
                .min(1_000),
            workspace_max_files: bounded_limit("workspaceMaxFiles", MAX_WORKSPACE_FILES, 100_000),
            workspace_max_depth: bounded_limit("workspaceMaxDepth", MAX_WORKSPACE_SCAN_DEPTH, 256),
            workspace_exclude_directories,
        }
    }
}

pub(super) struct InterfaceInfo {
    pub name: String,
    pub fields: Vec<Field>,
    pub link: String,
    pub documentation: Option<DocComment>,
}

#[derive(Clone)]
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
            workspace_analysis_cache: Arc::new(RwLock::new(std::collections::HashMap::new())),
            import_dependencies: Arc::new(RwLock::new(std::collections::HashMap::new())),
            workspace_definitions_cache: Arc::new(RwLock::new(std::collections::HashMap::new())),
            workspace_occurrences_cache: Arc::new(RwLock::new(std::collections::HashMap::new())),
            workspace_exports_cache: Arc::new(RwLock::new(None)),
            workspace_files_cache: Arc::new(RwLock::new(None)),
            workspace_index_generation: Arc::new(std::sync::atomic::AtomicU64::new(0)),
            workspace_index_semaphore: Arc::new(tokio::sync::Semaphore::new(
                WORKSPACE_INDEX_CONCURRENCY,
            )),
            workspace_scan_max_files: Arc::new(std::sync::atomic::AtomicUsize::new(
                MAX_WORKSPACE_FILES,
            )),
            workspace_scan_max_depth: Arc::new(std::sync::atomic::AtomicUsize::new(
                MAX_WORKSPACE_SCAN_DEPTH,
            )),
            workspace_scan_excluded_directories: Arc::new(RwLock::new(
                IGNORED_WORKSPACE_DIRECTORIES
                    .iter()
                    .map(|directory| (*directory).to_string())
                    .collect(),
            )),
            analysis_inflight: Arc::new(RwLock::new(std::collections::HashMap::new())),
            analysis_cancellation: Arc::new(RwLock::new(std::collections::HashMap::new())),
            diagnostic_cancellation: Arc::new(RwLock::new(std::collections::HashMap::new())),
            pending_diagnostics: Arc::new(RwLock::new(std::collections::HashMap::new())),
            diagnostic_task_semaphore: Arc::new(tokio::sync::Semaphore::new(
                MAX_PENDING_DIAGNOSTIC_TASKS,
            )),
            context_generation: Arc::new(std::sync::atomic::AtomicU64::new(0)),
            analysis_semaphore: Arc::new(tokio::sync::Semaphore::new(ANALYSIS_WORKER_LIMIT)),
            background_analysis_semaphore: Arc::new(tokio::sync::Semaphore::new(
                BACKGROUND_ANALYSIS_WORKER_LIMIT,
            )),
            diagnostic_debounce_ms: Arc::new(std::sync::atomic::AtomicU64::new(120)),
            formatting_semaphore: Arc::new(tokio::sync::Semaphore::new(2)),
            quick_fix_semaphore: Arc::new(tokio::sync::Semaphore::new(2)),
            format_config_cache: Arc::new(std::sync::RwLock::new(std::collections::HashMap::new())),
            lint_config_cache: Arc::new(std::sync::RwLock::new(std::collections::HashMap::new())),
            import_map_cache: Arc::new(std::sync::RwLock::new(std::collections::HashMap::new())),
            project_database_config_cache: Arc::new(std::sync::RwLock::new(
                std::collections::HashMap::new(),
            )),
            schema_file_watchers: Arc::new(tokio::sync::Mutex::new(
                std::collections::HashMap::new(),
            )),
            db_schema_cache: Arc::new(std::sync::Mutex::new(
                tyrus_core::db::DbSchemaCache::default(),
            )),
            db_schema_semaphore: Arc::new(tokio::sync::Semaphore::new(2)),
            project_io_semaphore: Arc::new(tokio::sync::Semaphore::new(2)),
            workspace_root: Arc::new(RwLock::new(None)),
            project_roots: Arc::new(RwLock::new(std::collections::HashMap::new())),
            watched_files_dynamic_registration: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            env_state: Arc::new(RwLock::new(None)),
            env_config: Arc::new(RwLock::new(None)),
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
        for (uri, document) in documents {
            if !is_tyrus_uri(&uri) {
                continue;
            }
            self.publish_analysis(uri, &document.text, Some(document.version))
                .await;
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
        if let Some(document) = self.documents.read().await.get(uri) {
            return Some(document.text.clone());
        }
        fs::read_to_string(uri.to_file_path().ok()?).ok()
    }

    pub(super) async fn invalidate_analysis_cache(&self) {
        self.context_generation
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        let mut cancellation = self.analysis_cancellation.write().await;
        for token in cancellation.values() {
            token.cancel();
        }
        cancellation.clear();
        drop(cancellation);
        let mut cancellation = self.diagnostic_cancellation.write().await;
        for token in cancellation.values() {
            token.cancel();
        }
        cancellation.clear();
        drop(cancellation);
        for document in self.documents.write().await.values_mut() {
            document.analysis = None;
        }
    }

    pub(super) async fn cancel_document_analysis(&self, uri: &Url) {
        if let Some(token) = self.analysis_cancellation.write().await.remove(uri) {
            token.cancel();
        }
        if let Some(token) = self.diagnostic_cancellation.write().await.remove(uri) {
            token.cancel();
        }
    }

    pub(super) async fn invalidate_workspace_index(&self) {
        self.workspace_index_generation
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        *self.workspace_exports_cache.write().await = None;
        self.workspace_definitions_cache.write().await.clear();
        *self.workspace_files_cache.write().await = None;
        self.workspace_occurrences_cache.write().await.clear();
    }

    pub(super) async fn invalidate_workspace_content_index(&self) {
        let generation = self
            .workspace_index_generation
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel)
            + 1;
        *self.workspace_exports_cache.write().await = None;
        self.workspace_definitions_cache.write().await.clear();
        self.workspace_occurrences_cache.write().await.clear();
        let mut files_cache = self.workspace_files_cache.write().await;
        keep_workspace_files_cache_current(&mut files_cache, generation);
    }

    async fn workspace_files(&self, root: &Path, generation: u64) -> Vec<PathBuf> {
        let files_started = std::time::Instant::now();
        let cached = self
            .workspace_files_cache
            .read()
            .await
            .as_ref()
            .filter(|entry| entry.root == root && entry.generation == generation)
            .map(|entry| entry.files.clone());
        let (mut files, mut truncated) = if let Some(files) = cached {
            trace_lsp_event("workspace_files_cache_hit");
            (files, false)
        } else {
            let Ok(permit) = Arc::clone(&self.workspace_index_semaphore)
                .acquire_owned()
                .await
            else {
                return Vec::new();
            };
            let root_path = root.to_path_buf();
            let scan_root = root_path.clone();
            let max_files = self
                .workspace_scan_max_files
                .load(std::sync::atomic::Ordering::Acquire);
            let max_depth = self
                .workspace_scan_max_depth
                .load(std::sync::atomic::Ordering::Acquire);
            let excluded_directories = self
                .workspace_scan_excluded_directories
                .read()
                .await
                .clone();
            let (files, truncated) = tokio::task::spawn_blocking(move || {
                let _permit = permit;
                let mut files = Vec::new();
                let truncated = collect_tyrus_files_with_options(
                    &scan_root,
                    &mut files,
                    max_files,
                    max_depth,
                    &excluded_directories,
                    0,
                );
                (files, truncated)
            })
            .await
            .unwrap_or_default();
            let mut cache = self.workspace_files_cache.write().await;
            if self
                .workspace_index_generation
                .load(std::sync::atomic::Ordering::Acquire)
                == generation
            {
                *cache = Some(WorkspaceFilesCacheEntry {
                    root: root_path,
                    generation,
                    files: files.clone(),
                });
            }
            trace_lsp_stage("workspace_files_build", files_started);
            (files, truncated)
        };
        let open_paths = self
            .documents
            .read()
            .await
            .keys()
            .filter_map(|uri| uri.to_file_path().ok())
            .collect::<Vec<_>>();
        let mut open_paths = open_paths;
        open_paths.sort();
        let mut seen_paths = files.iter().cloned().collect::<HashSet<_>>();
        let max_files = self
            .workspace_scan_max_files
            .load(std::sync::atomic::Ordering::Acquire);
        for path in open_paths {
            if !seen_paths.insert(path.clone()) {
                continue;
            }
            if files.len() >= max_files {
                truncated = true;
                break;
            }
            files.push(path);
        }
        if truncated {
            self.client
                .log_message(
                    MessageType::WARNING,
                    format!(
                        "Workspace indexing reached its limit of {} Tyr files or depth {}; some workspace-wide results may omit files.",
                        self.workspace_scan_max_files.load(std::sync::atomic::Ordering::Acquire),
                        self.workspace_scan_max_depth.load(std::sync::atomic::Ordering::Acquire)
                    ),
                )
                .await;
        }
        files
    }

    pub(super) async fn document_version(&self, uri: &Url) -> Option<i32> {
        let lock_started = std::time::Instant::now();
        let documents = self.documents.read().await;
        trace_lsp_stage("document_version_lock_wait", lock_started);
        let lock_hold_started = std::time::Instant::now();
        let version = documents.get(uri).map(|document| document.version);
        drop(documents);
        trace_lsp_stage("document_version_lock_hold", lock_hold_started);
        version
    }

    pub(super) async fn remove_import_dependencies(&self, importer: &Url) {
        let mut dependencies = self.import_dependencies.write().await;
        dependencies.retain(|_, dependents| {
            dependents.remove(importer);
            !dependents.is_empty()
        });
    }

    pub(super) async fn update_import_dependencies(
        &self,
        importer: &Url,
        analysis: &DocumentAnalysis,
    ) {
        let Ok(importer_path) = importer.to_file_path() else {
            return;
        };
        let targets = analysis
            .symbols
            .iter()
            .filter(|symbol| symbol.kind == SymbolKind::Import)
            .filter_map(|symbol| symbol.import_source.as_deref())
            .filter_map(|source| resolve_import_path(&importer_path, source))
            .filter_map(|path| normalized_file_uri(&path))
            .collect::<HashSet<_>>();
        self.remove_import_dependencies(importer).await;
        let mut dependencies = self.import_dependencies.write().await;
        for target in targets {
            dependencies
                .entry(target)
                .or_default()
                .insert(importer.clone());
        }
    }

    pub(super) async fn import_dependents(&self, changed: &[Url]) -> HashSet<Url> {
        let dependencies = self.import_dependencies.read().await;
        changed
            .iter()
            .filter_map(|uri| {
                uri.to_file_path()
                    .ok()
                    .and_then(|path| normalized_file_uri(&path))
            })
            .filter_map(|target| dependencies.get(&target))
            .flat_map(|dependents| dependents.iter().cloned())
            .collect()
    }

    pub(super) async fn analysis_for(&self, uri: &Url, source: &str) -> Arc<DocumentAnalysis> {
        let analysis_started = std::time::Instant::now();
        let version = self.document_version(uri).await;
        let context_generation = self
            .context_generation
            .load(std::sync::atomic::Ordering::Acquire);
        let analysis_cache_lock_started = std::time::Instant::now();
        let documents = self.documents.read().await;
        trace_lsp_stage("analysis_cache_lock_wait", analysis_cache_lock_started);
        let analysis_cache_lock_hold_started = std::time::Instant::now();
        let cached = documents
            .get(uri)
            .and_then(|document| document.cached_analysis(source, version, context_generation))
            .cloned();
        drop(documents);
        trace_lsp_stage("analysis_cache_lock_hold", analysis_cache_lock_hold_started);
        if let Some(cached) = cached
            && self.document_matches(uri, source, version).await
            && self
                .context_generation
                .load(std::sync::atomic::Ordering::Acquire)
                == context_generation
        {
            trace_lsp_stage("analysis_cache_hit", analysis_started);
            return Arc::clone(&cached.analysis);
        }
        let key = (uri.clone(), version, context_generation, source.to_string());
        let inflight_lock_started = std::time::Instant::now();
        let (inflight, registered) = {
            let mut tasks = self.analysis_inflight.write().await;
            tasks.retain(|_, cell| cell.get().is_none());
            if let Some(cell) = tasks.get(&key) {
                (Arc::clone(cell), true)
            } else {
                let cell = Arc::new(tokio::sync::OnceCell::new());
                let registered = tasks.len() < 256;
                if registered {
                    tasks.insert(key.clone(), Arc::clone(&cell));
                }
                (cell, registered)
            }
        };
        trace_lsp_stage("analysis_inflight_lock_wait", inflight_lock_started);
        let analysis = inflight
            .get_or_init(|| async {
                trace_lsp_event("analysis_computation");
                let cancellation = Arc::new(CancellationSignal::new());
                let mut cancellation_on_drop = CancellationOnDrop::new(Arc::clone(&cancellation));
                if let Some(previous) = self
                    .analysis_cancellation
                    .write()
                    .await
                    .insert(uri.clone(), Arc::clone(&cancellation))
                {
                    previous.cancel();
                }
                let (analysis, import_behaviors) = self
                    .analyze_document(
                        uri,
                        source,
                        version,
                        context_generation,
                        Arc::clone(&cancellation),
                    )
                    .await;
                let mut running = self.analysis_cancellation.write().await;
                if running
                    .get(uri)
                    .is_some_and(|current| Arc::ptr_eq(current, &cancellation))
                {
                    running.remove(uri);
                }
                drop(running);
                trace_lsp_stage("semantic_analysis", analysis_started);
                let analysis = Arc::new(analysis);
                if self.document_matches(uri, source, version).await
                    && self
                        .context_generation
                        .load(std::sync::atomic::Ordering::Acquire)
                        == context_generation
                {
                    self.update_import_dependencies(uri, &analysis).await;
                    let mut cache = self.documents.write().await;
                    if self
                        .context_generation
                        .load(std::sync::atomic::Ordering::Acquire)
                        == context_generation
                    {
                        insert_cached_analysis(
                            &mut cache,
                            uri.clone(),
                            source,
                            version,
                            CachedAnalysis {
                                context_generation,
                                analysis: Arc::clone(&analysis),
                                line_index: Arc::new(LineIndex::new(source)),
                                import_behaviors: Arc::new(import_behaviors),
                                lint_diagnostics: None,
                                semantic_tokens: None,
                                call_parameters: std::collections::HashMap::new(),
                                inlay_hints: std::collections::HashMap::new(),
                            },
                        );
                    }
                }
                cancellation_on_drop.disarm();
                analysis
            })
            .await
            .clone();
        if registered {
            let mut tasks = self.analysis_inflight.write().await;
            if tasks
                .get(&key)
                .is_some_and(|current| Arc::ptr_eq(current, &inflight))
            {
                tasks.remove(&key);
            }
        }
        analysis
    }

    pub(super) async fn line_index_for(&self, uri: &Url, source: &str) -> Arc<LineIndex> {
        let version = self.document_version(uri).await;
        let context_generation = self
            .context_generation
            .load(std::sync::atomic::Ordering::Acquire);
        let cached = self
            .documents
            .read()
            .await
            .get(uri)
            .and_then(|document| document.cached_analysis(source, version, context_generation))
            .map(|cached| Arc::clone(&cached.line_index));
        if let Some(cached) = cached
            && self.document_matches(uri, source, version).await
            && self
                .context_generation
                .load(std::sync::atomic::Ordering::Acquire)
                == context_generation
        {
            return cached;
        }
        Arc::new(LineIndex::new(source))
    }

    pub(super) async fn import_behaviors_for(
        &self,
        uri: &Url,
        source: &str,
    ) -> Option<Arc<HashMap<String, tyrus_core::ast::BehaviorInterfaceInfo>>> {
        let version = self.document_version(uri).await;
        let context_generation = self
            .context_generation
            .load(std::sync::atomic::Ordering::Acquire);
        let behaviors = self
            .documents
            .read()
            .await
            .get(uri)
            .and_then(|document| document.cached_analysis(source, version, context_generation))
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
        let version = self.document_version(uri).await;
        let context_generation = self
            .context_generation
            .load(std::sync::atomic::Ordering::Acquire);
        let cached = self
            .documents
            .read()
            .await
            .get(uri)
            .and_then(|document| document.cached_analysis(source, version, context_generation))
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
        let version = self.document_version(uri).await;
        let context_generation = self
            .context_generation
            .load(std::sync::atomic::Ordering::Acquire);
        let tokens = self
            .documents
            .read()
            .await
            .get(uri)
            .and_then(|document| document.cached_analysis(source, version, context_generation))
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
        let version = self.document_version(uri).await;
        let context_generation = self
            .context_generation
            .load(std::sync::atomic::Ordering::Acquire);
        if !self.document_matches(uri, source, version).await {
            return;
        }
        let mut cache = self.documents.write().await;
        if self
            .context_generation
            .load(std::sync::atomic::Ordering::Acquire)
            == context_generation
            && let Some(cached) = cache.get_mut(uri).and_then(|document| {
                document.cached_analysis_mut(source, version, context_generation)
            })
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
            trace_lsp_event("lint_cache_hit");
            return cached.as_ref().clone();
        }
        trace_lsp_event("lint_computation");
        let context_generation = self
            .context_generation
            .load(std::sync::atomic::Ordering::Acquire);
        let analysis = self.analysis_for(uri, source).await;
        let config = self.lint_config_for(uri).await;
        let diagnostics = Arc::new(tyrus_lint::lint_rules_source_with_analysis(
            source, &analysis, &config,
        ));
        let version = self.document_version(uri).await;
        if self.document_matches(uri, source, version).await {
            let mut cache = self.documents.write().await;
            if self
                .context_generation
                .load(std::sync::atomic::Ordering::Acquire)
                == context_generation
                && let Some(cached) = cache.get_mut(uri).and_then(|document| {
                    document.cached_analysis_mut(source, version, context_generation)
                })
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
        document_snapshot::document_matches(self, uri, source, version).await
    }

    pub(super) async fn current_document_matches(&self, uri: &Url, source: &str) -> bool {
        let version = self.document_version(uri).await;
        self.document_matches(uri, source, version).await
    }

    pub(super) async fn db_schema_for_uri(
        &self,
        uri: &Url,
    ) -> std::result::Result<Arc<tyrus_core::db::DbSchemaSnapshot>, String> {
        let schema_started = std::time::Instant::now();
        let root = self
            .project_root_for(uri)
            .await
            .ok_or_else(|| "project root is unavailable".to_string())?;
        let config = self
            .project_database_config_for_root(&root)
            .await?
            .ok_or_else(|| "configure `database` in tyrus.json".to_string())?;
        let Ok(permit) = Arc::clone(&self.db_schema_semaphore).acquire_owned().await else {
            return Err("database schema worker is unavailable".to_string());
        };
        let cache = Arc::clone(&self.db_schema_cache);
        let result = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            cache
                .lock()
                .map_err(|_| "database schema cache is unavailable".to_string())?
                .load_configured(&root, &config)
        })
        .await
        .map_err(|_| "database schema worker failed".to_string())?;
        trace_lsp_stage("database_schema_cache", schema_started);
        result
    }

    pub(super) async fn db_backend_for_uri(
        &self,
        uri: &Url,
    ) -> std::result::Result<tyrus_core::db::DatabaseBackend, String> {
        let root = self
            .project_root_for(uri)
            .await
            .ok_or_else(|| "project root is unavailable".to_string())?;
        self.project_database_config_for_root(&root)
            .await?
            .map(|config| config.backend)
            .ok_or_else(|| "configure `database` in tyrus.json".to_string())
    }

    async fn project_database_config_for_root(
        &self,
        root: &Path,
    ) -> std::result::Result<Option<tyrus_core::db::DatabaseConfig>, String> {
        let config_started = std::time::Instant::now();
        let config_path = root.join("tyrus.json");
        let metadata = tokio::fs::metadata(&config_path).await.ok();
        let modified = metadata
            .as_ref()
            .and_then(|metadata| metadata.modified().ok());
        let len = metadata.as_ref().map_or(0, std::fs::Metadata::len);
        let cached_config = self
            .project_database_config_cache
            .read()
            .ok()
            .as_ref()
            .and_then(|cache| cache.get(root))
            .filter(|entry| entry.modified == modified && entry.len == len)
            .map(|entry| entry.config.clone());
        if let Some(config) = cached_config {
            trace_lsp_stage("project_database_config_cache", config_started);
            self.configure_schema_file_watcher(root, config.as_ref().ok().and_then(Option::as_ref))
                .await;
            return config;
        }
        let config_load_started = std::time::Instant::now();
        let Ok(permit) = Arc::clone(&self.project_io_semaphore).acquire_owned().await else {
            return Err("project configuration worker is unavailable".to_string());
        };
        let root = root.to_path_buf();
        let root_for_load = root.clone();
        let root_for_cache = root.clone();
        let config_cache = Arc::clone(&self.project_database_config_cache);
        let config = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            let config =
                tyrus_core::project::load_project(&root_for_load).map(|project| project.database);
            if let Ok(mut cache) = config_cache.write() {
                if cache.len() >= 32 {
                    cache.clear();
                }
                cache.insert(
                    root_for_cache,
                    ProjectDatabaseConfigCacheEntry {
                        modified,
                        len,
                        config: config.clone(),
                    },
                );
            }
            config
        })
        .await
        .map_err(|_| "project configuration worker failed".to_string())?;
        trace_lsp_stage("project_database_config_load", config_load_started);
        trace_lsp_stage("project_database_config_cache", config_started);
        self.configure_schema_file_watcher(&root, config.as_ref().ok().and_then(Option::as_ref))
            .await;
        config
    }

    async fn configure_schema_file_watcher(
        &self,
        root: &Path,
        config: Option<&tyrus_core::db::DatabaseConfig>,
    ) {
        if !self
            .watched_files_dynamic_registration
            .load(std::sync::atomic::Ordering::Acquire)
        {
            return;
        }
        let root = root.to_path_buf();
        let Some(root_uri) = Url::from_directory_path(&root).ok() else {
            return;
        };
        let next_schema = config.map(|config| config.schema.clone());
        let next_path = next_schema.as_ref().map(|schema| root.join(schema));
        let (previous, next) = {
            let mut watchers = self.schema_file_watchers.lock().await;
            let current = watchers.get(&root).cloned();
            if current.as_ref().map(|(path, _)| path) == next_path.as_ref() {
                return;
            }
            let mut previous = watchers.remove(&root).into_iter().collect::<Vec<_>>();
            let next = next_schema.zip(next_path).map(|(schema, path)| {
                if watchers.len() >= MAX_SCHEMA_FILE_WATCHERS
                    && let Some(evicted_root) = watchers.keys().next().cloned()
                    && let Some(evicted) = watchers.remove(&evicted_root)
                {
                    previous.push(evicted);
                }
                let registration_id = format!(
                    "tyrus.database-schema.{}",
                    NEXT_SCHEMA_WATCHER_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
                );
                watchers.insert(root.clone(), (path, registration_id.clone()));
                (schema, registration_id)
            });
            (previous, next)
        };
        let client = self.client.clone();
        let watchers = Arc::clone(&self.schema_file_watchers);
        tokio::spawn(async move {
            for (_, registration_id) in previous {
                let _ = client
                    .unregister_capability(vec![Unregistration {
                        id: registration_id,
                        method: "workspace/didChangeWatchedFiles".to_string(),
                    }])
                    .await;
            }
            let Some((schema, registration_id)) = next else {
                return;
            };
            let registration = Registration {
                id: registration_id.clone(),
                method: "workspace/didChangeWatchedFiles".to_string(),
                register_options: serde_json::to_value(DidChangeWatchedFilesRegistrationOptions {
                    watchers: vec![FileSystemWatcher {
                        glob_pattern: GlobPattern::Relative(RelativePattern {
                            base_uri: OneOf::Right(root_uri),
                            pattern: schema.replace('\\', "/"),
                        }),
                        kind: Some(WatchKind::Create | WatchKind::Change | WatchKind::Delete),
                    }],
                })
                .ok(),
            };
            if let Err(error) = client.register_capability(vec![registration]).await {
                let mut watchers = watchers.lock().await;
                if watchers
                    .get(&root)
                    .is_some_and(|(_, current_id)| current_id == &registration_id)
                {
                    watchers.remove(&root);
                }
                drop(watchers);
                client
                    .log_message(
                        MessageType::WARNING,
                        format!("Could not register database schema watcher: {error}"),
                    )
                    .await;
            } else {
                let is_current = watchers
                    .lock()
                    .await
                    .get(&root)
                    .is_some_and(|(_, current_id)| current_id == &registration_id);
                if !is_current {
                    let _ = client
                        .unregister_capability(vec![Unregistration {
                            id: registration_id,
                            method: "workspace/didChangeWatchedFiles".to_string(),
                        }])
                        .await;
                }
            }
        });
    }

    async fn import_map_for_root(
        &self,
        root: &Path,
    ) -> std::result::Result<tyrus_core::project::ImportMap, String> {
        let import_map_started = std::time::Instant::now();
        let config_path = root.join("tyrus.json");
        let metadata = tokio::fs::metadata(&config_path).await.ok();
        let modified = metadata
            .as_ref()
            .and_then(|metadata| metadata.modified().ok());
        let len = metadata.as_ref().map_or(0, std::fs::Metadata::len);
        if let Some(import_map) = self
            .import_map_cache
            .read()
            .ok()
            .as_ref()
            .and_then(|cache| cache.get(root))
            .filter(|entry| entry.modified == modified && entry.len == len)
            .map(|entry| entry.import_map.clone())
        {
            trace_lsp_stage("import_map_cache", import_map_started);
            return import_map;
        }
        let import_map_load_started = std::time::Instant::now();
        let Ok(permit) = Arc::clone(&self.project_io_semaphore).acquire_owned().await else {
            return Err("project import map worker is unavailable".to_string());
        };
        let root = root.to_path_buf();
        let import_map_cache = Arc::clone(&self.import_map_cache);
        let import_map = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            let import_map = tyrus_core::project::ImportMap::load(&root);
            if let Ok(mut cache) = import_map_cache.write() {
                if cache.len() >= 32 {
                    cache.clear();
                }
                cache.insert(
                    root,
                    ImportMapCacheEntry {
                        modified,
                        len,
                        import_map: import_map.clone(),
                    },
                );
            }
            import_map
        })
        .await
        .map_err(|_| "project import map worker failed".to_string())?;
        trace_lsp_stage("import_map_load", import_map_load_started);
        trace_lsp_stage("import_map_cache", import_map_started);
        import_map
    }

    pub(super) async fn publish_analysis(&self, uri: Url, source: &str, version: Option<i32>) {
        let publication_started = std::time::Instant::now();
        let current_version = self.document_version(&uri).await;
        if version.is_some_and(|version| Some(version) != current_version)
            || !self.document_matches(&uri, source, current_version).await
        {
            return;
        }
        let cancellation = Arc::new(CancellationSignal::new());
        if let Some(previous) = self
            .diagnostic_cancellation
            .write()
            .await
            .insert(uri.clone(), Arc::clone(&cancellation))
        {
            previous.cancel();
        }
        let background_queue_started = std::time::Instant::now();
        let Some(_background_permit) = acquire_cancellable_permit(
            Arc::clone(&self.background_analysis_semaphore),
            Arc::clone(&cancellation),
        )
        .await
        else {
            return;
        };
        trace_lsp_stage("background_analysis_queue", background_queue_started);
        let context_generation = self
            .context_generation
            .load(std::sync::atomic::Ordering::Acquire);
        let analysis = self.analysis_for(&uri, source).await;
        let current_version = self.document_version(&uri).await;
        if version.is_some_and(|version| Some(version) != current_version)
            || !self.document_matches(&uri, source, current_version).await
            || self
                .context_generation
                .load(std::sync::atomic::Ordering::Acquire)
                != context_generation
            || cancellation.is_cancelled()
        {
            return;
        }
        let import_behaviors = self
            .import_behaviors_for(&uri, source)
            .await
            .map(|behaviors| behaviors.as_ref().clone())
            .unwrap_or_default();
        let diagnostic_conversion_started = std::time::Instant::now();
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
        trace_lsp_stage(
            "analysis_diagnostics_conversion",
            diagnostic_conversion_started,
        );
        let lint_config = self.lint_config_for(&uri).await;
        let lint_source = source.to_string();
        let lint_analysis = Arc::clone(&analysis);
        let lint_started = std::time::Instant::now();
        let lint_worker_queue_started = std::time::Instant::now();
        if cancellation.is_cancelled() {
            return;
        }
        let Some(permit) = acquire_cancellable_permit(
            Arc::clone(&self.analysis_semaphore),
            Arc::clone(&cancellation),
        )
        .await
        else {
            return;
        };
        trace_lsp_stage("lint_worker_queue", lint_worker_queue_started);
        let lint_cancellation = Arc::clone(&cancellation.cancelled);
        let lint_diagnostics = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            tyrus_lint::lint_rules_source_with_analysis_cancellable(
                &lint_source,
                &lint_analysis,
                &lint_config,
                lint_cancellation,
            )
        })
        .await
        .unwrap_or(None);
        let Some(lint_diagnostics) = lint_diagnostics else {
            return;
        };
        let lint_diagnostics = Arc::new(lint_diagnostics);
        trace_lsp_stage("lint", lint_started);
        let lint_conversion_started = std::time::Instant::now();
        diagnostics.extend(
            lint_diagnostics
                .iter()
                .map(|diagnostic| lint_diagnostic_to_lsp(source, diagnostic)),
        );
        trace_lsp_stage("lint_diagnostics_conversion", lint_conversion_started);
        let current_version = self.document_version(&uri).await;
        if version.is_some_and(|version| Some(version) != current_version)
            || !self.document_matches(&uri, source, current_version).await
            || self
                .context_generation
                .load(std::sync::atomic::Ordering::Acquire)
                != context_generation
            || cancellation.is_cancelled()
        {
            return;
        }
        let line_index = self.line_index_for(&uri, source).await;
        let mut cache = self.documents.write().await;
        if self
            .context_generation
            .load(std::sync::atomic::Ordering::Acquire)
            != context_generation
            || cancellation.is_cancelled()
        {
            return;
        }
        insert_cached_analysis(
            &mut cache,
            uri.clone(),
            source,
            current_version,
            CachedAnalysis {
                context_generation,
                analysis,
                line_index,
                import_behaviors: Arc::new(import_behaviors),
                lint_diagnostics: Some(lint_diagnostics),
                semantic_tokens: None,
                call_parameters: std::collections::HashMap::new(),
                inlay_hints: std::collections::HashMap::new(),
            },
        );
        drop(cache);
        if let Some(document) = self.documents.write().await.get_mut(&uri)
            && document.text == source
            && Some(document.version) == current_version
        {
            document.published_diagnostics = diagnostics.clone();
        }
        if cancellation.is_cancelled() {
            return;
        }
        self.client
            .publish_diagnostics(uri, diagnostics, version)
            .await;
        trace_lsp_stage("diagnostics_publication", publication_started);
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
        let metadata = tokio::fs::metadata(&config_path).await.ok();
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
        let Ok(permit) = Arc::clone(&self.project_io_semaphore).acquire_owned().await else {
            return tyrus_lint::LintConfig::default();
        };
        let directory = directory.to_path_buf();
        let cache = Arc::clone(&self.lint_config_cache);
        let cache_path = config_path.clone();
        let loaded = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            let loaded = tyrus_lint::LintConfig::load(&directory);
            let config = loaded.clone().unwrap_or_default();
            if let Ok(mut cache) = cache.write() {
                if cache.len() >= 32 {
                    cache.clear();
                }
                cache.insert(
                    cache_path,
                    LintConfigCacheEntry {
                        modified,
                        len,
                        config,
                    },
                );
            }
            loaded
        })
        .await;
        match loaded {
            Ok(Ok(config)) => config,
            Ok(Err(error)) => {
                self.client
                    .log_message(
                        MessageType::WARNING,
                        format!("{error}; using default lint configuration"),
                    )
                    .await;
                tyrus_lint::LintConfig::default()
            }
            Err(error) => {
                self.client
                    .log_message(
                        MessageType::WARNING,
                        format!("Could not load lint configuration: {error}; using default lint configuration"),
                    )
                    .await;
                tyrus_lint::LintConfig::default()
            }
        }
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
                match self.project_root_for(uri).await {
                    Some(root) => self
                        .import_map_for_root(&root)
                        .await
                        .and_then(|imports| imports.resolve(&root, source)),
                    None => Err("project root is unavailable".to_string()),
                }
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
                let has_dependency_context = !dependency_types.is_empty()
                    || !dependency_targets.is_empty()
                    || !dependency_interfaces.is_empty()
                    || !dependency_behaviors.is_empty()
                    || !dependency_type_aliases.is_empty()
                    || !dependency_enums.is_empty()
                    || !dependency_throws.is_empty()
                    || !dependency_db_models.is_empty()
                    || !dependency_validators.is_empty()
                    || !dependency_reachable_interfaces.is_empty();
                if !has_dependency_context && db_backend.is_none() {
                    dependency_analysis
                } else {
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
                }
            } else {
                tyrus_core::analysis::analyze_with_context(
                    &target_source,
                    tyrus_core::analysis::AnalyzeContext {
                        db_backend,
                        ..tyrus_core::analysis::AnalyzeContext::default()
                    },
                )
            };
            let target_program = target_analysis.program.as_ref();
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
                    if let Some(model) = target_program.and_then(|program| {
                        imported_db_model_metadata(program, imported, db_backend)
                    }) {
                        import_db_models.insert(import.name.clone(), model);
                    }
                    if let Some(program) = target_program {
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
                    let is_validator =
                        target_program.is_some_and(|program| {
                            program.items.iter().any(|item| matches!(
                                item,
                                Item::FnDecl { name, is_validator: true, .. } if name == imported
                            ))
                        });
                    if is_validator {
                        import_validators.insert(import.name.clone(), ty.clone());
                    }
                }
                if let Some(effects) = target_program
                    .and_then(|program| function_throws_from_program(program, imported))
                {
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

    pub(super) async fn exported_symbols(
        &self,
        for_file: Option<&Path>,
        prefix: Option<&str>,
    ) -> Vec<IndexedExport> {
        let index_started = std::time::Instant::now();
        let mut exports = Self::filter_indexed_exports(&native_exports(), prefix);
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
            .map(|entry| Self::filter_indexed_exports(&entry.exports, prefix));
        let workspace_exports = if let Some(cached) = cached {
            trace_lsp_stage("workspace_exports_cache_hit", index_started);
            cached
        } else {
            let files = self.workspace_files(&root, generation).await;
            let cached_analyses = self.workspace_analysis_cache.read().await.clone();
            let Ok(permit) = Arc::clone(&self.workspace_index_semaphore)
                .acquire_owned()
                .await
            else {
                return exports;
            };
            let documents = self.documents.read().await.clone();
            let (built, interfaces, analyses) = tokio::task::spawn_blocking(move || {
                let _permit = permit;
                let mut exports = Vec::new();
                let mut interfaces = Vec::new();
                let mut analyses = Vec::new();
                for path in files {
                    let Ok(uri) = Url::from_file_path(&path) else {
                        continue;
                    };
                    let source = documents
                        .get(&uri)
                        .map(|document| document.text.clone())
                        .or_else(|| fs::read_to_string(&path).ok());
                    let Some(source) = source else { continue };
                    let protected_names =
                        tyrus_core::module_loader::protected_export_names(&source);
                    let analysis = cached_analyses
                        .get(&uri)
                        .filter(|(cached_source, _)| cached_source == &source)
                        .map(|(_, analysis)| Arc::clone(analysis))
                        .unwrap_or_else(|| Arc::new(analyze(&source)));
                    for symbol in &analysis.symbols {
                        if symbol.kind == SymbolKind::Interface {
                            if let Some(Type::Object(fields)) = symbol.semantic_type.as_ref() {
                                interfaces.push(ObjectInterfaceCandidate {
                                    name: symbol.name.clone(),
                                    fields: fields.clone(),
                                    exported: symbol.exported,
                                    uri: uri.clone(),
                                });
                            }
                        }
                        if symbol.exported {
                            exports.push(IndexedExport {
                                is_protected: protected_names.contains(&symbol.name),
                                name: symbol.name.clone(),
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
                            });
                        }
                    }
                    analyses.push((uri, source, analysis));
                }
                (exports, interfaces, analyses)
            })
            .await
            .unwrap_or_default();
            {
                let mut cache = self.workspace_analysis_cache.write().await;
                for (uri, source, analysis) in analyses {
                    insert_cached_workspace_analysis(&mut cache, uri, &source, analysis);
                }
            }
            if self
                .workspace_index_generation
                .load(std::sync::atomic::Ordering::Acquire)
                == generation
            {
                *self.workspace_exports_cache.write().await = Some(WorkspaceExportCacheEntry {
                    root: root.clone(),
                    generation,
                    exports: built.clone(),
                    interfaces,
                });
            }
            trace_lsp_stage("workspace_exports_build", index_started);
            Self::filter_indexed_exports(&built, prefix)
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

    fn filter_indexed_exports(
        exports: &[IndexedExport],
        prefix: Option<&str>,
    ) -> Vec<IndexedExport> {
        exports
            .iter()
            .filter(|export| prefix.is_none_or(|prefix| export.name.starts_with(prefix)))
            .cloned()
            .collect()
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
        let Some(root) = self.workspace_root.read().await.clone() else {
            return Vec::new();
        };
        let generation = self
            .workspace_index_generation
            .load(std::sync::atomic::Ordering::Acquire);
        self.exported_symbols(None, None).await;
        self.workspace_exports_cache
            .read()
            .await
            .as_ref()
            .filter(|entry| entry.root == root && entry.generation == generation)
            .map(|entry| entry.interfaces.clone())
            .unwrap_or_default()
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
            let analysis = self
                .workspace_analysis_for(&location.uri, &target_source)
                .await;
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
        let imported = symbol.imported_name.as_deref().unwrap_or(&symbol.name);
        let key = (target_uri.clone(), imported.to_string());
        let generation = self
            .workspace_index_generation
            .load(std::sync::atomic::Ordering::Acquire);
        if let Some((cached_generation, location)) =
            self.workspace_definitions_cache.read().await.get(&key)
            && *cached_generation == generation
        {
            trace_lsp_event("workspace_definition_cache_hit");
            return location.clone();
        }
        let location = self
            .export_definition_at(target_uri, imported.to_string())
            .await;
        if self
            .workspace_index_generation
            .load(std::sync::atomic::Ordering::Acquire)
            != generation
        {
            return None;
        }
        let mut cache = self.workspace_definitions_cache.write().await;
        if cache.len() >= 512 {
            cache.clear();
        }
        cache.insert(key, (generation, location.clone()));
        location
    }

    async fn export_definition_at(&self, uri: Url, exported_name: String) -> Option<Location> {
        let mut pending = std::collections::VecDeque::from([(uri, exported_name)]);
        let mut visited = HashSet::new();
        while let Some((uri, name)) = pending.pop_front() {
            if visited.len() >= 128 || !visited.insert((uri.clone(), name.clone())) {
                continue;
            }
            let source = self.source(&uri).await?;
            let analysis = self.workspace_analysis_for(&uri, &source).await;
            let program = analysis.program.as_ref()?;
            let mut wildcard_targets = Vec::new();
            for export in &program.exports {
                match export {
                    tyrus_core::ast::ExportDecl::Named {
                        exported, local, ..
                    } if exported == &name => {
                        let symbol = analysis
                            .symbols
                            .iter()
                            .find(|candidate| candidate.name == *local)?;
                        if symbol.kind == SymbolKind::Import {
                            let import_source = symbol.import_source.as_deref()?;
                            let path =
                                resolve_import_path(&uri.to_file_path().ok()?, import_source)?;
                            pending.push_front((
                                Url::from_file_path(path).ok()?,
                                symbol
                                    .imported_name
                                    .as_deref()
                                    .unwrap_or(&symbol.name)
                                    .to_string(),
                            ));
                        } else {
                            return Some(Location {
                                uri: uri.clone(),
                                range: byte_range_to_lsp(&source, symbol.declaration.clone()),
                            });
                        }
                    }
                    tyrus_core::ast::ExportDecl::Re {
                        exported,
                        imported,
                        source: import_source,
                        ..
                    } if exported == &name => {
                        let path = resolve_import_path(&uri.to_file_path().ok()?, import_source)?;
                        pending.push_front((Url::from_file_path(path).ok()?, imported.clone()));
                    }
                    tyrus_core::ast::ExportDecl::All {
                        source: import_source,
                        ..
                    } => {
                        wildcard_targets.push(import_source.as_str());
                    }
                    _ => {}
                }
            }
            if let Some(symbol) = analysis
                .symbols
                .iter()
                .find(|candidate| candidate.exported && candidate.name == name)
            {
                return Some(Location {
                    uri: uri.clone(),
                    range: byte_range_to_lsp(&source, symbol.declaration.clone()),
                });
            }
            let path = uri.to_file_path().ok()?;
            for import_source in wildcard_targets.into_iter().rev() {
                if let Some(target) = resolve_import_path(&path, import_source)
                    .and_then(|target| Url::from_file_path(target).ok())
                {
                    pending.push_front((target, name.clone()));
                }
            }
        }
        None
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
        let workspace_index_started = std::time::Instant::now();
        let generation = self
            .workspace_index_generation
            .load(std::sync::atomic::Ordering::Acquire);
        let cache_key = (defining_uri.clone(), exported_name.to_string(), rename);
        if let Some(occurrences) = self
            .workspace_occurrences_cache
            .read()
            .await
            .get(&cache_key)
            .cloned()
        {
            if self
                .workspace_index_generation
                .load(std::sync::atomic::Ordering::Acquire)
                == generation
            {
                trace_lsp_stage("workspace_occurrences_cache_hit", workspace_index_started);
                return occurrences;
            }
        }
        let Some(root) = self.project_root_for(defining_uri).await else {
            return Vec::new();
        };
        let paths = self.workspace_files(&root, generation).await;
        let documents = self.documents.read().await.clone();
        let Ok(permit) = Arc::clone(&self.workspace_index_semaphore)
            .acquire_owned()
            .await
        else {
            return Vec::new();
        };
        let files = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            paths
                .into_iter()
                .filter_map(|path| {
                    let uri = Url::from_file_path(&path).ok()?;
                    let source = documents
                        .get(&uri)
                        .map(|document| document.text.clone())
                        .or_else(|| fs::read_to_string(path).ok())?;
                    Some((uri, source))
                })
                .collect::<Vec<_>>()
        })
        .await
        .unwrap_or_default();
        let mut analyses = HashMap::default();
        let mut pending = tokio::task::JoinSet::new();
        let mut remaining_files = files.iter();
        for _ in 0..WORKSPACE_INDEX_CONCURRENCY {
            let Some((file_uri, source)) = remaining_files.next() else {
                break;
            };
            let backend = self.clone();
            let file_uri = file_uri.clone();
            let source = source.clone();
            pending.spawn(async move {
                let analysis = backend.workspace_analysis_for(&file_uri, &source).await;
                (file_uri, analysis)
            });
        }
        while let Some(result) = pending.join_next().await {
            if self
                .workspace_index_generation
                .load(std::sync::atomic::Ordering::Acquire)
                != generation
            {
                pending.abort_all();
                return Vec::new();
            }
            if let Ok((file_uri, analysis)) = result {
                analyses.insert(file_uri, analysis);
            }
            if let Some((file_uri, source)) = remaining_files.next() {
                let backend = self.clone();
                let file_uri = file_uri.clone();
                let source = source.clone();
                pending.spawn(async move {
                    let analysis = backend.workspace_analysis_for(&file_uri, &source).await;
                    (file_uri, analysis)
                });
            }
        }
        let occurrences = cross_file_occurrences_with_analyses(
            &files,
            &analyses,
            defining_uri,
            exported_name,
            rename,
        );
        if self
            .workspace_index_generation
            .load(std::sync::atomic::Ordering::Acquire)
            != generation
        {
            return Vec::new();
        }
        let mut cache = self.workspace_occurrences_cache.write().await;
        if self
            .workspace_index_generation
            .load(std::sync::atomic::Ordering::Acquire)
            != generation
        {
            return Vec::new();
        }
        let occurrence_weight = estimated_occurrences_weight(&occurrences);
        let cached_weight = cache.values().fold(0usize, |total, value| {
            total.saturating_add(estimated_occurrences_weight(value))
        });
        if cache.len() >= 512 {
            cache.clear();
        }
        if occurrence_weight <= MAX_CACHED_OCCURRENCES_ENTRY_WEIGHT
            && cached_weight.saturating_add(occurrence_weight) <= MAX_CACHED_OCCURRENCES_WEIGHT
        {
            cache.insert(cache_key, occurrences.clone());
        }
        trace_lsp_stage("workspace_occurrences_index", workspace_index_started);
        occurrences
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
            trace_lsp_event("workspace_analysis_cache_hit");
            return analysis;
        }
        trace_lsp_event("workspace_analysis_computation");
        let Ok(permit) = Arc::clone(&self.workspace_index_semaphore)
            .acquire_owned()
            .await
        else {
            return Arc::new(DocumentAnalysis::default());
        };
        let source_for_analysis = source.to_string();
        let analysis = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            analyze(&source_for_analysis)
        })
        .await
        .unwrap_or_default();
        let analysis = Arc::new(analysis);
        let mut cache = self.workspace_analysis_cache.write().await;
        insert_cached_workspace_analysis(&mut cache, uri.clone(), source, Arc::clone(&analysis));
        analysis
    }

    pub(super) async fn call_parameter_names(
        &self,
        document_uri: &Url,
        analysis: &DocumentAnalysis,
        callee: &str,
    ) -> Option<Vec<String>> {
        if let Some(parameters) = self
            .documents
            .read()
            .await
            .get(document_uri)
            .and_then(|document| document.analysis.as_ref())
            .filter(|cached| std::ptr::eq(cached.analysis.as_ref(), analysis))
            .and_then(|cached| cached.call_parameters.get(callee))
        {
            return parameters.clone();
        }
        let parameters = self
            .call_signature(document_uri, analysis, callee)
            .await
            .map(|signature| signature.parameters);
        let mut documents = self.documents.write().await;
        if let Some(cached) = documents
            .get_mut(document_uri)
            .and_then(|document| document.analysis.as_mut())
            .filter(|cached| std::ptr::eq(cached.analysis.as_ref(), analysis))
        {
            cache_call_parameters(
                &mut cached.call_parameters,
                callee.to_string(),
                parameters.clone(),
            );
        }
        parameters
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
        self.workspace_analysis_for(&location.uri, &target_source)
            .await
            .symbol_named(imported)
            .filter(|target| target.kind == SymbolKind::Function)
            .map(|target| CallSignature {
                parameters: parameter_names(target),
                detail: Some(target.ty.clone()),
            })
    }

    pub(super) async fn acquire_diagnostic_task_permit(
        &self,
    ) -> Option<tokio::sync::OwnedSemaphorePermit> {
        let started = std::time::Instant::now();
        let permit = self
            .diagnostic_task_semaphore
            .clone()
            .acquire_owned()
            .await
            .ok();
        trace_lsp_stage("diagnostic_queue_wait", started);
        permit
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

fn keep_workspace_files_cache_current(
    cache: &mut Option<WorkspaceFilesCacheEntry>,
    generation: u64,
) {
    if let Some(entry) = cache.as_mut() {
        entry.generation = generation;
    }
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
        ANALYSIS_WORKER_LIMIT, BACKGROUND_ANALYSIS_WORKER_LIMIT, Backend, CachedAnalysis,
        CancellationOnDrop, CancellationSignal, DocumentState, IndexedExport,
        InitializationOptions, LineIndex, MAX_CACHED_ANALYSES, MAX_CACHED_OCCURRENCES_ENTRY_WEIGHT,
        MAX_CACHED_OCCURRENCES_WEIGHT, MAX_CACHED_WORKSPACE_ANALYSIS_WEIGHT,
        WorkspaceFilesCacheEntry, acquire_cancellable_permit, automatic_data_call_signature,
        estimated_occurrences_weight, insert_cached_analysis, insert_cached_workspace_analysis,
        keep_workspace_files_cache_current, register_implicit_db_error_fields,
        workspace_export_is_visible,
    };
    use std::path::Path;
    use std::sync::Arc;
    use tower_lsp::lsp_types::Url;
    use tyrus_core::analysis::DocumentAnalysis;
    use tyrus_core::analysis::SymbolKind;
    use tyrus_core::ast::{DbModelMetadata, Type};
    use tyrus_core::collections::HashMap;

    #[test]
    fn export_prefix_filter_preserves_order_and_omits_nonmatches() {
        let exports = ["zebra", "prelude", "prefix", "alpha"]
            .into_iter()
            .map(|name| IndexedExport {
                name: name.to_string(),
                ty: "string".to_string(),
                parameters: Vec::new(),
                kind: SymbolKind::Variable,
                uri: Url::parse("file:///workspace/source.tyr").unwrap(),
                is_protected: false,
            })
            .collect::<Vec<_>>();

        let filtered = Backend::filter_indexed_exports(&exports, Some("pre"));
        assert_eq!(
            filtered
                .iter()
                .map(|export| export.name.as_str())
                .collect::<Vec<_>>(),
            ["prelude", "prefix"]
        );
    }

    #[test]
    fn workspace_scan_initialization_options_are_bounded_and_extend_default_exclusions() {
        let options = InitializationOptions::parse(&Some(serde_json::json!({
            "workspaceMaxFiles": 200_000,
            "workspaceMaxDepth": 0,
            "workspaceExcludeDirectories": ["vendor", "../outside", "", "vendor"],
        })));

        assert_eq!(options.workspace_max_files, 100_000);
        assert_eq!(options.workspace_max_depth, 1);
        assert!(options.workspace_exclude_directories.contains("target"));
        assert!(options.workspace_exclude_directories.contains("vendor"));
        assert!(!options.workspace_exclude_directories.contains("../outside"));
    }

    #[test]
    fn abandoned_analysis_requests_cancel_the_shared_worker_token() {
        let cancellation = Arc::new(CancellationSignal::new());
        {
            let _guard = CancellationOnDrop::new(Arc::clone(&cancellation));
        }
        assert!(cancellation.is_cancelled());

        let completed = Arc::new(CancellationSignal::new());
        {
            let mut guard = CancellationOnDrop::new(Arc::clone(&completed));
            guard.disarm();
        }
        assert!(!completed.is_cancelled());
    }

    #[test]
    fn background_analysis_reserves_capacity_for_interactive_requests() {
        let analysis = tokio::sync::Semaphore::new(ANALYSIS_WORKER_LIMIT);
        let background = tokio::sync::Semaphore::new(BACKGROUND_ANALYSIS_WORKER_LIMIT);
        assert_eq!(analysis.available_permits(), 4);
        assert_eq!(background.available_permits(), 3);
        assert_eq!(
            analysis.available_permits() - background.available_permits(),
            1
        );
    }

    #[test]
    fn occurrence_cache_weight_estimate_counts_urls_and_ranges() {
        let occurrences = vec![(
            Url::parse("file:///workspace/main.tyr").unwrap(),
            vec![0..4, 10..14],
        )];
        let weight = estimated_occurrences_weight(&occurrences);
        assert_eq!(
            weight,
            "file:///workspace/main.tyr".len() + 2 * std::mem::size_of::<std::ops::Range<usize>>()
        );
        assert!(MAX_CACHED_OCCURRENCES_ENTRY_WEIGHT <= MAX_CACHED_OCCURRENCES_WEIGHT);
    }

    #[tokio::test]
    async fn cancelled_worker_wait_does_not_hold_a_semaphore_queue_slot() {
        let semaphore = Arc::new(tokio::sync::Semaphore::new(0));
        let cancellation = Arc::new(CancellationSignal::new());
        let waiting = tokio::spawn(acquire_cancellable_permit(
            Arc::clone(&semaphore),
            Arc::clone(&cancellation),
        ));
        tokio::task::yield_now().await;
        cancellation.cancel();
        assert!(waiting.await.unwrap().is_none());

        semaphore.add_permits(1);
        let permit = semaphore
            .acquire_owned()
            .await
            .expect("the cancelled waiter must leave the permit available");
        drop(permit);
    }

    #[test]
    fn content_invalidation_preserves_the_workspace_file_inventory() {
        let root = Path::new("/tmp/tyrus-lsp-workspace");
        let file = root.join("src/main.tyr");
        let mut cache = Some(WorkspaceFilesCacheEntry {
            root: root.to_path_buf(),
            generation: 4,
            files: vec![file.clone()],
        });

        keep_workspace_files_cache_current(&mut cache, 5);

        let entry = cache.expect("content invalidation must retain the file inventory");
        assert_eq!(entry.generation, 5);
        assert_eq!(entry.files, vec![file]);
    }

    #[test]
    fn analysis_snapshot_cache_respects_its_document_limit() {
        let mut cache = std::collections::HashMap::new();
        for index in 0..=MAX_CACHED_ANALYSES {
            let uri = Url::from_file_path(format!("/tmp/tyrus-lsp-cache-{index}.tyr")).unwrap();
            let source = format!("const value{index}: i32 = {index};");
            cache.insert(
                uri.clone(),
                DocumentState {
                    text: source.clone(),
                    version: 1,
                    analysis: None,
                    published_diagnostics: vec![tower_lsp::lsp_types::Diagnostic {
                        message: format!("diagnostic-{index}"),
                        ..Default::default()
                    }],
                },
            );
            insert_cached_analysis(
                &mut cache,
                uri.clone(),
                &source,
                Some(1),
                CachedAnalysis {
                    context_generation: 1,
                    analysis: Arc::new(DocumentAnalysis::default()),
                    line_index: Arc::new(LineIndex::new("")),
                    import_behaviors: Arc::new(HashMap::default()),
                    lint_diagnostics: None,
                    semantic_tokens: None,
                    call_parameters: std::collections::HashMap::new(),
                    inlay_hints: std::collections::HashMap::new(),
                },
            );
            drop(uri);
        }
        assert_eq!(
            cache
                .values()
                .filter(|document| document.analysis.is_some())
                .count(),
            MAX_CACHED_ANALYSES
        );
        assert_eq!(cache.len(), MAX_CACHED_ANALYSES + 1);
        assert!(
            cache
                .values()
                .all(|document| { !document.text.is_empty() && document.version == 1 })
        );
        assert!(cache.values().all(|document| {
            document.published_diagnostics.len() == 1
                && document.published_diagnostics[0]
                    .message
                    .starts_with("diagnostic-")
        }));
    }

    #[test]
    fn workspace_analysis_cache_respects_count_and_weight_limits() {
        let mut cache = std::collections::HashMap::new();
        let analysis = Arc::new(DocumentAnalysis::default());
        for index in 0..=MAX_CACHED_ANALYSES {
            let uri =
                Url::from_file_path(format!("/tmp/tyrus-workspace-cache-{index}.tyr")).unwrap();
            insert_cached_workspace_analysis(&mut cache, uri, "x", Arc::clone(&analysis));
        }
        assert_eq!(cache.len(), MAX_CACHED_ANALYSES);

        let oversized_uri =
            Url::from_file_path("/tmp/tyrus-workspace-cache-oversized.tyr").unwrap();
        let oversized_source = "x".repeat(MAX_CACHED_WORKSPACE_ANALYSIS_WEIGHT / 8 + 1);
        insert_cached_workspace_analysis(
            &mut cache,
            oversized_uri.clone(),
            &oversized_source,
            analysis,
        );
        assert_eq!(cache.len(), MAX_CACHED_ANALYSES);
        assert!(!cache.contains_key(&oversized_uri));
    }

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
