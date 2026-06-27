//! rsts-lint — static analysis built on the rsts compiler pipeline.
//!
//! The linter does not have its own parser. It reuses the lexer, parser, AST,
//! symbol resolution, and analysis from `rsts-core`, then runs lint rules over
//! that shared information. Formatting concerns belong to `rsts-fmt`, never
//! here.

use logos::Logos;
use rsts_core::analysis::{analyze, DocumentAnalysis};
use rsts_core::ast::Program;
use rsts_core::lexer::Token;
use rsts_core::parser::Parser;
use std::ops::Range;
use std::path::Path;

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
    pub code: &'static str,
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
    Token::lexer(source)
        .spanned()
        .filter_map(|(token, range)| token.ok().map(|token| SpannedToken { token, range }))
        .collect()
}

/// Run every enabled, implemented rule over a single source file. Returns the
/// diagnostics sorted by source position. A file that fails to parse yields no
/// lint diagnostics — syntax errors are surfaced by the compiler, not the
/// linter.
pub fn lint_source(source: &str, config: &LintConfig) -> Vec<LintDiagnostic> {
    let tokens = lex(source);
    let parse_tokens = tokens.iter().map(|t| t.token.clone()).collect::<Vec<_>>();
    let Ok(program) = Parser::new(parse_tokens).parse_program() else {
        return Vec::new();
    };
    let analysis = analyze(source);
    let context = LintContext {
        source,
        program: &program,
        analysis: &analysis,
        tokens: &tokens,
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
                code: rule.name,
                severity,
                range: raw.range,
                message: raw.message,
                help: raw.help,
                note: raw.note,
                fix: raw.fix,
            });
        }
    }
    diagnostics.sort_by_key(|diagnostic| (diagnostic.range.start, diagnostic.range.end));
    diagnostics
}

/// One file's lint result.
pub struct FileReport {
    pub path: String,
    pub diagnostics: Vec<LintDiagnostic>,
}

/// Lint every `.rsts` file under `dir/src` (or a list of explicit paths).
pub fn lint_paths(
    dir: &Path,
    explicit: &[&str],
    config: &LintConfig,
) -> Result<Vec<FileReport>, String> {
    let files = if explicit.is_empty() {
        collect_rsts_files(&dir.join("src"))
    } else {
        let mut files = Vec::new();
        for entry in explicit {
            let path = dir.join(entry);
            if path.is_dir() {
                files.extend(collect_rsts_files(&path));
            } else if path.extension().is_some_and(|ext| ext == "rsts") {
                files.push(path);
            }
        }
        files
    };
    if files.is_empty() {
        return Err(format!(
            "no .rsts files found in `{}`",
            dir.join("src").display()
        ));
    }
    let mut reports = Vec::new();
    for file in files {
        let source = std::fs::read_to_string(&file)
            .map_err(|error| format!("could not read `{}`: {error}", file.display()))?;
        let diagnostics = lint_source(&source, config);
        reports.push(FileReport {
            path: file.to_string_lossy().to_string(),
            diagnostics,
        });
    }
    Ok(reports)
}

fn collect_rsts_files(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut files = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return files;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            files.extend(collect_rsts_files(&path));
        } else if path.extension().is_some_and(|ext| ext == "rsts") {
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
