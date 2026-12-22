use super::*;

pub(super) const REFUSED_MARKUP: &str =
    "right logical operand must have type `boolean`, found `VNode`";

/// Rewrites `{condition && <element />}` as `{condition ? <element /> : <></>}`.
/// Offered only when the `&&` is the whole content of a JSX expression
/// container: anywhere else `? :` binds less tightly than its surroundings
/// and the rewrite could change what the expression means.
pub(super) fn push_conditional_markup_code_action(
    actions: &mut Vec<CodeActionOrCommand>,
    uri: &Url,
    source: &str,
    diagnostic: &Diagnostic,
) {
    if diagnostic.message != REFUSED_MARKUP {
        return;
    }
    let Some(element) = diagnostic.related_information.as_ref().and_then(|related| {
        related
            .iter()
            .find(|info| info.message.contains("renders only through"))
    }) else {
        return;
    };
    let start = position_to_byte_offset(source, diagnostic.range.start);
    let end = position_to_byte_offset(source, diagnostic.range.end);
    let element_start = position_to_byte_offset(source, element.location.range.start);
    let element_end = position_to_byte_offset(source, element.location.range.end);
    if !(start < element_start && element_start < element_end && element_end <= end) {
        return;
    }
    let (Some(before), Some(after)) = (source.get(..start), source.get(end..)) else {
        return;
    };
    if !before.trim_end().ends_with('{') || !after.trim_start().starts_with('}') {
        return;
    }
    let Some(condition) = source
        .get(start..element_start)
        .and_then(|text| text.trim_end().strip_suffix("&&"))
        .map(str::trim_end)
        .filter(|condition| !condition.is_empty())
    else {
        return;
    };
    let Some(markup) = source.get(element_start..element_end) else {
        return;
    };
    actions.push(CodeActionOrCommand::CodeAction(CodeAction {
        title: "Render the element with `? :` and an empty fragment".to_string(),
        kind: Some(CodeActionKind::QUICKFIX),
        diagnostics: Some(vec![diagnostic.clone()]),
        edit: Some(WorkspaceEdit {
            changes: Some(HashMap::from([(
                uri.clone(),
                vec![TextEdit {
                    range: diagnostic.range,
                    new_text: format!("{condition} ? {markup} : <></>"),
                }],
            )])),
            ..WorkspaceEdit::default()
        }),
        is_preferred: Some(true),
        ..CodeAction::default()
    }));
}
