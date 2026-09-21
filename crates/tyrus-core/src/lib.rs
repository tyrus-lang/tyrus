//! tyrus compiler front-end and the shared tooling API.
//!
//! Every tool that needs language intelligence, the `tyrus lsp` server, the
//! formatter, the linter, and the CLI, builds on this crate instead of
//! reimplementing analysis. It never depends on any editor or on the LSP.
//!
//! Stable entry points:
//!
//! - [`analysis::analyze`] / [`analysis::analyze_with_context`], parse, resolve
//!   and type-check a document, returning [`analysis::DocumentAnalysis`] with
//!   symbols, references, diagnostics, call sites and expression types;
//! - [`analysis::DocumentAnalysis::symbol_at`] / [`analysis::DocumentAnalysis::type_at`],
//!   resolve the symbol or type at a byte offset (definition, hover, rename);
//! - [`parser::Parser`] and [`ast`], the parser and the syntax tree;
//! - [`lexer::lex`] / [`lexer::lex_spanned`], tokens with source ranges;
//! - [`keywords`], the language lexicon (`ACTIVE_KEYWORDS`, `RESERVED_FUTURE`,
//!   `PRIMITIVE_TYPES`), the single source for editor artifact generation;
//! - [`analysis::resolve_import_path`] and [`module_loader`], cross-file
//!   import resolution.
//!
//! The formatter (`tyrus-fmt`), linter (`tyrus-lint`) and code generator
//! (`tyrus-codegen`) are separate crates that consume this one.

pub mod algorithm;
pub mod analysis;
pub mod array_literal_fusion;
pub mod ast;
pub mod async_shapes;
pub mod async_types;
pub mod automatic_data_methods;
pub mod borrow_checker;
pub mod bounds_check;
pub mod builtin_interfaces;
pub mod cli;
pub mod completion_common;
pub mod comptime;
pub mod crypto;
pub mod ctfe;
pub mod definite_assignment;
pub mod diagnostics;
pub mod doc_comments;
pub mod encoding;
pub mod env;
pub mod escape_analysis;
pub mod figlet;
pub mod http_body;
pub mod http_config;
pub mod keywords;
pub mod lexer;
pub mod memory;
mod mentions;
pub mod module_loader;
pub mod native_handles;
pub mod net;
pub mod openapi;
pub mod os;
pub mod parser;
pub mod project;
pub mod span;
pub mod style_text;
pub mod task;
pub mod temporal;
pub mod test;
pub mod type_checker;
pub mod type_resolve;
pub mod typeof_category;
pub mod typeof_name;
pub mod validators;

#[cfg(kani)]
mod kani_proofs;
