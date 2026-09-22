pub use tyrus_core::ast;
pub use tyrus_core::builtin_interfaces;
pub use tyrus_core::collections;
pub use tyrus_core::comptime;
pub use tyrus_core::crypto;
pub use tyrus_core::encoding;
pub use tyrus_core::env;
pub use tyrus_core::lexer;
pub use tyrus_core::module_loader;
pub use tyrus_core::parser;
pub use tyrus_core::span;
pub use tyrus_core::task;
pub use tyrus_core::type_checker;

use std::fs;
use tyrus_core::collections::HashMap;

use logos::Logos;

use tyrus_core::analysis::{
    analyze, analyze_with_context, analyze_with_imports, collect_reachable_interfaces,
    render_diagnostic, AnalysisDiagnostic, AnalyzeContext, AstNodeKind, DiagnosticSeverity,
    SymbolKind,
};
use tyrus_core::ast::*;
use tyrus_core::borrow_checker::BorrowChecker;
use tyrus_core::doc_comments::{doc_comment_before_decl, extract_doc_comments, DocComment};
use tyrus_core::env::{
    check_env_schema, parse_env_source, parse_env_value, render_env_diagnostic, render_env_example,
    EnvSchema, EnvVarDecl,
};
use tyrus_core::lexer::Token;
use tyrus_core::module_loader::{entry_symbol, load_program, native_export_info};
use tyrus_core::parser::Parser;
use tyrus_core::type_checker::{
    tuple_sequence, CheckDiagnostic, CheckSeverity, TupleSequence, TypeChecker,
};

#[path = "unit/analysis.rs"]
mod analysis_tests;
#[path = "unit/borrow_checker.rs"]
mod borrow_checker_tests;
#[path = "unit/doc_comments.rs"]
mod doc_comments_tests;
#[path = "unit/env.rs"]
mod env_tests;
#[path = "unit/lexer.rs"]
mod lexer_tests;
#[path = "unit/module_loader.rs"]
mod module_loader_tests;
#[path = "unit/parser.rs"]
mod parser_tests;
#[path = "unit/type_checker.rs"]
mod type_checker_tests;
