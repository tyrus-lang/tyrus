//! tyrus-lint — static analysis built on the tyrus compiler pipeline.
//!
//! The linter does not have its own parser. It reuses the lexer, parser, AST,
//! symbol resolution, and analysis from `tyrus-core`, then runs lint rules over
//! that shared information. Formatting concerns belong to `tyrus-fmt`, never
//! here.

use std::collections::HashMap;
use std::ops::Range;
use std::path::Path;
use tyrus_core::analysis::{
    analyze, analyze_with_context, resolve_import_path, AnalysisDiagnostic, AnalyzeContext,
    DiagnosticSeverity, DocumentAnalysis, SymbolKind,
};
use tyrus_core::ast::{Field, Program, Type};
use tyrus_core::lexer::Token;
use tyrus_core::parser::Parser;

pub mod config;
mod rules;

pub use config::{Category, LintConfig, RuleMeta, Severity, RULES};

/// A located token, used by token-based rules that need precise spans.
#[derive(Debug, Clone)]
pub struct SpannedToken {
    pub token: Token,
    pub range: Range<usize>,
}

/// Everything a rule may inspect. Built once per file and shared by every rule.
pub struct LintContext<'a> {
    pub source: &'a str,
    pub file: Option<&'a Path>,
    pub program: &'a Program,
    pub analysis: &'a DocumentAnalysis,
    pub tokens: &'a [SpannedToken],
    pub config: &'a LintConfig,
}

/// An optional, safe text replacement a rule can offer for `--fix`.
#[derive(Debug, Clone)]
pub struct LintFix {
    pub message: String,
    pub range: Range<usize>,
    pub replacement: String,
}

/// A diagnostic emitted by a rule, before the engine attaches its severity.
#[derive(Debug, Clone)]
pub struct RuleDiagnostic {
    pub range: Range<usize>,
    pub message: String,
    pub help: Option<String>,
    pub note: Option<String>,
    pub fix: Option<LintFix>,
}

/// A fully resolved lint diagnostic.
#[derive(Debug, Clone)]
pub struct LintDiagnostic {
    pub code: String,
    pub severity: Severity,
    pub range: Range<usize>,
    pub message: String,
    pub help: Option<String>,
    pub note: Option<String>,
    pub fix: Option<LintFix>,
}

/// Lex `source` into spanned tokens, dropping lexing errors (the compiler
/// reports those separately).
pub fn lex(source: &str) -> Vec<SpannedToken> {
    tyrus_core::lexer::lex_spanned(source)
        .unwrap_or_default()
        .into_iter()
        .map(|(token, range)| SpannedToken { token, range })
        .collect()
}

/// Run compiler analysis plus every enabled, implemented lint rule over a
/// single source file. Returns the diagnostics sorted by source position.
pub fn lint_source(source: &str, config: &LintConfig) -> Vec<LintDiagnostic> {
    lint_source_with_options(source, config, true)
}

/// Run every enabled, implemented lint rule over a single source file without
/// re-surfacing compiler diagnostics. This is intended for editor integrations
/// that already publish compiler analysis diagnostics separately.
pub fn lint_rules_source(source: &str, config: &LintConfig) -> Vec<LintDiagnostic> {
    lint_source_with_options(source, config, false)
}

/// Run every enabled, implemented lint rule using a compiler analysis that was
/// already produced by the caller. Editor integrations use this to avoid a
/// second context-free analysis that would miss workspace imports.
pub fn lint_rules_source_with_analysis(
    source: &str,
    analysis: &DocumentAnalysis,
    config: &LintConfig,
) -> Vec<LintDiagnostic> {
    let mut diagnostics = lint_rules_with_analysis(source, analysis, config);
    diagnostics.sort_by_key(|diagnostic| (diagnostic.range.start, diagnostic.range.end));
    diagnostics
}

fn lint_source_with_options(
    source: &str,
    config: &LintConfig,
    include_compiler_diagnostics: bool,
) -> Vec<LintDiagnostic> {
    let tokens = lex(source);
    let analysis = analyze(source);
    lint_source_with_analysis(
        None,
        source,
        config,
        &tokens,
        &analysis,
        include_compiler_diagnostics,
    )
}

fn lint_file_source(
    file: &Path,
    source: &str,
    config: &LintConfig,
    env_schema: Option<&tyrus_core::env::EnvSchema>,
) -> Vec<LintDiagnostic> {
    let tokens = lex(source);
    let analysis = analyze_file_source(file, source, env_schema);
    lint_source_with_analysis(Some(file), source, config, &tokens, &analysis, true)
}

fn lint_source_with_analysis(
    file: Option<&Path>,
    source: &str,
    config: &LintConfig,
    tokens: &[SpannedToken],
    analysis: &DocumentAnalysis,
    include_compiler_diagnostics: bool,
) -> Vec<LintDiagnostic> {
    let mut diagnostics = if include_compiler_diagnostics {
        analysis
            .diagnostics
            .iter()
            .filter(|diagnostic| !is_lint_owned_analysis_diagnostic(diagnostic))
            .map(compiler_diagnostic)
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    diagnostics.extend(lint_rules_with_tokens(
        file, source, analysis, tokens, config,
    ));
    diagnostics.sort_by_key(|diagnostic| (diagnostic.range.start, diagnostic.range.end));
    diagnostics
}

fn analyze_file_source(
    file: &Path,
    source: &str,
    env_schema: Option<&tyrus_core::env::EnvSchema>,
) -> DocumentAnalysis {
    let mut analysis = analyze_with_context(
        source,
        AnalyzeContext {
            env_schema,
            ..AnalyzeContext::default()
        },
    );
    let mut import_types = HashMap::new();
    let mut import_interfaces = HashMap::new();
    let mut import_type_aliases = HashMap::new();
    let mut import_diagnostics = Vec::new();

    for import in analysis
        .symbols
        .iter()
        .filter(|symbol| symbol.kind == SymbolKind::Import)
    {
        let Some(module) = import.import_source.as_deref() else {
            continue;
        };
        let imported = import.imported_name.as_deref().unwrap_or(&import.name);
        if module.starts_with("tyrus:") {
            if let Some((ty, interface_fields, alias_ty)) =
                tyrus_core::module_loader::native_export_info(module, imported)
            {
                insert_import_info(
                    &import.name,
                    ty,
                    interface_fields,
                    alias_ty,
                    &mut import_types,
                    &mut import_interfaces,
                    &mut import_type_aliases,
                );
            } else {
                import_diagnostics.push(AnalysisDiagnostic {
                    code: "E0432".to_string(),
                    range: import.declaration.clone(),
                    severity: DiagnosticSeverity::Error,
                    message: format!("module `{module}` does not export `{imported}`"),
                    related: Vec::new(),
                    help: Vec::new(),
                });
            }
            continue;
        }

        let Some(target) = resolve_import_path(file, module) else {
            import_diagnostics.push(AnalysisDiagnostic {
                code: "E0432".to_string(),
                range: import.declaration.clone(),
                severity: DiagnosticSeverity::Error,
                message: format!("unsupported module `{module}`"),
                related: Vec::new(),
                help: vec![
                    "use a relative module path such as `./module` or a supported `tyrus:` module"
                        .to_string(),
                ],
            });
            continue;
        };
        add_local_import_info(
            &target,
            module,
            imported,
            &import.name,
            &import.declaration,
            &mut import_types,
            &mut import_interfaces,
            &mut import_type_aliases,
            &mut import_diagnostics,
        );
    }

    if !import_types.is_empty() || !import_interfaces.is_empty() || !import_type_aliases.is_empty()
    {
        analysis = analyze_with_context(
            source,
            AnalyzeContext {
                import_types: Some(&import_types),
                import_interfaces: Some(&import_interfaces),
                import_type_aliases: Some(&import_type_aliases),
                import_enums: None,
                import_throws: None,
                env_schema,
            },
        );
    }
    analysis.diagnostics.extend(import_diagnostics);
    analysis
}

#[allow(
    clippy::too_many_arguments,
    reason = "the arguments update the three parallel semantic import maps without allocating an aggregate"
)]
fn insert_import_info(
    local: &str,
    ty: Type,
    interface_fields: Option<Vec<Field>>,
    alias_ty: Option<Type>,
    import_types: &mut HashMap<String, Type>,
    import_interfaces: &mut HashMap<String, Vec<Field>>,
    import_type_aliases: &mut HashMap<String, Type>,
) {
    import_types.insert(local.to_string(), ty);
    if let Some(fields) = interface_fields {
        import_interfaces.insert(local.to_string(), fields);
    }
    if let Some(alias_ty) = alias_ty {
        import_type_aliases.insert(local.to_string(), alias_ty);
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "the arguments carry module resolution context and its parallel semantic output maps"
)]
fn add_local_import_info(
    target: &Path,
    module: &str,
    imported: &str,
    local: &str,
    range: &Range<usize>,
    import_types: &mut HashMap<String, Type>,
    import_interfaces: &mut HashMap<String, Vec<Field>>,
    import_type_aliases: &mut HashMap<String, Type>,
    import_diagnostics: &mut Vec<AnalysisDiagnostic>,
) {
    let Ok(target_source) = std::fs::read_to_string(target) else {
        import_diagnostics.push(AnalysisDiagnostic {
            code: "E0583".to_string(),
            range: range.clone(),
            severity: DiagnosticSeverity::Error,
            message: format!("cannot resolve module `{module}`"),
            related: Vec::new(),
            help: Vec::new(),
        });
        return;
    };
    let target_analysis = analyze(&target_source);
    let Some(target_symbol) = target_analysis
        .symbols
        .iter()
        .find(|symbol| symbol.exported && symbol.name == imported)
    else {
        import_diagnostics.push(AnalysisDiagnostic {
            code: "E0432".to_string(),
            range: range.clone(),
            severity: DiagnosticSeverity::Error,
            message: format!("module `{module}` does not export `{imported}`"),
            related: Vec::new(),
            help: Vec::new(),
        });
        return;
    };

    if target_symbol.kind == SymbolKind::Interface {
        if let Some(Type::Object(fields)) = &target_symbol.semantic_type {
            import_interfaces.insert(local.to_string(), fields.clone());
            import_types.insert(local.to_string(), Type::Named(imported.to_string()));
        }
    } else if target_symbol.kind == SymbolKind::TypeAlias {
        if let Some(ty) = &target_symbol.semantic_type {
            import_type_aliases.insert(local.to_string(), ty.clone());
            import_types.insert(local.to_string(), Type::Named(imported.to_string()));
        }
    } else if let Some(ty) = &target_symbol.semantic_type {
        import_types.insert(local.to_string(), ty.clone());
    }
}

fn lint_rules_with_analysis(
    source: &str,
    analysis: &DocumentAnalysis,
    config: &LintConfig,
) -> Vec<LintDiagnostic> {
    let tokens = lex(source);
    lint_rules_with_tokens(None, source, analysis, &tokens, config)
}

fn lint_rules_with_tokens(
    file: Option<&Path>,
    source: &str,
    analysis: &DocumentAnalysis,
    tokens: &[SpannedToken],
    config: &LintConfig,
) -> Vec<LintDiagnostic> {
    let parse_tokens = tokens.iter().map(|t| t.token.clone()).collect::<Vec<_>>();
    let parse_ranges = tokens.iter().map(|t| t.range.clone()).collect::<Vec<_>>();
    let Ok(program) = Parser::new_with_ranges(parse_tokens, parse_ranges).parse_program() else {
        return Vec::new();
    };
    let context = LintContext {
        source,
        file,
        program: &program,
        analysis,
        tokens,
        config,
    };

    let mut diagnostics = Vec::new();
    for rule in RULES.iter().filter(|rule| rule.implemented) {
        if !config.is_enabled(rule.name) {
            continue;
        }
        let severity = config.severity(rule.name);
        for raw in rules::run(rule.name, &context) {
            diagnostics.push(LintDiagnostic {
                code: rule.name.to_string(),
                severity,
                range: raw.range,
                message: raw.message,
                help: raw.help,
                note: raw.note,
                fix: raw.fix,
            });
        }
    }
    diagnostics
}

fn compiler_diagnostic(diagnostic: &AnalysisDiagnostic) -> LintDiagnostic {
    LintDiagnostic {
        code: diagnostic.code.clone(),
        severity: match diagnostic.severity {
            DiagnosticSeverity::Error => Severity::Error,
            DiagnosticSeverity::Warning => Severity::Warn,
        },
        range: diagnostic.range.clone(),
        message: diagnostic.message.clone(),
        help: diagnostic.help.first().cloned(),
        note: diagnostic
            .related
            .first()
            .map(|related| related.message.clone()),
        fix: None,
    }
}

fn is_lint_owned_analysis_diagnostic(diagnostic: &AnalysisDiagnostic) -> bool {
    diagnostic.code == tyrus_core::definite_assignment::USE_BEFORE_ASSIGN
        || diagnostic.code == "http-no-raw-status-code"
        || (diagnostic.code == tyrus_core::definite_assignment::NEVER_ASSIGNED
            && diagnostic
                .message
                .contains("declared but never assigned a value"))
}

/// One file's lint result.
pub struct FileReport {
    pub path: String,
    pub diagnostics: Vec<LintDiagnostic>,
}

/// Lint every `.tyr` file under `dir/src` (or a list of explicit paths).
pub fn lint_paths(
    dir: &Path,
    explicit: &[&str],
    config: &LintConfig,
) -> Result<Vec<FileReport>, String> {
    let env_schema = load_project_env_schema(dir);
    let files = if explicit.is_empty() {
        collect_tyrus_files(&dir.join("src"))
    } else {
        let mut files = Vec::new();
        for entry in explicit {
            let path = dir.join(entry);
            if path.is_dir() {
                files.extend(collect_tyrus_files(&path));
            } else if path.extension().is_some_and(|ext| ext == "tyr") {
                files.push(path);
            }
        }
        files
    };
    if files.is_empty() {
        return Err(format!(
            "no .tyr files found in `{}`",
            dir.join("src").display()
        ));
    }
    let mut reports = Vec::new();
    for file in files {
        let source = std::fs::read_to_string(&file)
            .map_err(|error| format!("could not read `{}`: {error}", file.display()))?;
        let diagnostics = lint_file_source(&file, &source, config, env_schema.as_ref());
        reports.push(FileReport {
            path: file.to_string_lossy().to_string(),
            diagnostics,
        });
    }
    Ok(reports)
}

fn load_project_env_schema(dir: &Path) -> Option<tyrus_core::env::EnvSchema> {
    let config = tyrus_core::project::load_project(dir).ok()?;
    tyrus_core::env::load_env_schema(dir, &config)
        .ok()
        .flatten()
        .map(|(schema, _diagnostics)| schema)
}

fn collect_tyrus_files(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut files = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return files;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            files.extend(collect_tyrus_files(&path));
        } else if path.extension().is_some_and(|ext| ext == "tyr") {
            files.push(path);
        }
    }
    files.sort();
    files
}

// ── Rendering ───────────────────────────────────────────────────────────────

/// 1-based line and column for a byte offset.
pub fn line_column(source: &str, offset: usize) -> (usize, usize) {
    let offset = offset.min(source.len());
    let prefix = &source[..offset];
    let line = prefix.bytes().filter(|byte| *byte == b'\n').count() + 1;
    let line_start = prefix.rfind('\n').map_or(0, |index| index + 1);
    let column = source[line_start..offset].chars().count() + 1;
    (line, column)
}

/// Render a single diagnostic as a `rustc`-style code frame.
pub fn render_pretty(path: &str, source: &str, diagnostic: &LintDiagnostic) -> String {
    let (line, column) = line_column(source, diagnostic.range.start);
    let offset = diagnostic.range.start.min(source.len());
    let line_start = source[..offset].rfind('\n').map_or(0, |index| index + 1);
    let line_text = source[line_start..].split('\n').next().unwrap_or("");
    let width = diagnostic
        .range
        .end
        .saturating_sub(diagnostic.range.start)
        .max(1);
    let gutter = format!("{line} ");
    let pad = " ".repeat(gutter.len());
    let mut out = format!(
        "{severity}[{code}]: {message}\n{pad}--> {path}:{line}:{column}\n{pad}|\n{gutter}| {line_text}\n{pad}| {caret}{underline}",
        severity = diagnostic.severity.label(),
        code = diagnostic.code,
        message = diagnostic.message,
        caret = " ".repeat(column.saturating_sub(1)),
        underline = "^".repeat(width),
    );
    if let Some(help) = &diagnostic.help {
        out.push_str(&format!("\n{pad}|\nhelp: {help}"));
    }
    if let Some(note) = &diagnostic.note {
        out.push_str(&format!("\nnote: {note}"));
    }
    out
}

/// Serialize all reports as JSON for CI and tooling.
pub fn render_json(reports: &[FileReport], sources: &[(String, String)]) -> String {
    let mut items = Vec::new();
    for report in reports {
        let source = sources
            .iter()
            .find(|(path, _)| path == &report.path)
            .map(|(_, source)| source.as_str())
            .unwrap_or("");
        for diagnostic in &report.diagnostics {
            let (line, column) = line_column(source, diagnostic.range.start);
            items.push(serde_json::json!({
                "code": diagnostic.code,
                "severity": severity_config_label(diagnostic.severity),
                "file": report.path,
                "line": line,
                "column": column,
                "message": diagnostic.message,
                "help": diagnostic.help,
                "note": diagnostic.note,
            }));
        }
    }
    serde_json::to_string_pretty(&serde_json::Value::Array(items)).unwrap_or_else(|_| "[]".into())
}

fn severity_config_label(severity: Severity) -> &'static str {
    match severity {
        Severity::Off => "off",
        Severity::Info => "info",
        Severity::Warn => "warn",
        Severity::Error => "error",
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
