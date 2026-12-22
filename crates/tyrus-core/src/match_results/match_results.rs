//! `const value = match subject { pattern => result, ... };`.
//!
//! The parser writes it as three statements: a binding without a value, an
//! ordinary `match` whose arms assign it, and the declaration the source
//! shows, which takes the value from it. Every later stage then knows what to
//! do with ownership, suspension and narrowing. The binding in the middle has a
//! name no source can spell, so an arm such as `Ok(value) => value` still means
//! the payload.

use crate::ast::{Expr, ExprKind, Item, Program, Stmt, StmtKind, Type};
use crate::collections::HashMap;
use crate::span::Span;

const SUFFIX: &str = "$match";

/// The binding that holds the value of the `match` declaring `name`.
pub fn temporary(name: &str) -> String {
    format!("{name}{SUFFIX}")
}

/// The name the source declares, when `name` is the binding of its `match`.
pub fn declared_name(name: &str) -> Option<&str> {
    name.strip_suffix(SUFFIX)
}

/// The declaration that takes the value the `match` before it produced.
pub fn is_final_declaration(statement: &Stmt) -> bool {
    let StmtKind::VarDecl {
        name,
        value: Some(value),
        ..
    } = statement.kind()
    else {
        return false;
    };
    matches!(value.kind(), ExprKind::Ident(source) if declared_name(source) == Some(name))
}

/// The binding without a value that a `match` assigns.
pub fn is_temporary_declaration(statement: &Stmt) -> bool {
    matches!(statement.kind(), StmtKind::VarDecl { name, .. } if declared_name(name).is_some())
}

/// Writes the types the checker settled for the bindings the source left
/// without an annotation, which code generation reads from the tree.
pub(crate) fn annotate(program: &mut Program, types: &HashMap<Span, Type>) {
    for item in &mut program.items {
        match item {
            Item::FnDecl { body, .. } => annotate_statements(body, types),
            Item::Stmt(statement) => annotate_statements(std::slice::from_mut(statement), types),
            Item::BehaviorInterfaceDecl { methods, .. } => {
                for method in methods {
                    annotate_statements(&mut method.body, types);
                }
            }
            _ => {}
        }
    }
    crate::ctfe::rewrite_expressions(program, &mut |expr| {
        for body in expression_bodies(expr) {
            annotate_statements(body, types);
        }
        false
    });
}

fn expression_bodies(expr: &mut Expr) -> Vec<&mut Vec<Stmt>> {
    match &mut expr.kind {
        ExprKind::ArrowFn { body, .. } | ExprKind::Loop { body } => vec![body],
        ExprKind::If {
            then_block,
            else_block,
            ..
        } => {
            let mut bodies = vec![then_block];
            bodies.extend(else_block);
            bodies
        }
        _ => Vec::new(),
    }
}

/// Visits the statements in `statements` and in the blocks of each one; the
/// blocks inside expressions are visited with the expressions.
fn annotate_statements(statements: &mut [Stmt], types: &HashMap<Span, Type>) {
    for statement in statements {
        let span = statement.span;
        match &mut statement.kind {
            StmtKind::VarDecl { name, ty, .. } if matches!(ty, Type::Infer) => {
                if declared_name(name).is_some()
                    && let Some(settled) = types.get(&span)
                {
                    *ty = settled.clone();
                }
            }
            StmtKind::Defer { body, .. }
            | StmtKind::While { body, .. }
            | StmtKind::DoWhile { body, .. }
            | StmtKind::For { body, .. }
            | StmtKind::ForOf { body, .. }
            | StmtKind::ForIn { body, .. } => annotate_statements(body, types),
            StmtKind::TryCatch {
                try_body,
                catch_body,
                finally_body,
                ..
            } => {
                annotate_statements(try_body, types);
                annotate_statements(catch_body, types);
                if let Some(body) = finally_body {
                    annotate_statements(body, types);
                }
            }
            StmtKind::Switch { cases, default, .. } => {
                for case in cases {
                    annotate_statements(&mut case.body, types);
                }
                if let Some(body) = default {
                    annotate_statements(body, types);
                }
            }
            StmtKind::Match { arms, default, .. } => {
                for arm in arms {
                    annotate_statements(&mut arm.body, types);
                }
                if let Some(body) = default {
                    annotate_statements(body, types);
                }
            }
            StmtKind::VarDecl {
                onfail:
                    Some(crate::ast::OnFail {
                        handler: crate::ast::OnFailHandler::Block(body),
                        ..
                    }),
                ..
            } => annotate_statements(body, types),
            _ => {}
        }
    }
}
