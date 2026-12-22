use super::*;
use crate::ast::{Expr, ExprKind, JsxElement, JsxFragment};

/// What a JSX tag names among the branching components of `tyrus:web`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Branching {
    Switch,
    Match,
    Other,
}

impl TypeChecker {
    /// `<Switch>` looks only at the `<Match>` elements written directly
    /// inside it, and a `<Match>` anywhere else renders nothing useful, so
    /// both are refused where they are written.
    pub(super) fn check_jsx_branches(&mut self, root: &JsxElement) {
        if root.span.is_dummy() || self.span_stack.last().copied() != Some(root.span) {
            return;
        }
        self.check_branch_element(root, false);
    }

    pub(super) fn check_jsx_fragment_branches(&mut self, root: &JsxFragment) {
        if root.span.is_dummy() || self.span_stack.last().copied() != Some(root.span) {
            return;
        }
        self.check_branch_children(&root.children, None);
    }

    fn branching(&self, tag: &str) -> Branching {
        match self.import_targets.get(tag).map(String::as_str) {
            Some("Switch") => Branching::Switch,
            Some("Match") => Branching::Match,
            _ => Branching::Other,
        }
    }

    fn check_branch_element(&mut self, element: &JsxElement, inside_switch: bool) {
        let kind = self.branching(&element.tag);
        if kind == Branching::Match && !inside_switch {
            self.error_at_with_help(
                "E3327",
                format!(
                    "`<{}>` only works written directly inside `<Switch>`",
                    element.tag
                ),
                tag_span(element),
                vec![
                    "wrap the branches in `<Switch>`, or use `<Show when={...}>` for a single condition".to_string(),
                ],
            );
        }
        let switch = (kind == Branching::Switch).then(|| tag_span(element));
        self.check_branch_children(&element.children, switch);
    }

    fn check_branch_children(&mut self, children: &[JsxChild], switch: Option<Span>) {
        let inside_switch = switch.is_some();
        for child in children {
            match child {
                JsxChild::Element(element) => {
                    if inside_switch && self.branching(&element.tag) != Branching::Match {
                        self.refuse_switch_child(
                            tag_span(element),
                            &format!("`<{}>`", element.tag),
                            switch,
                        );
                    }
                    self.check_branch_element(element, inside_switch);
                }
                JsxChild::Fragment(fragment) => {
                    if inside_switch {
                        self.refuse_switch_child(fragment.span, "a fragment", switch);
                    }
                    self.check_branch_children(&fragment.children, None);
                }
                JsxChild::Expr(expr) if inside_switch => {
                    self.refuse_switch_child(expr.span, "an expression", switch);
                }
                JsxChild::Expr(_) | JsxChild::Text(_) => {}
            }
        }
    }

    /// `condition && <element />` is refused because `&&` produces a
    /// `boolean`; the help names the two forms that render conditionally.
    pub(super) fn explain_conditional_markup(&mut self, right: &Expr) {
        let (element, sample) = match right.kind() {
            ExprKind::JsxElement(element) => (
                format!("<{}>", element.tag),
                format!("<{0}>...</{0}>", element.tag),
            ),
            ExprKind::JsxFragment(_) => ("<>".to_string(), "<>...</>".to_string()),
            _ => return,
        };
        let Some(last) = self.diagnostics.last_mut() else {
            return;
        };
        last.help = vec![format!(
            "`&&` produces a `boolean` and does not render `{element}`; write `condition ? {sample} : <></>`, or wrap `{element}` in `<Show when={{condition}}>`"
        )];
        if !right.span.is_dummy() {
            last.related.push((
                right.span,
                format!("`{element}` renders only through `? :` or `<Show>`"),
            ));
        }
    }

    fn refuse_switch_child(&mut self, span: Span, written: &str, switch: Option<Span>) {
        self.error_at_with_help(
            "E3326",
            format!("`<Switch>` only reads `<Match>` children, found {written}"),
            span,
            vec![
                "write each branch as `<Match when={...}>` directly inside `<Switch>`; a component that returns `<Match>` is not read".to_string(),
            ],
        );
        if let (Some(switch), Some(last)) = (switch, self.diagnostics.last_mut()) {
            last.related.push((
                switch,
                "this `<Switch>` reads only its `<Match>` children".to_string(),
            ));
        }
    }
}

/// The name of the tag in the opening `<Tag`.
fn tag_span(element: &JsxElement) -> Span {
    let start = element.span.start + 1;
    Span::new(start, start + element.tag.len())
}
