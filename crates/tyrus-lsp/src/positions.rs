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
        source: Some("tyrus".to_string()),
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
    diagnostic: &tyrus_lint::LintDiagnostic,
) -> Diagnostic {
    Diagnostic {
        range: byte_range_to_lsp(source, diagnostic.range.clone()),
        severity: Some(match diagnostic.severity {
            tyrus_lint::Severity::Off => tower_lsp::lsp_types::DiagnosticSeverity::HINT,
            tyrus_lint::Severity::Info => tower_lsp::lsp_types::DiagnosticSeverity::INFORMATION,
            tyrus_lint::Severity::Warn => tower_lsp::lsp_types::DiagnosticSeverity::WARNING,
            tyrus_lint::Severity::Error => tower_lsp::lsp_types::DiagnosticSeverity::ERROR,
        }),
        source: Some("tyrus-lint".to_string()),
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
    format!("help: for example:\n\n```tyrus\n{example}\n```")
}

pub(super) fn byte_range_to_lsp(source: &str, range: std::ops::Range<usize>) -> Range {
    Range::new(
        byte_offset_to_position(source, range.start),
        byte_offset_to_position(source, range.end),
    )
}

/// The byte range of the imported name inside an import specifier. For
/// `import { foo }` it is the local binding itself; for `import { foo as bar }`
/// it is `foo` — the part that must change when the exported symbol is renamed,
/// leaving the local alias `bar` untouched.
pub(super) fn imported_specifier_range(
    source: &str,
    imported: &str,
    local: &str,
    declaration: &std::ops::Range<usize>,
) -> Option<std::ops::Range<usize>> {
    use tyrus_core::lexer::Token;
    if imported == local {
        // No alias: the imported name is the local binding.
        return Some(declaration.clone());
    }
    let tokens = tyrus_core::lexer::lex_spanned(source).ok()?;
    for index in 0..tokens.len().saturating_sub(2) {
        let (first, range) = &tokens[index];
        let (middle, _) = &tokens[index + 1];
        let (last, _) = &tokens[index + 2];
        if matches!(first, Token::Ident(name) if name == imported)
            && matches!(middle, Token::As)
            && matches!(last, Token::Ident(name) if name == local)
        {
            return Some(range.clone());
        }
    }
    None
}

/// The index of the parameter the cursor is filling in `call`: the first
/// argument reaching the cursor, or the next one being typed past the last
/// argument, shifted by `arg_offset` (for pipeline receivers) and clamped to the
/// parameter list.
pub(super) fn signature_active_parameter(
    call: &tyrus_core::analysis::CallSite,
    offset: usize,
    param_count: usize,
) -> u32 {
    let explicit = call
        .arguments
        .iter()
        .position(|argument| offset <= argument.end)
        .unwrap_or(call.arguments.len());
    ((call.arg_offset + explicit) as u32).min(param_count.saturating_sub(1) as u32)
}

/// Every byte range that refers to `symbol`: its declaration plus each bound
/// reference. Works uniformly for every symbol kind — parameters included —
/// because `analysis.references` resolves param uses to their declaration too.
/// Ranges are sorted and de-duped.
pub(super) fn symbol_occurrence_ranges(
    analysis: &DocumentAnalysis,
    symbol: &Symbol,
) -> Vec<std::ops::Range<usize>> {
    let mut ranges = vec![symbol.declaration.clone()];
    for reference in &analysis.references {
        if reference.definition.as_ref() == Some(&symbol.declaration) {
            ranges.push(reference.range.clone());
        }
    }
    ranges.sort_by_key(|range| range.start);
    ranges.dedup();
    ranges
}

/// Project-wide occurrences of the exported symbol `(defining_uri, name)`,
/// grouped by file, over an already-gathered set of `(uri, source)` pairs. Pure
/// so the cross-file logic is unit-testable without a running server. See
/// `Backend::cross_file_occurrences` for the `rename` semantics.
pub(super) fn cross_file_occurrences_in(
    files: &[(Url, String)],
    defining_uri: &Url,
    exported_name: &str,
    rename: bool,
) -> Vec<(Url, Vec<std::ops::Range<usize>>)> {
    let mut result = Vec::new();
    for (file_uri, source) in files {
        let analysis = analyze(source);
        let mut ranges = Vec::new();
        if file_uri == defining_uri {
            if let Some(symbol) = analysis
                .symbols
                .iter()
                .find(|symbol| symbol.exported && symbol.name == exported_name)
            {
                ranges.extend(symbol_occurrence_ranges(&analysis, symbol));
            }
        } else {
            for symbol in analysis
                .symbols
                .iter()
                .filter(|symbol| symbol.kind == SymbolKind::Import)
            {
                let imported = symbol.imported_name.as_deref().unwrap_or(&symbol.name);
                if imported != exported_name {
                    continue;
                }
                let Some(import_source) = symbol.import_source.as_deref() else {
                    continue;
                };
                let Ok(document) = file_uri.to_file_path() else {
                    continue;
                };
                let resolves_here = resolve_import_path(&document, import_source)
                    .and_then(|path| Url::from_file_path(path).ok())
                    .is_some_and(|target| target == *defining_uri);
                if !resolves_here {
                    continue;
                }
                let aliased = symbol.name.as_str() != imported;
                if let Some(specifier) =
                    imported_specifier_range(source, imported, &symbol.name, &symbol.declaration)
                {
                    ranges.push(specifier);
                }
                if !rename || !aliased {
                    ranges.extend(symbol_occurrence_ranges(&analysis, symbol));
                }
            }
        }
        if !ranges.is_empty() {
            ranges.sort_by_key(|range| range.start);
            ranges.dedup();
            result.push((file_uri.clone(), ranges));
        }
    }
    result
}

/// Semantic token type indices into the legend declared in `initialize`. The
/// order here must match the `token_types` vector there.
pub(super) const SEMANTIC_TOKEN_PARAMETER: u32 = 0;
pub(super) const SEMANTIC_TOKEN_KEYWORD: u32 = 1;

/// Byte ranges for the active `comptime` keyword and the `const` keyword that
/// forms a `comptime const` arrow declaration.
pub(super) fn comptime_keyword_ranges(source: &str) -> Vec<std::ops::Range<usize>> {
    use tyrus_core::lexer::Token;
    let Ok(tokens) = tyrus_core::lexer::lex_spanned(source) else {
        return Vec::new();
    };
    let mut ranges = Vec::new();
    let mut after_comptime = false;
    for (token, range) in tokens {
        if matches!(token, Token::Comptime) {
            ranges.push(range);
            after_comptime = true;
            continue;
        }
        if after_comptime && matches!(token, Token::Const) {
            ranges.push(range);
        }
        after_comptime = false;
    }
    ranges
}

pub(super) fn comptime_hover_at(
    analysis: &DocumentAnalysis,
    offset: usize,
) -> Option<(std::ops::Range<usize>, String)> {
    let evaluation = analysis.ctfe.evaluations.iter().find(|evaluation| {
        let range = evaluation.expression_span.to_range();
        let keyword_end = range.start.saturating_add("comptime".len()).min(range.end);
        range.start <= offset && offset < keyword_end
    })?;
    let wrapper = evaluation.expression_span.to_range();
    let ty = analysis
        .type_at(wrapper.start)
        .map(|expression| expression.ty.to_string())
        .unwrap_or_else(|| "unknown".to_string());
    let keyword = wrapper.start..wrapper.start + "comptime".len();
    Some((
        keyword,
        format!(
            "Evaluated at compile time.\n\n```tyrus\n{ty}\n```\n\nValue: `{}`",
            summarize_const_value(&evaluation.value)
        ),
    ))
}

fn summarize_const_value(value: &tyrus_core::ctfe::ConstValue) -> String {
    use tyrus_core::ctfe::ConstValue;
    fn summarize(value: &ConstValue, depth: usize) -> String {
        if depth >= 4 {
            return "…".to_string();
        }
        match value {
            ConstValue::Bool(value) => value.to_string(),
            ConstValue::Int { value, .. } => value.to_string(),
            ConstValue::UInt { value, .. } => value.to_string(),
            ConstValue::Float { text, .. } => text.clone(),
            ConstValue::Decimal(value) if value.exponent == 0 => value.coefficient.to_string(),
            ConstValue::Decimal(value) => format!("{}e{}d", value.coefficient, value.exponent),
            ConstValue::Char(value) => format!("'{value}'"),
            ConstValue::String(value) => {
                let mut characters = value.escape_default();
                let escaped = characters.by_ref().take(80).collect::<String>();
                let suffix = if characters.next().is_some() {
                    "…"
                } else {
                    ""
                };
                format!("\"{escaped}{suffix}\"")
            }
            ConstValue::Void => "void".to_string(),
            ConstValue::Array(values) | ConstValue::Tuple(values) => {
                let mut parts = values
                    .iter()
                    .take(4)
                    .map(|value| summarize(value, depth + 1))
                    .collect::<Vec<_>>();
                if values.len() > 4 {
                    parts.push("…".to_string());
                }
                format!("[{}]", parts.join(", "))
            }
            ConstValue::Record(fields) => {
                let mut parts = fields
                    .iter()
                    .take(4)
                    .map(|(name, value)| format!("{name}: {}", summarize(value, depth + 1)))
                    .collect::<Vec<_>>();
                if fields.len() > 4 {
                    parts.push("…".to_string());
                }
                format!("{{ {} }}", parts.join(", "))
            }
            ConstValue::Enum {
                enum_name, member, ..
            } => format!("{enum_name}.{member}"),
        }
    }

    let summary = summarize(value, 0);
    let mut chars = summary.chars();
    let truncated = chars.by_ref().take(160).collect::<String>();
    if chars.next().is_some() {
        format!("{truncated}…")
    } else {
        truncated
    }
}

/// Byte ranges of words reserved for a future language feature
/// (`tyrus_core::keywords::RESERVED_FUTURE`) used outside member position. They
/// lex as identifiers, so surfacing them as `keyword` semantic tokens gives
/// editors the reserved-word highlighting from the compiler's single source,
/// without a per-editor grammar. Member access (`obj.get`) is permissive and is
/// skipped, mirroring the `(?<!\.)` guard in the TextMate grammar.
pub(super) fn reserved_keyword_ranges(source: &str) -> Vec<std::ops::Range<usize>> {
    use tyrus_core::lexer::Token;
    let Ok(tokens) = tyrus_core::lexer::lex_spanned(source) else {
        return Vec::new();
    };
    let mut ranges = Vec::new();
    let mut previous: Option<&Token> = None;
    for (token, range) in &tokens {
        if let Token::Ident(name) = token {
            let is_member = matches!(previous, Some(Token::Dot | Token::OptChain));
            if !is_member && tyrus_core::keywords::is_reserved_future(name) {
                ranges.push(range.clone());
            }
        }
        previous = Some(token);
    }
    ranges
}

/// Delta-encodes `(range, token_type)` entries into LSP semantic tokens. Entries
/// are sorted by start and de-duplicated so callers can merge several token
/// kinds (e.g. parameters and keywords) freely.
pub(super) fn encode_semantic_tokens(
    source: &str,
    mut entries: Vec<(std::ops::Range<usize>, u32)>,
) -> Vec<SemanticToken> {
    entries.sort_by_key(|entry| entry.0.start);
    entries.dedup_by(|a, b| a.0 == b.0);
    let mut tokens = Vec::with_capacity(entries.len());
    let mut prev_line = 0u32;
    let mut prev_char = 0u32;
    for (range, token_type) in entries {
        let pos = byte_offset_to_position(source, range.start);
        let length = (range.end - range.start) as u32;
        let delta_line = pos.line - prev_line;
        let delta_start = if delta_line == 0 {
            pos.character - prev_char
        } else {
            pos.character
        };
        tokens.push(SemanticToken {
            delta_line,
            delta_start,
            length,
            token_type,
            token_modifiers_bitset: 0,
        });
        prev_line = pos.line;
        prev_char = pos.character;
    }
    tokens
}

/// Formats `source` with `tyrus-fmt` and returns a single whole-document edit, or
/// `None` when it is already formatted. Kept separate from the async
/// `formatting` handler so the formatting logic is unit-testable without a
/// running server.
pub(super) fn format_document_edits(
    source: &str,
    config: &tyrus_fmt::config::Config,
) -> Option<Vec<TextEdit>> {
    let formatted = tyrus_fmt::format_source(source, config);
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
