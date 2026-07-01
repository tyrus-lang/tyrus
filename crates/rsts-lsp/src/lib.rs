//! Editor-independent Language Server for rsts.

use rsts_core::analysis::{
    analyze, analyze_with_imports, resolve_import_path, AnalysisDiagnostic, DiagnosticSeverity,
    DocumentAnalysis, Symbol, SymbolKind,
};
use rsts_core::ast::{Expr, Field, Item, Stmt, Type};
use rsts_core::parser::Parser;
use std::collections::HashMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use tokio::sync::RwLock;
use tower_lsp::jsonrpc::Result;
use tower_lsp::lsp_types::*;
use tower_lsp::{Client, LanguageServer, LspService, Server};

mod backend;
mod completion;
mod imports;
mod native;
mod positions;
mod server;
mod workspace;

use completion::*;
use imports::*;
use native::*;
use positions::*;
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
}

/// Starts the Language Server over standard input and output.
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
