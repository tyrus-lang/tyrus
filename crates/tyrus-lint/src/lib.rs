use std::borrow::Cow;
use std::ops::Range;
use std::path::{Path, PathBuf};
use tyrus_core::analysis::{
    AnalysisDiagnostic, AnalyzeContext, DiagnosticSeverity, DocumentAnalysis, SymbolKind, analyze,
    analyze_with_context, resolve_import_path,
};
use tyrus_core::ast::{ExportDecl, Item, Program};
use tyrus_core::collections::{HashMap, HashSet};
use tyrus_core::module_types::{
    ImportedSymbols, ModuleExports, ModuleRegistry, PublishedModule, path_symbols,
};
use tyrus_core::parser::Parser;

#[path = "config/config.rs"]
pub mod config;
#[path = "rules/rules.rs"]
mod rules;

pub use config::{Category, LintConfig, RULES, RuleMeta, Severity};

pub use tyrus_core::analysis::SpannedToken;

pub struct LintContext<'a> {
    pub source: &'a str,
    pub file: Option<&'a Path>,
    pub program: &'a Program,
    pub analysis: &'a DocumentAnalysis,
    pub tokens: &'a [SpannedToken],
    pub config: &'a LintConfig,
}

#[derive(Debug, Clone)]
pub struct LintFix {
    pub message: String,
    pub range: Range<usize>,
    pub replacement: String,
}

#[derive(Debug, Clone)]
pub struct RuleDiagnostic {
    pub range: Range<usize>,
    pub message: String,
    pub help: Option<String>,
    pub note: Option<String>,
    pub fix: Option<LintFix>,
}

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

/// Writes the fixes of one file, and says what each did. Every range was
/// measured on `source`, so they are applied together; a fix that overlaps an
/// earlier one is left for the next time the file is linted.
pub fn apply_fixes(source: &str, diagnostics: &[LintDiagnostic]) -> (String, Vec<String>) {
    let mut fixes = diagnostics
        .iter()
        .filter_map(|diagnostic| diagnostic.fix.as_ref())
        .collect::<Vec<_>>();
    fixes.sort_by_key(|fix| (fix.range.start, fix.range.end));
    let mut fixed = String::with_capacity(source.len());
    let mut applied = Vec::new();
    let mut written = 0;
    for fix in fixes {
        let overlaps = fix.range.start < written && !applied.is_empty();
        let (Some(kept), false) = (source.get(written..fix.range.start), overlaps) else {
            continue;
        };
        if source.get(fix.range.clone()).is_none() {
            continue;
        }
        fixed.push_str(kept);
        fixed.push_str(&fix.replacement);
        written = fix.range.end;
        applied.push(fix.message.clone());
    }
    fixed.push_str(&source[written..]);
    (fixed, applied)
}

pub fn lex(source: &str) -> Vec<SpannedToken> {
    tyrus_core::lexer::lex_spanned(source)
        .unwrap_or_default()
        .into_iter()
        .map(|(token, range)| SpannedToken { token, range })
        .collect()
}

pub fn lint_source(source: &str, config: &LintConfig) -> Vec<LintDiagnostic> {
    lint_source_with_options(source, config, true)
}

pub fn lint_rules_source(source: &str, config: &LintConfig) -> Vec<LintDiagnostic> {
    lint_source_with_options(source, config, false)
}

pub fn lint_rules_source_with_analysis(
    source: &str,
    analysis: &DocumentAnalysis,
    config: &LintConfig,
) -> Vec<LintDiagnostic> {
    let mut diagnostics = lint_rules_with_analysis(source, analysis, config);
    diagnostics.sort_by_key(|diagnostic| (diagnostic.range.start, diagnostic.range.end));
    diagnostics
}

pub fn lint_rules_source_with_analysis_cancellable(
    source: &str,
    analysis: &DocumentAnalysis,
    config: &LintConfig,
    cancellation: std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> Option<Vec<LintDiagnostic>> {
    let mut diagnostics =
        lint_rules_with_analysis_cancellable(source, analysis, config, Some(cancellation))?;
    diagnostics.sort_by_key(|diagnostic| (diagnostic.range.start, diagnostic.range.end));
    Some(diagnostics)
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

/// What linting one file learned about the modules it imports.
#[derive(Default)]
struct ProjectModules {
    registry: ModuleRegistry,
    exports: HashMap<PathBuf, ModuleExports>,
    visiting: HashSet<PathBuf>,
}

fn analyze_file_source(
    file: &Path,
    source: &str,
    env_schema: Option<&tyrus_core::env::EnvSchema>,
) -> DocumentAnalysis {
    analyze_module(file, source, env_schema, &mut ProjectModules::default()).0
}

fn analyze_module(
    file: &Path,
    source: &str,
    env_schema: Option<&tyrus_core::env::EnvSchema>,
    modules: &mut ProjectModules,
) -> (DocumentAnalysis, ImportedSymbols) {
    let entry_point = tyrus_core::project::is_entry_module(file);
    let web_target = tyrus_core::project::is_web_module(file);
    let project_root = tyrus_core::project::find_project_root(file);
    let project_database = project_root
        .as_deref()
        .and_then(|root| tyrus_core::project::load_project(root).ok())
        .and_then(|project| project.database);
    let db_backend = project_database
        .as_ref()
        .map(|database| database.backend.clone());
    let db_schema_path = project_root
        .as_deref()
        .zip(project_database.as_ref())
        .map(|(root, database)| root.join(&database.schema));
    let db_schema_result = db_schema_path
        .as_deref()
        .map(tyrus_core::db::DbSchemaSnapshot::load);
    let db_schema = db_schema_result
        .as_ref()
        .and_then(|result| result.as_ref().ok());
    let db_schema_error = db_schema_result
        .as_ref()
        .and_then(|result| result.as_ref().err());
    let mut analysis = analyze_with_context(
        source,
        AnalyzeContext {
            env_schema,
            entry_point,
            web_target,
            ..AnalyzeContext::default()
        },
    );
    let mut imports = ImportedSymbols::default();
    if !modules.visiting.insert(file.to_path_buf()) {
        return (analysis, imports);
    }
    let mut import_diagnostics = Vec::new();
    let has_implicit_timestamps = analysis.program.as_ref().is_some_and(|program| {
        program.items.iter().any(|item| {
            matches!(
                item,
                Item::InterfaceDecl {
                    db_model: Some(model),
                    ..
                } if model.timestamps
            )
        })
    });

    for import in analysis
        .symbols
        .iter()
        .filter(|symbol| symbol.kind == SymbolKind::Import)
    {
        let Some(module) = import.import_source.as_deref() else {
            continue;
        };
        let imported = import.imported_name.as_deref().unwrap_or(&import.name);
        let range = &import.declaration;
        if module.starts_with("tyrus:") {
            if imported.is_empty() || (module == "tyrus:db" && imported == "db") {
                imports.import_native_namespace(module, &import.name);
            } else if !imports.import_native(module, imported, &import.name) {
                let problem = tyrus_core::module_loader::missing_native_export(module, imported);
                import_diagnostics.push(import_error(
                    problem.code,
                    range,
                    problem.message,
                    problem.help,
                ));
            }
            continue;
        }

        let Some(target) = resolve_import_path(file, module) else {
            import_diagnostics.push(import_error(
                "E0432",
                range,
                format!("unsupported module `{module}`"),
                vec![
                    "use a relative module path such as `./module` or a supported `tyrus:` module"
                        .to_string(),
                ],
            ));
            continue;
        };
        let Some(exports) = module_exports(&target, env_schema, modules) else {
            import_diagnostics.push(import_error(
                "E0583",
                range,
                format!("could not find module `{module}`"),
                Vec::new(),
            ));
            continue;
        };
        if imported.is_empty() {
            imports.import_namespace(&import.name, &exports, file, &modules.registry);
            continue;
        }
        if let Some(violation) =
            tyrus_core::module_loader::protected_import_violation(file, &target, imported)
        {
            import_diagnostics.push(import_error(
                "E3308",
                range,
                violation.message(imported, module),
                violation.help(imported),
            ));
            continue;
        }
        if !imports.import(&import.name, &exports, imported, file, &modules.registry) {
            let problem = tyrus_core::module_loader::missing_export(&exports, module, imported);
            import_diagnostics.push(import_error(
                problem.code,
                range,
                problem.message,
                problem.help,
            ));
        }
    }

    if has_implicit_timestamps && !imports.types.contains_key("Instant") {
        imports.import_native("tyrus:temporal", "Instant", "Instant");
    }

    if let Some(program) = &analysis.program {
        imports.finish(program, file, &modules.registry, &path_symbols(file));
    }
    let contextual_program = analysis.program.clone().and_then(|mut program| {
        imports
            .adopt_http_context(file, &mut program)
            .then_some(program)
    });
    if !imports.is_empty() || contextual_program.is_some() {
        let context = AnalyzeContext {
            entry_point,
            env_schema,
            db_schema,
            db_schema_error: db_schema_error.map(String::as_str),
            db_backend: db_backend.as_ref(),
            web_target,
            ..imports.context()
        };
        analysis = match contextual_program {
            Some(program) => tyrus_core::analysis::analyze_parsed(
                source,
                std::mem::take(&mut analysis.tokens),
                program,
                context,
            ),
            None => analyze_with_context(source, context),
        };
    }
    analysis.diagnostics.extend(import_diagnostics);
    modules.visiting.remove(file);
    (analysis, imports)
}

fn import_error(
    code: &str,
    range: &Range<usize>,
    message: String,
    help: Vec<String>,
) -> AnalysisDiagnostic {
    AnalysisDiagnostic {
        code: code.to_string(),
        range: range.clone(),
        severity: DiagnosticSeverity::Error,
        message,
        related: Vec::new(),
        help,
    }
}

/// What a module exports, its own declarations and those it exports again. A
/// module that cannot be read exports nothing, and is reported by the caller.
fn module_exports(
    file: &Path,
    env_schema: Option<&tyrus_core::env::EnvSchema>,
    modules: &mut ProjectModules,
) -> Option<ModuleExports> {
    if let Some(exports) = modules.exports.get(file) {
        return Some(exports.clone());
    }
    let source = std::fs::read_to_string(file).ok()?;
    let in_cycle = modules.visiting.contains(file);
    let (analysis, imports) = analyze_module(file, &source, env_schema, modules);
    let Some(program) = &analysis.program else {
        return Some(ModuleExports::default());
    };
    let mut exports = PublishedModule {
        path: file,
        program,
        symbols: &analysis.symbols,
        imports: &imports,
    }
    .declared_exports(&mut modules.registry, &path_symbols(file))
    .unwrap_or_default();
    if in_cycle {
        return Some(exports);
    }
    modules.visiting.insert(file.to_path_buf());
    for export in &program.exports {
        let (ExportDecl::Re { source, .. } | ExportDecl::All { source, .. }) = export else {
            continue;
        };
        let forwarded = if source.starts_with("tyrus:") {
            ModuleExports::of_native_module(source)
        } else {
            resolve_import_path(file, source)
                .and_then(|target| module_exports(&target, env_schema, modules))
        };
        if let Some(forwarded) = forwarded {
            // A name that is missing or repeated belongs to this module, and
            // linting it reports it there.
            let _ = exports.forward(export, &forwarded);
        }
    }
    modules.visiting.remove(file);
    modules.exports.insert(file.to_path_buf(), exports.clone());
    Some(exports)
}

fn lint_rules_with_analysis(
    source: &str,
    analysis: &DocumentAnalysis,
    config: &LintConfig,
) -> Vec<LintDiagnostic> {
    lint_rules_with_analysis_cancellable(source, analysis, config, None).unwrap_or_default()
}

fn lint_rules_with_analysis_cancellable(
    source: &str,
    analysis: &DocumentAnalysis,
    config: &LintConfig,
    cancellation: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
) -> Option<Vec<LintDiagnostic>> {
    if cancellation
        .as_ref()
        .is_some_and(|signal| signal.load(std::sync::atomic::Ordering::Acquire))
    {
        return None;
    }
    let tokenization_started = std::time::Instant::now();
    let used_cached_tokens = !analysis.tokens.is_empty();
    let tokens: Cow<'_, [SpannedToken]> = if analysis.tokens.is_empty() {
        Cow::Owned(lex(source))
    } else {
        Cow::Borrowed(&analysis.tokens)
    };
    if std::env::var_os("TYRUS_LSP_TRACE").is_some() {
        eprintln!(
            "tyrus-lint trace stage=tokenization source={} duration_ms={:.3} tokens={}",
            if used_cached_tokens {
                "analysis_cache"
            } else {
                "fallback_lex"
            },
            tokenization_started.elapsed().as_secs_f64() * 1000.0,
            tokens.len()
        );
    }
    if cancellation
        .as_ref()
        .is_some_and(|signal| signal.load(std::sync::atomic::Ordering::Acquire))
    {
        return None;
    }
    if let Some(program) = &analysis.program {
        lint_rules_with_program_cancellable(
            None,
            source,
            analysis,
            program,
            tokens.as_ref(),
            config,
            cancellation.as_deref(),
        )
    } else {
        let parse_tokens = tokens.iter().map(|token| token.token.clone()).collect();
        let parse_ranges = tokens.iter().map(|token| token.range.clone()).collect();
        let parser = Parser::new_with_ranges(parse_tokens, parse_ranges);
        let mut parser = if let Some(signal) = &cancellation {
            parser.with_cancellation(std::sync::Arc::clone(signal))
        } else {
            parser
        };
        let parsing_started = std::time::Instant::now();
        let Ok(program) = parser.parse_program() else {
            if std::env::var_os("TYRUS_LSP_TRACE").is_some() {
                eprintln!(
                    "tyrus-lint trace stage=fallback_parsing duration_ms={:.3} result=error",
                    parsing_started.elapsed().as_secs_f64() * 1000.0
                );
            }
            return if cancellation
                .as_ref()
                .is_some_and(|signal| signal.load(std::sync::atomic::Ordering::Acquire))
            {
                None
            } else {
                Some(Vec::new())
            };
        };
        if std::env::var_os("TYRUS_LSP_TRACE").is_some() {
            eprintln!(
                "tyrus-lint trace stage=fallback_parsing duration_ms={:.3} result=ok",
                parsing_started.elapsed().as_secs_f64() * 1000.0
            );
        }
        lint_rules_with_program_cancellable(
            None,
            source,
            analysis,
            &program,
            tokens.as_ref(),
            config,
            cancellation.as_deref(),
        )
    }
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
    lint_rules_with_program(file, source, analysis, &program, tokens, config)
}

fn lint_rules_with_program(
    file: Option<&Path>,
    source: &str,
    analysis: &DocumentAnalysis,
    program: &Program,
    tokens: &[SpannedToken],
    config: &LintConfig,
) -> Vec<LintDiagnostic> {
    lint_rules_with_program_cancellable(file, source, analysis, program, tokens, config, None)
        .unwrap_or_default()
}

fn lint_rules_with_program_cancellable(
    file: Option<&Path>,
    source: &str,
    analysis: &DocumentAnalysis,
    program: &Program,
    tokens: &[SpannedToken],
    config: &LintConfig,
    cancellation: Option<&std::sync::atomic::AtomicBool>,
) -> Option<Vec<LintDiagnostic>> {
    let context = LintContext {
        source,
        file,
        program,
        analysis,
        tokens,
        config,
    };

    let mut diagnostics = Vec::new();
    for rule in RULES.iter().filter(|rule| rule.implemented) {
        if cancellation.is_some_and(|signal| signal.load(std::sync::atomic::Ordering::Acquire)) {
            return None;
        }
        if !config.is_enabled(rule.name) {
            continue;
        }
        let severity = config.severity(rule.name);
        let started = std::time::Instant::now();
        let rule_diagnostics = rules::run_cancellable(rule.name, &context, cancellation);
        if cancellation.is_some_and(|signal| signal.load(std::sync::atomic::Ordering::Acquire)) {
            return None;
        }
        if std::env::var_os("TYRUS_LSP_TRACE").is_some() {
            eprintln!(
                "tyrus-lint trace rule={} duration_ms={:.3} diagnostics={}",
                rule.name,
                started.elapsed().as_secs_f64() * 1000.0,
                rule_diagnostics.len()
            );
        }
        for raw in rule_diagnostics {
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
    Some(diagnostics)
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

pub struct FileReport {
    pub path: String,
    pub diagnostics: Vec<LintDiagnostic>,
}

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

pub fn line_column(source: &str, offset: usize) -> (usize, usize) {
    let offset = offset.min(source.len());
    let prefix = &source[..offset];
    let line = prefix.bytes().filter(|byte| *byte == b'\n').count() + 1;
    let line_start = prefix.rfind('\n').map_or(0, |index| index + 1);
    let column = source[line_start..offset].chars().count() + 1;
    (line, column)
}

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

pub fn render_json(reports: &[FileReport], sources: &[(String, String)]) -> String {
    let mut items = Vec::new();
    for report in reports {
        let source = sources
            .iter()
            .find(|(path, _)| path == &report.path)
            .map_or("", |(_, source)| source.as_str());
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
#[path = "tests/tests.rs"]
mod tests;
