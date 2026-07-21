//! Capture analysis and generic type transformation helpers.

use super::*;
use tyrus_core::ast::ExprKind;
use tyrus_core::ast::StmtKind;
use tyrus_core::span::Span;

pub(super) fn closure_captures(params: &[Param], body: &[Stmt]) -> HashSet<String> {
    fn expression(expr: &Expr, names: &mut HashSet<String>) {
        match expr.kind() {
            ExprKind::Ident(name) | ExprKind::Borrow { name, .. } => {
                names.insert(name.clone());
            }
            ExprKind::FnCall { callee, args, .. } => {
                names.insert(callee.clone());
                for arg in args {
                    expression(arg, names);
                }
            }
            ExprKind::CallValue { callee, args, .. } => {
                expression(callee, names);
                for arg in args {
                    expression(arg, names);
                }
            }
            ExprKind::ObjectLit(fields) => {
                for (_, value) in fields {
                    expression(value, names);
                }
            }
            ExprKind::ObjectUpdate { base, fields } => {
                expression(base, names);
                for (_, value) in fields {
                    expression(value, names);
                }
            }
            ExprKind::ArrayLit(values) => {
                for value in values {
                    expression(value, names);
                }
            }
            ExprKind::FieldAccess { object, .. } | ExprKind::OptionalFieldAccess { object, .. } => {
                expression(object, names)
            }
            ExprKind::IndexAccess { object, index } => {
                expression(object, names);
                expression(index, names);
            }
            ExprKind::BinOp { left, right, .. } => {
                expression(left, names);
                expression(right, names);
            }
            ExprKind::Pipeline { left, right } => {
                expression(left, names);
                expression(right, names);
            }
            ExprKind::Not(value)
            | ExprKind::Neg(value)
            | ExprKind::BitNot(value)
            | ExprKind::Typeof(value)
            | ExprKind::Await(value)
            | ExprKind::Unwrap(value) => expression(value, names),
            ExprKind::TypeAssert { value, .. } => expression(value, names),
            ExprKind::ConstAssert(inner) => expression(inner, names),
            ExprKind::PrefixIncr(value)
            | ExprKind::PrefixDecr(value)
            | ExprKind::PostfixIncr(value)
            | ExprKind::PostfixDecr(value) => expression(value, names),
            ExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                expression(cond, names);
                expression(then_expr, names);
                expression(else_expr, names);
            }
            ExprKind::TemplateLit(parts) => {
                for part in parts {
                    if let TemplatePart::Expr(value) = part {
                        expression(value, names);
                    }
                }
            }
            ExprKind::MethodCall { object, args, .. }
            | ExprKind::OptionalMethodCall { object, args, .. } => {
                expression(object, names);
                for arg in args {
                    expression(arg, names);
                }
            }
            ExprKind::NewRegex { pattern, flags } => {
                expression(pattern, names);
                if let Some(flags) = flags {
                    expression(flags, names);
                }
            }
            ExprKind::NewSet { initial, .. } | ExprKind::NewMap { initial, .. } => {
                if let Some(initial) = initial {
                    expression(initial, names);
                }
            }
            ExprKind::ArrowFn { .. } => {}
            ExprKind::If {
                cond,
                then_block,
                else_block,
            } => {
                expression(cond, names);
                statements(then_block, names);
                if let Some(block) = else_block {
                    statements(block, names);
                }
            }
            ExprKind::In { key, object } => {
                expression(key, names);
                expression(object, names);
            }
            ExprKind::StrLit(_)
            | ExprKind::RegexLit { .. }
            | ExprKind::IntLit(_)
            | ExprKind::UIntLit(_)
            | ExprKind::FloatLit(_)
            | ExprKind::BoolLit(_)
            | ExprKind::Null
            | ExprKind::Topic => {}
            ExprKind::Spread(inner) => expression(inner, names),
        }
    }
    fn statements(body: &[Stmt], names: &mut HashSet<String>) {
        for statement in body {
            match statement.kind() {
                StmtKind::VarDecl { value, .. } => {
                    if let Some(value) = value {
                        expression(value, names);
                    }
                }
                StmtKind::Assign { value, .. }
                | StmtKind::Return(Some(value))
                | StmtKind::Expr(value) => expression(value, names),
                StmtKind::IndexAssign { name, index, value } => {
                    names.insert(name.clone());
                    expression(index, names);
                    expression(value, names);
                }
                StmtKind::FieldAssign { object, value, .. } => {
                    expression(object, names);
                    expression(value, names);
                }
                StmtKind::While { cond, body } => {
                    expression(cond, names);
                    statements(body, names);
                }
                StmtKind::DoWhile { body, cond } => {
                    statements(body, names);
                    expression(cond, names);
                }
                StmtKind::For {
                    init,
                    cond,
                    update,
                    body,
                } => {
                    statements(std::slice::from_ref(init), names);
                    expression(cond, names);
                    statements(std::slice::from_ref(update), names);
                    statements(body, names);
                }
                StmtKind::ForOf { iterable, body, .. } => {
                    expression(iterable, names);
                    statements(body, names);
                }
                StmtKind::ForIn { object, body, .. } => {
                    expression(object, names);
                    statements(body, names);
                }
                StmtKind::Return(None) => {}
                StmtKind::Break | StmtKind::Continue => {}
                StmtKind::ArrayDestructure {
                    bindings, value, ..
                }
                | StmtKind::ObjectDestructure {
                    bindings, value, ..
                } => {
                    for binding in bindings {
                        names.insert(binding.name.clone());
                    }
                    expression(value, names);
                }
                StmtKind::Switch {
                    expr,
                    cases,
                    default,
                    ..
                } => {
                    expression(expr, names);
                    for case in cases {
                        expression(&case.value, names);
                        statements(&case.body, names);
                    }
                    if let Some(body) = default {
                        statements(body, names);
                    }
                }
                StmtKind::Match {
                    expr,
                    arms,
                    default,
                } => {
                    expression(expr, names);
                    for arm in arms {
                        statements(&arm.body, names);
                        if let Some(guard) = &arm.guard {
                            expression(guard, names);
                        }
                    }
                    if let Some(body) = default {
                        statements(body, names);
                    }
                }
                StmtKind::Throw(expr) => {
                    expression(expr, names);
                }
                StmtKind::TryCatch {
                    try_body,
                    catch_body,
                    finally_body,
                    ..
                } => {
                    statements(try_body, names);
                    statements(catch_body, names);
                    if let Some(body) = finally_body {
                        statements(body, names);
                    }
                }
            }
        }
    }
    let mut names = HashSet::new();
    statements(body, &mut names);
    for parameter in params {
        for name in parameter.pattern.binding_names() {
            names.remove(name);
        }
    }
    for statement in body {
        match statement.kind() {
            StmtKind::VarDecl { name, .. } => {
                names.remove(name);
            }
            StmtKind::ArrayDestructure { bindings, .. }
            | StmtKind::ObjectDestructure { bindings, .. } => {
                for binding in bindings {
                    names.remove(&binding.name);
                }
            }
            _ => {}
        }
    }
    names
}

/// Names that appear as a *value* in `body` — passed as an argument, returned,
/// aliased by another binding, stored, or captured by a nested closure — as
/// opposed to merely being called.
///
/// A closure bound to a name that never appears here is only ever called, so it
/// has a single owner and can be dropped once at scope exit. A name that does
/// appear may be aliased or may outlive the scope, and dropping it would risk a
/// double free, so it is left to leak instead.
///
/// Two things make this precise. A call's callee is a plain name, not an
/// expression (`ExprKind::FnCall { callee: String, .. }`), so `f()` never turns
/// `f` into a value here — which is the whole distinction. And nested arrow
/// bodies ARE descended into, because capturing a name is a value use that
/// creates a second reference to the same environment.
///
/// The match is exhaustive with no wildcard on purpose: a value use this walker
/// failed to see would let a closure be freed while another binding still held
/// it. A new AST variant must break this build rather than pass silently — that
/// compile error is the safety mechanism.
pub(super) fn names_used_as_values(body: &[Stmt]) -> HashSet<String> {
    // `captured` is true once the walk is inside a nested arrow. There, even
    // calling a name is a value use: the nested closure holds a reference to the
    // name's environment, which outlives this scope if the closure escapes.
    // Missing that was a use-after-free — `const f = mk(); const g = () => f();
    // return g;` freed `f` while `g` still pointed at it. At the scope's own
    // level a call is not a value use, which is the whole distinction.
    fn expression(expr: &Expr, names: &mut HashSet<String>, captured: bool) {
        match expr.kind() {
            ExprKind::Ident(name) | ExprKind::Borrow { name, .. } => {
                names.insert(name.clone());
            }
            ExprKind::FnCall { callee, args, .. } => {
                if captured {
                    names.insert(callee.clone());
                }
                for arg in args {
                    expression(arg, names, captured);
                }
            }
            ExprKind::CallValue { callee, args, .. } => {
                expression(callee, names, captured);
                for arg in args {
                    expression(arg, names, captured);
                }
            }
            ExprKind::ObjectLit(fields) => {
                for (_, value) in fields {
                    expression(value, names, captured);
                }
            }
            ExprKind::ObjectUpdate { base, fields } => {
                expression(base, names, captured);
                for (_, value) in fields {
                    expression(value, names, captured);
                }
            }
            ExprKind::ArrayLit(values) => {
                for value in values {
                    expression(value, names, captured);
                }
            }
            ExprKind::FieldAccess { object, .. } | ExprKind::OptionalFieldAccess { object, .. } => {
                expression(object, names, captured)
            }
            ExprKind::IndexAccess { object, index } => {
                expression(object, names, captured);
                expression(index, names, captured);
            }
            ExprKind::BinOp { left, right, .. } => {
                expression(left, names, captured);
                expression(right, names, captured);
            }
            ExprKind::Pipeline { left, right } => {
                expression(left, names, captured);
                expression(right, names, captured);
            }
            ExprKind::Not(value)
            | ExprKind::Neg(value)
            | ExprKind::BitNot(value)
            | ExprKind::Typeof(value)
            | ExprKind::Await(value)
            | ExprKind::Unwrap(value) => expression(value, names, captured),
            ExprKind::TypeAssert { value, .. } => expression(value, names, captured),
            ExprKind::ConstAssert(inner) => expression(inner, names, captured),
            ExprKind::PrefixIncr(value)
            | ExprKind::PrefixDecr(value)
            | ExprKind::PostfixIncr(value)
            | ExprKind::PostfixDecr(value) => expression(value, names, captured),
            ExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                expression(cond, names, captured);
                expression(then_expr, names, captured);
                expression(else_expr, names, captured);
            }
            ExprKind::TemplateLit(parts) => {
                for part in parts {
                    if let TemplatePart::Expr(value) = part {
                        expression(value, names, captured);
                    }
                }
            }
            ExprKind::MethodCall { object, args, .. }
            | ExprKind::OptionalMethodCall { object, args, .. } => {
                expression(object, names, captured);
                for arg in args {
                    expression(arg, names, captured);
                }
            }
            ExprKind::NewRegex { pattern, flags } => {
                expression(pattern, names, captured);
                if let Some(flags) = flags {
                    expression(flags, names, captured);
                }
            }
            ExprKind::NewSet { initial, .. } | ExprKind::NewMap { initial, .. } => {
                if let Some(initial) = initial {
                    expression(initial, names, captured);
                }
            }
            // Everything referenced below this point is captured, so calls to a
            // name here count as uses of it.
            ExprKind::ArrowFn { body, .. } => statements(body, names, true),
            ExprKind::If {
                cond,
                then_block,
                else_block,
            } => {
                expression(cond, names, captured);
                statements(then_block, names, captured);
                if let Some(block) = else_block {
                    statements(block, names, captured);
                }
            }
            ExprKind::In { key, object } => {
                expression(key, names, captured);
                expression(object, names, captured);
            }
            ExprKind::StrLit(_)
            | ExprKind::RegexLit { .. }
            | ExprKind::IntLit(_)
            | ExprKind::UIntLit(_)
            | ExprKind::FloatLit(_)
            | ExprKind::BoolLit(_)
            | ExprKind::Null
            | ExprKind::Topic => {}
            ExprKind::Spread(inner) => expression(inner, names, captured),
        }
    }
    fn statements(body: &[Stmt], names: &mut HashSet<String>, captured: bool) {
        for statement in body {
            match statement.kind() {
                StmtKind::VarDecl { value, .. } => {
                    if let Some(value) = value {
                        expression(value, names, captured);
                    }
                }
                StmtKind::Assign { value, .. }
                | StmtKind::Return(Some(value))
                | StmtKind::Expr(value) => expression(value, names, captured),
                StmtKind::IndexAssign { index, value, .. } => {
                    expression(index, names, captured);
                    expression(value, names, captured);
                }
                StmtKind::FieldAssign { object, value, .. } => {
                    expression(object, names, captured);
                    expression(value, names, captured);
                }
                StmtKind::While { cond, body } => {
                    expression(cond, names, captured);
                    statements(body, names, captured);
                }
                StmtKind::DoWhile { body, cond } => {
                    statements(body, names, captured);
                    expression(cond, names, captured);
                }
                StmtKind::For {
                    init,
                    cond,
                    update,
                    body,
                } => {
                    statements(std::slice::from_ref(init), names, captured);
                    expression(cond, names, captured);
                    statements(std::slice::from_ref(update), names, captured);
                    statements(body, names, captured);
                }
                StmtKind::ForOf { iterable, body, .. } => {
                    expression(iterable, names, captured);
                    statements(body, names, captured);
                }
                StmtKind::ForIn { object, body, .. } => {
                    expression(object, names, captured);
                    statements(body, names, captured);
                }
                StmtKind::Return(None) => {}
                StmtKind::Break | StmtKind::Continue => {}
                StmtKind::ArrayDestructure { value, .. }
                | StmtKind::ObjectDestructure { value, .. } => {
                    expression(value, names, captured);
                }
                StmtKind::Switch {
                    expr,
                    cases,
                    default,
                    ..
                } => {
                    expression(expr, names, captured);
                    for case in cases {
                        expression(&case.value, names, captured);
                        statements(&case.body, names, captured);
                    }
                    if let Some(body) = default {
                        statements(body, names, captured);
                    }
                }
                StmtKind::Match {
                    expr,
                    arms,
                    default,
                } => {
                    expression(expr, names, captured);
                    for arm in arms {
                        statements(&arm.body, names, captured);
                        if let Some(guard) = &arm.guard {
                            expression(guard, names, captured);
                        }
                    }
                    if let Some(body) = default {
                        statements(body, names, captured);
                    }
                }
                StmtKind::Throw(expr) => {
                    expression(expr, names, captured);
                }
                StmtKind::TryCatch {
                    try_body,
                    catch_body,
                    finally_body,
                    ..
                } => {
                    statements(try_body, names, captured);
                    statements(catch_body, names, captured);
                    if let Some(body) = finally_body {
                        statements(body, names, captured);
                    }
                }
            }
        }
    }
    let mut names = HashSet::new();
    statements(body, &mut names, false);
    names
}

/// The spans of `const` bindings that own a closure returned by a call and can
/// be dropped exactly once at scope exit — those whose name is never used as a
/// value in their function scope.
///
/// Each binding is tested against [`names_used_as_values`] of a scope that
/// contains it. Nested scopes give subsets of an ancestor's value-uses, so
/// testing a binding against a larger scope is only ever more conservative: the
/// worst outcome of a loose walk here is a binding left unmarked, which leaks.
/// Marking one that is aliased or escapes would double free, and that cannot
/// happen because `names_used_as_values` — the one walker that must be complete
/// — sees every value use.
pub(super) fn collect_escape_free_closure_bindings(program: &Program) -> HashSet<Span> {
    // Gather every function scope: named declarations, and arrow bodies at any
    // depth. A scope missed here only means its bindings are never owned — a
    // leak, never a double free — so this walk may be loose where
    // `names_used_as_values` may not.
    fn gather_scopes_in_expr<'a>(expr: &'a Expr, scopes: &mut Vec<&'a [Stmt]>) {
        match expr.kind() {
            ExprKind::ArrowFn { body, .. } => {
                scopes.push(body);
                gather_scopes_in_stmts(body, scopes);
            }
            ExprKind::FnCall { args, .. }
            | ExprKind::MethodCall { args, .. }
            | ExprKind::OptionalMethodCall { args, .. } => {
                for arg in args {
                    gather_scopes_in_expr(arg, scopes);
                }
            }
            ExprKind::CallValue { callee, args, .. } => {
                gather_scopes_in_expr(callee, scopes);
                for arg in args {
                    gather_scopes_in_expr(arg, scopes);
                }
            }
            ExprKind::ObjectLit(fields) | ExprKind::ObjectUpdate { fields, .. } => {
                for (_, value) in fields {
                    gather_scopes_in_expr(value, scopes);
                }
            }
            ExprKind::ArrayLit(values) => {
                for value in values {
                    gather_scopes_in_expr(value, scopes);
                }
            }
            ExprKind::Ternary {
                then_expr,
                else_expr,
                ..
            } => {
                gather_scopes_in_expr(then_expr, scopes);
                gather_scopes_in_expr(else_expr, scopes);
            }
            ExprKind::Spread(inner) | ExprKind::Await(inner) => {
                gather_scopes_in_expr(inner, scopes)
            }
            _ => {}
        }
    }
    fn gather_scopes_in_stmts<'a>(body: &'a [Stmt], scopes: &mut Vec<&'a [Stmt]>) {
        for statement in body {
            match statement.kind() {
                StmtKind::VarDecl {
                    value: Some(value), ..
                }
                | StmtKind::Assign { value, .. }
                | StmtKind::Return(Some(value))
                | StmtKind::Throw(value)
                | StmtKind::Expr(value) => gather_scopes_in_expr(value, scopes),
                StmtKind::While { body, .. }
                | StmtKind::DoWhile { body, .. }
                | StmtKind::ForOf { body, .. }
                | StmtKind::ForIn { body, .. } => gather_scopes_in_stmts(body, scopes),
                StmtKind::For {
                    init, update, body, ..
                } => {
                    gather_scopes_in_stmts(std::slice::from_ref(init), scopes);
                    gather_scopes_in_stmts(std::slice::from_ref(update), scopes);
                    gather_scopes_in_stmts(body, scopes);
                }
                StmtKind::Switch { cases, default, .. } => {
                    for case in cases {
                        gather_scopes_in_stmts(&case.body, scopes);
                    }
                    if let Some(default) = default {
                        gather_scopes_in_stmts(default, scopes);
                    }
                }
                StmtKind::Match { arms, default, .. } => {
                    for arm in arms {
                        gather_scopes_in_stmts(&arm.body, scopes);
                    }
                    if let Some(default) = default {
                        gather_scopes_in_stmts(default, scopes);
                    }
                }
                StmtKind::TryCatch {
                    try_body,
                    catch_body,
                    finally_body,
                    ..
                } => {
                    gather_scopes_in_stmts(try_body, scopes);
                    gather_scopes_in_stmts(catch_body, scopes);
                    if let Some(finally_body) = finally_body {
                        gather_scopes_in_stmts(finally_body, scopes);
                    }
                }
                _ => {}
            }
        }
    }
    // Within one scope, the `const` bindings that own a fresh closure and are
    // never used as a value. Descends control flow, not nested arrows: a binding
    // in a nested arrow belongs to that arrow's own scope.
    fn collect_bindings(body: &[Stmt], used: &HashSet<String>, result: &mut HashSet<Span>) {
        for statement in body {
            match statement.kind() {
                StmtKind::VarDecl {
                    mutable: false,
                    name,
                    value: Some(value),
                    ..
                } => {
                    let produces_fresh = matches!(
                        value.kind(),
                        ExprKind::FnCall { .. }
                            | ExprKind::MethodCall { .. }
                            | ExprKind::CallValue { .. }
                    );
                    if produces_fresh && !used.contains(name) {
                        result.insert(statement.span);
                    }
                }
                StmtKind::While { body, .. }
                | StmtKind::DoWhile { body, .. }
                | StmtKind::ForOf { body, .. }
                | StmtKind::ForIn { body, .. } => collect_bindings(body, used, result),
                StmtKind::For {
                    init, update, body, ..
                } => {
                    collect_bindings(std::slice::from_ref(init), used, result);
                    collect_bindings(std::slice::from_ref(update), used, result);
                    collect_bindings(body, used, result);
                }
                StmtKind::Expr(expr) => {
                    if let ExprKind::If {
                        then_block,
                        else_block,
                        ..
                    } = expr.kind()
                    {
                        collect_bindings(then_block, used, result);
                        if let Some(else_block) = else_block {
                            collect_bindings(else_block, used, result);
                        }
                    }
                }
                StmtKind::Switch { cases, default, .. } => {
                    for case in cases {
                        collect_bindings(&case.body, used, result);
                    }
                    if let Some(default) = default {
                        collect_bindings(default, used, result);
                    }
                }
                StmtKind::Match { arms, default, .. } => {
                    for arm in arms {
                        collect_bindings(&arm.body, used, result);
                    }
                    if let Some(default) = default {
                        collect_bindings(default, used, result);
                    }
                }
                StmtKind::TryCatch {
                    try_body,
                    catch_body,
                    finally_body,
                    ..
                } => {
                    collect_bindings(try_body, used, result);
                    collect_bindings(catch_body, used, result);
                    if let Some(finally_body) = finally_body {
                        collect_bindings(finally_body, used, result);
                    }
                }
                _ => {}
            }
        }
    }

    let mut scopes: Vec<&[Stmt]> = Vec::new();
    for item in &program.items {
        match item {
            Item::FnDecl { body, .. } => {
                scopes.push(body);
                gather_scopes_in_stmts(body, &mut scopes);
            }
            Item::Stmt(statement) => {
                gather_scopes_in_stmts(std::slice::from_ref(statement), &mut scopes)
            }
            _ => {}
        }
    }
    let mut result = HashSet::new();
    for body in scopes {
        let used = names_used_as_values(body);
        collect_bindings(body, &used, &mut result);
    }
    result
}

pub(super) fn transparent_codegen_type(ty: &Type) -> &Type {
    match ty {
        Type::Infer => ty,
        Type::Ref(inner) | Type::MutRef(inner) | Type::Readonly(inner) => {
            transparent_codegen_type(inner)
        }
        _ => ty,
    }
}

/// Public compile function called by main.rs
pub(super) fn substitute_type(ty: &Type, substitutions: &HashMap<String, Type>) -> Type {
    match ty {
        Type::Generic(name) => substitutions
            .get(name)
            .cloned()
            .unwrap_or_else(|| ty.clone()),
        Type::Array(inner) => Type::Array(Box::new(substitute_type(inner, substitutions))),
        Type::Map(key, value) => Type::Map(
            Box::new(substitute_type(key, substitutions)),
            Box::new(substitute_type(value, substitutions)),
        ),
        Type::Set(value) => Type::Set(Box::new(substitute_type(value, substitutions))),
        Type::Tuple(elements) => Type::Tuple(
            elements
                .iter()
                .map(|element| substitute_type(element, substitutions))
                .collect(),
        ),
        Type::Ref(inner) => Type::Ref(Box::new(substitute_type(inner, substitutions))),
        Type::MutRef(inner) => Type::MutRef(Box::new(substitute_type(inner, substitutions))),
        Type::Optional(inner) => Type::Optional(Box::new(substitute_type(inner, substitutions))),
        Type::Function { params, ret } => Type::Function {
            params: params
                .iter()
                .map(|parameter| substitute_type(parameter, substitutions))
                .collect(),
            ret: Box::new(substitute_type(ret, substitutions)),
        },
        Type::GenericFunction {
            type_params,
            params,
            ret,
        } => Type::GenericFunction {
            type_params: type_params.clone(),
            params: params
                .iter()
                .map(|parameter| substitute_type(parameter, substitutions))
                .collect(),
            ret: Box::new(substitute_type(ret, substitutions)),
        },
        _ => ty.clone(),
    }
}

pub(super) fn infer_codegen_generics(
    expected: &Type,
    actual: &Type,
    substitutions: &mut HashMap<String, Type>,
) -> Result<(), String> {
    match (expected, actual) {
        (Type::Generic(name), actual) => match substitutions.get(name) {
            Some(existing) if existing != actual => Err(format!(
                "error: conflicting inferred types `{existing}` and `{actual}` for `{name}`"
            )),
            Some(_) => Ok(()),
            None => {
                substitutions.insert(name.clone(), actual.clone());
                Ok(())
            }
        },
        (Type::Array(expected), Type::Array(actual))
        | (Type::Ref(expected), Type::Ref(actual))
        | (Type::MutRef(expected), Type::MutRef(actual))
        | (Type::Optional(expected), Type::Optional(actual)) => {
            infer_codegen_generics(expected, actual, substitutions)
        }
        (Type::Tuple(expected), Type::Tuple(actual)) if expected.len() == actual.len() => expected
            .iter()
            .zip(actual)
            .try_for_each(|(expected, actual)| {
                infer_codegen_generics(expected, actual, substitutions)
            }),
        (
            Type::Function {
                params: expected_params,
                ret: expected_ret,
            },
            Type::Function {
                params: actual_params,
                ret: actual_ret,
            },
        ) => {
            for (expected, actual) in expected_params.iter().zip(actual_params) {
                infer_codegen_generics(expected, actual, substitutions)?;
            }
            infer_codegen_generics(expected_ret, actual_ret, substitutions)
        }
        _ => Ok(()),
    }
}

pub(super) fn mangle_type(ty: &Type) -> String {
    match ty {
        Type::Infer => "inferred".to_string(),
        Type::I8 => "i8".to_string(),
        Type::I16 => "i16".to_string(),
        Type::I32 => "i32".to_string(),
        Type::I64 => "i64".to_string(),
        Type::I128 => "i128".to_string(),
        Type::Isize => "isize".to_string(),
        Type::U8 => "u8".to_string(),
        Type::U16 => "u16".to_string(),
        Type::U32 => "u32".to_string(),
        Type::U64 => "u64".to_string(),
        Type::U128 => "u128".to_string(),
        Type::Usize => "usize".to_string(),
        Type::F32 => "f32".to_string(),
        Type::F64 => "f64".to_string(),
        Type::F128 => "f128".to_string(),
        Type::Bool => "bool".to_string(),
        Type::Char => "char".to_string(),
        Type::Regex => "regexp".to_string(),
        Type::Str => "string".to_string(),
        Type::Void => "void".to_string(),
        Type::Named(name) | Type::Generic(name) => name
            .chars()
            .map(|character| {
                if character.is_ascii_alphanumeric() {
                    character
                } else {
                    '_'
                }
            })
            .collect(),
        Type::Array(inner) => format!("array_{}", mangle_type(inner)),
        Type::Map(key, value) => format!("map_{}_to_{}", mangle_type(key), mangle_type(value)),
        Type::Set(value) => format!("set_{}", mangle_type(value)),
        Type::Tuple(elements) => format!(
            "tuple_{}",
            elements
                .iter()
                .map(mangle_type)
                .collect::<Vec<_>>()
                .join("_")
        ),
        Type::Readonly(inner) => format!("readonly_{}", mangle_type(inner)),
        Type::Ref(inner) => format!("ref_{}", mangle_type(inner)),
        Type::MutRef(inner) => format!("mut_ref_{}", mangle_type(inner)),
        Type::Optional(inner) => format!("optional_{}", mangle_type(inner)),
        Type::Function { params, ret } | Type::GenericFunction { params, ret, .. } => format!(
            "fn_{}_to_{}",
            params.iter().map(mangle_type).collect::<Vec<_>>().join("_"),
            mangle_type(ret)
        ),
        Type::Object(_) => "object".to_string(),
        Type::Union(variants) => format!(
            "union_{}",
            variants
                .iter()
                .map(mangle_type)
                .collect::<Vec<_>>()
                .join("_or_")
        ),
        Type::Unknown => "unknown".to_string(),
        Type::Never => "never".to_string(),
        Type::Lit(expr) => {
            let ut = match expr.as_ref().kind() {
                ExprKind::StrLit(_) => Type::Str,
                ExprKind::RegexLit { .. } => Type::Regex,
                ExprKind::IntLit(_) => Type::I32,
                ExprKind::UIntLit(_) => Type::U128,
                ExprKind::FloatLit(_) => Type::F64,
                ExprKind::BoolLit(_) => Type::Bool,
                _ => Type::Never,
            };
            format!("lit_{}", mangle_type(&ut))
        }
        Type::TypeQuery(expr) => format!("typeof_{}", expr_display(expr)),
        Type::Apply { name, args } => {
            let args = args.iter().map(mangle_type).collect::<Vec<_>>().join("_");
            format!("{name}_of_{args}")
        }
        Type::KeyOf(inner) => format!("keyof_{}", mangle_type(inner)),
        Type::Conditional { .. } => "conditional".to_string(),
        Type::InferVar(name) => format!("infer_{name}"),
    }
}

pub(super) fn field_storage_type(field: &Field) -> Type {
    if field.optional && !matches!(field.ty, Type::Optional(_)) {
        Type::Optional(Box::new(field.ty.clone()))
    } else {
        field.ty.clone()
    }
}

pub(super) fn is_integer_type(ty: &Type) -> bool {
    matches!(
        transparent_codegen_type(ty),
        Type::I8
            | Type::I16
            | Type::I32
            | Type::I64
            | Type::I128
            | Type::Isize
            | Type::U8
            | Type::U16
            | Type::U32
            | Type::U64
            | Type::U128
            | Type::Usize
    )
}

pub(super) fn is_unsigned_int_type(ty: &Type) -> bool {
    matches!(
        transparent_codegen_type(ty),
        Type::U8 | Type::U16 | Type::U32 | Type::U64 | Type::U128 | Type::Usize
    )
}

pub(super) fn is_float_type(ty: &Type) -> bool {
    matches!(
        transparent_codegen_type(ty),
        Type::F32 | Type::F64 | Type::F128
    )
}

pub(super) fn numeric_constant_type(type_name: &str, field: &str) -> Option<Type> {
    if !matches!(field, "MIN" | "MAX") {
        return None;
    }
    match type_name {
        "i8" => Some(Type::I8),
        "i16" => Some(Type::I16),
        "i32" => Some(Type::I32),
        "i64" => Some(Type::I64),
        "i128" => Some(Type::I128),
        "u8" => Some(Type::U8),
        "u16" => Some(Type::U16),
        "u32" => Some(Type::U32),
        "u64" => Some(Type::U64),
        "u128" => Some(Type::U128),
        "f32" => Some(Type::F32),
        "f64" => Some(Type::F64),
        "f128" => Some(Type::F128),
        _ => None,
    }
}

pub(super) fn is_functional_array_method(method: &str) -> bool {
    matches!(
        method,
        "map"
            | "filter"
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
