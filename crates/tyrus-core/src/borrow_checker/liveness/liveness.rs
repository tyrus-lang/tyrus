use crate::ast::*;
use crate::collections::HashMap;
use crate::mentions::{mention_expr, mention_stmt};

pub(super) fn last_mentions(stmts: &[Stmt]) -> HashMap<String, usize> {
    let mut last = HashMap::default();
    let mut carriers: Vec<(Vec<String>, Vec<String>)> = Vec::new();
    for (index, stmt) in stmts.iter().enumerate() {
        let mut defined = Vec::new();
        defined_names(stmt, &mut |name| defined.push(name.to_string()));
        let carries = !defined.is_empty();
        let mut mentioned = Vec::new();
        mention_stmt(stmt, &mut |name| {
            if let Some(slot) = last.get_mut(name) {
                *slot = index;
            } else {
                last.insert(name.to_string(), index);
            }
            if carries {
                mentioned.push(name.to_string());
            }
        });
        if carries {
            carriers.push((defined, mentioned));
        }
    }

    if let Some(last_index) = stmts.len().checked_sub(1) {
        for stmt in stmts {
            if !matches!(stmt.kind(), StmtKind::Defer { .. }) {
                continue;
            }
            mention_stmt(stmt, &mut |name| {
                if let Some(slot) = last.get_mut(name) {
                    *slot = last_index;
                } else {
                    last.insert(name.to_string(), last_index);
                }
            });
        }
    }

    loop {
        let mut changed = false;
        for (defined, mentioned) in &carriers {
            let Some(holder_last) = defined
                .iter()
                .filter_map(|name| last.get(name))
                .max()
                .copied()
            else {
                continue;
            };
            for name in mentioned {
                let entry = last.entry(name.clone()).or_insert(holder_last);
                if *entry < holder_last {
                    *entry = holder_last;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }

    last
}

pub(super) fn defined_names(stmt: &Stmt, visit: &mut dyn FnMut(&str)) {
    match stmt.kind() {
        StmtKind::VarDecl { name, .. }
        | StmtKind::Assign { name, .. }
        | StmtKind::IndexAssign { name, .. } => visit(name),
        StmtKind::ArrayDestructure { bindings, .. }
        | StmtKind::ObjectDestructure { bindings, .. } => {
            for binding in bindings {
                visit(&binding.name);
            }
        }
        StmtKind::FieldAssign { object, .. } => mention_expr(object, visit),
        StmtKind::Return(_)
        | StmtKind::Break(_)
        | StmtKind::Continue
        | StmtKind::Defer { .. }
        | StmtKind::Throw(_)
        | StmtKind::Expr(_)
        | StmtKind::TryCatch { .. }
        | StmtKind::While { .. }
        | StmtKind::DoWhile { .. }
        | StmtKind::For { .. }
        | StmtKind::ForOf { .. }
        | StmtKind::ForIn { .. }
        | StmtKind::Switch { .. }
        | StmtKind::Match { .. } => {}
    }
}
