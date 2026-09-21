use crate::ast::*;
use crate::mentions::{mention_expr, mention_stmt};
use std::collections::{HashMap, HashSet};

/// Tracks the ownership and borrow state of a variable.
#[derive(Debug, Clone)]
struct VarState {
    mutable: bool,
    ty: Type,
    scope_level: usize,
    is_parameter: bool,
    availability: Availability,
    borrow: BorrowState,
    /// Source variable borrowed by this binding while it remains in scope.
    active_borrow: Option<ActiveBorrow>,
    /// True when control-flow analysis proved an optional value is not null.
    known_non_null: bool,
    /// True once the binding is past its last mention in the block that holds
    /// it. A dead binding still occupies the scope, names must stay resolvable
    /// and a later declaration must still shadow rather than collide, but the
    /// borrow it was holding is released. See the non-lexical lifetimes section
    /// at the end of this file.
    dead: bool,
    /// Field paths moved out of this binding (`items`, `inner.tag`). The
    /// binding stays usable through its other fields; the whole value and
    /// these paths are not, until they are assigned again.
    moved_fields: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Availability {
    Available,
    Moved,
    Dropped,
}

#[cfg(test)]
#[path = "../../tests/unit/borrow_checker.rs"]
mod tests;

#[derive(Debug, Clone, PartialEq)]
enum BorrowState {
    /// Not borrowed.
    None,
    /// Borrowed immutably N times.
    Immutable(usize),
    /// Borrowed mutably once.
    Mutable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ActiveBorrow {
    source: String,
    mutable: bool,
}

#[derive(Debug, Clone)]
struct ReferenceOrigin {
    source: String,
    source_scope_level: usize,
    source_is_parameter: bool,
    source_ty: Type,
}

/// A scope is a stack of variable maps.
/// Inner scopes shadow outer ones; on exit, borrow states are released.
type Scope = HashMap<String, VarState>;

/// A finalizer registered in one lexical scope. Its captures remain live until
/// that scope takes a structured exit.
#[derive(Debug, Clone)]
struct ScheduledFinalizer {
    captures: HashSet<String>,
    consumes: HashSet<String>,
}

pub struct BorrowChecker {
    scopes: Vec<Scope>,
    finalizer_scopes: Vec<Vec<ScheduledFinalizer>>,
    errors: Vec<String>,
    warnings: Vec<String>,
    external_names: HashSet<String>,
    /// Interfaces declared in this module. Their `fromJson` automatic method is
    /// a type-level call, so its receiver is not an ordinary lexical variable.
    data_interface_names: HashSet<String>,
    /// Enum names, declared as bindings so `Status.Success` resolves, but not
    /// values anyone can own: `Status.Success` reads a constant, it does not
    /// take a field out of an object.
    enum_namespaces: HashSet<String>,
    /// Prefixes whose names are all externally provided (namespace imports).
    external_prefixes: Vec<String>,
    /// Local names imported for native operations that consume their argument.
    consuming_imports: HashSet<String>,
    replacing_imports: HashSet<String>,
    /// Nesting of the current async function context. Nested non-async
    /// functions reset this to zero while their body is checked.
    async_depth: usize,
    /// True while checking the callback argument of a known-synchronous array method.
    /// Closures in this position borrow their captures by reference (stack env) rather
    /// than moving them, so non-Copy captures must not be invalidated in the outer scope.
    in_non_escaping_callback: bool,
    /// Fields of every interface this module can see, local and imported, so a
    /// move out of a field can tell whether its owner carries validation rules.
    interface_fields: HashMap<String, Vec<Field>>,
}

impl Default for BorrowChecker {
    fn default() -> Self {
        Self::new()
    }
}

impl BorrowChecker {
    pub fn new() -> Self {
        Self {
            scopes: vec![HashMap::new()],
            finalizer_scopes: vec![Vec::new()],
            errors: vec![],
            warnings: vec![],
            external_names: HashSet::new(),
            data_interface_names: HashSet::new(),
            enum_namespaces: HashSet::new(),
            external_prefixes: Vec::new(),
            consuming_imports: HashSet::new(),
            replacing_imports: HashSet::new(),
            async_depth: 0,
            in_non_escaping_callback: false,
            interface_fields: HashMap::new(),
        }
    }

    /// The fields of the interfaces this module imports, or reaches through the
    /// fields of those it imports. Local interfaces are added by `check_program`.
    pub fn set_interface_fields(&mut self, fields: HashMap<String, Vec<Field>>) {
        self.interface_fields.extend(fields);
    }

    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
        self.finalizer_scopes.push(Vec::new());
    }

    fn pop_scope(&mut self) {
        debug_assert_eq!(self.finalizer_scopes.len(), self.scopes.len());
        self.scopes.pop();
        self.finalizer_scopes.pop();
        self.refresh_persistent_borrows();
    }

    fn register_finalizer(&mut self, body: &[Stmt]) {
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
                captures: closure_capture_names(&[], body),
                consumes,
            });
    }

    fn finalizer_consumptions(&self, body: &[Stmt]) -> HashSet<String> {
        let mut consumed = HashSet::new();
        for statement in body {
            self.collect_finalizer_consumptions(statement, &mut consumed);
        }
        consumed
    }

    fn collect_finalizer_consumptions(&self, statement: &Stmt, consumed: &mut HashSet<String>) {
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
            StmtKind::Defer { body, .. }
            | StmtKind::While { body, .. }
            | StmtKind::ForOf { body, .. }
            | StmtKind::ForIn { body, .. } => {
                for statement in body {
                    self.collect_finalizer_consumptions(statement, consumed);
                }
            }
            StmtKind::DoWhile { body, .. } => {
                for statement in body {
                    self.collect_finalizer_consumptions(statement, consumed);
                }
            }
            StmtKind::For {
                init, update, body, ..
            } => {
                self.collect_finalizer_consumptions(init, consumed);
                self.collect_finalizer_consumptions(update, consumed);
                for statement in body {
                    self.collect_finalizer_consumptions(statement, consumed);
                }
            }
            StmtKind::TryCatch {
                try_body,
                catch_body,
                finally_body,
                ..
            } => {
                for statement in try_body
                    .iter()
                    .chain(catch_body)
                    .chain(finally_body.iter().flatten())
                {
                    self.collect_finalizer_consumptions(statement, consumed);
                }
            }
            StmtKind::Switch { cases, default, .. } => {
                for statement in cases
                    .iter()
                    .flat_map(|case| case.body.iter())
                    .chain(default.iter().flatten())
                {
                    self.collect_finalizer_consumptions(statement, consumed);
                }
            }
            StmtKind::Match { arms, default, .. } => {
                for statement in arms
                    .iter()
                    .flat_map(|arm| arm.body.iter())
                    .chain(default.iter().flatten())
                {
                    self.collect_finalizer_consumptions(statement, consumed);
                }
            }
            _ => {}
        }
    }

    fn is_captured_by_pending_finalizer(&self, name: &str) -> bool {
        self.finalizer_scopes
            .iter()
            .rev()
            .flat_map(|scope| scope.iter())
            .any(|finalizer| finalizer.captures.contains(name))
    }

    fn declare_match_bindings(&mut self, pattern: &MatchPattern) {
        match pattern {
            MatchPattern::Binding(name) => {
                self.declare(name, false, Type::Infer);
            }
            MatchPattern::ResultVariant {
                binding: Some(name),
                ..
            } => {
                self.declare(name, false, Type::Infer);
            }
            MatchPattern::Object(fields) => {
                for field in fields {
                    if let Some(binding) = &field.binding {
                        self.declare(binding, false, Type::Infer);
                    }
                }
            }
            MatchPattern::EnumVariant {
                binding: Some(binding),
                ..
            } => self.declare_match_bindings(binding),
            MatchPattern::EnumVariant { binding: None, .. } => {}
            MatchPattern::Tuple(elements) => {
                for element in elements {
                    self.declare_match_bindings(element);
                }
            }
            MatchPattern::Array { elements, .. } => {
                for element in elements {
                    self.declare_match_bindings(&element.pattern);
                }
            }
            _ => {}
        }
    }

    fn declare(&mut self, name: &str, mutable: bool, ty: Type) {
        self.declare_with_active_borrow(name, mutable, ty, None, false);
    }

    fn declare_parameter(&mut self, name: &str, mutable: bool, ty: Type) {
        self.declare_with_active_borrow(name, mutable, ty, None, true);
    }

    fn declare_with_active_borrow(
        &mut self,
        name: &str,
        mutable: bool,
        ty: Type,
        active_borrow: Option<ActiveBorrow>,
        is_parameter: bool,
    ) {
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
                },
            );
        }
    }

    fn current_scope_level(&self) -> usize {
        self.scopes.len().saturating_sub(1)
    }

    fn refresh_persistent_borrows(&mut self) {
        let mut persistent = HashMap::<String, BorrowState>::new();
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

    fn lookup(&self, name: &str) -> Option<&VarState> {
        for scope in self.scopes.iter().rev() {
            if let Some(v) = scope.get(name) {
                return Some(v);
            }
        }
        None
    }

    fn lookup_mut(&mut self, name: &str) -> Option<&mut VarState> {
        for scope in self.scopes.iter_mut().rev() {
            if scope.contains_key(name) {
                return scope.get_mut(name);
            }
        }
        None
    }

    fn error(&mut self, msg: impl Into<String>) {
        let message = msg.into();
        if !self.errors.contains(&message) {
            self.errors.push(message);
        }
    }

    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    /// Returns `(variable, non_null_when_true)` for `x !== null`,
    /// `null !== x`, `x === null`, and `null === x`.
    fn null_narrowing(expr: &Expr) -> Option<(&str, bool)> {
        let Expr {
            kind: ExprKind::BinOp { op, left, right },
            ..
        } = expr
        else {
            return None;
        };

        let name = match (left.as_ref(), right.as_ref()) {
            (
                Expr {
                    kind: ExprKind::Ident(name),
                    ..
                },
                Expr {
                    kind: ExprKind::Null | ExprKind::None,
                    ..
                },
            )
            | (
                Expr {
                    kind: ExprKind::Null | ExprKind::None,
                    ..
                },
                Expr {
                    kind: ExprKind::Ident(name),
                    ..
                },
            ) => name.as_str(),
            _ => return None,
        };

        match op {
            BinOp::Neq => Some((name, true)),
            BinOp::Eq => Some((name, false)),
            _ => None,
        }
    }

    fn apply_null_narrowing(&mut self, narrowing: Option<(&str, bool)>, branch_true: bool) {
        if let Some((name, non_null_when_true)) = narrowing {
            if non_null_when_true == branch_true {
                if let Some(var) = self.lookup_mut(name) {
                    var.known_non_null = true;
                }
            }
        }
    }

    /// Returns `(variable, type_name, narrow_to_type_when_true)` for
    /// `typeof x === "typename"` / `typeof x !== "typename"`.
    fn typeof_narrowing(expr: &Expr) -> Option<(String, String, bool)> {
        let Expr {
            kind: ExprKind::BinOp { op, left, right },
            ..
        } = expr
        else {
            return None;
        };
        let (typeof_expr, type_name) = match (left.as_ref(), right.as_ref()) {
            (
                Expr {
                    kind: ExprKind::Typeof(inner),
                    ..
                },
                Expr {
                    kind: ExprKind::StrLit(name),
                    ..
                },
            ) => (inner, name.clone()),
            (
                Expr {
                    kind: ExprKind::StrLit(name),
                    ..
                },
                Expr {
                    kind: ExprKind::Typeof(inner),
                    ..
                },
            ) => (inner, name.clone()),
            _ => return None,
        };
        let var_name = match typeof_expr.as_ref().kind() {
            ExprKind::Ident(name) => name.clone(),
            _ => return None,
        };
        match op {
            BinOp::Eq => Some((var_name, type_name, true)),
            BinOp::Neq => Some((var_name, type_name, false)),
            _ => None,
        }
    }

    fn apply_typeof_narrowing(
        &mut self,
        narrowing: Option<&(String, String, bool)>,
        branch_true: bool,
    ) {
        if let Some((name, _type_name, is_type_in_then)) = narrowing {
            if *is_type_in_then == branch_true {
                if let Some(var) = self.lookup_mut(name) {
                    // Mark the variable as known-non-null when narrowed to a concrete type
                    // (typeof narrowing implies the value is not null/undefined)
                    var.known_non_null = true;
                }
            }
        }
    }

    fn merge_branch_scopes(base: &[Scope], branches: &[Vec<Scope>]) -> Vec<Scope> {
        let mut merged = base.to_vec();
        for (scope_index, scope) in merged.iter_mut().enumerate() {
            for (name, var) in scope {
                var.availability = if branches.iter().all(|branch| {
                    branch
                        .get(scope_index)
                        .and_then(|scope| scope.get(name))
                        .is_some_and(|branch_var| {
                            branch_var.availability == Availability::Available
                        })
                }) {
                    Availability::Available
                } else if branches.iter().all(|branch| {
                    branch
                        .get(scope_index)
                        .and_then(|scope| scope.get(name))
                        .is_some_and(|branch_var| branch_var.availability == Availability::Dropped)
                }) {
                    Availability::Dropped
                } else {
                    Availability::Moved
                };
                var.known_non_null = branches.iter().all(|branch| {
                    branch
                        .get(scope_index)
                        .and_then(|scope| scope.get(name))
                        .is_some_and(|branch_var| branch_var.known_non_null)
                });
                // A field moved on any path that reaches here may be gone.
                let mut moved_fields = Vec::new();
                for branch_var in branches
                    .iter()
                    .filter_map(|branch| branch.get(scope_index).and_then(|scope| scope.get(name)))
                {
                    for path in &branch_var.moved_fields {
                        if !moved_fields.contains(path) {
                            moved_fields.push(path.clone());
                        }
                    }
                }
                var.moved_fields = moved_fields;
            }
        }
        merged
    }

    /// What every binding visible before a loop body holds, to compare with
    /// what it holds after one pass through the body.
    fn outer_move_state(&self) -> Vec<(usize, String, Availability, Vec<String>)> {
        self.scopes
            .iter()
            .enumerate()
            .flat_map(|(index, scope)| {
                scope.iter().map(move |(name, var)| {
                    (
                        index,
                        name.clone(),
                        var.availability,
                        var.moved_fields.clone(),
                    )
                })
            })
            .collect()
    }

    /// A loop body runs again with whatever the previous pass left. A binding
    /// from outside the loop that one pass moves, and does not assign again, is
    /// moved when the next pass reaches it: the second pass would use it and
    /// release it a second time. A body that always leaves the loop at its end
    /// has no next pass.
    fn report_moves_repeated_by_loop(
        &mut self,
        before: &[(usize, String, Availability, Vec<String>)],
        body: &[Stmt],
    ) {
        let leaves_every_pass = body.last().is_some_and(|stmt| {
            matches!(
                stmt.kind(),
                StmtKind::Return(_) | StmtKind::Throw(_) | StmtKind::Break(_)
            )
        });
        if leaves_every_pass {
            return;
        }
        let mut repeated = Vec::new();
        for (index, name, availability, moved_fields) in before {
            let Some(var) = self.scopes.get(*index).and_then(|scope| scope.get(name)) else {
                continue;
            };
            if *availability == Availability::Available && var.availability == Availability::Moved {
                repeated.push(format!(
                    "error: use of moved value: `{name}` (moved in the previous iteration of the loop)"
                ));
            }
            for path in &var.moved_fields {
                if !moved_fields.contains(path) {
                    repeated.push(format!(
                        "error: use of moved value: `{name}.{path}` (moved in the previous iteration of the loop)"
                    ));
                }
            }
        }
        for message in repeated {
            self.error(message);
        }
    }

    /// The same checks a read of `name` as a whole value gets, except for moved
    /// fields: a read through one of its fields asks about that path instead.
    fn check_binding_state(&mut self, name: &str) {
        match self.lookup(name) {
            None if !self.is_external(name) => {
                self.error(format!("error: use of undeclared variable `{name}`"))
            }
            Some(v) if v.availability == Availability::Moved => {
                self.error(format!("error: use of moved value: `{name}`"))
            }
            Some(v) if v.availability == Availability::Dropped => {
                self.error(format!("error: use of dropped value: `{name}`"))
            }
            Some(v) if v.borrow == BorrowState::Mutable => self.error(format!(
                "error: cannot use `{name}` while it is mutably borrowed"
            )),
            _ => {}
        }
    }

    /// Merge only paths that can reach the statement after the branch. A value
    /// consumed just before `return` or `throw` cannot make a value unavailable
    /// on a sibling path which remains in the current function.
    fn merge_reachable_branch_scopes(
        base: &[Scope],
        branches: &[(Vec<Scope>, bool)],
    ) -> Vec<Scope> {
        let reachable = branches
            .iter()
            .filter(|(_, reaches_next_statement)| *reaches_next_statement)
            .map(|(scopes, _)| scopes.clone())
            .collect::<Vec<_>>();
        if reachable.is_empty() {
            base.to_vec()
        } else {
            Self::merge_branch_scopes(base, &reachable)
        }
    }

    /// Whether at least one path through this block reaches the following
    /// statement in the enclosing function. `break` and `continue` are kept
    /// reachable here because they leave a loop, not the function itself.
    fn block_reaches_next_statement(stmts: &[Stmt]) -> bool {
        stmts.iter().all(Self::stmt_reaches_next_statement)
    }

    fn stmt_reaches_next_statement(stmt: &Stmt) -> bool {
        match stmt.kind() {
            StmtKind::Return(_) | StmtKind::Throw(_) => false,
            StmtKind::Expr(Expr {
                kind:
                    ExprKind::If {
                        then_block,
                        else_block: Some(else_block),
                        ..
                    },
                ..
            }) => {
                Self::block_reaches_next_statement(then_block)
                    || Self::block_reaches_next_statement(else_block)
            }
            StmtKind::TryCatch {
                try_body,
                catch_body,
                finally_body,
                ..
            } => {
                finally_body
                    .as_ref()
                    .is_none_or(|body| Self::block_reaches_next_statement(body))
                    && (Self::block_reaches_next_statement(try_body)
                        || Self::block_reaches_next_statement(catch_body))
            }
            _ => true,
        }
    }

    fn collect_reference_origins(&self, expr: &Expr, origins: &mut Vec<ReferenceOrigin>) {
        match expr.kind() {
            ExprKind::Borrow { name, .. } => {
                if let Some(source) = self.lookup(name) {
                    origins.push(ReferenceOrigin {
                        source: name.clone(),
                        source_scope_level: source.scope_level,
                        source_is_parameter: source.is_parameter,
                        source_ty: source.ty.clone(),
                    });
                }
            }
            ExprKind::Ident(name) => {
                if let Some(var) = self.lookup(name) {
                    if is_reference_type(&var.ty) {
                        let source_name = var
                            .active_borrow
                            .as_ref()
                            .map(|active| active.source.as_str())
                            .unwrap_or(name.as_str());
                        if let Some(source) = self.lookup(source_name) {
                            origins.push(ReferenceOrigin {
                                source: source_name.to_string(),
                                source_scope_level: source.scope_level,
                                source_is_parameter: source.is_parameter,
                                source_ty: source.ty.clone(),
                            });
                        }
                    }
                }
            }
            ExprKind::ObjectLit(fields) => {
                for (_, value) in fields {
                    self.collect_reference_origins(value, origins);
                }
            }
            ExprKind::ArrayLit(values) => {
                for value in values {
                    self.collect_reference_origins(value, origins);
                }
            }
            ExprKind::ArrayRepeat { value, count } => {
                self.collect_reference_origins(value, origins);
                self.collect_reference_origins(count, origins);
            }
            ExprKind::ObjectUpdate { base, fields } => {
                self.collect_reference_origins(base, origins);
                for (_, value) in fields {
                    self.collect_reference_origins(value, origins);
                }
            }
            ExprKind::FieldAccess { object, .. } | ExprKind::OptionalFieldAccess { object, .. } => {
                self.collect_reference_origins(object, origins)
            }
            ExprKind::IndexAccess { object, index } => {
                self.collect_reference_origins(object, origins);
                self.collect_reference_origins(index, origins);
            }
            ExprKind::Unwrap(inner)
            | ExprKind::Not(inner)
            | ExprKind::Neg(inner)
            | ExprKind::BitNot(inner)
            | ExprKind::Typeof(inner)
            | ExprKind::Spread(inner)
            | ExprKind::TypeAssert { value: inner, .. }
            | ExprKind::Is { expr: inner, .. }
            | ExprKind::ConstAssert(inner)
            | ExprKind::Comptime(inner)
            | ExprKind::PrefixIncr(inner)
            | ExprKind::PrefixDecr(inner)
            | ExprKind::PostfixIncr(inner)
            | ExprKind::PostfixDecr(inner) => self.collect_reference_origins(inner, origins),
            ExprKind::BinOp { left, right, .. } => {
                self.collect_reference_origins(left, origins);
                self.collect_reference_origins(right, origins);
            }
            ExprKind::ChainedComparison { terms, .. } => {
                for term in terms {
                    self.collect_reference_origins(term, origins);
                }
            }
            ExprKind::Pipeline { left, right } => {
                if contains_outer_topic(right) {
                    self.collect_reference_origins(left, origins);
                    self.collect_reference_origins(right, origins);
                } else {
                    match desugar_pipeline(left, right) {
                        Some(call) => self.collect_reference_origins(&call, origins),
                        None => {
                            self.collect_reference_origins(left, origins);
                            self.collect_reference_origins(right, origins);
                        }
                    }
                }
            }
            ExprKind::TemplateLit(parts) => {
                for part in parts {
                    if let TemplatePart::Expr(expr, _) = part {
                        self.collect_reference_origins(expr, origins);
                    }
                }
            }
            ExprKind::FnCall { args, .. } => {
                for arg in args {
                    self.collect_reference_origins(arg, origins);
                }
            }
            ExprKind::CallValue { callee, args, .. } => {
                self.collect_reference_origins(callee, origins);
                for arg in args {
                    self.collect_reference_origins(arg, origins);
                }
            }
            ExprKind::NewSet { initial, .. } | ExprKind::NewMap { initial, .. } => {
                if let Some(initial) = initial {
                    self.collect_reference_origins(initial, origins);
                }
            }
            ExprKind::MethodCall { object, args, .. }
            | ExprKind::OptionalMethodCall { object, args, .. } => {
                self.collect_reference_origins(object, origins);
                for arg in args {
                    self.collect_reference_origins(arg, origins);
                }
            }
            ExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                self.collect_reference_origins(cond, origins);
                self.collect_reference_origins(then_expr, origins);
                self.collect_reference_origins(else_expr, origins);
            }
            ExprKind::In { key, object } => {
                self.collect_reference_origins(key, origins);
                self.collect_reference_origins(object, origins);
            }
            ExprKind::Range { start, end, .. } => {
                self.collect_reference_origins(start, origins);
                self.collect_reference_origins(end, origins);
            }
            ExprKind::Await(inner) => {
                self.collect_reference_origins(inner, origins);
            }
            ExprKind::Try(inner) => {
                self.collect_reference_origins(inner, origins);
            }
            ExprKind::If { .. } | ExprKind::Loop { .. } | ExprKind::ArrowFn { .. } => {}
            ExprKind::IntLit(_)
            | ExprKind::UIntLit(_)
            | ExprKind::FloatLit(_)
            | ExprKind::DecimalLit(_)
            | ExprKind::StrLit(_)
            | ExprKind::RegexLit { .. }
            | ExprKind::BoolLit(_)
            | ExprKind::Null
            | ExprKind::None
            | ExprKind::Topic => {}
        }
    }

    fn active_borrow_for_expr(&self, expr: &Expr) -> Option<ActiveBorrow> {
        match expr.kind() {
            ExprKind::Borrow { mutable, name, .. } => Some(ActiveBorrow {
                source: name.clone(),
                mutable: *mutable,
            }),
            ExprKind::Ident(name) => self.lookup(name).and_then(|var| {
                if is_reference_type(&var.ty) {
                    Some(ActiveBorrow {
                        source: var
                            .active_borrow
                            .as_ref()
                            .map(|active| active.source.clone())
                            .unwrap_or_else(|| name.clone()),
                        mutable: matches!(transparent_borrow_type(&var.ty), Type::MutRef(_)),
                    })
                } else {
                    None
                }
            }),
            _ => None,
        }
    }

    fn validate_reference_assignment(&mut self, target_scope_level: usize, expr: &Expr) {
        let mut origins = Vec::new();
        self.collect_reference_origins(expr, &mut origins);
        for origin in origins {
            if origin.source_scope_level > target_scope_level {
                self.error(format!(
                    "error: borrowed value `{}` does not live long enough",
                    origin.source
                ));
            }
        }
    }

    fn validate_return_references(&mut self, expr: &Expr) {
        let mut origins = Vec::new();
        self.collect_reference_origins(expr, &mut origins);
        for origin in origins {
            if !self.reference_origin_can_escape_function(&origin) {
                self.error(format!(
                    "error: cannot return reference to local variable `{}`",
                    origin.source
                ));
            }
        }
    }

    fn reference_origin_can_escape_function(&self, origin: &ReferenceOrigin) -> bool {
        origin.source_scope_level == 0
            || (origin.source_is_parameter && is_reference_type(&origin.source_ty))
    }

    fn validate_no_borrow_across_await(&mut self) {
        if self.async_depth == 0 {
            return;
        }
        let mut crossing_borrows = Vec::new();
        for scope in &self.scopes {
            for (name, var) in scope {
                if var.scope_level == 0 || var.dead {
                    continue;
                }
                if let Some(active) = &var.active_borrow {
                    crossing_borrows.push((name.clone(), active.source.clone()));
                } else if is_reference_type(&var.ty) {
                    crossing_borrows.push((name.clone(), name.clone()));
                }
            }
        }
        crossing_borrows.sort();
        crossing_borrows.dedup();
        for (borrow, source) in crossing_borrows {
            self.error(format!(
                "error: borrow `{borrow}` of `{source}` crosses `await`"
            ));
        }
    }

    /// Whether a name is provided by another module rather than declared here.
    fn is_external(&self, name: &str) -> bool {
        self.external_names.contains(name)
            || self
                .external_prefixes
                .iter()
                .any(|prefix| name.starts_with(prefix))
    }

    // ── Public API ────────────────────────────────────────────────────────────

    pub fn check_program(&mut self, program: &Program) -> Vec<String> {
        for item in &program.items {
            if let Item::InterfaceDecl { name, fields, .. } = item {
                self.interface_fields.insert(name.clone(), fields.clone());
            }
        }
        self.data_interface_names
            .extend(program.items.iter().filter_map(|item| {
                let Item::InterfaceDecl { name, .. } = item else {
                    return None;
                };
                Some(name.clone())
            }));
        self.consuming_imports.extend(
            program
                .imports
                .iter()
                .filter(|import| import.source == "tyrus:memory")
                .flat_map(|import| import.specifiers.iter())
                .filter(|specifier| matches!(specifier.imported.as_str(), "drop" | "zeroize"))
                .map(|specifier| specifier.local.clone()),
        );
        self.replacing_imports.extend(
            program
                .imports
                .iter()
                .filter(|import| import.source == "tyrus:memory")
                .flat_map(|import| import.specifiers.iter())
                .filter(|specifier| specifier.imported == "replace")
                .map(|specifier| specifier.local.clone()),
        );
        self.external_names.extend(
            program
                .imports
                .iter()
                .flat_map(|import| import.specifiers.iter())
                .map(|specifier| specifier.local.clone()),
        );
        // `import * as m` binds one flat name per export of the source, and
        // only the module loader knows which. Every name under the namespace
        // prefix is external here; a member that does not exist is already
        // rejected by the type checker.
        self.external_prefixes.extend(
            program
                .imports
                .iter()
                .flat_map(|import| import.specifiers.iter())
                .filter(|specifier| specifier.kind == ImportKind::Namespace)
                .map(|specifier| {
                    crate::module_loader::namespace_member_binding(&specifier.local, "")
                }),
        );
        // Module-level bindings are visible to every function in the module,
        // including functions declared before the binding's initializer.
        for item in &program.items {
            if let Item::Stmt(Stmt {
                kind:
                    StmtKind::VarDecl {
                        mutable, name, ty, ..
                    },
                ..
            }) = item
            {
                self.declare(name, *mutable, ty.clone());
            } else if let Item::FnDecl {
                name,
                params,
                ret_type,
                ..
            } = item
            {
                self.declare(
                    name,
                    false,
                    Type::Function {
                        params: params.iter().map(|param| param.ty.clone()).collect(),
                        ret: Box::new(ret_type.clone()),
                    },
                );
            } else if let Item::EnumDecl { name, .. } = item {
                // The enum name is a value namespace (`Status.Success`).
                self.declare(name, false, Type::Named(name.clone()));
                self.enum_namespaces.insert(name.clone());
            }
        }
        for item in &program.items {
            self.check_item(item);
        }
        self.errors.clone()
    }

    fn check_item(&mut self, item: &Item) {
        match item {
            Item::InterfaceDecl { .. } => {}
            Item::BehaviorInterfaceDecl { .. } => {}
            Item::TypeAlias { .. } => {}
            Item::EnumDecl { .. } => {}
            Item::FnDecl {
                name: _,
                is_async,
                params,
                ret_type: _,
                body,
                ..
            } => {
                let previous_async_depth = self.async_depth;
                self.async_depth = if *is_async { 1 } else { 0 };
                self.push_scope();
                for p in params {
                    match &p.pattern {
                        ParamPattern::Name(name) => {
                            self.declare_parameter(name, p.mutable, p.ty.clone());
                        }
                        ParamPattern::Array(names) => {
                            let element_ty = if let Type::Array(element) = &p.ty {
                                element.as_ref().clone()
                            } else {
                                p.ty.clone()
                            };
                            for name in names {
                                self.declare_parameter(name, p.mutable, element_ty.clone());
                            }
                        }
                        ParamPattern::Object(names) => {
                            let fields = if let Type::Object(fields) = &p.ty {
                                fields.clone()
                            } else {
                                vec![]
                            };
                            for name in names {
                                let field_ty = fields
                                    .iter()
                                    .find(|f| f.name == *name)
                                    .map(field_borrow_type)
                                    .unwrap_or_else(|| p.ty.clone());
                                self.declare_parameter(name, p.mutable, field_ty);
                            }
                        }
                    }
                }
                self.check_stmt_sequence(body);
                self.pop_scope();
                self.async_depth = previous_async_depth;
            }
            Item::Stmt(stmt) => self.check_stmt(stmt),
        }
    }

    fn check_stmt(&mut self, stmt: &Stmt) {
        self.check_stmt_inner(stmt);
        self.refresh_persistent_borrows();
    }

    /// Check a block's statements in order, ending each borrow at its
    /// borrower's last mention rather than at the closing brace.
    ///
    /// Every block goes through here rather than through a bare loop over
    /// `check_stmt`, because the liveness that shortens a borrow is a property
    /// of the block: it needs the whole statement list up front, which a
    /// statement being checked one at a time does not have.
    fn check_stmt_sequence(&mut self, stmts: &[Stmt]) {
        let last_mentions = last_mentions(stmts);
        for (index, stmt) in stmts.iter().enumerate() {
            self.check_stmt(stmt);
            self.expire_dead_borrows(&last_mentions, index);
        }
    }

    /// Release the borrows held by bindings of the current block that are past
    /// their last mention.
    ///
    /// Only bindings of the block being walked are considered. A binding from
    /// an enclosing block is absent from `last_mentions`, or present with an
    /// index that means nothing at this level, and its liveness is decided by
    /// the walk of its own block, which sees this whole construct as a single
    /// statement, so a borrow used anywhere inside survives all of it.
    fn expire_dead_borrows(&mut self, last_mentions: &HashMap<String, usize>, index: usize) {
        let scope_level = self.current_scope_level();
        let mut expired_any = false;
        if let Some(scope) = self.scopes.last_mut() {
            for (name, var) in scope.iter_mut() {
                if var.dead || var.scope_level != scope_level {
                    continue;
                }
                // Only a binding that holds a borrow has anything to release.
                // Leaving everything else alone keeps this out of the way of
                // moves, of guards whose value must live to the end of the
                // scope, and of the deferred-initialization state machine.
                if var.active_borrow.is_none() && !is_reference_type(&var.ty) {
                    continue;
                }
                if last_mentions.get(name).is_some_and(|last| *last > index) {
                    continue;
                }
                var.dead = true;
                expired_any = true;
            }
        }
        if expired_any {
            self.refresh_persistent_borrows();
        }
    }

    fn check_stmt_inner(&mut self, stmt: &Stmt) {
        match stmt.kind() {
            StmtKind::VarDecl {
                mutable,
                name,
                ty,
                value,
                ..
            } => {
                let Some(value) = value else {
                    // Deferred initialization (`let x: T;`): nothing to move or
                    // borrow yet; the binding starts with no active borrow.
                    self.declare_with_active_borrow(name, *mutable, ty.clone(), None, false);
                    return;
                };
                self.check_expr_read(value);
                self.validate_reference_assignment(self.current_scope_level(), value);
                let active_borrow = self.active_borrow_for_expr(value);
                let inferred_type = if let ExprKind::ArrowFn {
                    params, ret_type, ..
                } = value.kind()
                {
                    let contextual = match ty {
                        Type::Function {
                            params: expected_params,
                            ret: expected_return,
                        } => Some((expected_params.as_slice(), expected_return.as_ref())),
                        _ => None,
                    };
                    let actual = Type::Function {
                        params: params
                            .iter()
                            .enumerate()
                            .map(|(index, param)| {
                                if matches!(param.ty, Type::Infer) {
                                    contextual
                                        .and_then(|(params, _)| params.get(index))
                                        .cloned()
                                        .unwrap_or(Type::Infer)
                                } else {
                                    param.ty.clone()
                                }
                            })
                            .collect(),
                        ret: Box::new(if matches!(ret_type, Type::Infer) {
                            contextual
                                .map(|(_, ret)| ret.clone())
                                .unwrap_or(Type::Infer)
                        } else {
                            ret_type.clone()
                        }),
                    };
                    if !matches!(ty, Type::Infer) && ty != &actual {
                        self.error(format!(
                            "error: arrow function has type `{actual}`, but variable `{name}` is declared as `{ty}`"
                        ));
                    }
                    Some(actual)
                } else if matches!(ty, Type::Infer) {
                    match value {
                        // Aliasing another binding (`const alias = source`) without an
                        // annotation carries the source's own registered type, so the
                        // alias keeps the source's Copy-vs-move semantics and
                        // callability (e.g. `const g = namedFn`) instead of falling
                        // back to `Type::Infer`, which `is_copy()` treats as a move.
                        Expr {
                            kind: ExprKind::Ident(src),
                            ..
                        } => self.lookup(src).map(|var| var.ty.clone()),
                        // `const guard = await mutex.lock();` / `const guard =
                        // mutex.tryLock();`, this pass has no general
                        // expression-typing of its own (unlike
                        // `type_checker.rs`), so without this arm `guard`
                        // would fall back to `Type::Infer`, which the
                        // `MutexGuard<T>`-specific exemptions elsewhere in
                        // this file (interior mutability through `.value`,
                        // held-across-`await` tracking) would then silently
                        // never recognize.
                        // `const counter = Mutex<u32>(0);`, recorded here
                        // for the same reason as the `Await`/`MethodCall`
                        // arms below: without it, `counter` falls back to
                        // `Type::Infer`, and `mutex_guard_return_type` (used
                        // to type `guard.lock()`/`guard.tryLock()` results)
                        // could never recognize `counter` as a `Mutex<T>`.
                        Expr {
                            kind:
                                ExprKind::FnCall {
                                    callee, type_args, ..
                                },
                            ..
                        } if callee == "Mutex" && type_args.len() == 1 => Some(Type::Apply {
                            name: "Mutex".to_string(),
                            args: type_args.clone(),
                        }),
                        // `const config = RwLock<string>("production");` mirrors
                        // the `Mutex` arm above, same rationale.
                        Expr {
                            kind:
                                ExprKind::FnCall {
                                    callee, type_args, ..
                                },
                            ..
                        } if callee == "RwLock" && type_args.len() == 1 => Some(Type::Apply {
                            name: "RwLock".to_string(),
                            args: type_args.clone(),
                        }),
                        // `const limit = Semaphore(2);`, no type argument,
                        // since `Semaphore` protects no value of its own.
                        Expr {
                            kind: ExprKind::FnCall { callee, .. },
                            ..
                        } if callee == "Semaphore" => Some(Type::Named("Semaphore".to_string())),
                        Expr {
                            kind: ExprKind::Await(inner),
                            ..
                        } => self
                            .mutex_guard_return_type(inner)
                            .or_else(|| self.rwlock_guard_return_type(inner))
                            .or_else(|| self.semaphore_permit_return_type(inner)),
                        Expr {
                            kind: ExprKind::MethodCall { .. },
                            ..
                        } => self
                            .mutex_guard_return_type(value)
                            .or_else(|| self.rwlock_guard_return_type(value))
                            .or_else(|| self.semaphore_permit_return_type(value)),
                        // A call that returns a function (`const add5 = makeAdder(5)`)
                        // carries the callee's return type, so the result stays callable
                        // without an explicit annotation.
                        Expr {
                            kind: ExprKind::FnCall { callee, .. },
                            ..
                        } => self
                            .lookup(callee)
                            .and_then(|var| match &var.ty {
                                Type::Function { ret, .. } => Some(ret.as_ref().clone()),
                                _ => None,
                            })
                            .filter(|ty| matches!(ty, Type::Function { .. })),
                        // Literals have an unambiguous Copy type even without an
                        // annotation. These defaults mirror the type checker's own
                        // literal defaults (`value_type_to_type` in type_checker.rs),
                        // so an unannotated `const n = 40;` is tracked as `i32`
                        // instead of `Type::Infer`, which `is_copy()` treats as a
                        // move and wrongly flags later reads as use-after-move.
                        Expr {
                            kind: ExprKind::IntLit(_),
                            ..
                        } => Some(Type::I32),
                        Expr {
                            kind: ExprKind::UIntLit(_),
                            ..
                        } => Some(Type::Usize),
                        Expr {
                            kind: ExprKind::FloatLit(_),
                            ..
                        } => Some(Type::F64),
                        Expr {
                            kind: ExprKind::BoolLit(_),
                            ..
                        } => Some(Type::Bool),
                        _ => None,
                    }
                } else {
                    None
                };
                // If the value is a move (non-Copy Ident), invalidate the source
                if let ExprKind::Ident(src) = value.kind() {
                    self.maybe_move(src, ty);
                }
                self.move_out_of_field(value, ty);
                let declare_ty = inferred_type.as_ref().unwrap_or(ty);
                self.declare_with_active_borrow(
                    name,
                    *mutable,
                    declare_ty.clone(),
                    active_borrow,
                    false,
                );
            }

            StmtKind::Assign { name, op: _, value } => {
                // Check that name is declared and mutable
                match self.lookup(name) {
                    None => self.error(format!("error: cannot assign to undeclared variable `{name}`")),
                    Some(v) if !v.mutable => {
                        self.error(format!("error: cannot assign to immutable variable `{name}` (declared with `const`)"))
                    }
                    Some(v) if v.borrow != BorrowState::None => {
                        self.error(format!("error: cannot assign to `{name}` while it is borrowed"))
                    }
                    _ => {}
                }
                self.check_expr_read(value);
                let target_scope_level = self
                    .lookup(name)
                    .map(|var| var.scope_level)
                    .unwrap_or_else(|| self.current_scope_level());
                self.validate_reference_assignment(target_scope_level, value);
                if let ExprKind::Ident(src) = value.kind() {
                    let target_ty = self
                        .lookup(name)
                        .map(|var| var.ty.clone())
                        .unwrap_or(Type::Infer);
                    self.maybe_move(src, &target_ty);
                }
                let active_borrow = self.active_borrow_for_expr(value);
                if let Some(var) = self.lookup_mut(name) {
                    var.known_non_null = false;
                    var.active_borrow = active_borrow;
                    var.moved_fields.clear();
                }
            }

            StmtKind::IndexAssign { name, index, value } => {
                match self.lookup(name) {
                    None => self.error(format!(
                        "error: cannot assign to undeclared variable `{name}`"
                    )),
                    Some(v) if !v.mutable => self.error(format!(
                        "error: cannot assign through immutable `{name}` (declared with `const`)"
                    )),
                    Some(v) if v.borrow != BorrowState::None => self.error(format!(
                        "error: cannot assign through `{name}` while it is borrowed"
                    )),
                    _ => {}
                }
                self.check_expr_read(index);
                self.check_expr_read(value);
            }

            StmtKind::FieldAssign {
                object,
                value,
                field,
                op: _,
            } => {
                if let Some(name) = crate::ast::place_root_ident(object) {
                    // `guard.value` on a `MutexGuard<T>` is interior
                    // mutability through a handle, not a mutation of the
                    // `guard` binding itself, see the matching exemption
                    // (and its rationale) in `type_checker.rs`'s own
                    // `StmtKind::FieldAssign` check.
                    let is_mutex_guard_value = field == "value"
                        && self.lookup(name).is_some_and(|v| {
                            crate::type_checker::is_mutex_guard_typed(&v.ty)
                                || crate::type_checker::is_rwlock_write_guard_typed(&v.ty)
                        });
                    if !is_mutex_guard_value {
                        match self.lookup(name) {
                            None => self.error(format!(
                                "error: cannot assign to undeclared variable `{name}`"
                            )),
                            Some(v) if !v.mutable => self.error(format!(
                                "error: cannot assign through immutable `{name}` (declared with `const`)"
                            )),
                            Some(v) if v.borrow != BorrowState::None => self.error(format!(
                                "error: cannot assign through `{name}` while it is borrowed"
                            )),
                            _ => {}
                        }
                    }
                }
                self.check_expr_read(value);
                // Writing a field is not a read of the whole value, and it gives
                // back a field a move took out. Writing inside a field that is
                // itself gone is still a use of it.
                let assigned = Expr::synthetic(ExprKind::FieldAccess {
                    object: Box::new(object.clone()),
                    field: field.clone(),
                });
                match field_move_path(&assigned) {
                    Some((root, path)) if self.lookup(&root).is_some() => {
                        let moved_ancestor = self.lookup(&root).and_then(|var| {
                            var.moved_fields
                                .iter()
                                .find(|moved| path.starts_with(&format!("{moved}.")))
                                .cloned()
                        });
                        if let Some(ancestor) = moved_ancestor {
                            self.error(format!("error: use of moved value: `{root}.{ancestor}`"));
                        } else {
                            self.check_binding_state(&root);
                            if let Some(var) = self.lookup_mut(&root) {
                                var.moved_fields.retain(|moved| {
                                    moved != &path && !moved.starts_with(&format!("{path}."))
                                });
                            }
                        }
                    }
                    _ => self.check_expr_read(object),
                }
            }

            StmtKind::Return(expr) => {
                if let Some(e) = expr {
                    self.check_expr_read(e);
                    self.validate_return_references(e);
                    if let ExprKind::Ident(name) = e.kind() {
                        let is_result = self.lookup(name).is_some_and(|variable| {
                            matches!(variable.ty, Type::Result { .. })
                                || matches!(
                                    variable.ty,
                                    Type::Apply { ref name, .. } if name == "Result"
                                )
                        });
                        if is_result {
                            self.maybe_move(name, &Type::Infer);
                        }
                    }
                }
            }

            StmtKind::Break(None) | StmtKind::Continue => {}
            StmtKind::Break(Some(value)) => self.check_expr_read(value),

            StmtKind::While { cond, body } => {
                self.check_expr_read(cond);
                let before = self.outer_move_state();
                self.push_scope();
                self.check_stmt_sequence(body);
                self.pop_scope();
                self.report_moves_repeated_by_loop(&before, body);
            }

            StmtKind::DoWhile { body, cond } => {
                let before = self.outer_move_state();
                self.push_scope();
                self.check_stmt_sequence(body);
                self.pop_scope();
                self.report_moves_repeated_by_loop(&before, body);
                self.check_expr_read(cond);
            }

            StmtKind::For {
                init,
                cond,
                update,
                body,
            } => {
                self.push_scope();
                self.check_stmt(init);
                self.check_expr_read(cond);
                let before = self.outer_move_state();
                self.push_scope();
                self.check_stmt_sequence(body);
                self.pop_scope();
                self.check_stmt(update);
                self.report_moves_repeated_by_loop(&before, body);
                self.pop_scope();
            }
            StmtKind::ForOf {
                mutable,
                name,
                iterable,
                body,
            } => {
                self.check_expr_read(iterable);
                let before = self.outer_move_state();
                self.push_scope();
                self.declare(name, *mutable, Type::Infer);
                self.check_stmt_sequence(body);
                self.pop_scope();
                self.report_moves_repeated_by_loop(&before, body);
            }

            StmtKind::ForIn { name, object, body } => {
                self.check_expr_read(object);
                self.push_scope();
                self.declare(name, false, Type::Str);
                self.check_stmt_sequence(body);
                self.pop_scope();
            }

            StmtKind::ArrayDestructure {
                mutable,
                bindings,
                value,
            } => {
                self.check_expr_read(value);
                for binding in bindings {
                    self.declare(&binding.name, *mutable, binding.ty.clone());
                }
            }
            StmtKind::ObjectDestructure {
                mutable,
                bindings,
                value,
            } => {
                self.check_expr_read(value);
                for binding in bindings {
                    self.declare(&binding.name, *mutable, binding.ty.clone());
                }
            }
            StmtKind::Expr(expr) => {
                self.check_expr_read(expr);
            }
            StmtKind::Switch {
                expr,
                cases,
                default,
                default_index,
            } => {
                self.check_expr_read(expr);
                for case in cases {
                    self.check_expr_read(&case.value);
                }
                let scopes_before_branches = self.scopes.clone();
                let mut branch_scopes = Vec::new();
                let mut bodies = cases
                    .iter()
                    .map(|case| case.body.as_slice())
                    .collect::<Vec<_>>();
                if let Some(default_body) = default {
                    bodies.insert(
                        default_index.expect("switch default must have an index"),
                        default_body,
                    );
                }
                for entry in 0..bodies.len() {
                    self.scopes = scopes_before_branches.clone();
                    let mut reaches_next_statement = true;
                    for body in &bodies[entry..] {
                        self.push_scope();
                        self.check_stmt_sequence(body);
                        self.pop_scope();
                        reaches_next_statement &= Self::block_reaches_next_statement(body);
                        if !switch_clause_falls_through(body) {
                            break;
                        }
                    }
                    branch_scopes.push((self.scopes.clone(), reaches_next_statement));
                }
                if default.is_none() {
                    branch_scopes.push((scopes_before_branches.clone(), true));
                }
                self.scopes =
                    Self::merge_reachable_branch_scopes(&scopes_before_branches, &branch_scopes);
            }
            StmtKind::Match {
                expr,
                arms,
                default,
            } => {
                self.check_expr_read(expr);
                let scopes_before_branches = self.scopes.clone();
                let mut branch_scopes = Vec::new();
                for arm in arms {
                    self.scopes = scopes_before_branches.clone();
                    self.push_scope();
                    self.declare_match_bindings(&arm.pattern);
                    if let Some(guard) = &arm.guard {
                        self.check_expr_read(guard);
                    }
                    self.check_stmt_sequence(&arm.body);
                    self.pop_scope();
                    branch_scopes.push((
                        self.scopes.clone(),
                        Self::block_reaches_next_statement(&arm.body),
                    ));
                }
                if let Some(default_body) = default {
                    self.scopes = scopes_before_branches.clone();
                    self.push_scope();
                    self.check_stmt_sequence(default_body);
                    self.pop_scope();
                    branch_scopes.push((
                        self.scopes.clone(),
                        Self::block_reaches_next_statement(default_body),
                    ));
                } else {
                    branch_scopes.push((scopes_before_branches.clone(), true));
                }
                self.scopes =
                    Self::merge_reachable_branch_scopes(&scopes_before_branches, &branch_scopes);
                if let ExprKind::Ident(name) = expr.kind() {
                    let is_result = self.lookup(name).is_some_and(|variable| {
                        matches!(variable.ty, Type::Result { .. })
                            || matches!(
                                variable.ty,
                                Type::Apply { ref name, .. } if name == "Result"
                            )
                    });
                    if is_result {
                        self.maybe_move(name, &Type::Infer);
                    }
                }
            }
            StmtKind::Throw(expr) => {
                self.check_expr_read(expr);
            }
            StmtKind::TryCatch {
                try_body,
                catch_binding,
                catch_type,
                catch_type_span: _,
                catch_body,
                finally_body,
            } => {
                // `try` and `catch` are alternative paths. Check each from the
                // same incoming ownership state, then merge their outcomes before
                // applying `finally`, which runs after either path.
                let scopes_before_branches = self.scopes.clone();

                self.push_scope();
                self.check_stmt_sequence(try_body);
                self.pop_scope();
                let try_scopes = self.scopes.clone();

                self.scopes = scopes_before_branches.clone();
                self.push_scope();
                self.declare(catch_binding, false, catch_type.clone());
                self.check_stmt_sequence(catch_body);
                self.pop_scope();
                let catch_scopes = self.scopes.clone();

                let try_reaches_next_statement = Self::block_reaches_next_statement(try_body);
                let catch_reaches_next_statement = Self::block_reaches_next_statement(catch_body);
                self.scopes = Self::merge_reachable_branch_scopes(
                    &scopes_before_branches,
                    &[
                        (try_scopes, try_reaches_next_statement),
                        (catch_scopes, catch_reaches_next_statement),
                    ],
                );

                if let Some(finally_stmts) = finally_body {
                    self.push_scope();
                    self.check_stmt_sequence(finally_stmts);
                    self.pop_scope();
                }
            }
            StmtKind::Defer { body, .. } => {
                // The body runs later, when this lexical scope exits. Check its
                // captures against the state at registration, but discard its
                // simulated moves and borrows afterwards: treating them as
                // immediate would reject a binding used between `defer` and the
                // scope exit. Scheduled ownership consumption is modeled by the
                // dedicated `tyrus:memory` integration phase.
                let scopes_before_finalizer = self.scopes.clone();
                let finalizer_scopes_before = self.finalizer_scopes.clone();
                self.push_scope();
                for statement in body {
                    self.check_stmt(statement);
                }
                self.scopes = scopes_before_finalizer;
                self.finalizer_scopes = finalizer_scopes_before;
                self.register_finalizer(body);
                self.refresh_persistent_borrows();
            }
        }
    }

    fn check_expr_read(&mut self, expr: &Expr) {
        match expr.kind() {
            ExprKind::ObjectLit(fields) => {
                for (_, value) in fields {
                    self.check_expr_read(value);
                }
            }
            ExprKind::ObjectUpdate { base, fields } => {
                self.check_expr_read(base);
                for (_, value) in fields {
                    self.check_expr_read(value);
                }
            }
            ExprKind::ArrayLit(values) => {
                for value in values {
                    self.check_expr_read(value);
                }
            }
            ExprKind::ArrayRepeat { value, count } => {
                self.check_expr_read(value);
                self.check_expr_read(count);
            }
            ExprKind::FieldAccess { object, field } => {
                if matches!(
                    object.as_ref(),
                    Expr { kind: ExprKind::Ident(name), .. }
                        if matches!(
                            name.as_str(),
                            // `isize`/`usize` stay here even though they have no
                            // `MIN`/`MAX`: this only says the name is a type, not
                            // a variable. The type checker is what rejects the
                            // access, and it must be the only voice doing it.
                            "i8" | "i16" | "i32" | "i64" | "i128" | "isize" | "u8" | "u16" | "u32" | "u64" | "u128" | "usize" | "f32" | "f64" | "f128" | "decimal"
                        ) && matches!(field.as_str(), "MIN" | "MAX")
                ) {
                    return;
                }
                // `process.env` is a compiler-provided namespace, not a
                // variable in the user's lexical scope (unless shadowed).
                if matches!(
                    object.as_ref(),
                    Expr { kind: ExprKind::Ident(name), .. } if name == "process" && self.lookup(name).is_none()
                ) {
                    return;
                }
                // A read through a field of a binding asks whether that path is
                // still there, not whether the whole binding is.
                let read = Expr::synthetic(ExprKind::FieldAccess {
                    object: object.clone(),
                    field: field.clone(),
                });
                if let Some((root, path)) = field_move_path(&read) {
                    if let Some(var) = self.lookup(&root) {
                        let moved = var
                            .moved_fields
                            .iter()
                            .find(|moved| paths_overlap(moved, &path))
                            .cloned();
                        if let Some(moved) = moved {
                            self.error(format!("error: use of moved value: `{root}.{moved}`"));
                        } else {
                            self.check_binding_state(&root);
                        }
                        return;
                    }
                }
                self.check_expr_read(object);
            }
            ExprKind::OptionalFieldAccess { object, .. } => {
                self.check_expr_read(object);
            }
            ExprKind::IndexAccess { object, index } => {
                self.check_expr_read(object);
                self.check_expr_read(index);
            }
            ExprKind::Ident(name) => match self.lookup(name) {
                None if !self.is_external(name) => {
                    self.error(format!("error: use of undeclared variable `{name}`"))
                }
                Some(v) if v.availability == Availability::Moved => {
                    self.error(format!("error: use of moved value: `{name}`"))
                }
                Some(v) if v.availability == Availability::Dropped => {
                    self.error(format!("error: use of dropped value: `{name}`"))
                }
                Some(v) if !v.moved_fields.is_empty() => self.error(format!(
                    "error: use of moved value: `{name}` (its field `{}` was moved out)",
                    v.moved_fields[0]
                )),
                Some(v) if v.borrow == BorrowState::Mutable => self.error(format!(
                    "error: cannot use `{name}` while it is mutably borrowed"
                )),
                _ => {}
            },

            ExprKind::Borrow {
                mutable,
                name,
                place,
            } => {
                // A borrow of a moved field, or of the whole of a value one of
                // whose fields was moved, reads what is no longer there.
                if let Some(var) = self.lookup(name) {
                    let borrowed = place
                        .as_deref()
                        .and_then(field_move_path)
                        .map(|(_, path)| path);
                    let moved = var
                        .moved_fields
                        .iter()
                        .find(|moved| match &borrowed {
                            Some(path) => paths_overlap(moved, path),
                            None => true,
                        })
                        .cloned();
                    if let Some(moved) = moved {
                        self.error(format!("error: use of moved value: `{name}.{moved}`"));
                        return;
                    }
                }
                // Extract all needed data first to avoid simultaneous borrows of self
                let state = self.lookup(name).map(|v| {
                    (
                        v.availability == Availability::Available,
                        v.mutable,
                        v.borrow.clone(),
                    )
                });

                match state {
                    None if !self.is_external(name) => {
                        self.error(format!("error: cannot borrow undeclared variable `{name}`"))
                    }
                    None => {}
                    Some((owns, var_mutable, borrow)) => {
                        if !owns {
                            self.error(format!("error: cannot borrow moved value `{name}`"));
                            return;
                        }
                        if *mutable {
                            if !var_mutable {
                                self.error(format!(
                                    "error: cannot borrow `{name}` as mutable because it is declared `const`"
                                ));
                            }
                            if borrow != BorrowState::None {
                                self.error(format!(
                                    "error: cannot borrow `{name}` as mutable because it is already borrowed"
                                ));
                            } else if let Some(v) = self.lookup_mut(name) {
                                v.borrow = BorrowState::Mutable;
                            }
                        } else if borrow == BorrowState::Mutable {
                            self.error(format!(
                                "error: cannot borrow `{name}` as immutable because it is already mutably borrowed"
                            ));
                        } else {
                            let count = match &borrow {
                                BorrowState::Immutable(n) => n + 1,
                                _ => 1,
                            };
                            if let Some(v) = self.lookup_mut(name) {
                                v.borrow = BorrowState::Immutable(count);
                            }
                        }
                    }
                }
            }

            ExprKind::Unwrap(inner) => {
                self.check_expr_read(inner);
            }

            ExprKind::BinOp { left, right, .. } => {
                self.check_expr_read(left);
                self.check_expr_read(right);
            }

            // Each term is read exactly once here, matching the single
            // `emit_expr` codegen gives it: a chain of 3+ terms desugars to
            // `t0 op t1 && t1 op t2 && ...`, but `t1` must not be read twice
            // just because it appears in two comparisons.
            ExprKind::ChainedComparison { terms, .. } => {
                for term in terms {
                    self.check_expr_read(term);
                }
            }

            ExprKind::Pipeline { left, right } => {
                if contains_outer_topic(right) {
                    self.check_expr_read(left);
                    self.check_expr_read(right);
                } else {
                    match desugar_pipeline(left, right) {
                        Some(call) => self.check_expr_read(&call),
                        None => {
                            self.check_expr_read(left);
                            self.check_expr_read(right);
                        }
                    }
                }
            }

            ExprKind::Not(inner)
            | ExprKind::Neg(inner)
            | ExprKind::BitNot(inner)
            | ExprKind::Typeof(inner)
            | ExprKind::Spread(inner)
            | ExprKind::Is { expr: inner, .. } => self.check_expr_read(inner),

            ExprKind::PrefixIncr(inner)
            | ExprKind::PrefixDecr(inner)
            | ExprKind::PostfixIncr(inner)
            | ExprKind::PostfixDecr(inner) => {
                if let ExprKind::Ident(name) = inner.as_ref().kind() {
                    match self.lookup(name) {
                        None => self.error(format!("error: use of undeclared variable `{name}`")),
                        Some(v) if !v.mutable => {
                            self.error(format!("error: cannot mutate immutable variable `{name}`"))
                        }
                        Some(v) if v.borrow != BorrowState::None => self.error(format!(
                            "error: cannot mutate `{name}` while it is borrowed"
                        )),
                        _ => {}
                    }
                } else {
                    self.check_expr_read(inner);
                }
            }

            ExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                self.check_expr_read(cond);
                self.check_expr_read(then_expr);
                self.check_expr_read(else_expr);
            }

            ExprKind::TemplateLit(parts) => {
                for part in parts {
                    if let TemplatePart::Expr(expr, _) = part {
                        self.check_expr_read(expr);
                    }
                }
            }

            ExprKind::FnCall { callee, args, .. } => {
                if let Some(var) = self.lookup(callee) {
                    if var.availability == Availability::Moved {
                        self.error(format!("error: use of moved value: `{callee}`"));
                    } else if var.availability == Availability::Dropped {
                        self.error(format!("error: use of dropped value: `{callee}`"));
                    } else if !matches!(var.ty, Type::Function { .. } | Type::Throws { .. }) {
                        self.error(format!("error: `{callee}` is not callable"));
                    }
                }
                for arg in args {
                    self.check_expr_read(arg);
                }
                if matches!(
                    callee.as_str(),
                    crate::memory::ZEROIZE_TARGET | crate::memory::DROP_TARGET
                ) || self.consuming_imports.contains(callee)
                {
                    for arg in args {
                        if let ExprKind::Ident(name) = arg.kind() {
                            if self.is_captured_by_pending_finalizer(name) {
                                self.error(format!(
                                    "error: cannot consume `{name}` because it is captured by a pending finalizer"
                                ));
                                continue;
                            }
                            if let Some(var) = self.lookup_mut(name) {
                                var.availability = Availability::Dropped;
                            }
                        }
                    }
                }
                if self.replacing_imports.contains(callee) {
                    if let Some(Expr {
                        kind: ExprKind::Ident(name),
                        ..
                    }) = args.get(1)
                    {
                        if self.is_captured_by_pending_finalizer(name) {
                            self.error(format!(
                                "error: cannot move `{name}` because it is captured by a pending finalizer"
                            ));
                            return;
                        }
                        if let Some(var) = self.lookup_mut(name) {
                            if matches!(var.ty, Type::Str) {
                                var.availability = Availability::Moved;
                            }
                        }
                    }
                }
            }
            // The callee is an expression, so callability is the type
            // checker's job here; this pass only records the reads.
            ExprKind::CallValue { callee, args, .. } => {
                self.check_expr_read(callee);
                for arg in args {
                    self.check_expr_read(arg);
                }
            }

            ExprKind::NewSet { initial, .. } | ExprKind::NewMap { initial, .. } => {
                if let Some(initial) = initial {
                    self.check_expr_read(initial);
                }
            }

            ExprKind::MethodCall {
                object,
                method,
                args,
                ..
            }
            | ExprKind::OptionalMethodCall {
                object,
                method,
                args,
                ..
            } => {
                // Built-in namespaces are resolved by codegen and are not
                // variables in the user's lexical scope.
                let builtin_namespace = matches!(object.as_ref().kind(), ExprKind::Ident(name) if name == "console")
                    || (matches!(method.as_str(), "isArray" | "of" | "from" | "withCapacity")
                        && matches!(object.as_ref().kind(), ExprKind::Ident(name) if name == "Array")
                        && self.lookup("Array").is_none())
                    || (matches!(
                        method.as_str(),
                        "resolve"
                            | "reject"
                            | "all"
                            | "allSettled"
                            | "any"
                            | "race"
                            | "withResolvers"
                    ) && matches!(object.as_ref().kind(), ExprKind::Ident(name) if name == "Promise")
                        && self.lookup("Promise").is_none())
                    || (matches!(
                        method.as_str(),
                        "exit" | "cwd" | "uptime" | "memoryUsage" | "cpuUsage"
                    ) && matches!(object.as_ref().kind(), ExprKind::Ident(name) if name == "process")
                        && self.lookup("process").is_none())
                    || (method == "fromJson"
                        && matches!(object.as_ref().kind(), ExprKind::Ident(name) if self.data_interface_names.contains(name)));
                if !builtin_namespace {
                    self.check_expr_read(object);
                }
                // `JoinHandle<T>.join()` consuming its receiver (a second
                // `.join()`/`.abort()` afterward is a real use of freed
                // memory, not just a style issue) is enforced in
                // `type_checker.rs` instead of here: this pass never learns
                // `spawn(...)`'s real return type (`self.lookup("spawn")`
                // finds no local declaration for a native import), so
                // `handle` is tracked only as `Type::Infer` here and a
                // `JoinHandle<T>`-shaped check against it never matches.
                // Predicate-based array methods accept an implicit condition
                // (`numbers.count(number > 3)`) that is synthesized as a
                // callback by the type checker and code generator.
                // never desugars into a real `ArrowFn` node in this AST, the
                // type checker only synthesizes one transiently for its own
                // check, so a free identifier here would otherwise report
                // as an ordinary undeclared variable. Declare every name the
                // type checker would treat as free (same detection, same
                // helper) as a synthetic local before reading the argument,
                // so a genuinely undeclared *second* name still errors, but
                // the sole free variable, or all of them, when there is more
                // than one and the type checker's own `E1356` already owns
                // that diagnostic, does not also get flagged here.
                if matches!(
                    method.as_str(),
                    "count"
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
                ) {
                    if let Some(arg) = args.first() {
                        let free: Vec<String> = expr_referenced_identifiers(arg)
                            .into_iter()
                            .filter(|name| self.lookup(name).is_none())
                            .collect();
                        self.push_scope();
                        for name in &free {
                            self.declare(name, false, Type::Infer);
                        }
                        self.check_expr_read(arg);
                        self.pop_scope();
                    }
                    return;
                }
                if self.is_http_router_route_call(object, method) {
                    if let Some(path) = args.first() {
                        self.check_expr_read(path);
                    }
                    if let Some(Expr {
                        kind: ExprKind::ObjectLit(fields),
                        ..
                    }) = args.get(1)
                    {
                        if let Some((_, handler)) =
                            fields.iter().find(|(field, _)| field == "handler")
                        {
                            self.check_expr_read(handler);
                        }
                    } else {
                        for arg in args.iter().skip(1) {
                            self.check_expr_read(arg);
                        }
                    }
                    return;
                }
                // For synchronous array methods the callback argument is non-escaping:
                // the closure borrows its captures by stack pointer and never outlives
                // the call, so non-Copy captures must not be moved in the outer scope.
                let sync_callback = is_sync_array_method(method) && !args.is_empty();
                let prev_flag = self.in_non_escaping_callback;
                if sync_callback {
                    self.in_non_escaping_callback = true;
                }
                if let Some(first) = args.first() {
                    self.check_expr_read(first);
                }
                if sync_callback {
                    self.in_non_escaping_callback = prev_flag;
                }
                for arg in args.iter().skip(1) {
                    self.check_expr_read(arg);
                }
            }

            ExprKind::If {
                cond,
                then_block,
                else_block,
            } => {
                self.check_expr_read(cond);
                let scopes_before_branches = self.scopes.clone();
                let null_narrow = Self::null_narrowing(cond);
                let typeof_narrow = Self::typeof_narrowing(cond);

                self.scopes = scopes_before_branches.clone();
                self.push_scope();
                self.apply_null_narrowing(null_narrow, true);
                self.apply_typeof_narrowing(typeof_narrow.as_ref(), true);
                self.check_stmt_sequence(then_block);
                self.pop_scope();
                let then_scopes = self.scopes.clone();

                let else_scopes = if let Some(else_stmts) = else_block {
                    self.scopes = scopes_before_branches.clone();
                    self.push_scope();
                    self.apply_null_narrowing(null_narrow, false);
                    self.apply_typeof_narrowing(typeof_narrow.as_ref(), false);
                    self.check_stmt_sequence(else_stmts);
                    self.pop_scope();
                    self.scopes.clone()
                } else {
                    scopes_before_branches.clone()
                };

                let then_reaches_next_statement = Self::block_reaches_next_statement(then_block);
                let else_reaches_next_statement = else_block
                    .as_ref()
                    .is_none_or(|stmts| Self::block_reaches_next_statement(stmts));
                self.scopes = Self::merge_reachable_branch_scopes(
                    &scopes_before_branches,
                    &[
                        (then_scopes, then_reaches_next_statement),
                        (else_scopes, else_reaches_next_statement),
                    ],
                );
                self.refresh_persistent_borrows();
            }

            ExprKind::Loop { body } => {
                let before = self.outer_move_state();
                self.push_scope();
                self.check_stmt_sequence(body);
                self.pop_scope();
                self.report_moves_repeated_by_loop(&before, body);
            }

            ExprKind::ArrowFn {
                is_async,
                params,
                body,
                ..
            } => {
                // Determine escape status from the flag set by the call site.
                // Reset immediately so that nested closures default to escaping.
                let is_escaping = !self.in_non_escaping_callback;
                self.in_non_escaping_callback = false;
                let previous_async_depth = self.async_depth;
                self.async_depth = if *is_async { 1 } else { 0 };

                // Collect captures that resolve to variables in the outer scope.
                let capture_names = closure_capture_names(params, body);
                let captures: Vec<(String, Type)> = capture_names
                    .iter()
                    .filter_map(|name| self.lookup(name).map(|v| (name.clone(), v.ty.clone())))
                    .collect();

                // Validate capture states before entering the closure scope.
                if is_escaping {
                    for (name, ty) in &captures {
                        if let Some(v) = self.lookup(name) {
                            if v.availability != Availability::Available
                                || !v.moved_fields.is_empty()
                            {
                                self.error(format!(
                                    "error: use of moved value: `{name}` (captured by closure)"
                                ));
                            } else if v.borrow == BorrowState::Mutable && !ty.is_copy() {
                                self.error(format!(
                                    "error: cannot move `{name}` into closure while it is mutably borrowed"
                                ));
                            }
                        }
                    }
                }

                self.push_scope();

                // For escaping closures, re-declare non-Copy captures as owned locals in the
                // closure scope so the body can use them freely after the move.
                if is_escaping {
                    for (name, ty) in &captures {
                        if !ty.is_copy() {
                            self.declare(name, false, ty.clone());
                        }
                    }
                }

                for p in params {
                    match &p.pattern {
                        ParamPattern::Name(name) => {
                            self.declare_parameter(name, p.mutable, p.ty.clone());
                        }
                        ParamPattern::Array(names) => {
                            let element_ty = if let Type::Array(element) = &p.ty {
                                element.as_ref().clone()
                            } else {
                                p.ty.clone()
                            };
                            for name in names {
                                self.declare_parameter(name, p.mutable, element_ty.clone());
                            }
                        }
                        ParamPattern::Object(names) => {
                            let fields = if let Type::Object(fields) = &p.ty {
                                fields.clone()
                            } else {
                                vec![]
                            };
                            for name in names {
                                let field_ty = fields
                                    .iter()
                                    .find(|f| f.name == *name)
                                    .map(field_borrow_type)
                                    .unwrap_or_else(|| p.ty.clone());
                                self.declare_parameter(name, p.mutable, field_ty);
                            }
                        }
                    }
                }
                self.check_stmt_sequence(body);
                self.pop_scope();
                self.async_depth = previous_async_depth;

                // After the body is checked, invalidate non-Copy captures in the outer
                // scope, they were moved into the closure's heap-allocated environment.
                if is_escaping {
                    for (name, ty) in &captures {
                        if !ty.is_copy() {
                            if self.is_captured_by_pending_finalizer(name) {
                                self.error(format!(
                                    "error: cannot move `{name}` because it is captured by a pending finalizer"
                                ));
                                continue;
                            }
                            if let Some(v) = self.lookup_mut(name) {
                                v.availability = Availability::Moved;
                            }
                        }
                    }
                }
            }
            ExprKind::TypeAssert { value, .. } => {
                self.check_expr_read(value);
            }
            ExprKind::ConstAssert(inner) | ExprKind::Comptime(inner) => {
                self.check_expr_read(inner);
            }
            ExprKind::Await(inner) => {
                self.check_expr_read(inner);
                self.validate_no_borrow_across_await();
            }
            ExprKind::Try(inner) => {
                self.check_expr_read(inner);
                if let ExprKind::Ident(name) = inner.kind() {
                    self.maybe_move(name, &Type::Infer);
                }
            }

            ExprKind::In { key, object } => {
                self.check_expr_read(key);
                self.check_expr_read(object);
            }

            ExprKind::Range { start, end, .. } => {
                self.check_expr_read(start);
                self.check_expr_read(end);
            }

            // Literals and null are always fine
            ExprKind::StrLit(_)
            | ExprKind::RegexLit { .. }
            | ExprKind::IntLit(_)
            | ExprKind::UIntLit(_)
            | ExprKind::FloatLit(_)
            | ExprKind::DecimalLit(_)
            | ExprKind::BoolLit(_)
            | ExprKind::Null
            | ExprKind::None
            | ExprKind::Topic => {}
        }
    }

    /// Refuses to take ownership of a non-Copy value out of a field.
    ///
    /// Moving a whole binding is tracked: the source is marked moved and using
    /// it again is an error. A field had no such tracking, so
    /// `let alias: i32[] = basket.items;` produced a second owner of the same
    /// buffer with nothing recording it. Mutating through either one then
    /// reallocated a buffer the other still pointed at, and scope exit freed it
    /// twice. That is a use-after-free reachable from ordinary code with no
    /// `unsafe` anywhere, and it did not crash: it left the allocator spinning
    /// on a corrupted free list, which is a hang with no stack and no exit code.
    ///
    /// Refused rather than tracked because tracking it properly means partial
    /// moves: `basket` would have to stay usable for its other fields while
    /// `items` alone became unavailable. Until that exists, a borrow is the
    /// operation the program actually wants, and it is what the help suggests.
    fn move_out_of_field(&mut self, value: &Expr, declared: &Type) {
        let ExprKind::FieldAccess { object, field } = value.kind() else {
            return;
        };
        // Without an annotation the binding takes the field's own type, which
        // the interfaces this module sees can answer. Skipping every inferred
        // declaration left `const alias = basket.items` untracked: two owners
        // of one buffer.
        let field_type = field_move_path(value).and_then(|(root, path)| {
            self.lookup(&root)
                .map(|var| var.ty.clone())
                .and_then(|ty| self.field_type_on_path(&ty, &path))
        });
        let moved_type = match (declared, &field_type) {
            (Type::Infer, Some(field_type)) => field_type.clone(),
            (Type::Infer, None) => return,
            (declared, _) => declared.clone(),
        };
        // A `Copy` field is read, not moved: nothing is shared afterwards.
        if moved_type.is_copy() {
            return;
        }
        // Child-process descriptors are computed capability getters. Each read
        // retains the stream handle in the runtime, so it does not move a field
        // out of the process handle and the returned stream may outlive this
        // expression independently.
        if matches!(field.as_str(), "stdin" | "stdout" | "stderr")
            && matches!(
                object.kind(),
                ExprKind::Ident(name)
                    if matches!(self.lookup(name).map(|binding| &binding.ty), Some(Type::Named(ty)) if ty == "ChildProcess")
            )
        {
            return;
        }
        // `process.env.NAME` is not a field of a value either: every read asks
        // the runtime for the variable and hands back a value of its own, so
        // there is no owner left holding a moved-from field. Refusing it broke
        // the first line of every project `tyrus new` generates.
        if let ExprKind::FieldAccess {
            object: env_object,
            field: env_field,
        } = object.kind()
        {
            if env_field == "env"
                && matches!(env_object.kind(), ExprKind::Ident(name) if name == "process")
            {
                return;
            }
        }
        // `Status.Created` is an enum member, not a field of a value: the name
        // on the left is a namespace, declared as a binding only so the member
        // resolves. There is nothing to take ownership of, and no binding that
        // could be left holding a moved-from value.
        if let ExprKind::Ident(name) = object.kind() {
            if self.lookup(name).is_none() || self.enum_namespaces.contains(name) {
                return;
            }
        }
        // A borrow of the field is the supported way to reach it, and it is
        // already spelled with `&`, so it must not be caught here.
        if matches!(object.kind(), ExprKind::Borrow { .. }) {
            return;
        }
        // A path of fields down to a binding of this function is a partial
        // move: the binding keeps its other fields and loses this one.
        if let Some((root, path)) = field_move_path(value) {
            if self.lookup(&root).is_some() {
                // A binding written with another type than the field's would
                // need the value converted in place, which a move cannot do.
                if let Some(field_type) = field_type.as_ref().filter(|field_type| {
                    !matches!(declared, Type::Infer) && *field_type != declared
                }) {
                    let owner = crate::ast::place_path(object).unwrap_or_else(|| root.to_string());
                    self.error(format!(
                        "error: cannot move out of `{owner}`: field `{field}` holds `{field_type}` and the binding is declared `{declared}`, so the value would have to change shape where it stands; use `{owner}.{field}` directly to work on it in place, `&{owner}.{field}` to borrow it, or `{owner}.{field}.copy()` for an independent value"
                    ));
                    return;
                }
                self.record_field_move(&root, &path, object, field);
                return;
            }
        }
        // The whole path, not just its root: for `request.query.tag` the owner
        // is `request.query`, and naming only `request` made the suggestion
        // `request.tag`, a field that does not exist. A diagnostic that quotes
        // back an expression the reader cannot paste is worse than one that
        // quotes nothing.
        let owner = crate::ast::place_path(object)
            .or_else(|| crate::ast::place_root_ident(object).map(str::to_string))
            .unwrap_or_else(|| "the object".to_string());
        // `owner` leads the message because the published range is found by
        // looking up the first name it quotes, and the owner is the name that
        // appears at the offending access.
        //
        // `copy()` rather than a spread, because the rule covers every non-Copy
        // field and a spread is array syntax: suggesting it for a `string` field
        // sent the reader to a syntax error. A borrow of the field would be the
        // natural third suggestion, but `&{owner}.{field}` does not parse either:
        // `&` takes a name, not a place expression.
        self.error(format!(
            "error: cannot move out of `{owner}`: taking ownership of field `{field}` would leave `{owner}` holding a value it no longer owns; use `{owner}.{field}` directly to work on it in place, `&{owner}.{field}` to borrow it, or `{owner}.{field}.copy()` for an independent value"
        ));
    }

    /// Takes `path` out of the binding `root`, or reports why it cannot go.
    fn record_field_move(&mut self, root: &str, path: &str, object: &Expr, field: &str) {
        let owner = crate::ast::place_path(object).unwrap_or_else(|| root.to_string());
        let Some(var) = self.lookup(root) else {
            return;
        };
        if is_reference_type(&var.ty) {
            self.error(format!(
                "error: cannot move out of `{owner}`: taking ownership of field `{field}` through a reference would take it from the value the reference borrows; use `{owner}.{field}` directly to work on it in place, or `{owner}.{field}.copy()` for an independent value"
            ));
            return;
        }
        if var.availability == Availability::Moved {
            self.error(format!("error: use of moved value: `{root}`"));
            return;
        }
        if var.availability == Availability::Dropped {
            self.error(format!("error: use of dropped value: `{root}`"));
            return;
        }
        if var.borrow != BorrowState::None {
            self.error(format!(
                "error: cannot move out of `{root}` while it is borrowed"
            ));
            return;
        }
        let already_moved = var
            .moved_fields
            .iter()
            .find(|moved| paths_overlap(moved, path))
            .cloned();
        if let Some(moved) = already_moved {
            self.error(format!("error: use of moved value: `{root}.{moved}`"));
            return;
        }
        if self.is_captured_by_pending_finalizer(root) {
            self.error(format!(
                "error: cannot move `{root}` because it is captured by a pending finalizer"
            ));
            return;
        }
        let declared = var.ty.clone();
        if let Some(decorated) = self.validated_owner_on_path(&declared, path) {
            self.error(format!(
                "error: cannot move out of `{owner}`: taking ownership of field `{field}` would leave `{decorated}`, whose fields carry validation rules, holding a value those rules no longer describe; use `{owner}.{field}` directly to work on it in place, `&{owner}.{field}` to borrow it, or `{owner}.{field}.copy()` for an independent value"
            ));
            return;
        }
        if let Some(var) = self.lookup_mut(root) {
            var.moved_fields.push(path.to_string());
        }
    }

    /// The first type along `path` from `ty` whose fields carry validation
    /// rules: those rules describe the value as a whole, which a partial move
    /// would break.
    fn validated_owner_on_path(&self, ty: &Type, path: &str) -> Option<String> {
        let segments = path.split('.').collect::<Vec<_>>();
        let mut current = ty.clone();
        for (index, segment) in segments.iter().enumerate() {
            let (name, fields) = self.fields_of(&current)?;
            if fields.iter().any(|field| !field.decorators.is_empty()) {
                return Some(name.unwrap_or_else(|| current.to_string()));
            }
            if index + 1 == segments.len() {
                break;
            }
            current = fields
                .iter()
                .find(|field| field.name == *segment)?
                .ty
                .clone();
        }
        None
    }

    /// The declared type of the field at `path` inside a value of type `ty`.
    fn field_type_on_path(&self, ty: &Type, path: &str) -> Option<Type> {
        let mut current = ty.clone();
        for segment in path.split('.') {
            let (_, fields) = self.fields_of(&current)?;
            let field = fields.iter().find(|field| field.name == segment)?;
            current = if field.optional && !matches!(field.ty, Type::Optional(_)) {
                Type::Optional(Box::new(field.ty.clone()))
            } else {
                field.ty.clone()
            };
        }
        Some(current)
    }

    fn fields_of(&self, ty: &Type) -> Option<(Option<String>, Vec<Field>)> {
        match ty {
            Type::Named(name) => self
                .interface_fields
                .get(name)
                .map(|fields| (Some(name.clone()), fields.clone())),
            Type::Object(fields) => Some((None, fields.clone())),
            Type::Readonly(inner) | Type::Optional(inner) => self.fields_of(inner),
            _ => None,
        }
    }

    /// Invalidates ownership of `src` if the type is non-Copy.
    fn maybe_move(&mut self, src: &str, _target_ty: &Type) {
        if self.is_captured_by_pending_finalizer(src) {
            self.error(format!(
                "error: cannot move `{src}` because it is captured by a pending finalizer"
            ));
            return;
        }
        if let Some(v) = self.lookup(src) {
            if v.borrow != BorrowState::None {
                self.error(format!("error: cannot move `{src}` while it is borrowed"));
                return;
            }
            if !v.ty.is_copy() {
                if let Some(v) = self.lookup_mut(src) {
                    v.availability = Availability::Moved;
                }
            }
        }
    }

    /// The `MutexGuard<T>` (or `MutexGuard<T>?` for `tryLock`) a `mutex.lock()`
    /// / `mutex.tryLock()` call produces, resolved from `mutex`'s own
    /// registered type, this pass has no general method-call return-type
    /// inference, so `Mutex<T>`'s two methods are recognized by shape here
    /// directly instead.
    fn mutex_guard_return_type(&self, expr: &Expr) -> Option<Type> {
        let ExprKind::MethodCall { object, method, .. } = expr.kind() else {
            return None;
        };
        if !matches!(method.as_str(), "lock" | "tryLock") {
            return None;
        }
        let ExprKind::Ident(name) = object.as_ref().kind() else {
            return None;
        };
        let Type::Apply {
            name: type_name,
            args,
        } = &self.lookup(name)?.ty
        else {
            return None;
        };
        if type_name != "Mutex" || args.len() != 1 {
            return None;
        }
        let guard = Type::Apply {
            name: "MutexGuard".to_string(),
            args: vec![args[0].clone()],
        };
        Some(if method == "tryLock" {
            Type::Optional(Box::new(guard))
        } else {
            guard
        })
    }

    /// The `RwReadGuard<T>`/`RwWriteGuard<T>` (or their `?` shape for
    /// `tryRead`/`tryWrite`) an `rwlock.read()`/`.write()`/`.tryRead()`/
    /// `.tryWrite()` call produces. Mirrors `mutex_guard_return_type` exactly.
    fn rwlock_guard_return_type(&self, expr: &Expr) -> Option<Type> {
        let ExprKind::MethodCall { object, method, .. } = expr.kind() else {
            return None;
        };
        if !matches!(method.as_str(), "read" | "write" | "tryRead" | "tryWrite") {
            return None;
        }
        let ExprKind::Ident(name) = object.as_ref().kind() else {
            return None;
        };
        let Type::Apply {
            name: type_name,
            args,
        } = &self.lookup(name)?.ty
        else {
            return None;
        };
        if type_name != "RwLock" || args.len() != 1 {
            return None;
        }
        let guard_name = if matches!(method.as_str(), "read" | "tryRead") {
            "RwReadGuard"
        } else {
            "RwWriteGuard"
        };
        let guard = Type::Apply {
            name: guard_name.to_string(),
            args: vec![args[0].clone()],
        };
        Some(if matches!(method.as_str(), "tryRead" | "tryWrite") {
            Type::Optional(Box::new(guard))
        } else {
            guard
        })
    }

    /// The `SemaphorePermit` (or `SemaphorePermit?` for `tryAcquire`) a
    /// `semaphore.acquire()`/`.tryAcquire()` call produces. Mirrors
    /// `mutex_guard_return_type`, except `Semaphore` is `Type::Named` (no
    /// type parameter), not `Type::Apply`.
    fn semaphore_permit_return_type(&self, expr: &Expr) -> Option<Type> {
        let ExprKind::MethodCall { object, method, .. } = expr.kind() else {
            return None;
        };
        if !matches!(method.as_str(), "acquire" | "tryAcquire") {
            return None;
        }
        let ExprKind::Ident(name) = object.as_ref().kind() else {
            return None;
        };
        let Type::Named(type_name) = &self.lookup(name)?.ty else {
            return None;
        };
        if type_name != "Semaphore" {
            return None;
        }
        let permit = Type::Named("SemaphorePermit".to_string());
        Some(if method == "tryAcquire" {
            Type::Optional(Box::new(permit))
        } else {
            permit
        })
    }

    fn is_http_router_route_call(&self, object: &Expr, method: &str) -> bool {
        if !matches!(
            method,
            "get"
                | "post"
                | "put"
                | "patch"
                | "delete"
                | "head"
                | "options"
                | "connect"
                | "query"
                | "trace"
        ) {
            return false;
        }
        let Expr {
            kind: ExprKind::Ident(name),
            ..
        } = object
        else {
            return false;
        };
        matches!(
            self.lookup(name).map(|var| transparent_borrow_type(&var.ty)),
            Some(Type::Named(name)) if name == "HttpRouter"
        )
    }
}

fn field_borrow_type(field: &crate::ast::Field) -> Type {
    if field.optional && !matches!(field.ty, Type::Optional(_)) {
        Type::Optional(Box::new(field.ty.clone()))
    } else {
        field.ty.clone()
    }
}

fn is_reference_type(ty: &Type) -> bool {
    matches!(transparent_borrow_type(ty), Type::Ref(_) | Type::MutRef(_))
}

fn transparent_borrow_type(ty: &Type) -> &Type {
    match ty {
        Type::Readonly(inner) => transparent_borrow_type(inner),
        other => other,
    }
}

/// Returns true for array methods whose callbacks are consumed synchronously and
/// never outlive the call, the closure environment can be stack-allocated and
/// captures are borrowed rather than moved.
fn is_sync_array_method(method: &str) -> bool {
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

/// Whether control can continue from one switch clause into the next.
///
/// Nested loops and switches own their terminators, so only statements that
/// unconditionally leave the current clause are considered here.
fn switch_clause_falls_through(body: &[Stmt]) -> bool {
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

/// Collects the names of variables that a closure body captures from its
/// enclosing scope: all identifiers referenced in `body` minus the closure's
/// own parameters and locally declared variables.
///
/// Mirrors the equivalent analysis in `tyrus-codegen::helpers::closure_captures`
/// but lives in `tyrus-core` so the borrow checker can use it without depending
/// on the codegen crate.
pub(crate) fn closure_capture_names(params: &[Param], body: &[Stmt]) -> HashSet<String> {
    fn expr_refs(expr: &Expr, names: &mut HashSet<String>) {
        match expr.kind() {
            ExprKind::Ident(name) | ExprKind::Borrow { name, .. } => {
                names.insert(name.clone());
            }
            ExprKind::CallValue { callee, args, .. } => {
                expr_refs(callee, names);
                for arg in args {
                    expr_refs(arg, names);
                }
            }
            ExprKind::FnCall { callee, args, .. } => {
                names.insert(callee.clone());
                for arg in args {
                    expr_refs(arg, names);
                }
            }
            ExprKind::ObjectLit(fields) => {
                for (_, value) in fields {
                    expr_refs(value, names);
                }
            }
            ExprKind::ObjectUpdate { base, fields } => {
                expr_refs(base, names);
                for (_, value) in fields {
                    expr_refs(value, names);
                }
            }
            ExprKind::ArrayLit(values) => {
                for value in values {
                    expr_refs(value, names);
                }
            }
            ExprKind::ArrayRepeat { value, count } => {
                expr_refs(value, names);
                expr_refs(count, names);
            }
            ExprKind::FieldAccess { object, .. } | ExprKind::OptionalFieldAccess { object, .. } => {
                expr_refs(object, names)
            }
            ExprKind::IndexAccess { object, index } => {
                expr_refs(object, names);
                expr_refs(index, names);
            }
            ExprKind::BinOp { left, right, .. } => {
                expr_refs(left, names);
                expr_refs(right, names);
            }
            ExprKind::ChainedComparison { terms, .. } => {
                for term in terms {
                    expr_refs(term, names);
                }
            }
            ExprKind::Pipeline { left, right } => {
                expr_refs(left, names);
                expr_refs(right, names);
            }
            ExprKind::Not(v)
            | ExprKind::Neg(v)
            | ExprKind::BitNot(v)
            | ExprKind::Typeof(v)
            | ExprKind::Await(v)
            | ExprKind::Try(v)
            | ExprKind::Unwrap(v)
            | ExprKind::Spread(v) => expr_refs(v, names),
            ExprKind::TypeAssert { value, .. }
            | ExprKind::Is { expr: value, .. }
            | ExprKind::ConstAssert(value)
            | ExprKind::Comptime(value) => expr_refs(value, names),
            ExprKind::PrefixIncr(v)
            | ExprKind::PrefixDecr(v)
            | ExprKind::PostfixIncr(v)
            | ExprKind::PostfixDecr(v) => expr_refs(v, names),
            ExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                expr_refs(cond, names);
                expr_refs(then_expr, names);
                expr_refs(else_expr, names);
            }
            ExprKind::TemplateLit(parts) => {
                for part in parts {
                    if let TemplatePart::Expr(e, _) = part {
                        expr_refs(e, names);
                    }
                }
            }
            ExprKind::MethodCall { object, args, .. }
            | ExprKind::OptionalMethodCall { object, args, .. } => {
                expr_refs(object, names);
                for arg in args {
                    expr_refs(arg, names);
                }
            }
            ExprKind::NewSet { initial, .. } | ExprKind::NewMap { initial, .. } => {
                if let Some(initial) = initial {
                    expr_refs(initial, names);
                }
            }
            // Nested closures form their own capture boundary, they are opaque here.
            ExprKind::ArrowFn { .. } => {}
            ExprKind::If {
                cond,
                then_block,
                else_block,
            } => {
                expr_refs(cond, names);
                stmt_refs(then_block, names);
                if let Some(block) = else_block {
                    stmt_refs(block, names);
                }
            }
            ExprKind::Loop { body } => stmt_refs(body, names),
            ExprKind::In { key, object } => {
                expr_refs(key, names);
                expr_refs(object, names);
            }
            ExprKind::Range { start, end, .. } => {
                expr_refs(start, names);
                expr_refs(end, names);
            }
            ExprKind::StrLit(_)
            | ExprKind::RegexLit { .. }
            | ExprKind::IntLit(_)
            | ExprKind::UIntLit(_)
            | ExprKind::FloatLit(_)
            | ExprKind::DecimalLit(_)
            | ExprKind::BoolLit(_)
            | ExprKind::Null
            | ExprKind::None
            | ExprKind::Topic => {}
        }
    }

    fn stmt_refs(body: &[Stmt], names: &mut HashSet<String>) {
        for stmt in body {
            match stmt.kind() {
                StmtKind::VarDecl { value, .. } => {
                    if let Some(value) = value {
                        expr_refs(value, names);
                    }
                }
                StmtKind::Assign { value, .. }
                | StmtKind::Return(Some(value))
                | StmtKind::Expr(value) => expr_refs(value, names),
                StmtKind::IndexAssign { name, index, value } => {
                    names.insert(name.clone());
                    expr_refs(index, names);
                    expr_refs(value, names);
                }
                StmtKind::FieldAssign { object, value, .. } => {
                    expr_refs(object, names);
                    expr_refs(value, names);
                }
                StmtKind::While { cond, body } => {
                    expr_refs(cond, names);
                    stmt_refs(body, names);
                }
                StmtKind::DoWhile { body, cond } => {
                    stmt_refs(body, names);
                    expr_refs(cond, names);
                }
                StmtKind::For {
                    init,
                    cond,
                    update,
                    body,
                } => {
                    stmt_refs(std::slice::from_ref(init), names);
                    expr_refs(cond, names);
                    stmt_refs(std::slice::from_ref(update), names);
                    stmt_refs(body, names);
                }
                StmtKind::ForOf { iterable, body, .. } => {
                    expr_refs(iterable, names);
                    stmt_refs(body, names);
                }
                StmtKind::ForIn { object, body, .. } => {
                    expr_refs(object, names);
                    stmt_refs(body, names);
                }
                StmtKind::Return(None) | StmtKind::Continue => {}
                StmtKind::Break(value) => {
                    if let Some(value) = value {
                        expr_refs(value, names);
                    }
                }
                StmtKind::ArrayDestructure {
                    bindings, value, ..
                }
                | StmtKind::ObjectDestructure {
                    bindings, value, ..
                } => {
                    for b in bindings {
                        names.insert(b.name.clone());
                    }
                    expr_refs(value, names);
                }
                StmtKind::Switch {
                    expr,
                    cases,
                    default,
                    ..
                } => {
                    expr_refs(expr, names);
                    for case in cases {
                        expr_refs(&case.value, names);
                        stmt_refs(&case.body, names);
                    }
                    if let Some(body) = default {
                        stmt_refs(body, names);
                    }
                }
                StmtKind::Match {
                    expr,
                    arms,
                    default,
                } => {
                    expr_refs(expr, names);
                    for arm in arms {
                        stmt_refs(&arm.body, names);
                        if let Some(guard) = &arm.guard {
                            expr_refs(guard, names);
                        }
                    }
                    if let Some(body) = default {
                        stmt_refs(body, names);
                    }
                }
                StmtKind::Throw(expr) => {
                    expr_refs(expr, names);
                }
                StmtKind::TryCatch {
                    try_body,
                    catch_body,
                    finally_body,
                    ..
                } => {
                    stmt_refs(try_body, names);
                    stmt_refs(catch_body, names);
                    if let Some(body) = finally_body {
                        stmt_refs(body, names);
                    }
                }
                StmtKind::Defer { body, .. } => stmt_refs(body, names),
            }
        }
    }

    let mut refs = HashSet::new();
    stmt_refs(body, &mut refs);
    for p in params {
        for name in p.pattern.binding_names() {
            refs.remove(name);
        }
    }
    for stmt in body {
        match stmt.kind() {
            StmtKind::VarDecl { name, .. } => {
                refs.remove(name);
            }
            StmtKind::ArrayDestructure { bindings, .. }
            | StmtKind::ObjectDestructure { bindings, .. } => {
                for b in bindings {
                    refs.remove(&b.name);
                }
            }
            _ => {}
        }
    }
    refs
}

// ── Non-lexical lifetimes ─────────────────────────────────────────────────────
//
// A borrow used to last until the closing brace of the block that held the
// borrowing binding, because that is when `pop_scope` dropped the binding. That
// rejects the shape below, which is well-formed: nothing reads `borrowed` after
// the assignment, so nothing can observe the stale reference.
//
//     let name: string = "Ada";
//     const borrowed: &string = &name;
//     console.log(borrowed);
//     name = "Grace";            // no live borrow here
//
// The lifetime a borrow actually needs ends at the last point its borrower is
// mentioned. `last_mentions` computes that point per block, as a statement
// index, and `expire_dead_borrows` releases the borrow once the index is past.
//
// The direction of the risk decides the shape of the walker below. Missing a
// mention would end a borrow that is still live and *accept* unsound code, so
// `mention_expr` and `mention_stmt` match every variant with no catch-all: a
// node added to the AST fails the build rather than quietly widening what the
// checker lets through. Counting something that is not a use is harmless in
// comparison, it only keeps a borrow alive longer than it had to be.

/// The statement index of the last mention of each name in a block.
///
/// A mention is any appearance of the name, not only a read: a write, a call, a
/// rebinding and a capture inside a closure all count, because each one is a
/// point where the borrow must still be intact.
///
/// Textual mentions alone are not enough, because a binding can carry a borrow
/// past its own last mention. A closure is the case that matters:
///
/// ```text
/// const held: &string = &title;
/// const show = (): void => { console.log(held); };  // last mention of `held`
/// title = "Grace";                                  // but `show` still holds it
/// show();
/// ```
///
/// So a statement that binds a value also creates a dependency: whatever it
/// mentions stays live for at least as long as what it defines. Those edges are
/// propagated to a fixed point below, which is why `held` above survives to the
/// call at the end and the assignment is still rejected. The propagation only
/// ever extends a lifetime, so an edge that is not a real capture costs a later
/// release, never a missed one.
fn last_mentions(stmts: &[Stmt]) -> HashMap<String, usize> {
    let mut last = HashMap::new();
    let mut carriers: Vec<(Vec<String>, Vec<String>)> = Vec::new();
    for (index, stmt) in stmts.iter().enumerate() {
        let mut mentioned = Vec::new();
        mention_stmt(stmt, &mut |name| {
            last.insert(name.to_string(), index);
            mentioned.push(name.to_string());
        });
        let mut defined = Vec::new();
        defined_names(stmt, &mut |name| defined.push(name.to_string()));
        if !defined.is_empty() {
            carriers.push((defined, mentioned));
        }
    }

    // A `defer` body runs on the way out of the block, not where it is written,
    // so every name it uses is live until the closing brace. Recording those
    // mentions at the defer's own index would release a borrow the finalizer
    // still reads, `defer { console.log(borrowed); }` followed by an
    // assignment to the borrowed value would be accepted, and the finalizer
    // would then read through a reference to something that had been replaced.
    if let Some(last_index) = stmts.len().checked_sub(1) {
        for stmt in stmts {
            if !matches!(stmt.kind(), StmtKind::Defer { .. }) {
                continue;
            }
            mention_stmt(stmt, &mut |name| {
                last.insert(name.to_string(), last_index);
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

/// The names a statement binds a value into, for the dependency edges above.
///
/// Only the forms that store an expression's value are listed. A loop variable
/// is deliberately absent: it is bound inside the loop's own block, where every
/// mention already shares one index at this level, so an edge from it could
/// only extend a lifetime with no case that needs it.
fn defined_names(stmt: &Stmt, visit: &mut dyn FnMut(&str)) {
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
        // A `defer` binds nothing. Its body only *reads*, and the reading is
        // already counted as a mention at this statement's index, which is what
        // keeps a borrow it uses alive until the scope closes.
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

/// The binding and the dotted field path of `expr`, when it is a chain of
/// field accesses that starts at a name (`order.items`, `outer.inner.tag`).
fn field_move_path(expr: &Expr) -> Option<(String, String)> {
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

/// Whether two field paths of one binding share storage: the same field, or
/// one inside the other.
fn paths_overlap(left: &str, right: &str) -> bool {
    left == right
        || left.starts_with(&format!("{right}."))
        || right.starts_with(&format!("{left}."))
}
