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

#[path = "algorithm/algorithm.rs"]
pub mod algorithm;
#[path = "analysis/analysis.rs"]
pub mod analysis;
#[path = "array_literal_fusion/array_literal_fusion.rs"]
pub mod array_literal_fusion;
#[path = "ast/ast.rs"]
pub mod ast;
#[path = "async_shapes/async_shapes.rs"]
pub mod async_shapes;
#[path = "async_types/async_types.rs"]
pub mod async_types;
#[path = "automatic_data_methods/automatic_data_methods.rs"]
pub mod automatic_data_methods;
#[path = "borrow_checker/borrow_checker.rs"]
pub mod borrow_checker;
#[path = "bounds_check/bounds_check.rs"]
pub mod bounds_check;
#[path = "builtin_interfaces/builtin_interfaces.rs"]
pub mod builtin_interfaces;
#[path = "cli/cli.rs"]
pub mod cli;
#[path = "completion_common/completion_common.rs"]
pub mod completion_common;
#[path = "comptime/comptime.rs"]
pub mod comptime;
#[path = "crypto/crypto.rs"]
pub mod crypto;
#[path = "ctfe/ctfe.rs"]
pub mod ctfe;
#[path = "definite_assignment/definite_assignment.rs"]
pub mod definite_assignment;
#[path = "diagnostics/diagnostics.rs"]
pub mod diagnostics;
#[path = "doc_comments/doc_comments.rs"]
pub mod doc_comments;
#[path = "encoding/encoding.rs"]
pub mod encoding;
#[path = "env/env.rs"]
pub mod env;
#[path = "escape_analysis/escape_analysis.rs"]
pub mod escape_analysis;
#[path = "figlet/figlet.rs"]
pub mod figlet;
#[path = "http_body/http_body.rs"]
pub mod http_body;
#[path = "http_config/http_config.rs"]
pub mod http_config;
#[path = "keywords/keywords.rs"]
pub mod keywords;
#[path = "lexer/lexer.rs"]
pub mod lexer;
#[path = "memory/memory.rs"]
pub mod memory;
#[path = "mentions/mentions.rs"]
mod mentions;
#[path = "module_loader/module_loader.rs"]
pub mod module_loader;
#[path = "native_handles/native_handles.rs"]
pub mod native_handles;
#[path = "net/net.rs"]
pub mod net;
#[path = "openapi/openapi.rs"]
pub mod openapi;
#[path = "os/os.rs"]
pub mod os;
#[path = "parser/parser.rs"]
pub mod parser;
#[path = "project/project.rs"]
pub mod project;
#[path = "span/span.rs"]
pub mod span;
#[path = "style_text/style_text.rs"]
pub mod style_text;
#[path = "task/task.rs"]
pub mod task;
#[path = "temporal/temporal.rs"]
pub mod temporal;
#[path = "test/test.rs"]
pub mod test;
#[path = "type_checker/type_checker.rs"]
pub mod type_checker;
#[path = "type_resolve/type_resolve.rs"]
pub mod type_resolve;
#[path = "typeof_category/typeof_category.rs"]
pub mod typeof_category;
#[path = "typeof_name/typeof_name.rs"]
pub mod typeof_name;
#[path = "validators/validators.rs"]
pub mod validators;

#[cfg(kani)]
#[path = "kani_proofs/kani_proofs.rs"]
mod kani_proofs;
