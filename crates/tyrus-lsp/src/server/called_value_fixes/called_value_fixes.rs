use super::*;

/// Removes the empty parentheses of a call to something that is not a
/// function, such as the value of a signal.
pub(super) fn push_called_value_code_action(
    actions: &mut Vec<CodeActionOrCommand>,
    uri: &Url,
    source: &str,
    diagnostic: &Diagnostic,
) {
    if !diagnostic.message.ends_with("` is not callable") {
        return;
    }
    let start = position_to_byte_offset(source, diagnostic.range.start);
    let end = position_to_byte_offset(source, diagnostic.range.end);
    let (Some(name), Some(after)) = (source.get(start..end), source.get(end..)) else {
        return;
    };
    let opening = after.len() - after.trim_start().len();
    let Some(inside) = after[opening..].strip_prefix('(') else {
        return;
    };
    if !inside.trim_start().starts_with(')') {
        return;
    }
    let length = opening + 1 + (inside.len() - inside.trim_start().len()) + 1;
    actions.push(CodeActionOrCommand::CodeAction(CodeAction {
        title: format!("Use `{name}` without the parentheses"),
        kind: Some(CodeActionKind::QUICKFIX),
        diagnostics: Some(vec![diagnostic.clone()]),
        edit: Some(WorkspaceEdit {
            changes: Some(HashMap::from([(
                uri.clone(),
                vec![TextEdit {
                    range: Range {
                        start: diagnostic.range.end,
                        end: byte_offset_to_position(source, end + length),
                    },
                    new_text: String::new(),
                }],
            )])),
            ..WorkspaceEdit::default()
        }),
        is_preferred: Some(true),
        ..CodeAction::default()
    }));
}
