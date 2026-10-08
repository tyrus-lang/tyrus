use std::collections::HashMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use tokio::sync::RwLock;
use tower_lsp::jsonrpc::Result;
use tower_lsp::lsp_types::*;
use tower_lsp::{Client, LanguageServer, LspService, Server};
use tyrus_core::analysis::{
    AnalysisDiagnostic, AnalyzeContext, DiagnosticSeverity, DocumentAnalysis, Symbol, SymbolKind,
    analyze, analyze_with_context, resolve_import_path,
};
use tyrus_core::ast::{Expr, Field, Item, Stmt, Type};
use tyrus_core::parser::Parser;

#[path = "backend/backend.rs"]
mod backend;
#[path = "completion/completion.rs"]
mod completion;
#[path = "imports/imports.rs"]
mod imports;
#[path = "native/native.rs"]
mod native;
#[path = "positions/positions.rs"]
mod positions;
#[path = "server/server.rs"]
mod server;
#[path = "sql/sql.rs"]
mod sql;
#[path = "workspace/workspace.rs"]
mod workspace;

use completion::*;
use imports::*;
use native::*;
use positions::*;
use sql::*;
use workspace::*;

#[derive(Debug, Clone)]
struct IndexedExport {
    name: String,
    ty: String,
    parameters: Vec<String>,
    kind: SymbolKind,
    uri: Url,
    is_protected: bool,
}

struct WorkspaceExportCacheEntry {
    root: PathBuf,
    generation: u64,
    exports: Vec<IndexedExport>,
}

#[derive(Clone)]
struct Backend {
    client: Client,
    documents: Arc<RwLock<HashMap<Url, String>>>,
    document_versions: Arc<RwLock<HashMap<Url, i32>>>,
    analysis_cache: Arc<RwLock<HashMap<Url, CachedAnalysis>>>,
    workspace_analysis_cache: Arc<RwLock<HashMap<Url, (String, Arc<DocumentAnalysis>)>>>,
    workspace_exports_cache: Arc<RwLock<Option<WorkspaceExportCacheEntry>>>,
    workspace_index_generation: Arc<AtomicU64>,
    workspace_index_semaphore: Arc<tokio::sync::Semaphore>,
    analysis_locks: Arc<RwLock<HashMap<Url, Arc<tokio::sync::Mutex<()>>>>>,
    context_generation: Arc<AtomicU64>,
    analysis_semaphore: Arc<tokio::sync::Semaphore>,
    diagnostic_debounce_ms: Arc<AtomicU64>,
    formatting_semaphore: Arc<tokio::sync::Semaphore>,
    format_config_cache: Arc<std::sync::RwLock<HashMap<PathBuf, FormatConfigCacheEntry>>>,
    lint_config_cache: Arc<std::sync::RwLock<HashMap<PathBuf, LintConfigCacheEntry>>>,
    workspace_root: Arc<RwLock<Option<PathBuf>>>,
    project_roots: Arc<RwLock<HashMap<Url, PathBuf>>>,
    env_state: Arc<RwLock<Option<EnvState>>>,
    env_config: Arc<RwLock<Option<EnvConfig>>>,
    published_diagnostics: Arc<RwLock<HashMap<Url, Vec<Diagnostic>>>>,
}

#[derive(Clone)]
struct CachedAnalysis {
    source: String,
    version: Option<i32>,
    context_generation: u64,
    analysis: Arc<DocumentAnalysis>,
    import_behaviors:
        Arc<tyrus_core::collections::HashMap<String, tyrus_core::ast::BehaviorInterfaceInfo>>,
    lint_diagnostics: Option<Arc<Vec<tyrus_lint::LintDiagnostic>>>,
    semantic_tokens: Option<Arc<Vec<SemanticToken>>>,
}

#[derive(Clone)]
struct FormatConfigCacheEntry {
    modified: Option<std::time::SystemTime>,
    len: u64,
    config: tyrus_fmt::config::Config,
}

#[derive(Clone)]
struct LintConfigCacheEntry {
    modified: Option<std::time::SystemTime>,
    len: u64,
    config: tyrus_lint::LintConfig,
}

impl CachedAnalysis {
    fn matches_document(
        &self,
        source: &str,
        version: Option<i32>,
        context_generation: u64,
    ) -> bool {
        self.source == source
            && self.version == version
            && self.context_generation == context_generation
    }
}

struct EnvState {
    schema: tyrus_core::env::EnvSchema,
    env_uri: Url,
}

#[derive(Clone)]
struct EnvConfig {
    env_file: String,
    uri: Url,
}

fn is_tyrus_uri(uri: &Url) -> bool {
    uri.path().ends_with(".tyr")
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
#[path = "../tests/unit/lsp.rs"]
mod tests;
