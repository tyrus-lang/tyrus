//! Auto-import source resolution and text edit construction.

use super::*;

pub(super) fn import_source_for_export(
    current_path: Option<&Path>,
    export_uri: &Url,
) -> Option<String> {
    if export_uri.scheme() == "rsts" {
        return Some(export_uri.as_str().to_string());
    }
    let current_path = current_path?;
    let export_path = export_uri.to_file_path().ok()?;
    relative_module_source(current_path, &export_path)
}

pub(super) fn auto_import_edit(
    source: &str,
    analysis: &DocumentAnalysis,
    module: &str,
    name: &str,
) -> Option<TextEdit> {
    let imports = analysis
        .symbols
        .iter()
        .filter(|symbol| symbol.kind == SymbolKind::Import)
        .collect::<Vec<_>>();
    let mut grouped = HashMap::<String, Vec<String>>::new();
    for symbol in &imports {
        let source = symbol.import_source.as_ref()?;
        let imported = symbol.imported_name.as_deref().unwrap_or(&symbol.name);
        let specifier = if imported == symbol.name {
            imported.to_string()
        } else {
            format!("{imported} as {}", symbol.name)
        };
        grouped.entry(source.clone()).or_default().push(specifier);
    }
    grouped
        .entry(module.to_string())
        .or_default()
        .push(name.to_string());

    for specifiers in grouped.values_mut() {
        specifiers.sort_by_key(|specifier| specifier.to_ascii_lowercase());
        specifiers.dedup();
    }
    let mut native = grouped
        .iter()
        .filter(|(source, _)| source.starts_with("rsts:"))
        .collect::<Vec<_>>();
    native.sort_by_key(|(source, _)| source.trim_start_matches("rsts:").to_ascii_lowercase());
    let mut internal = grouped
        .iter()
        .filter(|(source, _)| !source.starts_with("rsts:"))
        .collect::<Vec<_>>();
    internal.sort_by_key(|(source, _)| internal_import_sort_key(source).to_ascii_lowercase());

    let render_group = |entries: &[(&String, &Vec<String>)]| {
        entries
            .iter()
            .map(|(source, specifiers)| {
                format!("import {{ {} }} from \"{source}\";", specifiers.join(", "))
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let mut groups = Vec::new();
    if !native.is_empty() {
        groups.push(render_group(&native));
    }
    if !internal.is_empty() {
        groups.push(render_group(&internal));
    }
    let new_text = format!("{}\n\n", groups.join("\n\n"));

    let statement_ranges = imports
        .iter()
        .filter_map(|symbol| import_statement_range(source, &symbol.declaration))
        .collect::<Vec<_>>();
    let (start, mut end) = match (
        statement_ranges.iter().map(|range| range.start).min(),
        statement_ranges.iter().map(|range| range.end).max(),
    ) {
        (Some(start), Some(end)) => (start, end),
        _ => (0, 0),
    };
    while end < source.len() && source.as_bytes()[end].is_ascii_whitespace() {
        end += 1;
    }
    Some(TextEdit {
        range: Range::new(
            byte_offset_to_position(source, start),
            byte_offset_to_position(source, end),
        ),
        new_text,
    })
}

pub(super) fn internal_import_sort_key(source: &str) -> &str {
    let mut normalized = source;
    while let Some(rest) = normalized
        .strip_prefix("../")
        .or_else(|| normalized.strip_prefix("./"))
    {
        normalized = rest;
    }
    normalized
}

pub(super) fn import_statement_range(
    source: &str,
    declaration: &std::ops::Range<usize>,
) -> Option<std::ops::Range<usize>> {
    let start = source[..declaration.start].rfind("import")?;
    let end = declaration.end + source[declaration.end..].find(';')? + 1;
    Some(start..end)
}
