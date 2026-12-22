use super::BorrowChecker;
use crate::ast::*;
use crate::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub(crate) struct VarState {
    pub(super) mutable: bool,
    pub(super) ty: Type,
    pub(super) scope_level: usize,
    pub(super) is_parameter: bool,
    pub(super) availability: Availability,
    pub(super) borrow: BorrowState,
    pub(super) active_borrow: Option<ActiveBorrow>,
    pub(super) known_non_null: bool,
    pub(super) dead: bool,
    pub(super) moved_fields: Vec<String>,
    pub(super) captured_by: Option<crate::span::Span>,
    /// The copy a closure that is kept works on.
    pub(super) copied_into_closure: bool,
    /// The value of a signal or a store: every read takes the current one, so
    /// no read moves it.
    pub(super) reactive: bool,
    /// The outer bindings a closure kept in this one writes to.
    pub(super) writes: Vec<OuterWrite>,
}

/// A binding a closure writes to, by the scope that declares it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OuterWrite {
    pub(super) scope: usize,
    pub(super) name: String,
    /// The fields that lead to what is written, empty for the whole value.
    pub(super) path: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Availability {
    Available,
    Moved,
    Dropped,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum BorrowState {
    None,
    Immutable(usize),
    Mutable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ActiveBorrow {
    pub(super) source: String,
    pub(super) mutable: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct ReferenceOrigin {
    pub(super) source: String,
    pub(super) source_scope_level: usize,
    pub(super) source_is_parameter: bool,
    pub(super) source_ty: Type,
}

pub(crate) type Scope = HashMap<String, VarState>;

#[derive(Debug, Clone)]
pub(crate) struct ScheduledFinalizer {
    pub(super) captures: HashSet<String>,
    pub(super) consumes: HashSet<String>,
}

impl BorrowChecker {
    pub(super) fn push_scope(&mut self) {
        self.scopes.push(HashMap::default());
        self.finalizer_scopes.push(Vec::new());
    }

    pub(super) fn pop_scope(&mut self) {
        debug_assert_eq!(self.finalizer_scopes.len(), self.scopes.len());
        self.scopes.pop();
        self.finalizer_scopes.pop();
        self.refresh_persistent_borrows();
    }

    pub(super) fn register_finalizer(&mut self, body: &[Stmt]) {
        let consumes = self.finalizer_consumptions(body);
        for name in &consumes {
            if self
                .finalizer_scopes
                .iter()
                .flat_map(|scope| scope.iter())
                .any(|finalizer| finalizer.consumes.contains(name))
            {
                self.error(format!(
                    "error: cannot schedule consumption of `{name}` because a pending finalizer already consumes it"
                ));
            }
        }
        self.finalizer_scopes
            .last_mut()
            .expect("the root lexical finalizer scope is always present")
            .push(ScheduledFinalizer {
                captures: crate::free_names::closure_free_names(&[], body),
                consumes,
            });
    }

    pub(super) fn finalizer_consumptions(&self, body: &[Stmt]) -> HashSet<String> {
        let mut consumed = HashSet::default();
        for statement in body {
            self.collect_finalizer_consumptions(statement, &mut consumed);
        }
        consumed
    }

    pub(super) fn collect_finalizer_consumptions(
        &self,
        statement: &Stmt,
        consumed: &mut HashSet<String>,
    ) {
        match statement.kind() {
            StmtKind::Expr(Expr {
                kind: ExprKind::FnCall { callee, args, .. },
                ..
            }) if self.consuming_imports.contains(callee) => {
                if let Some(Expr {
                    kind: ExprKind::Ident(name),
                    ..
                }) = args.first()
                {
                    consumed.insert(name.clone());
                }
            }
            StmtKind::Expr(Expr {
                kind:
                    ExprKind::MethodCall {
                        object,
                        method,
                        args,
                        ..
                    },
                ..
            }) if self.replacing_imports.contains(method) => {
                if let ExprKind::Ident(name) = object.kind() {
                    consumed.insert(name.clone());
                }
                for arg in args {
                    if let ExprKind::Ident(name) = arg.kind() {
                        consumed.insert(name.clone());
                    }
                }
            }
            StmtKind::TryCatch {
                try_body,
                catch_body,
                finally_body,
                ..
            } => {
                for inner in try_body {
                    self.collect_finalizer_consumptions(inner, consumed);
                }
                for inner in catch_body {
                    self.collect_finalizer_consumptions(inner, consumed);
                }
                if let Some(finally_body) = finally_body {
                    for inner in finally_body {
                        self.collect_finalizer_consumptions(inner, consumed);
                    }
                }
            }
            StmtKind::While { body, .. }
            | StmtKind::DoWhile { body, .. }
            | StmtKind::For { body, .. }
            | StmtKind::ForOf { body, .. }
            | StmtKind::ForIn { body, .. } => {
                for inner in body {
                    self.collect_finalizer_consumptions(inner, consumed);
                }
            }
            StmtKind::Switch { cases, default, .. } => {
                for case in cases {
                    for inner in &case.body {
                        self.collect_finalizer_consumptions(inner, consumed);
                    }
                }
                if let Some(default) = default {
                    for inner in default {
                        self.collect_finalizer_consumptions(inner, consumed);
                    }
                }
            }
            StmtKind::Match { arms, default, .. } => {
                for arm in arms {
                    for inner in &arm.body {
                        self.collect_finalizer_consumptions(inner, consumed);
                    }
                }
                if let Some(default) = default {
                    for inner in default {
                        self.collect_finalizer_consumptions(inner, consumed);
                    }
                }
            }
            _ => {}
        }
    }

    pub(super) fn is_captured_by_pending_finalizer(&self, name: &str) -> bool {
        self.finalizer_scopes
            .iter()
            .flat_map(|scope| scope.iter())
            .any(|finalizer| finalizer.captures.contains(name))
    }

    pub(super) fn declare(&mut self, name: &str, mutable: bool, ty: Type) {
        self.declare_with_active_borrow(name, mutable, ty, None, false);
    }

    pub(super) fn declare_parameter(&mut self, name: &str, mutable: bool, ty: Type) {
        self.declare_with_active_borrow(name, mutable, ty, None, true);
    }

    pub(super) fn declare_with_active_borrow(
        &mut self,
        name: &str,
        mutable: bool,
        ty: Type,
        active_borrow: Option<ActiveBorrow>,
        is_parameter: bool,
    ) {
        // Writes to a reference binding go to the value it points at: allowed
        // through `&mut T`, refused through `&T`, whatever the binding's `mut`.
        let mutable = match &ty {
            Type::MutRef(_) => true,
            Type::Ref(_) => false,
            _ => mutable,
        };
        let scope_level = self.current_scope_level();
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(
                name.to_string(),
                VarState {
                    mutable,
                    ty,
                    scope_level,
                    is_parameter,
                    availability: Availability::Available,
                    borrow: BorrowState::None,
                    active_borrow,
                    known_non_null: false,
                    dead: false,
                    moved_fields: Vec::new(),
                    captured_by: None,
                    copied_into_closure: false,
                    writes: Vec::new(),
                    reactive: false,
                },
            );
        }
        self.refresh_persistent_borrows();
    }

    pub(super) fn is_reactive(&self, name: &str) -> bool {
        self.lookup(name).is_some_and(|var| var.reactive)
    }

    pub(super) fn current_scope_level(&self) -> usize {
        self.scopes.len().saturating_sub(1)
    }

    pub(super) fn refresh_persistent_borrows(&mut self) {
        let mut persistent = HashMap::<String, BorrowState>::default();
        for scope in &self.scopes {
            for var in scope.values() {
                if var.dead {
                    continue;
                }
                let Some(active) = &var.active_borrow else {
                    continue;
                };
                let entry = persistent
                    .entry(active.source.clone())
                    .or_insert(BorrowState::None);
                if active.mutable {
                    *entry = BorrowState::Mutable;
                } else if !matches!(entry, BorrowState::Mutable) {
                    let count = match entry {
                        BorrowState::Immutable(count) => *count + 1,
                        BorrowState::None => 1,
                        BorrowState::Mutable => unreachable!(),
                    };
                    *entry = BorrowState::Immutable(count);
                }
            }
        }

        for scope in &mut self.scopes {
            for var in scope.values_mut() {
                var.borrow = BorrowState::None;
            }
        }

        for (name, borrow) in persistent {
            if let Some(var) = self.lookup_mut(&name) {
                var.borrow = borrow;
            }
        }
    }

    pub(super) fn lookup(&self, name: &str) -> Option<&VarState> {
        for scope in self.scopes.iter().rev() {
            if let Some(var) = scope.get(name) {
                return Some(var);
            }
        }
        None
    }

    /// A binding of the module lives as long as the program, so a closure reads
    /// it where it is, as a function does, instead of taking it along.
    pub(super) fn is_module_binding(&self, name: &str) -> bool {
        self.scopes
            .iter()
            .rposition(|scope| scope.contains_key(name))
            == Some(0)
    }

    pub(super) fn lookup_mut(&mut self, name: &str) -> Option<&mut VarState> {
        for scope in self.scopes.iter_mut().rev() {
            if let Some(var) = scope.get_mut(name) {
                return Some(var);
            }
        }
        None
    }

    /// Reports a use of the field `moved` of `root` after it was moved out,
    /// remembering where that move happened.
    pub(super) fn moved_field_error(&mut self, root: &str, moved: &str, message: String) {
        if let Some(site) = self
            .field_move_sites
            .get(&(root.to_string(), moved.to_string()))
            .copied()
        {
            self.error_move_sites.entry(message.clone()).or_insert(site);
        }
        self.error(message);
    }

    /// Checks what `span` covers, so an error found there is reported there.
    /// Code the compiler wrote has no position and stays within its parent.
    pub(super) fn at_site(&mut self, span: crate::span::Span, check: impl FnOnce(&mut Self)) {
        let outer = self.current_site;
        if span.end > span.start {
            self.current_site = Some(span);
        }
        check(self);
        self.current_site = outer;
    }

    /// Remembers that the closures being checked write to `name`, when it
    /// belongs to the code around them.
    pub(super) fn note_write(&mut self, name: &str) {
        self.note_write_to(name, Vec::new(), None);
    }

    /// The fields that lead from a binding to `field` of `place`, up to the
    /// first index.
    pub(super) fn place_fields(place: &Expr, field: Option<&str>) -> Vec<String> {
        let mut fields = field.map(str::to_string).into_iter().collect::<Vec<_>>();
        let mut current = place;
        loop {
            match current.kind() {
                ExprKind::FieldAccess { object, field } => {
                    fields.push(field.clone());
                    current = object;
                }
                ExprKind::IndexAccess { object, .. } => {
                    fields.clear();
                    current = object;
                }
                _ => break,
            }
        }
        fields.reverse();
        fields
    }

    /// Same for part of `name`, written by the closure `by` when it is called.
    pub(super) fn note_write_to(&mut self, name: &str, path: Vec<String>, by: Option<&str>) {
        let Some(scope) = self
            .scopes
            .iter()
            .rposition(|scope| scope.contains_key(name))
        else {
            return;
        };
        let write = OuterWrite {
            scope,
            name: name.to_string(),
            path,
        };
        if let Some((_, method)) = self.visited.iter().find(|(visited, _)| {
            visited.scope == write.scope
                && visited.name == write.name
                && (visited.path.starts_with(&write.path) || write.path.starts_with(&visited.path))
        }) {
            let changed = std::iter::once(name)
                .chain(write.path.iter().map(String::as_str))
                .collect::<Vec<_>>()
                .join(".");
            let message = match by {
                Some(closure) => format!(
                    "error: cannot call `{closure}`: it changes `{changed}` while `{method}` goes over its elements"
                ),
                None => {
                    format!(
                        "error: cannot change `{changed}` while `{method}` goes over its elements"
                    )
                }
            };
            self.error(message);
        }
        for (enclosing, writes) in &mut self.closure_writes {
            if scope < *enclosing && !writes.contains(&write) {
                writes.push(write.clone());
            }
        }
    }

    /// Calling a closure, or handing it to someone who may, performs its
    /// writes, which must not reach a value that is borrowed.
    pub(super) fn check_closure_writes(&mut self, closure: &str) {
        let Some(variable) = self.lookup(closure) else {
            return;
        };
        for write in variable.writes.clone() {
            self.note_write_to(&write.name, write.path.clone(), Some(closure));
            let borrowed = self
                .scopes
                .get(write.scope)
                .and_then(|scope| scope.get(&write.name))
                .is_some_and(|variable| variable.borrow != BorrowState::None);
            if borrowed {
                self.error(format!(
                    "error: cannot call `{closure}`: it changes `{}` while it is borrowed",
                    write.name
                ));
            }
        }
    }

    /// Refuses a write to `name`, which the program may not change.
    pub(super) fn immutable_write_error(&mut self, name: &str, copied: bool, verb: &str) {
        self.error(if copied {
            format!(
                "error: cannot assign to `{name}` from inside a closure that outlives its scope"
            )
        } else {
            format!("error: cannot assign {verb} `{name}` (declared with `const`)")
        });
    }

    pub(super) fn error(&mut self, msg: impl Into<String>) {
        let rendered = msg.into();
        if !self.errors.contains(&rendered) {
            if let Some(site) = self.current_site {
                self.error_sites.insert(rendered.clone(), site);
            }
            self.errors.push(rendered);
        }
    }
}

pub(super) fn field_borrow_type(field: &crate::ast::Field) -> Type {
    if field.optional && !matches!(field.ty, Type::Optional(_)) {
        Type::Optional(Box::new(field.ty.clone()))
    } else {
        field.ty.clone()
    }
}

pub(super) fn is_reference_type(ty: &Type) -> bool {
    matches!(transparent_borrow_type(ty), Type::Ref(_) | Type::MutRef(_))
}

pub(super) fn transparent_borrow_type(ty: &Type) -> &Type {
    match ty {
        Type::Readonly(inner) => transparent_borrow_type(inner),
        other => other,
    }
}

pub(crate) fn is_sync_array_method(method: &str) -> bool {
    matches!(
        method,
        "map"
            | "filter"
            | "partition"
            | "uniqueBy"
            | "groupBy"
            | "some"
            | "every"
            | "find"
            | "findLast"
            | "findIndex"
            | "findLastIndex"
            | "forEach"
            | "reduce"
            | "reduceRight"
            | "sort"
            | "toSorted"
            | "flat"
            | "flatMap"
    )
}

pub(super) fn switch_clause_falls_through(body: &[Stmt]) -> bool {
    for statement in body {
        let exits = match statement.kind() {
            StmtKind::Break(_) | StmtKind::Continue | StmtKind::Return(_) | StmtKind::Throw(_) => {
                true
            }
            StmtKind::Expr(Expr {
                kind:
                    ExprKind::If {
                        then_block,
                        else_block: Some(else_block),
                        ..
                    },
                ..
            }) => {
                !switch_clause_falls_through(then_block) && !switch_clause_falls_through(else_block)
            }
            StmtKind::TryCatch {
                try_body,
                catch_body,
                finally_body,
                ..
            } => {
                finally_body
                    .as_ref()
                    .is_some_and(|body| !switch_clause_falls_through(body))
                    || (!switch_clause_falls_through(try_body)
                        && !switch_clause_falls_through(catch_body))
            }
            _ => false,
        };
        if exits {
            return false;
        }
    }
    true
}

pub(super) fn field_move_path(expr: &Expr) -> Option<(String, String)> {
    let mut segments = Vec::new();
    let mut current = expr;
    loop {
        match current.kind() {
            ExprKind::FieldAccess { object, field } => {
                segments.push(field.clone());
                current = object;
            }
            ExprKind::Ident(name) if !segments.is_empty() => {
                segments.reverse();
                return Some((name.clone(), segments.join(".")));
            }
            _ => return None,
        }
    }
}

pub(super) fn paths_overlap(left: &str, right: &str) -> bool {
    left == right
        || left.starts_with(&format!("{right}."))
        || right.starts_with(&format!("{left}."))
}
