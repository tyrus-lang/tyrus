use super::*;

use tyrus_core::analysis::{CONST_DECLARED_HERE, PARAMETER_DECLARED_HERE};

fn declaration(diagnostic: &Diagnostic, uri: &Url, suffix: &str) -> Option<Range> {
    diagnostic
        .related_information
        .as_ref()?
        .iter()
        .find(|related| related.location.uri == *uri && related.message.ends_with(suffix))
        .map(|related| related.location.range)
}

fn binding_name(diagnostic: &Diagnostic) -> Option<&str> {
    diagnostic.message.split('`').nth(1)
}

fn push_edit_action(
    actions: &mut Vec<CodeActionOrCommand>,
    uri: &Url,
    diagnostic: &Diagnostic,
    title: String,
    edit: TextEdit,
) {
    actions.push(CodeActionOrCommand::CodeAction(CodeAction {
        title,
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

pub(super) fn push_immutable_binding_code_action(
    actions: &mut Vec<CodeActionOrCommand>,
    uri: &Url,
    source: &str,
    diagnostic: &Diagnostic,
) {
    let Some(name) = binding_name(diagnostic) else {
        return;
    };
    // A shared reference refuses writes whatever its binding is declared
    // with, so neither `mut` nor `let` would fix it.
    if diagnostic.message.contains("through shared reference") {
        return;
    }
    if let Some(range) = declaration(diagnostic, uri, PARAMETER_DECLARED_HERE) {
        let start = position_to_byte_offset(source, range.start);
        let end = position_to_byte_offset(source, range.end);
        let opens_parameter = source[..start].trim_end().ends_with(['(', ',']);
        if source.get(start..end) != Some(name) || !opens_parameter {
            return;
        }
        push_edit_action(
            actions,
            uri,
            diagnostic,
            format!("Make `{name}` a `mut` parameter"),
            TextEdit {
                range: Range {
                    start: range.start,
                    end: range.start,
                },
                new_text: "mut ".to_string(),
            },
        );
        return;
    }
    let Some(range) = declaration(diagnostic, uri, CONST_DECLARED_HERE) else {
        return;
    };
    let start = position_to_byte_offset(source, range.start);
    let before = source[..start].trim_end();
    let Some(keyword_start) = before.strip_suffix("const").map(str::len) else {
        return;
    };
    let standalone = before[..keyword_start]
        .chars()
        .next_back()
        .is_none_or(|character| !(character.is_alphanumeric() || matches!(character, '_' | '$')));
    if source.get(start..position_to_byte_offset(source, range.end)) != Some(name) || !standalone {
        return;
    }
    push_edit_action(
        actions,
        uri,
        diagnostic,
        format!("Declare `{name}` with `let`"),
        TextEdit {
            range: Range {
                start: byte_offset_to_position(source, keyword_start),
                end: byte_offset_to_position(source, keyword_start + "const".len()),
            },
            new_text: "let".to_string(),
        },
    );
}
