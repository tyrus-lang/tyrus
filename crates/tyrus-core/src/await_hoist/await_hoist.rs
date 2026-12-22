//! Moves an `await` out of an expression position the async lowering cannot
//! suspend in, such as `match (await load())`, `return Ok((await load())? + 1)`
//! or `show(await load())` inside a loop, into a `const` placed right before
//! the statement, where every `await` is supported:
//!
//! ```text
//! match (await load()) { ... }   =>   const await#0 = await load();
//!                                     match (await#0) { ... }
//! ```
//!
//! The type checker and the code generator both run on the rewritten program,
//! so what one accepts the other can lower. Whatever the statement evaluates
//! before the `await` and has an observable effect, such as a call, moves into a
//! `const` of its own first, so the order of effects is the one that was written:
//!
//! ```text
//! show(next(), await load())     =>   const await#0 = next();
//!                                     const await#1 = await load();
//!                                     show(await#0, await#1)
//! ```
//!
//! An `await` in a branch that may not run (`&&`, `||`, `??`, a ternary arm) must
//! not run unconditionally; it stays where it is and keeps its own lowering or
//! diagnostic.

use crate::ast::{
    AssignOp, BinOp, Expr, ExprKind, Item, OnFailHandler, Program, Stmt, StmtKind, TemplatePart,
    Type,
};
use crate::async_shapes::collect_await_expressions;

/// Prefix of the names given to hoisted `await` results, and to the values
/// computed before one in the same statement. `#` cannot appear in
/// an identifier the lexer accepts, so the name never collides with the
/// program's own.
pub const HOISTED_AWAIT_PREFIX: &str = "await#";

pub fn is_hoisted_await_name(name: &str) -> bool {
    name.starts_with(HOISTED_AWAIT_PREFIX)
}

/// Prefix of the names given to the array a suspending `for...of` iterates
/// when the program wrote it as a value, such as `for (const v of [1, 2])`.
pub const HOISTED_ITERABLE_PREFIX: &str = "for#";

pub fn is_hoisted_iterable_name(name: &str) -> bool {
    name.starts_with(HOISTED_ITERABLE_PREFIX)
}

pub fn hoist_nested_awaits(program: &mut Program) {
    let mut counter = 0usize;
    for item in &mut program.items {
        match item {
            Item::FnDecl { is_async, body, .. } => hoist_block(body, *is_async, &mut counter),
            Item::Stmt(statement) => visit_nested(statement, false, &mut counter),
            _ => {}
        }
    }
}

fn hoist_block(block: &mut Vec<Stmt>, in_async: bool, counter: &mut usize) {
    let original = std::mem::take(block);
    for mut statement in original {
        visit_nested(&mut statement, in_async, counter);
        if in_async {
            while let Some(hoisted) = hoist_one(&mut statement, counter) {
                block.push(hoisted);
            }
            if let Some(hoisted) = hoist_suspending_iterable(&mut statement, counter) {
                block.push(hoisted);
            }
        }
        block.push(statement);
    }
}

/// Rewrites the blocks nested in `statement`: its own sub-blocks keep the
/// enclosing function's `async`-ness, a closure body takes its own.
fn visit_nested(statement: &mut Stmt, in_async: bool, counter: &mut usize) {
    match &mut statement.kind {
        StmtKind::VarDecl { value, onfail, .. } => {
            if let Some(value) = value {
                visit_expr_blocks(value, in_async, counter);
            }
            if let Some(onfail) = onfail {
                match &mut onfail.handler {
                    OnFailHandler::Block(body) => hoist_block(body, in_async, counter),
                    OnFailHandler::Expr(expression) => {
                        visit_expr_blocks(expression, in_async, counter);
                    }
                }
            }
        }
        StmtKind::ArrayDestructure { value, .. }
        | StmtKind::ObjectDestructure { value, .. }
        | StmtKind::Assign { value, .. }
        | StmtKind::Throw(value)
        | StmtKind::Expr(value) => visit_expr_blocks(value, in_async, counter),
        StmtKind::IndexAssign { index, value, .. } => {
            visit_expr_blocks(index, in_async, counter);
            visit_expr_blocks(value, in_async, counter);
        }
        StmtKind::FieldAssign { object, value, .. } => {
            visit_expr_blocks(object, in_async, counter);
            visit_expr_blocks(value, in_async, counter);
        }
        StmtKind::Return(value) | StmtKind::Break(value) => {
            if let Some(value) = value {
                visit_expr_blocks(value, in_async, counter);
            }
        }
        StmtKind::Defer { body, .. } => hoist_block(body, in_async, counter),
        StmtKind::TryCatch {
            try_body,
            catch_body,
            finally_body,
            ..
        } => {
            hoist_block(try_body, in_async, counter);
            hoist_block(catch_body, in_async, counter);
            if let Some(finally_body) = finally_body {
                hoist_block(finally_body, in_async, counter);
            }
        }
        StmtKind::While { cond, body } | StmtKind::DoWhile { body, cond } => {
            visit_expr_blocks(cond, in_async, counter);
            hoist_block(body, in_async, counter);
        }
        StmtKind::For {
            init,
            cond,
            update,
            body,
        } => {
            visit_nested(init, in_async, counter);
            visit_expr_blocks(cond, in_async, counter);
            visit_nested(update, in_async, counter);
            hoist_block(body, in_async, counter);
        }
        StmtKind::ForOf { iterable, body, .. } => {
            visit_expr_blocks(iterable, in_async, counter);
            hoist_block(body, in_async, counter);
        }
        StmtKind::ForIn { object, body, .. } => {
            visit_expr_blocks(object, in_async, counter);
            hoist_block(body, in_async, counter);
        }
        StmtKind::Switch {
            expr,
            cases,
            default,
            ..
        } => {
            visit_expr_blocks(expr, in_async, counter);
            for case in cases {
                hoist_block(&mut case.body, in_async, counter);
            }
            if let Some(default) = default {
                hoist_block(default, in_async, counter);
            }
        }
        StmtKind::Match {
            expr,
            arms,
            default,
            ..
        } => {
            visit_expr_blocks(expr, in_async, counter);
            for arm in arms {
                hoist_block(&mut arm.body, in_async, counter);
            }
            if let Some(default) = default {
                hoist_block(default, in_async, counter);
            }
        }
        StmtKind::Continue => {}
    }
}

/// Finds the blocks written inside an expression: closure bodies, and the
/// branches of an `if` or the body of a `loop` used as a statement.
fn visit_expr_blocks(expression: &mut Expr, in_async: bool, counter: &mut usize) {
    match &mut expression.kind {
        ExprKind::ArrowFn { is_async, body, .. } => {
            let is_async = *is_async;
            hoist_block(body, is_async, counter);
        }
        ExprKind::If {
            cond,
            then_block,
            else_block,
        } => {
            visit_expr_blocks(cond, in_async, counter);
            hoist_block(then_block, in_async, counter);
            if let Some(else_block) = else_block {
                hoist_block(else_block, in_async, counter);
            }
        }
        ExprKind::Loop { body } => hoist_block(body, in_async, counter),
        _ => crate::ctfe::visit_expr_children_mut(expression, &mut |child| {
            visit_expr_blocks(child, in_async, counter);
        }),
    }
}

fn contains_await(expression: &Expr) -> bool {
    let mut awaits = Vec::new();
    collect_await_expressions(expression, &mut awaits);
    !awaits.is_empty()
}

/// Takes the first `await` out of `statement`, or the first effect that has to
/// happen before it, leaving the temporary's name in its place, and returns the
/// declaration to put before.
fn hoist_one(statement: &mut Stmt, counter: &mut usize) -> Option<Stmt> {
    // `values[i] = v` and `place.field = v` have no suspending lowering of
    // their own, so every `await` in them moves out, in evaluation order: the
    // index before the value. The assigned binding or place is only read to
    // store into it, and a place rooted in a binding cannot be written while
    // the function is suspended, so storing after the `await` is unchanged.
    let awaited = match &mut statement.kind {
        StmtKind::IndexAssign { index, value, .. } => {
            match walk_in_order([index, value], counter) {
                Walk::Taken(awaited) => Some(awaited),
                Walk::Clear | Walk::Stuck => return None,
            }
        }
        StmtKind::FieldAssign { object, value, .. } if is_place(object) => {
            Some(take_first_await(value, counter)?)
        }
        _ => None,
    };
    if let Some(awaited) = awaited {
        return Some(hoisted_binding(awaited, counter));
    }
    let target = match &mut statement.kind {
        StmtKind::VarDecl {
            value: Some(value),
            onfail: None,
            ..
        }
        | StmtKind::Assign {
            op: AssignOp::Assign,
            value,
            ..
        }
        | StmtKind::Throw(value)
        | StmtKind::Return(Some(value)) => nested(value)?,
        // A destructuring reads the parts out of the awaited value, which a
        // binding keeps alive as long as they are.
        StmtKind::ArrayDestructure { value, .. } | StmtKind::ObjectDestructure { value, .. } => {
            value
        }
        // `total += await step()` reads `total` before suspending. The target
        // is a local binding, which nothing can write while the function is
        // suspended, so reading it after the `await` observes the same value,
        // and the lowering only suspends on a plain `=`.
        StmtKind::Assign { value, .. } => value,
        StmtKind::Expr(value) => match &mut value.kind {
            ExprKind::If { cond, .. } => cond.as_mut(),
            _ => nested(value)?,
        },
        StmtKind::Match { expr, .. } | StmtKind::Switch { expr, .. } => expr,
        _ => return None,
    };
    let awaited = take_first_await(target, counter)?;
    Some(hoisted_binding(awaited, counter))
}

fn hoisted_binding(awaited: Expr, counter: &usize) -> Stmt {
    let name = format!("{HOISTED_AWAIT_PREFIX}{}", *counter - 1);
    // The `await` expression's own span: a diagnostic about the hoisted value
    // points at the `await` the program wrote.
    let span = awaited.span;
    Stmt::new(
        StmtKind::VarDecl {
            mutable: false,
            name,
            ty: Type::Infer,
            value: Some(awaited),
            onfail: None,
        },
        span,
    )
}

/// Binds the array of a `for...of` that suspends to a `const` before the
/// loop. The lowering re-reads the array on every resumption, so it has to live
/// in the frame; a binding or a field path already does, a value such as an
/// array literal or a call result would otherwise be a temporary. The iterable
/// is evaluated once either way, so the order of effects does not change.
fn hoist_suspending_iterable(statement: &mut Stmt, counter: &mut usize) -> Option<Stmt> {
    let StmtKind::ForOf { iterable, body, .. } = &mut statement.kind else {
        return None;
    };
    if is_place(iterable)
        || contains_await(iterable)
        || holds_anonymous_object(iterable)
        || crate::type_checker::support::first_await_in_block(body).is_none()
    {
        return None;
    }
    let name = format!("{HOISTED_ITERABLE_PREFIX}{counter}");
    *counter += 1;
    let span = iterable.span;
    let value = std::mem::replace(iterable, Expr::new(ExprKind::Ident(name.clone()), span));
    Some(Stmt::new(
        StmtKind::VarDecl {
            mutable: false,
            name,
            ty: Type::Infer,
            value: Some(value),
            onfail: None,
        },
        span,
    ))
}

/// An array literal of object literals takes its element type from the loop,
/// a `const` cannot infer one; such a loop keeps its own diagnostic.
fn holds_anonymous_object(expression: &Expr) -> bool {
    matches!(&expression.kind, ExprKind::ArrayLit(elements)
        if elements.iter().any(|element| matches!(element.kind, ExprKind::ObjectLit(_))))
}

fn is_place(expression: &Expr) -> bool {
    match &expression.kind {
        ExprKind::Ident(_) => true,
        ExprKind::FieldAccess { object, .. } => is_place(object),
        ExprKind::IndexAccess { object, index } => {
            is_place(object)
                && matches!(
                    index.kind,
                    ExprKind::Ident(_) | ExprKind::IntLit(_) | ExprKind::StrLit(_)
                )
        }
        _ => false,
    }
}

/// The value itself, unless it is a direct `await`, which the lowering
/// already suspends on as it is.
fn nested(value: &mut Expr) -> Option<&mut Expr> {
    if matches!(value.kind, ExprKind::Await(_)) {
        let ExprKind::Await(dependency) = &mut value.kind else {
            return None;
        };
        return contains_await(dependency).then_some(dependency.as_mut());
    }
    Some(value)
}

enum Walk {
    /// The first `await`, or an effect before it, was moved out.
    Taken(Expr),
    /// No `await` here.
    Clear,
    /// An `await` exists but cannot move.
    Stuck,
}

fn take_first_await(expression: &mut Expr, counter: &mut usize) -> Option<Expr> {
    match walk(expression, counter) {
        Walk::Taken(awaited) => Some(awaited),
        Walk::Clear | Walk::Stuck => None,
    }
}

/// Visits operands in evaluation order. Stops at the first `await` and moves
/// it, unless an operand before it has an effect, which then moves first.
fn walk_in_order<'a>(
    operands: impl IntoIterator<Item = &'a mut Expr>,
    counter: &mut usize,
) -> Walk {
    let mut before: Vec<&'a mut Expr> = Vec::new();
    for operand in operands {
        if contains_await(operand) {
            let Some(first) = before.into_iter().find(|operand| !is_pure(operand)) else {
                return walk(operand, counter);
            };
            return take_first_effect(first, counter).map_or(Walk::Stuck, Walk::Taken);
        }
        before.push(operand);
    }
    Walk::Clear
}

/// Whether evaluating `expression` has no effect that an `await` after it
/// could observe.
fn is_pure(expression: &Expr) -> bool {
    match &expression.kind {
        ExprKind::StrLit(_)
        | ExprKind::RegexLit { .. }
        | ExprKind::IntLit(_)
        | ExprKind::UIntLit(_)
        | ExprKind::FloatLit(_)
        | ExprKind::DecimalLit(_)
        | ExprKind::BoolLit(_)
        | ExprKind::Null
        | ExprKind::None
        | ExprKind::Ident(_)
        | ExprKind::Borrow { .. }
        | ExprKind::ArrowFn { .. } => true,
        ExprKind::FnCall { callee, args, .. } if matches!(callee.as_str(), "Ok" | "Err") => {
            args.iter().all(is_pure)
        }
        ExprKind::NewSet { .. }
        | ExprKind::NewMap { .. }
        | ExprKind::TemplateLit(_)
        | ExprKind::ObjectLit(_)
        | ExprKind::ObjectUpdate { .. }
        | ExprKind::ArrayLit(_)
        | ExprKind::ArrayRepeat { .. }
        | ExprKind::FieldAccess { .. }
        | ExprKind::OptionalFieldAccess { .. }
        | ExprKind::IndexAccess { .. }
        | ExprKind::BinOp { .. }
        | ExprKind::ChainedComparison { .. }
        | ExprKind::Not(_)
        | ExprKind::Neg(_)
        | ExprKind::BitNot(_)
        | ExprKind::Ternary { .. }
        | ExprKind::Typeof(_)
        | ExprKind::Spread(_)
        | ExprKind::TypeAssert { .. }
        | ExprKind::ConstAssert(_)
        | ExprKind::Comptime(_)
        | ExprKind::In { .. }
        | ExprKind::Is { .. }
        | ExprKind::Range { .. } => {
            let mut pure = true;
            crate::ctfe::visit_expr_children(expression, &mut |child| pure &= is_pure(child));
            pure
        }
        _ => false,
    }
}

/// Moves the first effect of `expression`, which has no `await`, out of it. The
/// part that moves is the effect itself and never the literal around it, whose
/// type comes from where it is written.
fn take_first_effect(expression: &mut Expr, counter: &mut usize) -> Option<Expr> {
    let whole = match &mut expression.kind {
        ExprKind::BinOp {
            op: BinOp::And | BinOp::Or | BinOp::NullCoalesce,
            left: condition,
            ..
        }
        | ExprKind::Ternary {
            cond: condition, ..
        } => {
            if !is_pure(condition) {
                return take_first_effect(condition, counter);
            }
            true
        }
        ExprKind::FnCall { callee, .. } => !matches!(callee.as_str(), "Ok" | "Err"),
        ExprKind::MethodCall { .. }
        | ExprKind::OptionalMethodCall { .. }
        | ExprKind::CallValue { .. }
        | ExprKind::Pipeline { .. }
        | ExprKind::Try(_)
        | ExprKind::Unwrap(_)
        | ExprKind::PrefixIncr(_)
        | ExprKind::PrefixDecr(_)
        | ExprKind::PostfixIncr(_)
        | ExprKind::PostfixDecr(_) => true,
        _ => false,
    };
    if whole {
        return Some(take(expression, counter));
    }
    let mut taken = None;
    crate::ctfe::visit_expr_children_mut(expression, &mut |child| {
        if taken.is_none() && !is_pure(child) {
            taken = take_first_effect(child, counter);
        }
    });
    taken
}

/// Leaves a new temporary's name in the place of `expression`.
fn take(expression: &mut Expr, counter: &mut usize) -> Expr {
    let name = format!("{HOISTED_AWAIT_PREFIX}{}", *counter);
    *counter += 1;
    let span = expression.span;
    std::mem::replace(expression, Expr::new(ExprKind::Ident(name), span))
}

/// The `await` is in a branch that `condition` decides, so it stays, but what
/// the condition does happens before the suspension and moves ahead of it.
fn before_a_branch(condition: &mut Expr, counter: &mut usize) -> Walk {
    if is_pure(condition) {
        return Walk::Stuck;
    }
    take_first_effect(condition, counter).map_or(Walk::Stuck, Walk::Taken)
}

fn walk(expression: &mut Expr, counter: &mut usize) -> Walk {
    if !contains_await(expression) {
        return Walk::Clear;
    }
    match &mut expression.kind {
        ExprKind::Await(inner) if !contains_await(inner) => Walk::Taken(take(expression, counter)),
        ExprKind::Await(inner) => walk(inner, counter),
        ExprKind::FnCall { args, .. } => walk_in_order(args.iter_mut(), counter),
        ExprKind::CallValue { callee, args, .. } => walk_in_order(
            std::iter::once(callee.as_mut()).chain(args.iter_mut()),
            counter,
        ),
        ExprKind::MethodCall { object, args, .. } => walk_in_order(
            std::iter::once(object.as_mut()).chain(args.iter_mut()),
            counter,
        ),
        ExprKind::BinOp {
            op: BinOp::And | BinOp::Or | BinOp::NullCoalesce,
            left,
            ..
        } => match walk(left, counter) {
            Walk::Clear => before_a_branch(left, counter),
            found => found,
        },
        ExprKind::BinOp { left, right, .. } => {
            walk_in_order([left.as_mut(), right.as_mut()], counter)
        }
        ExprKind::Ternary { cond, .. } => match walk(cond, counter) {
            Walk::Clear => before_a_branch(cond, counter),
            found => found,
        },
        ExprKind::Not(inner)
        | ExprKind::Neg(inner)
        | ExprKind::BitNot(inner)
        | ExprKind::FieldAccess { object: inner, .. }
        | ExprKind::TypeAssert { value: inner, .. }
        | ExprKind::Spread(inner)
        | ExprKind::Is { expr: inner, .. } => walk(inner, counter),
        ExprKind::IndexAccess { object, index } => {
            walk_in_order([object.as_mut(), index.as_mut()], counter)
        }
        ExprKind::Try(inner) | ExprKind::Unwrap(inner) => walk(inner, counter),
        ExprKind::ArrayLit(values) => walk_in_order(values.iter_mut(), counter),
        ExprKind::ObjectUpdate { base, fields } => walk_in_order(
            std::iter::once(base.as_mut()).chain(fields.iter_mut().map(|(_, value)| value)),
            counter,
        ),
        ExprKind::ObjectLit(fields) => {
            walk_in_order(fields.iter_mut().map(|(_, value)| value), counter)
        }
        ExprKind::TemplateLit(parts) => walk_in_order(
            parts.iter_mut().filter_map(|part| match part {
                TemplatePart::Expr(expression, _) => Some(expression),
                TemplatePart::Text(_) => None,
            }),
            counter,
        ),
        _ => Walk::Stuck,
    }
}

#[cfg(test)]
#[path = "tests/tests.rs"]
mod tests;
