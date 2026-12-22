//! Gives a program built for the browser the meaning it has natively.
//!
//! The web target is written out as JavaScript straight from the tree, which
//! carries no types. Most of the language reads the same there, but `7 / 2`,
//! an `if` over an empty `string?`, `text.length` with an emoji or
//! `list.first()` do not. This pass runs while the types the checker settled
//! are still at hand and writes those down as calls of small runtime functions
//! whose names start with [`HELPER_PREFIX`]. What the browser cannot do is
//! refused here, by name and place, instead of failing in the page.

use crate::ast::*;
use crate::collections::HashMap;
use crate::span::Span;

#[path = "web_checks/web_checks.rs"]
mod web_checks;
#[path = "web_regex/web_regex.rs"]
mod web_regex;

pub(crate) use web_checks::check;

/// Starts the name of every function the JavaScript runtime provides for the
/// language itself.
/// Marks, in a shape, a union of whole and fractional numbers.
const MIXED_NUMBERS: &str = "#";

pub const HELPER_PREFIX: &str = "__tyrus_js_";

/// Modules whose functions exist in a browser.
pub const WEB_MODULES: &[&str] = &["tyrus:icons/lucide", "tyrus:web"];

/// The parameter that receives the value of an optional call.
const OPTIONAL_VALUE: &str = "__tyrus_present";

/// What the checker settled, by the place it was written at.
#[derive(Debug, Clone, Default)]
pub struct SettledTypes {
    pub expressions: HashMap<Span, Type>,
    /// The behavior interface an extension call resolved to, by the span of
    /// the method name, or of the receiver when the call carries no name span.
    pub extensions: HashMap<Span, String>,
    /// The name an array condition such as `value > 1` gives each element, by
    /// the span of the condition.
    pub element_names: HashMap<Span, String>,
    /// The type of the variable an assignment writes to.
    pub assignments: HashMap<Span, Type>,
    pub interfaces: HashMap<String, Vec<Field>>,
    /// The values of an `onfail` whose failure is thrown, not returned.
    pub thrown_failures: crate::collections::HashSet<Span>,
    /// The reads of a `Result` whose outcome a condition settled.
    pub settled_results: crate::collections::HashSet<Span>,
}

impl SettledTypes {
    fn of(&self, expr: &Expr) -> Option<&Type> {
        self.expressions.get(&expr.span).map(transparent)
    }
}

pub(crate) fn lower(program: &mut Program, types: &SettledTypes) {
    Lowering::new(program, types).program(program);
}

pub(super) fn transparent(ty: &Type) -> &Type {
    match ty {
        Type::Ref(inner) | Type::MutRef(inner) | Type::Readonly(inner) => transparent(inner),
        Type::Throws { function, .. } => transparent(function),
        Type::Union(variants) => match variants.split_first() {
            // `1 | 2` and `"a" | "b"` behave as the type of their literals.
            Some((first, rest))
                if rest
                    .iter()
                    .all(|ty| literal_kind(ty) == literal_kind(first)) =>
            {
                literal_kind(first).unwrap_or(ty)
            }
            _ => ty,
        },
        Type::Lit(_) => literal_kind(ty).unwrap_or(ty),
        _ => ty,
    }
}

fn literal_kind(ty: &Type) -> Option<&'static Type> {
    let Type::Lit(value) = ty else {
        return None;
    };
    match value.kind() {
        ExprKind::StrLit(_) => Some(&Type::Str),
        ExprKind::IntLit(_) | ExprKind::UIntLit(_) => Some(&Type::I32),
        ExprKind::FloatLit(_) => Some(&Type::F64),
        ExprKind::BoolLit(_) => Some(&Type::Bool),
        _ => None,
    }
}

pub(super) fn is_integer(ty: &Type) -> bool {
    matches!(
        ty,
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

/// Whether JavaScript's 32-bit signed operators already give this type's bits.
fn fits_signed_bits(ty: &Type) -> bool {
    matches!(ty, Type::I8 | Type::I16 | Type::I32)
}

/// A type `tyrus:web` declares: an event, a handle or a node the browser owns.
fn is_browser_type(name: &str) -> bool {
    crate::module_loader::native_builtins("tyrus:web")
        .is_some_and(|exports| exports.contains_key(name))
        || crate::builtin_interfaces::builtin_interfaces().contains_key(name)
}

fn helper(name: &str, args: Vec<Expr>, span: Span) -> Expr {
    Expr {
        kind: ExprKind::FnCall {
            callee: format!("{HELPER_PREFIX}{name}"),
            type_args: Vec::new(),
            args,
        },
        span,
    }
}

fn text(value: &str, span: Span) -> Expr {
    Expr {
        kind: ExprKind::StrLit(value.to_string()),
        span,
    }
}

fn taken(expr: &mut Expr) -> Expr {
    let span = expr.span;
    std::mem::replace(
        expr,
        Expr {
            kind: ExprKind::None,
            span,
        },
    )
}

/// Where a method of a built-in type runs in the browser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum MethodHome {
    /// JavaScript has the method and it means the same.
    Shared,
    /// The runtime provides it, under this name.
    Helper(String),
    /// Nothing provides it.
    Missing,
}

pub(super) fn method_home(
    receiver: &Type,
    method: &str,
    args: &[Expr],
    types: &SettledTypes,
) -> MethodHome {
    let holds_objects = matches!(receiver, Type::Array(element)
        if !matches!(transparent(element), Type::Str | Type::Char | Type::Bool)
            && !is_integer(transparent(element))
            && !is_float(transparent(element)));
    let takes_regex = args
        .first()
        .and_then(|arg| types.of(arg))
        .is_some_and(|ty| matches!(ty, Type::Regex));
    let prefix = match receiver {
        Type::Str => match method {
            "toUpperCase" | "toLowerCase" | "trim" | "trimStart" | "trimEnd" | "toString"
            | "concat" => return MethodHome::Shared,
            "copy" => return MethodHome::Helper("data_copy".to_string()),
            "includes" | "startsWith" | "endsWith" if !takes_regex => return MethodHome::Shared,
            _ => "str",
        },
        Type::Char => match method {
            "toUpperCase" | "toLowerCase" | "toString" => return MethodHome::Shared,
            _ => "char",
        },
        Type::Regex => match method {
            "test" => return MethodHome::Shared,
            _ => "regex",
        },
        Type::Array(_) | Type::Tuple(_) => match method {
            "includes" if holds_objects => "array",
            "push" | "unshift" | "pop" | "shift" | "splice" | "reverse" | "at" | "includes"
            | "indexOf" | "lastIndexOf" | "slice" | "concat" | "fill" | "copyWithin"
            | "toReversed" | "with" | "map" | "filter" | "some" | "every" | "find" | "findLast"
            | "findIndex" | "findLastIndex" | "forEach" | "reduce" | "reduceRight" | "flat"
            | "flatMap" | "join" => return MethodHome::Shared,
            "sort" | "toSorted" if !args.is_empty() => return MethodHome::Shared,
            _ => "array",
        },
        Type::Map(..) => "map",
        Type::Set(_) => match method {
            "add" | "has" | "delete" => return MethodHome::Shared,
            _ => "set",
        },
        ty if method == "toString" && (is_integer(ty) || matches!(ty, Type::Bool)) => {
            return MethodHome::Shared;
        }
        Type::F32 | Type::F64 => "number",
        Type::Object(_) | Type::Named(_) | Type::Union(_)
            if matches!(
                method,
                "copy" | "equals" | "toJson" | "toString" | "pick" | "omit"
            ) && match receiver {
                Type::Named(name) => types.interfaces.contains_key(name) && !is_browser_type(name),
                _ => true,
            } =>
        {
            "data"
        }
        _ => return MethodHome::Shared,
    };
    let name = format!("{prefix}_{method}");
    if HELPER_METHODS.binary_search(&name.as_str()).is_ok() {
        MethodHome::Helper(name)
    } else {
        MethodHome::Missing
    }
}

/// The methods `src/main/build/web/language.js` provides.
pub const HELPER_METHODS: &[&str] = &[
    "array_avg",
    "array_avgBy",
    "array_cartesianProduct",
    "array_copy",
    "array_count",
    "array_entries",
    "array_equals",
    "array_first",
    "array_groupBy",
    "array_includes",
    "array_keys",
    "array_last",
    "array_partition",
    "array_product",
    "array_random",
    "array_rotate",
    "array_sample",
    "array_scan",
    "array_shuffle",
    "array_sort",
    "array_sortBy",
    "array_sortedBy",
    "array_splitAt",
    "array_sum",
    "array_sumBy",
    "array_toSorted",
    "array_toggle",
    "array_toggleAll",
    "array_transpose",
    "array_unique",
    "array_uniqueBy",
    "array_values",
    "array_windows",
    "array_zip",
    "char_isAlphabetic",
    "char_isAlphanumeric",
    "char_isDigit",
    "char_isWhitespace",
    "data_copy",
    "data_equals",
    "data_omit",
    "data_pick",
    "data_toJson",
    "data_toString",
    "map_delete",
    "map_entries",
    "map_get",
    "map_getOrInsert",
    "map_has",
    "map_keys",
    "map_set",
    "map_values",
    "number_algebraicAdd",
    "number_algebraicDiv",
    "number_algebraicMul",
    "number_algebraicRem",
    "number_algebraicSub",
    "number_toString",
    "regex_exec",
    "regex_execAll",
    "regex_toString",
    "set_values",
    "str_charAt",
    "str_charCodeAt",
    "str_chars",
    "str_count",
    "str_endsWith",
    "str_escapeHtml",
    "str_graphemes",
    "str_includes",
    "str_indexOf",
    "str_lastIndexOf",
    "str_match",
    "str_matchAll",
    "str_padEnd",
    "str_padStart",
    "str_repeat",
    "str_replace",
    "str_search",
    "str_slice",
    "str_split",
    "str_startsWith",
    "str_stripHtml",
    "str_substring",
    "str_toCamelCase",
    "str_toDashCase",
    "str_toKebabCase",
    "str_toPascalCase",
    "str_toSlugCase",
    "str_toSnakeCase",
    "str_truncate",
    "str_truncateEllipsis",
    "str_urlDecode",
    "str_urlEncode",
];

struct Lowering<'a> {
    types: &'a SettledTypes,
    findings: std::cell::RefCell<Vec<web_checks::Finding>>,
    /// Names something may write through after another name reads them.
    mutable: std::cell::RefCell<crate::collections::HashSet<String>>,
    /// What the function being walked declares itself.
    locals: std::cell::RefCell<crate::collections::HashSet<String>>,
    /// Names read through the runtime, such as a signal: reading one hands out
    /// the value the page keeps showing.
    observed: std::cell::RefCell<crate::collections::HashSet<String>>,
    /// Whether a `return` here runs a `defer` or a `finally` on its way out.
    runs_on_exit: std::cell::Cell<bool>,
    /// What the file imports from `tyrus:` modules, by its local name.
    native: crate::collections::HashSet<String>,
}

impl<'a> Lowering<'a> {
    fn new(program: &Program, types: &'a SettledTypes) -> Self {
        Lowering {
            types,
            findings: std::cell::RefCell::new(Vec::new()),
            mutable: std::cell::RefCell::default(),
            locals: std::cell::RefCell::default(),
            observed: std::cell::RefCell::default(),
            runs_on_exit: std::cell::Cell::new(false),
            native: program
                .imports
                .iter()
                .filter(|import| import.source.starts_with("tyrus:"))
                .flat_map(|import| &import.specifiers)
                .map(|specifier| specifier.local.clone())
                .collect(),
        }
    }

    fn program(&self, program: &mut Program) {
        for item in &mut program.items {
            match item {
                Item::FnDecl { params, body, .. } => {
                    self.function(params, body);
                }
                Item::Stmt(statement) => self.statement(statement),
                Item::EnumDecl { members, .. } => {
                    for member in members {
                        if let Some(value) = &mut member.value {
                            self.expression(value);
                        }
                    }
                }
                Item::BehaviorInterfaceDecl { methods, .. } => {
                    for method in methods {
                        self.function(&mut method.params, &mut method.body);
                    }
                }
                Item::InterfaceDecl { .. } | Item::TypeAlias { .. } => {}
            }
        }
    }

    fn function(&self, params: &mut [Param], body: &mut Vec<Stmt>) {
        let enclosing_locals = self.locals.take();
        let enclosing_exit = self.runs_on_exit.replace(false);
        let mut own = Vec::new();
        for param in params {
            if let ParamPattern::Name(name) = &param.pattern {
                self.locals.borrow_mut().insert(name.clone());
            }
            if let Some(value) = &mut param.default_value {
                self.expression(value);
            }
            let referenced = matches!(param.ty, Type::Ref(_) | Type::MutRef(_));
            if let ParamPattern::Name(name) = &param.pattern
                && (param.mutable || matches!(param.ty, Type::MutRef(_)))
            {
                self.mutable.borrow_mut().insert(name.clone());
                if !referenced && self.is_shared(&param.ty) {
                    own.push((name.clone(), param.span));
                }
            }
        }
        self.statements(body);
        for (name, span) in own.into_iter().rev() {
            // The caller keeps its value when the function changes its own.
            let value = Expr {
                kind: ExprKind::Ident(name.clone()),
                span,
            };
            let statement = Stmt {
                kind: StmtKind::Assign {
                    name,
                    op: AssignOp::Assign,
                    value: helper("copy", vec![value], span),
                },
                span,
            };
            body.insert(0, statement);
        }
        self.locals.replace(enclosing_locals);
        self.runs_on_exit.set(enclosing_exit);
    }

    /// Whether returning `value` hands out something that changes afterwards:
    /// the code that runs on the way out may write to it, and what was declared
    /// outside the function outlives the call.
    fn returned_is_shared(&self, value: &Expr) -> bool {
        place_root_ident(value).is_some_and(|root| {
            self.mutable.borrow().contains(root)
                && (self.runs_on_exit.get() || !self.locals.borrow().contains(root))
        }) && self.types.of(value).is_some_and(|ty| self.is_shared(ty))
    }

    /// Whether two names for the same value could be told apart by writing
    /// through one of them.
    fn is_shared(&self, ty: &Type) -> bool {
        match transparent(ty) {
            Type::Array(_) | Type::Tuple(_) | Type::Object(_) | Type::Map(..) | Type::Set(_) => {
                true
            }
            Type::Optional(inner) => self.is_shared(inner),
            Type::Union(variants) => variants.iter().any(|ty| self.is_shared(ty)),
            Type::Named(name) => self.types.interfaces.contains_key(name) && !is_browser_type(name),
            _ => false,
        }
    }

    /// An object whose fields are all plain values. Assigning it copies it,
    /// and both names stay usable.
    fn copies_on_assignment(&self, ty: &Type) -> bool {
        let fields = match transparent(ty) {
            Type::Named(name) => self.types.interfaces.get(name),
            Type::Object(fields) => Some(fields),
            _ => None,
        };
        fields.is_some_and(|fields| {
            fields.iter().all(|field| {
                let ty = transparent(&field.ty);
                is_integer(ty) || is_float(ty) || matches!(ty, Type::Bool | Type::Char)
            })
        })
    }

    fn statements(&self, statements: &mut [Stmt]) {
        for statement in statements {
            self.statement(statement);
        }
    }

    #[allow(clippy::too_many_lines)]
    fn statement(&self, statement: &mut Stmt) {
        let span = statement.span;
        match &mut statement.kind {
            StmtKind::VarDecl {
                mutable,
                name,
                value,
                onfail,
                ..
            } => {
                if let Some(value) = value {
                    let thrown = self.types.thrown_failures.contains(&value.span);
                    self.stored(value, *mutable);
                    if thrown {
                        *value = helper("thrown_failure", vec![taken(value)], value.span);
                    }
                }
                self.locals.borrow_mut().insert(name.clone());
                if *mutable {
                    self.mutable.borrow_mut().insert(name.clone());
                }
                if let Some(onfail) = onfail {
                    match &mut onfail.handler {
                        OnFailHandler::Expr(handler) => self.expression(handler),
                        OnFailHandler::Block(handler) => self.statements(handler),
                    }
                }
            }
            StmtKind::ArrayDestructure {
                mutable,
                bindings,
                value,
            }
            | StmtKind::ObjectDestructure {
                mutable,
                bindings,
                value,
            } => {
                let names = bindings.iter().map(|binding| binding.name.clone());
                if matches!(value.kind(), ExprKind::FnCall { callee, .. } if self.native.contains(callee))
                {
                    self.observed.borrow_mut().extend(names);
                } else {
                    self.locals.borrow_mut().extend(names.clone());
                    if *mutable {
                        self.mutable.borrow_mut().extend(names);
                    }
                }
                self.stored(value, *mutable);
            }
            StmtKind::Expr(value) => self.expression(value),
            StmtKind::Throw(value) => {
                let thrown = match self.types.of(value) {
                    Some(Type::Named(name)) => {
                        Some(crate::module_loader::original_global_name(name).to_string())
                    }
                    _ => None,
                };
                self.expression(value);
                if let Some(name) = thrown {
                    let name = text(&name, value.span);
                    *value = helper("thrown", vec![taken(value), name], value.span);
                }
            }
            StmtKind::Assign { name, op, value } => {
                let target = self.types.assignments.get(&span).map(transparent).cloned();
                self.stored(value, true);
                if let Some(target) = target
                    && let Some(combined) = combined_assignment(
                        op,
                        &target,
                        Expr {
                            kind: ExprKind::Ident(name.clone()),
                            span: value.span,
                        },
                        value,
                    )
                {
                    *op = AssignOp::Assign;
                    *value = combined;
                }
                if self
                    .types
                    .assignments
                    .get(&span)
                    .is_some_and(|ty| matches!(ty, Type::MutRef(_)))
                    && matches!(op, AssignOp::Assign)
                {
                    // The caller holds the same object, so it is refilled
                    // instead of replaced.
                    let receiver = Expr {
                        kind: ExprKind::Ident(name.clone()),
                        span: value.span,
                    };
                    let call = helper("refill", vec![receiver, taken(value)], value.span);
                    statement.kind = StmtKind::Expr(call);
                }
            }
            StmtKind::IndexAssign { name, index, value } => {
                self.expression(index);
                self.stored(value, true);
                let receiver = Expr {
                    kind: ExprKind::Ident(name.clone()),
                    span: value.span,
                };
                let call = helper(
                    "set_index",
                    vec![receiver, taken(index), taken(value)],
                    value.span,
                );
                statement.kind = StmtKind::Expr(call);
            }
            StmtKind::FieldAssign {
                object,
                op,
                value,
                field,
            } => {
                let target = self.types.assignments.get(&span).map(transparent).cloned();
                let Some(field) = field else {
                    if let Some(call) = self.element_assignment(object, op, value, target) {
                        statement.kind = StmtKind::Expr(call);
                    }
                    return;
                };
                self.expression(object);
                self.stored(value, true);
                if let Some(target) = target
                    && let Some(combined) = combined_assignment(
                        op,
                        &target,
                        Expr {
                            kind: ExprKind::FieldAccess {
                                object: Box::new(object.clone()),
                                field: field.clone(),
                            },
                            span: value.span,
                        },
                        value,
                    )
                {
                    *op = AssignOp::Assign;
                    *value = combined;
                }
            }
            StmtKind::Return(Some(value)) => {
                let shared = self.returned_is_shared(value);
                self.expression(value);
                if shared {
                    *value = helper("copy", vec![taken(value)], value.span);
                }
            }
            StmtKind::Return(value) | StmtKind::Break(value) => {
                if let Some(value) = value {
                    self.expression(value);
                }
            }
            StmtKind::Continue => {}
            StmtKind::Defer { body, .. } => {
                self.statements(body);
                self.runs_on_exit.set(true);
            }
            StmtKind::TryCatch {
                try_body,
                catch_body,
                finally_body,
                ..
            } => {
                let enclosing = self
                    .runs_on_exit
                    .replace(self.runs_on_exit.get() || finally_body.is_some());
                self.statements(try_body);
                self.statements(catch_body);
                self.runs_on_exit.set(enclosing);
                if let Some(body) = finally_body {
                    self.statements(body);
                }
            }
            StmtKind::While { cond, body } | StmtKind::DoWhile { body, cond } => {
                self.condition(cond);
                self.statements(body);
            }
            StmtKind::For {
                init,
                cond,
                update,
                body,
            } => {
                self.statement(init);
                self.condition(cond);
                self.statement(update);
                self.statements(body);
            }
            StmtKind::ForOf {
                mutable,
                name,
                iterable,
                body,
            } => {
                if *mutable {
                    self.mutable.borrow_mut().insert(name.clone());
                }
                let map = self
                    .types
                    .of(iterable)
                    .is_some_and(|ty| matches!(ty, Type::Map(..)));
                // The loop visits the elements the collection starts with, also
                // when its body changes the collection.
                let named = crate::ast::place_root_ident(iterable).is_some() && !*mutable;
                let (array, set) = match self.types.of(iterable) {
                    Some(Type::Array(_)) => (named, false),
                    Some(Type::Set(_)) => (false, named),
                    _ => (false, false),
                };
                self.expression(iterable);
                if array {
                    *iterable = helper("visited", vec![taken(iterable)], iterable.span);
                }
                if set {
                    let span = iterable.span;
                    let spread = Expr {
                        kind: ExprKind::Spread(Box::new(taken(iterable))),
                        span,
                    };
                    *iterable = Expr {
                        kind: ExprKind::ArrayLit(vec![spread]),
                        span,
                    };
                }
                if map {
                    *iterable = helper("map_entries", vec![taken(iterable)], iterable.span);
                }
                if *mutable {
                    *iterable = helper("copy", vec![taken(iterable)], iterable.span);
                }
                self.statements(body);
            }
            StmtKind::ForIn { name, object, body } => {
                self.statements(body);
                let keys = self.field_names(object);
                self.expression(object);
                statement.kind = StmtKind::ForOf {
                    mutable: false,
                    name: std::mem::take(name),
                    iterable: match keys {
                        Some(keys) => names_literal(&keys, object.span),
                        None => helper("map_keys", vec![taken(object)], object.span),
                    },
                    body: std::mem::take(body),
                };
            }
            StmtKind::Switch {
                expr,
                cases,
                default,
                ..
            } => {
                self.expression(expr);
                for case in cases {
                    self.expression(&mut case.value);
                    self.statements(&mut case.body);
                }
                if let Some(body) = default {
                    self.statements(body);
                }
            }
            StmtKind::Match {
                expr,
                arms,
                default,
                ..
            } => {
                self.expression(expr);
                for arm in arms {
                    self.absent_fields(&mut arm.pattern, expr);
                    if let Some(guard) = &mut arm.guard {
                        self.condition(guard);
                    }
                    self.statements(&mut arm.body);
                }
                if let Some(body) = default {
                    self.statements(body);
                }
            }
        }
    }

    /// The fields an object of this type declares, which is what `in` and
    /// `for...in` ask about, whether or not each one is present.
    fn field_names(&self, object: &Expr) -> Option<Vec<String>> {
        let fields = match self.types.of(object)? {
            Type::Object(fields) => fields,
            Type::Named(name) => self.types.interfaces.get(name)?,
            _ => return None,
        };
        Some(fields.iter().map(|field| field.name.clone()).collect())
    }

    /// Marks the fields of an object pattern that the value may not have.
    fn absent_fields(&self, pattern: &mut MatchPattern, subject: &Expr) {
        let (MatchPattern::Object(pattern), Some(ty)) = (pattern, self.types.of(subject)) else {
            return;
        };
        let ty = match transparent(ty) {
            Type::Optional(inner) => transparent(inner),
            ty => ty,
        };
        let members = match ty {
            Type::Union(members) => members.as_slice(),
            ty => std::slice::from_ref(ty),
        };
        let described = members.iter().find_map(|member| {
            let fields = match transparent(member) {
                Type::Object(fields) => fields,
                Type::Named(name) => self.types.interfaces.get(name)?,
                _ => return None,
            };
            let find = |key: &str| fields.iter().find(|field| field.name == key);
            pattern
                .iter()
                .all(|wanted| find(&wanted.key).is_some())
                .then_some(fields)
        });
        let Some(fields) = described else {
            return;
        };
        for wanted in pattern {
            wanted.may_be_absent = fields.iter().any(|field| {
                field.name == wanted.key
                    && (field.optional || matches!(transparent(&field.ty), Type::Optional(_)))
            });
        }
    }

    /// `a.b[i] = value` or `xs[i] += value`, whose index is checked and read
    /// once.
    fn element_assignment(
        &self,
        place: &mut Expr,
        op: &AssignOp,
        value: &mut Expr,
        target: Option<Type>,
    ) -> Option<Expr> {
        let span = value.span;
        let ExprKind::IndexAccess {
            object: owner,
            index,
        } = &mut place.kind
        else {
            return None;
        };
        self.expression(owner);
        self.expression(index);
        self.stored(value, true);
        if matches!(op, AssignOp::Assign) {
            return Some(helper(
                "set_index",
                vec![taken(owner), taken(index), taken(value)],
                span,
            ));
        }
        const CURRENT: &str = "current$";
        let current = Expr {
            kind: ExprKind::Ident(CURRENT.to_string()),
            span,
        };
        let combined = target
            .and_then(|target| combined_assignment(op, &target, current.clone(), value))
            .or_else(|| {
                Some(Expr {
                    kind: ExprKind::BinOp {
                        op: plain_operator(op)?,
                        left: Box::new(current),
                        right: Box::new(taken(value)),
                    },
                    span,
                })
            })?;
        let change = Expr {
            kind: ExprKind::ArrowFn {
                is_async: false,
                type_params: Vec::new(),
                params: vec![Param {
                    decorators: Vec::new(),
                    pattern: ParamPattern::Name(CURRENT.to_string()),
                    ty: Type::Infer,
                    mutable: false,
                    optional: false,
                    default_value: None,
                    rest: false,
                    span,
                }],
                ret_type: Type::Infer,
                throws: Vec::new(),
                body: vec![StmtKind::Return(Some(combined)).spanned(span)],
            },
            span,
        };
        Some(helper(
            "change_index",
            vec![taken(owner), taken(index), change],
            span,
        ))
    }

    /// Lowers a value that a binding, a field or an element keeps.
    fn stored(&self, value: &mut Expr, writable: bool) {
        let copies = self.may_share(value, writable);
        self.expression(value);
        if copies {
            *value = helper("copy", vec![taken(value)], value.span);
        }
    }

    /// Whether storing `value` as it is would leave two names for one
    /// JavaScript object and let a write through one show through the other.
    /// What was just built has no other name, a binding passed along is
    /// moved, and what nothing writes to can be shared.
    fn may_share(&self, value: &Expr, writable: bool) -> bool {
        let shares = match value.kind() {
            ExprKind::ArrayLit(values) => {
                return values.iter().any(|value| self.may_share(value, writable));
            }
            ExprKind::ObjectLit(fields) => {
                return fields
                    .iter()
                    .any(|(_, value)| self.may_share(value, writable));
            }
            ExprKind::ObjectUpdate { base, fields } => {
                return self.spread_shares(base, writable)
                    || fields
                        .iter()
                        .any(|(_, value)| self.may_share(value, writable));
            }
            ExprKind::Ternary {
                then_expr,
                else_expr,
                ..
            } => {
                return self.may_share(then_expr, writable) || self.may_share(else_expr, writable);
            }
            ExprKind::BinOp {
                op: BinOp::NullCoalesce,
                left,
                right,
            } => return self.may_share(left, writable) || self.may_share(right, writable),
            ExprKind::Ident(name) if self.observed.borrow().contains(name) => writable,
            ExprKind::Ident(name) => {
                // A closure keeps what it captured for its next call, so a
                // binding made from a capture starts from a copy of it.
                let captured = !self.locals.borrow().contains(name);
                (writable || self.mutable.borrow().contains(name))
                    && (captured
                        || self
                            .types
                            .of(value)
                            .is_some_and(|ty| self.copies_on_assignment(ty)))
            }
            ExprKind::IndexAccess { .. }
            | ExprKind::FieldAccess { .. }
            | ExprKind::OptionalFieldAccess { .. } => {
                writable
                    || place_root_ident(value)
                        .is_some_and(|root| self.mutable.borrow().contains(root))
            }
            ExprKind::Spread(inner) => return self.spread_shares(inner, writable),
            // The runtime of the page hands out values it does not keep, and
            // the pair `signal` returns has to stay a pair of functions.
            ExprKind::FnCall { callee, .. } if self.native.contains(callee) => false,
            ExprKind::FnCall { .. } | ExprKind::CallValue { .. } | ExprKind::MethodCall { .. } => {
                writable
            }
            _ => false,
        };
        shares && self.types.of(value).is_some_and(|ty| self.is_shared(ty))
    }

    /// Spreading a binding copies it instead of moving it, so whatever it holds
    /// would be reachable from both.
    fn spread_shares(&self, base: &Expr, writable: bool) -> bool {
        if let ExprKind::Ident(name) = base.kind() {
            return (writable || self.mutable.borrow().contains(name))
                && self.types.of(base).is_some_and(|ty| self.is_shared(ty));
        }
        self.may_share(base, writable)
    }

    /// An expression whose value decides a branch. A `T?` there asks whether
    /// it is present, and an empty string or a zero is present. A `Result`
    /// asks whether it succeeded.
    fn condition(&self, expr: &mut Expr) {
        let test = match self.types.of(expr) {
            Some(Type::Optional(_)) => Some("present"),
            Some(Type::Result { .. }) => Some("succeeded"),
            _ => None,
        };
        self.expression(expr);
        if let Some(test) = test {
            *expr = helper(test, vec![taken(expr)], expr.span);
        }
    }

    #[allow(clippy::too_many_lines)]
    /// Fields of browser objects that the browser names or stores otherwise.
    fn browser_field(&self, expr: &mut Expr) -> bool {
        let (ExprKind::FieldAccess { object, field, .. }
        | ExprKind::OptionalFieldAccess { object, field, .. }) = &mut expr.kind
        else {
            return false;
        };
        let owner = match self.types.of(object).map(transparent) {
            Some(Type::Named(name)) => name,
            Some(Type::Optional(inner)) => match transparent(inner) {
                Type::Named(name) => name,
                _ => return false,
            },
            _ => return false,
        };
        let name = match (owner.as_str(), field.as_str()) {
            ("EventTarget", "files") => "files",
            ("DataTransfer", "files") => "dataTransfer.files",
            ("TouchEvent", "touchesCount") => "touchesCount",
            ("FocusEvent", "isFocused") => "isFocused",
            _ => return false,
        };
        self.expression(object);
        let object = taken(object);
        *expr = helper(
            "browser_field",
            vec![object, text(name, expr.span)],
            expr.span,
        );
        true
    }

    fn expression(&self, expr: &mut Expr) {
        if self.browser_field(expr) {
            return;
        }
        self.inspect(expr);
        let span = expr.span;
        let ty = self.types.of(expr).cloned();
        match &mut expr.kind {
            ExprKind::Ident(_) if self.types.settled_results.contains(&span) => {
                *expr = helper("outcome", vec![taken(expr)], span);
                return;
            }
            ExprKind::Is { expr: value, ty } => {
                let description = self.type_description(value, ty, span);
                self.expression(value);
                *expr = helper("is", vec![taken(value), description], span);
                return;
            }
            ExprKind::BinOp { op, left, right }
                if matches!(op, BinOp::Eq | BinOp::Neq)
                    && let Some(test) = self.type_name_test(left, right, span) =>
            {
                *expr = if *op == BinOp::Eq {
                    test
                } else {
                    Expr {
                        kind: ExprKind::Not(Box::new(test)),
                        span,
                    }
                };
                return;
            }
            ExprKind::BinOp { op, left, right } => {
                let operand = self.types.of(left).cloned();
                if matches!(op, BinOp::And | BinOp::Or) {
                    self.condition(left);
                    self.condition(right);
                    return;
                }
                self.expression(left);
                self.expression(right);
                let operand = match (&operand, &ty) {
                    (Some(Type::I32), Some(settled))
                        if is_integer(settled) || is_float(settled) =>
                    {
                        Some(settled.clone())
                    }
                    (operand, _) => operand.clone(),
                };
                if let Some(operand) = operand
                    && let Some(name) = operator_helper(op, &operand)
                {
                    let args = operator_arguments(name, &operand, taken(left), taken(right), span);
                    *expr = helper(name, args, span);
                }
                return;
            }
            ExprKind::ChainedComparison { terms, .. } => {
                for term in terms {
                    self.expression(term);
                }
                return;
            }
            ExprKind::BitNot(inner) => {
                let operand = self.types.of(inner).cloned();
                self.expression(inner);
                if let Some(operand) = operand
                    && is_integer(&operand)
                    && !fits_signed_bits(&operand)
                {
                    let name = text(&operand.to_string(), span);
                    *expr = helper("bits_not", vec![taken(inner), name], span);
                }
                return;
            }
            ExprKind::In { key, object } => {
                let names = self.field_names(object);
                self.expression(key);
                self.expression(object);
                *expr = match names {
                    Some(names) => Expr {
                        kind: ExprKind::MethodCall {
                            object: Box::new(names_literal(&names, span)),
                            method: "includes".to_string(),
                            method_span: span,
                            type_args: Vec::new(),
                            args: vec![taken(key)],
                        },
                        span,
                    },
                    None => helper("map_has", vec![taken(object), taken(key)], span),
                };
                return;
            }
            ExprKind::RegexLit { pattern, flags } => {
                let source = text(&format!("/{pattern}/{flags}"), span);
                if let Ok((pattern, flags)) = web_regex::translate(pattern, flags) {
                    let args = vec![text(&pattern, span), text(&flags, span), source];
                    *expr = helper("regex", args, span);
                }
                return;
            }
            ExprKind::PrefixIncr(place)
            | ExprKind::PrefixDecr(place)
            | ExprKind::PostfixIncr(place)
            | ExprKind::PostfixDecr(place)
                if matches!(place.kind, ExprKind::IndexAccess { .. }) =>
            {
                let ExprKind::IndexAccess { object, index } = &mut place.kind else {
                    return;
                };
                self.expression(object);
                self.expression(index);
                let (object, index) = (taken(object), taken(index));
                let flag = |set: bool| Expr {
                    kind: ExprKind::BoolLit(set),
                    span,
                };
                let decreases = matches!(
                    expr.kind,
                    ExprKind::PrefixDecr(_) | ExprKind::PostfixDecr(_)
                );
                let answers_before = matches!(
                    expr.kind,
                    ExprKind::PostfixIncr(_) | ExprKind::PostfixDecr(_)
                );
                let args = vec![object, index, flag(decreases), flag(answers_before)];
                *expr = helper("step_index", args, span);
                return;
            }
            ExprKind::Not(inner) => {
                self.condition(inner);
                return;
            }
            ExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                self.condition(cond);
                self.expression(then_expr);
                self.expression(else_expr);
                return;
            }
            ExprKind::If {
                cond,
                then_block,
                else_block,
            } => {
                self.condition(cond);
                self.statements(then_block);
                if let Some(block) = else_block {
                    self.statements(block);
                }
                return;
            }
            ExprKind::Loop { body } => {
                self.statements(body);
                return;
            }
            ExprKind::ArrowFn { params, body, .. } => {
                self.function(params, body);
                return;
            }
            ExprKind::Typeof(inner) => {
                if let Some(answer) = self.type_name(inner, span) {
                    *expr = answer;
                }
                return;
            }
            ExprKind::JsxElement(element) => {
                self.jsx_element(element);
                return;
            }
            ExprKind::JsxFragment(fragment) => {
                self.jsx_children(&mut fragment.children);
                return;
            }
            ExprKind::MethodCall { .. } | ExprKind::OptionalMethodCall { .. } => {
                self.method_call(expr, ty.as_ref());
                return;
            }
            _ => {}
        }

        let object_type = match expr.kind() {
            ExprKind::FieldAccess { object, .. }
            | ExprKind::OptionalFieldAccess { object, .. }
            | ExprKind::IndexAccess { object, .. } => self.types.of(object).cloned(),
            ExprKind::TypeAssert { value, .. } => self.types.of(value).cloned(),
            ExprKind::TemplateLit(_) | ExprKind::FnCall { .. } => None,
            _ => None,
        };
        let shown = match expr.kind() {
            ExprKind::TemplateLit(parts) => parts
                .iter()
                .filter_map(|part| match part {
                    TemplatePart::Expr(value, _) => Some(self.types.of(value).cloned()),
                    TemplatePart::Text(_) => None,
                })
                .collect(),
            ExprKind::FnCall { args, .. } => {
                args.iter().map(|arg| self.types.of(arg).cloned()).collect()
            }
            _ => Vec::new(),
        };
        crate::ctfe::visit_expr_children_mut(expr, &mut |child| self.expression(child));
        match &mut expr.kind {
            ExprKind::NewMap { initial, .. } => {
                let entries = initial.take().map(|initial| *initial);
                *expr = helper("map_new", entries.into_iter().collect(), span);
            }
            ExprKind::NewSet { initial, .. } => {
                let values = initial.take().map(|initial| *initial);
                *expr = helper("set_new", values.into_iter().collect(), span);
            }
            ExprKind::ArrayRepeat { value, count } => {
                *expr = helper("repeat", vec![taken(value), taken(count)], span);
            }
            ExprKind::Range {
                start,
                end,
                inclusive,
            } => {
                let inclusive = Expr {
                    kind: ExprKind::BoolLit(*inclusive),
                    span,
                };
                *expr = helper("range", vec![taken(start), taken(end), inclusive], span);
            }
            ExprKind::Try(inner) => {
                *expr = helper("try", vec![taken(inner)], span);
            }
            ExprKind::ObjectLit(fields) if matches!(ty, Some(Type::Map(..))) => {
                let entries = fields
                    .drain(..)
                    .map(|(key, value)| Expr {
                        span: value.span,
                        kind: ExprKind::ArrayLit(vec![text(&key, value.span), value]),
                    })
                    .collect();
                let entries = Expr {
                    kind: ExprKind::ArrayLit(entries),
                    span,
                };
                *expr = helper("map_new", vec![entries], span);
            }
            ExprKind::FieldAccess { object, field } if field == "length" => {
                if matches!(object_type, Some(Type::Str)) {
                    let object = taken(object);
                    *expr = helper("str_length", vec![object], span);
                }
            }
            ExprKind::FieldAccess { object, field }
                if field == "size" && matches!(object_type, Some(Type::Map(..))) =>
            {
                *expr = helper("map_size", vec![taken(object)], span);
            }
            ExprKind::IndexAccess { object, index } => {
                let name = match object_type {
                    Some(Type::Array(_) | Type::Tuple(_)) => "index",
                    Some(Type::Map(..)) => "map_get",
                    _ => return,
                };
                let copies = name == "map_get" && ty.as_ref().is_some_and(|ty| self.is_shared(ty));
                let args = vec![taken(object), taken(index)];
                *expr = helper(name, args, span);
                if copies {
                    *expr = helper("copy", vec![taken(expr)], span);
                }
            }
            ExprKind::TypeAssert { value, ty: target } => {
                let target = transparent(target);
                let converts = object_type.as_ref().is_some_and(|source| {
                    source != target
                        && (is_integer(source) || is_float(source) || *source == Type::Char)
                });
                if converts && (is_integer(target) || matches!(target, Type::Char | Type::F32)) {
                    let name = text(&target.to_string(), span);
                    *expr = helper("cast", vec![taken(value), name], span);
                }
            }
            ExprKind::TemplateLit(parts) => {
                let mut shown = shown.into_iter();
                for part in parts {
                    if let TemplatePart::Expr(value, _) = part
                        && let Some(Some(ty)) = shown.next()
                    {
                        self.show(value, &ty);
                    }
                }
            }
            ExprKind::FnCall { callee, args, .. } => {
                let Some(name) = ambient_function(callee) else {
                    return;
                };
                if name.starts_with("print") || name == "string" {
                    for (argument, ty) in args.iter_mut().zip(shown) {
                        if let Some(ty) = ty {
                            self.show(argument, &ty);
                        }
                    }
                }
                *callee = format!("{HELPER_PREFIX}{name}");
            }
            _ => {}
        }
    }

    /// Writes a value the way the native target prints it, for the types whose
    /// JavaScript text differs.
    fn show(&self, value: &mut Expr, ty: &Type) {
        if matches!(
            transparent(ty),
            Type::F32
                | Type::F64
                | Type::Array(_)
                | Type::Tuple(_)
                | Type::Optional(_)
                | Type::Object(_)
                | Type::Union(_)
                | Type::Regex
        ) || matches!(transparent(ty), Type::Named(name)
            if self.types.interfaces.contains_key(name))
        {
            let span = value.span;
            let shape = self.shape(ty, &mut Vec::new());
            if shape.contains(MIXED_NUMBERS) {
                self.refuse_mixed_numbers(ty, span);
            }
            let shape = text(&shape, span);
            *value = helper("show", vec![taken(value), shape], span);
        }
    }

    /// The part of a type that changes how its value is written. The notation
    /// is described in `language.js`, which reads it.
    fn shape(&self, ty: &Type, open: &mut Vec<String>) -> String {
        let (name, fields) = match transparent(ty) {
            ty if is_float(ty) => return "f".to_string(),
            Type::Char => return "c".to_string(),
            Type::Str => return "s".to_string(),
            Type::Regex => return "r".to_string(),
            Type::Array(element) => return format!("[{}", self.shape(element, open)),
            Type::Optional(inner) => return format!("o{}", self.shape(inner, open)),
            Type::Map(_, value) => return format!("M{}", self.shape(value, open)),
            Type::Union(variants) => {
                let integer = variants.iter().any(|ty| is_integer(transparent(ty)));
                let float = variants.iter().any(|ty| is_float(transparent(ty)));
                let variants = variants
                    .iter()
                    .map(|variant| self.shape(variant, open))
                    .collect::<Vec<_>>();
                let mixed = if integer && float { MIXED_NUMBERS } else { "" };
                return format!("|({}){mixed}", variants.join(","));
            }
            Type::Tuple(elements) => {
                let elements = elements
                    .iter()
                    .map(|element| self.shape(element, open))
                    .collect::<Vec<_>>();
                return format!("({})", elements.join(","));
            }
            Type::Object(fields) => (String::new(), fields),
            Type::Named(name) => match self.types.interfaces.get(name) {
                Some(fields) => (name.clone(), fields),
                None => return "?".to_string(),
            },
            _ => return "?".to_string(),
        };
        if !name.is_empty()
            && let Some(level) = open.iter().rev().position(|outer| *outer == name)
        {
            return format!("^{}", level + 1);
        }
        open.push(name);
        let fields = fields
            .iter()
            .map(|field| {
                let shape = self.shape(&field.ty, open);
                let absent = field.optional && !matches!(field.ty, Type::Optional(_));
                format!("{}:{}{shape}", field.name, if absent { "o" } else { "" })
            })
            .collect::<Vec<_>>();
        open.pop();
        format!("{{{}}}", fields.join(","))
    }

    fn method_call(&self, expr: &mut Expr, ty: Option<&Type>) {
        let span = expr.span;
        let optional = matches!(expr.kind, ExprKind::OptionalMethodCall { .. });
        let (ExprKind::MethodCall {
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
        }) = &mut expr.kind
        else {
            return;
        };
        if matches!(object.kind(), ExprKind::Ident(name) if matches!(name.as_str(), "console" | "Promise" | "process"))
        {
            let prints = matches!(object.kind(), ExprKind::Ident(name) if name == "console");
            for arg in args {
                let ty = self.types.of(arg).cloned();
                self.expression(arg);
                if prints && let Some(ty) = ty {
                    self.show(arg, &ty);
                }
            }
            return;
        }
        let call_span = span;
        let extension = self.types.extensions.get(&call_span).cloned();
        let receiver = self.types.of(object).map(|ty| match ty {
            Type::Optional(inner) if optional => transparent(inner).clone(),
            ty => ty.clone(),
        });
        let in_map = receiver
            .as_ref()
            .is_some_and(|receiver| matches!(receiver, Type::Map(..) | Type::Set(_)));
        let shape = receiver
            .as_ref()
            .filter(|_| matches!(method.as_str(), "toJson" | "toString"))
            .map(|receiver| self.shape(receiver, &mut Vec::new()));
        let home = receiver.as_ref().map_or(MethodHome::Shared, |receiver| {
            method_home(receiver, method, args, self.types)
        });
        self.expression(object);
        for arg in args.iter_mut() {
            if matches!(
                method.as_str(),
                "push" | "unshift" | "fill" | "with" | "set" | "add" | "getOrInsert"
            ) && extension.is_none()
            {
                // A map copies what it receives, even a binding, which the
                // program may go on using.
                let binding = in_map
                    && matches!(arg.kind(), ExprKind::Ident(_))
                    && self.types.of(arg).is_some_and(|ty| self.is_shared(ty));
                self.stored(arg, true);
                if binding {
                    *arg = helper("copy", vec![taken(arg)], arg.span);
                }
            } else {
                self.stored(arg, false);
            }
            if extension.is_none()
                && let Some(name) = self.types.element_names.get(&arg.span)
            {
                let span = arg.span;
                *arg = arrow(Some(name), taken(arg), span);
            }
        }
        if extension.is_none() && !matches!(home, MethodHome::Helper(_)) {
            return;
        }
        let object = taken(object);
        let mut arguments = std::mem::take(args);
        if extension.is_none() {
            match &home {
                MethodHome::Helper(name) if name == "data_toJson" || name == "data_toString" => {
                    arguments.insert(0, text(&shape.unwrap_or_default(), span));
                }
                MethodHome::Helper(name) if name == "map_getOrInsert" => {
                    if let Some(fallback) = arguments.get_mut(1) {
                        *fallback = arrow(None, taken(fallback), span);
                    }
                }
                _ => {}
            }
        }
        let copies =
            in_map && method != "set" && method != "add" && ty.is_some_and(|ty| self.is_shared(ty));
        let method = std::mem::take(method);
        let call = |receiver: Expr| {
            let mut all = vec![receiver];
            all.extend(arguments);
            match (extension, home) {
                (Some(owner), _) => Expr {
                    kind: ExprKind::MethodCall {
                        object: Box::new(Expr {
                            kind: ExprKind::Ident(owner),
                            span,
                        }),
                        method,
                        method_span: span,
                        type_args: Vec::new(),
                        args: all,
                    },
                    span,
                },
                (None, MethodHome::Helper(name)) => helper(&name, all, span),
                (None, _) => unreachable!("shared methods return above"),
            }
        };
        *expr = if optional {
            let body = call(Expr {
                kind: ExprKind::Ident(OPTIONAL_VALUE.to_string()),
                span,
            });
            helper(
                "optional",
                vec![object, arrow(Some(OPTIONAL_VALUE), body, span)],
                span,
            )
        } else {
            call(object)
        };
        if copies {
            *expr = helper("copy", vec![taken(expr)], span);
        }
    }

    fn jsx_element(&self, element: &mut JsxElement) {
        for attribute in &mut element.attributes {
            if let Some(JsxAttributeValue::Expr(value)) = &mut attribute.value {
                self.expression(value);
            }
        }
        self.jsx_children(&mut element.children);
    }

    fn jsx_children(&self, children: &mut [JsxChild]) {
        for child in children {
            match child {
                JsxChild::Element(element) => self.jsx_element(element),
                JsxChild::Fragment(fragment) => self.jsx_children(&mut fragment.children),
                JsxChild::Expr(value) => self.expression(value),
                JsxChild::Text(_) => {}
            }
        }
    }
}

fn is_float(ty: &Type) -> bool {
    matches!(ty, Type::F32 | Type::F64)
}

fn names_literal(names: &[String], span: Span) -> Expr {
    Expr {
        kind: ExprKind::ArrayLit(names.iter().map(|name| text(name, span)).collect()),
        span,
    }
}

fn arrow(param: Option<&str>, body: Expr, span: Span) -> Expr {
    Expr {
        kind: ExprKind::ArrowFn {
            is_async: false,
            type_params: Vec::new(),
            params: param
                .map(|name| Param {
                    decorators: Vec::new(),
                    pattern: ParamPattern::Name(name.to_string()),
                    ty: Type::Infer,
                    mutable: false,
                    optional: false,
                    default_value: None,
                    rest: false,
                    span,
                })
                .into_iter()
                .collect(),
            ret_type: Type::Infer,
            throws: Vec::new(),
            body: vec![Stmt {
                kind: StmtKind::Return(Some(body)),
                span,
            }],
        },
        span,
    }
}

/// The runtime function an operator needs for operands of this type, when
/// JavaScript's own operator gives another answer.
fn operator_helper(op: &BinOp, operand: &Type) -> Option<&'static str> {
    match op {
        BinOp::Div if is_integer(operand) => Some("int_div"),
        BinOp::Mod if is_integer(operand) => Some("int_rem"),
        BinOp::Shl | BinOp::Shr | BinOp::UShr | BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor
            if is_integer(operand)
                && (!fits_signed_bits(operand)
                    || matches!((op, operand), (BinOp::Shl, Type::I8 | Type::I16))) =>
        {
            Some(match op {
                BinOp::Shl => "bits_shl",
                BinOp::Shr => "bits_shr",
                BinOp::UShr => "bits_ushr",
                BinOp::BitAnd => "bits_and",
                BinOp::BitOr => "bits_or",
                _ => "bits_xor",
            })
        }
        _ => None,
    }
}

fn operator_arguments(
    name: &str,
    operand: &Type,
    left: Expr,
    right: Expr,
    span: Span,
) -> Vec<Expr> {
    let mut args = vec![left, right];
    if name.starts_with("bits_") {
        args.push(text(&operand.to_string(), span));
    }
    args
}

fn combined_assignment(
    op: &AssignOp,
    target: &Type,
    current: Expr,
    value: &mut Expr,
) -> Option<Expr> {
    let op = match op {
        AssignOp::DivAssign => BinOp::Div,
        AssignOp::ModAssign => BinOp::Mod,
        AssignOp::BitAndAssign => BinOp::BitAnd,
        AssignOp::BitOrAssign => BinOp::BitOr,
        AssignOp::BitXorAssign => BinOp::BitXor,
        AssignOp::ShlAssign => BinOp::Shl,
        AssignOp::ShrAssign => BinOp::Shr,
        AssignOp::UShrAssign => BinOp::UShr,
        _ => return None,
    };
    let name = operator_helper(&op, target)?;
    let span = value.span;
    Some(helper(
        name,
        operator_arguments(name, target, current, taken(value), span),
        span,
    ))
}

/// The operator of a compound assignment JavaScript runs as it is.
fn plain_operator(op: &AssignOp) -> Option<BinOp> {
    Some(match op {
        AssignOp::AddAssign => BinOp::Add,
        AssignOp::SubAssign => BinOp::Sub,
        AssignOp::MulAssign => BinOp::Mul,
        AssignOp::DivAssign => BinOp::Div,
        AssignOp::ModAssign => BinOp::Mod,
        AssignOp::PowAssign => BinOp::Pow,
        AssignOp::AndAssign => BinOp::And,
        AssignOp::OrAssign => BinOp::Or,
        AssignOp::NullCoalesceAssign => BinOp::NullCoalesce,
        AssignOp::BitAndAssign => BinOp::BitAnd,
        AssignOp::BitOrAssign => BinOp::BitOr,
        AssignOp::BitXorAssign => BinOp::BitXor,
        AssignOp::ShlAssign => BinOp::Shl,
        AssignOp::ShrAssign => BinOp::Shr,
        AssignOp::UShrAssign => BinOp::UShr,
        AssignOp::Assign => return None,
    })
}

/// Functions every program has without an import, by the name the runtime gives
/// them.
fn ambient_function(callee: &str) -> Option<&'static str> {
    Some(match callee {
        "print" => "print",
        "printError" => "print_error",
        "printWarn" => "print_warn",
        "printRaw" => "print_raw",
        "printCR" => "print_cr",
        "String" => "string",
        "Number" | "parseFloat" => "parse_float",
        "parseInt" => "parse_int",
        "isNaN" => "is_nan",
        "panic" => "panic",
        "assert" => "assert",
        "assertEqual" => "assert_equal",
        _ => return None,
    })
}

/// Whether `code` reports a suspension native code cannot lower yet. A browser
/// suspends anywhere and keeps every value alive on its own.
pub fn only_limits_native_code(code: &str) -> bool {
    matches!(
        code,
        "E3002" | "E3007" | "E3010" | "E3085" | "E3086" | "E3087" | "E3088"
    )
}

#[cfg(test)]
#[path = "../../tests/unit/web_target.rs"]
mod tests;
