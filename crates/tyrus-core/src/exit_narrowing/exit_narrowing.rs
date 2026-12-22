//! What an `if` that leaves its block says about the statements after it.
//!
//! `if (typeof value === "string") { return value; }` leaves only the other
//! variants for the rest of the block. That holds for as long as nothing after
//! the `if` assigns the binding its condition reads, which is all this looks
//! at: a binding assigned there, or inside any closure, keeps its whole type.
//! The type checker and the code generator both ask here, so they agree on
//! which statements see the narrower type.

use crate::ast::{BinOp, Expr, ExprKind, Param, Stmt, StmtKind, Type};
use crate::collections::{HashMap, HashSet};
use crate::escape_analysis::{child_expressions, nested_bodies};
use crate::mentions::mention_expr;
use crate::span::Span;
use std::rc::Rc;

/// A condition known to hold, or not to hold, wherever it applies.
#[derive(Debug, Clone, PartialEq)]
pub struct KnownCondition {
    pub condition: Expr,
    pub holds: bool,
}

#[derive(Debug, Default, Clone)]
pub struct ExitNarrowing {
    after: HashMap<Span, bool>,
    within: HashMap<Span, Vec<Rc<KnownCondition>>>,
    changeable: HashSet<Span>,
}

impl ExitNarrowing {
    /// Whether the condition of the `if` written at `span` holds after it.
    /// `None` when both of its branches go on, or the answer may change.
    pub fn after(&self, span: Span) -> Option<bool> {
        self.after.get(&span).copied()
    }

    /// What is settled for the statement or the awaited expression at `span`:
    /// by an earlier `if`, or by the one whose branch it is in.
    pub fn within(&self, span: Span) -> Option<&Vec<Rc<KnownCondition>>> {
        self.within.get(&span)
    }

    /// Whether the field read at `span` belongs to a binding the program may
    /// change. Testing one settles nothing about the reads after it.
    pub fn is_changeable(&self, span: Span) -> bool {
        self.changeable.contains(&span)
    }

    /// Adds what the statements of `body` say about the ones after them.
    pub fn learn(&mut self, params: &[Param], body: &[Stmt]) {
        let mut bindings = params.iter().flat_map(parameter_bindings).collect();
        self.mark_changeable(body, &mut bindings);
        let mut closure_assigned = HashSet::default();
        for statement in body {
            assigned_names(statement, false, &mut closure_assigned);
        }
        self.block(body, &[], &closure_assigned);
    }

    /// Finds the field reads of bindings that may change, `bindings` being the
    /// ones in scope.
    fn mark_changeable(&mut self, body: &[Stmt], bindings: &mut Vec<(String, bool)>) {
        let outer = bindings.len();
        for statement in body {
            let around = bindings.len();
            if let StmtKind::For { init, .. } = statement.kind() {
                bindings.extend(declared_bindings(init));
            }
            for expr in statement_expressions(statement) {
                self.mark_changeable_in(expr, bindings);
            }
            let changing_element =
                matches!(statement.kind(), StmtKind::ForOf { mutable: true, .. });
            bindings.extend(
                bound_inside(statement)
                    .into_iter()
                    .filter(|_| !matches!(statement.kind(), StmtKind::For { .. }))
                    .map(|name| (name.to_string(), changing_element)),
            );
            for nested in nested_bodies(statement)
                .into_iter()
                .chain([deferred_body(statement)])
            {
                self.mark_changeable(nested, bindings);
            }
            bindings.truncate(around);
            bindings.extend(declared_bindings(statement));
        }
        bindings.truncate(outer);
    }

    fn mark_changeable_in(&mut self, expr: &Expr, bindings: &mut Vec<(String, bool)>) {
        if matches!(expr.kind(), ExprKind::FieldAccess { .. })
            && let Some(root) = crate::ast::place_root_ident(expr)
            && bindings
                .iter()
                .rev()
                .find(|(name, _)| name == root)
                .is_some_and(|(_, changes)| *changes)
        {
            self.changeable.insert(expr.span);
        }
        if let ExprKind::If { cond, .. } = expr.kind() {
            self.mark_changeable_in(cond, bindings);
        }
        let around = bindings.len();
        if let ExprKind::ArrowFn { params, .. } = expr.kind() {
            bindings.extend(params.iter().flat_map(parameter_bindings));
        }
        for body in expression_bodies(expr) {
            self.mark_changeable(body, bindings);
        }
        bindings.truncate(around);
        for child in child_expressions(expr) {
            self.mark_changeable_in(child, bindings);
        }
    }

    fn block(
        &mut self,
        body: &[Stmt],
        known: &[Rc<KnownCondition>],
        closure_assigned: &HashSet<String>,
    ) {
        let mut known = known.to_vec();
        for (index, statement) in body.iter().enumerate() {
            if !known.is_empty() && !statement.span.is_dummy() {
                self.within.insert(statement.span, known.clone());
            }
            let inner = not_mentioning(&known, &bound_inside(statement));
            let inner = match statement.kind() {
                StmtKind::While { cond, .. } | StmtKind::For { cond, .. } => {
                    known_in_branch(cond, true, &inner, closure_assigned)
                }
                _ => inner,
            };
            for nested in nested_bodies(statement) {
                self.block(nested, &inner, closure_assigned);
            }
            for expr in statement_expressions(statement) {
                self.expression(expr, &known, closure_assigned);
            }
            for expr in header_conditions(statement) {
                if !known.is_empty() && !expr.span.is_dummy() {
                    self.within.insert(expr.span, known.clone());
                }
            }
            known = not_mentioning(&known, &bound_after(statement));
            let mut changed = HashSet::default();
            assigned_names(statement, true, &mut changed);
            known.retain(|entry| !may_change(&entry.condition, &changed));
            let StmtKind::Expr(expr) = statement.kind() else {
                continue;
            };
            let Some((condition, holds)) = settled_condition(expr) else {
                continue;
            };
            let mut changes = closure_assigned.clone();
            for later in &body[index + 1..] {
                assigned_names(later, true, &mut changes);
            }
            if may_change(condition, &changes) {
                continue;
            }
            self.after.insert(expr.span, holds);
            known.extend(known_conditions(condition, holds));
        }
    }

    fn expression(
        &mut self,
        expr: &Expr,
        known: &[Rc<KnownCondition>],
        closure_assigned: &HashSet<String>,
    ) {
        match expr.kind() {
            ExprKind::If {
                cond,
                then_block,
                else_block,
            } => {
                self.expression(cond, known, closure_assigned);
                let else_block = else_block.as_deref().unwrap_or_default();
                for (body, holds) in [(then_block.as_slice(), true), (else_block, false)] {
                    let known = known_in_branch(cond, holds, known, closure_assigned);
                    self.block(body, &known, closure_assigned);
                }
            }
            ExprKind::ArrowFn { params, body, .. } => {
                let names = params
                    .iter()
                    .flat_map(|param| param.pattern.binding_names())
                    .collect::<Vec<_>>();
                self.block(body, &not_mentioning(known, &names), closure_assigned);
            }
            ExprKind::Loop { body } => self.block(body, known, closure_assigned),
            ExprKind::Await(awaited) if !known.is_empty() && !awaited.span.is_dummy() => {
                self.within.insert(awaited.span, known.to_vec());
            }
            _ => {}
        }
        for child in child_expressions(expr) {
            self.expression(child, known, closure_assigned);
        }
    }
}

/// The conditions a statement evaluates around the statements inside it.
fn header_conditions(statement: &Stmt) -> Vec<&Expr> {
    match statement.kind() {
        StmtKind::While { cond, .. }
        | StmtKind::DoWhile { cond, .. }
        | StmtKind::For { cond, .. } => vec![cond],
        StmtKind::Expr(expr) => match expr.kind() {
            ExprKind::If { cond, .. } => vec![cond],
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// Whether one of `changes` may change the answer of `condition`. Writing to
/// a field leaves the binding as present as it was.
fn may_change(condition: &Expr, changes: &HashSet<String>) -> bool {
    let mut asks_presence = condition;
    while let ExprKind::Not(inner) = asks_presence.kind() {
        asks_presence = inner;
    }
    let reads_value = !matches!(asks_presence.kind(), ExprKind::Ident(_));
    let mut changed = false;
    mention_expr(condition, &mut |name| {
        changed |=
            changes.contains(name) || reads_value && changes.contains(&written_field_marker(name));
    });
    changed
}

/// Stands for "a field of `root` was written" among the assigned names.
fn written_field_marker(root: &str) -> String {
    format!("{root}.")
}

/// What a branch knows: the condition that led to it too, until a statement
/// changes what the condition reads.
fn known_in_branch(
    condition: &Expr,
    holds: bool,
    known: &[Rc<KnownCondition>],
    closure_assigned: &HashSet<String>,
) -> Vec<Rc<KnownCondition>> {
    let mut known = known.to_vec();
    if !may_change(condition, closure_assigned) {
        known.extend(known_conditions(condition, holds));
    }
    known
}

fn known_conditions(condition: &Expr, holds: bool) -> impl Iterator<Item = Rc<KnownCondition>> {
    condition_parts(condition, holds)
        .into_iter()
        .map(|(part, holds)| {
            Rc::new(KnownCondition {
                condition: part.clone(),
                holds,
            })
        })
}

/// What `condition` holding, or not, settles about the conditions it is made
/// of: both sides of `a && b` hold when it does, and neither side of `a || b`
/// does when it does not. The other outcomes settle neither side.
pub fn condition_parts(condition: &Expr, holds: bool) -> Vec<(&Expr, bool)> {
    match condition.kind() {
        ExprKind::BinOp {
            op: op @ (BinOp::And | BinOp::Or),
            left,
            right,
        } => {
            if holds != matches!(op, BinOp::And) {
                return Vec::new();
            }
            let mut parts = condition_parts(left, holds);
            parts.extend(condition_parts(right, holds));
            parts
        }
        ExprKind::Not(inner) => condition_parts(inner, !holds),
        _ => vec![(condition, holds)],
    }
}

/// `known` without what it says about bindings that `names` hide.
fn not_mentioning(known: &[Rc<KnownCondition>], names: &[&str]) -> Vec<Rc<KnownCondition>> {
    known
        .iter()
        .filter(|entry| {
            let mut hidden = false;
            mention_expr(&entry.condition, &mut |name| {
                hidden |= names.contains(&name)
            });
            !hidden
        })
        .cloned()
        .collect()
}

/// The names a parameter gives, and whether the function may change them.
fn parameter_bindings(param: &Param) -> impl Iterator<Item = (String, bool)> {
    let changes = param.mutable || matches!(param.ty, Type::MutRef(_));
    param
        .pattern
        .binding_names()
        .into_iter()
        .map(move |name| (name.to_string(), changes))
}

/// The names `statement` declares, and whether the program may change them.
fn declared_bindings(statement: &Stmt) -> Vec<(String, bool)> {
    match statement.kind() {
        StmtKind::VarDecl {
            name,
            mutable,
            ty,
            value,
            ..
        } => {
            let lends = matches!(ty, Type::MutRef(_))
                || value.as_ref().is_some_and(|value| {
                    matches!(value.kind(), ExprKind::Borrow { mutable: true, .. })
                });
            vec![(name.clone(), *mutable || lends)]
        }
        StmtKind::ArrayDestructure { bindings, .. }
        | StmtKind::ObjectDestructure { bindings, .. } => bindings
            .iter()
            .map(|binding| (binding.name.clone(), binding.mutable))
            .collect(),
        _ => Vec::new(),
    }
}

/// The names `statement` declares for the statements after it.
fn bound_after(statement: &Stmt) -> Vec<&str> {
    match statement.kind() {
        StmtKind::VarDecl { name, .. } => vec![name],
        StmtKind::ArrayDestructure { bindings, .. }
        | StmtKind::ObjectDestructure { bindings, .. } => bindings
            .iter()
            .map(|binding| binding.name.as_str())
            .collect(),
        _ => Vec::new(),
    }
}

/// The names `statement` declares for the blocks inside it.
fn bound_inside(statement: &Stmt) -> Vec<&str> {
    match statement.kind() {
        StmtKind::For { init, .. } => bound_after(init),
        StmtKind::ForOf { name, .. } | StmtKind::ForIn { name, .. } => vec![name],
        StmtKind::TryCatch { catch_binding, .. } => vec![catch_binding],
        StmtKind::Match { arms, .. } => arms
            .iter()
            .flat_map(|arm| arm.pattern.binding_names())
            .collect(),
        _ => Vec::new(),
    }
}

/// The condition of an `if` one branch of which leaves the block, and whether
/// it holds for the other.
fn settled_condition(expr: &Expr) -> Option<(&Expr, bool)> {
    let ExprKind::If {
        cond,
        then_block,
        else_block,
    } = expr.kind()
    else {
        return None;
    };
    let else_leaves = else_block.as_deref().is_some_and(leaves);
    match (leaves(then_block), else_leaves) {
        (true, false) => Some((cond, false)),
        (false, true) => Some((cond, true)),
        _ => None,
    }
}

/// Whether control never goes past the end of `body`.
pub fn leaves(body: &[Stmt]) -> bool {
    match body.last().map(Stmt::kind) {
        Some(
            StmtKind::Return(_) | StmtKind::Throw(_) | StmtKind::Break(_) | StmtKind::Continue,
        ) => true,
        Some(StmtKind::Expr(expr)) => match expr.kind() {
            ExprKind::MethodCall { object, method, .. } => {
                method == "exit"
                    && matches!(object.kind(), ExprKind::Ident(name) if name == "process")
            }
            ExprKind::If {
                then_block,
                else_block: Some(else_block),
                ..
            } => leaves(then_block) && leaves(else_block),
            _ => false,
        },
        _ => false,
    }
}

/// The binding whose type `condition` tells something about.
pub fn tested_binding(condition: &Expr) -> Option<&str> {
    let mut tested = None;
    let mut pending = vec![condition];
    while let Some(expr) = pending.pop() {
        if let ExprKind::Ident(name) = expr.kind() {
            if tested.is_some() {
                return None;
            }
            tested = Some(name.as_str());
        }
        pending.extend(child_expressions(expr));
    }
    tested
}

fn expression_bodies(expr: &Expr) -> Vec<&[Stmt]> {
    match expr.kind() {
        ExprKind::ArrowFn { body, .. } | ExprKind::Loop { body } => vec![body],
        ExprKind::If {
            then_block,
            else_block,
            ..
        } => {
            let mut bodies = vec![then_block.as_slice()];
            bodies.extend(else_block.as_deref());
            bodies
        }
        _ => Vec::new(),
    }
}

fn statement_expressions(statement: &Stmt) -> Vec<&Expr> {
    let mut expressions = Vec::new();
    match statement.kind() {
        StmtKind::VarDecl { value, onfail, .. } => {
            expressions.extend(value);
            if let Some(onfail) = onfail
                && let crate::ast::OnFailHandler::Expr(handler) = &onfail.handler
            {
                expressions.push(handler);
            }
        }
        StmtKind::Assign { value, .. }
        | StmtKind::Throw(value)
        | StmtKind::Expr(value)
        | StmtKind::ArrayDestructure { value, .. }
        | StmtKind::ObjectDestructure { value, .. } => expressions.push(value),
        StmtKind::IndexAssign { index, value, .. } => expressions.extend([index, value]),
        StmtKind::FieldAssign { object, value, .. } => expressions.extend([object, value]),
        StmtKind::Return(value) | StmtKind::Break(value) => expressions.extend(value),
        StmtKind::While { cond, .. } | StmtKind::DoWhile { cond, .. } => expressions.push(cond),
        StmtKind::For {
            init, cond, update, ..
        } => {
            expressions.extend(statement_expressions(init));
            expressions.push(cond);
            expressions.extend(statement_expressions(update));
        }
        StmtKind::ForOf { iterable, .. } => expressions.push(iterable),
        StmtKind::ForIn { object, .. } => expressions.push(object),
        StmtKind::Switch { expr, cases, .. } => {
            expressions.push(expr);
            expressions.extend(cases.iter().map(|case| &case.value));
        }
        StmtKind::Match { expr, arms, .. } => {
            expressions.push(expr);
            expressions.extend(arms.iter().filter_map(|arm| arm.guard.as_ref()));
        }
        StmtKind::Defer { .. } | StmtKind::TryCatch { .. } | StmtKind::Continue => {}
    }
    expressions
}

/// The statements of an `onfail` or a finalizer.
fn deferred_body(statement: &Stmt) -> &[Stmt] {
    match statement.kind() {
        StmtKind::VarDecl {
            onfail: Some(onfail),
            ..
        } => match &onfail.handler {
            crate::ast::OnFailHandler::Block(body) => body.as_slice(),
            crate::ast::OnFailHandler::Expr(_) => &[],
        },
        StmtKind::Defer { body, .. } => body.as_slice(),
        _ => &[],
    }
}

/// Collects the bindings `statement` may assign, also through a `&mut` borrow.
/// With `everywhere` unset only the ones inside a closure count.
fn assigned_names(statement: &Stmt, everywhere: bool, names: &mut HashSet<String>) {
    if everywhere {
        match statement.kind() {
            StmtKind::Assign { name, .. } => {
                names.insert(name.clone());
            }
            StmtKind::FieldAssign { object, .. } => {
                if let Some(root) = crate::ast::place_root_ident(object) {
                    names.insert(written_field_marker(root));
                }
            }
            StmtKind::For { init, update, .. } => {
                assigned_names(init, everywhere, names);
                assigned_names(update, everywhere, names);
            }
            _ => {}
        }
    }
    for body in nested_bodies(statement)
        .into_iter()
        .chain([deferred_body(statement)])
    {
        for nested in body {
            assigned_names(nested, everywhere, names);
        }
    }
    for expr in statement_expressions(statement) {
        assigned_in_expression(expr, everywhere, names);
    }
}

fn assigned_in_expression(expr: &Expr, everywhere: bool, names: &mut HashSet<String>) {
    if let ExprKind::Borrow {
        name,
        mutable: true,
        ..
    } = expr.kind()
    {
        // The reference may be kept and written through at any later point.
        names.insert(name.clone());
    }
    let everywhere_inside = everywhere || matches!(expr.kind(), ExprKind::ArrowFn { .. });
    for body in expression_bodies(expr) {
        for nested in body {
            assigned_names(nested, everywhere_inside, names);
        }
    }
    for child in child_expressions(expr) {
        assigned_in_expression(child, everywhere, names);
    }
}

#[cfg(test)]
#[path = "../../tests/unit/exit_narrowing.rs"]
mod tests;
