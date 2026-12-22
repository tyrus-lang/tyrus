//! The names a closure reads or writes that it did not declare itself.
//!
//! The answer follows the scopes of the body, so a loop variable or a binding
//! of an inner block never counts as the outer binding of the same name, and
//! it goes through inner closures: what one of them needs from further out has
//! to pass through the closures around it.

use crate::ast::{
    Expr, ExprKind, JsxAttribute, JsxAttributeValue, JsxChild, MatchArm, MatchPattern,
    OnFailHandler, Param, Stmt, StmtKind,
};
use crate::collections::HashSet;

/// The names a closure with these parameters and this body takes from outside.
pub fn closure_free_names(params: &[Param], body: &[Stmt]) -> HashSet<String> {
    let mut walk = Walk::default();
    walk.closure(params, body);
    walk.free
}

#[derive(Default)]
struct Walk {
    free: HashSet<String>,
    scopes: Vec<HashSet<String>>,
}

impl Walk {
    fn mention(&mut self, name: &str) {
        if !self.scopes.iter().any(|scope| scope.contains(name)) {
            self.free.insert(name.to_string());
        }
    }

    fn declare(&mut self, name: &str) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_string());
        }
    }

    fn scoped(&mut self, inside: impl FnOnce(&mut Self)) {
        self.scopes.push(HashSet::default());
        inside(self);
        self.scopes.pop();
    }

    fn closure(&mut self, params: &[Param], body: &[Stmt]) {
        self.scoped(|walk| {
            for param in params {
                for name in param.pattern.binding_names() {
                    walk.declare(name);
                }
            }
            for param in params {
                if let Some(default) = &param.default_value {
                    walk.expr(default);
                }
            }
            walk.block(body);
        });
    }

    fn block(&mut self, body: &[Stmt]) {
        self.scoped(|walk| {
            for stmt in body {
                walk.stmt(stmt);
            }
        });
    }

    #[allow(clippy::too_many_lines, reason = "a flat dispatch over the statements")]
    fn stmt(&mut self, stmt: &Stmt) {
        match stmt.kind() {
            StmtKind::VarDecl {
                name,
                value,
                onfail,
                ..
            } => {
                if let Some(value) = value {
                    self.expr(value);
                }
                self.declare(name);
                if let Some(onfail) = onfail {
                    match &onfail.handler {
                        OnFailHandler::Expr(handler) => self.expr(handler),
                        OnFailHandler::Block(body) => self.block(body),
                    }
                }
            }
            StmtKind::ArrayDestructure {
                bindings, value, ..
            }
            | StmtKind::ObjectDestructure {
                bindings, value, ..
            } => {
                self.expr(value);
                for binding in bindings {
                    self.declare(&binding.name);
                }
            }
            StmtKind::Assign { name, value, .. } => {
                self.mention(name);
                self.expr(value);
            }
            StmtKind::IndexAssign { name, index, value } => {
                self.mention(name);
                self.expr(index);
                self.expr(value);
            }
            StmtKind::FieldAssign { object, value, .. } => {
                self.expr(object);
                self.expr(value);
            }
            StmtKind::Return(value) | StmtKind::Break(value) => {
                if let Some(value) = value {
                    self.expr(value);
                }
            }
            StmtKind::Continue => {}
            StmtKind::Defer { body, .. } => self.block(body),
            StmtKind::Throw(value) | StmtKind::Expr(value) => self.expr(value),
            StmtKind::TryCatch {
                try_body,
                catch_binding,
                catch_body,
                finally_body,
                ..
            } => {
                self.block(try_body);
                self.scoped(|walk| {
                    walk.declare(catch_binding);
                    walk.block(catch_body);
                });
                if let Some(body) = finally_body {
                    self.block(body);
                }
            }
            StmtKind::While { cond, body } | StmtKind::DoWhile { body, cond } => {
                self.expr(cond);
                self.block(body);
            }
            StmtKind::For {
                init,
                cond,
                update,
                body,
            } => self.scoped(|walk| {
                walk.stmt(init);
                walk.expr(cond);
                walk.stmt(update);
                walk.block(body);
            }),
            StmtKind::ForOf {
                name,
                iterable: source,
                body,
                ..
            }
            | StmtKind::ForIn {
                name,
                object: source,
                body,
            } => {
                self.expr(source);
                self.scoped(|walk| {
                    walk.declare(name);
                    walk.block(body);
                });
            }
            StmtKind::Switch {
                expr,
                cases,
                default,
                ..
            } => {
                self.expr(expr);
                for case in cases {
                    self.expr(&case.value);
                    self.block(&case.body);
                }
                if let Some(body) = default {
                    self.block(body);
                }
            }
            StmtKind::Match {
                expr,
                arms,
                default,
                ..
            } => {
                self.expr(expr);
                for arm in arms {
                    self.arm(arm);
                }
                if let Some(body) = default {
                    self.block(body);
                }
            }
        }
    }

    fn arm(&mut self, arm: &MatchArm) {
        self.scoped(|walk| {
            walk.pattern_values(&arm.pattern);
            for name in arm.pattern.binding_names() {
                walk.declare(name);
            }
            if let Some(guard) = &arm.guard {
                walk.expr(guard);
            }
            walk.block(&arm.body);
        });
    }

    fn pattern_values(&mut self, pattern: &MatchPattern) {
        match pattern {
            MatchPattern::Lit(value) => self.expr(value),
            MatchPattern::Object(fields) => {
                for literal in fields.iter().filter_map(|field| field.literal.as_ref()) {
                    self.expr(literal);
                }
            }
            MatchPattern::Array { elements, .. } => {
                for element in elements {
                    self.pattern_values(&element.pattern);
                }
            }
            MatchPattern::Tuple(patterns) | MatchPattern::Or(patterns) => {
                for pattern in patterns {
                    self.pattern_values(pattern);
                }
            }
            MatchPattern::Range { start, end, .. } => {
                for bound in [start, end].into_iter().flatten() {
                    self.expr(bound);
                }
            }
            MatchPattern::EnumVariant {
                binding: Some(binding),
                ..
            } => self.pattern_values(binding),
            MatchPattern::EnumVariant { binding: None, .. }
            | MatchPattern::Binding(_)
            | MatchPattern::ResultVariant { .. }
            | MatchPattern::Wildcard => {}
        }
    }

    fn expr(&mut self, expr: &Expr) {
        match expr.kind() {
            ExprKind::Ident(name) => self.mention(name),
            ExprKind::Borrow { name, place, .. } => {
                self.mention(name);
                if let Some(place) = place {
                    self.expr(place);
                }
            }
            ExprKind::FnCall { callee, args, .. } => {
                self.mention(callee);
                for arg in args {
                    self.expr(arg);
                }
            }
            ExprKind::ArrowFn { params, body, .. } => self.closure(params, body),
            ExprKind::If {
                cond,
                then_block,
                else_block,
            } => {
                self.expr(cond);
                self.block(then_block);
                if let Some(body) = else_block {
                    self.block(body);
                }
            }
            ExprKind::Loop { body } => self.block(body),
            ExprKind::JsxElement(element) => {
                self.jsx(&element.tag, &element.attributes, &element.children);
            }
            ExprKind::JsxFragment(fragment) => self.jsx("", &[], &fragment.children),
            _ => {
                let mut children = Vec::new();
                crate::ctfe::visit_expr_children(expr, &mut |child| children.push(child));
                for child in children {
                    self.expr(child);
                }
            }
        }
    }

    fn jsx(&mut self, tag: &str, attributes: &[JsxAttribute], children: &[JsxChild]) {
        if tag.starts_with(|first: char| first.is_ascii_uppercase()) {
            self.mention(tag);
        }
        for attribute in attributes {
            if let Some(JsxAttributeValue::Expr(value)) = &attribute.value {
                self.expr(value);
            }
        }
        for child in children {
            match child {
                JsxChild::Element(element) => {
                    self.jsx(&element.tag, &element.attributes, &element.children);
                }
                JsxChild::Fragment(fragment) => self.jsx("", &[], &fragment.children),
                JsxChild::Expr(value) => self.expr(value),
                JsxChild::Text(_) => {}
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/free_names.rs"]
mod tests;
