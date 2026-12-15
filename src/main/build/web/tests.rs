use super::{
    WEB_RUNTIME_PREAMBLE, WebEmitter, emit_env_literal, emit_module_graph_manifest,
    emit_module_graph_manifest_with_chunks, emit_web_bundle, emit_web_bundle_with_devtools,
    web_chunk_file_name, web_contains_identifier, web_runtime_preamble_with_devtools,
    web_runtime_preamble_with_devtools_source,
};
use std::collections::HashMap;
use std::io::Write;
use std::process::{Command, Stdio};
use tyrus_core::ast::{Expr, ExprKind};
use tyrus_core::span::Span;

pub(super) use super::{
    WebChunk, emit_web_bundle_with_assets, emit_web_bundle_with_chunks, web_runtime_export_names,
};

#[path = "tests/browser_apis.rs"]
mod browser_apis;
#[path = "tests/bundling.rs"]
mod bundling;
#[path = "tests/bundling_emitter.rs"]
mod bundling_emitter;
#[path = "tests/reactivity.rs"]
mod reactivity;
#[path = "tests/router_views.rs"]
mod router_views;
