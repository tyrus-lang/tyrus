//! Which array index accesses a loop has already proved are in range.
//!
//! Every `values[i]` compiles to a comparison against the array's length, a
//! branch, and an error block that prints and exits. Inside the canonical
//! counting loop that comparison is the loop condition written a second time:
//!
//! ```text
//! for (let i: usize = 0; i < values.length; i += 1) {
//!     sum += values[i];
//! }
//! ```
//!
//! The body is only reached when `i < values.length` holds, and if neither `i`
//! nor the length can change between the test and the indexing, the check
//! cannot fail. This module finds those accesses so the code generator can skip
//! emitting a check for them.
//!
//! # Why the rule is this narrow
//!
//! Being wrong in the safe direction costs a comparison the CPU predicts
//! perfectly. Being wrong in the other direction removes the only thing
//! standing between a bad index and a read outside the buffer — memory
//! corruption, silently, with no diagnostic anywhere. So a loop qualifies only
//! in a shape that can be checked syntactically end to end:
//!
//! * the counter is declared by the loop's own `init`, from a non-negative
//!   integer literal;
//! * the condition is exactly `counter < array.length`, with `array` a plain
//!   name;
//! * the update only increases the counter by a positive constant;
//! * `array` is a binding of the enclosing function — a parameter or a local —
//!   never a global, which another function could `push` to while the loop
//!   runs;
//! * inside the body, `array` is only ever indexed or asked for its length,
//!   and the counter is never written; and
//! * neither name is rebound anywhere inside the body, so the names at the
//!   indexing still mean what they meant at the condition.
//!
//! The first five conditions reuse [`crate::escape_analysis`]'s walker, which
//! visits every AST node with no wildcard arm precisely so that a node nobody
//! thought about cannot pass unnoticed.
//!
//! # Why the counter's type carries half the proof
//!
//! `length` is a `usize`, so the counter compared against it is a `usize` too —
//! the type checker rejects the loop otherwise. An unsigned counter cannot be
//! negative, which is the other half of "in range" and the half that a
//! signed counter would have needed a separate argument for.

use crate::ast::{AssignOp, BinOp, Expr, ExprKind, Item, Param, Program, Stmt, StmtKind};
use crate::escape_analysis::Subject;
use crate::escape_analysis::{child_expressions, expression_bodies, leaves_frame, nested_bodies};
use crate::span::Span;
use std::collections::HashSet;

/// The index expressions a surrounding loop proves are in range, keyed by the
/// span of the index expression itself.
///
/// The index node is the key rather than the whole access because that is what
/// the three emission sites in the code generator hold in common: one of them
/// receives the array and the index as separate expressions, and another one
/// only ever sees the index.
#[derive(Debug, Default, Clone)]
pub struct CheckedIndexes {
    spans: HashSet<Span>,
}

impl CheckedIndexes {
    /// Whether the index expression at `span` is already known to be in range.
    ///
    /// A dummy span answers `false`. Spans are only real in the compiler's own
    /// pipeline, so a caller that lost them gets bounds checks rather than
    /// silence — the safe direction.
    pub fn contains(&self, span: Span) -> bool {
        !span.is_dummy() && self.spans.contains(&span)
    }

    /// How many accesses qualified, for tests and for reporting.
    pub fn len(&self) -> usize {
        self.spans.len()
    }

    pub fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }
}

/// Finds every array index access a surrounding loop proves is in range.
pub fn analyze(program: &Program) -> CheckedIndexes {
    let mut checked = CheckedIndexes::default();
    for item in &program.items {
        match item {
            Item::FnDecl { params, body, .. } => {
                analyze_body(body, &bound_parameters(params), &mut checked);
            }
            // A top-level statement is not a function body: a global lives as
            // long as the program, and any function can reach it, so no loop
            // over one can promise its length holds still. The recursion still
            // descends, because `const main = (): void => { ... }` is a
            // statement and its body is an ordinary function body.
            Item::Stmt(stmt) => analyze_nested_bodies(stmt, &HashSet::new(), &mut checked),
            Item::InterfaceDecl { .. }
            | Item::BehaviorInterfaceDecl { .. }
            | Item::TypeAlias { .. }
            | Item::EnumDecl { .. } => {}
        }
    }
    checked
}

fn bound_parameters(params: &[Param]) -> HashSet<String> {
    params
        .iter()
        .flat_map(|param| param.pattern.binding_names())
        .map(str::to_string)
        .collect()
}

/// Judges every loop in `body`, carrying the set of names bound by the function
/// around it so that a loop over a global can be told apart from a loop over a
/// local.
fn analyze_body(body: &[Stmt], outer_locals: &HashSet<String>, checked: &mut CheckedIndexes) {
    let mut locals = outer_locals.clone();
    for stmt in body {
        if let StmtKind::For {
            init,
            cond,
            update,
            body: loop_body,
        } = stmt.kind()
        {
            if let Some((array, counter)) = proven_loop(init, cond, update, loop_body, &locals) {
                collect_indexes(loop_body, array, counter, checked);
            }
        }
        analyze_nested_bodies(stmt, &locals, checked);
        declare(stmt, &mut locals);
    }
}

/// Descends into every body hanging off `stmt` without judging `stmt` itself.
///
/// A closure body is a function body of its own, so it starts from the names
/// *it* binds. Its parameters are not collected here: a mention of either name
/// from inside a closure already disqualifies the loop, so a parameter that
/// shadows one of them can never be reached with the loop still qualifying.
fn analyze_nested_bodies(stmt: &Stmt, locals: &HashSet<String>, checked: &mut CheckedIndexes) {
    if let StmtKind::For { init, body, .. } = stmt.kind() {
        // The counter is in scope for the loop's own body, and for nothing
        // outside it.
        let mut inner = locals.clone();
        declare(init, &mut inner);
        analyze_body(body, &inner, checked);
        return;
    }
    for nested in nested_bodies(stmt) {
        analyze_body(nested, locals, checked);
    }
    for (nested, _) in expression_bodies(stmt) {
        analyze_body(&nested, locals, checked);
    }
}

/// Records the names `stmt` binds into the enclosing scope.
fn declare(stmt: &Stmt, locals: &mut HashSet<String>) {
    match stmt.kind() {
        StmtKind::VarDecl { name, .. } => {
            locals.insert(name.clone());
        }
        StmtKind::ArrayDestructure { bindings, .. } => {
            for binding in bindings {
                locals.insert(binding.name.clone());
            }
        }
        StmtKind::ObjectDestructure { bindings, .. } => {
            for binding in bindings {
                locals.insert(binding.name.clone());
            }
        }
        _ => {}
    }
}

/// The `(array, counter)` pair a loop proves, when it has the counting shape.
fn proven_loop<'a>(
    init: &'a Stmt,
    cond: &'a Expr,
    update: &'a Stmt,
    body: &'a [Stmt],
    locals: &HashSet<String>,
) -> Option<(&'a str, &'a str)> {
    let counter = counter_declaration(init)?;
    let array = compared_against_length(cond, counter)?;
    if !locals.contains(array) {
        return None;
    }
    if !increments_counter(update, counter) {
        return None;
    }
    if leaves_frame(array, body, Subject::Array) {
        return None;
    }
    if leaves_frame(counter, body, Subject::Counter) {
        return None;
    }
    if binds_name(body, array) || binds_name(body, counter) {
        return None;
    }
    Some((array, counter))
}

/// The name a loop's `init` declares, when it declares a mutable counter from a
/// non-negative integer literal.
fn counter_declaration(init: &Stmt) -> Option<&str> {
    let StmtKind::VarDecl {
        mutable: true,
        name,
        value: Some(value),
        ..
    } = init.kind()
    else {
        return None;
    };
    non_negative_literal(value).then_some(name.as_str())
}

fn non_negative_literal(expr: &Expr) -> bool {
    matches!(expr.kind(), ExprKind::IntLit(value) if *value >= 0)
        || matches!(expr.kind(), ExprKind::UIntLit(_))
}

fn positive_literal(expr: &Expr) -> bool {
    matches!(expr.kind(), ExprKind::IntLit(value) if *value > 0)
        || matches!(expr.kind(), ExprKind::UIntLit(value) if *value > 0)
}

/// The array name in `counter < array.length`.
fn compared_against_length<'a>(cond: &'a Expr, counter: &str) -> Option<&'a str> {
    let ExprKind::BinOp {
        op: BinOp::Lt,
        left,
        right,
    } = cond.kind()
    else {
        return None;
    };
    if !matches!(left.kind(), ExprKind::Ident(name) if name == counter) {
        return None;
    }
    let ExprKind::FieldAccess { object, field } = right.kind() else {
        return None;
    };
    if field != "length" {
        return None;
    }
    match object.kind() {
        ExprKind::Ident(name) => Some(name.as_str()),
        _ => None,
    }
}

/// Whether the loop's `update` only ever increases `counter`.
fn increments_counter(update: &Stmt, counter: &str) -> bool {
    match update.kind() {
        StmtKind::Assign {
            name,
            op: AssignOp::AddAssign,
            value,
        } => name == counter && positive_literal(value),
        StmtKind::Expr(expr) => match expr.kind() {
            ExprKind::PrefixIncr(inner) | ExprKind::PostfixIncr(inner) => {
                matches!(inner.kind(), ExprKind::Ident(name) if name == counter)
            }
            _ => false,
        },
        _ => false,
    }
}

/// Whether anything inside `body` binds `name` again.
///
/// A rebinding is not itself unsafe — the inner name is a different variable —
/// but it makes the *names* stop meaning what the loop condition proved, and
/// this analysis reasons about names. Bindings only come from statements, so
/// walking statement blocks is enough; a closure parameter that shadows either
/// name is unreachable, since a mention from inside a closure has already
/// disqualified the loop by then.
fn binds_name(body: &[Stmt], name: &str) -> bool {
    body.iter().any(|stmt| statement_binds_name(stmt, name))
}

fn statement_binds_name(stmt: &Stmt, name: &str) -> bool {
    let bound = match stmt.kind() {
        StmtKind::VarDecl { name: bound, .. } => bound == name,
        StmtKind::ArrayDestructure { bindings, .. } => {
            bindings.iter().any(|binding| binding.name == name)
        }
        StmtKind::ObjectDestructure { bindings, .. } => {
            bindings.iter().any(|binding| binding.name == name)
        }
        StmtKind::ForOf { name: bound, .. } | StmtKind::ForIn { name: bound, .. } => bound == name,
        StmtKind::TryCatch { catch_binding, .. } => catch_binding == name,
        StmtKind::For { init, .. } => statement_binds_name(init, name),
        _ => false,
    };
    bound
        || nested_bodies(stmt)
            .into_iter()
            .any(|nested| binds_name(nested, name))
        || expression_bodies(stmt)
            .into_iter()
            .any(|(nested, _)| binds_name(&nested, name))
}

/// Records the span of every `array[counter]` inside `body`.
///
/// Missing one only leaves a bounds check that would have been removed, so this
/// walk may use a catch-all arm where the ones above may not.
fn collect_indexes(body: &[Stmt], array: &str, counter: &str, checked: &mut CheckedIndexes) {
    for stmt in body {
        if let StmtKind::IndexAssign { name, index, .. } = stmt.kind() {
            if name == array {
                record(index, counter, checked);
            }
        }
        for expr in statement_expressions(stmt) {
            collect_in_expression(expr, array, counter, checked);
        }
        for nested in nested_bodies(stmt) {
            collect_indexes(nested, array, counter, checked);
        }
        for (nested, _) in expression_bodies(stmt) {
            collect_indexes(&nested, array, counter, checked);
        }
    }
}

fn collect_in_expression(expr: &Expr, array: &str, counter: &str, checked: &mut CheckedIndexes) {
    if let ExprKind::IndexAccess { object, index } = expr.kind() {
        if matches!(object.kind(), ExprKind::Ident(name) if name == array) {
            record(index, counter, checked);
        }
    }
    for child in child_expressions(expr) {
        collect_in_expression(child, array, counter, checked);
    }
}

fn record(index: &Expr, counter: &str, checked: &mut CheckedIndexes) {
    if matches!(index.kind(), ExprKind::Ident(name) if name == counter) && !index.span.is_dummy() {
        checked.spans.insert(index.span);
    }
}

/// The expressions a statement carries directly. Blocks hanging off it are
/// reached through `nested_bodies`/`expression_bodies` instead.
fn statement_expressions(stmt: &Stmt) -> Vec<&Expr> {
    match stmt.kind() {
        StmtKind::VarDecl { value, .. } | StmtKind::Return(value) | StmtKind::Break(value) => {
            value.iter().collect()
        }
        StmtKind::Assign { value, .. }
        | StmtKind::Throw(value)
        | StmtKind::Expr(value)
        | StmtKind::ArrayDestructure { value, .. }
        | StmtKind::ObjectDestructure { value, .. } => vec![value],
        StmtKind::IndexAssign { index, value, .. } => vec![index, value],
        StmtKind::FieldAssign { object, value, .. } => vec![object, value],
        StmtKind::While { cond, .. } | StmtKind::DoWhile { cond, .. } => vec![cond],
        StmtKind::For {
            init, cond, update, ..
        } => {
            let mut expressions = vec![cond];
            expressions.extend(statement_expressions(init));
            expressions.extend(statement_expressions(update));
            expressions
        }
        StmtKind::ForOf { iterable, .. } => vec![iterable],
        StmtKind::ForIn { object, .. } => vec![object],
        StmtKind::Switch { expr, cases, .. } => {
            let mut expressions = vec![expr];
            expressions.extend(cases.iter().map(|case| &case.value));
            expressions
        }
        StmtKind::Match { expr, arms, .. } => {
            let mut expressions = vec![expr];
            expressions.extend(arms.iter().filter_map(|arm| arm.guard.as_ref()));
            expressions
        }
        StmtKind::TryCatch { .. } | StmtKind::Continue => Vec::new(),
    }
}

#[cfg(test)]
#[path = "../tests/unit/bounds_check.rs"]
mod tests;
