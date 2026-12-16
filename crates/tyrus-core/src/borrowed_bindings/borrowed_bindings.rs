//! Which bindings need a value of their own instead of an alias.
//!
//! `const row = rows[0]` copies the header of the element and not what it
//! points to, which costs nothing and is right for as long as `rows` keeps that
//! element. When the rest of the block replaces the element, empties the array
//! or assigns `row` itself, the alias names memory that was released. Those
//! bindings, and only those, take a copy.
//!
//! The question is asked by name and not by type: a name that is declared again
//! in an inner block, or a value that turns out to be a number, only marks a
//! binding the code generator then finds nothing to copy for. Every mistake
//! here has to be in that direction, because the other one reads freed memory.

use crate::ast::{Expr, ExprKind, Item, OnFailHandler, Program, Stmt, StmtKind};
use crate::collections::{HashMap, HashSet};
use crate::escape_analysis::{child_expressions, nested_bodies};
use crate::mentions::mention_expr;
use crate::span::Span;
use crate::type_checker::is_mutating_method;

/// What the body of a `for...of` does to the collection it iterates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum IterationChange {
    /// It replaces elements in place, so the buffer stays where it is.
    Elements,
    /// It may replace or resize the buffer the loop is reading.
    Buffer,
}

#[derive(Debug, Default, Clone)]
pub struct BorrowedBindings {
    sources: HashSet<Span>,
    reassigned: HashSet<Span>,
    iterations: HashMap<Span, IterationChange>,
    names: Vec<String>,
}

impl BorrowedBindings {
    /// Whether something the initializer at `span` reads changes while the
    /// binding is alive.
    pub fn source_changes(&self, span: Span) -> bool {
        self.sources.contains(&span)
    }

    /// Whether the binding declared at `span` is itself assigned or mutated.
    pub fn binding_changes(&self, span: Span) -> bool {
        self.reassigned.contains(&span)
    }

    /// What the `for...of` at `span` does to its own iterable.
    pub fn iteration_change(&self, span: Span) -> Option<IterationChange> {
        self.iterations.get(&span).copied()
    }

    pub fn names(&self) -> &[String] {
        &self.names
    }
}

pub fn analyze(program: &Program) -> BorrowedBindings {
    let mut analysis = Analysis {
        result: BorrowedBindings::default(),
        mutable_globals: program
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Stmt(stmt) => match stmt.kind() {
                    StmtKind::VarDecl {
                        mutable: true,
                        name,
                        ..
                    } => Some(name.clone()),
                    _ => None,
                },
                _ => None,
            })
            .collect(),
    };
    for item in &program.items {
        if let Item::FnDecl { body, .. } = item {
            analysis.block(body);
        }
    }
    let top_level: Vec<&Stmt> = program
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Stmt(stmt) => Some(stmt),
            _ => None,
        })
        .collect();
    analysis.statements(top_level.into_iter());
    analysis.result
}

/// The names some code may change, and whether it calls anything that could
/// change a module variable.
#[derive(Debug, Default, Clone)]
struct Changes {
    names: HashMap<String, IterationChange>,
    calls: bool,
}

impl Changes {
    fn record(&mut self, name: &str, change: IterationChange) {
        self.names
            .entry(name.to_string())
            .and_modify(|current| *current = (*current).max(change))
            .or_insert(change);
    }

    fn merge(&mut self, other: Changes) {
        for (name, change) in other.names {
            self.record(&name, change);
        }
        self.calls |= other.calls;
    }
}

struct Analysis {
    result: BorrowedBindings,
    mutable_globals: HashSet<String>,
}

impl Analysis {
    fn block(&mut self, body: &[Stmt]) -> Changes {
        self.statements(body.iter())
    }

    /// Walks a block backwards, so that at each declaration the changes already
    /// collected are exactly the ones that run while the binding is alive.
    fn statements<'a>(&mut self, statements: impl DoubleEndedIterator<Item = &'a Stmt>) -> Changes {
        let mut after = Changes::default();
        for stmt in statements.rev() {
            let (names, value): (Vec<&String>, &Expr) = match stmt.kind() {
                StmtKind::VarDecl {
                    name,
                    value: Some(value),
                    ..
                } => (vec![name], value),
                StmtKind::ArrayDestructure {
                    bindings, value, ..
                }
                | StmtKind::ObjectDestructure {
                    bindings, value, ..
                } => (
                    bindings.iter().map(|binding| &binding.name).collect(),
                    value,
                ),
                _ => {
                    let changes = self.statement(stmt);
                    after.merge(changes);
                    continue;
                }
            };
            let reassigned = names.iter().any(|name| after.names.contains_key(*name));
            let source_changes = self.change_to(value, &after).is_some();
            if reassigned {
                self.result.reassigned.insert(stmt.span);
            }
            if source_changes {
                self.result.sources.insert(stmt.span);
            }
            if reassigned || source_changes {
                self.result.names.extend(names.into_iter().cloned());
            }
            let changes = self.statement(stmt);
            after.merge(changes);
        }
        after
    }

    /// The strongest change `changes` makes to anything `value` reads.
    fn change_to(&self, value: &Expr, changes: &Changes) -> Option<IterationChange> {
        let mut found = None;
        mention_expr(value, &mut |name| {
            found = found.max(changes.names.get(name).copied());
            if changes.calls && self.mutable_globals.contains(name) {
                found = Some(IterationChange::Buffer);
            }
        });
        found
    }

    fn statement(&mut self, stmt: &Stmt) -> Changes {
        let mut changes = Changes::default();
        match stmt.kind() {
            StmtKind::VarDecl { value, onfail, .. } => {
                if let Some(value) = value {
                    record_move(value, &mut changes);
                    self.expr(value, &mut changes);
                }
                if let Some(onfail) = onfail {
                    match &onfail.handler {
                        OnFailHandler::Expr(expr) => self.expr(expr, &mut changes),
                        OnFailHandler::Block(body) => changes.merge(self.block(body)),
                    }
                }
            }
            StmtKind::Assign { name, value, .. } => {
                changes.record(name, IterationChange::Buffer);
                record_move(value, &mut changes);
                self.expr(value, &mut changes);
            }
            StmtKind::IndexAssign { name, index, value } => {
                changes.record(name, IterationChange::Elements);
                self.expr(index, &mut changes);
                self.expr(value, &mut changes);
            }
            StmtKind::FieldAssign { object, value, .. } => {
                // `box.items = []` replaces the buffer a loop over `box.items`
                // is reading, while `items[0].name = ""` only changes an
                // element of `items`.
                let change = if reads_an_element(object) {
                    IterationChange::Elements
                } else {
                    IterationChange::Buffer
                };
                record_root(object, change, &mut changes);
                self.expr(object, &mut changes);
                self.expr(value, &mut changes);
            }
            StmtKind::Return(value) | StmtKind::Break(value) => {
                if let Some(value) = value {
                    self.expr(value, &mut changes);
                }
            }
            StmtKind::Throw(value)
            | StmtKind::Expr(value)
            | StmtKind::ArrayDestructure { value, .. }
            | StmtKind::ObjectDestructure { value, .. } => self.expr(value, &mut changes),
            StmtKind::While { cond, .. } | StmtKind::DoWhile { cond, .. } => {
                self.expr(cond, &mut changes);
            }
            StmtKind::For {
                init, cond, update, ..
            } => {
                changes.merge(self.statement(init));
                self.expr(cond, &mut changes);
                changes.merge(self.statement(update));
            }
            StmtKind::ForOf { iterable, .. } => self.expr(iterable, &mut changes),
            StmtKind::ForIn { object, .. } => self.expr(object, &mut changes),
            StmtKind::Switch { expr, cases, .. } => {
                self.expr(expr, &mut changes);
                for case in cases {
                    self.expr(&case.value, &mut changes);
                }
            }
            StmtKind::Match { expr, arms, .. } => {
                self.expr(expr, &mut changes);
                for guard in arms.iter().filter_map(|arm| arm.guard.as_ref()) {
                    self.expr(guard, &mut changes);
                }
            }
            StmtKind::Defer { body, .. } => changes.merge(self.block(body)),
            StmtKind::TryCatch { .. } | StmtKind::Continue => {}
        }
        for body in nested_bodies(stmt) {
            let inner = self.block(body);
            if let StmtKind::ForOf { iterable, .. } = stmt.kind()
                && let Some(change) = self.change_to(iterable, &inner)
            {
                self.result.iterations.insert(stmt.span, change);
            }
            changes.merge(inner);
        }
        changes
    }

    fn expr(&mut self, expr: &Expr, changes: &mut Changes) {
        match expr.kind() {
            ExprKind::Borrow {
                name,
                mutable: true,
                ..
            } => changes.record(name, IterationChange::Buffer),
            ExprKind::MethodCall { object, method, .. }
            | ExprKind::OptionalMethodCall { object, method, .. } => {
                changes.calls = true;
                if is_mutating_method(method) {
                    record_root(object, IterationChange::Buffer, changes);
                }
            }
            ExprKind::FnCall { callee, args, .. } => {
                changes.calls = true;
                if crate::memory::changes_its_arguments(callee) {
                    for arg in args {
                        record_root(arg, IterationChange::Buffer, changes);
                    }
                }
            }
            ExprKind::CallValue { .. } => changes.calls = true,
            ExprKind::ArrowFn { body, .. } | ExprKind::Loop { body } => {
                changes.merge(self.block(body));
            }
            ExprKind::If {
                cond,
                then_block,
                else_block,
            } => {
                self.expr(cond, changes);
                changes.merge(self.block(then_block));
                if let Some(else_block) = else_block {
                    changes.merge(self.block(else_block));
                }
            }
            _ => {}
        }
        for child in child_expressions(expr) {
            self.expr(child, changes);
        }
    }
}

/// `const taken = rows` moves the array into a binding that may end before the
/// aliases of its elements do.
fn record_move(value: &Expr, changes: &mut Changes) {
    if let ExprKind::Ident(name) = value.kind() {
        changes.record(name, IterationChange::Buffer);
    }
}

fn record_root(place: &Expr, change: IterationChange, changes: &mut Changes) {
    match place.kind() {
        ExprKind::Ident(name) | ExprKind::Borrow { name, .. } => changes.record(name, change),
        ExprKind::FieldAccess { object, .. }
        | ExprKind::OptionalFieldAccess { object, .. }
        | ExprKind::IndexAccess { object, .. } => record_root(object, change, changes),
        ExprKind::Unwrap(inner) => record_root(inner, change, changes),
        _ => {}
    }
}

fn reads_an_element(place: &Expr) -> bool {
    match place.kind() {
        ExprKind::IndexAccess { .. } => true,
        ExprKind::FieldAccess { object, .. } | ExprKind::OptionalFieldAccess { object, .. } => {
            reads_an_element(object)
        }
        _ => false,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/borrowed_bindings.rs"]
mod tests;
