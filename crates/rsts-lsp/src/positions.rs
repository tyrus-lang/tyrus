//! Diagnostic and UTF-16 source position conversion.

use super::*;

pub(super) fn diagnostic_to_lsp(source: &str, diagnostic: &AnalysisDiagnostic) -> Diagnostic {
    Diagnostic {
        range: byte_range_to_lsp(source, diagnostic.range.clone()),
        severity: Some(match diagnostic.severity {
            DiagnosticSeverity::Error => tower_lsp::lsp_types::DiagnosticSeverity::ERROR,
            DiagnosticSeverity::Warning => tower_lsp::lsp_types::DiagnosticSeverity::WARNING,
        }),
        source: Some("rsts".to_string()),
        code: Some(NumberOrString::String(diagnostic.code.clone())),
        message: diagnostic.message.clone(),
        ..Diagnostic::default()
    }
}

pub(super) fn byte_range_to_lsp(source: &str, range: std::ops::Range<usize>) -> Range {
    Range::new(
        byte_offset_to_position(source, range.start),
        byte_offset_to_position(source, range.end),
    )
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
