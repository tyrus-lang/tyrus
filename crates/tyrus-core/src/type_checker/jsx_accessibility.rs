use super::*;
use crate::ast::{ExprKind, JsxElement, JsxFragment};

impl TypeChecker {
    pub(super) fn check_jsx_accessibility(&mut self, root: &JsxElement) {
        if root.span.is_dummy() || self.span_stack.last().copied() != Some(root.span) {
            return;
        }
        let mut ids = HashSet::default();
        let mut label_ids = HashSet::default();
        let mut labelable_ids = HashSet::default();
        collect_ids(root, &mut ids, &mut label_ids, &mut labelable_ids);
        self.check_accessibility_children(
            &[JsxChild::Element(Box::new(root.clone()))],
            &ids,
            &label_ids,
            &labelable_ids,
        );
    }

    pub(super) fn check_jsx_fragment_accessibility(&mut self, root: &JsxFragment) {
        if root.span.is_dummy() || self.span_stack.last().copied() != Some(root.span) {
            return;
        }
        let mut ids = HashSet::default();
        let mut label_ids = HashSet::default();
        let mut labelable_ids = HashSet::default();
        collect_ids_from_children(&root.children, &mut ids, &mut label_ids, &mut labelable_ids);
        self.check_accessibility_children(&root.children, &ids, &label_ids, &labelable_ids);
    }

    fn check_accessibility_children(
        &mut self,
        children: &[JsxChild],
        ids: &HashSet<String>,
        label_ids: &HashSet<String>,
        labelable_ids: &HashSet<String>,
    ) {
        for child in children {
            if let JsxChild::Element(element) = child {
                check_element_accessibility(
                    element,
                    ids,
                    label_ids,
                    labelable_ids,
                    false,
                    &mut |code, message, span, help| {
                        self.warning_at_with_help(code, message, span, vec![help]);
                    },
                );
            }
        }
    }
}

fn collect_ids(
    element: &JsxElement,
    ids: &mut HashSet<String>,
    label_ids: &mut HashSet<String>,
    labelable_ids: &mut HashSet<String>,
) {
    if let Some(id) = static_attribute(element, "id") {
        ids.insert(id.to_string());
        if matches!(
            element.tag.as_str(),
            "button" | "input" | "meter" | "output" | "progress" | "select" | "textarea"
        ) && !(element.tag == "input" && static_attribute(element, "type") == Some("hidden"))
        {
            labelable_ids.insert(id.to_string());
        }
    }
    if element.tag == "label"
        && let Some(id) = static_attribute(element, "for")
    {
        label_ids.insert(id.to_string());
    }
    collect_ids_from_children(&element.children, ids, label_ids, labelable_ids);
}

fn collect_ids_from_children(
    children: &[JsxChild],
    ids: &mut HashSet<String>,
    label_ids: &mut HashSet<String>,
    labelable_ids: &mut HashSet<String>,
) {
    for child in children {
        match child {
            JsxChild::Element(child) => collect_ids(child, ids, label_ids, labelable_ids),
            JsxChild::Fragment(fragment) => {
                collect_ids_from_children(&fragment.children, ids, label_ids, labelable_ids);
            }
            JsxChild::Text(_) | JsxChild::Expr(_) => {}
        }
    }
}

fn check_element_accessibility(
    element: &JsxElement,
    ids: &HashSet<String>,
    label_ids: &HashSet<String>,
    labelable_ids: &HashSet<String>,
    inside_label: bool,
    report: &mut impl FnMut(&'static str, String, Span, String),
) {
    let has_label = ["aria-label", "aria-labelledby", "title"]
        .iter()
        .any(|name| has_nonempty_attribute(element, name));
    let has_content_name = element.children.iter().any(child_has_name);
    let input = matches!(element.tag.as_str(), "input" | "select" | "textarea");
    let hidden_input =
        element.tag == "input" && static_attribute(element, "type") == Some("hidden");
    let image_input = element.tag == "input" && static_attribute(element, "type") == Some("image");
    let has_label = has_label || (image_input && has_nonempty_attribute(element, "alt"));
    let label_for = element
        .attributes
        .iter()
        .find(|attr| attr.name == "for")
        .and_then(|attr| static_attribute(element, "for").map(|value| (attr, value)));
    let explicit_label = static_attribute(element, "id").is_some_and(|id| label_ids.contains(id));

    if input && !hidden_input && !inside_label && !has_label && !has_content_name && !explicit_label
    {
        report(
            "E3313",
            format!("`<{}>` needs an accessible name", element.tag),
            element.span,
            "add an associated `<label>`, `aria-label`, or `aria-labelledby` to this control"
                .to_string(),
        );
    }

    if matches!(element.tag.as_str(), "button" | "a")
        && !(has_label || has_content_name)
        && !(element.tag == "a" && element.attributes.iter().all(|attr| attr.name != "href"))
    {
        report(
            "E3313",
            format!("`<{}>` needs an accessible name", element.tag),
            element.span,
            "add visible text, `aria-label`, or `aria-labelledby` to this element".to_string(),
        );
    }

    for name in [
        "aria-labelledby",
        "aria-describedby",
        "aria-controls",
        "aria-owns",
        "aria-flowto",
        "aria-details",
        "aria-errormessage",
    ] {
        if let Some(attr) = element.attributes.iter().find(|attr| attr.name == name)
            && let Some(value) = static_attribute(element, name)
        {
            for reference in value.split_ascii_whitespace() {
                if !ids.contains(reference) {
                    report(
                        "E3313",
                        format!("`{name}` references missing id `{reference}`"),
                        attr.span,
                        format!(
                            "add an element with `id=\"{reference}\"` or correct this reference"
                        ),
                    );
                }
            }
        }
    }

    if element.tag == "label"
        && let Some((attr, value)) = label_for
        && !labelable_ids.contains(value)
        && !element.children.iter().any(contains_form_control)
    {
        report(
            "E3313",
            format!(
                "`<label for=\"{value}\">` does not reference an element with `id=\"{value}\"`"
            ),
            attr.span,
            format!(
                "add `id=\"{value}\"` to the associated form control or update the `for` value"
            ),
        );
    }

    let click = element
        .attributes
        .iter()
        .find(|attr| attr.name == "onClick");
    let native_keyboard_element = matches!(
        element.tag.as_str(),
        "button" | "input" | "select" | "textarea" | "summary"
    ) || (element.tag == "a"
        && element.attributes.iter().any(|attr| attr.name == "href"));
    let keyboard_handler = element
        .attributes
        .iter()
        .any(|attr| matches!(attr.name.as_str(), "onKeyDown" | "onKeyUp"));
    if let Some(click) = click
        && element.tag.chars().next().is_some_and(char::is_lowercase)
        && !native_keyboard_element
        && !keyboard_handler
    {
        report(
            "E3313",
            format!("`<{} onClick>` has no keyboard interaction", element.tag),
            click.span,
            "add a keyboard handler or use a native interactive element such as `<button>`"
                .to_string(),
        );
    }

    for child in &element.children {
        if let JsxChild::Element(child) = child {
            check_element_accessibility(
                child,
                ids,
                label_ids,
                labelable_ids,
                inside_label || element.tag == "label",
                report,
            );
        }
    }
}

fn child_has_name(child: &JsxChild) -> bool {
    match child {
        JsxChild::Text(text) => !text.trim().is_empty(),
        JsxChild::Expr(_) => true,
        JsxChild::Element(element) => {
            ["aria-label", "title", "alt"]
                .iter()
                .any(|name| element.attributes.iter().any(|attr| attr.name == *name))
                || element.children.iter().any(child_has_name)
        }
        JsxChild::Fragment(fragment) => fragment.children.iter().any(child_has_name),
    }
}

fn contains_form_control(child: &JsxChild) -> bool {
    match child {
        JsxChild::Element(element) => {
            matches!(element.tag.as_str(), "input" | "select" | "textarea")
                || element.children.iter().any(contains_form_control)
        }
        JsxChild::Fragment(fragment) => fragment.children.iter().any(contains_form_control),
        JsxChild::Text(_) | JsxChild::Expr(_) => false,
    }
}

fn static_attribute<'a>(element: &'a JsxElement, name: &str) -> Option<&'a str> {
    let attr = element.attributes.iter().find(|attr| attr.name == name)?;
    match attr.value.as_ref()? {
        JsxAttributeValue::Str(value) => Some(value.as_str()),
        JsxAttributeValue::Expr(expr) => match expr.kind() {
            ExprKind::StrLit(value) => Some(value),
            _ => None,
        },
    }
}

fn has_nonempty_attribute(element: &JsxElement, name: &str) -> bool {
    let Some(attr) = element.attributes.iter().find(|attr| attr.name == name) else {
        return false;
    };
    match attr.value.as_ref() {
        Some(JsxAttributeValue::Str(value)) => !value.trim().is_empty(),
        Some(JsxAttributeValue::Expr(expr)) => match expr.kind() {
            ExprKind::StrLit(value) => !value.trim().is_empty(),
            _ => true,
        },
        None => false,
    }
}
