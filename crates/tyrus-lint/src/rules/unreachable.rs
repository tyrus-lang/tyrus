use super::cancellation_requested;
use crate::{LintContext, RuleDiagnostic};
use std::sync::atomic::AtomicBool;
use tyrus_core::ast::{
    Expr, ExprKind, Item, JsxAttributeValue, JsxChild, JsxElement, Stmt, StmtKind,
};

pub(super) fn no_unreachable_code(ctx: &LintContext) -> Vec<RuleDiagnostic> {
    no_unreachable_code_cancellable(ctx, None)
}

pub(super) fn no_unreachable_code_cancellable(
    ctx: &LintContext,
    cancellation: Option<&AtomicBool>,
) -> Vec<RuleDiagnostic> {
    let mut diagnostics = Vec::new();
    for item in &ctx.program.items {
        if cancellation_requested(cancellation) {
            return Vec::new();
        }
        match item {
            Item::FnDecl { body, .. } => {
                lint_unreachable_block(body, &mut diagnostics, cancellation);
            }
            Item::Stmt(statement) => {
                lint_unreachable_stmt(statement, &mut diagnostics, cancellation);
            }
            _ => {}
        }
    }
    diagnostics
}

fn lint_unreachable_block(
    statements: &[Stmt],
    diagnostics: &mut Vec<RuleDiagnostic>,
    cancellation: Option<&AtomicBool>,
) {
    let mut terminated = false;
    for statement in statements {
        if cancellation_requested(cancellation) {
            return;
        }
        if terminated && !statement.span.is_dummy() {
            diagnostics.push(RuleDiagnostic {
                range: statement.span.to_range(),
                message: "this code is unreachable".to_string(),
                help: Some("remove it, or move it before the terminating statement".to_string()),
                note: None,
                fix: None,
            });
        }
        lint_unreachable_stmt(statement, diagnostics, cancellation);
        terminated |= stmt_terminates_block(statement);
    }
}

fn stmt_terminates_block(statement: &Stmt) -> bool {
    match statement.kind() {
        StmtKind::Return(_) | StmtKind::Throw(_) | StmtKind::Break(_) | StmtKind::Continue => true,
        StmtKind::Expr(Expr {
            kind:
                ExprKind::If {
                    then_block,
                    else_block: Some(else_block),
                    ..
                },
            ..
        }) => block_terminates(then_block) && block_terminates(else_block),
        StmtKind::TryCatch {
            try_body,
            catch_body,
            finally_body,
            ..
        } => {
            finally_body
                .as_ref()
                .is_some_and(|body| block_terminates(body))
                || (block_terminates(try_body) && block_terminates(catch_body))
        }
        _ => false,
    }
}

fn block_terminates(statements: &[Stmt]) -> bool {
    statements.iter().any(stmt_terminates_block)
}

fn lint_unreachable_stmt(
    statement: &Stmt,
    diagnostics: &mut Vec<RuleDiagnostic>,
    cancellation: Option<&AtomicBool>,
) {
    if cancellation_requested(cancellation) {
        return;
    }
    match statement.kind() {
        StmtKind::VarDecl { value, onfail, .. } => {
            if let Some(value) = value {
                lint_unreachable_expr(value, diagnostics, cancellation);
            }
            if let Some(onfail) = onfail
                && let tyrus_core::ast::OnFailHandler::Block(body) = &onfail.handler
            {
                lint_unreachable_block(body, diagnostics, cancellation);
            }
        }
        StmtKind::ArrayDestructure { value, .. }
        | StmtKind::ObjectDestructure { value, .. }
        | StmtKind::Expr(value)
        | StmtKind::Throw(value) => lint_unreachable_expr(value, diagnostics, cancellation),
        StmtKind::Assign { value, .. } => lint_unreachable_expr(value, diagnostics, cancellation),
        StmtKind::IndexAssign { index, value, .. } => {
            lint_unreachable_expr(index, diagnostics, cancellation);
            lint_unreachable_expr(value, diagnostics, cancellation);
        }
        StmtKind::FieldAssign { object, value, .. } => {
            lint_unreachable_expr(object, diagnostics, cancellation);
            lint_unreachable_expr(value, diagnostics, cancellation);
        }
        StmtKind::Return(value) | StmtKind::Break(value) => {
            if let Some(value) = value {
                lint_unreachable_expr(value, diagnostics, cancellation);
            }
        }
        StmtKind::Defer { body, .. } => lint_unreachable_block(body, diagnostics, cancellation),
        StmtKind::TryCatch {
            try_body,
            catch_body,
            finally_body,
            ..
        } => {
            lint_unreachable_block(try_body, diagnostics, cancellation);
            lint_unreachable_block(catch_body, diagnostics, cancellation);
            if let Some(body) = finally_body {
                lint_unreachable_block(body, diagnostics, cancellation);
            }
        }
        StmtKind::While { cond, body } => {
            lint_unreachable_expr(cond, diagnostics, cancellation);
            lint_unreachable_block(body, diagnostics, cancellation);
        }
        StmtKind::DoWhile { body, cond } => {
            lint_unreachable_block(body, diagnostics, cancellation);
            lint_unreachable_expr(cond, diagnostics, cancellation);
        }
        StmtKind::For {
            init,
            cond,
            update,
            body,
        } => {
            lint_unreachable_stmt(init, diagnostics, cancellation);
            lint_unreachable_expr(cond, diagnostics, cancellation);
            lint_unreachable_stmt(update, diagnostics, cancellation);
            lint_unreachable_block(body, diagnostics, cancellation);
        }
        StmtKind::ForOf { iterable, body, .. } => {
            lint_unreachable_expr(iterable, diagnostics, cancellation);
            lint_unreachable_block(body, diagnostics, cancellation);
        }
        StmtKind::ForIn { object, body, .. } => {
            lint_unreachable_expr(object, diagnostics, cancellation);
            lint_unreachable_block(body, diagnostics, cancellation);
        }
        StmtKind::Switch {
            expr,
            cases,
            default,
            ..
        } => {
            lint_unreachable_expr(expr, diagnostics, cancellation);
            for case in cases {
                lint_unreachable_expr(&case.value, diagnostics, cancellation);
                lint_unreachable_block(&case.body, diagnostics, cancellation);
            }
            if let Some(body) = default {
                lint_unreachable_block(body, diagnostics, cancellation);
            }
        }
        StmtKind::Match {
            expr,
            arms,
            default,
            ..
        } => {
            lint_unreachable_expr(expr, diagnostics, cancellation);
            for arm in arms {
                if let Some(guard) = &arm.guard {
                    lint_unreachable_expr(guard, diagnostics, cancellation);
                }
                lint_unreachable_block(&arm.body, diagnostics, cancellation);
            }
            if let Some(body) = default {
                lint_unreachable_block(body, diagnostics, cancellation);
            }
        }
        StmtKind::Continue => {}
    }
}

fn lint_unreachable_expr(
    expr: &Expr,
    diagnostics: &mut Vec<RuleDiagnostic>,
    cancellation: Option<&AtomicBool>,
) {
    if cancellation_requested(cancellation) {
        return;
    }
    match expr.kind() {
        ExprKind::ObjectLit(fields) => {
            for (_, value) in fields {
                lint_unreachable_expr(value, diagnostics, cancellation);
            }
        }
        ExprKind::ObjectUpdate { base, fields } => {
            lint_unreachable_expr(base, diagnostics, cancellation);
            for (_, value) in fields {
                lint_unreachable_expr(value, diagnostics, cancellation);
            }
        }
        ExprKind::ArrayLit(values) | ExprKind::ChainedComparison { terms: values, .. } => {
            for value in values {
                lint_unreachable_expr(value, diagnostics, cancellation);
            }
        }
        ExprKind::ArrayRepeat { value, count }
        | ExprKind::BinOp {
            left: value,
            right: count,
            ..
        }
        | ExprKind::IndexAccess {
            object: value,
            index: count,
        }
        | ExprKind::Pipeline {
            left: value,
            right: count,
        } => {
            lint_unreachable_expr(value, diagnostics, cancellation);
            lint_unreachable_expr(count, diagnostics, cancellation);
        }
        ExprKind::FieldAccess { object, .. }
        | ExprKind::OptionalFieldAccess { object, .. }
        | ExprKind::Not(object)
        | ExprKind::Neg(object)
        | ExprKind::BitNot(object)
        | ExprKind::PrefixIncr(object)
        | ExprKind::PrefixDecr(object)
        | ExprKind::PostfixIncr(object)
        | ExprKind::PostfixDecr(object)
        | ExprKind::Unwrap(object)
        | ExprKind::Typeof(object)
        | ExprKind::Await(object)
        | ExprKind::Try(object)
        | ExprKind::Spread(object)
        | ExprKind::ConstAssert(object)
        | ExprKind::Comptime(object) => lint_unreachable_expr(object, diagnostics, cancellation),
        ExprKind::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            lint_unreachable_expr(cond, diagnostics, cancellation);
            lint_unreachable_expr(then_expr, diagnostics, cancellation);
            lint_unreachable_expr(else_expr, diagnostics, cancellation);
        }
        ExprKind::Borrow { place, .. } => {
            if let Some(place) = place {
                lint_unreachable_expr(place, diagnostics, cancellation);
            }
        }
        ExprKind::TypeAssert { value, .. } => {
            lint_unreachable_expr(value, diagnostics, cancellation);
        }
        ExprKind::TemplateLit(parts) => {
            for part in parts {
                if let tyrus_core::ast::TemplatePart::Expr(value, _) = part {
                    lint_unreachable_expr(value, diagnostics, cancellation);
                }
            }
        }
        ExprKind::FnCall { args, .. } => {
            for arg in args {
                lint_unreachable_expr(arg, diagnostics, cancellation);
            }
        }
        ExprKind::MethodCall { object, args, .. }
        | ExprKind::OptionalMethodCall { object, args, .. } => {
            lint_unreachable_expr(object, diagnostics, cancellation);
            for arg in args {
                lint_unreachable_expr(arg, diagnostics, cancellation);
            }
        }
        ExprKind::CallValue { callee, args, .. } => {
            lint_unreachable_expr(callee, diagnostics, cancellation);
            for arg in args {
                lint_unreachable_expr(arg, diagnostics, cancellation);
            }
        }
        ExprKind::ArrowFn { body, .. } | ExprKind::Loop { body } => {
            lint_unreachable_block(body, diagnostics, cancellation);
        }
        ExprKind::If {
            cond,
            then_block,
            else_block,
        } => {
            lint_unreachable_expr(cond, diagnostics, cancellation);
            lint_unreachable_block(then_block, diagnostics, cancellation);
            if let Some(body) = else_block {
                lint_unreachable_block(body, diagnostics, cancellation);
            }
        }
        ExprKind::In { key, object } => {
            lint_unreachable_expr(key, diagnostics, cancellation);
            lint_unreachable_expr(object, diagnostics, cancellation);
        }
        ExprKind::Range { start, end, .. } => {
            lint_unreachable_expr(start, diagnostics, cancellation);
            lint_unreachable_expr(end, diagnostics, cancellation);
        }
        ExprKind::JsxElement(element) => {
            lint_unreachable_jsx_element(element, diagnostics, cancellation)
        }
        ExprKind::JsxFragment(fragment) => {
            lint_unreachable_jsx_children(&fragment.children, diagnostics, cancellation)
        }
        ExprKind::NewSet { initial, .. } | ExprKind::NewMap { initial, .. } => {
            if let Some(value) = initial {
                lint_unreachable_expr(value, diagnostics, cancellation);
            }
        }
        ExprKind::Is { expr, .. } => lint_unreachable_expr(expr, diagnostics, cancellation),
        _ => {}
    }
}

fn lint_unreachable_jsx_element(
    element: &JsxElement,
    diagnostics: &mut Vec<RuleDiagnostic>,
    cancellation: Option<&AtomicBool>,
) {
    for attribute in &element.attributes {
        if let Some(JsxAttributeValue::Expr(value)) = &attribute.value {
            lint_unreachable_expr(value, diagnostics, cancellation);
        }
    }
    lint_unreachable_jsx_children(&element.children, diagnostics, cancellation);
}

fn lint_unreachable_jsx_children(
    children: &[JsxChild],
    diagnostics: &mut Vec<RuleDiagnostic>,
    cancellation: Option<&AtomicBool>,
) {
    for child in children {
        match child {
            JsxChild::Element(element) => {
                lint_unreachable_jsx_element(element, diagnostics, cancellation);
            }
            JsxChild::Fragment(fragment) => {
                lint_unreachable_jsx_children(&fragment.children, diagnostics, cancellation);
            }
            JsxChild::Expr(expr) => lint_unreachable_expr(expr, diagnostics, cancellation),
            JsxChild::Text(_) => {}
        }
    }
}
