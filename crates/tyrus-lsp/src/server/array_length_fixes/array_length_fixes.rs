use super::*;

pub(super) const ARRAY_LENGTH_ASSIGNMENT: &str =
    "cannot assign to readonly property `length` of an array";

fn splice_rewrite(line: &str) -> Option<(std::ops::Range<usize>, String)> {
    let start = line.len() - line.trim_start().len();
    let rest = &line[start..];
    let receiver_len = rest
        .char_indices()
        .find(|(_, character)| !(character.is_alphanumeric() || matches!(character, '_' | '$')))
        .map_or(rest.len(), |(index, _)| index);
    let receiver = &rest[..receiver_len];
    if receiver.is_empty() || receiver.starts_with(|character: char| character.is_ascii_digit()) {
        return None;
    }
    let after_receiver = rest[receiver_len..].trim_start();
    let after_field = after_receiver
        .strip_prefix('.')?
        .trim_start()
        .strip_prefix("length")?;
    let after_operator = after_field.trim_start().strip_prefix('=')?;
    if after_operator.starts_with('=') {
        return None;
    }
    let semicolon = after_operator.find(';')?;
    let count = after_operator[..semicolon].trim();
    if count.is_empty() || !after_operator[semicolon + 1..].trim().is_empty() {
        return None;
    }
    let end = line.len() - after_operator.len() + semicolon;
    Some((start..end, format!("{receiver}.splice({count})")))
}

pub(super) fn push_array_length_splice_code_action(
    actions: &mut Vec<CodeActionOrCommand>,
    uri: &Url,
    source: &str,
    diagnostic: &Diagnostic,
) {
    let offset = position_to_byte_offset(source, diagnostic.range.start);
    let line_start = source[..offset].rfind('\n').map_or(0, |index| index + 1);
    let line_end = source[offset..]
        .find('\n')
        .map_or(source.len(), |index| offset + index);
    let Some((range, replacement)) = splice_rewrite(&source[line_start..line_end]) else {
        return;
    };
    let edit = TextEdit {
        range: Range {
            start: byte_offset_to_position(source, line_start + range.start),
            end: byte_offset_to_position(source, line_start + range.end),
        },
        new_text: replacement.clone(),
    };
    actions.push(CodeActionOrCommand::CodeAction(CodeAction {
        title: format!("Replace with `{replacement}`"),
        kind: Some(CodeActionKind::QUICKFIX),
        diagnostics: Some(vec![diagnostic.clone()]),
        edit: Some(WorkspaceEdit {
            changes: Some(HashMap::from([(uri.clone(), vec![edit])])),
            ..WorkspaceEdit::default()
        }),
        is_preferred: Some(true),
        ..CodeAction::default()
    }));
}
