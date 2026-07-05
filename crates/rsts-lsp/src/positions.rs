//! Diagnostic and UTF-16 source position conversion.

use super::*;

pub(super) fn diagnostic_to_lsp(
    uri: &Url,
    source: &str,
    diagnostic: &AnalysisDiagnostic,
) -> Diagnostic {
    let related_information = diagnostic
        .related
        .iter()
        .map(|related| DiagnosticRelatedInformation {
            location: Location {
                uri: uri.clone(),
                range: byte_range_to_lsp(source, related.range.clone()),
            },
            message: related.message.clone(),
        })
        .collect::<Vec<_>>();
    Diagnostic {
        range: byte_range_to_lsp(source, diagnostic.range.clone()),
        severity: Some(match diagnostic.severity {
            DiagnosticSeverity::Error => tower_lsp::lsp_types::DiagnosticSeverity::ERROR,
            DiagnosticSeverity::Warning => tower_lsp::lsp_types::DiagnosticSeverity::WARNING,
        }),
        source: Some("rsts".to_string()),
        code: Some(NumberOrString::String(diagnostic.code.clone())),
        message: diagnostic.message.clone(),
        related_information: (!related_information.is_empty()).then_some(related_information),
        data: (!diagnostic.help.is_empty()).then(|| {
            serde_json::json!({
                "help": diagnostic.help,
            })
        }),
        ..Diagnostic::default()
    }
}

pub(super) fn lint_diagnostic_to_lsp(
    source: &str,
    diagnostic: &rsts_lint::LintDiagnostic,
) -> Diagnostic {
    Diagnostic {
        range: byte_range_to_lsp(source, diagnostic.range.clone()),
        severity: Some(match diagnostic.severity {
            rsts_lint::Severity::Off => tower_lsp::lsp_types::DiagnosticSeverity::HINT,
            rsts_lint::Severity::Info => tower_lsp::lsp_types::DiagnosticSeverity::INFORMATION,
            rsts_lint::Severity::Warn => tower_lsp::lsp_types::DiagnosticSeverity::WARNING,
            rsts_lint::Severity::Error => tower_lsp::lsp_types::DiagnosticSeverity::ERROR,
        }),
        source: Some("rsts-lint".to_string()),
        code: Some(NumberOrString::String(diagnostic.code.to_string())),
        message: diagnostic.message.clone(),
        ..Diagnostic::default()
    }
}

pub(super) fn diagnostic_hover_markdown(source: &str, diagnostic: &AnalysisDiagnostic) -> String {
    let mut markdown = format!("**{}**\n`{}`", diagnostic.message, diagnostic.code);
    markdown.push_str("\n\n");
    markdown.push_str(&diagnostic_markdown_block(source, &diagnostic.range, None));
    for related in &diagnostic.related {
        markdown.push_str("\n\n");
        markdown.push_str(&diagnostic_markdown_block(
            source,
            &related.range,
            Some(&related.message),
        ));
    }
    if !diagnostic.help.is_empty() {
        markdown.push_str("\n\n---");
        for help in &diagnostic.help {
            markdown.push_str("\n\n");
            markdown.push_str(&format_hover_help(help));
        }
    }
    markdown
}

fn diagnostic_markdown_block(
    source: &str,
    range: &std::ops::Range<usize>,
    label: Option<&str>,
) -> String {
    let (line, column, line_text) = diagnostic_line(source, range);
    let underline_width = range.end.saturating_sub(range.start).max(1);
    let underline = format!(
        "{}{}{}",
        " ".repeat(column.saturating_sub(1)),
        "^".repeat(underline_width),
        label.map_or(String::new(), |message| format!(" {message}"))
    );
    format!("**line {line}:{column}**\n```\n{line_text}\n{underline}\n```")
}

fn diagnostic_line<'a>(source: &'a str, range: &std::ops::Range<usize>) -> (usize, usize, &'a str) {
    let offset = range.start.min(source.len());
    let prefix = &source[..offset];
    let line = prefix.bytes().filter(|byte| *byte == b'\n').count() + 1;
    let line_start = prefix.rfind('\n').map_or(0, |index| index + 1);
    let column = source[line_start..offset].chars().count() + 1;
    let line_text = source[offset..]
        .find('\n')
        .map(|length| &source[line_start..offset + length])
        .unwrap_or(&source[line_start..]);
    (line, column, line_text)
}

fn format_hover_help(help: &str) -> String {
    let Some(example) = help.strip_prefix("for example: `") else {
        return format!("help: {help}");
    };
    let Some(example) = example.strip_suffix('`') else {
        return format!("help: {help}");
    };
    format!("help: for example:\n\n```rsts\n{example}\n```")
}

pub(super) fn byte_range_to_lsp(source: &str, range: std::ops::Range<usize>) -> Range {
    Range::new(
        byte_offset_to_position(source, range.start),
        byte_offset_to_position(source, range.end),
    )
}

/// Formats `source` with `rsts-fmt` and returns a single whole-document edit, or
/// `None` when it is already formatted. Kept separate from the async
/// `formatting` handler so the formatting logic is unit-testable without a
/// running server.
pub(super) fn format_document_edits(
    source: &str,
    config: &rsts_fmt::config::Config,
) -> Option<Vec<TextEdit>> {
    let formatted = rsts_fmt::format_source(source, config);
    if formatted == source {
        return None;
    }
    Some(vec![TextEdit {
        range: byte_range_to_lsp(source, 0..source.len()),
        new_text: formatted,
    }])
}

pub(super) fn byte_offset_to_position(source: &str, offset: usize) -> Position {
    let mut line = 0;
    let mut character = 0;
    for ch in source[..offset.min(source.len())].chars() {
        if ch == '\n' {
            line += 1;
            character = 0;
        } else {
            character += ch.len_utf16() as u32;
        }
    }
    Position::new(line, character)
}

pub(super) fn position_to_byte_offset(source: &str, position: Position) -> usize {
    let mut line = 0;
    let mut utf16_column = 0;
    for (offset, ch) in source.char_indices() {
        if line == position.line && utf16_column >= position.character {
            return offset;
        }
        if ch == '\n' {
            if line == position.line {
                return offset;
            }
            line += 1;
            utf16_column = 0;
        } else if line == position.line {
            utf16_column += ch.len_utf16() as u32;
        }
    }
    source.len()
}
