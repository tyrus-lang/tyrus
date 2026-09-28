use std::collections::HashMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use tokio::sync::RwLock;
use tower_lsp::jsonrpc::Result;
use tower_lsp::lsp_types::*;
use tower_lsp::{Client, LanguageServer, LspService, Server};
use tyrus_core::analysis::{
    analyze, analyze_with_context, resolve_import_path, AnalysisDiagnostic, AnalyzeContext,
    DiagnosticSeverity, DocumentAnalysis, Symbol, SymbolKind,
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
}

struct Backend {
    client: Client,
    documents: Arc<RwLock<HashMap<Url, String>>>,
    workspace_root: Arc<RwLock<Option<PathBuf>>>,
    env_state: Arc<RwLock<Option<EnvState>>>,
    env_config: Arc<RwLock<Option<EnvConfig>>>,
    published_diagnostics: Arc<RwLock<HashMap<Url, Vec<Diagnostic>>>>,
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
