//! Gives every local of an async function a name of its own.
//!
//! The resumable lowering keeps the locals that live across an `await` in one
//! heap frame, one slot per name, and binds them back by name at every
//! resumption. Two declarations of the same name, an inner block shadowing an
//! outer binding or two sibling loops each declaring `index`, would share that
//! slot: the inner one overwrote the outer value, which then read the inner one
//! after the block ended, and a slot owned by one and borrowed by the other was
//! released under the wrong rules.
//!
//! So before the lowering sees the body, every declaration whose name was
//! already declared in the same function is renamed to `name#shadowN`, and
//! every reference inside its scope follows. `#` cannot appear in an identifier
//! the lexer accepts, so the new name never collides with the program's own.
//! Closures are separate functions: a declaration in one is not renamed here,
//! and its parameters hide outer names, but a reference in its body to a
//! renamed binding it captures is renamed with it.

use super::*;
use tyrus_core::ast::{JsxChild, JsxElement, JsxFragment, MatchPattern, OnFailHandler};

const SHADOW_MARKER: &str = "#shadow";

/// The name a program wrote for a binding this pass may have renamed, such as
/// the field an object destructuring reads.
pub(crate) fn source_binding_name(name: &str) -> &str {
    name.split_once(SHADOW_MARKER)
        .map_or(name, |(source, _)| source)
}

pub(crate) fn rename_async_shadowed_locals(params: &[Param], body: &[Stmt]) -> Vec<Stmt> {
    let mut renamer = Renamer::default();
    renamer.scopes.push(HashMap::default());
    for param in params {
        for name in param.pattern.binding_names() {
            renamer.declare_identity(name);
            renamer.seen.insert(name.to_string());
        }
    }
    let mut body = body.to_vec();
    renamer.block(&mut body, true);
    body
}

#[derive(Default)]
struct Renamer {
    scopes: Vec<HashMap<String, String>>,
    seen: HashSet<String>,
    counter: usize,
}

impl Renamer {
    fn declare_identity(&mut self, name: &str) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_string(), name.to_string());
        }
    }

    /// Declares `name` in the innermost scope. In the function being lowered,
    /// a name declared before gets a fresh one; inside a closure the name only
    /// hides the outer binding.
    fn declare(&mut self, name: &mut String, renaming: bool) {
        let source = name.clone();
        if renaming && !self.seen.insert(source.clone()) {
            let fresh = format!("{source}{SHADOW_MARKER}{}", self.counter);
            self.counter += 1;
            if let Some(scope) = self.scopes.last_mut() {
                scope.insert(source, fresh.clone());
            }
            *name = fresh;
        } else {
            self.declare_identity(&source);
        }
    }

    fn resolve(&self, name: &mut String) {
        if let Some(current) = self
            .scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name.as_str()))
        {
            name.clone_from(current);
        }
    }

    fn block(&mut self, body: &mut [Stmt], renaming: bool) {
        self.scopes.push(HashMap::default());
        for statement in body {
            self.stmt(statement, renaming);
        }
        self.scopes.pop();
    }

    #[allow(clippy::too_many_lines)]
    fn stmt(&mut self, statement: &mut Stmt, renaming: bool) {
        match &mut statement.kind {
            StmtKind::VarDecl {
                name,
                value,
                onfail,
                ..
            } => {
                if let Some(value) = value {
                    self.expr(value, renaming);
                }
                // Inside an `onfail` handler the declared name is the error.
                self.declare(name, renaming);
                if let Some(onfail) = onfail {
                    match &mut onfail.handler {
                        OnFailHandler::Block(body) => self.block(body, renaming),
                        OnFailHandler::Expr(handler) => self.expr(handler, renaming),
                    }
                }
            }
            StmtKind::ArrayDestructure {
                bindings, value, ..
            }
            | StmtKind::ObjectDestructure {
                bindings, value, ..
            } => {
                self.expr(value, renaming);
                for binding in bindings {
                    self.declare(&mut binding.name, renaming);
                }
            }
            StmtKind::Assign { name, value, .. } => {
                self.resolve(name);
                self.expr(value, renaming);
            }
            StmtKind::IndexAssign { name, index, value } => {
                self.resolve(name);
                self.expr(index, renaming);
                self.expr(value, renaming);
            }
            StmtKind::FieldAssign { object, value, .. } => {
                self.expr(object, renaming);
                self.expr(value, renaming);
            }
            StmtKind::Return(value) | StmtKind::Break(value) => {
                if let Some(value) = value {
                    self.expr(value, renaming);
                }
            }
            StmtKind::Throw(value) | StmtKind::Expr(value) => self.expr(value, renaming),
            StmtKind::Continue => {}
            StmtKind::Defer { body, .. } => self.block(body, renaming),
            StmtKind::TryCatch {
                try_body,
                catch_binding,
                catch_body,
                finally_body,
                ..
            } => {
                self.block(try_body, renaming);
                self.scopes.push(HashMap::default());
                self.declare(catch_binding, renaming);
                self.block(catch_body, renaming);
                self.scopes.pop();
                if let Some(finally_body) = finally_body {
                    self.block(finally_body, renaming);
                }
            }
            StmtKind::While { cond, body } => {
                self.expr(cond, renaming);
                self.block(body, renaming);
            }
            StmtKind::DoWhile { body, cond } => {
                self.block(body, renaming);
                self.expr(cond, renaming);
            }
            StmtKind::For {
                init,
                cond,
                update,
                body,
            } => {
                self.scopes.push(HashMap::default());
                self.stmt(init, renaming);
                self.expr(cond, renaming);
                self.stmt(update, renaming);
                self.block(body, renaming);
                self.scopes.pop();
            }
            StmtKind::ForOf {
                name,
                iterable,
                body,
                ..
            } => {
                self.expr(iterable, renaming);
                self.scopes.push(HashMap::default());
                self.declare(name, renaming);
                self.block(body, renaming);
                self.scopes.pop();
            }
            StmtKind::ForIn { name, object, body } => {
                self.expr(object, renaming);
                self.scopes.push(HashMap::default());
                self.declare(name, renaming);
                self.block(body, renaming);
                self.scopes.pop();
            }
            StmtKind::Switch {
                expr,
                cases,
                default,
                ..
            } => {
                self.expr(expr, renaming);
                for case in cases {
                    self.expr(&mut case.value, renaming);
                    self.block(&mut case.body, renaming);
                }
                if let Some(default) = default {
                    self.block(default, renaming);
                }
            }
            StmtKind::Match {
                expr,
                arms,
                default,
                ..
            } => {
                self.expr(expr, renaming);
                for arm in arms {
                    self.scopes.push(HashMap::default());
                    self.pattern(&mut arm.pattern, renaming);
                    if let Some(guard) = &mut arm.guard {
                        self.expr(guard, renaming);
                    }
                    self.block(&mut arm.body, renaming);
                    self.scopes.pop();
                }
                if let Some(default) = default {
                    self.block(default, renaming);
                }
            }
        }
    }

    fn pattern(&mut self, pattern: &mut MatchPattern, renaming: bool) {
        match pattern {
            MatchPattern::Binding(name) => self.declare(name, renaming),
            MatchPattern::ResultVariant {
                binding: Some(name),
                ..
            } => self.declare(name, renaming),
            MatchPattern::Object(fields) => {
                for field in fields {
                    if let Some(literal) = &mut field.literal {
                        self.expr(literal, renaming);
                        continue;
                    }
                    let mut name = field.binding.clone().unwrap_or_else(|| field.key.clone());
                    self.declare(&mut name, renaming);
                    if name != field.key || field.binding.is_some() {
                        field.binding = Some(name);
                    }
                }
            }
            MatchPattern::Array { elements, .. } => {
                for element in elements {
                    self.pattern(&mut element.pattern, renaming);
                }
            }
            MatchPattern::Or(patterns) | MatchPattern::Tuple(patterns) => {
                for pattern in patterns {
                    self.pattern(pattern, renaming);
                }
            }
            MatchPattern::EnumVariant { binding, .. } => {
                if let Some(binding) = binding {
                    self.pattern(binding, renaming);
                }
            }
            MatchPattern::Lit(value) => self.expr(value, renaming),
            MatchPattern::Range { start, end, .. } => {
                if let Some(start) = start {
                    self.expr(start, renaming);
                }
                if let Some(end) = end {
                    self.expr(end, renaming);
                }
            }
            MatchPattern::Wildcard | MatchPattern::ResultVariant { binding: None, .. } => {}
        }
    }

    fn expr(&mut self, expression: &mut Expr, renaming: bool) {
        match &mut expression.kind {
            ExprKind::Ident(name) => self.resolve(name),
            ExprKind::Borrow { name, place, .. } => {
                self.resolve(name);
                if let Some(place) = place {
                    self.expr(place, renaming);
                }
            }
            ExprKind::FnCall { callee, args, .. } => {
                self.resolve(callee);
                for argument in args {
                    self.expr(argument, renaming);
                }
            }
            ExprKind::ArrowFn { params, body, .. } => {
                self.scopes.push(HashMap::default());
                for param in params.iter() {
                    for name in param.pattern.binding_names() {
                        self.declare_identity(name);
                    }
                }
                self.block(body, false);
                self.scopes.pop();
            }
            ExprKind::If {
                cond,
                then_block,
                else_block,
            } => {
                self.expr(cond, renaming);
                self.block(then_block, renaming);
                if let Some(else_block) = else_block {
                    self.block(else_block, renaming);
                }
            }
            ExprKind::Loop { body } => self.block(body, renaming),
            ExprKind::JsxElement(element) => self.jsx_element(element, renaming),
            ExprKind::JsxFragment(fragment) => self.jsx_fragment(fragment, renaming),
            _ => tyrus_core::ctfe::visit_expr_children_mut(expression, &mut |child| {
                self.expr(child, renaming);
            }),
        }
    }

    fn jsx_element(&mut self, element: &mut JsxElement, renaming: bool) {
        for attribute in &mut element.attributes {
            if let Some(tyrus_core::ast::JsxAttributeValue::Expr(value)) = &mut attribute.value {
                self.expr(value, renaming);
            }
        }
        self.jsx_children(&mut element.children, renaming);
    }

    fn jsx_fragment(&mut self, fragment: &mut JsxFragment, renaming: bool) {
        self.jsx_children(&mut fragment.children, renaming);
    }

    fn jsx_children(&mut self, children: &mut [JsxChild], renaming: bool) {
        for child in children {
            match child {
                JsxChild::Element(element) => self.jsx_element(element, renaming),
                JsxChild::Fragment(fragment) => self.jsx_fragment(fragment, renaming),
                JsxChild::Expr(value) => self.expr(value, renaming),
                JsxChild::Text(_) => {}
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/async_shadowing.rs"]
mod tests;
