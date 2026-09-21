use crate::ast::ExprKind;
use crate::ast::{
    contains_outer_topic, desugar_pipeline, resolve_enum, AssignOp, BehaviorInterfaceInfo, BinOp,
    EnumPayload, Expr, Field, FloatLiteral, FormatSpec, Item, MatchPattern, OnFail, OnFailHandler,
    Param, ParamPattern, Program, ResolvedEnum, Stmt, TemplatePart, Type, ValidatorDecorator,
};
use crate::ast::{DeferKind, StmtKind};
use crate::async_types::{
    owned_copy_array_frame_method, owned_string_array_frame_method, owned_string_frame_method,
    static_string_array_frame_literal,
};
use crate::borrow_checker::closure_capture_names;
use crate::span::Span;
use crate::type_resolve::{project_object_fields, ObjectProjectionMode};
use crate::validators::{
    regex_runtime_pattern_with_context, validate_decorator, validate_decorator_set,
    validate_literal_value, validator_display, ValidatorDiagnosticSeverity,
};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

#[path = "async_checks/async_checks.rs"]
mod async_checks;
#[path = "calls/calls.rs"]
mod calls;
#[path = "expressions/expressions.rs"]
mod expressions;
#[path = "http/http.rs"]
mod http;
#[path = "methods/methods.rs"]
mod methods;
#[path = "statements/statements.rs"]
mod statements;
#[path = "validators/validators.rs"]
mod validators;

#[path = "count/count.rs"]
mod count;
#[path = "functional_arrays/functional_arrays.rs"]
mod functional_arrays;

use functional_arrays::is_functional_array_method;

pub use functional_arrays::is_functional_array_method as is_functional_array_method_surface;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckSeverity {
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckDiagnostic {
    pub code: &'static str,
    pub severity: CheckSeverity,
    pub message: String,
    /// Where the diagnostic belongs, taken from the AST node that produced it.
    ///
    /// This is the anchor `analysis.rs` publishes when it is present. `subject`
    /// below is the mechanism it replaces: a textual name that has to be found
    /// again in the token stream, which cannot tell two mentions of the same name
    /// apart and so lands on the last one. Every diagnostic migrated to a span
    /// stops depending on that search; `subject` stays only for the ones not
    /// migrated yet, and goes away with the last of them.
    pub span: Option<Span>,
    pub subject: Option<String>,
    /// Concrete `help:` lines for this diagnostic, when the checker knows a
    /// correction the generic per-code help cannot express, the name of the
    /// interface to annotate with, for one. Empty means the generic help
    /// applies. A Quick Fix reads these rather than re-deriving the answer.
    pub help: Vec<String>,
    pub prefer_declaration: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InferredExpression {
    pub ordinal: u32,
    pub ty: String,
}

#[derive(Debug, Clone, Default)]
pub struct CheckResult {
    pub diagnostics: Vec<CheckDiagnostic>,
    pub expressions: Vec<InferredExpression>,
    pub contextual_parameters: Vec<InferredParameter>,
    pub onfail_bindings: Vec<InferredOnFailBinding>,
    pub resolved_symbols: HashMap<String, Type>,
}

#[derive(Clone, Copy)]
pub struct ImportedProgramSymbols<'a> {
    pub types: &'a HashMap<String, Type>,
    pub interfaces: &'a HashMap<String, Vec<Field>>,
    pub behaviors: &'a HashMap<String, BehaviorInterfaceInfo>,
    pub type_aliases: &'a HashMap<String, Type>,
    pub enums: &'a HashMap<String, ResolvedEnum>,
    pub throws: &'a HashMap<String, Vec<Type>>,
    /// Interfaces reached through imported interfaces' fields; see
    /// `AnalyzeContext::reachable_interfaces`.
    pub reachable_interfaces: &'a HashMap<String, Vec<Field>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InferredParameter {
    pub name: String,
    pub ty: Type,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InferredOnFailBinding {
    pub name: String,
    pub ty: Type,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
enum ValueType {
    Known(Type),
    IntegerLiteral,
    NegativeIntegerLiteral,
    UnsignedIntegerLiteral,
    FloatLiteral,
    Null,
    Unknown,
    Error,
    Object(Vec<(String, ValueType)>),
    Array(Vec<ValueType>),
    Union(Vec<ValueType>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ObjectBindingInference {
    Unique(String),
    Ambiguous(Vec<String>),
    None,
}

#[derive(Debug, Clone, Default)]
struct HttpRouteContract {
    request_fields: Vec<Field>,
    responses: Vec<(u16, Type)>,
    params_schema: Option<String>,
}

#[derive(Debug, Clone)]
struct FunctionBodyMetadata {
    params: Vec<Param>,
    body: Vec<Stmt>,
}

#[derive(Debug, Clone)]
struct ExtensionMethod {
    owner: String,
    target: Type,
    name: String,
    params: Vec<Param>,
    ret_type: Type,
}

#[derive(Debug, Clone)]
struct StaticProjectionKey {
    name: String,
    span: Span,
}

fn specialize_extension_receiver(params: &[Param], target: &Type) -> Vec<Param> {
    let mut params = params.to_vec();
    if let Some(receiver) = params.first_mut() {
        if matches!(receiver.ty, Type::Infer) {
            receiver.ty = target.clone();
        }
    }
    params
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct HttpReplyFlowPath {
    sent: bool,
    streamed: bool,
    open: bool,
}

#[derive(Debug, Clone)]
struct DiscriminantNarrowing {
    name: String,
    field: String,
    literal: Expr,
    matches_in_then: bool,
}

#[derive(Debug, Clone)]
struct ResultNarrowing {
    name: String,
    success_in_then: bool,
}

#[derive(Debug, Clone, Default)]
struct ValidatorFacts {
    numeric_min: Option<f64>,
    numeric_max: Option<f64>,
    length_min: Option<i64>,
    length_max: Option<i64>,
    allowed_literals: Option<Vec<Expr>>,
    disallowed_literals: Vec<Expr>,
    non_null: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FactCondition {
    AlwaysTrue,
    AlwaysFalse,
}

impl ValidatorFacts {
    fn is_empty(&self) -> bool {
        self.numeric_min.is_none()
            && self.numeric_max.is_none()
            && self.length_min.is_none()
            && self.length_max.is_none()
            && self.allowed_literals.is_none()
            && self.disallowed_literals.is_empty()
            && !self.non_null
    }
}

impl ValueType {
    fn display(&self) -> String {
        match self {
            Self::Known(ty) => ty.to_string(),
            Self::IntegerLiteral => "integer literal".to_string(),
            Self::NegativeIntegerLiteral => "negative integer literal".to_string(),
            Self::UnsignedIntegerLiteral => "unsigned integer literal".to_string(),
            Self::FloatLiteral => "float literal".to_string(),
            Self::Null => "null".to_string(),
            Self::Unknown => "unknown".to_string(),
            Self::Error => "<error>".to_string(),
            Self::Object(_) => "object".to_string(),
            Self::Array(values) => values.first().map_or_else(
                || "never[]".to_string(),
                |value| format!("{}[]", value.display()),
            ),
            Self::Union(variants) => variants
                .iter()
                .rev()
                .map(|v| v.display())
                .collect::<Vec<_>>()
                .join(" | "),
        }
    }

    fn known(ty: &Type) -> Self {
        Self::Known(ty.clone())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SymbolKind {
    Variable,
    Parameter,
    Function,
    Import,
}

#[derive(Debug, Clone)]
struct Symbol {
    ty: ValueType,
    mutable: bool,
    kind: SymbolKind,
    used: bool,
    /// Statically known element count, set when the binding is initialized from
    /// an array literal and never mutated. Enables constant out-of-bounds index
    /// detection at compile time. `None` once the length is unknown or unstable.
    array_len: Option<usize>,
}

/// A construct that a `break`/`continue` could refer to. Loops are valid targets
/// for both, `switch` is a valid `break` target, and `match` accepts neither.
#[derive(Clone, PartialEq)]
enum ControlContext {
    Loop,
    Switch,
    /// A `loop` expression body, which accepts `break <value>` to produce the
    /// loop's value. The slot accumulates the unified type of every value
    /// break in the body; `None` means no value break has been seen yet.
    LoopExpr {
        value_type: Rc<RefCell<Option<Type>>>,
    },
    /// A non-breakable branch, named for diagnostics.
    Branch(&'static str),
}

#[derive(Debug, Clone)]
struct FinalizerContext {
    kind: DeferKind,
    keyword_span: Span,
    captures: HashSet<String>,
}

#[derive(Debug, Clone)]
struct FinalizerRegistration {
    kind: DeferKind,
    keyword_span: Span,
    captures: HashSet<String>,
}

pub struct TypeChecker {
    /// The closure declarations whose value never leaves the function that
    /// declared it. Those capture by reference, so a write from inside one
    /// reaches the binding outside; every other closure copies, and a write to
    /// a copy is discarded, which is what the check below reports.
    confined_closures: crate::escape_analysis::ConfinedClosures,
    /// The item currently being visited by one of the declaration passes, which
    /// run before any statement is checked. It is the base anchor for a diagnostic
    /// raised there (a duplicate interface, for one) where the span stack below
    /// is still empty.
    item_span: Option<Span>,
    /// The AST node currently being checked, innermost last.
    ///
    /// Every diagnostic raised while checking a node anchors on that node. This
    /// is what replaces re-finding a name in the token stream: two mentions of
    /// the same symbol are different nodes with different spans, so an error can
    /// no longer land on the wrong one. A call site with a more precise anchor
    /// still passes it explicitly through `error_at`.
    span_stack: Vec<Span>,
    scopes: Vec<HashMap<String, Symbol>>,
    /// Integer constants visible in each lexical scope. This deliberately
    /// tracks values separately from types: a `const index = 1` has type `i32`,
    /// but its value can still make a control-flow edge unconditional.
    constant_integers: Vec<HashMap<String, Option<i128>>>,
    /// Field paths an enclosing condition proved present, mirroring `scopes`.
    ///
    /// Narrowing a binding replaces its symbol, which a path has none of:
    /// `request.query.name` is not a name the scope holds. Recording the path
    /// instead is what lets `if (request.query.name)` give the body a `string`
    /// where the schema declares `string?`.
    narrowed_paths: Vec<HashSet<String>>,
    /// How many function bodies deep each binding was declared, mirroring
    /// `scopes`. Closure conversion can only reach one function outwards, so a
    /// capture has to know how far up its binding lives.
    declaration_depths: Vec<HashMap<String, usize>>,
    /// Local import name to the symbol it resolves to, so a check on a native
    /// function keys on the target rather than on whatever alias was written.
    import_targets: HashMap<String, String>,
    /// Whether the program being checked is the entry module.
    entry_point: bool,
    /// Set by `check_entry_point` when `main`'s return type is omitted
    /// (`Type::Infer`): the annotation alone can't say yet whether it will
    /// resolve to `void`/`Promise<void>`, so the check is deferred until
    /// `main`'s body has actually been inferred. Holds `(is_async, span)`.
    pending_entry_point_return_check: Option<(bool, Span)>,
    /// Namespace prefixes (`import * as m`) whose member list is not known,
    /// because this file is being checked on its own without module
    /// resolution. A member under such a prefix cannot be proven missing, so
    /// it must not be reported, an editor would flag valid code.
    unresolved_namespaces: Vec<String>,
    validator_facts: Vec<HashMap<String, ValidatorFacts>>,
    /// The type a `for` counter should be declared with, parked here by the
    /// `for` arm for the initializer that is about to be checked. See
    /// [`TypeChecker::for_index_hint`].
    for_index_hint: Option<Type>,
    diagnostics: Vec<CheckDiagnostic>,
    expected_return: Option<Type>,
    inferred_returns: Vec<Vec<ValueType>>,
    expressions: Vec<InferredExpression>,
    contextual_parameters: Vec<InferredParameter>,
    onfail_bindings: Vec<InferredOnFailBinding>,
    interfaces: HashMap<String, Vec<crate::ast::Field>>,
    /// Nominal data interfaces declared by user modules. Native interfaces and
    /// aliases do not receive automatic data methods.
    data_interfaces: HashSet<String>,
    /// Interfaces known only because an imported interface reaches them through
    /// a field: their fields resolve, but writing the name needs an import.
    reachable_only_types: HashSet<String>,
    type_aliases: HashMap<String, Type>,
    /// Generic type definitions (interfaces/aliases), for resolving generic
    /// applications and `keyof` in type positions.
    generic_defs: crate::type_resolve::GenericDefs,
    /// Active generic type-parameter constraints (`<T extends Named>`), keyed by
    /// parameter name, innermost scope last. Lets member access on a value typed
    /// as `T` resolve against the constraint's shape inside a generic body.
    type_param_constraints: Vec<HashMap<String, Type>>,
    /// Every generic type-parameter name in scope, innermost last, including
    /// the unconstrained ones, which `type_param_constraints` does not hold.
    /// A `T` is a type that exists, so a name check must see it.
    type_param_names: Vec<HashSet<String>>,
    enums: HashMap<String, ResolvedEnum>,
    fn_param_metadata: HashMap<String, Vec<Param>>,
    fn_body_metadata: HashMap<String, FunctionBodyMetadata>,
    extension_methods: Vec<ExtensionMethod>,
    behavior_targets: HashMap<String, Vec<Type>>,
    fn_throws: HashMap<String, Vec<Type>>,
    /// The functions declared `async`.
    ///
    /// An `async` function that throws does not throw at its call site: the
    /// effect becomes a rejection of the promise it returns, and the rejection
    /// reaches a `catch` through the awaiting path, which works. Only a
    /// synchronous callee takes the jump path.
    async_fns: std::collections::HashSet<String>,
    current_throws: Vec<Vec<Type>>,
    /// Enclosing loops and branch constructs, innermost last, so `break` and
    /// `continue` can be validated against the construct they would target.
    control_stack: Vec<ControlContext>,
    /// Stack of catch clause types for nested try/catch blocks.
    try_catch_type: Vec<Type>,
    /// The span of the expression a surrounding `await` is applied to.
    ///
    /// An effect from the awaited call itself arrives as a rejected promise,
    /// which the suspending `try` does handle. Only an effect thrown from a
    /// synchronous position takes the jump path that has no target, so the two
    /// have to be told apart, and being lexically under an `await` is not
    /// enough: in `await g(bad())`, `bad()` runs and can throw before anything
    /// suspends.
    awaited_operand: Option<Span>,
    /// For each open `try`, whether its body suspends.
    ///
    /// A `try` whose body contains an `await` is lowered as a state machine,
    /// and the generated code does not install a jump target for the
    /// synchronous stretches between suspensions. A `throw` from those
    /// stretches therefore walks past the `catch` that is written right there.
    /// Tracked here so the compiler can refuse such a program instead of
    /// building one whose `catch` never runs.
    try_body_suspends: Vec<bool>,
    /// Whether the `catch` of the enclosing `try` contains an `await`.
    try_catch_suspends: Vec<bool>,
    /// Whether the `finally` of each open `try` contains an `await`.
    try_finally_suspends: Vec<bool>,
    /// Every open `catch (error)` binding with the function depth it belongs
    /// to. `is` on an `Error` reads the subtype such a `catch` keeps, and on
    /// any other `Error` there is nothing to read.
    error_catch_bindings: Vec<(String, usize)>,
    /// Registrations owned by each lexical scope. This mirrors `scopes`, so the
    /// checker and future lowering share the same lexical finalizer model.
    finalizer_scopes: Vec<Vec<FinalizerRegistration>>,
    /// Finalizer bodies may not redirect the control flow that caused the
    /// enclosing scope to exit. The stack also rejects `?` until cleanup-error
    /// composition has an explicit language contract.
    finalizer_contexts: Vec<FinalizerContext>,
    /// Nesting of conditionally-executed blocks (`if`/`switch`/`match`/`try` and
    /// loop bodies). Above zero, array length tracking is volatile: a mutation
    /// there may or may not run, so the length becomes unknown rather than
    /// taking an exact delta.
    branch_depth: usize,
    /// Function-body nesting. The outermost function is depth 1; anything deeper
    /// is a nested closure whose mutations of a captured array run at an unknown
    /// time, so length tracking is volatile there too.
    fn_depth: usize,
    /// The `process.env` object fields from the `.env` schema configured in
    /// tyrus.json. `None` means no `security.envFile` is configured, which makes
    /// any `process.env` access an error.
    env_fields: Option<Vec<Field>>,
    /// Pipeline topic bindings. The innermost value is used by `%`.
    topic_stack: Vec<ValueType>,
    /// Nesting of async function bodies. `await` is only legal while this is
    /// non-zero.
    async_depth: usize,
    /// Whether each currently checked function is async, innermost last.
    /// Unlike `async_depth`, this distinguishes a synchronous nested function
    /// declared inside an async function.
    async_function_stack: Vec<bool>,
    /// Names of `JoinHandle<T>` locals already consumed by a `.join()` call,
    /// one set per scope (mirrors `scopes`, pushed/popped alongside it).
    /// `JoinHandle<T>` carries no ownership-move tracking of its own, unlike
    /// every other non-`Copy` value, which `borrow_checker.rs` tracks, since
    /// that pass never learns `spawn`'s real return type (see the comment on
    /// its `.join()` handling in `check_method_call`, `ExprKind::MethodCall`),
    /// so this check lives here instead, where `spawn(...)`'s type is
    /// already fully resolved. A name reused here after being marked is
    /// `E3033`: codegen forwards `.join()`'s
    /// single `*mut TyrusPromise` reference rather than retaining a second
    /// one, so a second `.join()`/an `.abort()` afterward is a real
    /// use-after-free, not just a style issue.
    /// The value is the span of the call that consumed the name. An expression
    /// can be checked more than once, an `await` nested inside another
    /// expression is visited both while its enclosing expression is inferred
    /// and while it is checked, so recording *where* a handle was consumed is
    /// what separates the same call seen twice from two different calls.
    joined_handle_names: Vec<HashMap<String, Span>>,
    /// Names of `Promise<T>` bindings already consumed by an `await`, one map
    /// per scope, with the span of the `await` that consumed each.
    ///
    /// A `Promise<T>` is consumed exactly once, the same way a `JoinHandle<T>`
    /// is: `await` takes the runtime's single reference and releases it, so a
    /// second `await` on the same binding is a use-after-free rather than a
    /// second read of a settled value. Without this it compiled and died on
    /// SIGSEGV. The span serves the same purpose it does for handles, see
    /// `is_join_handle_consumed`.
    awaited_promise_names: Vec<HashMap<String, Span>>,
    /// Names of `MutexGuard<T>`-typed locals currently in scope, one set per
    /// nested scope, populated on `VarDecl` and consulted at every `await`
    /// (`E3034`): holding a lock guard across a suspension
    /// point is a common source of deadlock and starvation, so it is rejected
    /// outright rather than left to a runtime hang. Cleared on `pop_scope`,
    /// the same lifetime a real guard's scope-exit unlock would have.
    mutex_guard_names: Vec<HashSet<String>>,
    /// Spans of `match` statements whose arms cover every variant of the
    /// subject's type, so no value can fall through them.
    ///
    /// Exhaustiveness is a fact about types, and the return-path analysis is a
    /// walk over statements with no types in reach. Recording the answer where
    /// it is known lets that walk ask for it: a `match` over
    /// `"active" | "inactive" | "pending"` whose three arms all return does
    /// return on every path, and demanding a `_` for it contradicted the
    /// language's own documentation.
    exhaustive_matches: HashSet<Span>,
}

impl Default for TypeChecker {
    fn default() -> Self {
        Self::new()
    }
}

impl TypeChecker {
    pub fn new() -> Self {
        let interfaces = crate::async_types::error_interfaces();
        Self {
            exhaustive_matches: HashSet::new(),
            confined_closures: crate::escape_analysis::ConfinedClosures::default(),
            item_span: None,
            span_stack: Vec::new(),
            scopes: vec![HashMap::new()],
            constant_integers: vec![HashMap::new()],
            narrowed_paths: vec![HashSet::new()],
            declaration_depths: vec![HashMap::new()],
            import_targets: HashMap::new(),
            entry_point: false,
            pending_entry_point_return_check: None,
            unresolved_namespaces: Vec::new(),
            validator_facts: vec![HashMap::new()],
            for_index_hint: None,
            diagnostics: Vec::new(),
            expected_return: None,
            inferred_returns: Vec::new(),
            expressions: Vec::new(),
            contextual_parameters: Vec::new(),
            onfail_bindings: Vec::new(),
            interfaces,
            data_interfaces: HashSet::new(),
            reachable_only_types: HashSet::new(),
            type_aliases: HashMap::new(),
            generic_defs: crate::type_resolve::GenericDefs::default(),
            type_param_constraints: Vec::new(),
            type_param_names: Vec::new(),
            enums: HashMap::new(),
            fn_param_metadata: HashMap::new(),
            fn_body_metadata: HashMap::new(),
            extension_methods: Vec::new(),
            behavior_targets: HashMap::new(),
            fn_throws: HashMap::new(),
            async_fns: std::collections::HashSet::new(),
            current_throws: Vec::new(),
            control_stack: Vec::new(),
            try_catch_type: Vec::new(),
            awaited_operand: None,
            try_body_suspends: Vec::new(),
            try_catch_suspends: Vec::new(),
            try_finally_suspends: Vec::new(),
            error_catch_bindings: Vec::new(),
            finalizer_scopes: vec![Vec::new()],
            finalizer_contexts: Vec::new(),
            branch_depth: 0,
            fn_depth: 0,
            env_fields: None,
            topic_stack: Vec::new(),
            async_depth: 0,
            async_function_stack: Vec::new(),
            joined_handle_names: vec![HashMap::new()],
            awaited_promise_names: vec![HashMap::new()],
            mutex_guard_names: vec![HashSet::new()],
        }
    }

    /// Records what each imported name resolves to, for checks that must key on
    /// a native target instead of a local alias.
    pub fn set_import_targets(&mut self, targets: HashMap<String, String>) {
        self.import_targets = targets;
    }

    /// Marks this program as the entry module, which is the only place the
    /// `main` declaration rule applies.
    pub fn set_entry_point(&mut self, entry_point: bool) {
        self.entry_point = entry_point;
    }

    /// The entry module must declare `main` with a supported signature.
    ///
    /// The rule used to live in the CLI alone, so the editor showed nothing for
    /// a wrong `main` and the author only found out at build time. Checking it
    /// here means the same analysis serves the command and the Language Server,
    /// and the diagnostic gets a real range instead of a bare line on stderr.
    fn check_entry_point(&mut self, program: &Program) {
        if !self.entry_point {
            return;
        }
        let main = program.items.iter().find_map(|item| match item {
            Item::FnDecl {
                name,
                is_async,
                params,
                ret_type,
                span,
                ..
            } if name == "main" => Some((*is_async, params, ret_type, *span)),
            _ => None,
        });
        let Some((is_async, params, ret_type, span)) = main else {
            // Nothing to anchor on, so the message carries the whole answer.
            self.error(
                "E0601",
                "the entry module must declare `main`".to_string(),
                None,
            );
            if let Some(last) = self.diagnostics.last_mut() {
                last.help = vec![
                    "add `const main = (): void => { ... };`, or `const main = async (): Promise<void> => { ... };` for an async entry point"
                        .to_string(),
                ];
            }
            return;
        };
        if !params.is_empty() {
            self.error_at_with_help(
                "E0580",
                "`main` has an unsupported signature: it takes no parameters; read the command line with `process.argv`".to_string(),
                span,
                vec![
                    "write `const main = (): void => { ... };` or `const main = async (): Promise<void> => { ... };`"
                        .to_string(),
                ],
            );
            return;
        }
        // An omitted return type (`function main() { ... }`) is implicitly
        // `void`, same as any other function without an annotation, but that
        // is only known once `main`'s body has actually been inferred, which
        // hasn't happened yet at this point in the pass. Defer to
        // `check_entry_point_inferred_return`, run after the whole program
        // has been checked.
        if matches!(ret_type, Type::Infer) {
            self.pending_entry_point_return_check = Some((is_async, span));
            return;
        }
        let returns_void = matches!(ret_type, Type::Void) && !is_async;
        let returns_promise_void = is_async
            && matches!(ret_type, Type::Apply { name, args } if name == "Promise" && args.as_slice() == [Type::Void]);
        if returns_void || returns_promise_void {
            return;
        }
        self.error_at_with_help(
            "E0580",
            "`main` has an unsupported signature: it must return `void`, or `Promise<void>` when declared `async`".to_string(),
            span,
            vec![
                "write `const main = (): void => { ... };` or `const main = async (): Promise<void> => { ... };`"
                    .to_string(),
            ],
        );
    }

    /// Resolves the `main` return-type check `check_entry_point` deferred
    /// because the annotation was omitted. Run after the whole program has
    /// been checked, so `main`'s symbol carries its actually-inferred return
    /// type instead of the placeholder `Type::Infer` the AST still has.
    fn check_entry_point_inferred_return(&mut self) {
        let Some((is_async, span)) = self.pending_entry_point_return_check.take() else {
            return;
        };
        let ret = self
            .scopes
            .first()
            .and_then(|scope| match scope.get("main") {
                Some(Symbol {
                    ty: ValueType::Known(Type::Function { ret, .. }),
                    ..
                }) => Some(ret.as_ref().clone()),
                _ => None,
            });
        let returns_void = matches!(ret, Some(Type::Void)) && !is_async;
        let returns_promise_void = is_async
            && matches!(&ret, Some(Type::Apply { name, args }) if name == "Promise" && args.as_slice() == [Type::Void]);
        if returns_void || returns_promise_void {
            return;
        }
        self.error_at_with_help(
            "E0580",
            "`main` has an unsupported signature: it must return `void`, or `Promise<void>` when declared `async`".to_string(),
            span,
            vec![
                "write `const main = (): void => { ... };` or `const main = async (): Promise<void> => { ... };`"
                    .to_string(),
            ],
        );
    }

    pub fn set_env_schema(&mut self, fields: Vec<Field>) {
        self.env_fields = Some(fields);
    }

    pub fn check_program(self, program: &Program) -> Vec<CheckDiagnostic> {
        let types = HashMap::new();
        let interfaces = HashMap::new();
        let behaviors = HashMap::new();
        let type_aliases = HashMap::new();
        let enums = HashMap::new();
        let throws = HashMap::new();
        let reachable_interfaces = HashMap::new();
        self.analyze_program_with_imports(
            program,
            ImportedProgramSymbols {
                types: &types,
                interfaces: &interfaces,
                behaviors: &behaviors,
                type_aliases: &type_aliases,
                enums: &enums,
                throws: &throws,
                reachable_interfaces: &reachable_interfaces,
            },
        )
        .diagnostics
    }

    /// Checks a program whose imported value types are already resolved.
    ///
    /// Used by the integration tests, which build the import table by hand
    /// instead of going through the module loader.
    pub fn check_program_with_imports(
        self,
        program: &Program,
        imports: &HashMap<String, Type>,
    ) -> Vec<CheckDiagnostic> {
        let interfaces = HashMap::new();
        let behaviors = HashMap::new();
        let type_aliases = HashMap::new();
        let enums = HashMap::new();
        let throws = HashMap::new();
        let reachable_interfaces = HashMap::new();
        self.analyze_program_with_imports(
            program,
            ImportedProgramSymbols {
                types: imports,
                interfaces: &interfaces,
                behaviors: &behaviors,
                type_aliases: &type_aliases,
                enums: &enums,
                throws: &throws,
                reachable_interfaces: &reachable_interfaces,
            },
        )
        .diagnostics
    }

    pub fn analyze_program_with_imports(
        mut self,
        program: &Program,
        imports: ImportedProgramSymbols<'_>,
    ) -> CheckResult {
        let ImportedProgramSymbols {
            types: import_types,
            interfaces: import_interfaces,
            behaviors: import_behaviors,
            type_aliases: import_type_aliases,
            enums: import_enums,
            throws: import_throws,
            reachable_interfaces: import_reachable_interfaces,
        } = imports;
        let mut program = program.clone();
        crate::validators::resolve_membership_decorator_constants(&mut program, import_enums);
        let program = &program;
        // Answered for the whole program before any statement is checked: the
        // question is about a closure's whole enclosing function, which the
        // node-at-a-time walk below never sees.
        self.confined_closures = crate::escape_analysis::analyze_confined_closures(program);
        self.check_entry_point(program);
        self.fn_throws.extend(import_throws.clone());
        self.interfaces
            .extend(crate::builtin_interfaces::ambient_builtin_interfaces());
        self.interfaces.insert(
            "DigestStream".to_string(),
            crate::crypto::digest_stream_methods(),
        );
        for (ns_name, fields) in crate::crypto::crypto_namespace_interface_fields() {
            self.interfaces.entry(ns_name).or_insert(fields);
        }
        for (ns_name, fields) in crate::encoding::encoding_namespace_interface_fields() {
            self.interfaces.entry(ns_name).or_insert(fields);
        }
        for interface in crate::cli::option_interfaces() {
            self.interfaces
                .insert(interface.name.to_string(), interface.fields);
        }
        // A name this module declares or imports is its own; only the rest is
        // registered as reachable.
        let declared_here = program
            .items
            .iter()
            .filter_map(|item| match item {
                Item::InterfaceDecl { name, .. }
                | Item::EnumDecl { name, .. }
                | Item::TypeAlias { name, .. } => Some(name.as_str()),
                _ => None,
            })
            .collect::<HashSet<_>>();
        for (name, fields) in import_reachable_interfaces {
            if declared_here.contains(name.as_str())
                || import_interfaces.contains_key(name)
                || import_type_aliases.contains_key(name)
                || import_enums.contains_key(name)
                || self.interfaces.contains_key(name)
            {
                continue;
            }
            self.interfaces.insert(name.clone(), fields.clone());
            self.data_interfaces.insert(name.clone());
            self.reachable_only_types.insert(name.clone());
        }
        for (name, fields) in import_interfaces {
            self.interfaces
                .entry(name.clone())
                .or_insert_with(|| fields.clone());
            if !crate::builtin_interfaces::builtin_interfaces().contains_key(name) {
                self.data_interfaces.insert(name.clone());
            }
        }
        let mut behavior_targets: HashMap<String, Vec<Type>> = HashMap::new();
        for (name, behavior) in import_behaviors {
            self.interfaces.entry(name.clone()).or_default();
            behavior_targets.insert(name.clone(), behavior.targets.clone());
        }
        for (name, ty) in import_type_aliases {
            self.type_aliases
                .entry(name.clone())
                .or_insert_with(|| ty.clone());
        }
        for (name, enum_info) in import_enums {
            self.enums
                .entry(name.clone())
                .or_insert_with(|| enum_info.clone());
        }
        self.validate_native_promise_name_conflicts(program);
        self.generic_defs = crate::type_resolve::GenericDefs::collect(program);
        for (alias, ty) in import_type_aliases {
            if let Type::Named(canonical) = ty {
                self.generic_defs.register_stream_alias(alias, canonical);
            }
        }
        for item in &program.items {
            if let Item::BehaviorInterfaceDecl { name, targets, .. } = item {
                behavior_targets.insert(name.clone(), targets.clone());
                self.interfaces.entry(name.clone()).or_default();
            }
        }
        for _ in 0..program.items.len() {
            let mut changed = false;
            for (name, behavior) in import_behaviors {
                let inherited = behavior
                    .extends
                    .iter()
                    .filter_map(|supertype| {
                        let Type::Named(super_name) = supertype else {
                            return None;
                        };
                        behavior_targets.get(super_name).cloned()
                    })
                    .flatten()
                    .collect::<Vec<_>>();
                let entry = behavior_targets.entry(name.clone()).or_default();
                for target in inherited {
                    if !entry.contains(&target) {
                        entry.push(target);
                        changed = true;
                    }
                }
            }
            for item in &program.items {
                let Item::BehaviorInterfaceDecl { name, extends, .. } = item else {
                    continue;
                };
                let inherited = extends
                    .iter()
                    .filter_map(|supertype| {
                        let Type::Named(super_name) = supertype else {
                            return None;
                        };
                        behavior_targets.get(super_name).cloned()
                    })
                    .flatten()
                    .collect::<Vec<_>>();
                let entry = behavior_targets.entry(name.clone()).or_default();
                for target in inherited {
                    if !entry.contains(&target) {
                        entry.push(target);
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        self.behavior_targets = behavior_targets.clone();
        for (name, behavior) in import_behaviors {
            let targets = behavior_targets
                .get(name)
                .cloned()
                .unwrap_or_else(|| behavior.targets.clone());
            for target in targets {
                for method in behavior.methods.iter().chain(&behavior.binding_methods) {
                    if method.params.is_empty() {
                        continue;
                    }
                    let params = specialize_extension_receiver(&method.params, &target);
                    self.extension_methods.push(ExtensionMethod {
                        owner: name.clone(),
                        target: target.clone(),
                        name: method.name.clone(),
                        params,
                        ret_type: method.ret_type.clone(),
                    });
                }
            }
        }
        for item in &program.items {
            let Item::BehaviorInterfaceDecl { name, methods, .. } = item else {
                continue;
            };
            let targets = behavior_targets.get(name).cloned().unwrap_or_default();
            for target in targets {
                for method in methods {
                    if method.params.is_empty() {
                        self.error_at(
                            "E0315",
                            format!(
                                "extension method `{}` must declare its receiver as the first parameter",
                                method.name
                            ),
                            method.span,
                        );
                        continue;
                    }
                    let params = specialize_extension_receiver(&method.params, &target);
                    let receiver = &params[0].ty;
                    if !self.is_assignable(receiver, &ValueType::Known(target.clone())) {
                        self.error_at(
                            "E0308",
                            format!(
                                "receiver of extension method `{}` must accept `{target}`, found `{receiver}`",
                                method.name
                            ),
                            method.params[0].span,
                        );
                    }
                    self.extension_methods.push(ExtensionMethod {
                        owner: name.clone(),
                        target: target.clone(),
                        name: method.name.clone(),
                        params,
                        ret_type: method.ret_type.clone(),
                    });
                }
            }
        }
        for item in &program.items {
            self.item_span = Some(item.span());
            match item {
                Item::InterfaceDecl {
                    name,
                    fields,
                    type_params,
                    from_type_alias,
                    ..
                } => {
                    self.validate_field_decorators(fields);
                    // A non-generic interface is registered with its inheritance-
                    // merged fields; generic interfaces are resolved on
                    // application (they have no by-name field layout).
                    let merged = if type_params.is_empty() {
                        let mut resolve_diags = Vec::new();
                        let fields = self
                            .generic_defs
                            .interface_fields(name, &mut resolve_diags)
                            .unwrap_or_else(|| fields.clone());
                        for diagnostic in resolve_diags {
                            self.error(
                                diagnostic.code,
                                diagnostic.message,
                                diagnostic.subject.as_deref(),
                            );
                        }
                        fields
                    } else {
                        fields.clone()
                    };
                    if self.interfaces.insert(name.clone(), merged).is_some() {
                        self.error(
                            "E0428",
                            format!("interface `{name}` is declared more than once"),
                            Some(name),
                        );
                    }
                    if !from_type_alias {
                        self.data_interfaces.insert(name.clone());
                    }
                }
                Item::TypeAlias { .. } => {}
                Item::EnumDecl {
                    name,
                    repr,
                    members,
                    ..
                } => {
                    let (resolved, diagnostics) = resolve_enum(repr, members);
                    for diagnostic in diagnostics {
                        self.error(
                            diagnostic.code,
                            diagnostic.message,
                            diagnostic.member.as_deref().or(Some(name.as_str())),
                        );
                    }
                    if self.enums.insert(name.clone(), resolved).is_some() {
                        self.error(
                            "E0428",
                            format!("enum `{name}` is declared more than once"),
                            Some(name),
                        );
                    }
                    // The enum name doubles as a value namespace (`Name.Member`).
                    self.declare(
                        name,
                        Symbol {
                            ty: ValueType::Known(Type::Named(name.clone())),
                            mutable: false,
                            kind: SymbolKind::Variable,
                            used: false,
                            array_len: None,
                        },
                    );
                }
                _ => {}
            }
        }
        for import in &program.imports {
            for specifier in &import.specifiers {
                // `import * as m` binds no name of its own: the desugaring
                // replaced every `m.member` with a flat binding, so the names
                // to declare are the ones the loader registered under the
                // namespace prefix.
                if specifier.kind == crate::ast::ImportKind::Namespace {
                    let prefix =
                        crate::module_loader::namespace_member_binding(&specifier.local, "");
                    if !import_types.keys().any(|name| name.starts_with(&prefix)) {
                        self.unresolved_namespaces.push(prefix);
                    }
                }
                for local in crate::module_loader::specifier_bindings(specifier, import_types) {
                    self.declare(
                        local.as_str(),
                        Symbol {
                            ty: import_types
                                .get(local.as_str())
                                .map(ValueType::known)
                                .unwrap_or(ValueType::Unknown),
                            mutable: false,
                            kind: SymbolKind::Import,
                            used: false,
                            array_len: None,
                        },
                    );
                }
            }
        }

        // Top-level declarations are hoisted for forward references and recursion.
        for item in &program.items {
            self.item_span = Some(item.span());
            match item {
                Item::FnDecl {
                    name,
                    is_async,
                    type_params,
                    params,
                    ret_type,
                    throws,
                    body,
                    ..
                } => {
                    self.validate_param_decorators(params);
                    self.fn_param_metadata.insert(name.clone(), params.clone());
                    self.fn_body_metadata.insert(
                        name.clone(),
                        FunctionBodyMetadata {
                            params: params.clone(),
                            body: body.clone(),
                        },
                    );
                    let mut effects = throws.clone();
                    if params.iter().any(|param| !param.decorators.is_empty())
                        && !effects
                            .iter()
                            .any(|ty| ty == &Type::Named("ValidationError".to_string()))
                    {
                        effects.push(Type::Named("ValidationError".to_string()));
                    }
                    self.fn_throws.insert(name.clone(), effects);
                    if *is_async {
                        self.async_fns.insert(name.clone());
                    }
                    let parameter_types = params.iter().map(|param| param.ty.clone()).collect();
                    let symbol_return = if *is_async && matches!(ret_type, Type::Infer) {
                        promise_of(Type::Infer)
                    } else {
                        ret_type.clone()
                    };
                    let ty = if type_params.is_empty() {
                        Type::Function {
                            params: parameter_types,
                            ret: Box::new(symbol_return),
                        }
                    } else {
                        Type::GenericFunction {
                            type_params: type_params.clone(),
                            params: parameter_types,
                            ret: Box::new(symbol_return),
                        }
                    };
                    self.declare(
                        name,
                        Symbol {
                            ty: ValueType::Known(ty),
                            mutable: false,
                            kind: SymbolKind::Function,
                            used: false,
                            array_len: None,
                        },
                    );
                }
                Item::Stmt(Stmt {
                    kind:
                        StmtKind::VarDecl {
                            mutable,
                            name,
                            ty,
                            value,
                            ..
                        },
                    ..
                }) => {
                    if let Some(Expr {
                        kind: ExprKind::ArrowFn { params, body, .. },
                        ..
                    }) = value
                    {
                        self.fn_body_metadata.insert(
                            name.clone(),
                            FunctionBodyMetadata {
                                params: params.clone(),
                                body: body.clone(),
                            },
                        );
                    }
                    self.declare(
                        name,
                        Symbol {
                            ty: ValueType::known(ty),
                            mutable: *mutable,
                            kind: SymbolKind::Variable,
                            used: false,
                            array_len: value
                                .as_ref()
                                .and_then(|value| array_literal_len(ty, value)),
                        },
                    );
                }
                _ => {}
            }
        }

        for item in &program.items {
            let Item::BehaviorInterfaceDecl { name, bindings, .. } = item else {
                continue;
            };
            let targets = behavior_targets.get(name).cloned().unwrap_or_default();
            for binding in bindings {
                let Some(ValueType::Known(Type::Function { params, ret })) =
                    self.lookup(binding).map(|symbol| symbol.ty.clone())
                else {
                    self.error_at(
                        "E0433",
                        format!("shorthand extension binding `{binding}` must name a function"),
                        item.span(),
                    );
                    continue;
                };
                if params.is_empty() {
                    self.error_at(
                        "E0315",
                        format!(
                            "extension binding `{binding}` must accept its receiver as the first parameter"
                        ),
                        item.span(),
                    );
                    continue;
                }
                for target in &targets {
                    if !self.is_assignable(&params[0], &ValueType::Known(target.clone())) {
                        self.error_at(
                            "E0308",
                            format!(
                                "receiver of extension binding `{binding}` must accept `{target}`, found `{}`",
                                params[0]
                            ),
                            item.span(),
                        );
                    }
                    self.extension_methods.push(ExtensionMethod {
                        owner: name.clone(),
                        target: target.clone(),
                        name: binding.clone(),
                        params: params
                            .iter()
                            .enumerate()
                            .map(|(index, ty)| Param {
                                pattern: ParamPattern::Name(format!("__at_param_{index}")),
                                ty: ty.clone(),
                                mutable: false,
                                optional: false,
                                rest: false,
                                default_value: None,
                                decorators: Vec::new(),
                                span: item.span(),
                            })
                            .collect(),
                        ret_type: (*ret).clone(),
                    });
                }
            }
        }

        for item in &program.items {
            self.item_span = Some(item.span());
            self.check_item(item);
        }
        self.check_entry_point_inferred_return();
        self.report_unused_imports();
        // Deferred `let x: T;` declarations must be assigned before they are read.
        self.diagnostics
            .extend(crate::definite_assignment::check(program));
        let resolved_symbols = self
            .scopes
            .first()
            .map(|scope| {
                scope
                    .iter()
                    .filter_map(|(name, symbol)| match &symbol.ty {
                        ValueType::Known(ty) => Some((name.clone(), ty.clone())),
                        _ => None,
                    })
                    .collect::<HashMap<_, _>>()
            })
            .unwrap_or_default();
        CheckResult {
            diagnostics: self.diagnostics,
            expressions: self.expressions,
            contextual_parameters: self.contextual_parameters,
            onfail_bindings: self.onfail_bindings,
            resolved_symbols,
        }
    }

    fn check_item(&mut self, item: &Item) {
        match item {
            Item::InterfaceDecl {
                type_params,
                extends,
                fields,
                span,
                ..
            } => {
                self.push_type_param_constraints(type_params);
                for supertype in extends {
                    self.check_type_name(supertype, *span);
                }
                for field in fields {
                    let anchor = if field.span.is_dummy() {
                        *span
                    } else {
                        field.span
                    };
                    self.check_type_name(&field.ty, anchor);
                }
                self.pop_type_param_constraints();
            }
            Item::BehaviorInterfaceDecl {
                name,
                type_params,
                targets,
                extends,
                methods,
                span,
                ..
            } => {
                self.push_type_param_constraints(type_params);
                for target in targets {
                    self.check_type_name(target, *span);
                }
                for supertype in extends {
                    self.check_type_name(supertype, *span);
                }
                let effective_targets = self
                    .behavior_targets
                    .get(name)
                    .cloned()
                    .unwrap_or_else(|| targets.clone());
                for (target_index, target) in effective_targets.iter().enumerate() {
                    for method in methods {
                        let synthetic = Item::FnDecl {
                            name: format!("__tyrus_at_{name}_{}_{target_index}", method.name),
                            is_async: false,
                            is_comptime: false,
                            type_params: method.type_params.clone(),
                            params: specialize_extension_receiver(&method.params, target),
                            ret_type: method.ret_type.clone(),
                            throws: method.throws.clone(),
                            body: method.body.clone(),
                            span: method.span,
                        };
                        self.check_item(&synthetic);
                    }
                }
                self.pop_type_param_constraints();
            }
            // Enums are resolved and validated during hoisting.
            Item::EnumDecl { .. } => {}
            Item::TypeAlias {
                name,
                ty,
                merged_fields: _,
                type_params,
                ..
            } => {
                let resolved_ty = self.resolve_type_query(ty);
                // Generic aliases are resolved at each application, not by name.
                let resolved_ty = if type_params.is_empty() {
                    let mut resolve_diags = Vec::new();
                    let resolved = self.generic_defs.resolve(&resolved_ty, &mut resolve_diags);
                    for diagnostic in resolve_diags {
                        self.error(
                            diagnostic.code,
                            diagnostic.message,
                            diagnostic.subject.as_deref(),
                        );
                    }
                    resolved
                } else {
                    resolved_ty
                };
                self.type_aliases.insert(name.clone(), resolved_ty.clone());
                self.declare(
                    name,
                    Symbol {
                        ty: ValueType::known(&resolved_ty),
                        mutable: false,
                        kind: SymbolKind::Variable,
                        used: false,
                        array_len: None,
                    },
                );
            }
            Item::FnDecl {
                name,
                is_async,
                type_params,
                params,
                ret_type,
                throws,
                body,
                ..
            } => {
                self.push_type_param_constraints(type_params);
                if name == "main" && !throws.is_empty() {
                    self.error(
                        "E3012",
                        "`main` cannot declare `throws`; handle every reachable error before the application boundary".to_string(),
                        Some("main"),
                    );
                }
                let mut effects = throws.clone();
                if params.iter().any(|param| !param.decorators.is_empty())
                    && !effects
                        .iter()
                        .any(|ty| ty == &Type::Named("ValidationError".to_string()))
                {
                    effects.push(Type::Named("ValidationError".to_string()));
                }
                self.current_throws.push(effects);
                let enclosing_tries = self.take_enclosing_try_handlers();
                if matches!(ret_type, Type::Infer) {
                    self.inferred_returns.push(Vec::new());
                    self.check_function(params, ret_type, body, *is_async);
                    let inferred = self.inferred_returns.pop().unwrap_or_default();
                    let inferred_ret = infer_callback_return(&inferred).unwrap_or(Type::Void);
                    let inferred_ret = if *is_async && promise_payload(&inferred_ret).is_none() {
                        promise_of(inferred_ret)
                    } else {
                        inferred_ret
                    };
                    // Update the hoisted symbol with the inferred return type.
                    let fn_type = Type::Function {
                        params: params.iter().map(|p| p.ty.clone()).collect(),
                        ret: Box::new(inferred_ret),
                    };
                    if let Some(scope) = self.scopes.last_mut() {
                        if let Some(symbol) = scope.get_mut(name) {
                            symbol.ty = ValueType::Known(fn_type);
                        }
                    }
                } else {
                    self.check_function(params, ret_type, body, *is_async);
                }
                self.restore_enclosing_try_handlers(enclosing_tries);
                self.current_throws.pop();
                self.pop_type_param_constraints();
            }
            Item::Stmt(Stmt {
                kind:
                    StmtKind::VarDecl {
                        mutable,
                        name,
                        ty,
                        value,
                        ..
                    },
                span,
            }) => {
                // A top-level declaration is checked here rather than by
                // `check_stmt_kind`, so its annotation needs its own name check.
                self.check_type_name(ty, *span);
                if let Some(value) = value {
                    // Top-level declarations are hoisted for forward references,
                    // but a binding must not resolve to itself while its
                    // initializer is checked. Removing only this name preserves
                    // valid references to declarations below it.
                    let hoisted = self.scopes.last_mut().and_then(|scope| scope.remove(name));
                    let expected_ty =
                        (!matches!(ty, Type::Infer)).then(|| self.resolve_type_annotation(ty));
                    let actual = if matches!(ty, Type::Infer) {
                        self.check_expr(value)
                    } else {
                        self.check_expr_as(value, expected_ty.as_ref().unwrap())
                    };
                    let resolved_ty = expected_ty
                        .unwrap_or_else(|| self.resolve_declared_type(name, ty, value, &actual));
                    self.require_assignable_on_declaration(&resolved_ty, &actual, name, "E0308");
                    self.require_integer_literal_fits(&resolved_ty, value);
                    if matches!(ty, Type::Infer) {
                        if let ExprKind::ObjectLit(fields) = value.kind() {
                            self.validate_object_literal_decorators(&resolved_ty, fields);
                        }
                    }
                    // Restore the hoisted binding with the resolved type so
                    // later references see a concrete type.
                    let array_len = self.initial_array_len(&resolved_ty, value);
                    if let (Some(scope), Some(mut symbol)) = (self.scopes.last_mut(), hoisted) {
                        symbol.ty = ValueType::known(&resolved_ty);
                        symbol.array_len = array_len;
                        if matches!(actual, ValueType::Known(Type::Function { .. })) {
                            symbol.kind = SymbolKind::Function;
                        }
                        scope.insert(name.clone(), symbol);
                    }
                    self.record_constant_integer(name, *mutable, Some(value));
                }
            }
            Item::Stmt(statement) => self.check_stmt(statement),
        }
    }

    fn resolve_type_query(&mut self, ty: &Type) -> Type {
        match ty {
            Type::TypeQuery(expr) => {
                let value_ty = self.check_expr(expr);
                value_type_to_type(&value_ty).unwrap_or(Type::Unknown)
            }
            Type::Readonly(inner) => Type::Readonly(Box::new(self.resolve_type_query(inner))),
            Type::Array(inner) => Type::Array(Box::new(self.resolve_type_query(inner))),
            Type::Ref(inner) => Type::Ref(Box::new(self.resolve_type_query(inner))),
            Type::MutRef(inner) => Type::MutRef(Box::new(self.resolve_type_query(inner))),
            Type::Optional(inner) => Type::Optional(Box::new(self.resolve_type_query(inner))),
            Type::Function { params, ret } => Type::Function {
                params: params.iter().map(|p| self.resolve_type_query(p)).collect(),
                ret: Box::new(self.resolve_type_query(ret)),
            },
            Type::GenericFunction {
                type_params,
                params,
                ret,
            } => Type::GenericFunction {
                type_params: type_params.clone(),
                params: params.iter().map(|p| self.resolve_type_query(p)).collect(),
                ret: Box::new(self.resolve_type_query(ret)),
            },
            Type::Apply { name, args } => Type::Apply {
                name: name.clone(),
                args: args
                    .iter()
                    .map(|arg| self.resolve_type_query(arg))
                    .collect(),
            },
            _ => ty.clone(),
        }
    }

    /// Registers a scope of generic type-parameter constraints for a function
    /// body. Always pushes a scope (empty when there are no constraints) so the
    /// matching `pop` in the caller is unconditional.
    fn push_type_param_constraints(&mut self, type_params: &[crate::ast::TypeParam]) {
        let scope = type_params
            .iter()
            .filter_map(|param| {
                param
                    .constraint
                    .clone()
                    .map(|constraint| (param.name.clone(), constraint))
            })
            .collect();
        self.type_param_constraints.push(scope);
        self.type_param_names.push(
            type_params
                .iter()
                .map(|param| param.name.clone())
                .collect::<HashSet<_>>(),
        );
    }

    fn pop_type_param_constraints(&mut self) {
        self.type_param_constraints.pop();
        self.type_param_names.pop();
    }

    /// The constraint bound to a generic type parameter `name`, if one is in
    /// scope (`<T extends Named>` → `Named`).
    fn type_param_constraint(&self, name: &str) -> Option<Type> {
        self.type_param_constraints
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).cloned())
    }

    fn check_function(&mut self, params: &[Param], ret_type: &Type, body: &[Stmt], is_async: bool) {
        for param in params {
            self.check_type_name(&param.ty, param.span);
        }
        // A missing anchor costs the caret, never the diagnostic: an unknown name
        // that goes unreported here reaches code generation and panics there.
        let anchor = self.current_span().unwrap_or(Span::DUMMY);
        self.check_type_name(ret_type, anchor);
        let ret_type = self.resolve_type_annotation(ret_type);
        let expected_return = if is_async {
            if matches!(&ret_type, Type::Infer) {
                Type::Infer
            } else if let Some(payload) = promise_payload(&ret_type) {
                payload.clone()
            } else {
                let ret_type_subject = ret_type.to_string();
                self.error(
                    "E3003",
                    format!("async function must return `Promise<T>`, found `{ret_type}`"),
                    Some(&ret_type_subject),
                );
                ret_type.clone()
            }
        } else {
            ret_type.clone()
        };
        let previous_return = self.expected_return.replace(expected_return.clone());
        self.push_scope();
        self.fn_depth += 1;
        self.async_function_stack.push(is_async);
        if is_async {
            self.async_depth += 1;
        }
        for param in params {
            self.reject_bare_literal_annotation(
                &param.ty,
                param.pattern.binding_names().first().copied(),
            );
            let annotation_type = self.resolve_type_annotation(&param.ty);
            let param_type = if param.optional && param.default_value.is_none() && !param.rest {
                Type::Optional(Box::new(annotation_type.clone()))
            } else {
                annotation_type.clone()
            };
            match &param.pattern {
                ParamPattern::Name(name) => {
                    let facts = facts_from_decorators(&param.decorators);
                    let local_type = type_narrowed_by_validator_facts(&param_type, &facts);
                    self.declare(
                        name,
                        Symbol {
                            ty: ValueType::known(&local_type),
                            mutable: param.mutable,
                            kind: SymbolKind::Parameter,
                            used: false,
                            array_len: None,
                        },
                    );
                    self.declare_validator_facts(name, facts);
                    // Type-check default value if present
                    if let Some(default) = &param.default_value {
                        let actual = self.check_expr_as(default, &annotation_type);
                        self.require_assignable(&annotation_type, &actual, name, "E0308");
                    }
                }
                ParamPattern::Array(names) => {
                    let element_ty = match &param_type {
                        Type::Array(element) => *element.clone(),
                        other => {
                            self.error(
                                "E0308",
                                format!("cannot destructure array parameter from type `{}`", other),
                                None,
                            );
                            Type::Void
                        }
                    };
                    for name in names {
                        self.declare(
                            name,
                            Symbol {
                                ty: ValueType::known(&element_ty),
                                mutable: param.mutable,
                                kind: SymbolKind::Parameter,
                                used: false,
                                array_len: None,
                            },
                        );
                    }
                }
                ParamPattern::Object(names) => {
                    let fields = match &param_type {
                        Type::Named(name) => self.interfaces.get(name).cloned().unwrap_or_default(),
                        Type::Object(fields) => fields.clone(),
                        other => {
                            self.error(
                                "E0308",
                                format!(
                                    "cannot destructure object parameter from type `{}`",
                                    other
                                ),
                                None,
                            );
                            vec![]
                        }
                    };

                    for name in names {
                        let field = fields.iter().find(|f| f.name == *name).cloned();
                        let field_ty = field.as_ref().map(field_value_type).unwrap_or_else(|| {
                            self.error(
                                "E0425",
                                format!("field `{name}` not found in parameter type"),
                                None,
                            );
                            Type::Void
                        });
                        let facts = field
                            .as_ref()
                            .map(|field| facts_from_decorators(&field.decorators))
                            .unwrap_or_default();
                        let local_type = type_narrowed_by_validator_facts(&field_ty, &facts);
                        self.declare(
                            name,
                            Symbol {
                                ty: ValueType::known(&local_type),
                                mutable: param.mutable,
                                kind: SymbolKind::Parameter,
                                used: false,
                                array_len: None,
                            },
                        );
                        self.declare_validator_facts(name, facts);
                    }
                }
            }
        }
        for statement in body {
            self.check_stmt(statement);
        }
        if is_async {
            self.check_async_codegen_boundaries(params, &ret_type, body);
        }
        if !matches!(expected_return, Type::Void | Type::Infer)
            && !block_always_returns(body, &self.exhaustive_matches)
        {
            if is_async {
                let payload = expected_return.to_string();
                self.error(
                    "E3004",
                    format!(
                        "async function returning `{ret_type}` does not return a value assignable to `{payload}` on every path"
                    ),
                    Some(&payload),
                );
            } else {
                self.error(
                    "E0310",
                    format!("function with return type `{ret_type}` does not return on every path"),
                    None,
                );
            }
        }
        if is_async {
            self.async_depth -= 1;
        }
        self.async_function_stack.pop();
        self.fn_depth -= 1;
        self.pop_scope();
        self.expected_return = previous_return;
    }

    /// Reports coverage problems, and answers whether the arms leave nothing
    /// uncovered, which the return-path analysis needs and cannot work out.
    fn check_match_exhaustiveness(
        &mut self,
        subject_ty: &ValueType,
        arms: &[crate::ast::MatchArm],
        has_default: bool,
    ) -> bool {
        let Some(variants) = self.match_subject_variants(subject_ty) else {
            return false;
        };
        if variants.is_empty() {
            return false;
        }

        let mut covered = vec![false; variants.len()];
        let mut fully_covered = false;

        for (arm_index, arm) in arms.iter().enumerate() {
            let matched = if matches!(subject_ty, ValueType::Known(Type::Result { .. })) {
                match &arm.pattern {
                    MatchPattern::ResultVariant { success, .. } => vec![usize::from(!success)],
                    MatchPattern::Binding(_) => vec![arm_index.min(1)],
                    _ => match_pattern_variant_indices(&arm.pattern, &variants),
                }
            } else {
                match_pattern_variant_indices(&arm.pattern, &variants)
            };
            let contributes = matched.iter().any(|index| !covered[*index]);

            if fully_covered || matched.is_empty() || !contributes {
                self.warning(
                    "W0002",
                    "unreachable match arm".to_string(),
                    match_pattern_subject(&arm.pattern).as_deref(),
                );
            }

            if arm.guard.is_none() {
                for index in matched {
                    covered[index] = true;
                }
                fully_covered = covered.iter().all(|is_covered| *is_covered);
            }
        }

        if has_default {
            return true;
        }

        let missing = variants
            .iter()
            .zip(&covered)
            .filter(|(_, is_covered)| !**is_covered)
            .map(|(variant, _)| variant.to_string())
            .collect::<Vec<_>>();
        if !missing.is_empty() {
            self.error(
                "E0004",
                format!(
                    "non-exhaustive match: missing pattern(s) for {}",
                    missing.join(", ")
                ),
                None,
            );
            return false;
        }
        true
    }

    fn match_subject_variants(&self, subject_ty: &ValueType) -> Option<Vec<Type>> {
        match subject_ty {
            ValueType::Known(Type::Optional(inner)) => {
                // An optional has two matchable states: the present payload and
                // the dedicated absence state represented by `None`.
                Some(vec![inner.as_ref().clone(), Type::Optional(inner.clone())])
            }
            ValueType::Known(Type::Union(variants)) => Some(variants.clone()),
            ValueType::Known(Type::Result { success, error }) => {
                Some(vec![success.as_ref().clone(), error.as_ref().clone()])
            }
            ValueType::Known(Type::Named(name)) => {
                // Check if it's an enum with variants.
                if let Some(enum_info) = self.enums.get(name) {
                    if enum_info.is_algebraic {
                        // For algebraic enums, each member is a variant.
                        return Some(
                            enum_info
                                .members
                                .iter()
                                .map(|(member_name, _)| {
                                    Type::Named(format!("{}.{}", name, member_name))
                                })
                                .collect(),
                        );
                    }
                }
                match self.type_aliases.get(name) {
                    Some(Type::Union(variants)) => Some(variants.clone()),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn resolve_type_annotation(&mut self, ty: &Type) -> Type {
        if matches!(ty, Type::Infer) {
            return Type::Infer;
        }
        self.mark_type_names_used(ty);
        let ty = self.resolve_type_query(ty);
        let mut resolve_diags = Vec::new();
        let resolved = self.generic_defs.resolve(&ty, &mut resolve_diags);
        for diagnostic in resolve_diags {
            self.error(
                diagnostic.code,
                diagnostic.message,
                diagnostic.subject.as_deref(),
            );
        }
        self.resolve_type_query(&resolved)
    }

    fn mark_type_names_used(&mut self, ty: &Type) {
        match ty {
            Type::Named(name) | Type::Generic(name) | Type::InferVar(name) => {
                self.mark_used(name);
            }
            Type::Apply { name, args } => {
                self.mark_used(name);
                for arg in args {
                    self.mark_type_names_used(arg);
                }
            }
            Type::Array(inner)
            | Type::Readonly(inner)
            | Type::Ref(inner)
            | Type::MutRef(inner)
            | Type::Optional(inner)
            | Type::KeyOf(inner)
            | Type::Set(inner)
            | Type::BinaryHeap(inner)
            | Type::BinomialHeap(inner)
            | Type::UnionFind(inner)
            | Type::Counter(inner)
            | Type::Deque(inner)
            | Type::LinkedList(inner)
            | Type::DoubleLinkedList(inner)
            | Type::AvlTree(inner)
            | Type::RedBlackTree(inner)
            | Type::SplayTree(inner)
            | Type::Treap(inner)
            | Type::SortedSet(inner)
            | Type::SkipList(inner)
            | Type::Range(inner) => self.mark_type_names_used(inner),
            Type::Throws { function, effects } => {
                self.mark_type_names_used(function);
                for effect in effects {
                    self.mark_type_names_used(effect);
                }
            }
            Type::Result { success, error } => {
                self.mark_type_names_used(success);
                self.mark_type_names_used(error);
            }
            Type::SortedMap(key, value) => {
                self.mark_type_names_used(key);
                self.mark_type_names_used(value);
            }
            Type::Graph(node, weight) => {
                self.mark_type_names_used(node);
                self.mark_type_names_used(weight);
            }
            Type::Tuple(types) | Type::Union(types) => {
                for ty in types {
                    self.mark_type_names_used(ty);
                }
            }
            Type::Function { params, ret } => {
                for param in params {
                    self.mark_type_names_used(param);
                }
                self.mark_type_names_used(ret);
            }
            Type::GenericFunction {
                type_params,
                params,
                ret,
            } => {
                for param in type_params {
                    if let Some(constraint) = &param.constraint {
                        self.mark_type_names_used(constraint);
                    }
                }
                for param in params {
                    self.mark_type_names_used(param);
                }
                self.mark_type_names_used(ret);
            }
            Type::Object(fields) => {
                for field in fields {
                    self.mark_type_names_used(&field.ty);
                }
            }
            Type::Conditional {
                check,
                bound,
                then,
                otherwise,
            } => {
                self.mark_type_names_used(check);
                self.mark_type_names_used(bound);
                self.mark_type_names_used(then);
                self.mark_type_names_used(otherwise);
            }
            Type::Map(key, value) => {
                self.mark_type_names_used(key);
                self.mark_type_names_used(value);
            }
            Type::Infer
            | Type::I8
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
            | Type::F32
            | Type::F64
            | Type::F128
            | Type::Decimal
            | Type::Bool
            | Type::Char
            | Type::Regex
            | Type::Str
            | Type::Void
            | Type::Unknown
            | Type::Never
            | Type::Lit(_)
            | Type::TypeQuery(_)
            | Type::FenwickTree
            | Type::BubbleSort
            | Type::SegmentTree
            | Type::SegmentTreeLazy
            | Type::SparseTable
            | Type::BitSet
            | Type::Trie
            | Type::BloomFilter
            | Type::SuffixTree
            | Type::Lca
            | Type::Hld
            | Type::Centroid => {}
        }
    }

    /// Resolve the concrete type of a variable binding, inferring it from the
    /// initializer when the annotation was omitted (`Type::Infer`) and resolving
    /// named aliases otherwise. Emits E0310 when an omitted annotation cannot be
    /// inferred.
    fn resolve_declared_type(
        &mut self,
        name: &str,
        ty: &Type,
        value: &Expr,
        actual: &ValueType,
    ) -> Type {
        if matches!(actual, ValueType::Error) {
            return Type::Unknown;
        }
        if matches!(ty, Type::Infer) {
            if let ValueType::Object(_) = actual {
                match self.infer_named_object_binding_type(actual) {
                    // Interfaces are nominal, so an object literal names the
                    // interface it builds. Picking one by matching its shape
                    // made the meaning of a file depend on every interface in
                    // the program: declaring a second interface of the same
                    // shape anywhere broke a file nobody had touched. It also
                    // left the import that supplied the interface unmentioned,
                    // which is why `tyrus fmt` removed it as unused.
                    ObjectBindingInference::Unique(interface_name) => {
                        self.error_on_declaration_with_help(
                            "E0310",
                            format!(
                                "object literal `{name}` requires an explicit interface annotation"
                            ),
                            Some(name),
                            vec![format!("annotate it as `: {interface_name}`")],
                        );
                        return Type::Unknown;
                    }
                    ObjectBindingInference::Ambiguous(candidates) => {
                        let named = candidates
                            .iter()
                            .map(|candidate| format!("`{candidate}`"))
                            .collect::<Vec<_>>()
                            .join(", ");
                        self.error_on_declaration_with_help(
                            "E0310",
                            format!(
                                "object literal `{name}` requires an explicit interface annotation; {} interfaces have this shape: {named}",
                                candidates.len()
                            ),
                            Some(name),
                            candidates
                                .iter()
                                .map(|candidate| format!("annotate it as `: {candidate}`"))
                                .collect(),
                        );
                        return Type::Unknown;
                    }
                    ObjectBindingInference::None => {
                        self.error_on_declaration(
                            "E0310",
                            format!(
                                "object literal `{name}` requires an explicit interface annotation"
                            ),
                            Some(name),
                        );
                        return Type::Unknown;
                    }
                }
            }
            match infer_binding_type(value, actual) {
                Some(inferred) => {
                    // Surface the inferred type so the analyzer can fill the
                    // binding's symbol (hover and inlay hints) that the purely
                    // syntactic pass left as `Infer`.
                    self.contextual_parameters.push(InferredParameter {
                        name: name.to_string(),
                        ty: inferred.clone(),
                    });
                    inferred
                }
                None => {
                    let message = if matches!(actual, ValueType::UnsignedIntegerLiteral) {
                        format!(
                            "cannot infer unsigned type for `{name}`; add an explicit `: u128` annotation"
                        )
                    } else {
                        format!(
                            "cannot infer a type for `{name}`; add an explicit `: type` annotation"
                        )
                    };
                    self.error_on_declaration("E0310", message, Some(name));
                    Type::Unknown
                }
            }
        } else {
            let resolved = self.resolve_type_annotation(ty);
            match &resolved {
                Type::Named(alias) => self
                    .type_aliases
                    .get(alias)
                    .cloned()
                    .unwrap_or_else(|| resolved.clone()),
                _ => resolved,
            }
        }
    }

    fn infer_named_object_binding_type(&self, actual: &ValueType) -> ObjectBindingInference {
        let mut matches = self
            .interfaces
            .iter()
            .filter(|(_, fields)| self.object_fields_exactly_match_interface(fields, actual))
            .map(|(name, _)| name.clone())
            .collect::<Vec<_>>();
        matches.sort();
        match matches.len() {
            0 => ObjectBindingInference::None,
            1 => ObjectBindingInference::Unique(matches.remove(0)),
            _ => ObjectBindingInference::Ambiguous(matches),
        }
    }

    fn direct_onfail_exception(&self, value: &Expr) -> Option<Type> {
        if matches!(value.kind(), ExprKind::Await(_)) {
            return Some(Type::Named("Error".to_string()));
        }
        let ExprKind::FnCall { callee, .. } = value.kind() else {
            return None;
        };
        let effects = self.fn_throws.get(callee)?;
        (effects.len() == 1).then(|| effects[0].clone())
    }

    fn check_onfail(
        &mut self,
        name: &str,
        onfail: &OnFail,
        actual: ValueType,
        exception: Option<Type>,
    ) -> ValueType {
        if let ValueType::Known(Type::Result { success, error }) = actual {
            return self.check_onfail_result(name, onfail, *success, *error);
        }
        let Some(exception) = exception else {
            if !matches!(actual, ValueType::Error) {
                self.error_at(
                    "E0277",
                    format!(
                        "`onfail` requires a `Result<T, E>` initializer or a direct call with one declared `throws` type, found `{}`",
                        actual.display()
                    ),
                    onfail.span,
                );
            }
            return ValueType::Error;
        };

        self.check_onfail_handler(name, onfail, exception.clone());
        if !matches!(self.expected_return, Some(Type::Void)) {
            self.check_unhandled_effect(
                &exception,
                "implicit error propagation from `onfail`",
                onfail.span,
                true,
            );
        }
        actual
    }

    fn check_onfail_result(
        &mut self,
        name: &str,
        onfail: &OnFail,
        success: Type,
        error: Type,
    ) -> ValueType {
        match self.expected_return.as_ref() {
            Some(Type::Result { error: expected_error, .. }) if error == **expected_error => {}
            Some(Type::Result { error: expected_error, .. }) => self.error_at(
                "E0308",
                format!("`onfail` handles `{error}`, but the enclosing function returns `{expected_error}` as its error type"),
                onfail.span,
            ),
            _ => self.error_at(
                "E0277",
                "`onfail` on a `Result<T, E>` requires the enclosing function to return `Result<U, E>`".to_string(),
                onfail.span,
            ),
        }

        self.check_onfail_handler(name, onfail, error);

        ValueType::Known(success)
    }

    fn check_onfail_handler(&mut self, name: &str, onfail: &OnFail, error: Type) {
        self.onfail_bindings.push(InferredOnFailBinding {
            name: name.to_string(),
            ty: error.clone(),
            span: onfail.span,
        });
        self.push_scope();
        self.declare(
            name,
            Symbol {
                ty: ValueType::Known(error),
                mutable: false,
                kind: SymbolKind::Variable,
                used: false,
                array_len: None,
            },
        );
        match &onfail.handler {
            OnFailHandler::Expr(handler) => {
                self.check_expr(handler);
            }
            OnFailHandler::Block(handler) => self.check_block(handler),
        }
        self.pop_scope();
    }

    /// `parseInt`/`parseFloat`/`Number` parse at the width the annotation asks
    /// for, mirroring Rust's `str::parse::<T>()`: `const port: i32? = parseInt(s)`
    /// parses as `i32` and yields absence when the text does not fit that width.
    /// Without an annotation they keep their default `i64?` and `f64?`.
    fn check_parse_builtin_at_width(&mut self, expr: &Expr, expected: &Type) -> Option<ValueType> {
        let Expr {
            kind: ExprKind::FnCall { callee, args, .. },
            ..
        } = expr
        else {
            return None;
        };
        let Type::Optional(target) = transparent_type(expected) else {
            return None;
        };
        let target = transparent_type(target);
        let supported = match callee.as_str() {
            "parseInt" => is_integer_type(target),
            // `f128` has no native parse, so it falls back to the default path.
            "parseFloat" | "Number" => matches!(target, Type::F32 | Type::F64),
            "parseDecimal" => matches!(target, Type::Decimal),
            _ => false,
        };
        // A wrong arity is reported by the default path, which owns that error.
        if !supported || args.len() != 1 {
            return None;
        }
        let actual = self.check_expr(&args[0]);
        self.require_assignable(&Type::Str, &actual, callee, "E0308");
        Some(ValueType::Known(expected.clone()))
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "the parameters mirror the arrow-function AST fields and keeping borrowed slices avoids cloning"
    )]
    fn check_arrow(
        &mut self,
        type_params: &[crate::ast::TypeParam],
        params: &[Param],
        declared_return: &Type,
        throws: &[Type],
        body: &[Stmt],
        expected: Option<&Type>,
        is_async: bool,
        closure_span: Span,
    ) -> ValueType {
        if is_async {
            let mut captures = closure_capture_names(params, body)
                .into_iter()
                .filter(|name| !self.enums.contains_key(name))
                .filter_map(|name| {
                    self.lookup(&name).and_then(|symbol| {
                        matches!(symbol.kind, SymbolKind::Variable | SymbolKind::Parameter)
                            .then(|| (name, symbol.ty.clone()))
                    })
                })
                .collect::<Vec<_>>();
            captures.sort_by(|left, right| left.0.cmp(&right.0));
            for (name, ty) in captures {
                let ownership_safe = matches!(ty, ValueType::Known(ref ty) if ty.is_copy() || self.async_owned_value_supported(ty));
                if ownership_safe {
                    continue;
                }
                self.error_at_with_subject(
                    "E3085",
                    format!(
                        "async closure capture `{name}` cannot be copied safely into the owned environment frame"
                    ),
                    closure_span,
                    name,
                );
            }
        }
        // A closure that leaves the frame that built it carries a *copy* of what
        // it captured, because a pointer into that frame would dangle once the
        // frame is gone. Reading the copy is well defined; writing it is not
        // useful, the write lands in the environment and nothing outside can
        // ever observe it, so the statement looks like it does something and
        // does nothing. A confined closure points at the real slot instead, and
        // is left alone.
        if !self.confined_closures.contains_literal(closure_span) {
            let declared_here = closure_capture_names(params, body);
            for (name, write_span) in
                crate::escape_analysis::closure_assigned_captures(params, body)
            {
                if !declared_here.contains(&name) {
                    continue;
                }
                let Some(symbol) = self.lookup(&name) else {
                    continue;
                };
                if !matches!(symbol.kind, SymbolKind::Variable | SymbolKind::Parameter) {
                    continue;
                }
                // Anchored on the write, which is the statement that does
                // nothing, not on the closure, and not on some later mention
                // of the same name.
                self.error_at_with_help(
                    "E0436",
                    format!(
                        "cannot assign to `{name}` from inside a closure that outlives its scope"
                    ),
                    write_span,
                    vec![
                        format!(
                            "this closure escapes the function that declared `{name}`, so it captures a copy; the write lands in that copy and nothing can observe it"
                        ),
                        format!(
                            "return the value from the closure instead of writing `{name}`, or hold the state in a `Mutex` both sides can reach"
                        ),
                    ],
                );
                if let Some(last) = self.diagnostics.last_mut() {
                    last.subject = Some(name);
                }
            }
        }

        // Closure conversion builds one environment per closure and can reach
        // exactly one function outwards. A binding declared two or more
        // functions up is not in that environment, and the backend used to
        // discover it only during code generation, reporting
        // `internal: <name> not in codegen scope` after `tyrus check` had
        // already reported success. Rejecting it here keeps `tyrus check`
        // honest: what it approves, the backend can emit.
        let mut distant_captures = closure_capture_names(params, body)
            .into_iter()
            .filter(|name| !self.enums.contains_key(name))
            .filter_map(|name| {
                let declared_at = self.declaration_fn_depth(&name)?;
                // Depth 0 is a module-level binding, reachable everywhere
                // without being captured at all.
                let crosses = self.fn_depth.checked_sub(declared_at)?;
                (declared_at > 0 && crosses >= 1).then_some((name, crosses + 1))
            })
            .collect::<Vec<_>>();
        distant_captures.sort();
        for (name, levels) in distant_captures {
            self.error_at_with_subject(
                "E0435",
                format!(
                    "closure captures `{name}` from {levels} functions out; a closure can only capture from the function directly around it"
                ),
                closure_span,
                name.clone(),
            );
        }

        let expected_function = match expected {
            Some(Type::Function { params, ret }) => Some((params.as_slice(), ret.as_ref())),
            _ => None,
        };
        let resolved_params = params
            .iter()
            .enumerate()
            .map(|(index, parameter)| {
                let mut parameter = parameter.clone();
                if matches!(parameter.ty, Type::Infer) {
                    if let Some(expected) =
                        expected_function.and_then(|(parameters, _)| parameters.get(index))
                    {
                        parameter.ty = expected.clone();
                    } else {
                        let param_name = parameter
                            .pattern
                            .binding_names()
                            .first()
                            .copied()
                            .unwrap_or("param")
                            .to_string();
                        self.error(
                            "E0282",
                            format!("cannot infer type of parameter `{param_name}`"),
                            Some(&param_name),
                        );
                    }
                }
                parameter
            })
            .collect::<Vec<_>>();
        for (declared, resolved) in params.iter().zip(&resolved_params) {
            if matches!(declared.ty, Type::Infer) && !matches!(resolved.ty, Type::Infer) {
                self.contextual_parameters.push(InferredParameter {
                    name: declared
                        .pattern
                        .binding_names()
                        .first()
                        .copied()
                        .unwrap_or("param")
                        .to_string(),
                    ty: resolved.ty.clone(),
                });
            }
        }
        let contextual_return = expected_function.map(|(_, ret)| ret);
        let return_type = if matches!(declared_return, Type::Infer) {
            contextual_return
                .filter(|ty| !matches!(ty, Type::Infer))
                .cloned()
                .unwrap_or(Type::Infer)
        } else {
            declared_return.clone()
        };

        self.inferred_returns.push(Vec::new());
        let outer_topics = std::mem::take(&mut self.topic_stack);
        let mut effects = throws.to_vec();
        if resolved_params
            .iter()
            .any(|param| !param.decorators.is_empty())
            && !effects
                .iter()
                .any(|ty| ty == &Type::Named("ValidationError".to_string()))
        {
            effects.push(Type::Named("ValidationError".to_string()));
        }
        self.current_throws.push(effects);
        // A closure body runs whenever the closure is called, which may be long
        // after the `try` around its declaration has finished: that `catch`
        // never covers what the body throws.
        let enclosing_tries = self.take_enclosing_try_handlers();
        self.check_function(&resolved_params, &return_type, body, is_async);
        self.restore_enclosing_try_handlers(enclosing_tries);
        self.current_throws.pop();
        self.topic_stack = outer_topics;
        let inferred = self.inferred_returns.pop().unwrap_or_default();
        let return_type = if matches!(return_type, Type::Infer) {
            infer_callback_return(&inferred).unwrap_or(Type::Void)
        } else {
            return_type
        };
        let return_type = if is_async {
            if promise_payload(&return_type).is_some() {
                return_type
            } else {
                promise_of(return_type)
            }
        } else {
            return_type
        };
        let function = if type_params.is_empty() {
            Type::Function {
                params: resolved_params
                    .iter()
                    .map(|parameter| parameter.ty.clone())
                    .collect(),
                ret: Box::new(return_type),
            }
        } else {
            Type::GenericFunction {
                type_params: type_params.to_vec(),
                params: resolved_params
                    .iter()
                    .map(|parameter| parameter.ty.clone())
                    .collect(),
                ret: Box::new(return_type),
            }
        };
        ValueType::Known(function)
    }

    /// Type-checks `key in object` / `key not in object` (the latter parses as
    /// `ExprKind::Not(In { .. })`, so no negation is handled here). Dispatches
    /// on the resolved type of `object`: `Range`/`Array`/`Map`/`Set` check
    /// element membership, anything else falls back to the original
    /// structural "does this object have a field named `key`" check.
    fn check_in(&mut self, key: &Expr, object: &Expr) -> ValueType {
        let key_ty = self.check_expr(key);
        let object_ty = self.check_expr(object);
        let resolved_object_ty = match &object_ty {
            ValueType::Known(ty) => Some(ty.clone()),
            _ => None,
        };
        match resolved_object_ty.as_ref().map(transparent_type) {
            Some(Type::Range(elem))
            | Some(Type::Array(elem))
            | Some(Type::Set(elem))
            | Some(Type::BinaryHeap(elem))
            | Some(Type::BinomialHeap(elem))
            | Some(Type::UnionFind(elem))
            | Some(Type::Counter(elem))
            | Some(Type::Deque(elem)) => {
                if !matches!(key_ty, ValueType::Unknown) && !self.is_assignable(elem, &key_ty) {
                    self.error(
                        "E0308",
                        format!(
                            "left side of `in` must be `{elem}`, found `{}`",
                            key_ty.display()
                        ),
                        expression_subject(key),
                    );
                }
            }
            Some(Type::Map(map_key, _)) => {
                if !matches!(key_ty, ValueType::Unknown) && !self.is_assignable(map_key, &key_ty) {
                    self.error(
                        "E0308",
                        format!(
                            "left side of `in` must be `{map_key}`, found `{}`",
                            key_ty.display()
                        ),
                        expression_subject(key),
                    );
                }
            }
            Some(Type::Named(_)) | Some(Type::Object(_)) | None => {
                if !matches!(key_ty, ValueType::Known(Type::Str) | ValueType::Unknown) {
                    self.error(
                        "E0308",
                        format!(
                            "left side of `in` must be a string, found `{}`",
                            key_ty.display()
                        ),
                        expression_subject(key),
                    );
                }
                if let Some(ty) = resolved_object_ty.as_ref() {
                    if !matches!(
                        transparent_type(ty),
                        Type::Named(_) | Type::Object(_) | Type::Unknown
                    ) {
                        self.error(
                            "E0308",
                            format!(
                                "right side of `in` must be an object, array, Range, Map or Set, found `{ty}`"
                            ),
                            expression_subject(object),
                        );
                    }
                }
            }
            Some(_) => {
                self.error(
                    "E0308",
                    format!(
                        "right side of `in` must be an object, array, Range, Map or Set, found `{}`",
                        object_ty.display()
                    ),
                    expression_subject(object),
                );
            }
        }
        ValueType::Known(Type::Bool)
    }

    fn check_is(&mut self, expr: &Expr, ty: &Type) -> ValueType {
        let expr_ty = self.check_expr(expr);
        if let ExprKind::Ident(name) = expr.kind() {
            let checks_subtype = self.type_extends_error(ty)
                && matches!(&expr_ty, ValueType::Known(Type::Named(bound)) if bound == "Error");
            let from_catch = self
                .error_catch_bindings
                .iter()
                .rev()
                .find(|(binding, _)| binding == name)
                .is_some_and(|(_, depth)| *depth == self.fn_depth);
            if checks_subtype && !from_catch {
                self.error_at_with_help(
                    "E3297",
                    format!(
                        "`{name} is {ty}` cannot tell the type of an `Error` that did not come from a `catch`"
                    ),
                    expr.span,
                    vec![format!(
                        "check `is {ty}` on the `catch` binding itself, in the function that declares the `catch`"
                    )],
                );
                return ValueType::Known(Type::Bool);
            }
        }
        // The `is` operator is a compile-time type check that always returns bool.
        // Type narrowing is handled separately in if-condition analysis.
        // For now, we validate that the expression type and the checked type
        // are part of the same union or that the expression could potentially
        // be of the checked type at runtime.
        match &expr_ty {
            ValueType::Known(Type::Union(variants)) => {
                if !variants
                    .iter()
                    .any(|v| self.is_assignable(ty, &ValueType::Known(v.clone())))
                {
                    self.error(
                        "E0308",
                        format!("`{}` can never be of type `{}`", expr_ty.display(), ty),
                        expression_subject(expr),
                    );
                }
            }
            ValueType::Known(Type::Named(name))
                if name == "Error"
                    && !matches!(ty, Type::Named(target) if target == "Error")
                    && !self.type_extends_error(ty) =>
            {
                self.error(
                    "E0308",
                    format!("`Error` can never be of type `{ty}`"),
                    expression_subject(expr),
                );
            }
            ValueType::Unknown => {}
            ValueType::Error => return ValueType::Error,
            _ => {}
        }
        ValueType::Known(Type::Bool)
    }

    /// The type an `Error` has where `is target` holds, when `target` is one of
    /// its subtypes.
    fn narrowed_error_subtype(&self, current: &Type, target: &Type) -> Option<Type> {
        (matches!(current, Type::Named(name) if name == "Error") && self.type_extends_error(target))
            .then(|| target.clone())
    }

    /// The collection type a context expects, with a name resolved through the
    /// type aliases first: `type Counters = Map<string, i32>` has to supply
    /// its key and value types just as the spelled-out type does.
    fn expected_collection(&self, expected: &Type) -> Type {
        match expected {
            Type::Named(name) => self
                .type_aliases
                .get(name)
                .cloned()
                .unwrap_or_else(|| expected.clone()),
            _ => expected.clone(),
        }
    }

    /// The element type a context expects a `Set` to have, when the context is
    /// a `Set` at all. `Set()` written without a type argument carries no
    /// element type of its own, so the annotation is the only source there is.
    fn expected_set_element(&self, expected: &Type) -> Option<Type> {
        match transparent_type(&self.expected_collection(expected)) {
            Type::Set(element) => Some(element.as_ref().clone()),
            _ => None,
        }
    }

    /// The key and value types a context expects a `Map` to have. Same role as
    /// [`Self::expected_set_element`], for the two-type collection.
    fn expected_map_entry(&self, expected: &Type) -> Option<(Type, Type)> {
        match transparent_type(&self.expected_collection(expected)) {
            Type::Map(key, value) => Some((key.as_ref().clone(), value.as_ref().clone())),
            _ => None,
        }
    }

    /// Type-checks `Set<T>()` / `Set([...])`. The element type comes from the
    /// type argument, from the type the context expects, or is inferred from
    /// an array initializer, in that order: an explicit argument is the
    /// author's word and outranks both, and an annotation is a stated intent
    /// that outranks what the initializer happens to contain.
    fn check_new_set(
        &mut self,
        ty: Option<&Type>,
        initial: Option<&Expr>,
        expected: Option<&Type>,
    ) -> ValueType {
        let from_context = expected.and_then(|expected| self.expected_set_element(expected));
        let ty = ty.or(from_context.as_ref());
        let element = match (ty, initial) {
            (Some(t), Some(init)) => {
                self.check_expr_as(init, &Type::Array(Box::new(t.clone())));
                Some(t.clone())
            }
            (Some(t), None) => Some(t.clone()),
            (None, Some(init)) => match self.check_expr(init) {
                ValueType::Array(values) => infer_array_element_type(&values),
                ValueType::Known(Type::Array(element)) => Some(*element),
                _ => {
                    self.error(
                        "E0282",
                        "`Set(...)` initializer must be an array literal".to_string(),
                        None,
                    );
                    None
                }
            },
            (None, None) => None,
        };
        let Some(element) = element else {
            self.error(
                "E0282",
                "cannot infer `Set` element type; add a type argument like `Set<i32>()`"
                    .to_string(),
                None,
            );
            return ValueType::Error;
        };
        if !is_collection_key_type(&element) {
            self.error(
                "E3241",
                format!(
                    "`Set` elements must be a string or a numeric or boolean type, found `{element}`"
                ),
                None,
            );
            return ValueType::Error;
        }
        ValueType::Known(Type::Set(Box::new(element)))
    }

    /// Type-checks `Map<K, V>()` / `Map([[k, v], ...])`. The two types come
    /// from the type arguments, from the type the context expects, or are
    /// inferred from an array-of-pairs initializer, in the same order of
    /// precedence `Set` uses.
    fn check_new_map(
        &mut self,
        key: Option<&Type>,
        value: Option<&Type>,
        initial: Option<&Expr>,
        expected: Option<&Type>,
    ) -> ValueType {
        let from_context = expected.and_then(|expected| self.expected_map_entry(expected));
        let named = match (key, value) {
            (Some(key), Some(value)) => Some((key.clone(), value.clone())),
            _ => from_context,
        };
        // Nothing named the types, so the entries have to. The initializer is
        // checked once here and the pair types read off the result, rather than
        // checked a second time against the types it just produced: that pass
        // would register every entry expression twice and double the ordinals
        // hover reads back.
        let entries = match (&named, initial) {
            (Some(named), _) => Some(named.clone()),
            (None, Some(init)) => {
                let checked = self.check_expr(init);
                infer_map_entry_types(&checked)
            }
            (None, None) => None,
        };
        let Some((key, value)) = entries else {
            self.error(
                "E0282",
                "cannot infer `Map` types; add type arguments like `Map<string, i32>()`"
                    .to_string(),
                None,
            );
            return ValueType::Error;
        };
        if !is_collection_key_type(&key) {
            self.error(
                "E3240",
                format!("`Map` keys must be a string or a numeric or boolean type, found `{key}`"),
                None,
            );
            return ValueType::Error;
        }
        // Only the inferring path has checked the initializer already. When
        // the types were named, the entries still have to answer to them.
        if named.is_some() {
            if let Some(init) = initial {
                let entry = Type::Tuple(vec![key.clone(), value.clone()]);
                self.check_expr_as(init, &Type::Array(Box::new(entry)));
            }
        }
        ValueType::Known(Type::Map(Box::new(key), Box::new(value)))
    }

    /// Rejects `typeof value === "name"` when `typeof` never produces `name`.
    ///
    /// Such a comparison is constant, and it is almost always a spelling taken
    /// from another language (`"number"`, `"bool"`) or a capitalized category.
    /// The literal is the anchor, since it is the part to correct.
    /// Whether some type of this program answers `typeof` with `name`.
    ///
    /// A tyrus type answers with its own name, so the set of producible strings
    /// is not a fixed table: `i32[]`, `Point` and `string?` are all answers a
    /// program can get. A name is accepted when it is a type this program has,
    /// which keeps `"String"` an error while letting `"i32[]"` through.
    fn is_producible_typeof_name(&self, name: &str) -> bool {
        if let Some(element) = name.strip_suffix("[]") {
            return self.is_producible_typeof_name(element);
        }
        if let Some(inner) = name.strip_suffix('?') {
            return self.is_producible_typeof_name(inner);
        }
        crate::typeof_category::is_typeof_category(name)
            || self.interfaces.contains_key(name)
            || self.type_aliases.contains_key(name)
            || self.enums.contains_key(name)
    }

    /// The type of a value that cannot be stored in `unknown`, when `expected`
    /// is `unknown`.
    ///
    /// An `unknown` value is a tagged scalar at run time (see
    /// [`crate::typeof_category`]): a composite value has no representation in
    /// it, and storing one used to write past the slot reserved for it.
    fn unknown_unrepresentable_value(&self, expected: &Type, actual: &ValueType) -> Option<String> {
        let targets_unknown = match transparent_type(expected) {
            Type::Unknown => true,
            Type::Union(variants) => variants
                .iter()
                .any(|variant| matches!(transparent_type(variant), Type::Unknown)),
            _ => false,
        };
        if !targets_unknown {
            return None;
        }
        self.first_unrepresentable_in_unknown(actual)
    }

    fn first_unrepresentable_in_unknown(&self, actual: &ValueType) -> Option<String> {
        match actual {
            ValueType::Known(ty) => {
                let resolved = match transparent_type(ty) {
                    Type::Named(name) => self.type_aliases.get(name).unwrap_or(ty),
                    other => other,
                };
                (!crate::typeof_category::is_unknown_representable(transparent_type(resolved)))
                    .then(|| actual.display())
            }
            ValueType::Union(variants) => variants
                .iter()
                .find_map(|variant| self.first_unrepresentable_in_unknown(variant)),
            ValueType::Null | ValueType::Object(_) | ValueType::Array(_) => Some(actual.display()),
            ValueType::IntegerLiteral
            | ValueType::NegativeIntegerLiteral
            | ValueType::UnsignedIntegerLiteral
            | ValueType::FloatLiteral
            | ValueType::Unknown
            | ValueType::Error => None,
        }
    }

    /// Checks `terms[0] ops[0] terms[1] ops[1] terms[2] ...` (chained
    /// comparison sugar, `a < b < c`). Each term is checked exactly once
    /// (`terms.iter().map(check_expr)`), then every adjacent pair is checked
    /// with the same rule `check_binary` uses for a plain two-term
    /// comparison -- reusing the already-computed types rather than
    /// re-checking a term for each pair it appears in, which would double
    /// diagnostics and, for the borrow checker downstream, double-count the
    /// read.
    fn check_chained_comparison(&mut self, terms: &[Expr], ops: &[BinOp]) -> ValueType {
        let term_types: Vec<ValueType> = terms.iter().map(|term| self.check_expr(term)).collect();
        for (i, op) in ops.iter().enumerate() {
            let left = &terms[i];
            let right = &terms[i + 1];
            let left_ty = &term_types[i];
            let right_ty = &term_types[i + 1];
            match op {
                BinOp::Gt | BinOp::Lt | BinOp::Gte | BinOp::Lte => {
                    self.numeric_result("comparison", left_ty, right_ty, left, right);
                }
                BinOp::Eq => {
                    if !types_overlap(left_ty, right_ty) {
                        self.error(
                            "E0308",
                            format!(
                                "cannot compare `{}` with `{}`",
                                left_ty.display(),
                                right_ty.display()
                            ),
                            expression_subject(right),
                        );
                    }
                }
                _ => unreachable!("chained comparisons only ever use <, <=, >, >=, =="),
            }
            self.warn_validator_fact_condition(op, left, right);
        }
        ValueType::Known(Type::Bool)
    }

    /// Empties the handler stacks for a function or closure body and returns
    /// what they held, so an effect inside the body is never reported as caught
    /// by a `try` that belongs to the code around the declaration. The four
    /// stacks move together because `check_unhandled_effect` indexes them in
    /// lockstep.
    fn take_enclosing_try_handlers(&mut self) -> TryHandlers {
        (
            std::mem::take(&mut self.try_catch_type),
            std::mem::take(&mut self.try_body_suspends),
            std::mem::take(&mut self.try_catch_suspends),
            std::mem::take(&mut self.try_finally_suspends),
        )
    }

    fn restore_enclosing_try_handlers(&mut self, handlers: TryHandlers) {
        let (catch_types, body_suspends, catch_suspends, finally_suspends) = handlers;
        self.try_catch_type = catch_types;
        self.try_body_suspends = body_suspends;
        self.try_catch_suspends = catch_suspends;
        self.try_finally_suspends = finally_suspends;
    }

    fn check_unhandled_effect(
        &mut self,
        effect: &Type,
        operation: &str,
        span: Span,
        synchronous: bool,
    ) {
        // An error carries its type, and a `catch` that does not name it passes
        // it on, so the innermost `try` of this function whose `catch` names the
        // effect is the one that handles it. That holds for a rejected `await`
        // too: the asynchronous lowering passes it to the next `try` out.
        let effect_is_error = self.type_extends_error(effect);
        let catches = |catch_type: &Type| {
            catch_type == effect
                || matches!(catch_type, Type::Union(types) if types.contains(effect))
                || (effect_is_error && matches!(catch_type, Type::Named(name) if name == "Error"))
        };
        let awaited = self.awaited_operand == Some(span);
        let dispatched = synchronous && !awaited;
        let catching_try = if dispatched || awaited {
            self.try_catch_type.iter().rposition(catches)
        } else {
            self.try_catch_type
                .len()
                .checked_sub(1)
                .filter(|index| catches(&self.try_catch_type[*index]))
        };
        let caught = catching_try.is_some();
        let propagated = self
            .current_throws
            .last()
            .is_some_and(|types| types.contains(effect));
        if dispatched && (caught || propagated) {
            self.refuse_throw_past_awaiting_finally(effect, operation, span, catching_try);
        }
        if !caught && !propagated {
            self.error_at(
                "E3011",
                format!(
                    "{operation} may throw `{effect}`; catch it or add `throws {effect}` to the enclosing function"
                ),
                span,
            );
        }
    }

    /// Whether a value of `ty` is an `Error` a `catch (error)` handles: a native
    /// module error, or an interface that extends `Error`.
    fn type_extends_error(&self, ty: &Type) -> bool {
        // An import alias (`import { FsError as FileError }`) names the module
        // error it stands for.
        let resolved = match ty {
            Type::Named(name) => match self.type_aliases.get(name) {
                Some(aliased @ Type::Named(_)) => aliased,
                _ => ty,
            },
            _ => ty,
        };
        matches!(resolved, Type::Named(name) if name != "Error"
            && (crate::builtin_interfaces::native_error_extends_error(name)
                || self.generic_defs.interface_extends(name, "Error")))
    }

    /// The variants of a union with every named interface replaced by its
    /// fields, so a field shared by `FsError | StreamError` is found the same
    /// way as one shared by two object literal types.
    fn union_variants_with_interface_fields(&self, variants: &[Type]) -> Vec<Type> {
        variants
            .iter()
            .map(|variant| match variant {
                Type::Named(name) => self
                    .interfaces
                    .get(name)
                    .map(|fields| Type::Object(fields.clone()))
                    .unwrap_or_else(|| variant.clone()),
                _ => variant.clone(),
            })
            .collect()
    }

    fn static_object_projection_keys(
        &mut self,
        argument: &Expr,
        method: &str,
    ) -> Option<Vec<StaticProjectionKey>> {
        if let ExprKind::ArrayLit(elements) = argument.kind() {
            let mut keys = Vec::with_capacity(elements.len());
            let mut valid = true;
            for element in elements {
                self.check_expr(element);
                if let ExprKind::StrLit(name) = element.kind() {
                    keys.push(StaticProjectionKey {
                        name: name.clone(),
                        span: element.span,
                    });
                } else {
                    self.error_at(
                        "E0308",
                        format!("`{method}` requires string literal field names"),
                        element.span,
                    );
                    valid = false;
                }
            }
            return valid.then_some(keys);
        }

        let argument_ty = self.check_expr(argument);
        let Some(names) = static_object_projection_key_names(&argument_ty) else {
            self.error_at(
                "E0308",
                format!(
                    "`{method}` requires an array whose element type is a finite union of string literal field names"
                ),
                argument.span,
            );
            return None;
        };
        Some(
            names
                .into_iter()
                .map(|name| StaticProjectionKey {
                    name,
                    span: argument.span,
                })
                .collect(),
        )
    }

    /// Whether `===` has no meaning for this type, and whether an `equals`
    /// method exists to point at instead.
    ///
    /// Arrays and objects are compared by their contents, which the operator
    /// does not do. Every array has `equals`; an object has one only when its
    /// interface qualifies as a data interface, so the help says something
    /// else when it does not.
    fn compared_by_contents(&self, ty: &ValueType) -> Option<(&'static str, bool)> {
        match ty {
            ValueType::Known(Type::Array(_)) => Some(("arrays", true)),
            ValueType::Known(Type::Named(name)) if self.interfaces.contains_key(name) => {
                Some(("objects", self.data_interfaces.contains(name)))
            }
            _ => None,
        }
    }

    fn check_jwt_claim_type(&mut self, claim_type: &Type, method: &str) {
        let fields = match claim_type {
            Type::Named(name) => self.interfaces.get(name).cloned().or_else(|| {
                self.type_aliases.get(name).and_then(|alias| match alias {
                    Type::Object(fields) => Some(fields.clone()),
                    _ => None,
                })
            }),
            Type::Object(fields) => Some(fields.clone()),
            _ => None,
        };
        let Some(fields) = fields else {
            self.error(
                "E3279",
                format!(
                    "`jwt.{method}` requires a typed object for JWT claims, found `{claim_type}`"
                ),
                Some(method),
            );
            return;
        };
        for field in fields {
            let field_type = if field.optional {
                Type::Optional(Box::new(field.ty.clone()))
            } else {
                field.ty.clone()
            };
            if !jwt_claim_field_type_supported(&field_type) {
                self.error(
                    "E3280",
                    format!(
                        "JWT claim field `{}` uses unsupported type `{}`; supported fields are `string`, `boolean`, `decimal`, finite `f32`/`f64`, and `i32`/`i64`/`u32`/`u64`",
                        field.name, field_type
                    ),
                    Some(method),
                );
            }
        }
    }

    // One narrowing kind per parameter, and they are independent: an `if` can
    // narrow a null, a `Result`, a `typeof`, a discriminant and an `is` at once.
    // Bundling them into a struct would name the same set twice.
    #[allow(clippy::too_many_arguments)]
    fn check_narrowed_block(
        &mut self,
        statements: &[Stmt],
        null_narrowing: Option<&(String, bool)>,
        result_narrowing: Option<&ResultNarrowing>,
        typeof_narrowing: Option<&(String, String, bool)>,
        discriminant_narrowing: Option<&DiscriminantNarrowing>,
        is_narrowing: Option<&(String, Type, bool)>,
        then_branch: bool,
        definitely_executes: bool,
    ) {
        self.push_scope();
        if let Some((name, non_null_in_then)) = null_narrowing {
            if *non_null_in_then == then_branch && name.contains('.') {
                self.narrow_field_path(name);
            }
            if *non_null_in_then == then_branch {
                if let Some(symbol) = self.lookup(name).cloned() {
                    if let ValueType::Known(Type::Optional(inner)) = symbol.ty.clone() {
                        self.declare(
                            name,
                            Symbol {
                                ty: ValueType::Known(*inner),
                                ..symbol
                            },
                        );
                    }
                }
            }
        }
        if let Some(narrowing) = result_narrowing {
            if narrowing.success_in_then == then_branch {
                if let Some(symbol) = self.lookup(&narrowing.name).cloned() {
                    if let ValueType::Known(Type::Result { success, .. }) = symbol.ty {
                        self.declare(
                            &narrowing.name,
                            Symbol {
                                ty: ValueType::Known(*success),
                                ..symbol
                            },
                        );
                    }
                }
            } else if let Some(symbol) = self.lookup(&narrowing.name).cloned() {
                if let ValueType::Known(Type::Result { error, .. }) = symbol.ty {
                    self.declare(
                        &narrowing.name,
                        Symbol {
                            ty: ValueType::Known(*error),
                            ..symbol
                        },
                    );
                }
            }
        }
        if let Some((name, type_name, is_type_in_then)) = typeof_narrowing {
            if let Some(symbol) = self.lookup(name).cloned() {
                if let ValueType::Known(current_ty) = &symbol.ty {
                    if let Some(narrowed_ty) =
                        narrowed_typeof_type(current_ty, type_name, *is_type_in_then == then_branch)
                    {
                        self.declare(
                            name,
                            Symbol {
                                ty: ValueType::Known(narrowed_ty),
                                ..symbol
                            },
                        );
                    }
                }
            }
        }
        if let Some(narrowing) = discriminant_narrowing {
            if let Some(symbol) = self.lookup(&narrowing.name).cloned() {
                if let ValueType::Known(current_ty) = &symbol.ty {
                    if let Some(narrowed_ty) = self.narrowed_discriminant_type(
                        current_ty,
                        &narrowing.field,
                        &narrowing.literal,
                        narrowing.matches_in_then == then_branch,
                    ) {
                        self.declare(
                            &narrowing.name,
                            Symbol {
                                ty: ValueType::Known(narrowed_ty),
                                ..symbol
                            },
                        );
                    }
                }
            }
        }
        if let Some((name, target_type, narrow_in_then)) = is_narrowing {
            if *narrow_in_then == then_branch {
                if let Some(symbol) = self.lookup(name).cloned() {
                    if let ValueType::Known(current_ty) = &symbol.ty {
                        // `error is FsError` on an `Error` narrows to the subtype:
                        // a caught `Error` keeps the value it was.
                        let narrowed = self
                            .narrowed_error_subtype(current_ty, target_type)
                            .or_else(|| narrowed_is_type(current_ty, target_type, true));
                        if let Some(narrowed_ty) = narrowed {
                            self.declare(
                                name,
                                Symbol {
                                    ty: ValueType::Known(narrowed_ty),
                                    ..symbol
                                },
                            );
                        }
                    }
                }
            } else {
                if let Some(symbol) = self.lookup(name).cloned() {
                    if let ValueType::Known(current_ty) = &symbol.ty {
                        if let Some(narrowed_ty) = narrowed_is_type(current_ty, target_type, false)
                        {
                            self.declare(
                                name,
                                Symbol {
                                    ty: ValueType::Known(narrowed_ty),
                                    ..symbol
                                },
                            );
                        }
                    }
                }
            }
        }
        if !definitely_executes {
            self.branch_depth += 1;
        }
        for statement in statements {
            self.check_stmt(statement);
        }
        if !definitely_executes {
            self.branch_depth -= 1;
        }
        self.pop_scope();
    }

    fn narrowed_discriminant_type(
        &self,
        current: &Type,
        field: &str,
        literal: &Expr,
        matches_branch: bool,
    ) -> Option<Type> {
        let variants = self.union_variants(current)?;
        let narrowed = variants
            .into_iter()
            .filter(|variant| {
                variant_discriminant_matches(variant, field, literal) == matches_branch
            })
            .collect::<Vec<_>>();
        type_from_narrowed_variants(narrowed)
    }

    fn union_variants(&self, ty: &Type) -> Option<Vec<Type>> {
        match transparent_type(ty) {
            Type::Union(variants) => Some(variants.clone()),
            Type::Named(name) => match self.type_aliases.get(name).map(transparent_type) {
                Some(Type::Union(variants)) => Some(variants.clone()),
                _ => None,
            },
            _ => None,
        }
    }

    /// Built-in conversion helpers: `String(x)` renders any primitive to a
    /// string; `Number`/`parseFloat` parse to `f64?`, `parseInt` to `i64?`, and
    /// `parseDecimal` to `decimal?`
    /// (`null` when the text does not parse).
    fn check_conversion_builtin(&mut self, callee: &str, args: &[Expr]) -> Option<ValueType> {
        let (arity, arg_ty, ret): (usize, Option<Type>, Type) = match callee {
            "String" => (1, None, Type::Str),
            "Number" | "parseFloat" => (1, Some(Type::Str), Type::Optional(Box::new(Type::F64))),
            "parseInt" => (1, Some(Type::Str), Type::Optional(Box::new(Type::I64))),
            "parseDecimal" => (1, Some(Type::Str), Type::Optional(Box::new(Type::Decimal))),
            _ => return None,
        };
        if args.len() != arity {
            self.error(
                "E0061",
                format!(
                    "`{callee}` expects {arity} argument(s), but {} were provided",
                    args.len()
                ),
                Some(callee),
            );
        }
        for arg in args {
            let actual = self.check_expr(arg);
            match &arg_ty {
                Some(expected) => {
                    self.require_assignable(expected, &actual, callee, "E0308");
                }
                // `String(x)` accepts any primitive scalar.
                None => {
                    let ok = matches!(
                        transparent_value_type(&actual),
                        Some(Type::Str | Type::Bool)
                    ) || matches!(&actual, ValueType::Known(ty) if is_integer_type(transparent_type(ty)) || is_float_type(transparent_type(ty)))
                        || matches!(
                            actual,
                            ValueType::IntegerLiteral
                                | ValueType::NegativeIntegerLiteral
                                | ValueType::UnsignedIntegerLiteral
                                | ValueType::FloatLiteral
                        );
                    if !ok && !matches!(actual, ValueType::Error | ValueType::Unknown) {
                        self.error(
                            "E0277",
                            format!(
                                "`String` accepts a primitive value, found `{}`",
                                actual.display()
                            ),
                            expression_subject(arg),
                        );
                    }
                }
            }
        }
        Some(ValueType::Known(ret))
    }

    /// Floating-point predicates available without an import.
    fn check_float_predicate_builtin(&mut self, callee: &str, args: &[Expr]) -> Option<ValueType> {
        if callee != "isNaN" {
            return None;
        }
        if args.len() != 1 {
            self.error(
                "E0061",
                format!(
                    "`isNaN` expects 1 argument, but {} were provided",
                    args.len()
                ),
                Some(callee),
            );
        }
        for arg in args {
            let actual = self.check_expr(arg);
            let is_float = matches!(actual, ValueType::FloatLiteral)
                || matches!(&actual, ValueType::Known(ty) if is_float_type(transparent_type(ty)));
            if !is_float && !matches!(actual, ValueType::Error | ValueType::Unknown) {
                self.error(
                    "E0277",
                    format!(
                        "`isNaN` expects a floating-point value, found `{}`",
                        actual.display()
                    ),
                    expression_subject(arg),
                );
            }
        }
        Some(ValueType::Known(Type::Bool))
    }

    /// Built-in test assertions: `assert(cond, message?)` and `assertEqual(a, b)`
    /// (scalars). On failure they throw a string caught by the `tyrus test`
    /// harness. Return `void`.
    fn check_assert_builtin(&mut self, callee: &str, args: &[Expr]) -> Option<ValueType> {
        match callee {
            "assert" => {
                if args.is_empty() || args.len() > 2 {
                    self.error(
                        "E0061",
                        format!(
                            "`assert` expects 1 or 2 arguments, but {} were provided",
                            args.len()
                        ),
                        Some(callee),
                    );
                }
                if let Some(condition) = args.first() {
                    let actual = self.check_expr(condition);
                    self.require_assignable(&Type::Bool, &actual, callee, "E0308");
                }
                if let Some(message) = args.get(1) {
                    let actual = self.check_expr(message);
                    self.require_assignable(&Type::Str, &actual, callee, "E0308");
                }
                Some(ValueType::Known(Type::Void))
            }
            "assertEqual" => {
                if args.len() != 2 {
                    self.error(
                        "E0061",
                        format!(
                            "`assertEqual` expects 2 arguments, but {} were provided",
                            args.len()
                        ),
                        Some(callee),
                    );
                }
                if let (Some(left_expr), Some(right_expr)) = (args.first(), args.get(1)) {
                    let left = self.check_expr(left_expr);
                    let left_ty = value_type_to_type(&left).unwrap_or(Type::Unknown);
                    if !is_collection_key_type(&left_ty)
                        && !matches!(left, ValueType::Error | ValueType::Unknown)
                    {
                        self.check_expr(right_expr);
                        self.error(
                            "E0277",
                            format!(
                                "`assertEqual` compares scalar values, found `{}`",
                                left.display()
                            ),
                            expression_subject(left_expr),
                        );
                    } else {
                        let actual = self.check_expr_as(right_expr, &left_ty);
                        self.require_assignable(&left_ty, &actual, callee, "E0308");
                    }
                }
                Some(ValueType::Known(Type::Void))
            }
            // `assertThrows(fn)` / `assertThrows(fn, expectedMessage)`. The
            // callee must declare what it throws: without a `throws` clause
            // there is no type to catch, and silently accepting it would make
            // the assertion pass for a function that never throws at all.
            "assertThrows" => {
                if args.is_empty() || args.len() > 2 {
                    self.error(
                        "E0061",
                        format!(
                            "`assertThrows` expects 1 or 2 arguments, but {} were provided",
                            args.len()
                        ),
                        Some(callee),
                    );
                    return Some(ValueType::Known(Type::Void));
                }
                let thrown = self.assert_throws_thrown_type(&args[0], "assertThrows");
                if let (Some(expected), Some(thrown)) = (args.get(1), thrown.as_ref()) {
                    let actual = self.check_expr(expected);
                    // Only a thrown `string` can be compared to a literal
                    // message; anything else has no defined textual form.
                    if matches!(thrown, Type::Str) {
                        self.require_assignable(&Type::Str, &actual, callee, "E0308");
                    } else {
                        self.error(
                            "E0308",
                            format!(
                                "`assertThrows` can only compare a message when the value thrown is a `string`, but `{}` is thrown",
                                thrown
                            ),
                            expression_subject(&args[0]),
                        );
                    }
                }
                Some(ValueType::Known(Type::Void))
            }
            _ => None,
        }
    }

    /// `print(...)`, `printRaw(...)`, `printCR(...)`, `printError(...)` and
    /// `printWarn(...)`: ambient global aliases for the `console` family.
    /// `print` appends `\n`; `printRaw` does not; `printCR` also does not,
    /// and additionally erases the previous line first (in a terminal);
    /// `printError` and `printWarn` route to stderr like `console.error` and
    /// `console.warn`. Every argument must be printable, using the same rule
    /// as `console.log` (`is_console_value`). No arity limit, matching
    /// `console.log("...")` taking any number of arguments.
    fn check_print_builtin(&mut self, callee: &str, args: &[Expr]) -> Option<ValueType> {
        if !matches!(
            callee,
            "print" | "printError" | "printWarn" | "printRaw" | "printCR"
        ) {
            return None;
        }
        for arg in args {
            let ty = self.check_expr(arg);
            if !is_console_value(&ty) {
                self.error(
                    "E0277",
                    format!("`{callee}` does not support type `{}`", ty.display()),
                    expression_subject(arg),
                );
            }
        }
        Some(ValueType::Known(Type::Void))
    }

    /// The single type `expr` throws, for `assertThrows`. Reports the reason
    /// and returns `None` when the argument cannot be used.
    fn assert_throws_thrown_type(&mut self, expr: &Expr, subject: &str) -> Option<Type> {
        let ExprKind::Ident(name) = expr.kind() else {
            self.error_on_expr(
                "E0277",
                format!("`{subject}` expects the name of a function that declares `throws`"),
                expr,
            );
            return None;
        };
        // `assertThrows` validates the function through its declared effects
        // instead of the ordinary expression-read path. The identifier is
        // nevertheless evaluated by the assertion, so retain its import use.
        self.mark_used(name);
        // Calling it is what the assertion does, so the arity must be zero.
        if let Some(Type::Function { params, .. }) = self
            .lookup(name)
            .and_then(|symbol| value_type_to_type(&symbol.ty))
        {
            if !params.is_empty() {
                self.error_on_expr(
                    "E0061",
                    format!(
                        "`{subject}` calls `{name}` with no arguments, but it requires {}",
                        params.len()
                    ),
                    expr,
                );
                return None;
            }
        }
        let effects = self.fn_throws.get(name).cloned().unwrap_or_default();
        match effects.len() {
            0 => {
                self.error_on_expr(
                    "E0277",
                    format!(
                        "`{name}` does not declare `throws`, so it cannot be asserted to throw"
                    ),
                    expr,
                );
                None
            }
            1 => Some(effects[0].clone()),
            _ => {
                self.error_on_expr(
                    "E0277",
                    format!(
                        "`{subject}` needs a single thrown type, but `{name}` declares {}",
                        effects.len()
                    ),
                    expr,
                );
                None
            }
        }
    }

    fn numeric_result(
        &mut self,
        operator: &str,
        left: &ValueType,
        right: &ValueType,
        left_expr: &Expr,
        right_expr: &Expr,
    ) -> ValueType {
        if !is_numeric(left) || !is_numeric(right) {
            return self.binary_mismatch(operator, left, right, left_expr, right_expr);
        }
        match (left, right) {
            // A negative integer literal (`-8`) combines like an integer literal;
            // it just cannot inhabit an unsigned type, so it is paired only with
            // signed known types below.
            (
                ValueType::IntegerLiteral | ValueType::NegativeIntegerLiteral,
                ValueType::IntegerLiteral | ValueType::NegativeIntegerLiteral,
            ) => ValueType::Known(Type::I32),
            (ValueType::UnsignedIntegerLiteral, ValueType::UnsignedIntegerLiteral) => {
                ValueType::Known(Type::U128)
            }
            (ValueType::FloatLiteral, ValueType::FloatLiteral) => ValueType::Known(Type::F64),
            (ValueType::Known(left), ValueType::Known(right))
                if transparent_type(left) == transparent_type(right) =>
            {
                ValueType::Known(transparent_type(left).clone())
            }
            (ValueType::Known(ty), ValueType::IntegerLiteral)
            | (ValueType::IntegerLiteral, ValueType::Known(ty))
                if is_integer_type(transparent_type(ty)) =>
            {
                ValueType::Known(transparent_type(ty).clone())
            }
            (ValueType::Known(ty), ValueType::NegativeIntegerLiteral)
            | (ValueType::NegativeIntegerLiteral, ValueType::Known(ty))
                if matches!(
                    transparent_type(ty),
                    Type::I8 | Type::I16 | Type::I32 | Type::I64 | Type::I128 | Type::Isize
                ) =>
            {
                ValueType::Known(transparent_type(ty).clone())
            }
            (ValueType::Known(ty), ValueType::UnsignedIntegerLiteral)
            | (ValueType::UnsignedIntegerLiteral, ValueType::Known(ty))
                if matches!(transparent_type(ty), Type::U128) =>
            {
                ValueType::Known(Type::U128)
            }
            (ValueType::Known(ty), ValueType::FloatLiteral)
            | (ValueType::FloatLiteral, ValueType::Known(ty))
                if is_float_type(transparent_type(ty)) =>
            {
                ValueType::Known(transparent_type(ty).clone())
            }
            (ValueType::Unknown, _) | (_, ValueType::Unknown) => ValueType::Unknown,
            (ValueType::Error, _) | (_, ValueType::Error) => ValueType::Error,
            _ => self.binary_mismatch(operator, left, right, left_expr, right_expr),
        }
    }

    fn check_compound_assignment(
        &mut self,
        name: &str,
        target: &Type,
        value: &ValueType,
        op: &crate::ast::AssignOp,
    ) {
        if matches!(
            op,
            crate::ast::AssignOp::AndAssign | crate::ast::AssignOp::OrAssign
        ) {
            if !matches!(target, Type::Bool) {
                self.error(
                    "E0368",
                    format!("logical assignment is not supported for `{name}`"),
                    Some(name),
                );
                return;
            }
            self.require_assignable(&Type::Bool, value, name, "E0308");
            return;
        }
        if matches!(op, crate::ast::AssignOp::NullCoalesceAssign) {
            if !matches!(target, Type::Optional(_)) {
                self.error(
                    "E0368",
                    format!("nullish assignment is not supported for `{name}`"),
                    Some(name),
                );
                return;
            }
            self.require_assignable(target, value, name, "E0308");
            return;
        }
        if matches!(
            op,
            crate::ast::AssignOp::BitAndAssign
                | crate::ast::AssignOp::BitOrAssign
                | crate::ast::AssignOp::BitXorAssign
                | crate::ast::AssignOp::ShlAssign
                | crate::ast::AssignOp::ShrAssign
                | crate::ast::AssignOp::UShrAssign
        ) {
            if !is_integer_type(target) {
                self.error(
                    "E0368",
                    format!("bitwise assignment is not supported for `{name}`"),
                    Some(name),
                );
                return;
            }
            self.require_assignable(target, value, name, "E0308");
            return;
        }
        if matches!(op, crate::ast::AssignOp::AddAssign)
            && is_string(&ValueType::known(target))
            && is_string(value)
        {
            return;
        }
        if !is_numeric(&ValueType::known(target)) || !is_numeric(value) {
            self.error(
                "E0368",
                format!("compound assignment is not supported for `{name}`"),
                Some(name),
            );
            return;
        }
        self.require_assignable(target, value, name, "E0308");
    }

    fn require_assignable(
        &mut self,
        expected: &Type,
        actual: &ValueType,
        subject: &str,
        code: &'static str,
    ) {
        self.require_assignable_with_range_preference(expected, actual, subject, code, false);
    }

    fn require_assignable_on_declaration(
        &mut self,
        expected: &Type,
        actual: &ValueType,
        subject: &str,
        code: &'static str,
    ) {
        self.require_assignable_with_range_preference(expected, actual, subject, code, true);
    }

    fn require_assignable_with_range_preference(
        &mut self,
        expected: &Type,
        actual: &ValueType,
        subject: &str,
        code: &'static str,
        prefer_declaration: bool,
    ) {
        if let ValueType::Known(Type::Throws { effects, .. }) = actual {
            let declared = match expected {
                Type::Throws { effects, .. } => effects.clone(),
                _ => Vec::new(),
            };
            let undeclared = effects
                .iter()
                .filter(|effect| !declared.contains(effect))
                .map(ToString::to_string)
                .collect::<Vec<_>>();
            if !undeclared.is_empty()
                && matches!(
                    transparent_type(expected),
                    Type::Function { .. } | Type::GenericFunction { .. }
                )
            {
                let undeclared = undeclared.join(" | ");
                self.error_on_declaration(
                    "E3298",
                    format!(
                        "a function that throws `{undeclared}` cannot be used as `{expected}`, which does not declare it; write the type as `{expected} throws {undeclared}`"
                    ),
                    Some(subject),
                );
                return;
            }
        }
        if let Some(found) = self.unknown_unrepresentable_value(expected, actual) {
            // Only a named type is worth suggesting: the display of a literal
            // (`integer literal[]`) is not something the author can write.
            let suggestion = match actual {
                ValueType::Known(_) => {
                    format!("give `{subject}` a type that describes the value, such as `{found}`")
                }
                _ => format!("give `{subject}` a type that describes the value"),
            };
            self.error_on_declaration_with_help(
                "E0794",
                format!("cannot store a value of type `{found}` in `unknown`"),
                Some(subject),
                vec![
                    format!("`unknown` holds only `string`, `boolean`, `char`, numeric and `decimal` values, and `{found}` is none of them"),
                    suggestion,
                ],
            );
            return;
        }
        if let Some(extra) = self.excess_object_field(expected, actual) {
            self.error(
                "E2353",
                format!("object literal specifies unknown property `{extra}`"),
                Some(&extra),
            );
            return;
        }
        if let Some((field, expected_ty, actual_ty)) =
            self.object_field_type_mismatch(expected, actual)
        {
            self.error(
                code,
                format!(
                    "type mismatch for `{field}`: expected `{expected_ty}`, found `{}`",
                    actual_ty.display()
                ),
                Some(&field),
            );
            return;
        }
        if let Some((target, missing)) = self.missing_object_field(expected, actual) {
            self.error_on_declaration(
                "E2741",
                format!("property `{missing}` is missing in object literal for type `{target}`"),
                Some(subject),
            );
            return;
        }
        if !self.is_assignable(expected, actual) {
            if matches!(actual, ValueType::NegativeIntegerLiteral)
                && is_unsigned_integer_type(transparent_type(expected))
            {
                self.error_on_declaration(
                    code,
                    format!(
                        "negative integer literal cannot be assigned to unsigned type `{expected}`; use `i32`, `i64`, `i128`, or `isize` for negative values"
                    ),
                    Some(subject),
                );
                return;
            }
            // tyrus interfaces are nominal: distinct interface names are not
            // interchangeable even with matching fields. When the value would
            // satisfy the target structurally, say so and point to the fix.
            if let (Type::Named(expected_name), ValueType::Known(Type::Named(actual_name))) =
                (transparent_type(expected), actual)
            {
                if expected_name != actual_name
                    && self.interface_structurally_satisfies(actual_name, expected_name)
                {
                    self.error_on_declaration(
                        code,
                        format!(
                            "`{actual_name}` is not assignable to `{expected_name}`: tyrus interfaces are nominal, so distinct interface names are separate types even with the same fields; build a `{expected_name}` value directly (its fields are available on `{actual_name}`), or use one shared interface type for both"
                        ),
                        Some(subject),
                    );
                    return;
                }
            }
            let message = format!(
                "type mismatch for `{subject}`: expected `{expected}`, found `{}`",
                actual.display()
            );
            if prefer_declaration {
                self.error_on_declaration(code, message, Some(subject));
            } else {
                self.error(code, message, Some(subject));
            }
        }
    }

    /// Whether the interface `actual_name` has every field that `expected_name`
    /// requires, with assignable types, i.e. it would satisfy `expected_name`
    /// under structural typing (which tyrus deliberately does not use between
    /// named interfaces).
    fn interface_structurally_satisfies(&self, actual_name: &str, expected_name: &str) -> bool {
        match (
            self.interfaces.get(expected_name),
            self.interfaces.get(actual_name),
        ) {
            (Some(expected_fields), Some(actual_fields)) => {
                object_type_fields_assignable(expected_fields, actual_fields)
            }
            _ => false,
        }
    }

    fn require_bool(&mut self, actual: &ValueType, context: &str) {
        if !self.is_assignable(&Type::Bool, actual)
            && !is_optional_value(actual)
            && !is_result_value(actual)
        {
            self.error(
                "E0308",
                format!(
                    "{context} must have type `boolean`, found `{}`",
                    actual.display()
                ),
                expression_subject_name(context),
            );
        }
    }

    fn require_mutable_numeric_target(&mut self, target: &Expr, ty: &ValueType) {
        let name = expression_subject(target);
        if let Some(name) = name {
            match self.lookup(name) {
                None => {
                    self.error(
                        "E0425",
                        format!("cannot assign to undeclared identifier `{name}`"),
                        Some(name),
                    );
                }
                Some(sym) if !sym.mutable => {
                    self.error(
                        "E0384",
                        format!("cannot mutate immutable variable `{name}` through `++`/`--`"),
                        Some(name),
                    );
                }
                _ => {}
            }
        }
        if !is_numeric(ty) {
            self.error(
                "E0308",
                format!(
                    "operand of `++`/`--` must be a number, found `{}`",
                    ty.display()
                ),
                expression_subject(target),
            );
        }
    }

    /// Whether a value is a struct, an interface or an inline object type,
    /// as opposed to an array, a map, or a scalar.
    ///
    /// This is what decides whether a string index is a field name or a
    /// run-time key. A `Record<string, T>` is deliberately excluded: it is a
    /// hash map, and `m["k"]` on one is a lookup that can miss, which is a
    /// different operation with a different result type (`V?`).
    fn is_struct_like(&self, value: &ValueType) -> bool {
        match value {
            ValueType::Known(ty) => match transparent_type(ty) {
                Type::Object(_) => true,
                Type::Named(name) => {
                    self.interfaces.contains_key(name)
                        || matches!(self.type_aliases.get(name), Some(Type::Object(_)))
                }
                _ => false,
            },
            ValueType::Object(_) => true,
            _ => false,
        }
    }

    /// The statically known element count for an indexed expression, if the
    /// array's length is fixed and stable: a binding initialized from an array
    /// literal and never mutated, or an array literal indexed in place.
    fn known_array_len(&self, object: &Expr, object_ty: &ValueType) -> Option<usize> {
        if let ExprKind::Ident(name) = object.kind() {
            if let Some(len) = self.lookup(name).and_then(|symbol| symbol.array_len) {
                return Some(len);
            }
        }
        match object_ty {
            ValueType::Array(values) => Some(values.len()),
            _ => None,
        }
    }

    /// Whether array length tracking cannot be trusted at this point: inside a
    /// conditionally-executed block or a nested closure, a mutation may run an
    /// unknown number of times (or not at all), so exact deltas do not hold.
    fn is_length_volatile(&self) -> bool {
        self.branch_depth > 0 || self.fn_depth > 1
    }

    /// The result of a condition made only from integer constants. This is
    /// intentionally small: it exists to retain definite array lengths across
    /// an unconditional branch, not to turn the type checker into a general
    /// constant evaluator.
    fn known_integer_condition(&self, expr: &Expr) -> Option<bool> {
        match expr.kind() {
            ExprKind::BoolLit(value) => Some(*value),
            ExprKind::BinOp { left, op, right } => {
                let left = self.known_integer_value(left)?;
                let right = self.known_integer_value(right)?;
                match op {
                    crate::ast::BinOp::Eq => Some(left == right),
                    crate::ast::BinOp::Neq => Some(left != right),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn known_integer_value(&self, expr: &Expr) -> Option<i128> {
        match expr.kind() {
            ExprKind::IntLit(value) => Some(*value),
            ExprKind::UIntLit(value) => i128::try_from(*value).ok(),
            ExprKind::Neg(inner) => self.known_integer_value(inner).and_then(i128::checked_neg),
            ExprKind::Ident(name) => self
                .constant_integers
                .iter()
                .rev()
                .find_map(|scope| scope.get(name))
                .copied()
                .flatten(),
            _ => None,
        }
    }

    fn record_constant_integer(&mut self, name: &str, mutable: bool, value: Option<&Expr>) {
        let value = (!mutable)
            .then(|| value.and_then(|value| self.known_integer_value(value)))
            .flatten();
        self.constant_integers
            .last_mut()
            .expect("the root constant scope is always present")
            .insert(name.to_string(), value);
    }

    fn array_length_snapshot(&self) -> Vec<HashMap<String, Option<usize>>> {
        self.scopes
            .iter()
            .map(|scope| {
                scope
                    .iter()
                    .map(|(name, symbol)| (name.clone(), symbol.array_len))
                    .collect()
            })
            .collect()
    }

    fn restore_array_lengths(&mut self, snapshot: &[HashMap<String, Option<usize>>]) {
        debug_assert_eq!(self.scopes.len(), snapshot.len());
        for (scope, lengths) in self.scopes.iter_mut().zip(snapshot) {
            for (name, symbol) in scope {
                if let Some(length) = lengths.get(name) {
                    symbol.array_len = *length;
                }
            }
        }
    }

    /// Set (or clear) a binding's statically known length. Walks outward to the
    /// binding's scope so a mutation in an inner block updates the outer length.
    fn set_array_len(&mut self, name: &str, len: Option<usize>) {
        for scope in self.scopes.iter_mut().rev() {
            if let Some(symbol) = scope.get_mut(name) {
                symbol.array_len = len;
                return;
            }
        }
    }

    /// Drop a binding's known length unconditionally (used for mutable borrows,
    /// which can resize the array elsewhere).
    fn invalidate_array_len(&mut self, name: &str) {
        self.set_array_len(name, None);
    }

    /// The length of a binding's initializer when it is statically known: an
    /// array literal (no spread), a regex match with a literal capture shape, a
    /// force-unwrapped optional array whose inner length is known, or a length-
    /// preserving method on another known-length array (`xs.toReversed()`,
    /// `xs.map(f)`, …).
    fn initial_array_len(&self, declared_ty: &Type, value: &Expr) -> Option<usize> {
        let declared_ty = transparent_type(declared_ty);
        let array_declared = match declared_ty {
            Type::Array(_) => true,
            Type::Optional(inner) => matches!(transparent_type(inner), Type::Array(_)),
            _ => false,
        };
        if !array_declared {
            return None;
        }
        match value.kind() {
            ExprKind::ArrayLit(items)
                if !items
                    .iter()
                    .any(|item| matches!(item.kind(), ExprKind::Spread(_))) =>
            {
                Some(items.len())
            }
            ExprKind::Unwrap(inner) => self.known_array_len(inner, &ValueType::Unknown),
            ExprKind::MethodCall {
                object,
                method,
                args,
                ..
            } => regex_match_result_len(object, method, args).or_else(|| {
                if LENGTH_PRESERVING_RESULT_METHODS.contains(&method.as_str()) {
                    if let ExprKind::Ident(receiver) = object.as_ref().kind() {
                        self.lookup(receiver).and_then(|symbol| symbol.array_len)
                    } else {
                        None
                    }
                } else {
                    None
                }
            }),
            _ => None,
        }
    }

    /// Before checking a loop body, drop the known length of every binding it
    /// mutates: a mutation later in the body executes before an earlier access on
    /// the next iteration, so the length cannot be trusted anywhere in the loop.
    fn invalidate_loop_mutations(&mut self, body: &[Stmt]) {
        let mut names = HashSet::new();
        walk_block_mutations(body, &mut names);
        for name in names {
            self.invalidate_array_len(&name);
        }
    }

    /// Report a constant index that falls outside a known-length array.
    fn check_constant_index_bounds(&mut self, index: &Expr, len: usize, subject: Option<&str>) {
        let value = match index.kind() {
            ExprKind::IntLit(value) => *value,
            ExprKind::Neg(inner) => match inner.as_ref() {
                Expr {
                    kind: ExprKind::IntLit(value),
                    ..
                } => -value,
                _ => return,
            },
            _ => return,
        };
        if value >= 0 && (value as usize) < len {
            return;
        }
        let detail = if len == 0 {
            "the array is empty".to_string()
        } else {
            format!("valid indices are 0 to {}", len - 1)
        };
        // The AST carries no spans, so the diagnostic is anchored to the array's
        // declaration (deterministic) rather than an arbitrary later use.
        let subject = subject.map(str::to_string);
        self.error_on_declaration(
            "E0606",
            format!("array index {value} is out of bounds: {detail} (length {len})"),
            subject.as_deref(),
        );
    }

    /// Report a constant `splitAt` index outside `0..=len`. Unlike element
    /// indexing, `index == len` is valid here (it yields an empty second
    /// half), so the upper bound is inclusive.
    fn check_split_at_bounds(&mut self, index: &Expr, len: usize) {
        let value = match index.kind() {
            ExprKind::IntLit(value) => *value,
            ExprKind::Neg(inner) => match inner.as_ref() {
                Expr {
                    kind: ExprKind::IntLit(value),
                    ..
                } => -value,
                _ => return,
            },
            _ => return,
        };
        if value >= 0 && (value as usize) <= len {
            return;
        }
        self.error_at(
            "E0606",
            format!("splitAt index {value} is out of bounds: valid indices are 0 to {len} (length {len})"),
            index.span,
        );
    }

    fn check_sample_bounds(&mut self, count: &Expr, len: usize) {
        let ExprKind::IntLit(value) = count.kind() else {
            return;
        };
        if *value > 0 && (*value as usize) <= len {
            return;
        }
        self.error_at(
            "E0606",
            format!(
                "sample count {value} is out of bounds: valid counts are 1 to {len} (length {len})"
            ),
            count.span,
        );
    }

    fn check_random_array_minimum_length(&mut self, method: &str, receiver: &Expr, len: usize) {
        let minimum = if method == "shuffle" { 2 } else { 1 };
        if len >= minimum {
            return;
        }
        self.error_at(
            "E0606",
            format!("array.{method} requires at least {minimum} element(s), found {len}"),
            receiver.span,
        );
    }

    fn has_symbol(&self, name: &str) -> bool {
        self.scopes
            .iter()
            .rev()
            .any(|scope| scope.contains_key(name))
    }

    /// Marks a symbol as used (recognized builtins like `styleText` bypass the
    /// normal read path, so this keeps the unused-import check accurate).
    fn mark_used(&mut self, name: &str) {
        for scope in self.scopes.iter_mut().rev() {
            if let Some(symbol) = scope.get_mut(name) {
                symbol.used = true;
                return;
            }
        }
    }

    /// Whether `name` resolves to the imported (non-shadowed) `styleText`.
    fn is_style_text_ident(&self, name: &str) -> bool {
        name == "styleText"
            && matches!(
                self.lookup(name).map(|symbol| &symbol.ty),
                Some(ValueType::Known(Type::Named(marker)))
                    if marker == crate::style_text::STYLE_TEXT_MARKER
            )
    }

    /// Type-checks a `styleText` use (any of the three syntaxes), producing
    /// `string`. Returns `None` when `expr` is not a `styleText` expression.
    fn check_style_text(&mut self, expr: &Expr) -> Option<ValueType> {
        let form = {
            let is_style_text = |name: &str| self.is_style_text_ident(name);
            crate::style_text::as_style_text(expr, &is_style_text)
        };
        let Some(form) = form else {
            // A bare `styleText` or an unfinished chain must be called.
            let incomplete = {
                let is_style_text = |name: &str| self.is_style_text_ident(name);
                crate::style_text::is_incomplete_style_text(expr, &is_style_text)
            };
            if incomplete {
                self.mark_used("styleText");
                self.error(
                    "E3271",
                    "`styleText` must be called with the text to style".to_string(),
                    Some("styleText"),
                );
                return Some(ValueType::Error);
            }
            return None;
        };
        // A recognized `styleText` use counts as using the import.
        self.mark_used("styleText");
        match form {
            crate::style_text::StyleTextForm::Styled { styles, text } => {
                for style in &styles {
                    if !crate::style_text::is_known_style(style) {
                        self.error(
                            "E3273",
                            format!("unknown text style `{style}`"),
                            Some(style),
                        );
                    }
                }
                let text_ty = self.check_expr(text);
                if !matches!(transparent_value_type(&text_ty), Some(Type::Str))
                    && !matches!(text_ty, ValueType::Error | ValueType::Unknown)
                {
                    self.error(
                        "E0308",
                        format!(
                            "`styleText` text must be a `string`, found `{}`",
                            text_ty.display()
                        ),
                        expression_subject(text),
                    );
                }
                Some(ValueType::Known(Type::Str))
            }
            crate::style_text::StyleTextForm::Arity => {
                self.error(
                    "E3270",
                    "`styleText` takes a format and the text to style".to_string(),
                    Some("styleText"),
                );
                Some(ValueType::Error)
            }
            crate::style_text::StyleTextForm::NonLiteralStyle => {
                self.error(
                    "E3272",
                    "`styleText` styles must be string literals".to_string(),
                    Some("styleText"),
                );
                Some(ValueType::Error)
            }
        }
    }

    /// Whether `name` resolves to the imported (non-shadowed) `figlet`.
    fn is_figlet_ident(&self, name: &str) -> bool {
        name == "figlet"
            && matches!(
                self.lookup(name).map(|symbol| &symbol.ty),
                Some(ValueType::Known(Type::Named(marker)))
                    if marker == crate::figlet::FIGLET_MARKER
            )
    }

    /// Type-checks a `figlet(text, "font"?)` call, producing `string`. Returns
    /// `None` when `expr` is not a `figlet` expression.
    fn check_figlet(&mut self, expr: &Expr) -> Option<ValueType> {
        let form = {
            let is_figlet = |name: &str| self.is_figlet_ident(name);
            crate::figlet::as_figlet(expr, &is_figlet)
        };
        let Some(form) = form else {
            let incomplete = {
                let is_figlet = |name: &str| self.is_figlet_ident(name);
                crate::figlet::is_incomplete_figlet(expr, &is_figlet)
            };
            if incomplete {
                self.mark_used("figlet");
                self.error(
                    "E3275",
                    "`figlet` must be called with the text to render".to_string(),
                    Some("figlet"),
                );
                return Some(ValueType::Error);
            }
            return None;
        };
        self.mark_used("figlet");
        match form {
            crate::figlet::FigletForm::Rendered { text, font } => {
                if let Some(font) = font {
                    if !crate::figlet::is_known_font(font) {
                        self.error("E3277", format!("unknown figlet font `{font}`"), Some(font));
                    }
                }
                let text_ty = self.check_expr(text);
                if !matches!(transparent_value_type(&text_ty), Some(Type::Str))
                    && !matches!(text_ty, ValueType::Error | ValueType::Unknown)
                {
                    self.error(
                        "E0308",
                        format!(
                            "`figlet` text must be a `string`, found `{}`",
                            text_ty.display()
                        ),
                        expression_subject(text),
                    );
                }
                Some(ValueType::Known(Type::Str))
            }
            crate::figlet::FigletForm::Arity => {
                self.error(
                    "E3274",
                    "`figlet` takes the text and an optional font".to_string(),
                    Some("figlet"),
                );
                Some(ValueType::Error)
            }
            crate::figlet::FigletForm::NonLiteralFont(font) => {
                self.error(
                    "E3276",
                    "`figlet` font must be a string literal".to_string(),
                    expression_subject(font),
                );
                Some(ValueType::Error)
            }
        }
    }

    /// Whether an expression is the `process.env` namespace access (and
    /// `process` is not shadowed by a user declaration).
    fn is_process_env(&self, expr: &Expr) -> bool {
        matches!(
            expr,
            Expr { kind: ExprKind::FieldAccess { object, field }, .. }
                if field == "env"
                    && matches!(object.as_ref().kind(), ExprKind::Ident(name) if name == "process")
        ) && !self.has_symbol("process")
    }

    fn read_symbol(&mut self, name: &str) -> ValueType {
        for scope in self.scopes.iter_mut().rev() {
            if let Some(symbol) = scope.get_mut(name) {
                symbol.used = true;
                return symbol.ty.clone();
            }
        }
        if name == "process" {
            self.error(
                "E3145",
                "`process` cannot be used as a value; only `process.env`, `process.argv`, `process.pid`, `process.ppid`, `process.exit`, `process.cwd`, `process.uptime`, `process.memoryUsage`, and `process.cpuUsage` are available"
                    .to_string(),
                None,
            );
            return ValueType::Error;
        }
        if let Some(ty) = native_function_type(name) {
            return ValueType::Known(ty);
        }
        // Without module resolution the namespace's exports are unknown, so
        // nothing can be proven missing here.
        if self
            .unresolved_namespaces
            .iter()
            .any(|prefix| name.starts_with(prefix))
        {
            return ValueType::Unknown;
        }
        // A namespace member was rewritten to an internal binding, so report
        // the `m.member` the author actually wrote and point at the module.
        if let Some(display) = crate::module_loader::namespace_member_display(name) {
            let (namespace, member) = display.split_once('.').unwrap_or((&display, ""));
            self.error(
                "E0425",
                format!("module namespace `{namespace}` has no export `{member}`"),
                Some(name),
            );
            return ValueType::Error;
        }
        // `panic` is recognized only as a bare statement (`check_panic_statement`),
        // so it reaches here (the generic unresolved-identifier fallback) for
        // every other position. A dedicated message beats the plain "undeclared
        // identifier" one because the name is in fact reserved (`AMBIENT_BUILTINS`),
        // just not usable the way this call site is trying to use it.
        if name == "panic" {
            self.error_at_with_help(
                "E0425",
                "`panic` can only be used as a statement, like `panic(\"message\");`".to_string(),
                self.current_span().unwrap_or(Span::DUMMY),
                vec!["move the call onto its own line instead of using its result".to_string()],
            );
            return ValueType::Error;
        }
        self.error_at_with_subject(
            "E0425",
            format!("use of undeclared identifier `{name}`"),
            self.current_span().unwrap_or(Span::DUMMY),
            name.to_string(),
        );
        ValueType::Error
    }

    /// `as` converts; it does not reinterpret.
    ///
    /// The backend can only build the target value for a numeric conversion,
    /// every other pair falls through code generation and hands the source bits
    /// to code that reads them as the target type. That turned `1 as string`
    /// into a dereference of the address `0x1`, and let a value be laundered
    /// into an interface whose validators never ran. So an assertion is allowed
    /// only when it converts between numbers, or when it asserts a type the
    /// value already has (which changes no bits).
    fn check_type_assertion(&mut self, source: &ValueType, target: &Type, value: &Expr) {
        self.check_type_name(target, value.span);
        if matches!(source, ValueType::Error | ValueType::Unknown)
            || matches!(target, Type::Infer | Type::Generic(_))
        {
            return;
        }
        // `as` converts a value that already exists; it does not build one. An
        // object literal has no type of its own to convert *from*, so asserting
        // one used to reach code generation and fail there, with no span. The
        // literal takes its type from what it is assigned to, so that is what
        // the fix says: annotate the declaration.
        if matches!(source, ValueType::Object(_))
            && matches!(transparent_type(target), Type::Named(_) | Type::Object(_))
        {
            let target_display = target.to_string();
            self.error_at(
                "E0605",
                format!(
                    "cannot build a `{target_display}` with `as`: an object literal takes its type from the declaration it initializes, and `as` converts a value rather than building one"
                ),
                value.span,
            );
            return;
        }
        // An enum *is* its representation, so it converts as that primitive:
        // `HttpStatus as i64` reads the discriminant the value already holds.
        // The reverse is not a conversion but a fabrication, an arbitrary
        // integer is not necessarily a member, so it stays an error.
        let converted = self.enum_repr_of(source).unwrap_or_else(|| source.clone());
        // Asserting a type the value already has moves no bits, so it is safe
        // even when it is redundant. Everything else must be a conversion the
        // backend can actually perform, which today means number to number,
        // either infallibly (`i64 as i32`, which aborts when the value does not
        // fit) or falliby (`i64 as i32?`, which yields absence instead).
        let numeric_source = value_type_is_numeric(&converted);
        let numeric_target = is_numeric_type(transparent_type(target));
        let fallible_target = match transparent_type(target) {
            Type::Optional(inner) => is_numeric_type(transparent_type(inner)),
            _ => false,
        };
        // A number that may be absent stays fallible: `parseFloat(s) as i32?`
        // carries the absence through. It may not become a plain number, which
        // would have to invent a value for the absent case.
        let optional_numeric_source = match &converted {
            ValueType::Known(ty) => match transparent_type(ty) {
                Type::Optional(inner) => is_numeric_type(transparent_type(inner)),
                _ => false,
            },
            _ => false,
        };
        let decimal_source = matches!(
            &converted,
            ValueType::Known(ty) if matches!(transparent_type(ty), Type::Decimal)
        );
        let float_source = matches!(
            &converted,
            ValueType::Known(ty) if is_float_type(transparent_type(ty))
        );
        let decimal_target = match transparent_type(target) {
            Type::Decimal => true,
            Type::Optional(inner) => matches!(transparent_type(inner), Type::Decimal),
            _ => false,
        };
        let float_target = match transparent_type(target) {
            Type::Optional(inner) => is_float_type(transparent_type(inner)),
            ty => is_float_type(ty),
        };
        if (decimal_source && float_target) || (float_source && decimal_target) {
            self.error_at(
                "E0605",
                format!(
                    "cannot convert `{}` to `{}` with `as`: conversions between `decimal` and binary floating-point types are not supported",
                    source.display(),
                    target
                ),
                value.span,
            );
            return;
        }
        // A `char` is a code point, so it converts to and from integers, and it
        // renders as a one-character `string`. Going *into* a `char` is checked:
        // not every integer is a Unicode scalar value, so `u32 as char` aborts on
        // an invalid one and `u32 as char?` yields absence instead.
        let char_source = matches!(&converted, ValueType::Known(ty) if matches!(transparent_type(ty), Type::Char));
        let integer_source = matches!(&converted, ValueType::Known(ty) if is_integer_type(transparent_type(ty)))
            || matches!(
                converted,
                ValueType::IntegerLiteral | ValueType::UnsignedIntegerLiteral
            );
        let char_target = matches!(transparent_type(target), Type::Char);
        let fallible_char_target = match transparent_type(target) {
            Type::Optional(inner) => matches!(transparent_type(inner), Type::Char),
            _ => false,
        };
        let integer_target = is_integer_type(transparent_type(target));
        if (char_source && (integer_target || matches!(transparent_type(target), Type::Str)))
            || (integer_source && (char_target || fallible_char_target))
        {
            return;
        }
        if self.is_assignable(target, source)
            || self.is_assignable(target, &converted)
            || (numeric_source && (numeric_target || fallible_target))
            || (optional_numeric_source && fallible_target)
        {
            return;
        }
        let target_display = target.to_string();
        let source_display = source.display();
        let reason = if numeric_source || numeric_target {
            format!(
                "`as` converts between numbers, and `{source_display}` and `{target_display}` are not both numeric"
            )
        } else {
            format!(
                "`as` converts, it does not reinterpret: a `{source_display}` value is not a `{target_display}`"
            )
        };
        self.error_at(
            "E0605",
            format!("cannot convert `{source_display}` to `{target_display}` with `as`: {reason}"),
            value.span,
        );
    }

    /// Reports an annotation that names a type nothing declares.
    ///
    /// Code generation assumes every `Type::Named` it reaches was resolved to an
    /// interface, an enum or an alias, so an undeclared name used to reach it
    /// and panic, a compiler crash, with no span, where a typo should have
    /// produced an error. The name is checked here, at the declaration that
    /// writes it.
    ///
    /// A name a native module exports as an interface (`EncodingError`,
    /// `CpuInfo`) is not ambient: it has to be imported like any other export,
    /// so the help names the exact import instead of suggesting a typo.
    ///
    /// Returns whether every name in `ty` resolved.
    fn check_type_name(&mut self, ty: &Type, span: Span) -> bool {
        let mut missing = Vec::new();
        self.collect_unknown_type_names(ty, &mut missing);
        let resolved = missing.is_empty();
        for name in missing {
            // A native type exists but is only in scope once the file imports
            // it by name, so "cannot find type" is true and unhelpful on its
            // own. Naming the import turns it into something actionable.
            if self.reachable_only_types.contains(&name) {
                self.error_at_with_help(
                    "E0412",
                    format!("cannot find type `{name}` in this scope"),
                    span,
                    vec![format!(
                        "`{name}` reaches this module through an imported interface; add `{name}` to the import from the module that declares it"
                    )],
                );
                continue;
            }
            match crate::module_loader::native_module_exporting(&name) {
                Some(module) => self.error_at_with_help(
                    "E0412",
                    format!("cannot find type `{name}` in this scope"),
                    span,
                    vec![format!(
                        "`{name}` is exported by `{module}`; add `import {{ {name} }} from \"{module}\";`"
                    )],
                ),
                None => self.error_at(
                    "E0412",
                    format!("cannot find type `{name}` in this scope"),
                    span,
                ),
            }
        }
        resolved
    }

    fn collect_unknown_type_names(&self, ty: &Type, missing: &mut Vec<String>) {
        match ty {
            Type::Named(name) | Type::Generic(name) => {
                if !self.type_name_exists(name) || self.reachable_only_types.contains(name) {
                    missing.push(name.clone());
                }
            }
            Type::Apply { name, args } => {
                if !self.type_name_exists(name) || self.reachable_only_types.contains(name) {
                    missing.push(name.clone());
                }
                for arg in args {
                    self.collect_unknown_type_names(arg, missing);
                }
            }
            Type::Array(inner)
            | Type::Optional(inner)
            | Type::Readonly(inner)
            | Type::Ref(inner)
            | Type::MutRef(inner)
            | Type::KeyOf(inner) => self.collect_unknown_type_names(inner, missing),
            Type::Result { success, error } => {
                self.collect_unknown_type_names(success, missing);
                self.collect_unknown_type_names(error, missing);
            }
            Type::Tuple(items) | Type::Union(items) => {
                for item in items {
                    self.collect_unknown_type_names(item, missing);
                }
            }
            Type::Function { params, ret } => {
                for param in params {
                    self.collect_unknown_type_names(param, missing);
                }
                self.collect_unknown_type_names(ret, missing);
            }
            Type::GenericFunction { params, ret, .. } => {
                for param in params {
                    self.collect_unknown_type_names(param, missing);
                }
                self.collect_unknown_type_names(ret, missing);
            }
            Type::Throws { function, effects } => {
                self.collect_unknown_type_names(function, missing);
                for effect in effects {
                    self.collect_unknown_type_names(effect, missing);
                }
            }
            Type::Object(fields) => {
                for field in fields {
                    self.collect_unknown_type_names(&field.ty, missing);
                }
            }
            Type::Conditional {
                check,
                bound,
                then,
                otherwise,
            } => {
                self.collect_unknown_type_names(check, missing);
                self.collect_unknown_type_names(bound, missing);
                self.collect_unknown_type_names(then, missing);
                self.collect_unknown_type_names(otherwise, missing);
            }
            _ => {}
        }
    }

    fn type_name_exists(&self, name: &str) -> bool {
        self.interfaces.contains_key(name)
            || self.enums.contains_key(name)
            || self.type_aliases.contains_key(name)
            || self.generic_defs.is_defined(name)
            || self
                .type_param_names
                .iter()
                .any(|scope| scope.contains(name))
            || is_builtin_type_name(name)
    }

    /// The primitive an enum value is represented by, if the value is an enum.
    fn enum_repr_of(&self, value: &ValueType) -> Option<ValueType> {
        let ValueType::Known(Type::Named(name)) = value else {
            return None;
        };
        let resolved = self.enums.get(name)?;
        Some(ValueType::Known(resolved.repr.clone()))
    }

    /// Whether every position of a tuple fits an array of `element`, which is
    /// what lets a tuple be copied into that array.
    fn tuple_fills_array(&self, positions: &[Type], element: &Type) -> bool {
        !positions.is_empty()
            && positions
                .iter()
                .all(|position| self.is_assignable(element, &ValueType::Known(position.clone())))
    }

    fn is_assignable(&self, expected: &Type, actual: &ValueType) -> bool {
        // A function that throws fits a function type only if that type
        // declares every effect; one that throws nothing fits either kind.
        if let ValueType::Known(Type::Throws { function, effects }) = actual {
            match expected {
                Type::Throws {
                    function: expected_function,
                    effects: expected_effects,
                } => {
                    return effects
                        .iter()
                        .all(|effect| expected_effects.contains(effect))
                        && self.is_assignable(
                            expected_function,
                            &ValueType::Known((**function).clone()),
                        );
                }
                _ if matches!(
                    transparent_type(expected),
                    Type::Function { .. } | Type::GenericFunction { .. }
                ) =>
                {
                    return false;
                }
                _ => {}
            }
        }
        if let Type::Throws { function, .. } = expected {
            return self.is_assignable(function, actual);
        }
        // Resolve type aliases on the actual side so that, e.g., a value whose
        // type is `Result` (an alias for `A | B`) can be assigned to a variable
        // annotated with the same expanded union type.
        if let ValueType::Known(Type::Named(actual_name)) = actual {
            if let Some(alias) = self.type_aliases.get(actual_name) {
                if transparent_type(expected) == transparent_type(alias)
                    || self.is_assignable(expected, &ValueType::Known(alias.clone()))
                {
                    return true;
                }
            }
        }
        // A reference must be matched as a reference. Peeling it with
        // `transparent_type` below would let the Array/Tuple/Named arms compare
        // a borrowed value (`&[T, U]`) against a bare pointee, so delegate
        // borrowed expectations to the structural reference check.
        if matches!(expected, Type::Ref(_) | Type::MutRef(_)) {
            return is_assignable(expected, actual);
        }
        // A present value of `T` inhabits `T?`, so unwrap the optional and check
        // the inner type here (the free `is_assignable` cannot resolve interfaces
        // for a structural object/array value). Absence and optional-to-optional
        // are handled by the free function.
        if let Type::Optional(inner) = transparent_type(expected) {
            return match actual {
                ValueType::Null => true,
                ValueType::Known(Type::Optional(_)) => is_assignable(expected, actual),
                _ => self.is_assignable(inner, actual),
            };
        }
        if let Type::Named(name) = transparent_type(expected) {
            if matches!(actual, ValueType::Known(Type::Named(actual)) if actual == name) {
                return true;
            }
            if let Some(alias) = self.type_aliases.get(name) {
                return self.is_assignable(alias, actual);
            }
            return match actual {
                ValueType::Error | ValueType::Unknown => true,
                ValueType::Known(Type::Named(actual)) => {
                    actual == name || crate::builtin_interfaces::interface_extends(actual, name)
                }
                ValueType::Known(Type::Object(fields)) => self
                    .interfaces
                    .get(name)
                    .is_some_and(|expected| object_type_fields_assignable(expected, fields)),
                ValueType::Object(values) => self
                    .interfaces
                    .get(name)
                    .is_some_and(|fields| self.object_fields_assignable(fields, values)),
                ValueType::Union(variants) => {
                    variants.iter().all(|v| self.is_assignable(expected, v))
                }
                _ => false,
            };
        }
        if let Type::Union(variants) = transparent_type(expected) {
            if let ValueType::Known(Type::Union(actual_variants)) = actual {
                return actual_variants.iter().all(|actual_variant| {
                    variants.iter().any(|expected_variant| {
                        self.is_assignable(
                            expected_variant,
                            &ValueType::Known(actual_variant.clone()),
                        )
                    })
                });
            }
            return variants
                .iter()
                .any(|variant| self.is_assignable(variant, actual));
        }
        if let Type::Array(element) = transparent_type(expected) {
            // A readonly array only flows into a readonly array target; assigning
            // it to a mutable `T[]` would let the new binding mutate a value the
            // `readonly` type promised to protect.
            let expected_is_readonly = matches!(expected, Type::Readonly(_));
            return match actual {
                ValueType::Error | ValueType::Unknown => true,
                ValueType::Array(values) => values
                    .iter()
                    .all(|value| self.is_assignable(element, value)),
                ValueType::Known(Type::Array(actual)) => {
                    transparent_type(element) == transparent_type(actual)
                }
                // A tuple is a fixed-length run of values, so it fills an array
                // whose element every position fits. The array owns its storage,
                // so the tuple is copied into it rather than aliased.
                ValueType::Known(Type::Tuple(positions)) => {
                    self.tuple_fills_array(positions, element)
                }
                ValueType::Known(Type::Readonly(actual)) => {
                    expected_is_readonly
                        && match transparent_type(actual) {
                            Type::Array(actual_element) => {
                                transparent_type(element) == transparent_type(actual_element)
                            }
                            Type::Tuple(positions) => self.tuple_fills_array(positions, element),
                            _ => false,
                        }
                }
                _ => false,
            };
        }
        if let Type::Tuple(elements) = transparent_type(expected) {
            // As with arrays, a readonly tuple only flows into a readonly tuple
            // target: reaching a mutable `[T, U]` binding would hand out write
            // access to storage the `readonly` type promised to protect.
            let expected_is_readonly = matches!(expected, Type::Readonly(_));
            return match actual {
                ValueType::Error | ValueType::Unknown => true,
                ValueType::Array(values) if values.len() == elements.len() => elements
                    .iter()
                    .zip(values)
                    .all(|(expected, actual)| self.is_assignable(expected, actual)),
                ValueType::Known(Type::Tuple(actual_elements))
                    if actual_elements.len() == elements.len() =>
                {
                    self.tuple_elements_assignable(elements, actual_elements)
                }
                ValueType::Known(Type::Readonly(actual)) => {
                    expected_is_readonly
                        && match transparent_type(actual) {
                            Type::Tuple(actual_elements)
                                if actual_elements.len() == elements.len() =>
                            {
                                self.tuple_elements_assignable(elements, actual_elements)
                            }
                            _ => false,
                        }
                }
                _ => false,
            };
        }
        if let Type::Object(expected_fields) = transparent_type(expected) {
            return match actual {
                ValueType::Known(Type::Named(name)) => {
                    self.interfaces.get(name).is_some_and(|actual_fields| {
                        object_type_fields_assignable(expected_fields, actual_fields)
                    })
                }
                ValueType::Known(Type::Object(actual_fields)) => {
                    self.known_object_fields_assignable(expected_fields, actual_fields)
                }
                // An object literal against an inline object type, which is what
                // a generic application substitutes `Boxed<Inner>` into. This has
                // to resolve interfaces, because a field of the expected type may
                // well be one (`value: Inner`) while the literal that fills it is
                // structural (`{ n: 1 }`). The free function below cannot do that,
                // and used to reject the whole literal as merely an `object`.
                ValueType::Object(values) => self.object_fields_assignable(expected_fields, values),
                _ => is_assignable(expected, actual),
            };
        }
        if let Some(expected_payload) = promise_payload(expected) {
            return match actual {
                ValueType::Error | ValueType::Unknown => true,
                ValueType::Known(actual_ty) => {
                    promise_payload(actual_ty).is_some_and(|actual_payload| {
                        self.is_assignable(
                            expected_payload,
                            &ValueType::Known(actual_payload.clone()),
                        )
                    })
                }
                _ => false,
            };
        }
        is_assignable(expected, actual)
    }

    /// Positionwise assignability between two tuple types of the same length.
    fn tuple_elements_assignable(&self, expected: &[Type], actual: &[Type]) -> bool {
        expected.iter().zip(actual).all(|(expected, actual)| {
            self.is_assignable(expected, &ValueType::Known(actual.clone()))
        })
    }

    fn known_object_fields_assignable(
        &self,
        expected_fields: &[Field],
        actual_fields: &[Field],
    ) -> bool {
        expected_fields.iter().all(|expected| {
            actual_fields
                .iter()
                .find(|actual| actual.name == expected.name)
                .map(|actual| {
                    self.is_assignable(
                        &field_value_type(expected),
                        &ValueType::Known(field_value_type(actual)),
                    )
                })
                .unwrap_or(expected.optional)
        }) && actual_fields.iter().all(|actual| {
            expected_fields
                .iter()
                .any(|expected| expected.name == actual.name)
        })
    }

    /// The type of `field` read off a receiver of type `object_ty`. Shared by
    /// `obj.field` and `obj?.field`, so both agree on member resolution and on
    /// the diagnostics they emit.
    /// Whether `field` is declared `readonly` on the interface or object type
    /// backing `object_ty`. Used to reject reassignment of a readonly property.
    fn field_is_readonly(&self, object_ty: &ValueType, field: &str) -> bool {
        // `RwReadGuard<T>.value` is read-only by design, the whole point of
        // a read guard is shared, non-exclusive read access, unlike
        // `MutexGuard<T>.value`/`RwWriteGuard<T>.value`, which are both
        // read-write.
        if field == "value" {
            if let ValueType::Known(ty) = object_ty {
                if is_rwlock_read_guard_typed(ty) {
                    return true;
                }
            }
        }
        let fields = match object_ty {
            ValueType::Known(Type::Named(name)) => self.interfaces.get(name),
            ValueType::Known(Type::Object(fields)) => Some(fields),
            _ => None,
        };
        fields
            .and_then(|fields| fields.iter().find(|candidate| candidate.name == field))
            .map(|candidate| candidate.readonly)
            .unwrap_or(false)
    }

    fn check_field_on_value(&mut self, object_ty: ValueType, field: &str) -> ValueType {
        // Same reason as in `check_method_call`: an array literal has not
        // settled its element type yet, and every lookup below matches on
        // `Type::Array`, so `[1, 2, 3].length` would not resolve.
        let object_ty = match &object_ty {
            ValueType::Array(_) => match concrete_value_type(&object_ty) {
                Some(settled) => ValueType::Known(settled),
                None => object_ty,
            },
            _ => object_ty,
        };
        // A value typed as a generic parameter `T` exposes the members of its
        // constraint (`<T extends Named>` → `x.name`).
        if let ValueType::Known(Type::Generic(name)) = &object_ty {
            if let Some(constraint) = self.type_param_constraint(name) {
                return self.check_field_on_value(ValueType::Known(constraint), field);
            }
        }
        // A field read off a deeply readonly value stays readonly: look the field
        // up on the underlying type, then re-wrap the result so nested containers
        // cannot be mutated (`readonly User` → `user.tags` is `readonly string[]`).
        if let ValueType::Known(Type::Readonly(inner)) = &object_ty {
            let field_ty = self.check_field_on_value(ValueType::Known((**inner).clone()), field);
            return match field_ty {
                ValueType::Known(ty) => ValueType::Known(deep_readonly(ty)),
                other => other,
            };
        }
        // `guard.value` reads/writes straight through to the value `Mutex<T>`
        // protects, in place, while this guard holds the lock, a synthetic
        // field with no backing struct, the same pattern `Regex.source`/
        // `.flags` and `.size` below already use for a native type. It is
        // both readable and assignable: nothing here has to special-case
        // `FieldAssign`/`field_is_readonly`, since neither consults an
        // `interfaces`/`Object` entry for it (there is none) and both simply
        // fall through to whatever this lookup answers.
        if let Some(Type::Apply { name, args }) = transparent_value_type(&object_ty) {
            if matches!(name.as_str(), "DuplexStream" | "TransformStream") && args.len() == 2 {
                let field_ty = match (name.as_str(), field) {
                    ("DuplexStream", "readable") => Some(Type::Apply {
                        name: "ReadableStream".to_string(),
                        args: vec![args[0].clone()],
                    }),
                    ("DuplexStream", "writable") => Some(Type::Apply {
                        name: "WritableStream".to_string(),
                        args: vec![args[1].clone()],
                    }),
                    ("TransformStream", "writable") => Some(Type::Apply {
                        name: "WritableStream".to_string(),
                        args: vec![args[0].clone()],
                    }),
                    ("TransformStream", "readable") => Some(Type::Apply {
                        name: "ReadableStream".to_string(),
                        args: vec![args[1].clone()],
                    }),
                    _ => None,
                };
                if let Some(field_ty) = field_ty {
                    return ValueType::Known(field_ty);
                }
            }
            if matches!(name.as_str(), "MutexGuard" | "RwReadGuard" | "RwWriteGuard")
                && args.len() == 1
                && field == "value"
            {
                return ValueType::Known(args[0].clone());
            }
        }
        if matches!(
            transparent_value_type(&object_ty),
            Some(
                Type::Map(_, _)
                    | Type::Set(_)
                    | Type::BinaryHeap(_)
                    | Type::BinomialHeap(_)
                    | Type::UnionFind(_)
                    | Type::Counter(_)
                    | Type::Deque(_)
            )
        ) && field == "size"
        {
            return ValueType::Known(Type::Usize);
        }
        if let Some(Type::Map(_, _)) = transparent_value_type(&object_ty) {
            self.error(
                    "E0609",
                    format!(
                        "no property `{field}` on a map; use `size`, or the `get`/`set`/`getOrInsert`/`has`/`delete`/`keys`/`values`/`entries` methods"
                    ),
                    Some(field),
                );
            return ValueType::Error;
        }
        if let Some(
            Type::Set(_)
            | Type::BinaryHeap(_)
            | Type::BinomialHeap(_)
            | Type::UnionFind(_)
            | Type::Counter(_)
            | Type::Deque(_)
            | Type::LinkedList(_)
            | Type::DoubleLinkedList(_)
            | Type::AvlTree(_)
            | Type::RedBlackTree(_)
            | Type::SplayTree(_)
            | Type::Treap(_)
            | Type::SortedSet(_)
            | Type::SkipList(_)
            | Type::SortedMap(_, _)
            | Type::Graph(_, _)
            | Type::FenwickTree
            | Type::BubbleSort
            | Type::SegmentTree
            | Type::SegmentTreeLazy
            | Type::SparseTable
            | Type::BitSet,
        ) = transparent_value_type(&object_ty)
        {
            self.error(
                    "E0609",
                    format!(
                        "no property `{field}` on a set; use `size`, or the `add`/`has`/`delete`/`values` methods"
                    ),
                    Some(field),
                );
            return ValueType::Error;
        }
        if matches!(transparent_value_type(&object_ty), Some(Type::Array(_)))
            && matches!(field, "length" | "capacity")
        {
            return ValueType::Known(Type::Usize);
        }
        // A tuple has a `length`, fixed by its type. It has no `capacity`: there
        // is no buffer behind it to reserve room in.
        if matches!(transparent_value_type(&object_ty), Some(Type::Tuple(_))) && field == "length" {
            return ValueType::Known(Type::Usize);
        }
        if matches!(transparent_value_type(&object_ty), Some(Type::Str)) && field == "length" {
            return ValueType::Known(Type::Usize);
        }
        if matches!(transparent_value_type(&object_ty), Some(Type::Named(name)) if name == "ChildProcess")
        {
            let field_ty = match field {
                "pid" => Type::U32,
                "stdin" => Type::Apply {
                    name: "WritableStream".to_string(),
                    args: vec![Type::Array(Box::new(Type::U8))],
                },
                "stdout" | "stderr" => Type::Apply {
                    name: "ReadableStream".to_string(),
                    args: vec![Type::Array(Box::new(Type::U8))],
                },
                _ => {
                    self.error(
                        "E0609",
                        format!("no field `{field}` on type `ChildProcess`"),
                        Some(field),
                    );
                    return ValueType::Error;
                }
            };
            return ValueType::Known(field_ty);
        }
        if matches!(transparent_value_type(&object_ty), Some(Type::Regex)) {
            let property_type = match field {
                "source" | "flags" => Type::Str,
                "global" | "ignoreCase" | "multiline" | "dotAll" | "sticky" | "unicode"
                | "hasIndices" => Type::Bool,
                "lastIndex" => Type::I32,
                _ => {
                    self.error(
                        "E0609",
                        format!("no property `{field}` on type `Regex`"),
                        Some(field),
                    );
                    return ValueType::Error;
                }
            };
            return ValueType::Known(property_type);
        }
        if let ValueType::Known(Type::Object(fields)) = &object_ty {
            if let Some(field_ty) = fields
                .iter()
                .find(|candidate| candidate.name == *field)
                .map(field_value_type)
            {
                return ValueType::Known(field_ty);
            }
            self.error(
                "E0609",
                format!("no field `{field}` on object type"),
                Some(field),
            );
            return ValueType::Error;
        }
        if let ValueType::Known(Type::Union(variants)) = &object_ty {
            let resolved_variants = self.union_variants_with_interface_fields(variants);
            if let Some(field_ty) = common_union_field_type(&resolved_variants, field) {
                return ValueType::Known(field_ty);
            }
            // Every variant of a literal union of strings is a `string`, so it
            // has everything a `string` has. Asking only about *fields of
            // object variants* left `status.length` reported as having "no
            // common field", when the answer is the one `string` gives.
            if let Some(underlying) = common_underlying_type(variants) {
                return self.check_field_on_value(ValueType::Known(underlying), field);
            }
            self.error(
                "E0609",
                format!("no common field `{field}` on every variant of union"),
                Some(field),
            );
            return ValueType::Error;
        }
        // `expect(x).not`, the modifier that inverts the next matcher. The
        // grammar spells it without parentheses, so the parser produces a field
        // access; resolve it as a pass-through that keeps returning the
        // assertion so `expect(x).not.toBe(y)` chains.
        if crate::test::is_chain_modifier(field)
            && matches!(
                &object_ty,
                ValueType::Known(Type::Named(name)) if name == crate::test::ASSERTION_TYPE
            )
        {
            return ValueType::Known(Type::Named(crate::test::ASSERTION_TYPE.to_string()));
        }
        let named = match &object_ty {
            ValueType::Known(Type::Named(name)) => Some(name.clone()),
            ValueType::Known(Type::Ref(inner)) | ValueType::Known(Type::MutRef(inner)) => {
                match inner.as_ref() {
                    Type::Named(name) => Some(name.clone()),
                    _ => None,
                }
            }
            _ => None,
        };
        if let Some(name) = named {
            if let Some(Type::Union(variants)) = self.type_aliases.get(&name).cloned() {
                let resolved_variants = self.union_variants_with_interface_fields(&variants);
                if let Some(field_ty) = common_union_field_type(&resolved_variants, field) {
                    return ValueType::Known(field_ty);
                }
                self.error(
                    "E0609",
                    format!("no common field `{field}` on every variant of union `{name}`"),
                    Some(field),
                );
                return ValueType::Error;
            }
            if let Some(field_ty) = self
                .interfaces
                .get(&name)
                .and_then(|fields| fields.iter().find(|candidate| candidate.name == *field))
                .map(field_value_type)
            {
                ValueType::Known(field_ty)
            } else {
                self.error(
                    "E0609",
                    format!("no field `{field}` on type `{name}`"),
                    Some(field),
                );
                ValueType::Error
            }
        } else if matches!(object_ty, ValueType::Error) {
            // The receiver's own diagnostic already explains the failure; a
            // second one here would only repeat it on every use.
            ValueType::Error
        } else {
            self.error(
                "E0609",
                format!("cannot access field `{field}` on `{}`", object_ty.display()),
                Some(field),
            );
            ValueType::Error
        }
    }

    fn object_fields_assignable(
        &self,
        expected_fields: &[crate::ast::Field],
        actual_fields: &[(String, ValueType)],
    ) -> bool {
        expected_fields.iter().all(|field| {
            actual_fields
                .iter()
                .find(|(candidate, _)| candidate == &field.name)
                .map(|(_, value)| self.is_assignable(&field_value_type(field), value))
                .unwrap_or(field.optional)
        }) && actual_fields.iter().all(|(actual_name, _)| {
            expected_fields
                .iter()
                .any(|field| field.name == *actual_name)
        })
    }

    fn object_fields_exactly_match_interface(
        &self,
        expected_fields: &[crate::ast::Field],
        actual: &ValueType,
    ) -> bool {
        let ValueType::Object(actual_fields) = actual else {
            return false;
        };
        expected_fields.len() == actual_fields.len()
            && expected_fields.iter().all(|field| {
                !field.optional
                    && !field.readonly
                    && actual_fields
                        .iter()
                        .find(|(candidate, _)| candidate == &field.name)
                        .map(|(_, value)| self.is_assignable(&field.ty, value))
                        .unwrap_or(false)
            })
            && actual_fields.iter().all(|(actual_name, _)| {
                expected_fields
                    .iter()
                    .any(|field| field.name == *actual_name)
            })
    }

    /// `fetch.<verb>(url, options?)`.
    ///
    /// The same request `fetch` makes, with the method decided by the verb. The
    /// options are the same ones, minus `method`: the verb already said it, and
    /// two places saying what a request is would eventually disagree.
    fn check_fetch_verb(
        &mut self,
        verb: &str,
        method_span: Option<Span>,
        args: &[Expr],
        object_span: Span,
    ) -> ValueType {
        if args.is_empty() || args.len() > 2 {
            self.error(
                "E0061",
                format!(
                    "`fetch.{verb}` expects 1 to 2 argument(s), but {} were provided",
                    args.len()
                ),
                Some(verb),
            );
            for arg in args {
                self.check_expr(arg);
            }
            return ValueType::Error;
        }
        let url = self.check_expr_as(&args[0], &Type::Str);
        if !self.is_assignable(&Type::Str, &url) {
            self.error_at(
                "E0308",
                format!(
                    "`fetch.{verb}` expects a `string` URL, found `{}`",
                    url.display()
                ),
                args[0].span,
            );
        }
        if let Some(options) = args.get(1) {
            // `method` is refused where the options are checked against
            // `FetchOptions`, which is one place and reaches every form. Its
            // message names the fix, so the generic mismatch that follows a
            // literal carrying it is suppressed the same way the plain call
            // suppresses one.
            let expected = Type::Named("FetchOptions".to_string());
            let before = self.diagnostics.len();
            let actual = self.check_expr_as(options, &expected);
            let reported_specifically = self.diagnostics.len() > before;
            if !reported_specifically && !self.is_assignable(&expected, &actual) {
                self.error_at(
                    "E0308",
                    format!(
                        "`fetch.{verb}` options expect `FetchOptions`, found `{}`",
                        actual.display()
                    ),
                    options.span,
                );
            }
        }
        self.check_unhandled_effect(
            &Type::Named("HttpError".to_string()),
            &format!("call to `fetch.{verb}`"),
            method_span.unwrap_or(object_span),
            true,
        );
        ValueType::Known(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Named("HttpClientResponse".to_string())],
        })
    }

    /// `fetch.stream(url, options?)` resolves with the response head while its
    /// body remains available through `HttpClientStreamResponse.stream()`.
    fn check_fetch_stream(
        &mut self,
        method_span: Option<Span>,
        args: &[Expr],
        object_span: Span,
    ) -> ValueType {
        if args.is_empty() || args.len() > 2 {
            self.error(
                "E0061",
                format!(
                    "`fetch.stream` expects 1 to 2 argument(s), but {} were provided",
                    args.len()
                ),
                Some("stream"),
            );
            for arg in args {
                self.check_expr(arg);
            }
            return ValueType::Error;
        }
        let url = self.check_expr_as(&args[0], &Type::Str);
        if !self.is_assignable(&Type::Str, &url) {
            self.error_at(
                "E0308",
                format!(
                    "`fetch.stream` expects a `string` URL, found `{}`",
                    url.display()
                ),
                args[0].span,
            );
        }
        if let Some(options) = args.get(1) {
            let expected = Type::Named("FetchOptions".to_string());
            let before = self.diagnostics.len();
            let actual = self.check_expr_as(options, &expected);
            let reported_specifically = self.diagnostics.len() > before;
            if !reported_specifically && !self.is_assignable(&expected, &actual) {
                self.error_at(
                    "E0308",
                    format!(
                        "`fetch.stream` options expect `FetchOptions`, found `{}`",
                        actual.display()
                    ),
                    options.span,
                );
            }
        }
        self.check_unhandled_effect(
            &Type::Named("HttpError".to_string()),
            "call to `fetch.stream`",
            method_span.unwrap_or(object_span),
            true,
        );
        ValueType::Known(Type::Apply {
            name: "Promise".to_string(),
            args: vec![Type::Named("HttpClientStreamResponse".to_string())],
        })
    }

    fn first_unresolved_type_name(&self, ty: &Type) -> Option<String> {
        match ty {
            Type::Named(name) => (!self.type_name_exists(name)).then(|| name.clone()),
            Type::Array(inner)
            | Type::Optional(inner)
            | Type::Ref(inner)
            | Type::MutRef(inner)
            | Type::Readonly(inner) => self.first_unresolved_type_name(inner),
            Type::Apply { args, .. } => args
                .iter()
                .find_map(|ty| self.first_unresolved_type_name(ty)),
            Type::Union(variants) | Type::Tuple(variants) => variants
                .iter()
                .find_map(|ty| self.first_unresolved_type_name(ty)),
            Type::Object(fields) => fields
                .iter()
                .find_map(|field| self.first_unresolved_type_name(&field.ty)),
            _ => None,
        }
    }

    /// Whether the handler was written to answer by returning.
    fn takes_only_a_request(&self, handler: &Expr) -> bool {
        matches!(handler.kind(), ExprKind::ArrowFn { params, .. } if params.len() == 1)
            || matches!(
                handler,
                Expr { kind: ExprKind::Ident(name), .. }
                    if self
                        .fn_body_metadata
                        .get(name)
                        .is_some_and(|metadata| metadata.params.len() == 1)
            )
    }

    fn excess_object_field(&self, expected: &Type, actual: &ValueType) -> Option<String> {
        let ValueType::Object(actual_fields) = actual else {
            return None;
        };
        let expected_fields = match transparent_type(expected) {
            Type::Named(name) => self.interfaces.get(name)?,
            Type::Object(fields) => fields,
            _ => return None,
        };
        actual_fields
            .iter()
            .find(|(actual_name, _)| {
                !expected_fields
                    .iter()
                    .any(|field| field.name == *actual_name)
            })
            .map(|(name, _)| name.clone())
    }

    fn object_field_type_mismatch(
        &self,
        expected: &Type,
        actual: &ValueType,
    ) -> Option<(String, Type, ValueType)> {
        let ValueType::Object(actual_fields) = actual else {
            return None;
        };
        let expected_fields = match transparent_type(expected) {
            Type::Named(name) => self.interfaces.get(name)?,
            Type::Object(fields) => fields,
            _ => return None,
        };
        expected_fields.iter().find_map(|field| {
            let actual_ty = actual_fields
                .iter()
                .find(|(actual_name, _)| actual_name == &field.name)?
                .1
                .clone();
            let expected_ty = field_value_type(field);
            (!self.is_assignable(&expected_ty, &actual_ty))
                .then(|| (field.name.clone(), expected_ty, actual_ty))
        })
    }

    fn missing_object_field(
        &self,
        expected: &Type,
        actual: &ValueType,
    ) -> Option<(String, String)> {
        let ValueType::Object(actual_fields) = actual else {
            return None;
        };
        let (target, expected_fields) = match transparent_type(expected) {
            Type::Named(name) => (name.clone(), self.interfaces.get(name)?),
            Type::Object(fields) => ("object".to_string(), fields),
            _ => return None,
        };
        expected_fields
            .iter()
            .find(|field| {
                !field.optional
                    && !actual_fields
                        .iter()
                        .any(|(actual_name, _)| actual_name == &field.name)
            })
            .map(|field| (target, field.name.clone()))
    }

    fn declare(&mut self, name: &str, symbol: Symbol) {
        let scope = self.scopes.last_mut().unwrap();
        if scope.contains_key(name) {
            self.error_on_declaration(
                "E0428",
                format!("identifier `{name}` is declared more than once in this scope"),
                Some(name),
            );
        } else {
            scope.insert(name.to_string(), symbol);
            self.constant_integers
                .last_mut()
                .expect("the root constant scope is always present")
                .entry(name.to_string())
                .or_insert(None);
            if let Some(depths) = self.declaration_depths.last_mut() {
                depths.insert(name.to_string(), self.fn_depth);
            }
            self.validator_facts
                .last_mut()
                .unwrap()
                .insert(name.to_string(), ValidatorFacts::default());
        }
    }

    /// The type a `for` counter should be declared with, read off the loop
    /// condition.
    ///
    /// `for (let i = 0; i < xs.length; i++)` writes no annotation, so `i` would
    /// settle on `i32` and then fail to compare against the `usize` that
    /// `length` yields. Forcing every counter to `usize` instead is worse: it
    /// breaks the counters that really are `i32` (`f(i)` against `f(n: i32)`)
    /// and turns `i - 5` into a silent underflow. So the bound decides, and a
    /// counter compared against an `i32` keeps inferring `i32` exactly as
    /// before.
    ///
    /// This only ever fires where the program does not compile today, which is
    /// what makes it safe to add: an `i32` bound produces the same type the
    /// counter already had, and an unrecognised shape produces no hint at all.
    ///
    /// Only shapes whose type is readable from the symbol table are matched, so
    /// this never checks an expression and so never reports a diagnostic twice.
    ///
    /// `Codegen::for_index_hint` mirrors this rule and has to stay identical to
    /// it: the checker does not write the inferred type back into the AST, so
    /// the two infer the counter independently, and a disagreement is invalid
    /// IR rather than a diagnostic.
    fn for_index_hint(&self, init: &Stmt, cond: &Expr) -> Option<Type> {
        let StmtKind::VarDecl {
            name,
            ty: Type::Infer,
            value: Some(value),
            ..
        } = init.kind()
        else {
            return None;
        };
        // A counter that starts negative cannot take an unsigned bound's type.
        if !matches!(value.kind(), ExprKind::IntLit(start) if *start >= 0) {
            return None;
        }
        let ExprKind::BinOp { op, left, right } = cond.kind() else {
            return None;
        };
        if !matches!(
            op,
            BinOp::Lt | BinOp::Lte | BinOp::Gt | BinOp::Gte | BinOp::Eq | BinOp::Neq
        ) {
            return None;
        }
        let bound = match (left.kind(), right.kind()) {
            (ExprKind::Ident(counter), _) if counter == name => right.as_ref(),
            (_, ExprKind::Ident(counter)) if counter == name => left.as_ref(),
            _ => return None,
        };
        let bound_ty = self.for_bound_type(bound)?;
        is_integer_type(&bound_ty).then_some(bound_ty)
    }

    /// The type of a `for` bound, resolved from the symbol table alone.
    ///
    /// Deliberately narrow: it recognises the shapes a loop bound actually
    /// takes, and answers `None` for everything else rather than guessing.
    fn for_bound_type(&self, expr: &Expr) -> Option<Type> {
        match expr.kind() {
            ExprKind::Ident(name) => match &self.lookup(name)?.ty {
                ValueType::Known(ty) => Some(transparent_type(ty).clone()),
                _ => None,
            },
            // `xs.length` and `xs.capacity` are `usize`, the same answer
            // `check_field_access` gives them.
            ExprKind::FieldAccess { object, field }
                if matches!(field.as_str(), "length" | "capacity") =>
            {
                let object_ty = self.for_bound_type(object)?;
                matches!(object_ty, Type::Array(_) | Type::Tuple(_) | Type::Str)
                    .then_some(Type::Usize)
            }
            // `xs.length - 1` is still bounded by `xs.length`.
            ExprKind::BinOp {
                op: BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod,
                left,
                right,
            } => self
                .for_bound_type(left)
                .or_else(|| self.for_bound_type(right)),
            _ => None,
        }
    }

    fn lookup(&self, name: &str) -> Option<&Symbol> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name))
    }

    fn report_unused_imports(&mut self) {
        let unused = self
            .scopes
            .first()
            .into_iter()
            .flat_map(|scope| scope.iter())
            .filter(|(_, symbol)| {
                if symbol.kind != SymbolKind::Import || symbol.used {
                    return false;
                }
                // Interface and type alias imports are used as type annotations, not value
                // expressions; suppress the warning when the import resolves to a known
                // interface or type alias.
                let is_type_import = matches!(&symbol.ty, ValueType::Known(Type::Named(n))
                    if self.interfaces.contains_key(n.as_str())
                        || self.type_aliases.contains_key(n.as_str()));
                !is_type_import
            })
            .map(|(name, _)| name.clone())
            .collect::<Vec<_>>();
        // Sorted, because the scope is a `HashMap` and its iteration order is
        // not stable between runs. A file with two unused imports published
        // them in a different order each time, which shuffles the list a reader
        // sees and made a snapshot of published ranges fail depending on which
        // other tests happened to run alongside it.
        //
        // By name rather than by position: the warning is anchored by re-finding
        // the name in the token stream, so this pass has no position to sort by,
        // and a stable order the reader can predict is what the property needs.
        let mut unused = unused;
        unused.sort();
        for name in unused {
            self.warning("W0001", format!("unused import `{name}`"), Some(&name));
        }
    }

    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
        self.constant_integers.push(HashMap::new());
        self.narrowed_paths.push(HashSet::new());
        self.declaration_depths.push(HashMap::new());
        self.validator_facts.push(HashMap::new());
        self.joined_handle_names.push(HashMap::new());
        self.awaited_promise_names.push(HashMap::new());
        self.mutex_guard_names.push(HashSet::new());
        self.finalizer_scopes.push(Vec::new());
    }

    /// Whether a field path was proved present by an enclosing condition.
    fn path_is_narrowed(&self, path: &str) -> bool {
        self.narrowed_paths.iter().any(|scope| scope.contains(path))
    }

    /// Records that `path` holds a value inside the block being checked.
    ///
    /// Only for a path rooted in a binding nothing can assign through. With a
    /// mutable root the value the condition tested and the value the body reads
    /// need not be the same one, and narrowing it would let the body treat an
    /// absent value as present. An immutable root cannot be reassigned, and the
    /// checker already refuses assignment to a field reached through it, so the
    /// value tested is the value read.
    fn narrow_field_path(&mut self, path: &str) {
        let Some((root, _)) = path.split_once('.') else {
            return;
        };
        let Some(symbol) = self.lookup(root) else {
            return;
        };
        if symbol.mutable {
            return;
        }
        if let Some(scope) = self.narrowed_paths.last_mut() {
            scope.insert(path.to_string());
        }
    }

    fn pop_scope(&mut self) {
        self.narrowed_paths.pop();
        debug_assert_eq!(self.finalizer_scopes.len(), self.scopes.len());
        debug_assert_eq!(self.constant_integers.len(), self.scopes.len());
        let finalizers = self
            .finalizer_scopes
            .pop()
            .expect("the root lexical finalizer scope is always present");
        debug_assert!(finalizers.iter().all(|registration| {
            registration.keyword_span.start <= registration.keyword_span.end
                && matches!(registration.kind, DeferKind::Always | DeferKind::OnError)
                && registration
                    .captures
                    .iter()
                    .all(|capture| !capture.is_empty())
        }));
        self.scopes.pop();
        self.constant_integers.pop();
        self.declaration_depths.pop();
        self.validator_facts.pop();
        self.joined_handle_names.pop();
        self.awaited_promise_names.pop();
        self.mutex_guard_names.pop();
    }

    fn register_finalizer(
        &mut self,
        kind: DeferKind,
        keyword_span: Span,
        captures: HashSet<String>,
    ) {
        self.finalizer_scopes
            .last_mut()
            .expect("the root lexical finalizer scope is always present")
            .push(FinalizerRegistration {
                kind,
                keyword_span,
                captures,
            });
    }

    fn in_finalizer(&self) -> bool {
        self.finalizer_contexts.last().is_some_and(|context| {
            debug_assert!(
                context.keyword_span.start <= context.keyword_span.end
                    && context.captures.iter().all(|capture| !capture.is_empty())
            );
            true
        })
    }

    fn active_finalizer_name(&self) -> Option<&'static str> {
        self.finalizer_contexts
            .last()
            .map(|context| match context.kind {
                DeferKind::Always => "defer",
                DeferKind::OnError => "errdefer",
            })
    }

    /// Whether `name` was already consumed by a `.join()` call *other than*
    /// the one at `span`, in this or an enclosing scope.
    ///
    /// The span comparison is what makes this safe to run twice over the same
    /// syntax: re-checking one call must not accuse it of consuming a handle
    /// the very same call consumed a moment earlier.
    fn is_join_handle_consumed(&self, name: &str, span: Span) -> bool {
        self.joined_handle_names
            .iter()
            .rev()
            .any(|scope| scope.get(name).is_some_and(|consumed| *consumed != span))
    }

    /// Records that `name` was consumed by the `.join()` call at `span`, in
    /// the innermost scope, the same scope a plain declaration would land in.
    fn mark_join_handle_consumed(&mut self, name: &str, span: Span) {
        if let Some(scope) = self.joined_handle_names.last_mut() {
            scope.insert(name.to_string(), span);
        }
    }

    /// Records that `name` is a `MutexGuard<T>`-typed local, in the innermost
    /// scope, the same scope its own declaration lands in, so it stops
    /// being tracked exactly when a real guard's scope-exit unlock would run.
    fn mark_mutex_guard_local(&mut self, name: &str) {
        if let Some(scope) = self.mutex_guard_names.last_mut() {
            scope.insert(name.to_string());
        }
    }

    /// The name of any `MutexGuard<T>`-typed local currently in scope (this
    /// scope or an enclosing one), if there is one, used to reject `await`
    /// while a lock guard is held (`E3034`).
    fn live_mutex_guard_name(&self) -> Option<&str> {
        self.mutex_guard_names
            .iter()
            .rev()
            .find_map(|scope| scope.iter().next())
            .map(String::as_str)
    }

    /// How many function bodies deep `name` was declared, if it is a binding.
    fn declaration_fn_depth(&self, name: &str) -> Option<usize> {
        self.declaration_depths
            .iter()
            .rev()
            .find_map(|scope| scope.get(name))
            .copied()
    }

    fn declare_match_bindings(
        &mut self,
        pattern: &MatchPattern,
        subject_ty: &ValueType,
        arm_index: usize,
    ) {
        // Resolve union types for discriminated narrowing
        let resolved_ty = match subject_ty {
            ValueType::Known(Type::Optional(inner)) => ValueType::Known(inner.as_ref().clone()),
            ValueType::Known(Type::Union(variants)) => ValueType::Union(
                variants
                    .iter()
                    .map(|t| match self.resolve_object_type(t) {
                        Some(fields) => ValueType::Object(fields),
                        None => ValueType::Known(t.clone()),
                    })
                    .collect(),
            ),
            ValueType::Known(Type::Result { success, error }) => {
                let variant = match pattern {
                    MatchPattern::ResultVariant { success: true, .. } => success,
                    MatchPattern::ResultVariant { success: false, .. } => error,
                    _ if arm_index == 0 => success,
                    _ => error,
                };
                match self.resolve_object_type(variant) {
                    Some(fields) => ValueType::Object(fields),
                    None => ValueType::Known((**variant).clone()),
                }
            }
            ValueType::Known(Type::Named(name)) => {
                // Look up type alias to see if it resolves to a union
                match self.type_aliases.get(name) {
                    Some(Type::Union(variants)) => ValueType::Union(
                        variants
                            .iter()
                            .map(|t| match self.resolve_object_type(t) {
                                Some(fields) => ValueType::Object(fields),
                                None => ValueType::Known(t.clone()),
                            })
                            .collect(),
                    ),
                    _ => subject_ty.clone(),
                }
            }
            _ => subject_ty.clone(),
        };
        match pattern {
            MatchPattern::Binding(name) => {
                self.declare(
                    name,
                    Symbol {
                        ty: resolved_ty.clone(),
                        mutable: false,
                        kind: SymbolKind::Variable,
                        used: false,
                        array_len: None,
                    },
                );
            }
            MatchPattern::ResultVariant {
                binding: Some(name),
                ..
            } => {
                self.declare(
                    name,
                    Symbol {
                        ty: resolved_ty.clone(),
                        mutable: false,
                        kind: SymbolKind::Variable,
                        used: false,
                        array_len: None,
                    },
                );
            }
            MatchPattern::Object(fields) => {
                match &resolved_ty {
                    ValueType::Object(obj_fields) => {
                        for field in fields {
                            if let Some(binding) = &field.binding {
                                if let Some((_, field_ty)) =
                                    obj_fields.iter().find(|(k, _)| k == &field.key)
                                {
                                    self.declare(
                                        binding,
                                        Symbol {
                                            ty: field_ty.clone(),
                                            mutable: false,
                                            kind: SymbolKind::Variable,
                                            used: false,
                                            array_len: None,
                                        },
                                    );
                                }
                            }
                        }
                    }
                    ValueType::Union(variants) => {
                        // Narrow to the matching variant based on literal fields
                        let matched_variant = variants.iter().find(|variant| {
                            if let ValueType::Object(variant_fields) = variant {
                                fields.iter().all(|field| {
                                    if let Some(lit) = &field.literal {
                                        variant_fields.iter().any(|(k, v)| {
                                            k == &field.key
                                                && match (v, lit) {
                                                    (
                                                        ValueType::Known(Type::Str),
                                                        Expr {
                                                            kind: ExprKind::StrLit(_),
                                                            ..
                                                        },
                                                    ) => {
                                                        true // check happens at runtime
                                                    }
                                                    _ => true,
                                                }
                                        })
                                    } else {
                                        variant_fields.iter().any(|(k, _)| k == &field.key)
                                    }
                                })
                            } else {
                                false
                            }
                        });
                        if let Some(ValueType::Object(variant_fields)) = matched_variant {
                            for field in fields {
                                if let Some(binding) = &field.binding {
                                    if let Some((_, field_ty)) =
                                        variant_fields.iter().find(|(k, _)| k == &field.key)
                                    {
                                        self.declare(
                                            binding,
                                            Symbol {
                                                ty: field_ty.clone(),
                                                mutable: false,
                                                kind: SymbolKind::Variable,
                                                used: false,
                                                array_len: None,
                                            },
                                        );
                                    }
                                }
                            }
                        } else {
                            // Fallback: declare bindings from the first variant that has the key
                            for field in fields {
                                if let Some(binding) = &field.binding {
                                    for variant in variants {
                                        if let ValueType::Object(vf) = variant {
                                            if let Some((_, field_ty)) =
                                                vf.iter().find(|(k, _)| k == &field.key)
                                            {
                                                self.declare(
                                                    binding,
                                                    Symbol {
                                                        ty: field_ty.clone(),
                                                        mutable: false,
                                                        kind: SymbolKind::Variable,
                                                        used: false,
                                                        array_len: None,
                                                    },
                                                );
                                                break;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            MatchPattern::EnumVariant {
                enum_name,
                variant,
                binding: Some(binding),
            } => {
                let payload_ty = self
                    .enums
                    .get(enum_name)
                    .and_then(|enum_info| {
                        enum_info
                            .members
                            .iter()
                            .position(|(name, _)| name == variant)
                            .map(|index| match &enum_info.member_kinds[index] {
                                EnumPayload::Unit => ValueType::Known(Type::Void),
                                EnumPayload::Tuple(types) if types.len() == 1 => {
                                    ValueType::Known(types[0].clone())
                                }
                                EnumPayload::Tuple(types) => {
                                    ValueType::Known(Type::Tuple(types.clone()))
                                }
                                EnumPayload::Struct(fields) => ValueType::Object(
                                    fields
                                        .iter()
                                        .map(|field| {
                                            (
                                                field.name.clone(),
                                                ValueType::Known(field_value_type(field)),
                                            )
                                        })
                                        .collect(),
                                ),
                            })
                    })
                    .unwrap_or_else(|| resolved_ty.clone());
                self.declare_match_bindings(binding, &payload_ty, arm_index);
            }
            MatchPattern::Tuple(elements) => {
                // For tuple patterns inside enum variant payloads, the resolved_ty
                // should carry the individual element types. We extract them if possible.
                match &resolved_ty {
                    ValueType::Known(Type::Tuple(element_types))
                        if element_types.len() == elements.len() =>
                    {
                        for (element, ty) in elements.iter().zip(element_types.iter()) {
                            self.declare_match_bindings(
                                element,
                                &ValueType::Known(ty.clone()),
                                arm_index,
                            );
                        }
                    }
                    _ => {
                        // Fallback: bind each element with the overall type.
                        for element in elements {
                            self.declare_match_bindings(element, &resolved_ty, arm_index);
                        }
                    }
                }
            }
            MatchPattern::Array { elements, .. } => {
                let ValueType::Known(subject) = &resolved_ty else {
                    return;
                };
                let Type::Array(element) = transparent_type(subject) else {
                    return;
                };
                let element_ty = element.as_ref().clone();
                for element in elements {
                    let binding_ty = if element.is_rest() {
                        ValueType::Known(Type::Array(Box::new(element_ty.clone())))
                    } else {
                        ValueType::Known(element_ty.clone())
                    };
                    self.declare_match_bindings(&element.pattern, &binding_ty, arm_index);
                }
            }
            _ => {}
        }
    }

    fn resolve_object_type(&self, ty: &Type) -> Option<Vec<(String, ValueType)>> {
        match ty {
            Type::Object(fields) => Some(
                fields
                    .iter()
                    .map(|f| (f.name.clone(), ValueType::Known(field_value_type(f))))
                    .collect(),
            ),
            Type::Named(name) => self.interfaces.get(name).map(|fields| {
                fields
                    .iter()
                    .map(|f| (f.name.clone(), ValueType::Known(field_value_type(f))))
                    .collect()
            }),
            _ => None,
        }
    }

    fn check_match_pattern_support(
        &mut self,
        pattern: &MatchPattern,
        subject_ty: &ValueType,
        pattern_span: Span,
    ) {
        match pattern {
            MatchPattern::Array { elements, span } => {
                let ValueType::Known(subject) = subject_ty else {
                    return;
                };
                let Type::Array(element_ty) = transparent_type(subject) else {
                    self.error_at(
                        "E0529",
                        format!(
                            "array match patterns require an array subject, found `{}`",
                            subject_ty.display()
                        ),
                        *span,
                    );
                    return;
                };
                for element in elements {
                    if element.is_rest() {
                        if !matches!(
                            element.pattern,
                            MatchPattern::Binding(_) | MatchPattern::Wildcard
                        ) {
                            self.error_at(
                                "E0793",
                                "an array rest pattern must bind an identifier or use `_`"
                                    .to_string(),
                                element.span,
                            );
                        }
                        continue;
                    }
                    match &element.pattern {
                        MatchPattern::Binding(_) | MatchPattern::Wildcard => {}
                        MatchPattern::Lit(literal) => {
                            let actual = self.check_expr(literal);
                            if !self.is_assignable(element_ty, &actual) {
                                self.error_at(
                                    "E0308",
                                    format!(
                                        "array pattern element must be `{element_ty}`, found `{}`",
                                        actual.display()
                                    ),
                                    literal.span,
                                );
                            }
                        }
                        _ => self.error_at(
                            "E0658",
                            "nested array match patterns are not supported yet".to_string(),
                            element.span,
                        ),
                    }
                }
            }
            MatchPattern::Or(_) => self.error(
                "E0658",
                "match OR patterns are not supported yet".to_string(),
                None,
            ),
            MatchPattern::Object(fields) => {
                for field in fields {
                    if let Some(literal) = &field.literal {
                        if let ExprKind::ArrayLit(_) = literal.kind() {
                            self.error(
                                "E0658",
                                "match array patterns are not supported yet".to_string(),
                                None,
                            );
                        }
                    }
                }
            }
            MatchPattern::Range {
                start,
                end,
                inclusive,
            } => {
                let subject = subject_ty.clone();
                let bound_ty = |this: &mut Self, bound: &Expr| -> ValueType {
                    let actual = this.check_expr(bound);
                    if !is_numeric(&actual) {
                        this.error_at(
                            "E0308",
                            format!(
                                "range pattern bound must be numeric, found `{}`",
                                actual.display()
                            ),
                            bound.span,
                        );
                    } else if let ValueType::Known(expected) = &subject {
                        if !this.is_assignable(expected, &actual) {
                            this.error_at(
                                "E0308",
                                format!(
                                    "range pattern bound must be `{expected}`, found `{}`",
                                    actual.display()
                                ),
                                bound.span,
                            );
                        }
                    }
                    actual
                };
                let start_ty = start.as_ref().map(|bound| bound_ty(self, bound));
                let end_ty = end.as_ref().map(|bound| bound_ty(self, bound));
                // A warning, not an error, matching the roadmap's own wording
                // ("Warning ou erro"), only when both bounds are literals we
                // can compare at compile time.
                if let (Some(start), Some(end)) = (start, end) {
                    if let (Some(start_value), Some(end_value)) =
                        (numeric_literal_value(start), numeric_literal_value(end))
                    {
                        let empty = if *inclusive {
                            start_value > end_value
                        } else {
                            start_value >= end_value
                        };
                        if empty {
                            self.warning_at(
                                "W0003",
                                "range pattern is empty or inverted: the start is not before the end".to_string(),
                                start.span,
                            );
                        }
                    }
                }
                let _ = (start_ty, end_ty);
            }
            MatchPattern::ResultVariant { .. } => {
                if !matches!(subject_ty, ValueType::Known(Type::Result { .. })) {
                    self.error(
                        "E3073",
                        "`Ok(...)` and `Err(...)` patterns require a `Result` subject".to_string(),
                        None,
                    );
                }
            }
            MatchPattern::Lit(_) | MatchPattern::Wildcard | MatchPattern::Binding(_) => {}
            MatchPattern::Tuple(elements) => {
                for element in elements {
                    self.check_match_pattern_support(element, subject_ty, pattern_span);
                }
            }
            MatchPattern::EnumVariant {
                enum_name,
                variant,
                binding,
            } => {
                // Validate arity: the number of bindings must match the variant's payload.
                if let Some(enum_info) = self.enums.get(enum_name) {
                    if let Some(member_idx) = enum_info
                        .members
                        .iter()
                        .position(|(name, _)| name == variant)
                    {
                        if let Some(binding) = binding {
                            match (&enum_info.member_kinds[member_idx], binding.as_ref()) {
                                (
                                    EnumPayload::Tuple(payload_types),
                                    MatchPattern::Tuple(elements),
                                ) => {
                                    if payload_types.len() != elements.len() {
                                        self.error_at_with_help(
                                            "E3292",
                                            format!(
                                                "variant `{}.{}` expects {} field(s), but {} were given",
                                                enum_name,
                                                variant,
                                                payload_types.len(),
                                                elements.len()
                                            ),
                                            pattern_span,
                                            vec![format!(
                                                "bind every field, as in `{}.{}({})`",
                                                enum_name,
                                                variant,
                                                enum_payload_binding_list(payload_types.len())
                                            )],
                                        );
                                    }
                                }
                                (EnumPayload::Tuple(payload_types), MatchPattern::Binding(_))
                                    if payload_types.len() > 1 =>
                                {
                                    // A single name cannot stand for a multi-field
                                    // payload: there is no way to read the fields
                                    // back out of it, and code generation would bind
                                    // the enum value itself under the payload's type.
                                    self.error_at_with_help(
                                        "E3292",
                                        format!(
                                            "variant `{}.{}` expects {} field(s), but 1 was given",
                                            enum_name,
                                            variant,
                                            payload_types.len()
                                        ),
                                        pattern_span,
                                        vec![format!(
                                            "bind every field, as in `{}.{}({})`",
                                            enum_name,
                                            variant,
                                            enum_payload_binding_list(payload_types.len())
                                        )],
                                    );
                                }
                                (EnumPayload::Tuple(payload_types), _)
                                    if !payload_types.is_empty() =>
                                {
                                    // A wildcard or nested pattern needs no arity check.
                                }
                                (EnumPayload::Unit, _) => {
                                    // Binding on a unit variant is an error.
                                    self.error_at_with_help(
                                        "E3292",
                                        format!(
                                            "variant `{}.{}` has no payload, but a binding was given",
                                            enum_name, variant
                                        ),
                                        pattern_span,
                                        vec![format!(
                                            "drop the binding and write `{}.{}`",
                                            enum_name, variant
                                        )],
                                    );
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
        }
    }

    fn resolve_value_object_fields(&self, value: &ValueType) -> Option<Vec<(String, ValueType)>> {
        match value {
            ValueType::Object(fields) => Some(fields.clone()),
            ValueType::Known(ty) => self.resolve_object_type(ty),
            _ => None,
        }
    }

    /// `@unique` compares elements by value, and the emitted comparison falls
    /// back to a raw byte compare for any element it cannot take apart. An
    /// array element is a `{ data, len, cap }` triple, so that byte compare
    /// reads the *pointers*: two rows holding the same numbers live at
    /// different addresses and were quietly called distinct, and
    /// `[[1, 2], [1, 2]]` passed `@unique`. Refuse the decorator instead of
    /// answering wrongly in silence.
    fn check_unique_element_is_comparable(&mut self, decorator: &ValidatorDecorator, ty: &Type) {
        if decorator.name != "unique" {
            return;
        }
        let unwrapped = match ty {
            Type::Optional(inner) => inner.as_ref(),
            other => other,
        };
        let Type::Array(element) = transparent_type(unwrapped) else {
            return;
        };
        if self.supports_value_equality(element) {
            return;
        }
        self.error_at(
            "E3161",
            format!(
                "`@unique` cannot compare elements of type `{element}`, because they are not compared by value"
            ),
            decorator.span,
        );
    }

    /// Whether two values of this type can be compared by value, which is what
    /// `@unique` needs. Arrays cannot: they are compared by address.
    fn supports_value_equality(&self, ty: &Type) -> bool {
        let unwrapped = match ty {
            Type::Optional(inner) => inner.as_ref(),
            other => other,
        };
        match transparent_type(unwrapped) {
            Type::Array(_) => false,
            Type::Tuple(elements) => elements
                .iter()
                .all(|element| self.supports_value_equality(element)),
            Type::Object(fields) => fields
                .iter()
                .all(|field| self.supports_value_equality(&field.ty)),
            Type::Named(name) => match self.interfaces.get(name.as_str()) {
                Some(fields) => fields
                    .iter()
                    .all(|field| self.supports_value_equality(&field.ty)),
                // An enum compares by its representation, and any other named
                // type has no fields to walk.
                None => true,
            },
            _ => true,
        }
    }

    /// Reports an error anchored on the node that produced it.
    ///
    /// This is the channel every diagnostic should use. The older [`error`]
    /// below carries a name instead of a position, and `analysis.rs` has to find
    /// that name again in the token stream, which is why an error could land on
    /// the last mention of a symbol rather than the one that was wrong. A
    /// `Span::DUMMY` means the node was synthesized and has no place in the
    /// source, so the fallback still applies to it.
    ///
    /// [`error`]: Self::error
    /// A declaration error carrying concrete `help:` lines, for the cases where
    /// the checker knows the exact correction and a Quick Fix can apply it.
    fn error_on_declaration_with_help(
        &mut self,
        code: &'static str,
        message: String,
        subject: Option<&str>,
        help: Vec<String>,
    ) {
        self.error_on_declaration(code, message, subject);
        if let Some(last) = self.diagnostics.last_mut() {
            last.help = help;
        }
    }

    /// A span-anchored error carrying concrete `help:` lines.
    /// Reports a subject-anchored error and attaches the `help:` lines.
    fn error_with_help(
        &mut self,
        code: &'static str,
        message: String,
        subject: Option<&str>,
        help: Vec<String>,
    ) {
        self.error(code, message, subject);
        if let Some(last) = self.diagnostics.last_mut() {
            last.help = help;
        }
    }

    /// An error anchored at a member name (`each` in `test.each(...)`), which is
    /// what a reader has to change, instead of the whole call around it.
    fn error_at_member(
        &mut self,
        code: &'static str,
        message: String,
        member_span: Option<Span>,
        member: &str,
    ) {
        self.error_at_member_with_help(code, message, member_span, member, Vec::new());
    }

    fn error_at_member_with_help(
        &mut self,
        code: &'static str,
        message: String,
        member_span: Option<Span>,
        member: &str,
        help: Vec<String>,
    ) {
        match member_span.filter(|span| !span.is_dummy()) {
            Some(span) => self.error_at_with_help(code, message, span, help),
            None => {
                self.error(code, message, Some(member));
                if !help.is_empty() {
                    if let Some(last) = self.diagnostics.last_mut() {
                        last.help = help;
                    }
                }
            }
        }
    }

    /// A span-anchored error carrying concrete `help:` lines.
    fn error_at_with_help(
        &mut self,
        code: &'static str,
        message: String,
        span: Span,
        help: Vec<String>,
    ) {
        self.error_at(code, message, span);
        if let Some(last) = self.diagnostics.last_mut() {
            last.help = help;
        }
    }

    fn error_at(&mut self, code: &'static str, message: String, span: Span) {
        self.diagnostics.push(CheckDiagnostic {
            code,
            severity: CheckSeverity::Error,
            message,
            span: (!span.is_dummy()).then_some(span),
            subject: None,
            help: Vec::new(),
            prefer_declaration: false,
        });
    }

    /// Reports an error anchored at `span`, carrying a `subject` that only feeds
    /// the `help:` text, the span already answers *where*, so the subject is
    /// never searched for in the token stream.
    fn error_at_with_subject(
        &mut self,
        code: &'static str,
        message: String,
        span: Span,
        subject: String,
    ) {
        self.diagnostics.push(CheckDiagnostic {
            code,
            severity: CheckSeverity::Error,
            message,
            span: (!span.is_dummy()).then_some(span),
            subject: Some(subject),
            help: Vec::new(),
            prefer_declaration: false,
        });
    }

    /// Reports an error by name, to be resolved by searching the token stream.
    ///
    /// Kept only for the diagnostics not yet migrated to [`error_at`]; it goes
    /// away with the last of them.
    fn error(&mut self, code: &'static str, message: String, subject: Option<&str>) {
        let span = self.current_span();
        self.diagnostics.push(CheckDiagnostic {
            code,
            severity: CheckSeverity::Error,
            message,
            span,
            subject: subject.map(str::to_string),
            help: Vec::new(),
            prefer_declaration: false,
        });
    }

    /// The span of the node being checked, or `None` when it was synthesized and
    /// has no place in the source. `None` keeps the old name-based fallback, so a
    /// synthetic node never publishes a caret at the first byte of the file.
    fn current_span(&self) -> Option<Span> {
        self.span_stack
            .last()
            .copied()
            .or(self.item_span)
            .filter(|span| !span.is_dummy())
    }

    fn error_on_declaration(&mut self, code: &'static str, message: String, subject: Option<&str>) {
        let span = self.current_span();
        self.diagnostics.push(CheckDiagnostic {
            code,
            severity: CheckSeverity::Error,
            message,
            span,
            subject: subject.map(str::to_string),
            help: Vec::new(),
            prefer_declaration: true,
        });
    }

    fn warning(&mut self, code: &'static str, message: String, subject: Option<&str>) {
        let span = self.current_span();
        self.diagnostics.push(CheckDiagnostic {
            code,
            severity: CheckSeverity::Warning,
            message,
            span,
            subject: subject.map(str::to_string),
            help: Vec::new(),
            prefer_declaration: false,
        });
    }

    fn warning_at(&mut self, code: &'static str, message: String, span: Span) {
        self.diagnostics.push(CheckDiagnostic {
            code,
            severity: CheckSeverity::Warning,
            message,
            span: (!span.is_dummy()).then_some(span),
            subject: None,
            help: Vec::new(),
            prefer_declaration: false,
        });
    }

    fn warning_at_with_help(
        &mut self,
        code: &'static str,
        message: String,
        span: Span,
        help: Vec<String>,
    ) {
        self.diagnostics.push(CheckDiagnostic {
            code,
            severity: CheckSeverity::Warning,
            message,
            span: (!span.is_dummy()).then_some(span),
            subject: None,
            help,
            prefer_declaration: false,
        });
    }

    /// Reject a literal `0` where an API needs room for at least one thing
    /// (`E3035`).
    ///
    /// Only a literal is judged. A capacity computed at run time cannot be
    /// checked here, and guessing would turn a lint into a false accusation,
    /// the point is to catch the constant somebody wrote by mistake, which is
    /// the case that would otherwise deadlock with no explanation.
    fn check_positive_capacity(
        &mut self,
        argument: Option<&Expr>,
        callee: &str,
        requirement: &str,
        reason: &str,
        help: &str,
    ) {
        let Some(argument) = argument else {
            return;
        };
        if !matches!(argument.kind(), ExprKind::IntLit(0) | ExprKind::UIntLit(0)) {
            return;
        }
        self.error_at_with_help(
            "E3035",
            format!("`{callee}` requires {requirement}: {reason}"),
            argument.span,
            vec![help.to_string()],
        );
    }

    /// Warn about a loop in an `async` function that can neither end nor hand
    /// control back to the executor (`E3032`).
    ///
    /// Only a loop whose condition is the literal `true` is considered. The
    /// rule is deliberately narrow: a loop with a real condition usually ends,
    /// and a lint that fires on ordinary counting loops is one people turn
    /// off. `while (true)` with nothing that yields is the obvious case, and
    /// it starves every other task on the worker thread it captured.
    fn check_busy_wait_loop(&mut self, cond: &Expr, body: &[Stmt], span: Span) {
        if self.async_function_stack.last() != Some(&true) {
            return;
        }
        if !matches!(cond.kind(), ExprKind::BoolLit(true)) {
            return;
        }
        if first_await_in_block(body).is_some() || block_can_end(body) {
            return;
        }
        self.warning_at_with_help(
            "E3032",
            "this loop never yields to the executor: it cannot end and its body never awaits, so it starves every other task sharing its worker thread".to_string(),
            span,
            vec![
                "add an `await` inside the loop, `await sleepAsync(...)` is enough to hand control back, or give it a `break`, `return` or `throw` that can end it".to_string(),
            ],
        );
    }
}

/// Whether `body` contains a statement that can end the loop it belongs to.
///
/// A `break` or `return` nested in an inner loop only ends that inner loop, so
/// this over-reports on purpose: the cost of missing a warning is a lint that
/// stayed quiet, and the cost of a false one is a lint people disable.
fn block_can_end(body: &[Stmt]) -> bool {
    body.iter().any(statement_can_end_loop)
}

fn statement_can_end_loop(statement: &Stmt) -> bool {
    match statement.kind() {
        StmtKind::Break(_) | StmtKind::Return(_) | StmtKind::Throw(_) => true,
        StmtKind::TryCatch {
            try_body,
            catch_body,
            finally_body,
            ..
        } => {
            block_can_end(try_body)
                || block_can_end(catch_body)
                || finally_body.as_deref().is_some_and(block_can_end)
        }
        StmtKind::While { body, .. }
        | StmtKind::DoWhile { body, .. }
        | StmtKind::For { body, .. }
        | StmtKind::ForOf { body, .. }
        | StmtKind::ForIn { body, .. } => block_can_end(body),
        StmtKind::Switch { cases, default, .. } => {
            cases.iter().any(|case| block_can_end(&case.body))
                || default.as_deref().is_some_and(block_can_end)
        }
        StmtKind::Match { arms, default, .. } => {
            arms.iter().any(|arm| block_can_end(&arm.body))
                || default.as_deref().is_some_and(block_can_end)
        }
        StmtKind::Expr(expression) => expression_can_end_loop(expression),
        StmtKind::VarDecl { value, .. } => value.as_ref().is_some_and(expression_can_end_loop),
        _ => false,
    }
}

/// `if` is an expression in this language, so a `break` can be written inside
/// one without a statement ever carrying it.
fn expression_can_end_loop(expression: &Expr) -> bool {
    match expression.kind() {
        ExprKind::If {
            then_block,
            else_block,
            ..
        } => block_can_end(then_block) || else_block.as_deref().is_some_and(block_can_end),
        _ => false,
    }
}

/// `Promise<T>` and `JoinHandle<T>` bypass ordinary async-frame ownership
/// tracking entirely (see the `promise_handle` local in
/// `crates/tyrus-codegen/src/core/core.rs`): both are consumed exactly once, a
/// `Promise` by `await`, a `JoinHandle` by `.join()`, which the borrow
/// checker now treats as a move (see `maybe_move` in `borrow_checker.rs`),
/// so there is nothing left to free at scope exit once that single
/// consumption has happened. `Sender<T>`/`Receiver<T>` are deliberately NOT
/// included here: unlike the other two, they are ordinary reusable
/// resources (send/recv any number of times) with no single consuming
/// operation, so they need real RAII-style scope-exit cleanup instead,
/// see `async_owned_value_supported`'s `Sender`/`Receiver` arm.
fn async_promise_handle(ty: &Type) -> bool {
    matches!(
        ty,
        Type::Apply { name, args } if matches!(name.as_str(), "Promise" | "JoinHandle") && args.len() == 1
    )
}

fn async_http_reply_handle(ty: &Type) -> bool {
    matches!(
        ty,
        Type::Apply { name, args } if name == "HttpReply" && args.len() == 1
    )
}

fn async_copy_array(ty: &Type) -> bool {
    matches!(ty, Type::Array(element) if element.is_copy())
}

fn async_string_array(ty: &Type) -> bool {
    matches!(ty, Type::Array(element) if matches!(element.as_ref(), Type::Str))
}

fn async_statement_await_is_lowerable(statement: &Stmt) -> bool {
    if async_recursive_control_statement_is_lowerable(statement) {
        return true;
    }
    match statement.kind() {
        StmtKind::While { cond, body } => {
            matches!(cond.kind(), ExprKind::Await(dependency) if first_await_in_expr(dependency).is_none())
                && first_await_in_block(body).is_none()
                || first_await_in_expr(cond).is_none()
                    && (async_direct_void_await_block_is_lowerable(body)
                        || async_block_with_one_switch_is_lowerable(body)
                        || async_if_in_loop_body_is_lowerable(body))
        }
        StmtKind::DoWhile { body, cond } => {
            matches!(cond.kind(), ExprKind::Await(dependency) if first_await_in_expr(dependency).is_none())
                && first_await_in_block(body).is_none()
                || first_await_in_expr(cond).is_none()
                    && (async_direct_void_await_block_is_lowerable(body)
                        || async_block_with_one_switch_is_lowerable(body)
                        || async_if_in_loop_body_is_lowerable(body))
        }
        StmtKind::For {
            init,
            cond,
            update,
            body,
        } => {
            first_await_in_statement(init).is_none()
                && matches!(cond.kind(), ExprKind::Await(dependency) if first_await_in_expr(dependency).is_none())
                && first_await_in_statement(update).is_none()
                && first_await_in_block(body).is_none()
                || first_await_in_statement(init).is_none()
                    && first_await_in_expr(cond).is_none()
                    && first_await_in_statement(update).is_none()
                    && (async_direct_void_await_block_is_lowerable(body)
                        || async_block_with_one_switch_is_lowerable(body)
                        || async_if_in_loop_body_is_lowerable(body))
        }
        StmtKind::ForOf { iterable, body, .. } => {
            first_await_in_expr(iterable).is_none()
                && (async_block_with_one_switch_is_lowerable(body)
                    || async_if_in_loop_body_is_lowerable(body))
        }
        StmtKind::Expr(expression) => match expression.kind() {
            ExprKind::Await(dependency) => first_await_in_expr(dependency).is_none(),
            ExprKind::If {
                cond,
                then_block,
                else_block,
            } => {
                first_await_in_expr(cond).is_none()
                    && (async_if_branch_await_is_lowerable(then_block, else_block.as_deref())
                        || async_if_both_branches_is_lowerable(then_block, else_block.as_deref())
                        || async_if_branch_switch_is_lowerable(then_block, else_block.as_deref()))
            }
            _ => first_await_in_expr(expression).is_none(),
        },
        StmtKind::VarDecl {
            value: Some(value), ..
        } => match value.kind() {
            ExprKind::Await(dependency) => first_await_in_expr(dependency).is_none(),
            _ => first_await_in_expr(value).is_none(),
        },
        StmtKind::Assign {
            op: AssignOp::Assign,
            value,
            ..
        } => match value.kind() {
            ExprKind::Await(dependency) => first_await_in_expr(dependency).is_none(),
            _ => first_await_in_expr(value).is_none(),
        },
        StmtKind::Return(Some(value)) => match value.kind() {
            ExprKind::Await(dependency) => first_await_in_expr(dependency).is_none(),
            _ => first_await_in_expr(value).is_none(),
        },
        StmtKind::TryCatch {
            try_body,
            catch_body,
            finally_body,
            ..
        } => {
            let try_has_await = first_await_in_block(try_body).is_some();
            let switch_try = async_block_with_one_switch_is_lowerable(try_body)
                && (first_await_in_block(catch_body).is_none()
                    || async_direct_void_await_block_is_lowerable(catch_body))
                && finally_body.as_deref().is_none_or(|body| {
                    first_await_in_block(body).is_none()
                        || async_direct_void_await_block_is_lowerable(body)
                });
            (!try_has_await
                || async_direct_void_await_block_is_lowerable(try_body)
                || async_try_body_single_if_await_is_lowerable(try_body)
                || switch_try)
                && (catch_body
                    .iter()
                    .all(|statement| first_await_in_statement(statement).is_none())
                    || async_direct_void_await_block_is_lowerable(catch_body))
                && finally_body.as_ref().is_none_or(|body| {
                    body.iter()
                        .all(|statement| first_await_in_statement(statement).is_none())
                        || async_direct_void_await_block_is_lowerable(body)
                })
        }
        StmtKind::Switch { .. } => {
            async_switch_await_is_lowerable(statement)
                || first_await_in_statement(statement).is_none()
        }
        _ => first_await_in_statement(statement).is_none(),
    }
}

fn async_recursive_control_block_is_lowerable(body: &[Stmt]) -> bool {
    if async_direct_void_await_block_is_lowerable(body) {
        return true;
    }
    let nested = body
        .iter()
        .filter(|statement| first_await_in_statement(statement).is_some())
        .collect::<Vec<_>>();
    !nested.is_empty()
        && nested
            .iter()
            .all(|statement| async_recursive_control_statement_is_lowerable(statement))
}

/// Whether any `await` in this block sits inside a loop.
///
/// The one shape the recursive walk accepts and code generation cannot lower.
/// Nested blocks are walked because the loop may be inside an `if` inside the
/// `try`, which is the same shape one level down.
fn block_awaits_inside_a_loop(body: &[Stmt]) -> bool {
    body.iter().any(statement_awaits_inside_a_loop)
}

fn statement_awaits_inside_a_loop(statement: &Stmt) -> bool {
    match statement.kind() {
        StmtKind::While { body, .. }
        | StmtKind::DoWhile { body, .. }
        | StmtKind::For { body, .. }
        | StmtKind::ForOf { body, .. } => first_await_in_block(body).is_some(),
        StmtKind::Expr(expression) => match expression.kind() {
            ExprKind::If {
                then_block,
                else_block,
                ..
            } => {
                block_awaits_inside_a_loop(then_block)
                    || else_block
                        .as_deref()
                        .is_some_and(block_awaits_inside_a_loop)
            }
            _ => false,
        },
        StmtKind::TryCatch {
            try_body,
            catch_body,
            finally_body,
            ..
        } => {
            block_awaits_inside_a_loop(try_body)
                || block_awaits_inside_a_loop(catch_body)
                || finally_body
                    .as_deref()
                    .is_some_and(block_awaits_inside_a_loop)
        }
        _ => false,
    }
}

fn async_recursive_control_statement_is_lowerable(statement: &Stmt) -> bool {
    if async_direct_void_await_block_is_lowerable(std::slice::from_ref(statement)) {
        return true;
    }
    match statement.kind() {
        StmtKind::Expr(expression) => {
            let ExprKind::If {
                cond,
                then_block,
                else_block,
            } = expression.kind()
            else {
                return false;
            };
            if first_await_in_expr(cond).is_some() {
                return false;
            }
            let else_body = else_block.as_deref().unwrap_or_default();
            let then_suspends = first_await_in_block(then_block).is_some();
            let else_suspends = first_await_in_block(else_body).is_some();
            if then_suspends && else_suspends {
                return async_direct_void_await_block_is_lowerable(then_block)
                    && async_direct_void_await_block_is_lowerable(else_body);
            }
            if !then_suspends && !else_suspends {
                return false;
            }
            async_recursive_control_block_is_lowerable(if then_suspends {
                then_block
            } else {
                else_body
            })
        }
        StmtKind::While { cond, body } | StmtKind::DoWhile { body, cond } => {
            first_await_in_expr(cond).is_none() && async_recursive_control_block_is_lowerable(body)
        }
        StmtKind::For {
            init,
            cond,
            update,
            body,
        } => {
            first_await_in_statement(init).is_none()
                && first_await_in_expr(cond).is_none()
                && first_await_in_statement(update).is_none()
                && async_recursive_control_block_is_lowerable(body)
        }
        StmtKind::ForOf { iterable, body, .. } => {
            first_await_in_expr(iterable).is_none()
                && async_recursive_control_block_is_lowerable(body)
        }
        StmtKind::TryCatch {
            try_body,
            catch_body,
            finally_body,
            ..
        } => {
            let suspending_finally = first_await_in_block(try_body).is_none()
                && first_await_in_block(catch_body).is_none()
                && finally_body
                    .as_deref()
                    .is_some_and(async_direct_void_await_block_is_lowerable);
            suspending_finally
                // A loop inside a `try` is excluded on purpose. The recursive
                // walk below accepts one, and code generation has no lowering
                // for it, so the shape reached codegen and failed there with an
                // internal message carrying byte offsets and an LLVM block
                // name. Refusing it here is not the feature, but it is the
                // difference between a diagnostic and a dump.
                || !block_awaits_inside_a_loop(try_body)
                    && async_recursive_control_block_is_lowerable(try_body)
                    && (first_await_in_block(catch_body).is_none()
                        || async_direct_void_await_block_is_lowerable(catch_body))
                    && finally_body.as_deref().is_none_or(|body| {
                        first_await_in_block(body).is_none()
                            || async_direct_void_await_block_is_lowerable(body)
                    })
        }
        StmtKind::Switch { .. } => async_switch_await_is_lowerable(statement),
        _ => false,
    }
}

fn async_block_with_one_switch_is_lowerable(body: &[Stmt]) -> bool {
    let mut switches = 0usize;
    for statement in body {
        if matches!(statement.kind(), StmtKind::Switch { .. })
            && first_await_in_statement(statement).is_some()
        {
            if !async_switch_await_is_lowerable(statement) {
                return false;
            }
            switches += 1;
        } else if first_await_in_statement(statement).is_some() {
            return false;
        }
    }
    switches == 1
}

fn async_if_in_loop_body_is_lowerable(body: &[Stmt]) -> bool {
    let mut found = false;
    for statement in body {
        if first_await_in_statement(statement).is_none() {
            continue;
        }
        if found {
            return false;
        }
        let StmtKind::Expr(expression) = statement.kind() else {
            return false;
        };
        let ExprKind::If {
            cond,
            then_block,
            else_block,
        } = expression.kind()
        else {
            return false;
        };
        if first_await_in_expr(cond).is_some()
            || !async_if_branch_await_is_lowerable(then_block, else_block.as_deref())
        {
            return false;
        }
        found = true;
    }
    found
}

fn async_if_branch_switch_is_lowerable(then_block: &[Stmt], else_block: Option<&[Stmt]>) -> bool {
    let then_switch = async_block_with_one_switch_is_lowerable(then_block);
    let else_body = else_block.unwrap_or_default();
    let else_switch = async_block_with_one_switch_is_lowerable(else_body);
    (then_switch && first_await_in_block(else_body).is_none())
        || (else_switch && first_await_in_block(then_block).is_none())
}

/// Switch continuations support a direct awaited subject, awaited case
/// expressions, and any number of direct suspensions in their clauses.
fn async_switch_await_is_lowerable(statement: &Stmt) -> bool {
    let StmtKind::Switch {
        expr,
        cases,
        default,
        ..
    } = statement.kind()
    else {
        return false;
    };
    let subject_await = matches!(
        expr.kind(),
        ExprKind::Await(dependency) if first_await_in_expr(dependency).is_none()
    );
    if !subject_await && first_await_in_expr(expr).is_some() {
        return false;
    }
    let mut case_await = false;
    for case in cases {
        if first_await_in_expr(&case.value).is_some() {
            case_await = true;
        }
    }
    let bodies = cases
        .iter()
        .map(|case| case.body.as_slice())
        .chain(default.as_deref());
    let mut has_direct_await = subject_await || case_await;
    for body in bodies {
        if first_await_in_block(body).is_some() {
            if !async_direct_void_await_block_is_lowerable(body)
                && !async_nested_if_in_switch_clause_is_lowerable(body)
                && !async_nested_while_in_switch_clause_is_lowerable(body)
                && !async_nested_do_while_in_switch_clause_is_lowerable(body)
                && !async_nested_for_in_switch_clause_is_lowerable(body)
                && !async_nested_for_of_in_switch_clause_is_lowerable(body)
            {
                return false;
            }
            has_direct_await = true;
        }
    }
    has_direct_await
}

fn async_nested_for_of_in_switch_clause_is_lowerable(body: &[Stmt]) -> bool {
    let mut nested_loop = false;
    for statement in body {
        if let StmtKind::ForOf {
            iterable,
            body: loop_body,
            ..
        } = statement.kind()
        {
            if first_await_in_block(loop_body).is_some() {
                if nested_loop
                    || !matches!(iterable.kind(), ExprKind::Ident(_))
                    || first_await_in_expr(iterable).is_some()
                    || !async_direct_void_await_block_is_lowerable(loop_body)
                {
                    return false;
                }
                nested_loop = true;
            }
        } else if first_await_in_statement(statement).is_some() {
            return false;
        }
    }
    nested_loop
}

fn async_nested_for_in_switch_clause_is_lowerable(body: &[Stmt]) -> bool {
    let mut nested_loop = false;
    for statement in body {
        if let StmtKind::For {
            init,
            cond,
            update,
            body: loop_body,
        } = statement.kind()
        {
            if first_await_in_block(loop_body).is_some() {
                if nested_loop
                    || first_await_in_statement(init).is_some()
                    || first_await_in_expr(cond).is_some()
                    || first_await_in_statement(update).is_some()
                    || !async_direct_void_await_block_is_lowerable(loop_body)
                {
                    return false;
                }
                nested_loop = true;
            }
        } else if first_await_in_statement(statement).is_some() {
            return false;
        }
    }
    nested_loop
}

fn async_nested_do_while_in_switch_clause_is_lowerable(body: &[Stmt]) -> bool {
    let mut nested_loop = false;
    for statement in body {
        if let StmtKind::DoWhile {
            body: loop_body,
            cond,
        } = statement.kind()
        {
            if first_await_in_block(loop_body).is_some() {
                if nested_loop
                    || first_await_in_expr(cond).is_some()
                    || !async_direct_void_await_block_is_lowerable(loop_body)
                {
                    return false;
                }
                nested_loop = true;
            }
        } else if first_await_in_statement(statement).is_some() {
            return false;
        }
    }
    nested_loop
}

fn async_nested_while_in_switch_clause_is_lowerable(body: &[Stmt]) -> bool {
    let mut nested_loop = false;
    for statement in body {
        if let StmtKind::While {
            cond,
            body: loop_body,
        } = statement.kind()
        {
            if first_await_in_block(loop_body).is_some() {
                if nested_loop
                    || first_await_in_expr(cond).is_some()
                    || !async_direct_void_await_block_is_lowerable(loop_body)
                {
                    return false;
                }
                nested_loop = true;
            }
        } else if first_await_in_statement(statement).is_some() {
            return false;
        }
    }
    nested_loop
}

fn async_nested_if_in_switch_clause_is_lowerable(body: &[Stmt]) -> bool {
    let mut nested_if = None;
    for statement in body {
        if let StmtKind::Expr(Expr {
            kind:
                ExprKind::If {
                    then_block,
                    else_block,
                    ..
                },
            ..
        }) = statement.kind()
        {
            if first_await_in_statement(statement).is_some() {
                if nested_if.is_some() {
                    return false;
                }
                nested_if = Some((then_block.as_slice(), else_block.as_deref()));
            }
        } else if first_await_in_statement(statement).is_some() {
            return false;
        }
    }
    nested_if.is_some_and(|(then_block, else_block)| {
        async_if_branch_await_is_lowerable(then_block, else_block)
            || async_switch_clause_both_branches_are_direct_void_awaits(
                then_block,
                else_block.unwrap_or_default(),
            )
    })
}

fn async_switch_clause_both_branches_are_direct_void_awaits(
    then_block: &[Stmt],
    else_block: &[Stmt],
) -> bool {
    [then_block, else_block].into_iter().all(|branch| {
        matches!(
            branch,
            [Stmt {
                kind: StmtKind::Expr(Expr {
                    kind: ExprKind::Await(dependency),
                    ..
                }),
                ..
            }] if first_await_in_expr(dependency).is_none()
        )
    })
}

fn async_if_branch_await_is_lowerable(then_block: &[Stmt], else_block: Option<&[Stmt]>) -> bool {
    let bodies = [then_block, else_block.unwrap_or_default()];
    let mut body_awaits = [0usize; 2];
    for (body_index, body) in bodies.into_iter().enumerate() {
        for statement in body {
            match statement.kind() {
                StmtKind::Expr(expression) => match expression.kind() {
                    ExprKind::Await(dependency) if first_await_in_expr(dependency).is_none() => {
                        body_awaits[body_index] += 1;
                    }
                    _ if first_await_in_statement(statement).is_some() => return false,
                    _ => {}
                },
                StmtKind::VarDecl {
                    value: Some(value), ..
                } => match value.kind() {
                    ExprKind::Await(dependency) if first_await_in_expr(dependency).is_none() => {
                        body_awaits[body_index] += 1;
                    }
                    _ if first_await_in_statement(statement).is_some() => return false,
                    _ => {}
                },
                StmtKind::Assign {
                    op: AssignOp::Assign,
                    value,
                    ..
                } => match value.kind() {
                    ExprKind::Await(dependency) if first_await_in_expr(dependency).is_none() => {
                        body_awaits[body_index] += 1;
                    }
                    _ if first_await_in_statement(statement).is_some() => return false,
                    _ => {}
                },
                _ if first_await_in_statement(statement).is_some() => return false,
                _ => {}
            }
        }
    }
    (body_awaits[0] > 0) != (body_awaits[1] > 0)
}

/// The span of an `await` in a loop condition that sits behind a short-circuiting
/// `&&` guard (`while (index >= 0 && await next(index))`). The guard decides
/// whether the suspension happens at all, so this shape cannot become a single
/// suspension point, and swapping the operands is not a fix: `await next(index)`
/// would then run even when the guard is false.
fn async_loop_guard_before_await(statement: &Stmt) -> Option<Span> {
    let cond = match statement.kind() {
        StmtKind::While { cond, .. }
        | StmtKind::DoWhile { cond, .. }
        | StmtKind::For { cond, .. } => cond,
        _ => return None,
    };
    let ExprKind::BinOp {
        op: BinOp::And,
        left,
        right,
    } = cond.kind()
    else {
        return None;
    };
    if first_await_in_expr(left).is_some() {
        return None;
    }
    first_await_in_expr(right)
}

/// Whether both branches of an `if` contain one or more directly lowerable
/// awaits. Each branch owns an independent state chain, so payload types,
/// bindings and suspension counts do not need to match across the paths.
fn async_if_both_branches_is_lowerable(then_block: &[Stmt], else_block: Option<&[Stmt]>) -> bool {
    let Some(else_block) = else_block else {
        return false;
    };
    async_direct_void_await_block_is_lowerable(then_block)
        && async_direct_void_await_block_is_lowerable(else_block)
}

/// Whether a `try` body is exactly a single `if` whose branches suspend in the
/// XOR or compatible shared-action shape the if lowering accepts.
fn async_try_body_single_if_await_is_lowerable(try_body: &[Stmt]) -> bool {
    let [only] = try_body else {
        return false;
    };
    let StmtKind::Expr(expression) = only.kind() else {
        return false;
    };
    let ExprKind::If {
        cond,
        then_block,
        else_block,
    } = expression.kind()
    else {
        return false;
    };
    first_await_in_expr(cond).is_none()
        && (async_if_branch_await_is_lowerable(then_block, else_block.as_deref())
            || async_if_both_branches_is_lowerable(then_block, else_block.as_deref()))
}

fn async_direct_void_await_block_is_lowerable(body: &[Stmt]) -> bool {
    let mut direct_awaits = 0usize;
    for statement in body {
        match statement.kind() {
            StmtKind::Expr(expression) => match expression.kind() {
                ExprKind::Await(dependency) if first_await_in_expr(dependency).is_none() => {
                    direct_awaits += 1;
                }
                _ if first_await_in_statement(statement).is_some() => return false,
                _ => {}
            },
            StmtKind::VarDecl {
                value: Some(value), ..
            } => match value.kind() {
                ExprKind::Await(dependency) if first_await_in_expr(dependency).is_none() => {
                    direct_awaits += 1;
                }
                _ if first_await_in_statement(statement).is_some() => return false,
                _ => {}
            },
            StmtKind::Assign {
                op: AssignOp::Assign,
                value,
                ..
            } => match value.kind() {
                ExprKind::Await(dependency) if first_await_in_expr(dependency).is_none() => {
                    direct_awaits += 1;
                }
                _ if first_await_in_statement(statement).is_some() => return false,
                _ => {}
            },
            _ if first_await_in_statement(statement).is_some() => return false,
            _ => {}
        }
    }
    direct_awaits >= 1
}

fn first_await_in_statement(statement: &Stmt) -> Option<Span> {
    match statement.kind() {
        StmtKind::VarDecl { value, .. } => value.as_ref().and_then(first_await_in_expr),
        StmtKind::ArrayDestructure { value, .. }
        | StmtKind::ObjectDestructure { value, .. }
        | StmtKind::Throw(value)
        | StmtKind::Expr(value) => first_await_in_expr(value),
        StmtKind::Assign { value, .. } => first_await_in_expr(value),
        StmtKind::IndexAssign { index, value, .. } => {
            first_await_in_expr(index).or_else(|| first_await_in_expr(value))
        }
        StmtKind::FieldAssign { object, value, .. } => {
            first_await_in_expr(object).or_else(|| first_await_in_expr(value))
        }
        StmtKind::Return(value) => value.as_ref().and_then(first_await_in_expr),
        StmtKind::TryCatch {
            try_body,
            catch_body,
            finally_body,
            ..
        } => first_await_in_block(try_body)
            .or_else(|| first_await_in_block(catch_body))
            .or_else(|| finally_body.as_deref().and_then(first_await_in_block)),
        StmtKind::While { cond, body } => {
            first_await_in_expr(cond).or_else(|| first_await_in_block(body))
        }
        StmtKind::DoWhile { body, cond } => {
            first_await_in_block(body).or_else(|| first_await_in_expr(cond))
        }
        StmtKind::For {
            init,
            cond,
            update,
            body,
        } => first_await_in_statement(init)
            .or_else(|| first_await_in_expr(cond))
            .or_else(|| first_await_in_statement(update))
            .or_else(|| first_await_in_block(body)),
        StmtKind::ForOf { iterable, body, .. } => {
            first_await_in_expr(iterable).or_else(|| first_await_in_block(body))
        }
        StmtKind::ForIn { object, body, .. } => {
            first_await_in_expr(object).or_else(|| first_await_in_block(body))
        }
        StmtKind::Switch {
            expr,
            cases,
            default,
            ..
        } => first_await_in_expr(expr)
            .or_else(|| {
                cases.iter().find_map(|case| {
                    first_await_in_expr(&case.value).or_else(|| first_await_in_block(&case.body))
                })
            })
            .or_else(|| default.as_deref().and_then(first_await_in_block)),
        StmtKind::Match {
            expr,
            arms,
            default,
        } => first_await_in_expr(expr)
            .or_else(|| {
                arms.iter().find_map(|arm| {
                    arm.guard
                        .as_ref()
                        .and_then(first_await_in_expr)
                        .or_else(|| first_await_in_block(&arm.body))
                })
            })
            .or_else(|| default.as_deref().and_then(first_await_in_block)),
        StmtKind::Break(value) => value.as_ref().and_then(first_await_in_expr),
        StmtKind::Defer { body, .. } => first_await_in_block(body),
        StmtKind::Continue => None,
    }
}

/// What `take_enclosing_try_handlers` hands back: the catch type and whether the
/// body, the `catch` and the `finally` suspend, for every open `try`.
type TryHandlers = (Vec<Type>, Vec<bool>, Vec<bool>, Vec<bool>);

fn first_await_in_block(body: &[Stmt]) -> Option<Span> {
    body.iter().find_map(first_await_in_statement)
}

fn first_await_in_expr(expression: &Expr) -> Option<Span> {
    match expression.kind() {
        ExprKind::Await(_) => Some(expression.span),
        ExprKind::CallValue { callee, args, .. } => {
            first_await_in_expr(callee).or_else(|| args.iter().find_map(first_await_in_expr))
        }
        ExprKind::NewSet { initial, .. } | ExprKind::NewMap { initial, .. } => {
            initial.as_deref().and_then(first_await_in_expr)
        }
        ExprKind::TemplateLit(parts) => parts.iter().find_map(|part| match part {
            crate::ast::TemplatePart::Text(_) => None,
            crate::ast::TemplatePart::Expr(expression, _) => first_await_in_expr(expression),
        }),
        ExprKind::ObjectLit(fields) => fields
            .iter()
            .find_map(|(_, value)| first_await_in_expr(value)),
        ExprKind::ObjectUpdate { base, fields } => first_await_in_expr(base).or_else(|| {
            fields
                .iter()
                .find_map(|(_, value)| first_await_in_expr(value))
        }),
        ExprKind::ArrayLit(values) => values.iter().find_map(first_await_in_expr),
        ExprKind::ArrayRepeat { value, count } => {
            first_await_in_expr(value).or_else(|| first_await_in_expr(count))
        }
        ExprKind::FieldAccess { object, .. } | ExprKind::OptionalFieldAccess { object, .. } => {
            first_await_in_expr(object)
        }
        ExprKind::IndexAccess { object, index } => {
            first_await_in_expr(object).or_else(|| first_await_in_expr(index))
        }
        ExprKind::BinOp { left, right, .. }
        | ExprKind::Pipeline { left, right }
        | ExprKind::In {
            key: left,
            object: right,
        } => first_await_in_expr(left).or_else(|| first_await_in_expr(right)),
        ExprKind::Range { start, end, .. } => {
            first_await_in_expr(start).or_else(|| first_await_in_expr(end))
        }
        ExprKind::ChainedComparison { terms, .. } => terms.iter().find_map(first_await_in_expr),
        ExprKind::Not(inner)
        | ExprKind::Neg(inner)
        | ExprKind::BitNot(inner)
        | ExprKind::PrefixIncr(inner)
        | ExprKind::PrefixDecr(inner)
        | ExprKind::PostfixIncr(inner)
        | ExprKind::PostfixDecr(inner)
        | ExprKind::Unwrap(inner)
        | ExprKind::Typeof(inner)
        | ExprKind::Try(inner)
        | ExprKind::Spread(inner)
        | ExprKind::TypeAssert { value: inner, .. }
        | ExprKind::Is { expr: inner, .. }
        | ExprKind::ConstAssert(inner)
        | ExprKind::Comptime(inner) => first_await_in_expr(inner),
        ExprKind::Ternary {
            cond,
            then_expr,
            else_expr,
        } => first_await_in_expr(cond)
            .or_else(|| first_await_in_expr(then_expr))
            .or_else(|| first_await_in_expr(else_expr)),
        ExprKind::OptionalMethodCall { object, args, .. }
        | ExprKind::MethodCall { object, args, .. } => {
            first_await_in_expr(object).or_else(|| args.iter().find_map(first_await_in_expr))
        }
        ExprKind::FnCall { args, .. } => args.iter().find_map(first_await_in_expr),
        ExprKind::If {
            cond,
            then_block,
            else_block,
        } => first_await_in_expr(cond)
            .or_else(|| first_await_in_block(then_block))
            .or_else(|| else_block.as_deref().and_then(first_await_in_block)),
        ExprKind::Loop { body } => first_await_in_block(body),
        ExprKind::ArrowFn { .. }
        | ExprKind::StrLit(_)
        | ExprKind::RegexLit { .. }
        | ExprKind::IntLit(_)
        | ExprKind::UIntLit(_)
        | ExprKind::FloatLit(_)
        | ExprKind::DecimalLit(_)
        | ExprKind::BoolLit(_)
        | ExprKind::Null
        | ExprKind::None
        | ExprKind::Ident(_)
        | ExprKind::Topic
        | ExprKind::Borrow { .. } => None,
    }
}

fn first_await_dependency_in_expr(expression: &Expr) -> Option<&Expr> {
    match expression.kind() {
        ExprKind::Await(dependency) => Some(dependency),
        ExprKind::CallValue { callee, args, .. } => first_await_dependency_in_expr(callee)
            .or_else(|| args.iter().find_map(first_await_dependency_in_expr)),
        ExprKind::NewSet { initial, .. } | ExprKind::NewMap { initial, .. } => {
            initial.as_deref().and_then(first_await_dependency_in_expr)
        }
        ExprKind::TemplateLit(parts) => parts.iter().find_map(|part| match part {
            crate::ast::TemplatePart::Text(_) => None,
            crate::ast::TemplatePart::Expr(expression, _) => {
                first_await_dependency_in_expr(expression)
            }
        }),
        ExprKind::ObjectLit(fields) => fields
            .iter()
            .find_map(|(_, value)| first_await_dependency_in_expr(value)),
        ExprKind::ObjectUpdate { base, fields } => {
            first_await_dependency_in_expr(base).or_else(|| {
                fields
                    .iter()
                    .find_map(|(_, value)| first_await_dependency_in_expr(value))
            })
        }
        ExprKind::ArrayLit(values) => values.iter().find_map(first_await_dependency_in_expr),
        ExprKind::ArrayRepeat { value, count } => {
            first_await_dependency_in_expr(value).or_else(|| first_await_dependency_in_expr(count))
        }
        ExprKind::FieldAccess { object, .. } | ExprKind::OptionalFieldAccess { object, .. } => {
            first_await_dependency_in_expr(object)
        }
        ExprKind::IndexAccess { object, index } => {
            first_await_dependency_in_expr(object).or_else(|| first_await_dependency_in_expr(index))
        }
        ExprKind::BinOp { left, right, .. }
        | ExprKind::Pipeline { left, right }
        | ExprKind::In {
            key: left,
            object: right,
        } => first_await_dependency_in_expr(left).or_else(|| first_await_dependency_in_expr(right)),
        ExprKind::Range { start, end, .. } => {
            first_await_dependency_in_expr(start).or_else(|| first_await_dependency_in_expr(end))
        }
        ExprKind::ChainedComparison { terms, .. } => {
            terms.iter().find_map(first_await_dependency_in_expr)
        }
        ExprKind::Not(inner)
        | ExprKind::Neg(inner)
        | ExprKind::BitNot(inner)
        | ExprKind::PrefixIncr(inner)
        | ExprKind::PrefixDecr(inner)
        | ExprKind::PostfixIncr(inner)
        | ExprKind::PostfixDecr(inner)
        | ExprKind::Unwrap(inner)
        | ExprKind::Typeof(inner)
        | ExprKind::Spread(inner)
        | ExprKind::TypeAssert { value: inner, .. }
        | ExprKind::Is { expr: inner, .. }
        | ExprKind::ConstAssert(inner)
        | ExprKind::Comptime(inner) => first_await_dependency_in_expr(inner),
        ExprKind::Try(inner) => first_await_dependency_in_expr(inner),
        ExprKind::Ternary {
            cond,
            then_expr,
            else_expr,
        } => first_await_dependency_in_expr(cond)
            .or_else(|| first_await_dependency_in_expr(then_expr))
            .or_else(|| first_await_dependency_in_expr(else_expr)),
        ExprKind::OptionalMethodCall { object, args, .. }
        | ExprKind::MethodCall { object, args, .. } => first_await_dependency_in_expr(object)
            .or_else(|| args.iter().find_map(first_await_dependency_in_expr)),
        ExprKind::FnCall { args, .. } => args.iter().find_map(first_await_dependency_in_expr),
        ExprKind::If { cond, .. } => first_await_dependency_in_expr(cond),
        ExprKind::Loop { .. }
        | ExprKind::ArrowFn { .. }
        | ExprKind::StrLit(_)
        | ExprKind::RegexLit { .. }
        | ExprKind::IntLit(_)
        | ExprKind::UIntLit(_)
        | ExprKind::FloatLit(_)
        | ExprKind::DecimalLit(_)
        | ExprKind::BoolLit(_)
        | ExprKind::Null
        | ExprKind::None
        | ExprKind::Ident(_)
        | ExprKind::Topic
        | ExprKind::Borrow { .. } => None,
    }
}

fn native_function_type(name: &str) -> Option<Type> {
    match name {
        "__tyrus_fs_readFileSync" => Some(Type::Function {
            params: vec![Type::Str, Type::Str],
            ret: Box::new(Type::Str),
        }),
        "__tyrus_fs_writeFileSync" => Some(Type::Function {
            params: vec![Type::Str, Type::Str, Type::Str],
            ret: Box::new(Type::Void),
        }),
        "__tyrus_fs_readdir" => Some(Type::Function {
            params: vec![
                Type::Str,
                Type::Optional(Box::new(Type::Named("ReaddirOptions".to_string()))),
            ],
            ret: Box::new(Type::Array(Box::new(Type::Named("DirEntry".to_string())))),
        }),
        "__tyrus_fs_mkdir" => Some(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Void),
        }),
        "__tyrus_fs_rm" => Some(Type::Function {
            params: vec![
                Type::Str,
                Type::Optional(Box::new(Type::Named("RmOptions".to_string()))),
            ],
            ret: Box::new(Type::Void),
        }),
        "__tyrus_fs_cp" => Some(Type::Function {
            params: vec![
                Type::Str,
                Type::Str,
                Type::Optional(Box::new(Type::Named("CpOptions".to_string()))),
            ],
            ret: Box::new(Type::Void),
        }),
        "__tyrus_fs_mv" => Some(Type::Function {
            params: vec![Type::Str, Type::Str],
            ret: Box::new(Type::Void),
        }),
        "__tyrus_fs_removeAll" => Some(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Void),
        }),
        "__tyrus_fs_stat" => Some(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Named("FileStats".to_string())),
        }),
        "__tyrus_fs_metadata" => Some(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Named("Metadata".to_string())),
        }),
        "__tyrus_fs_disk_usage" => Some(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Named("DiskUsage".to_string())),
        }),
        "__tyrus_fs_mime" => Some(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Optional(Box::new(Type::Str))),
        }),
        "__tyrus_fs_chmod" => Some(Type::Function {
            params: vec![Type::Str, Type::Named("FileMode".to_string())],
            ret: Box::new(Type::Void),
        }),
        "__tyrus_fs_chown" => Some(Type::Function {
            params: vec![Type::Str, Type::U32, Type::U32],
            ret: Box::new(Type::Void),
        }),
        "__tyrus_fs_readlink" => Some(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Str),
        }),
        "__tyrus_fs_symlink" => Some(Type::Function {
            params: vec![Type::Str, Type::Str],
            ret: Box::new(Type::Void),
        }),
        "__tyrus_fs_hard_link" => Some(Type::Function {
            params: vec![Type::Str, Type::Str],
            ret: Box::new(Type::Void),
        }),
        "__tyrus_fs_canonicalize" => Some(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Str),
        }),
        "__tyrus_fs_glob" => Some(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Array(Box::new(Type::Str))),
        }),
        "__tyrus_fs_search" => Some(Type::Function {
            params: vec![
                Type::Str,
                Type::Optional(Box::new(Type::Named("SearchOptions".to_string()))),
            ],
            ret: Box::new(Type::Array(Box::new(Type::Str))),
        }),
        "__tyrus_fs_diff" => Some(Type::Function {
            params: vec![Type::Str, Type::Str],
            ret: Box::new(Type::Named("DiffResult".to_string())),
        }),
        "__tyrus_fs_atomic_write" => Some(Type::Function {
            params: vec![Type::Str, Type::Str],
            ret: Box::new(Type::Void),
        }),
        "__tyrus_fs_temp_dir" => Some(Type::Function {
            params: vec![],
            ret: Box::new(Type::Named("TempDir".to_string())),
        }),
        "__tyrus_fs_temp_file" => Some(Type::Function {
            params: vec![],
            ret: Box::new(Type::Str),
        }),
        "__tyrus_fs_watch" => Some(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Named("FSWatcher".to_string())),
        }),
        "__tyrus_http_createRouter" => Some(Type::Function {
            params: Vec::new(),
            ret: Box::new(Type::Named("HttpRouter".to_string())),
        }),
        "__tyrus_algorithm_suffix_array" => Some(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::Array(Box::new(Type::Usize))),
        }),
        "__tyrus_algorithm_suffix_tree_new" => Some(Type::Function {
            params: vec![Type::Str],
            ret: Box::new(Type::SuffixTree),
        }),
        "__tyrus_algorithm_lca_new" => Some(Type::Function {
            params: vec![
                Type::Array(Box::new(Type::Array(Box::new(Type::Usize)))),
                Type::Usize,
            ],
            ret: Box::new(Type::Lca),
        }),
        "__tyrus_algorithm_hld_new" => Some(Type::Function {
            params: vec![
                Type::Array(Box::new(Type::Array(Box::new(Type::Usize)))),
                Type::Usize,
            ],
            ret: Box::new(Type::Hld),
        }),
        "__tyrus_algorithm_centroid_new" => Some(Type::Function {
            params: vec![Type::Array(Box::new(Type::Array(Box::new(Type::Usize))))],
            ret: Box::new(Type::Centroid),
        }),
        "__tyrus_algorithm_bloom_filter_new" => Some(Type::Function {
            params: vec![Type::Usize, Type::Usize],
            ret: Box::new(Type::BloomFilter),
        }),
        _ => None,
    }
}

/// Number of trailing parameters a native (non-`fn_param_metadata`) import
/// may omit. Native imports carry no `Param` AST nodes, so this is the only
/// place that can express "this native's last N parameters are optional."
/// How many trailing parameters of a native function may be left out.
///
/// This restates what the signature already says for most of these: a trailing
/// `Type::Optional(_)` is exactly an omittable parameter, and deriving the count
/// from the signature would remove the list. Two entries block that today,
/// `cpuTemp` and `notify`, whose signatures declare the trailing parameter as a
/// plain type and lean on this table instead. Making those two say what they
/// mean is what would let this go.
fn native_optional_trailing_param_count(callee: &str) -> usize {
    match callee {
        "fetch" | "__tyrus_http_fetch" => 1,
        "connectWebSocket" | "__tyrus_http_connectWebSocket" => 1,
        "exec" | "__tyrus_process_exec" => 1,
        "cpuTemp" => 1,
        "notify" => 1,
        "approxEqual" => 1,
        // The imported names as well as the targets: a call reaches this table
        // under the name the program wrote, so listing only the targets made
        // `readdir(path)` demand the options it declares optional. A program's
        // own function of the same name has parameter metadata and never gets
        // here.
        "readdir" | "rm" | "cp" | "__tyrus_fs_readdir" | "__tyrus_fs_rm" | "__tyrus_fs_cp" => 1,
        "search" | "__tyrus_fs_search" => 1,
        "tcpConnect" | "tcpListen" | "__tyrus_net_tcpConnect" | "__tyrus_net_tcpListen" => 1,
        "resolve"
        | "reverseLookup"
        | "__tyrus_net_resolve"
        | "__tyrus_net_reverseLookup"
        | "ping"
        | "traceroute"
        | "__tyrus_net_ping"
        | "__tyrus_net_traceroute" => 1,
        _ => 0,
    }
}

fn is_supported_http_scalar_type(ty: &Type) -> bool {
    matches!(
        transparent_type(ty),
        Type::Str
            | Type::Bool
            | Type::F32
            | Type::F64
            | Type::Decimal
            | Type::I32
            | Type::I64
            | Type::Isize
            | Type::U32
            | Type::U64
            | Type::Usize
    )
}

fn transparent_type(ty: &Type) -> &Type {
    match ty {
        Type::Ref(inner) | Type::MutRef(inner) | Type::Readonly(inner) => transparent_type(inner),
        Type::Throws { function, .. } => transparent_type(function),
        _ => ty,
    }
}

/// The type a bare literal has to satisfy. A literal is assignable to `T?`
/// exactly when it is assignable to `T`, so the optional layer is peeled here
/// the same way `Known` values peel it in `is_assignable`.
fn literal_target_type(ty: &Type) -> &Type {
    match transparent_type(ty) {
        Type::Optional(inner) => transparent_type(inner),
        ty => ty,
    }
}

fn promise_payload(ty: &Type) -> Option<&Type> {
    match transparent_type(ty) {
        Type::Apply { name, args } if name == "Promise" && args.len() == 1 => args.first(),
        _ => None,
    }
}

fn is_external_thenable(ty: &Type, interfaces: &HashMap<String, Vec<Field>>) -> bool {
    match transparent_type(ty) {
        Type::Object(fields) => fields.iter().any(|field| field.name == "then"),
        Type::Named(name) => interfaces
            .get(name)
            .is_some_and(|fields| fields.iter().any(|field| field.name == "then")),
        _ => false,
    }
}

fn promise_of(payload: Type) -> Type {
    Type::Apply {
        name: "Promise".to_string(),
        args: vec![payload],
    }
}

fn join_handle_payload(ty: &Type) -> Option<&Type> {
    match transparent_type(ty) {
        Type::Apply { name, args } if name == "JoinHandle" && args.len() == 1 => args.first(),
        _ => None,
    }
}

fn sender_payload(ty: &Type) -> Option<&Type> {
    match transparent_type(ty) {
        Type::Apply { name, args } if name == "Sender" && args.len() == 1 => args.first(),
        _ => None,
    }
}

fn receiver_payload(ty: &Type) -> Option<&Type> {
    match transparent_type(ty) {
        Type::Apply { name, args } if name == "Receiver" && args.len() == 1 => args.first(),
        _ => None,
    }
}

fn readable_stream_payload(ty: &Type) -> Option<&Type> {
    match transparent_type(ty) {
        Type::Apply { name, args } if name == "ReadableStream" && args.len() == 1 => args.first(),
        _ => None,
    }
}

fn writable_stream_payload(ty: &Type) -> Option<&Type> {
    match transparent_type(ty) {
        Type::Apply { name, args } if name == "WritableStream" && args.len() == 1 => args.first(),
        _ => None,
    }
}

fn mutex_payload(ty: &Type) -> Option<&Type> {
    match transparent_type(ty) {
        Type::Apply { name, args } if name == "Mutex" && args.len() == 1 => args.first(),
        _ => None,
    }
}

fn mutex_guard_payload(ty: &Type) -> Option<&Type> {
    match transparent_type(ty) {
        Type::Apply { name, args } if name == "MutexGuard" && args.len() == 1 => args.first(),
        _ => None,
    }
}

/// Whether `ty` is `MutexGuard<T>` directly, or `MutexGuard<T>?` (`tryLock`'s
/// own return shape), either way, a local of this type holds a `Mutex<T>`'s
/// lock and must not be alive across an `await`.
pub(crate) fn is_mutex_guard_typed(ty: &Type) -> bool {
    match transparent_type(ty) {
        Type::Optional(inner) => mutex_guard_payload(inner).is_some(),
        other => mutex_guard_payload(other).is_some(),
    }
}

fn rwlock_payload(ty: &Type) -> Option<&Type> {
    match transparent_type(ty) {
        Type::Apply { name, args } if name == "RwLock" && args.len() == 1 => args.first(),
        _ => None,
    }
}

fn rwlock_read_guard_payload(ty: &Type) -> Option<&Type> {
    match transparent_type(ty) {
        Type::Apply { name, args } if name == "RwReadGuard" && args.len() == 1 => args.first(),
        _ => None,
    }
}

fn rwlock_write_guard_payload(ty: &Type) -> Option<&Type> {
    match transparent_type(ty) {
        Type::Apply { name, args } if name == "RwWriteGuard" && args.len() == 1 => args.first(),
        _ => None,
    }
}

/// Whether `ty` is `RwReadGuard<T>` directly, or `RwReadGuard<T>?`
/// (`tryRead`'s own return shape).
pub(crate) fn is_rwlock_read_guard_typed(ty: &Type) -> bool {
    match transparent_type(ty) {
        Type::Optional(inner) => rwlock_read_guard_payload(inner).is_some(),
        other => rwlock_read_guard_payload(other).is_some(),
    }
}

/// Whether `ty` is `RwWriteGuard<T>` directly, or `RwWriteGuard<T>?`
/// (`tryWrite`'s own return shape).
pub(crate) fn is_rwlock_write_guard_typed(ty: &Type) -> bool {
    match transparent_type(ty) {
        Type::Optional(inner) => rwlock_write_guard_payload(inner).is_some(),
        other => rwlock_write_guard_payload(other).is_some(),
    }
}

/// Whether `ty` is any `RwLock<T>` guard (read or write) directly or
/// through the `Optional<T>` shape `tryRead`/`tryWrite` return. Either kind
/// of guard must not be alive across an `await`, the same way a
/// `MutexGuard<T>` must not.
fn is_rwlock_guard_typed(ty: &Type) -> bool {
    is_rwlock_read_guard_typed(ty) || is_rwlock_write_guard_typed(ty)
}

/// Whether `(type_params, params, ret)` has exactly `spawn`'s shape:
/// `<T>(task: () => Promise<T>): JoinHandle<T>`. There is no symbol-table
/// provenance linking a call site back to the specific native `tyrus:task`
/// export it imported (`Symbol` only carries a `ValueType`, not an import
/// source), and an aliased import (`import { spawn as launch }`) means the
/// callee name at the call site is not reliably `"spawn"` either, so a
/// structural match on the generic function's signature is what identifies
/// "this call is spawning a task" for the `E3030` and
/// `E3031` diagnostics below.
fn is_spawn_shaped(type_params: &[crate::ast::TypeParam], params: &[Type], ret: &Type) -> bool {
    let [crate::ast::TypeParam {
        name: type_param, ..
    }] = type_params
    else {
        return false;
    };
    let [Type::Function {
        params: task_params,
        ret: task_ret,
    }] = params
    else {
        return false;
    };
    if !task_params.is_empty() {
        return false;
    }
    let task_returns_promise_of_t = matches!(
        task_ret.as_ref(),
        Type::Apply { name, args }
            if name == "Promise"
                && args.len() == 1
                && matches!(&args[0], Type::Generic(name) if name == type_param)
    );
    let returns_join_handle_of_t = matches!(
        ret,
        Type::Apply { name, args }
            if name == "JoinHandle"
                && args.len() == 1
                && matches!(&args[0], Type::Generic(name) if name == type_param)
    );
    task_returns_promise_of_t && returns_join_handle_of_t
}

/// Whether `(type_params, params, ret)` has exactly `channel`'s shape:
/// `<T>(capacity?: usize): [Sender<T>, Receiver<T>]`. Same rationale as
/// `is_spawn_shaped`: no symbol-table provenance ties a call back to the
/// specific native export it came from, so recognizing `channel` for the
/// unsupported-payload check below is a structural match.
fn is_channel_shaped(type_params: &[crate::ast::TypeParam], params: &[Type], ret: &Type) -> bool {
    let [crate::ast::TypeParam {
        name: type_param, ..
    }] = type_params
    else {
        return false;
    };
    let [Type::Optional(capacity)] = params else {
        return false;
    };
    if !matches!(capacity.as_ref(), Type::Usize) {
        return false;
    }
    matches!(
        ret,
        Type::Tuple(elements)
            if elements.len() == 2
                && matches!(
                    &elements[0],
                    Type::Apply { name, args }
                        if name == "Sender" && args.len() == 1
                            && matches!(&args[0], Type::Generic(n) if n == type_param)
                )
                && matches!(
                    &elements[1],
                    Type::Apply { name, args }
                        if name == "Receiver" && args.len() == 1
                            && matches!(&args[0], Type::Generic(n) if n == type_param)
                )
    )
}

/// Whether `(type_params, params, ret)` has exactly `Mutex`'s constructor
/// shape: `<T>(value: T): Mutex<T>`. Same rationale as `is_channel_shaped`:
/// no symbol-table provenance ties a call back to the specific native export
/// it came from, so recognizing `Mutex<T>(...)` for the unsupported-payload
/// check below is a structural match.
fn is_mutex_shaped(type_params: &[crate::ast::TypeParam], params: &[Type], ret: &Type) -> bool {
    let [crate::ast::TypeParam {
        name: type_param, ..
    }] = type_params
    else {
        return false;
    };
    let [Type::Generic(param_name)] = params else {
        return false;
    };
    if param_name != type_param {
        return false;
    }
    matches!(
        ret,
        Type::Apply { name, args }
            if name == "Mutex" && args.len() == 1
                && matches!(&args[0], Type::Generic(n) if n == type_param)
    )
}

/// `Mutex<T>` boxes its protected value the exact same way a channel payload
/// is boxed (`channel.rs`/`mutex.rs` in `tyrus-runtime` share the convention),
/// so it is restricted to the same subset: strings, arrays of `Copy`
/// elements, and `Copy` scalars, not arbitrary interfaces.
fn is_supported_mutex_payload(ty: &Type) -> bool {
    is_supported_channel_payload(ty)
}

/// Whether `(type_params, params, ret)` has exactly `RwLock`'s constructor
/// shape: `<T>(value: T): RwLock<T>`. Same rationale as `is_mutex_shaped`.
fn is_rwlock_shaped(type_params: &[crate::ast::TypeParam], params: &[Type], ret: &Type) -> bool {
    let [crate::ast::TypeParam {
        name: type_param, ..
    }] = type_params
    else {
        return false;
    };
    let [Type::Generic(param_name)] = params else {
        return false;
    };
    if param_name != type_param {
        return false;
    }
    matches!(
        ret,
        Type::Apply { name, args }
            if name == "RwLock" && args.len() == 1
                && matches!(&args[0], Type::Generic(n) if n == type_param)
    )
}

/// `RwLock<T>` boxes its protected value the same way `Mutex<T>` does, so it
/// is restricted to the same payload subset.
fn is_supported_rwlock_payload(ty: &Type) -> bool {
    is_supported_channel_payload(ty)
}

/// Whether `(type_params, params)` takes exactly one `JoinHandle<T>[]`
/// argument, the shared shape of `joinAll<T>` and `race<T>`. Both consume
/// every handle in that array (mirroring `.join()`'s own single-consumption
/// rule), so this identifies the call structurally, the same reason
/// `is_channel_shaped` does: no symbol-table provenance ties a call back to
/// the specific native export it came from at this point.
fn is_join_handle_array_consuming_shaped(
    type_params: &[crate::ast::TypeParam],
    params: &[Type],
) -> bool {
    let [crate::ast::TypeParam {
        name: type_param, ..
    }] = type_params
    else {
        return false;
    };
    matches!(
        params,
        [Type::Array(element)]
            if matches!(
                element.as_ref(),
                Type::Apply { name, args }
                    if name == "JoinHandle" && args.len() == 1
                        && matches!(&args[0], Type::Generic(n) if n == type_param)
            )
    )
}

/// `channel<T>` payloads are boxed and moved through the channel the exact
/// same way a `Promise<T>` payload is (see `channel.rs` in `tyrus-runtime`),
/// so they are restricted to the same subset codegen already knows how to
/// box/drop for a settled `Promise<T>`: strings, arrays of `Copy` elements,
/// and `Copy` scalars, not arbitrary interfaces or growable arrays of
/// non-`Copy` elements.
fn is_supported_channel_payload(ty: &Type) -> bool {
    match transparent_type(ty) {
        Type::Str => true,
        Type::Array(element) => element.is_copy(),
        ty => ty.is_copy(),
    }
}

fn function_return_type(value: ValueType) -> Option<Type> {
    match value {
        ValueType::Known(Type::Function { ret, .. }) => Some(*ret),
        _ => None,
    }
}

fn native_field(name: &str, ty: Type) -> Field {
    Field {
        name: name.to_string(),
        ty,
        readonly: true,
        optional: false,
        decorators: Vec::new(),
        span: Span::DUMMY,
    }
}

fn promise_settled_result(payload: Type) -> Type {
    Type::Union(vec![
        Type::Object(vec![
            native_field(
                "status",
                Type::Lit(Box::new(Expr::synthetic(ExprKind::StrLit(
                    "fulfilled".to_string(),
                )))),
            ),
            native_field("value", payload),
        ]),
        Type::Object(vec![
            native_field(
                "status",
                Type::Lit(Box::new(Expr::synthetic(ExprKind::StrLit(
                    "rejected".to_string(),
                )))),
            ),
            native_field("reason", Type::Named("Error".to_string())),
        ]),
    ])
}

/// A receiver that exposes the array surface: a real array, or a tuple read as a
/// sequence. Either may be deeply readonly.
struct SequenceReceiver {
    /// The element type the surface works with.
    element: Type,
    /// The receiver is deeply readonly, so no method may mutate it.
    readonly: bool,
    /// The receiver's length is fixed (a tuple), so a method that grows or
    /// shrinks it cannot exist at all, a stronger reason than `readonly`.
    fixed_length: bool,
}

/// The positions of a tuple receiver, looking through `readonly`.
fn tuple_positions(ty: &ValueType) -> Option<&[Type]> {
    let ValueType::Known(known) = ty else {
        return None;
    };
    match known {
        Type::Tuple(elements) => Some(elements),
        Type::Readonly(inner) => match inner.as_ref() {
            Type::Tuple(elements) => Some(elements),
            _ => None,
        },
        _ => None,
    }
}

/// Whether `AvlTree<T>`, `RedBlackTree<T>`, `SplayTree<T>` and `Treap<T>` can
/// order an element type: numeric scalars, booleans, and strings.
fn ordered_tree_element_allowed(element: &Type) -> bool {
    matches!(
        element,
        Type::Bool
            | Type::I8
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
            | Type::F32
            | Type::F64
            | Type::F128
            | Type::Str
    )
}

fn sequence_receiver(ty: &Type) -> Option<SequenceReceiver> {
    let (inner, readonly) = match ty {
        Type::Readonly(inner) => (inner.as_ref(), true),
        other => (other, false),
    };
    match inner {
        Type::Array(element) => Some(SequenceReceiver {
            element: element.as_ref().clone(),
            readonly,
            fixed_length: false,
        }),
        // Only a uniform tuple exposes the sequence surface. A mixed tuple has no
        // single element to work with, and the lowering has no contiguous run to
        // point at, so it must not type-check either, or the checker would
        // accept calls that codegen cannot emit.
        Type::Tuple(elements) => match tuple_sequence(elements) {
            TupleSequence::Uniform { element } => Some(SequenceReceiver {
                element,
                readonly,
                fixed_length: true,
            }),
            TupleSequence::Mixed { .. } | TupleSequence::Empty => None,
        },
        _ => None,
    }
}

/// Wrap a type read out of a `readonly` value so that `readonly` stays
/// transitive: fields and elements reached through a deeply readonly receiver
/// are themselves readonly. Only mutable containers gain the wrapper,
/// primitives cannot be mutated in place, so they are returned untouched and
/// keep clean diagnostics/hover. Already-`readonly` types are idempotent.
fn deep_readonly(ty: Type) -> Type {
    match ty {
        Type::Readonly(_) => ty,
        Type::Named(_)
        | Type::Array(_)
        | Type::Tuple(_)
        | Type::Object(_)
        | Type::Map(_, _)
        | Type::Set(_)
        | Type::BinaryHeap(_)
        | Type::BinomialHeap(_)
        | Type::UnionFind(_)
        | Type::Counter(_)
        | Type::Deque(_)
        | Type::LinkedList(_)
        | Type::DoubleLinkedList(_)
        | Type::AvlTree(_)
        | Type::RedBlackTree(_)
        | Type::SplayTree(_)
        | Type::Treap(_)
        | Type::SortedSet(_)
        | Type::SkipList(_)
        | Type::SortedMap(_, _)
        | Type::Graph(_, _)
        | Type::FenwickTree
        | Type::BubbleSort
        | Type::SegmentTree
        | Type::SegmentTreeLazy
        | Type::SparseTable
        | Type::BitSet => Type::Readonly(Box::new(ty)),
        other => other,
    }
}

fn object_type_fields_assignable(
    expected_fields: &[crate::ast::Field],
    actual_fields: &[crate::ast::Field],
) -> bool {
    expected_fields.iter().all(|field| {
        actual_fields
            .iter()
            .find(|candidate| candidate.name == field.name)
            .map(|actual| {
                is_assignable(
                    &field_value_type(field),
                    &ValueType::Known(actual.ty.clone()),
                )
            })
            .unwrap_or(field.optional)
    }) && actual_fields.iter().all(|actual| {
        expected_fields
            .iter()
            .any(|field| field.name == actual.name)
    })
}

fn is_const_assertion_value(expr: &Expr) -> bool {
    match expr.kind() {
        ExprKind::StrLit(_)
        | ExprKind::IntLit(_)
        | ExprKind::UIntLit(_)
        | ExprKind::FloatLit(_)
        | ExprKind::DecimalLit(_)
        | ExprKind::BoolLit(_)
        | ExprKind::Null
        | ExprKind::None => true,
        ExprKind::ArrayLit(values) => values.iter().all(|value| match value {
            Expr {
                kind: ExprKind::Spread(inner),
                ..
            } => is_const_assertion_value(inner),
            other => is_const_assertion_value(other),
        }),
        ExprKind::ObjectLit(fields) => fields
            .iter()
            .all(|(_, value)| is_const_assertion_value(value)),
        _ => false,
    }
}

/// The type an `as const` expression produces. Shared with codegen so the value
/// it emits matches the type the checker gave it.
pub fn const_assertion_type(expr: &Expr) -> Type {
    match expr.kind() {
        ExprKind::StrLit(_)
        | ExprKind::IntLit(_)
        | ExprKind::UIntLit(_)
        | ExprKind::FloatLit(_)
        | ExprKind::DecimalLit(_)
        | ExprKind::BoolLit(_)
        | ExprKind::Null
        | ExprKind::None => Type::Lit(Box::new(expr.clone())),
        // `as const` on an array literal produces a fixed-length tuple: each
        // position keeps its own literal type, matching TypeScript.
        ExprKind::ArrayLit(values) => {
            let mut positions = Vec::new();
            for value in values {
                match value.kind() {
                    // A spread contributes the positions of the array it
                    // spreads, so the length stays known at compile time.
                    ExprKind::Spread(inner) => match const_assertion_type(inner) {
                        Type::Readonly(spread) => match *spread {
                            Type::Tuple(mut spread_positions) => {
                                positions.append(&mut spread_positions)
                            }
                            other => positions.push(other),
                        },
                        other => positions.push(other),
                    },
                    _ => positions.push(const_assertion_type(value)),
                }
            }
            Type::Readonly(Box::new(Type::Tuple(positions)))
        }
        ExprKind::ObjectLit(fields) => Type::Object(
            fields
                .iter()
                .map(|(name, value)| crate::ast::Field {
                    name: name.clone(),
                    ty: const_assertion_type(value),
                    readonly: true,
                    optional: false,
                    decorators: Vec::new(),
                    span: Span::DUMMY,
                })
                .collect(),
        ),
        _ => value_type_to_type(&literal_value_type(expr)).unwrap_or(Type::Unknown),
    }
}

fn literal_value_type(expr: &Expr) -> ValueType {
    match expr.kind() {
        ExprKind::StrLit(_) => ValueType::Known(Type::Str),
        ExprKind::RegexLit { .. } => ValueType::Known(Type::Regex),
        ExprKind::IntLit(value) if *value < 0 => ValueType::NegativeIntegerLiteral,
        ExprKind::IntLit(_) => ValueType::IntegerLiteral,
        ExprKind::UIntLit(_) => ValueType::UnsignedIntegerLiteral,
        ExprKind::FloatLit(_) => ValueType::FloatLiteral,
        ExprKind::BoolLit(_) => ValueType::Known(Type::Bool),
        ExprKind::Null | ExprKind::None => ValueType::Null,
        _ => ValueType::Unknown,
    }
}

/// How a tuple behaves when it is consumed as a sequence (`for...of` and the
/// array read methods). The checker, codegen and the LSP all classify from this
/// one place, so they agree on which tuples expose the array surface.
#[derive(Debug, Clone, PartialEq)]
pub enum TupleSequence {
    /// Every position stores the same underlying type, so the tuple is a
    /// contiguous run of `element` and can be walked in place as a slice, with
    /// no allocation.
    Uniform { element: Type },
    /// Positions store different underlying types, so reading one yields the
    /// union of the positions. The in-place slice view cannot represent that,
    /// so the array surface is not offered.
    Mixed { element: Type },
    /// A tuple with no positions: there is no element to expose.
    Empty,
}

impl TupleSequence {
    /// The element type the sequence exposes, or `None` for an empty tuple.
    pub fn element(&self) -> Option<&Type> {
        match self {
            TupleSequence::Uniform { element } | TupleSequence::Mixed { element } => Some(element),
            TupleSequence::Empty => None,
        }
    }

    /// Whether the tuple is a contiguous run that can be walked in place, which
    /// is what the sequence lowering requires.
    pub fn is_uniform(&self) -> bool {
        matches!(self, TupleSequence::Uniform { .. })
    }
}

/// Classify a tuple's positions for sequence use. Uniformity is decided on the
/// *stored* type: `1` and `2` are both `i32` in memory, so `[1, 2]` is a
/// contiguous run even though their literal types differ.
pub fn tuple_sequence(elements: &[Type]) -> TupleSequence {
    let Some(first) = elements.first() else {
        return TupleSequence::Empty;
    };
    let element = elements
        .iter()
        .cloned()
        .reduce(common_const_array_element_type)
        .unwrap_or(Type::Never);
    if elements
        .iter()
        .all(|candidate| tuple_storage_type(candidate) == tuple_storage_type(first))
    {
        TupleSequence::Uniform { element }
    } else {
        TupleSequence::Mixed { element }
    }
}

/// The type a tuple position occupies in memory: a literal type collapses to the
/// primitive it stores, and `readonly`/reference wrappers do not change layout.
fn tuple_storage_type(ty: &Type) -> Type {
    let base = transparent_type(ty);
    literal_type_underlying(base).unwrap_or_else(|| base.clone())
}

fn common_const_array_element_type(left: Type, right: Type) -> Type {
    if left == right {
        return left;
    }
    let left_underlying = literal_type_underlying(&left).unwrap_or(left);
    let right_underlying = literal_type_underlying(&right).unwrap_or(right);
    if transparent_type(&left_underlying) == transparent_type(&right_underlying) {
        left_underlying
    } else {
        Type::Union(vec![left_underlying, right_underlying])
    }
}

fn literal_type_underlying(ty: &Type) -> Option<Type> {
    match ty {
        Type::Lit(expr) => literal_underlying_type(expr),
        _ => None,
    }
}

fn field_value_type(field: &crate::ast::Field) -> Type {
    if field.optional && !matches!(field.ty, Type::Optional(_)) {
        Type::Optional(Box::new(field.ty.clone()))
    } else {
        field.ty.clone()
    }
}

fn http_path_params(path: &str) -> Vec<String> {
    path.split('/')
        .filter_map(|segment| segment.strip_prefix(':'))
        .filter(|name| !name.is_empty())
        .map(|name| {
            name.split(['?', '#', '.'])
                .next()
                .unwrap_or(name)
                .to_string()
        })
        .filter(|name| !name.is_empty())
        .collect()
}

fn http_response_union_type(responses: &[(u16, Type)]) -> Type {
    match responses {
        [] => Type::Unknown,
        [(_, ty)] => ty.clone(),
        responses => Type::Union(responses.iter().map(|(_, ty)| ty.clone()).collect()),
    }
}

fn http_response_map_type(responses: &[(u16, Type)]) -> Type {
    Type::Object(
        responses
            .iter()
            .map(|(status, ty)| Field {
                name: status.to_string(),
                ty: ty.clone(),
                readonly: true,
                optional: false,
                decorators: Vec::new(),
                span: Span::DUMMY,
            })
            .collect(),
    )
}

/// HTTP response statuses that cannot carry a message body. Keeping this rule
/// next to the route contract makes `response: { 204: void }` a compile-time
/// guarantee rather than a convention hidden in the runtime.
fn http_status_forbids_body(status: u16) -> bool {
    (100..=199).contains(&status) || matches!(status, 204 | 205 | 304)
}

fn http_reply_payload(ty: &Type) -> Option<&Type> {
    match ty {
        Type::Apply { name, args } if name == "HttpReply" && args.len() == 1 => args.first(),
        _ => None,
    }
}

fn http_named_param(param: &Param) -> Option<String> {
    match &param.pattern {
        ParamPattern::Name(name) => Some(name.clone()),
        ParamPattern::Array(_) | ParamPattern::Object(_) => None,
    }
}

fn http_reply_finalization_chain_count(expr: &Expr, reply_name: &str) -> usize {
    match expr.kind() {
        ExprKind::MethodCall { object, method, .. }
            if method == "send" || method == "stream" || method == "error" =>
        {
            let inner_count = http_reply_finalization_chain_count(object, reply_name);
            if inner_count > 0 || http_reply_chain_rooted_expr(object, reply_name) {
                inner_count + 1
            } else {
                inner_count
            }
        }
        _ => 0,
    }
}

/// Whether a finalization chain gives the response to a writable body. Unlike
/// `send`, this hands the response slot to the transport before the handler
/// promise resolves, so subsequent uses of `reply` would access released state.
fn http_reply_chain_opens_writable_stream(expr: &Expr, reply_name: &str) -> bool {
    match expr.kind() {
        ExprKind::MethodCall { object, method, .. } if method == "stream" => {
            http_reply_chain_rooted_expr(object, reply_name)
                || http_reply_chain_opens_writable_stream(object, reply_name)
        }
        ExprKind::MethodCall { object, .. } | ExprKind::OptionalMethodCall { object, .. } => {
            http_reply_chain_opens_writable_stream(object, reply_name)
        }
        _ => false,
    }
}

/// The operation that touches the reply controller, rather than the whole
/// statement containing it, so an editor marks the exact unsafe operation.
fn http_reply_method_span(expr: &Expr, reply_name: &str) -> Option<Span> {
    match expr.kind() {
        ExprKind::MethodCall {
            object,
            method_span,
            ..
        } if http_reply_chain_rooted_expr(object, reply_name) && !method_span.is_dummy() => {
            Some(*method_span)
        }
        ExprKind::MethodCall { object, .. } | ExprKind::OptionalMethodCall { object, .. } => {
            http_reply_method_span(object, reply_name)
        }
        _ => None,
    }
}

fn http_reply_status_without_send_expr(expr: &Expr, reply_name: &str) -> bool {
    http_reply_status_expr(expr, reply_name)
}

fn http_reply_status_expr(expr: &Expr, reply_name: &str) -> bool {
    match expr.kind() {
        ExprKind::MethodCall { object, method, .. } if method == "status" => {
            http_reply_chain_rooted_expr(object, reply_name)
        }
        _ => false,
    }
}

/// Whether a trusted proxy entry parses: an address, or a network in CIDR form.
///
/// Kept beside the checker because the runtime's own parser is the authority on
/// what it accepts, and the two must agree or a literal the checker allows is
/// refused at startup.
fn parse_trusted_proxy(value: &str) -> Option<(std::net::IpAddr, u8)> {
    let (address, prefix) = match value.split_once('/') {
        Some((address, prefix)) => (address, Some(prefix)),
        None => (value, None),
    };
    let network: std::net::IpAddr = address.trim().parse().ok()?;
    let full = if network.is_ipv4() { 32 } else { 128 };
    let prefix = match prefix {
        None => full,
        Some(prefix) => {
            let prefix: u8 = prefix.trim().parse().ok()?;
            if prefix > full {
                return None;
            }
            prefix
        }
    };
    Some((network, prefix))
}

/// Which direction a schema is used in, which is what decides whether an
/// optional field is expressible.
///
/// Writing a response only has to leave the field out, so an optional of any
/// supported type works. Reading a request has to tell three outcomes apart,
/// present, absent, and wrong, and absence is distinguished by the status the
/// scalar getter returns. The nested and array readers have no equivalent, so
/// an optional of those cannot be read yet.
#[derive(Clone, Copy, PartialEq, Eq)]
enum HttpSchemaUse {
    Read,
    Write,
}

impl HttpSchemaUse {
    fn allows_optional(self, payload: &Type) -> bool {
        match self {
            Self::Write => true,
            Self::Read => is_supported_http_scalar_type(payload),
        }
    }
}

/// The type an optional field holds when it is present. A field marked
/// `optional` carries the plain type, while one written `T?` wraps it.
fn optional_payload_type(ty: &Type) -> &Type {
    match transparent_type(ty) {
        Type::Optional(inner) => inner,
        other => other,
    }
}

/// Whether a name is a header field name: RFC 9110 tokens, which is what the
/// runtime accepts and what a header can carry without reframing the message.
/// Why a CORS origin literal can never match, or `None` when it can.
///
/// A browser sends `Origin: <scheme>://<host>[:<port>]` and nothing else: no
/// path, no trailing slash, no query. An entry written with any of those is
/// compared against a value that will never contain them, so it silently
/// matches nothing. That failure is invisible at run time, which is exactly why
/// it is worth a compile error.
fn invalid_cors_origin(origin: &str) -> Option<String> {
    if origin == "*" || origin == "null" {
        return None;
    }
    if origin.trim() != origin || origin.is_empty() {
        return Some("an origin carries no surrounding whitespace".to_string());
    }
    if origin
        .bytes()
        .any(|byte| byte.is_ascii_control() || byte == b' ')
    {
        return Some("an origin carries no spaces or control characters".to_string());
    }
    let Some((scheme, rest)) = origin.split_once("://") else {
        return Some(format!(
            "write the scheme too, as `https://{origin}`; a browser sends the origin with one"
        ));
    };
    if scheme.is_empty()
        || !scheme
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'-' | b'.'))
    {
        return Some(format!("`{scheme}` is not a valid scheme"));
    }
    if rest.is_empty() {
        return Some("write the host after the scheme".to_string());
    }
    if let Some(index) = rest.find(['/', '?', '#']) {
        let tail = &rest[index..];
        return Some(format!(
            "drop the trailing `{tail}`: a browser sends only the scheme, host and port, so this entry would never match"
        ));
    }
    None
}

fn is_http_header_name(name: &str) -> bool {
    !name.is_empty()
        && name.bytes().all(|byte| {
            byte.is_ascii_alphanumeric()
                || matches!(
                    byte,
                    b'!' | b'#'
                        | b'$'
                        | b'%'
                        | b'&'
                        | b'\''
                        | b'*'
                        | b'+'
                        | b'-'
                        | b'.'
                        | b'^'
                        | b'_'
                        | b'`'
                        | b'|'
                        | b'~'
                )
        })
}

/// Headers the runtime owns. `content-length`, `connection` and
/// `transfer-encoding` frame the message, so a handler that rewrites one
/// describes a message the server is not sending; `set-cookie` has its own
/// API, which validates the attributes a raw header would not.
fn is_runtime_owned_http_header(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "connection" | "content-length" | "set-cookie" | "transfer-encoding"
    )
}

/// The span of the `send` that finalizes a chain, so a diagnostic about the
/// chain points at the call that sends rather than at the whole route object.
fn http_reply_send_span(expr: &Expr, reply_name: &str) -> Option<Span> {
    match expr.kind() {
        ExprKind::MethodCall {
            object,
            method,
            method_span,
            ..
        } if method == "send" || method == "stream" || method == "error" => {
            http_reply_send_span(object, reply_name).or_else(|| {
                (http_reply_chain_rooted_expr(object, reply_name) && !method_span.is_dummy())
                    .then_some(*method_span)
            })
        }
        ExprKind::OptionalMethodCall { object, method, .. }
            if method == "send" || method == "stream" || method == "error" =>
        {
            http_reply_send_span(object, reply_name)
        }
        _ => None,
    }
}

/// Whether a finalization chain sets the response status before it sends.
///
/// The status is not decoration. The response slot the runtime hands a handler
/// starts at 500, and only `status(...)` moves it, so `reply.send(value)` serves
/// the success payload under a failure status: the client sees a complete body
/// and a 500, and every proxy, retry policy and alert downstream believes the
/// request failed. The flow checker already rejects a `status(...)` that never
/// reaches `send(...)`; this is the same chain read from the other end.
fn http_reply_chain_sets_status(expr: &Expr, reply_name: &str) -> bool {
    match expr.kind() {
        ExprKind::MethodCall { object, method, .. }
        | ExprKind::OptionalMethodCall { object, method, .. } => {
            (method == "status" && http_reply_chain_rooted_expr(object, reply_name))
                || http_reply_chain_sets_status(object, reply_name)
        }
        _ => false,
    }
}

fn http_reply_chain_rooted_expr(expr: &Expr, reply_name: &str) -> bool {
    match expr.kind() {
        ExprKind::Ident(name) if name == reply_name => true,
        ExprKind::MethodCall { object, .. } | ExprKind::OptionalMethodCall { object, .. } => {
            http_reply_chain_rooted_expr(object, reply_name)
        }
        _ => false,
    }
}

fn merge_http_reply_flow_paths(paths: Vec<HttpReplyFlowPath>) -> Vec<HttpReplyFlowPath> {
    paths.into_iter().fold(Vec::new(), |mut merged, path| {
        if !merged.iter().any(|candidate| candidate == &path) {
            merged.push(path);
        }
        merged
    })
}

fn http_reply_flow_contains_complex_control(body: &[Stmt]) -> bool {
    body.iter().any(http_reply_stmt_contains_complex_control)
}

fn http_reply_stmt_contains_complex_control(statement: &Stmt) -> bool {
    match statement.kind() {
        StmtKind::TryCatch { .. }
        | StmtKind::While { .. }
        | StmtKind::DoWhile { .. }
        | StmtKind::For { .. }
        | StmtKind::ForOf { .. }
        | StmtKind::ForIn { .. }
        | StmtKind::Switch { .. }
        | StmtKind::Match { .. } => true,
        StmtKind::Expr(Expr {
            kind:
                ExprKind::If {
                    then_block,
                    else_block,
                    ..
                },
            ..
        }) => {
            http_reply_flow_contains_complex_control(then_block)
                || else_block
                    .as_deref()
                    .is_some_and(http_reply_flow_contains_complex_control)
        }
        StmtKind::Expr(Expr {
            kind: ExprKind::ArrowFn { body, .. },
            ..
        }) => http_reply_flow_contains_complex_control(body),
        _ => false,
    }
}

fn http_reply_status_payload(ty: &Type) -> Option<(u16, Type)> {
    let Type::Apply { name, args } = ty else {
        return None;
    };
    if name != "__HttpReplyStatus" || args.len() != 2 {
        return None;
    }
    let status = match args.first()? {
        Type::Lit(expr) => match expr.as_ref() {
            Expr {
                kind: ExprKind::IntLit(value),
                ..
            } => u16::try_from(*value).ok()?,
            _ => return None,
        },
        _ => return None,
    };
    Some((status, args.get(1)?.clone()))
}

fn http_reply_schema_for_status(reply: &Type, status: u16) -> Option<Type> {
    match transparent_type(reply) {
        Type::Object(fields) => fields
            .iter()
            .find(|field| field.name == status.to_string())
            .map(field_value_type),
        other => Some(other.clone()),
    }
}

fn http_reply_payload_assignable(expected: &Type, actual: &Type) -> bool {
    match transparent_type(expected) {
        Type::Object(fields) => fields
            .iter()
            .map(field_value_type)
            .any(|schema| is_assignable(&schema, &ValueType::Known(actual.clone()))),
        Type::Union(variants) => variants
            .iter()
            .any(|variant| is_assignable(variant, &ValueType::Known(actual.clone()))),
        other => is_assignable(other, &ValueType::Known(actual.clone())),
    }
}

/// Resolve the inferred type of a `const`/`let` initializer written without an
/// annotation. Integer literals default to `i32`, widening to `i64` and then
/// `i128` as needed; float literals default to `f64`. Every other value uses
/// its natural type (`string`, `boolean`, object, array, or a known type).
/// Returns `None` when the type cannot be inferred, e.g. an empty array or an
/// ambiguous union, so the caller can require an explicit annotation.
fn infer_binding_type(value: &Expr, actual: &ValueType) -> Option<Type> {
    if matches!(
        actual,
        ValueType::IntegerLiteral | ValueType::NegativeIntegerLiteral
    ) {
        if let Some(literal) = const_int_value(value) {
            if literal < i128::from(i64::MIN) || literal > i128::from(i64::MAX) {
                return Some(Type::I128);
            }
            if literal < i128::from(i32::MIN) || literal > i128::from(i32::MAX) {
                return Some(Type::I64);
            }
        }
    }
    value_type_to_type(actual)
}

/// Extract a compile-time integer value from a literal or negated literal.
fn const_int_value(expr: &Expr) -> Option<i128> {
    match expr.kind() {
        ExprKind::IntLit(value) => Some(*value),
        ExprKind::Neg(inner) => match inner.as_ref() {
            Expr {
                kind: ExprKind::IntLit(value),
                ..
            } => Some(-value),
            _ => None,
        },
        _ => None,
    }
}

/// Statically evaluate an integer expression when it consists only of integer
/// literals, fixed-width integer bounds, and overflow-checkable arithmetic.
/// `None` means that the expression depends on runtime state or cannot be
/// represented by the signed evaluator (such as a valid `u128` literal);
/// `Err` means an operation on representable values overflowed `i128` before
/// it could be checked against its contextual integer type.
pub const MAX_ARRAY_REPEAT_COUNT: usize = 65_536;

/// Evaluate the restricted integer-constant grammar shared by semantic
/// validation and native code generation.
pub fn integer_constant_value(expr: &Expr) -> Option<Result<i128, ()>> {
    match expr.kind() {
        ExprKind::IntLit(value) => Some(Ok(*value)),
        ExprKind::UIntLit(value) => i128::try_from(*value).ok().map(Ok),
        ExprKind::Neg(inner) => integer_constant_value(inner)
            .map(|value| value.and_then(|value| value.checked_neg().ok_or(()))),
        ExprKind::BitNot(inner) => {
            integer_constant_value(inner).map(|value| value.map(|value| !value))
        }
        ExprKind::FieldAccess { object, field } => {
            let ExprKind::Ident(type_name) = object.kind() else {
                return None;
            };
            let ty = numeric_constant_type(type_name, field)?;
            let (min, max) = integer_type_bounds(&ty)?;
            match field.as_str() {
                "MIN" => Some(Ok(min)),
                "MAX" => max.map(Ok),
                _ => None,
            }
        }
        ExprKind::BinOp { op, left, right } => {
            let left = integer_constant_value(left)?;
            let right = integer_constant_value(right)?;
            Some(left.and_then(|left| {
                right.and_then(|right| {
                    let value = match op {
                        BinOp::Add => left.checked_add(right),
                        BinOp::Sub => left.checked_sub(right),
                        BinOp::Mul => left.checked_mul(right),
                        BinOp::Div => left.checked_div(right),
                        BinOp::Mod => left.checked_rem(right),
                        BinOp::Pow => u32::try_from(right)
                            .ok()
                            .and_then(|power| left.checked_pow(power)),
                        BinOp::BitAnd => Some(left & right),
                        BinOp::BitOr => Some(left | right),
                        BinOp::BitXor => Some(left ^ right),
                        BinOp::Shl => u32::try_from(right)
                            .ok()
                            .and_then(|shift| left.checked_shl(shift)),
                        BinOp::Shr => u32::try_from(right)
                            .ok()
                            .and_then(|shift| left.checked_shr(shift)),
                        _ => return Err(()),
                    };
                    value.ok_or(())
                })
            }))
        }
        ExprKind::TypeAssert { value, .. } | ExprKind::ConstAssert(value) => {
            integer_constant_value(value)
        }
        _ => None,
    }
}

fn is_integer_literal(expr: &Expr) -> bool {
    matches!(expr.kind(), ExprKind::IntLit(_) | ExprKind::UIntLit(_))
        || matches!(expr.kind(), ExprKind::Neg(inner) if matches!(inner.kind(), ExprKind::IntLit(_)))
}

fn value_type_to_type(value: &ValueType) -> Option<Type> {
    match value {
        ValueType::Known(ty) => Some(ty.clone()),
        ValueType::IntegerLiteral => Some(Type::I32),
        ValueType::NegativeIntegerLiteral => Some(Type::I32),
        ValueType::FloatLiteral => Some(Type::F64),
        ValueType::Null => Some(Type::Optional(Box::new(Type::Never))),
        ValueType::Object(fields) => Some(Type::Object(
            fields
                .iter()
                .filter_map(|(name, value)| {
                    value_type_to_type(value).map(|ty| crate::ast::Field {
                        name: name.clone(),
                        ty,
                        readonly: false,
                        optional: false,
                        decorators: Vec::new(),
                        span: Span::DUMMY,
                    })
                })
                .collect(),
        )),
        ValueType::Array(values) => {
            infer_array_element_type(values).map(|ty| Type::Array(Box::new(ty)))
        }
        ValueType::Union(_)
        | ValueType::UnsignedIntegerLiteral
        | ValueType::Unknown
        | ValueType::Error => None,
    }
}

fn literal_expr_matches(expected: &Expr, actual: &Expr) -> bool {
    match (expected, actual) {
        (
            Expr {
                kind: ExprKind::StrLit(expected),
                ..
            },
            Expr {
                kind: ExprKind::StrLit(actual),
                ..
            },
        ) => expected == actual,
        (
            Expr {
                kind: ExprKind::IntLit(expected),
                ..
            },
            Expr {
                kind: ExprKind::IntLit(actual),
                ..
            },
        ) => expected == actual,
        (
            Expr {
                kind: ExprKind::UIntLit(expected),
                ..
            },
            Expr {
                kind: ExprKind::UIntLit(actual),
                ..
            },
        ) => expected == actual,
        (
            Expr {
                kind: ExprKind::FloatLit(expected),
                ..
            },
            Expr {
                kind: ExprKind::FloatLit(actual),
                ..
            },
        ) => expected == actual,
        (
            Expr {
                kind: ExprKind::BoolLit(expected),
                ..
            },
            Expr {
                kind: ExprKind::BoolLit(actual),
                ..
            },
        ) => expected == actual,
        (
            Expr {
                kind: ExprKind::Null,
                ..
            },
            Expr {
                kind: ExprKind::Null,
                ..
            },
        ) => true,
        (
            Expr {
                kind: ExprKind::None,
                ..
            },
            Expr {
                kind: ExprKind::None,
                ..
            },
        ) => true,
        _ => false,
    }
}

fn literal_underlying_type(lit_expr: &Expr) -> Option<Type> {
    match lit_expr.kind() {
        ExprKind::StrLit(_) => Some(Type::Str),
        ExprKind::RegexLit { .. } => Some(Type::Regex),
        ExprKind::IntLit(_) => Some(Type::I32),
        ExprKind::UIntLit(_) => Some(Type::U128),
        ExprKind::FloatLit(_) => Some(Type::F64),
        ExprKind::BoolLit(_) => Some(Type::Bool),
        ExprKind::Null | ExprKind::None => Some(Type::Never),
        _ => None,
    }
}

fn is_lit_assignable_to(ty: &Type, expected: &Type) -> bool {
    match ty {
        Type::Lit(expr) => match expr.as_ref() {
            Expr {
                kind: ExprKind::StrLit(_),
                ..
            } => matches!(transparent_type(expected), Type::Str),
            Expr {
                kind: ExprKind::RegexLit { .. },
                ..
            } => matches!(transparent_type(expected), Type::Regex),
            Expr {
                kind: ExprKind::IntLit(_),
                ..
            } => is_integer_type(transparent_type(expected)),
            Expr {
                kind: ExprKind::UIntLit(_),
                ..
            } => matches!(transparent_type(expected), Type::U128 | Type::Usize),
            Expr {
                kind: ExprKind::FloatLit(_),
                ..
            } => is_float_type(transparent_type(expected)),
            Expr {
                kind: ExprKind::BoolLit(_),
                ..
            } => matches!(transparent_type(expected), Type::Bool),
            _ => false,
        },
        _ => false,
    }
}

fn is_assignable(expected: &Type, actual: &ValueType) -> bool {
    if matches!(expected, Type::Infer | Type::Unknown) {
        return true;
    }
    match actual {
        ValueType::Error | ValueType::Unknown => true,
        ValueType::IntegerLiteral => {
            !matches!(literal_target_type(expected), Type::Lit(_))
                && is_integer_type(literal_target_type(expected))
        }
        ValueType::NegativeIntegerLiteral => {
            !matches!(literal_target_type(expected), Type::Lit(_))
                && matches!(
                    literal_target_type(expected),
                    Type::I8 | Type::I16 | Type::I32 | Type::I64 | Type::I128 | Type::Isize
                )
        }
        ValueType::UnsignedIntegerLiteral => {
            !matches!(literal_target_type(expected), Type::Lit(_))
                && matches!(literal_target_type(expected), Type::U128 | Type::Usize)
        }
        ValueType::FloatLiteral => {
            !matches!(literal_target_type(expected), Type::Lit(_))
                && (is_float_type(literal_target_type(expected))
                    || matches!(literal_target_type(expected), Type::Decimal))
        }
        ValueType::Null => {
            matches!(expected, Type::Optional(_))
        }
        ValueType::Known(actual) => {
            if matches!(actual, Type::Never) {
                return true;
            }
            match (expected, actual) {
                (Type::Ref(expected), Type::Ref(actual))
                | (Type::Ref(expected), Type::MutRef(actual))
                | (Type::MutRef(expected), Type::MutRef(actual)) => {
                    return transparent_type(expected) == transparent_type(actual)
                        || is_lit_assignable_to(actual, expected);
                }
                (Type::MutRef(_), Type::Ref(_)) => return false,
                (Type::Ref(_) | Type::MutRef(_), _) => return false,
                (_, Type::Ref(_) | Type::MutRef(_)) => return false,
                _ => {}
            }
            if let Type::Readonly(inner) = actual {
                // A readonly array or tuple must not be laundered into a mutable
                // array/tuple: that binding could then mutate the value the
                // `readonly` type promised to protect. It is only assignable to a
                // readonly target. Readonly objects and named types keep flowing
                // into mutable targets, mirroring how readonly object properties
                // stay assignable in TypeScript.
                if matches!(inner.as_ref(), Type::Array(_) | Type::Tuple(_)) {
                    return match expected {
                        Type::Readonly(expected_inner) => {
                            is_assignable(expected_inner, &ValueType::Known(*inner.clone()))
                        }
                        _ => false,
                    };
                }
                return is_assignable(expected, &ValueType::Known(*inner.clone()));
            }
            // A tuple fills an array whose element every position fits; the array
            // copies it, so nothing is aliased. A readonly tuple is already held
            // back above unless the target is readonly too, which keeps rule 5.
            if let (Type::Array(element), Type::Tuple(positions)) = (expected, actual) {
                return !positions.is_empty()
                    && positions.iter().all(|position| {
                        is_assignable(element, &ValueType::Known(position.clone()))
                    });
            }
            match expected {
                Type::Apply { name, args } if name == "HttpReply" && args.len() == 1 => {
                    match actual {
                        Type::Apply {
                            name: actual_name,
                            args: actual_args,
                        } if actual_name == "HttpReply" && actual_args.len() == 1 => {
                            http_reply_payload_assignable(&args[0], &actual_args[0])
                        }
                        _ => false,
                    }
                }
                Type::Apply { name, args } if name == "Promise" && args.len() == 1 => {
                    match actual {
                        Type::Apply {
                            name: actual_name,
                            args: actual_args,
                        } if actual_name == "Promise" && actual_args.len() == 1 => {
                            is_assignable(&args[0], &ValueType::Known(actual_args[0].clone()))
                        }
                        _ => false,
                    }
                }
                Type::Readonly(inner) => is_assignable(inner, &ValueType::Known(actual.clone())),
                Type::Optional(inner) => match actual {
                    Type::Optional(actual_inner) => {
                        transparent_type(inner) == transparent_type(actual_inner)
                            || is_lit_assignable_to(actual_inner, inner)
                    }
                    _ => {
                        transparent_type(inner) == transparent_type(actual)
                            || is_lit_assignable_to(actual, inner)
                    }
                },
                Type::Never => false,
                Type::Lit(expected_lit) => {
                    if let Type::Lit(actual_lit) = actual {
                        expected_lit == actual_lit
                    } else {
                        false
                    }
                }
                // A `Graph` parameter is generic over its node type, so an
                // expected `Graph(Infer, i32)` accepts any `Graph<N, i32>`
                // handle (path algorithms share index-based results) but
                // rejects weights that do not fit the `i32` distance type.
                Type::Graph(expected_node, expected_weight) => match actual {
                    Type::Graph(actual_node, actual_weight) => {
                        is_assignable(expected_node, &ValueType::Known((**actual_node).clone()))
                            && is_assignable(
                                expected_weight,
                                &ValueType::Known((**actual_weight).clone()),
                            )
                    }
                    _ => false,
                },
                _ => {
                    transparent_type(expected) == transparent_type(actual)
                        || is_lit_assignable_to(actual, expected)
                }
            }
        }
        ValueType::Object(fields) => match expected {
            Type::Object(expected_fields) => {
                expected_fields.iter().all(|expected_field| {
                    fields
                        .iter()
                        .find(|(actual_name, _)| actual_name == &expected_field.name)
                        .map(|(_, actual_ty)| {
                            is_assignable(&field_value_type(expected_field), actual_ty)
                        })
                        .unwrap_or(expected_field.optional)
                }) && fields.iter().all(|(actual_name, _)| {
                    expected_fields
                        .iter()
                        .any(|expected_field| expected_field.name == *actual_name)
                })
            }
            Type::Readonly(inner) => is_assignable(inner, actual),
            _ => false,
        },
        ValueType::Array(elements) => match expected {
            Type::Array(element) => elements.iter().all(|elem| is_assignable(element, elem)),
            Type::Readonly(inner) => is_assignable(inner, actual),
            _ => false,
        },
        ValueType::Union(variants) => variants
            .iter()
            .all(|variant| is_assignable(expected, variant)),
    }
}

fn common_union_field_type(variants: &[Type], field: &str) -> Option<Type> {
    let mut common = None;
    for variant in variants {
        let Type::Object(fields) = variant else {
            return None;
        };
        let field_ty = fields
            .iter()
            .find(|candidate| candidate.name == field)
            .map(|candidate| candidate.ty.clone())?;
        common = match common {
            None => Some(field_ty),
            Some(existing) => common_field_type(existing, field_ty),
        };
    }
    common
}

/// The one type every variant of a union erases to, when they all erase to the
/// same one.
///
/// `"active" | "inactive" | "pending"` erases to `string`; `i32 | string` to
/// nothing. It is what makes a member access on a closed set of literals answer
/// the same as the member access on the type they are literals of.
fn common_underlying_type(variants: &[Type]) -> Option<Type> {
    let mut common: Option<Type> = None;
    for variant in variants {
        let underlying = match transparent_type(variant) {
            Type::Lit(expr) => literal_underlying_type(expr)?,
            other => other.clone(),
        };
        match &common {
            None => common = Some(underlying),
            Some(existing) if *existing == underlying => {}
            Some(_) => return None,
        }
    }
    common
}

fn common_field_type(left: Type, right: Type) -> Option<Type> {
    if left == right {
        return Some(left);
    }
    let left_underlying = match &left {
        Type::Lit(expr) => literal_underlying_type(expr),
        other => Some(other.clone()),
    };
    let right_underlying = match &right {
        Type::Lit(expr) => literal_underlying_type(expr),
        other => Some(other.clone()),
    };
    match (left_underlying, right_underlying) {
        (Some(left), Some(right)) if transparent_type(&left) == transparent_type(&right) => {
            Some(left)
        }
        _ => None,
    }
}

fn types_overlap(left: &ValueType, right: &ValueType) -> bool {
    match (left, right) {
        (ValueType::Error | ValueType::Unknown, _) | (_, ValueType::Error | ValueType::Unknown) => {
            true
        }
        (ValueType::Null, ValueType::Known(Type::Optional(_)))
        | (ValueType::Known(Type::Optional(_)), ValueType::Null)
        | (ValueType::Null, ValueType::Null) => true,
        (ValueType::IntegerLiteral, other)
        | (other, ValueType::IntegerLiteral)
        | (ValueType::NegativeIntegerLiteral, other)
        | (other, ValueType::NegativeIntegerLiteral)
        | (ValueType::UnsignedIntegerLiteral, other)
        | (other, ValueType::UnsignedIntegerLiteral) => is_numeric(other),
        (ValueType::FloatLiteral, other) | (other, ValueType::FloatLiteral) => is_numeric(other),
        (ValueType::Known(left), ValueType::Known(right)) => {
            if matches!(left, Type::Unknown) || matches!(right, Type::Unknown) {
                true
            } else if matches!(left, Type::Never) || matches!(right, Type::Never) {
                false
            } else if transparent_type(left) == transparent_type(right)
                || is_lit_assignable_to(left, right)
                || is_lit_assignable_to(right, left)
            {
                true
            } else {
                // A union overlaps whatever any of its variants overlaps. This
                // is what makes `status === "inactive"` a legal question about a
                // `"active" | "inactive" | "pending"`: comparing the union with
                // one of its own literals was rejected outright, which left the
                // most basic operation on a literal union impossible to write.
                //
                // The two `ValueType::Union` arms below do the same for the
                // inferred kind of union; this one is for a union that was
                // written down as a type.
                let overlaps_variant = |variants: &[Type], other: &Type| {
                    variants.iter().any(|variant| {
                        types_overlap(
                            &ValueType::Known(variant.clone()),
                            &ValueType::Known(other.clone()),
                        )
                    })
                };
                union_variants_of(left).is_some_and(|variants| overlaps_variant(variants, right))
                    || union_variants_of(right)
                        .is_some_and(|variants| overlaps_variant(variants, left))
            }
        }
        (ValueType::Array(left), ValueType::Array(right)) => {
            left.len() == right.len()
                && left
                    .iter()
                    .zip(right)
                    .all(|(left, right)| types_overlap(left, right))
        }
        (ValueType::Union(left), right) => left.iter().any(|l| types_overlap(l, right)),
        (left, ValueType::Union(right)) => right.iter().any(|r| types_overlap(left, r)),
        _ => false,
    }
}

/// The variants of a union, seeing through aliases and `readonly`.
fn union_variants_of(ty: &Type) -> Option<&[Type]> {
    match transparent_type(ty) {
        Type::Union(variants) => Some(variants),
        _ => None,
    }
}

fn transparent_value_type(value: &ValueType) -> Option<&Type> {
    match value {
        ValueType::Known(ty) => Some(transparent_type(ty)),
        _ => None,
    }
}

fn infer_generic_types(
    expected: &Type,
    actual: &ValueType,
    substitutions: &mut HashMap<String, Type>,
) {
    let actual = match actual {
        ValueType::Known(ty) => Some(ty.clone()),
        ValueType::IntegerLiteral => Some(Type::I32),
        ValueType::NegativeIntegerLiteral => Some(Type::I32),
        ValueType::FloatLiteral => Some(Type::F64),
        ValueType::Object(_) | ValueType::Array(_) | ValueType::Union(_) => {
            value_type_to_type(actual).map(widen_generic_inference_type)
        }
        _ => None,
    };
    match (expected, actual) {
        (Type::Generic(name), Some(actual)) => {
            substitutions.entry(name.clone()).or_insert(actual);
        }
        (Type::Array(expected), Some(Type::Array(actual)))
        | (Type::Ref(expected), Some(Type::Ref(actual)))
        | (Type::MutRef(expected), Some(Type::MutRef(actual)))
        | (Type::Optional(expected), Some(Type::Optional(actual))) => {
            infer_generic_types(expected, &ValueType::Known(*actual), substitutions);
        }
        (Type::Tuple(expected), Some(Type::Tuple(actual))) if expected.len() == actual.len() => {
            for (expected, actual) in expected.iter().zip(actual) {
                infer_generic_types(expected, &ValueType::Known(actual.clone()), substitutions);
            }
        }
        (
            Type::Function {
                ret: expected_ret, ..
            },
            Some(Type::Function {
                ret: actual_ret, ..
            }),
        ) => {
            infer_generic_types(expected_ret, &ValueType::Known(*actual_ret), substitutions);
        }
        (
            Type::Apply {
                name: expected_name,
                args: expected_args,
            },
            Some(Type::Apply {
                name: actual_name,
                args: actual_args,
            }),
        ) if expected_name == &actual_name && expected_args.len() == actual_args.len() => {
            for (expected, actual) in expected_args.iter().zip(actual_args) {
                infer_generic_types(expected, &ValueType::Known(actual), substitutions);
            }
        }
        _ => {}
    }
}

fn widen_generic_inference_type(ty: Type) -> Type {
    match ty {
        Type::Lit(expression) => match expression.kind() {
            ExprKind::StrLit(_) => Type::Str,
            ExprKind::BoolLit(_) => Type::Bool,
            ExprKind::IntLit(_) => Type::I32,
            ExprKind::UIntLit(_) => Type::U128,
            ExprKind::FloatLit(_) => Type::F64,
            _ => Type::Lit(expression),
        },
        Type::Object(fields) => Type::Object(
            fields
                .into_iter()
                .map(|field| Field {
                    ty: widen_generic_inference_type(field.ty),
                    ..field
                })
                .collect(),
        ),
        Type::Array(inner) => Type::Array(Box::new(widen_generic_inference_type(*inner))),
        Type::Tuple(elements) => Type::Tuple(
            elements
                .into_iter()
                .map(widen_generic_inference_type)
                .collect(),
        ),
        other => other,
    }
}

fn jwt_claim_field_type_supported(ty: &Type) -> bool {
    matches!(
        ty,
        Type::Str
            | Type::Bool
            | Type::F32
            | Type::F64
            | Type::Decimal
            | Type::I32
            | Type::I64
            | Type::U32
            | Type::U64
    )
}

fn substitute_generics(ty: &Type, substitutions: &HashMap<String, Type>) -> Type {
    match ty {
        Type::Generic(name) => substitutions
            .get(name)
            .cloned()
            .unwrap_or_else(|| ty.clone()),
        Type::Array(inner) => Type::Array(Box::new(substitute_generics(inner, substitutions))),
        Type::Tuple(elements) => Type::Tuple(
            elements
                .iter()
                .map(|element| substitute_generics(element, substitutions))
                .collect(),
        ),
        Type::Ref(inner) => Type::Ref(Box::new(substitute_generics(inner, substitutions))),
        Type::MutRef(inner) => Type::MutRef(Box::new(substitute_generics(inner, substitutions))),
        Type::Optional(inner) => {
            Type::Optional(Box::new(substitute_generics(inner, substitutions)))
        }
        Type::Result { success, error } => Type::Result {
            success: Box::new(substitute_generics(success, substitutions)),
            error: Box::new(substitute_generics(error, substitutions)),
        },
        Type::Function { params, ret } => Type::Function {
            params: params
                .iter()
                .map(|param| substitute_generics(param, substitutions))
                .collect(),
            ret: Box::new(substitute_generics(ret, substitutions)),
        },
        Type::Apply { name, args } => Type::Apply {
            name: name.clone(),
            args: args
                .iter()
                .map(|argument| substitute_generics(argument, substitutions))
                .collect(),
        },
        _ => ty.clone(),
    }
}

fn infer_array_element_type(values: &[ValueType]) -> Option<Type> {
    let first = values.first()?;
    let inferred = match first {
        ValueType::IntegerLiteral => Type::I32,
        ValueType::NegativeIntegerLiteral => Type::I32,
        ValueType::FloatLiteral => Type::F64,
        ValueType::Known(ty) => ty.clone(),
        _ => return None,
    };
    values
        .iter()
        .all(|value| is_assignable(&inferred, value))
        .then_some(inferred)
}

/// The key and value types of `Map([[k, v], ...])`, read off the already
/// checked initializer. Every entry has to be a pair, and the keys and the
/// values each have to agree on a single type, the same rule an array
/// literal's elements answer to, applied to the two halves separately.
fn infer_map_entry_types(entries: &ValueType) -> Option<(Type, Type)> {
    // An initializer that already has a type (a binding, not a literal) names
    // the pair directly.
    let entries = match entries {
        ValueType::Array(entries) => entries,
        ValueType::Known(Type::Array(entry)) => match transparent_type(entry) {
            Type::Tuple(pair) if pair.len() == 2 => {
                return Some((pair[0].clone(), pair[1].clone()));
            }
            _ => return None,
        },
        _ => return None,
    };
    let mut keys = Vec::with_capacity(entries.len());
    let mut values = Vec::with_capacity(entries.len());
    for entry in entries {
        let (key, value) = match entry {
            ValueType::Array(pair) if pair.len() == 2 => (pair[0].clone(), pair[1].clone()),
            ValueType::Known(ty) => match transparent_type(ty) {
                Type::Tuple(pair) if pair.len() == 2 => (
                    ValueType::Known(pair[0].clone()),
                    ValueType::Known(pair[1].clone()),
                ),
                _ => return None,
            },
            _ => return None,
        };
        keys.push(key);
        values.push(value);
    }
    Some((
        infer_array_element_type(&keys)?,
        infer_array_element_type(&values)?,
    ))
}

fn infer_callback_return(values: &[ValueType]) -> Option<Type> {
    let first = values.first()?;
    let inferred = match first {
        ValueType::IntegerLiteral => Type::I32,
        ValueType::NegativeIntegerLiteral => Type::I32,
        ValueType::FloatLiteral => Type::F64,
        ValueType::Known(ty) => ty.clone(),
        ValueType::Null => return None,
        ValueType::Array(values) => Type::Array(Box::new(infer_array_element_type(values)?)),
        ValueType::UnsignedIntegerLiteral
        | ValueType::Unknown
        | ValueType::Error
        | ValueType::Object(_)
        | ValueType::Union(_) => return None,
    };
    values
        .iter()
        .all(|value| concrete_value_type(value).as_ref() == Some(&inferred))
        .then_some(inferred)
}

fn concrete_value_type(value: &ValueType) -> Option<Type> {
    match value {
        ValueType::Known(ty) => Some(ty.clone()),
        ValueType::IntegerLiteral => Some(Type::I32),
        ValueType::NegativeIntegerLiteral => Some(Type::I32),
        ValueType::FloatLiteral => Some(Type::F64),
        ValueType::Array(values) => Some(Type::Array(Box::new(infer_array_element_type(values)?))),
        ValueType::Null
        | ValueType::UnsignedIntegerLiteral
        | ValueType::Unknown
        | ValueType::Error
        | ValueType::Object(_)
        | ValueType::Union(_) => None,
    }
}

fn static_object_projection_key_names(value: &ValueType) -> Option<Vec<String>> {
    let ValueType::Known(ty) = value else {
        return None;
    };
    let element = match transparent_type(ty) {
        Type::Array(element) => element.as_ref(),
        _ => return None,
    };
    static_string_literal_type_names(element)
}

fn static_string_literal_type_names(ty: &Type) -> Option<Vec<String>> {
    match transparent_type(ty) {
        Type::Never => Some(Vec::new()),
        Type::Lit(expr) => match expr.kind() {
            ExprKind::StrLit(name) => Some(vec![name.clone()]),
            _ => None,
        },
        Type::Union(variants) => variants
            .iter()
            .map(static_string_literal_type_names)
            .collect::<Option<Vec<_>>>()
            .map(|names| names.into_iter().flatten().collect()),
        _ => None,
    }
}

fn is_numeric(ty: &ValueType) -> bool {
    matches!(
        ty,
        ValueType::IntegerLiteral
            | ValueType::UnsignedIntegerLiteral
            | ValueType::FloatLiteral
            | ValueType::NegativeIntegerLiteral
    ) || matches!(ty, ValueType::Known(known) if is_numeric_type(transparent_type(known)))
        || matches!(ty, ValueType::Unknown | ValueType::Error)
}

fn is_integer_value(ty: &ValueType) -> bool {
    matches!(
        ty,
        ValueType::IntegerLiteral
            | ValueType::NegativeIntegerLiteral
            | ValueType::UnsignedIntegerLiteral
    ) || matches!(ty, ValueType::Known(known) if is_integer_type(transparent_type(known)))
        || matches!(ty, ValueType::Unknown | ValueType::Error)
}

fn is_optional_value(ty: &ValueType) -> bool {
    matches!(ty, ValueType::Known(Type::Optional(_)))
}

fn is_result_value(ty: &ValueType) -> bool {
    matches!(ty, ValueType::Known(Type::Result { .. }))
}

fn binop_display_name(op: &BinOp) -> &'static str {
    match op {
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Mul => "*",
        BinOp::Div => "/",
        BinOp::Mod => "%",
        BinOp::Pow => "**",
        BinOp::Eq => "===",
        BinOp::Neq => "!==",
        BinOp::Gt => ">",
        BinOp::Lt => "<",
        BinOp::Gte => ">=",
        BinOp::Lte => "<=",
        BinOp::And => "&&",
        BinOp::Or => "||",
        BinOp::NullCoalesce => "??",
        BinOp::BitAnd => "&",
        BinOp::BitOr => "|",
        BinOp::BitXor => "^",
        BinOp::Shl => "<<",
        BinOp::Shr => ">>",
        BinOp::UShr => ">>>",
    }
}

fn is_numeric_type(ty: &Type) -> bool {
    is_integer_type(ty) || is_float_type(ty) || matches!(ty, Type::Decimal)
}

fn value_type_is_decimal(value: &ValueType) -> bool {
    matches!(value, ValueType::Known(ty) if matches!(transparent_type(ty), Type::Decimal))
}

/// Named types the compiler provides rather than the program declaring them.
/// They are not in `interfaces`/`enums`/`type_aliases`, so a name check has to
/// know them by name or it would reject `Promise<T>` as undeclared.
fn is_builtin_type_name(name: &str) -> bool {
    matches!(
        name,
        "Promise"
            | "Mutex"
            | "MutexGuard"
            | "RwLock"
            | "RwReadGuard"
            | "RwWriteGuard"
            | "Semaphore"
            | "SemaphorePermit"
            | "Tuple"
            | "Optional"
            | "Result"
            | "Range"
            | "Error"
            | "AggregateError"
            | "__HttpReplyStatus"
            | "DigestStream"
    )
}

/// Whether a value can take part in an `as` numeric conversion, including the
/// literals that have not yet been given a concrete numeric type.
fn value_type_is_numeric(value: &ValueType) -> bool {
    match value {
        ValueType::Known(ty) => is_numeric_type(transparent_type(ty)),
        ValueType::IntegerLiteral
        | ValueType::NegativeIntegerLiteral
        | ValueType::UnsignedIntegerLiteral
        | ValueType::FloatLiteral => true,
        _ => false,
    }
}

fn is_integer_type(ty: &Type) -> bool {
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

fn is_unsigned_integer_type(ty: &Type) -> bool {
    matches!(
        ty,
        Type::U8 | Type::U16 | Type::U32 | Type::U64 | Type::U128 | Type::Usize
    )
}

fn is_float_type(ty: &Type) -> bool {
    matches!(ty, Type::F32 | Type::F64 | Type::F128)
}

/// Whether `ty` may be a `Set` element or `Map` key: a scalar the runtime can
/// hash by content (string) or by raw bytes (numbers and booleans).
fn is_collection_key_type(ty: &Type) -> bool {
    let ty = transparent_type(ty);
    matches!(ty, Type::Str | Type::Bool | Type::Char | Type::Decimal)
        || is_integer_type(ty)
        || is_float_type(ty)
}

/// Whether a value can be rendered to a string with `.toString()`: any numeric
/// scalar, `boolean` or `string`.
fn is_stringifiable_scalar(value: &ValueType) -> bool {
    if matches!(
        value,
        ValueType::IntegerLiteral
            | ValueType::NegativeIntegerLiteral
            | ValueType::UnsignedIntegerLiteral
            | ValueType::FloatLiteral
    ) {
        return true;
    }
    match transparent_value_type(value) {
        Some(ty) => {
            matches!(ty, Type::Str | Type::Bool | Type::Char)
                || is_integer_type(ty)
                || is_float_type(ty)
                || matches!(ty, Type::Decimal)
        }
        None => false,
    }
}

/// The type of `<type>.MIN` / `<type>.MAX`.
///
/// `isize` and `usize` are deliberately absent: they are as wide as a pointer on
/// the machine the program is built for, so their bounds are not a property of
/// the language and cannot be written down portably. Use a fixed-width type when
/// the limit itself matters.
fn numeric_constant_type(type_name: &str, field: &str) -> Option<Type> {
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
        "decimal" => Some(Type::Decimal),
        _ => None,
    }
}

/// The inclusive bounds of an integer type, used to reject a literal that does
/// not fit the type it is annotated with. `u128`'s upper bound is `None`: it
/// reaches past `i128::MAX`, which is the widest value a literal can carry.
///
/// `isize` and `usize` have no entry for the same reason they have no `MIN`/`MAX`
/// (see [`numeric_constant_type`]): their width is a property of the target
/// machine, so a literal cannot be proven out of range at compile time.
fn integer_type_bounds(ty: &Type) -> Option<(i128, Option<i128>)> {
    Some(match ty {
        Type::I8 => (i128::from(i8::MIN), Some(i128::from(i8::MAX))),
        Type::I16 => (i128::from(i16::MIN), Some(i128::from(i16::MAX))),
        Type::I32 => (i128::from(i32::MIN), Some(i128::from(i32::MAX))),
        Type::I64 => (i128::from(i64::MIN), Some(i128::from(i64::MAX))),
        Type::I128 => (i128::MIN, Some(i128::MAX)),
        Type::U8 => (0, Some(i128::from(u8::MAX))),
        Type::U16 => (0, Some(i128::from(u16::MAX))),
        Type::U32 => (0, Some(i128::from(u32::MAX))),
        Type::U64 => (0, Some(i128::from(u64::MAX))),
        Type::U128 => (0, None),
        _ => return None,
    })
}

/// The narrowest integer type that holds `literal`, the annotation the `help:`
/// suggests. It keeps the signedness the code already asked for: a value written
/// against a `u8` is offered a wider *unsigned* type, so the suggestion does not
/// quietly turn an unsigned binding into a signed one.
fn narrowest_integer_type_for(literal: i128, rejected: &Type) -> Option<&'static str> {
    let unsigned: [&str; 5] = ["u8", "u16", "u32", "u64", "u128"];
    let signed: [&str; 5] = ["i8", "i16", "i32", "i64", "i128"];
    let candidates = if is_unsigned_integer_type(rejected) && literal >= 0 {
        unsigned
    } else {
        signed
    };
    candidates.into_iter().find(|name| {
        type_name_to_type(name)
            .and_then(|ty| integer_type_bounds(&ty))
            .is_some_and(|(min, max)| literal >= min && max.is_none_or(|max| literal <= max))
    })
}

fn type_name_to_type(name: &str) -> Option<Type> {
    match name {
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
        _ => None,
    }
}

fn is_string(ty: &ValueType) -> bool {
    matches!(ty, ValueType::Known(known) if matches!(transparent_type(known), Type::Str))
}

fn is_console_value(ty: &ValueType) -> bool {
    matches!(ty, ValueType::Unknown | ValueType::Error)
        || is_numeric(ty)
        || is_string(ty)
        || matches!(ty, ValueType::Known(known) if matches!(transparent_type(known), Type::Regex | Type::Bool | Type::Char))
        || matches!(
            ty,
            ValueType::Known(known)
                if matches!(transparent_type(known), Type::Unknown | Type::Lit(_))
        )
        || matches!(ty, ValueType::Known(Type::Union(variants)) if variants.iter().all(|v| {
            is_console_value(&ValueType::Known(v.clone()))
        }))
        || matches!(ty, ValueType::Known(Type::Tuple(elements)) if elements.iter().all(|element| {
            is_console_value(&ValueType::Known(element.clone()))
        }))
        // Arrays print as `[e0, e1, …]` when every element is printable.
        || matches!(ty, ValueType::Known(Type::Array(element) | Type::Readonly(element))
            if is_console_value(&ValueType::Known((**element).clone())))
        || matches!(
            ty,
            ValueType::Known(Type::Named(_) | Type::Object(_)) | ValueType::Object(_)
        )
}

fn is_template_value(ty: &ValueType) -> bool {
    // Arrays print via `console.log` but cannot be interpolated into a template
    // string yet, so keep rejecting `${array}` at type-check time rather than
    // letting it reach codegen.
    if matches!(ty, ValueType::Known(known) if matches!(transparent_type(known), Type::Array(_))) {
        return false;
    }
    is_console_value(ty) || matches!(ty, ValueType::Null)
}

/// The dotted path an expression reads, when it is a chain of field reads over
/// a binding. `request.query.name` becomes `"request.query.name"`; anything
/// with a call or an index in it has no stable path and yields `None`.
fn expression_path(expr: &Expr) -> Option<String> {
    match expr.kind() {
        ExprKind::Ident(name) => Some(name.clone()),
        ExprKind::FieldAccess { object, field } => {
            Some(format!("{}.{field}", expression_path(object)?))
        }
        _ => None,
    }
}

fn expression_subject(expr: &Expr) -> Option<&str> {
    match expr.kind() {
        ExprKind::Ident(name) | ExprKind::Borrow { name, .. } => Some(name),
        ExprKind::FnCall { callee, .. } => Some(callee),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FactKind {
    Value,
    Length,
}

impl ValidatorFacts {
    fn evaluate_value_condition(&self, op: &BinOp, literal: &Expr) -> Option<FactCondition> {
        if matches!(literal.kind(), ExprKind::Null) && self.non_null {
            return match op {
                BinOp::Eq => Some(FactCondition::AlwaysFalse),
                BinOp::Neq => Some(FactCondition::AlwaysTrue),
                _ => None,
            };
        }
        if let Some(allowed) = &self.allowed_literals {
            let contains = allowed
                .iter()
                .any(|candidate| literal_expr_matches(candidate, literal));
            match op {
                BinOp::Eq if !contains => return Some(FactCondition::AlwaysFalse),
                BinOp::Neq if !contains => return Some(FactCondition::AlwaysTrue),
                BinOp::Eq if allowed.len() == 1 && contains => {
                    return Some(FactCondition::AlwaysTrue);
                }
                BinOp::Neq if allowed.len() == 1 && contains => {
                    return Some(FactCondition::AlwaysFalse);
                }
                _ => {}
            }
        }
        if self
            .disallowed_literals
            .iter()
            .any(|candidate| literal_expr_matches(candidate, literal))
        {
            return match op {
                BinOp::Eq => Some(FactCondition::AlwaysFalse),
                BinOp::Neq => Some(FactCondition::AlwaysTrue),
                _ => None,
            };
        }
        let value = numeric_literal_value(literal)?;
        evaluate_numeric_bounds(op, value, self.numeric_min, self.numeric_max)
    }

    fn evaluate_length_condition(&self, op: &BinOp, literal: &Expr) -> Option<FactCondition> {
        let value = integer_literal_value(literal)? as f64;
        evaluate_numeric_bounds(
            op,
            value,
            self.length_min.map(|value| value as f64),
            self.length_max.map(|value| value as f64),
        )
    }
}

fn facts_from_decorators(decorators: &[ValidatorDecorator]) -> ValidatorFacts {
    let mut facts = ValidatorFacts::default();
    for decorator in decorators {
        match decorator.name.as_str() {
            "equal" => {
                if let Some(literal) = primitive_fact_literal(decorator.args.first()) {
                    facts.allowed_literals = Some(vec![literal]);
                }
            }
            "notEqual" => {
                if let Some(literal) = primitive_fact_literal(decorator.args.first()) {
                    facts.disallowed_literals.push(literal);
                }
            }
            "in" => {
                if let Some(Expr {
                    kind: ExprKind::ArrayLit(values),
                    ..
                }) = decorator.args.first()
                {
                    let values = values
                        .iter()
                        .filter_map(|value| primitive_fact_literal(Some(value)))
                        .collect::<Vec<_>>();
                    if !values.is_empty() {
                        facts.allowed_literals = Some(values);
                    }
                }
            }
            "notIn" => {
                if let Some(Expr {
                    kind: ExprKind::ArrayLit(values),
                    ..
                }) = decorator.args.first()
                {
                    facts.disallowed_literals.extend(
                        values
                            .iter()
                            .filter_map(|value| primitive_fact_literal(Some(value))),
                    );
                }
            }
            "min" => {
                if let Some(value) = numeric_arg_value(&decorator.args, 0) {
                    facts.numeric_min = Some(
                        facts
                            .numeric_min
                            .map_or(value, |current| current.max(value)),
                    );
                }
            }
            "max" => {
                if let Some(value) = numeric_arg_value(&decorator.args, 0) {
                    facts.numeric_max = Some(
                        facts
                            .numeric_max
                            .map_or(value, |current| current.min(value)),
                    );
                }
            }
            "range" => {
                if let Some(value) = numeric_arg_value(&decorator.args, 0) {
                    facts.numeric_min = Some(
                        facts
                            .numeric_min
                            .map_or(value, |current| current.max(value)),
                    );
                }
                if let Some(value) = numeric_arg_value(&decorator.args, 1) {
                    facts.numeric_max = Some(
                        facts
                            .numeric_max
                            .map_or(value, |current| current.min(value)),
                    );
                }
            }
            "positive" => {
                facts.numeric_min = Some(facts.numeric_min.map_or(0.0, |current| current.max(0.0)));
                facts
                    .disallowed_literals
                    .push(Expr::synthetic(ExprKind::IntLit(0)));
            }
            "negative" => {
                facts.numeric_max = Some(facts.numeric_max.map_or(0.0, |current| current.min(0.0)));
                facts
                    .disallowed_literals
                    .push(Expr::synthetic(ExprKind::IntLit(0)));
            }
            "nonNegative" => {
                facts.numeric_min = Some(facts.numeric_min.map_or(0.0, |current| current.max(0.0)));
            }
            "nonPositive" => {
                facts.numeric_max = Some(facts.numeric_max.map_or(0.0, |current| current.min(0.0)));
            }
            "minLength" | "minItems" => {
                if let Some(value) = integer_arg_value(&decorator.args, 0) {
                    facts.length_min =
                        Some(facts.length_min.map_or(value, |current| current.max(value)));
                }
            }
            "maxLength" | "maxItems" => {
                if let Some(value) = integer_arg_value(&decorator.args, 0) {
                    facts.length_max =
                        Some(facts.length_max.map_or(value, |current| current.min(value)));
                }
            }
            "length" | "lengthItems" => {
                if let Some(value) = integer_arg_value(&decorator.args, 0) {
                    facts.length_min = Some(value);
                    facts.length_max = Some(value);
                }
            }
            "notEmpty" | "notEmptyItems" => {
                facts.length_min = Some(facts.length_min.map_or(1, |current| current.max(1)));
            }
            "notNull" | "required" => facts.non_null = true,
            _ => {}
        }
    }
    facts
}

fn type_narrowed_by_validator_facts(ty: &Type, facts: &ValidatorFacts) -> Type {
    if facts.non_null {
        if let Type::Optional(inner) = transparent_type(ty) {
            return inner.as_ref().clone();
        }
    }
    ty.clone()
}

fn fact_condition_parts(
    op: &BinOp,
    left: &Expr,
    right: &Expr,
) -> Option<(String, FactKind, Expr, BinOp)> {
    if !matches!(
        op,
        BinOp::Eq | BinOp::Neq | BinOp::Gt | BinOp::Lt | BinOp::Gte | BinOp::Lte
    ) {
        return None;
    }
    if let Some((name, kind)) = fact_target(left) {
        if is_fact_literal(right) {
            return Some((name, kind, right.clone(), op.clone()));
        }
    }
    if let Some((name, kind)) = fact_target(right) {
        if is_fact_literal(left) {
            return Some((name, kind, left.clone(), reverse_comparison_op(op)?));
        }
    }
    None
}

fn fact_target(expr: &Expr) -> Option<(String, FactKind)> {
    match expr.kind() {
        ExprKind::Ident(name) => Some((name.clone(), FactKind::Value)),
        ExprKind::FieldAccess { object, field } if field == "length" => match object.as_ref() {
            Expr {
                kind: ExprKind::Ident(name),
                ..
            } => Some((name.clone(), FactKind::Length)),
            _ => None,
        },
        _ => None,
    }
}

fn is_fact_literal(expr: &Expr) -> bool {
    matches!(
        expr,
        Expr {
            kind: ExprKind::StrLit(_),
            ..
        } | Expr {
            kind: ExprKind::IntLit(_),
            ..
        } | Expr {
            kind: ExprKind::UIntLit(_),
            ..
        } | Expr {
            kind: ExprKind::FloatLit(_),
            ..
        } | Expr {
            kind: ExprKind::BoolLit(_),
            ..
        } | Expr {
            kind: ExprKind::Null,
            ..
        } | Expr {
            kind: ExprKind::Neg(_),
            ..
        }
    )
}

fn is_validator_literal(expr: &Expr) -> bool {
    match expr.kind() {
        ExprKind::IntLit(_)
        | ExprKind::UIntLit(_)
        | ExprKind::FloatLit(_)
        | ExprKind::StrLit(_)
        | ExprKind::BoolLit(_)
        | ExprKind::RegexLit { .. } => true,
        ExprKind::ArrayLit(values) => values.iter().all(is_validator_literal),
        // `-1` is a negation wrapped around a literal, and the literal check
        // reads through it. Without this arm the compiler proved the value
        // valid and still demanded a `try`/`catch` around it.
        ExprKind::Neg(inner) => is_validator_literal(inner),
        _ => false,
    }
}

fn reverse_comparison_op(op: &BinOp) -> Option<BinOp> {
    match op {
        BinOp::Eq => Some(BinOp::Eq),
        BinOp::Neq => Some(BinOp::Neq),
        BinOp::Gt => Some(BinOp::Lt),
        BinOp::Lt => Some(BinOp::Gt),
        BinOp::Gte => Some(BinOp::Lte),
        BinOp::Lte => Some(BinOp::Gte),
        _ => None,
    }
}

fn evaluate_numeric_bounds(
    op: &BinOp,
    literal: f64,
    min: Option<f64>,
    max: Option<f64>,
) -> Option<FactCondition> {
    if let (Some(min), Some(max)) = (min, max) {
        if min == max {
            return match op {
                BinOp::Eq if min == literal => Some(FactCondition::AlwaysTrue),
                BinOp::Eq => Some(FactCondition::AlwaysFalse),
                BinOp::Neq if min == literal => Some(FactCondition::AlwaysFalse),
                BinOp::Neq => Some(FactCondition::AlwaysTrue),
                _ => None,
            }
            .or_else(|| evaluate_numeric_order_bounds(op, literal, Some(min), Some(max)));
        }
    }
    evaluate_numeric_order_bounds(op, literal, min, max)
}

fn evaluate_numeric_order_bounds(
    op: &BinOp,
    literal: f64,
    min: Option<f64>,
    max: Option<f64>,
) -> Option<FactCondition> {
    match op {
        BinOp::Lt => {
            if min.is_some_and(|min| min >= literal) {
                Some(FactCondition::AlwaysFalse)
            } else if max.is_some_and(|max| max < literal) {
                Some(FactCondition::AlwaysTrue)
            } else {
                None
            }
        }
        BinOp::Lte => {
            if min.is_some_and(|min| min > literal) {
                Some(FactCondition::AlwaysFalse)
            } else if max.is_some_and(|max| max <= literal) {
                Some(FactCondition::AlwaysTrue)
            } else {
                None
            }
        }
        BinOp::Gt => {
            if max.is_some_and(|max| max <= literal) {
                Some(FactCondition::AlwaysFalse)
            } else if min.is_some_and(|min| min > literal) {
                Some(FactCondition::AlwaysTrue)
            } else {
                None
            }
        }
        BinOp::Gte => {
            if max.is_some_and(|max| max < literal) {
                Some(FactCondition::AlwaysFalse)
            } else if min.is_some_and(|min| min >= literal) {
                Some(FactCondition::AlwaysTrue)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn primitive_fact_literal(expr: Option<&Expr>) -> Option<Expr> {
    match expr?.kind() {
        ExprKind::StrLit(_)
        | ExprKind::IntLit(_)
        | ExprKind::UIntLit(_)
        | ExprKind::FloatLit(_)
        | ExprKind::BoolLit(_)
        | ExprKind::Null => Some(expr?.clone()),
        ExprKind::Neg(inner) => match inner.as_ref() {
            Expr {
                kind: ExprKind::IntLit(value),
                ..
            } => Some(Expr::synthetic(ExprKind::IntLit(-value))),
            Expr {
                kind: ExprKind::FloatLit(value),
                ..
            } => Some(Expr::synthetic(ExprKind::FloatLit(
                FloatLiteral::from_value(-value.value()),
            ))),
            _ => None,
        },
        _ => None,
    }
}

fn numeric_arg_value(args: &[Expr], index: usize) -> Option<f64> {
    numeric_literal_value(args.get(index)?)
}

fn integer_arg_value(args: &[Expr], index: usize) -> Option<i64> {
    integer_literal_value(args.get(index)?)
}

fn numeric_literal_value(expr: &Expr) -> Option<f64> {
    match expr.kind() {
        ExprKind::IntLit(value) => Some(*value as f64),
        ExprKind::UIntLit(value) => Some(*value as f64),
        ExprKind::FloatLit(value) => Some(value.value()),
        ExprKind::Neg(inner) => numeric_literal_value(inner).map(|value| -value),
        _ => None,
    }
}

fn integer_literal_value(expr: &Expr) -> Option<i64> {
    match expr.kind() {
        ExprKind::IntLit(value) => i64::try_from(*value).ok(),
        ExprKind::UIntLit(value) => i64::try_from(*value).ok(),
        ExprKind::Neg(inner) => integer_literal_value(inner).map(|value| -value),
        _ => None,
    }
}

/// The element count of an array-literal initializer, when the binding's type
/// is an array and the literal has no spread element (which would make the
/// length non-constant).
fn array_literal_len(declared_ty: &Type, value: &Expr) -> Option<usize> {
    match value.kind() {
        ExprKind::ArrayLit(items)
            if matches!(transparent_type(declared_ty), Type::Array(_))
                && !items
                    .iter()
                    .any(|item| matches!(item.kind(), ExprKind::Spread(_))) =>
        {
            Some(items.len())
        }
        _ => None,
    }
}

fn regex_match_result_len(object: &Expr, method: &str, args: &[Expr]) -> Option<usize> {
    match method {
        "match" => args.first().and_then(regex_literal_capture_len),
        "exec" => regex_literal_capture_len(object),
        _ => None,
    }
}

fn regex_literal_capture_len(expr: &Expr) -> Option<usize> {
    let Expr {
        kind: ExprKind::RegexLit { pattern, flags },
        ..
    } = expr
    else {
        return None;
    };
    let pattern = crate::validators::regex_runtime_pattern(pattern, flags).ok()?;
    regex::Regex::new(&pattern)
        .ok()
        .map(|regex| regex.captures_len())
}

/// Methods that mutate the receiver in place. Each either changes the length by
/// a known delta, preserves it, or makes it unknown (see `array_method_len_delta`).
const ARRAY_MUTATING_METHODS: &[&str] = &[
    "push",
    "pop",
    "shift",
    "unshift",
    "splice",
    "sort",
    "reverse",
    "rotate",
    "fill",
    "copyWithin",
];

/// Whether `method` mutates the array in place, so it is rejected on a
/// `readonly` array. Shared with the LSP so completion hides the same methods
/// the checker rejects.
pub fn is_array_mutating_method(method: &str) -> bool {
    ARRAY_MUTATING_METHODS.contains(&method)
}

/// Methods that return a new array of the same length as the receiver, letting a
/// known length propagate to the binding they initialize.
const LENGTH_PRESERVING_RESULT_METHODS: &[&str] =
    &["toReversed", "toSorted", "with", "map", "shuffle"];

/// How a mutating method changes the receiver's length:
/// `Some(delta)` for a known change (`push` grows by its argument count, `pop`
/// shrinks by one, `reverse`/`sort`/`fill`/`copyWithin` preserve it), or `None`
/// when the new length cannot be determined (`splice`, or a spread argument).
fn array_method_len_delta(method: &str, args: &[Expr]) -> Option<i64> {
    match method {
        "push" | "unshift" => {
            if args
                .iter()
                .any(|arg| matches!(arg.kind(), ExprKind::Spread(_)))
            {
                None
            } else {
                Some(args.len() as i64)
            }
        }
        "pop" | "shift" => Some(-1),
        "sort" | "sortBy" | "reverse" | "rotate" | "fill" | "copyWithin" => Some(0),
        _ => None,
    }
}

/// Collect the names a block mutates, reassigned, grown or shrunk via a
/// mutating method, or handed out as a mutable borrow. Used to drop the known
/// length of bindings mutated inside a loop before checking its body, which
/// keeps constant out-of-bounds detection sound across iterations.
fn walk_block_mutations(body: &[Stmt], names: &mut HashSet<String>) {
    for statement in body {
        walk_stmt_mutations(statement, names);
    }
}

fn walk_stmt_mutations(statement: &Stmt, names: &mut HashSet<String>) {
    match statement {
        // A reassignment replaces the binding, so its previous length no longer
        // holds.
        Stmt {
            kind: StmtKind::Assign { name, value, .. },
            ..
        } => {
            names.insert(name.clone());
            walk_expr_mutations(value, names);
        }
        Stmt {
            kind: StmtKind::IndexAssign { index, value, .. },
            ..
        } => {
            // `xs[i] = v` keeps the length; only its sub-expressions matter.
            walk_expr_mutations(index, names);
            walk_expr_mutations(value, names);
        }
        Stmt {
            kind: StmtKind::FieldAssign { object, value, .. },
            ..
        } => {
            // `obj.f = v` mutates a field, not a binding's length.
            walk_expr_mutations(object, names);
            walk_expr_mutations(value, names);
        }
        Stmt {
            kind: StmtKind::VarDecl { value, .. },
            ..
        } => {
            if let Some(value) = value {
                walk_expr_mutations(value, names);
            }
        }
        Stmt {
            kind: StmtKind::ArrayDestructure { value, .. },
            ..
        }
        | Stmt {
            kind: StmtKind::ObjectDestructure { value, .. },
            ..
        }
        | Stmt {
            kind: StmtKind::Return(Some(value)),
            ..
        }
        | Stmt {
            kind: StmtKind::Throw(value),
            ..
        }
        | Stmt {
            kind: StmtKind::Expr(value),
            ..
        } => walk_expr_mutations(value, names),
        Stmt {
            kind: StmtKind::While { cond, body },
            ..
        }
        | Stmt {
            kind: StmtKind::DoWhile { body, cond },
            ..
        } => {
            walk_expr_mutations(cond, names);
            walk_block_mutations(body, names);
        }
        Stmt {
            kind:
                StmtKind::For {
                    init,
                    cond,
                    update,
                    body,
                },
            ..
        } => {
            walk_stmt_mutations(init, names);
            walk_expr_mutations(cond, names);
            walk_stmt_mutations(update, names);
            walk_block_mutations(body, names);
        }
        Stmt {
            kind: StmtKind::ForOf { iterable, body, .. },
            ..
        } => {
            walk_expr_mutations(iterable, names);
            walk_block_mutations(body, names);
        }
        Stmt {
            kind: StmtKind::ForIn { object, body, .. },
            ..
        } => {
            walk_expr_mutations(object, names);
            walk_block_mutations(body, names);
        }
        Stmt {
            kind:
                StmtKind::TryCatch {
                    try_body,
                    catch_body,
                    finally_body,
                    ..
                },
            ..
        } => {
            walk_block_mutations(try_body, names);
            walk_block_mutations(catch_body, names);
            if let Some(finally_body) = finally_body {
                walk_block_mutations(finally_body, names);
            }
        }
        Stmt {
            kind:
                StmtKind::Switch {
                    expr,
                    cases,
                    default,
                    ..
                },
            ..
        } => {
            walk_expr_mutations(expr, names);
            for case in cases {
                walk_block_mutations(&case.body, names);
            }
            if let Some(default) = default {
                walk_block_mutations(default, names);
            }
        }
        Stmt {
            kind:
                StmtKind::Match {
                    expr,
                    arms,
                    default,
                },
            ..
        } => {
            walk_expr_mutations(expr, names);
            for arm in arms {
                walk_block_mutations(&arm.body, names);
            }
            if let Some(default) = default {
                walk_block_mutations(default, names);
            }
        }
        Stmt {
            kind: StmtKind::Defer { body, .. },
            ..
        } => walk_block_mutations(body, names),
        Stmt {
            kind: StmtKind::Return(None),
            ..
        }
        | Stmt {
            kind: StmtKind::Continue,
            ..
        } => {}
        Stmt {
            kind: StmtKind::Break(value),
            ..
        } => {
            if let Some(value) = value {
                walk_expr_mutations(value, names);
            }
        }
    }
}

fn walk_expr_mutations(expr: &Expr, names: &mut HashSet<String>) {
    match expr.kind() {
        ExprKind::CallValue { callee, args, .. } => {
            walk_expr_mutations(callee, names);
            for arg in args {
                walk_expr_mutations(arg, names);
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
            if ARRAY_MUTATING_METHODS.contains(&method.as_str()) {
                if let Some(name) = crate::ast::place_root_ident(object) {
                    names.insert(name.to_string());
                }
            }
            walk_expr_mutations(object, names);
            args.iter().for_each(|arg| walk_expr_mutations(arg, names));
        }
        // `&mut xs` lets a callee mutate `xs`, including changing its length.
        ExprKind::Borrow {
            mutable: true,
            name,
            ..
        } => {
            names.insert(name.clone());
        }
        ExprKind::BinOp { left, right, .. } => {
            walk_expr_mutations(left, names);
            walk_expr_mutations(right, names);
        }
        ExprKind::Pipeline { left, right } => {
            walk_expr_mutations(left, names);
            walk_expr_mutations(right, names);
        }
        ExprKind::ChainedComparison { terms, .. } => {
            terms
                .iter()
                .for_each(|term| walk_expr_mutations(term, names));
        }
        ExprKind::Not(inner)
        | ExprKind::Neg(inner)
        | ExprKind::BitNot(inner)
        | ExprKind::Unwrap(inner)
        | ExprKind::Typeof(inner)
        | ExprKind::Await(inner)
        | ExprKind::Try(inner)
        | ExprKind::Spread(inner)
        | ExprKind::ConstAssert(inner)
        | ExprKind::Comptime(inner)
        | ExprKind::PrefixIncr(inner)
        | ExprKind::PrefixDecr(inner)
        | ExprKind::PostfixIncr(inner)
        | ExprKind::PostfixDecr(inner) => walk_expr_mutations(inner, names),
        ExprKind::FieldAccess { object, .. } | ExprKind::OptionalFieldAccess { object, .. } => {
            walk_expr_mutations(object, names)
        }
        ExprKind::IndexAccess { object, index } => {
            walk_expr_mutations(object, names);
            walk_expr_mutations(index, names);
        }
        ExprKind::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            walk_expr_mutations(cond, names);
            walk_expr_mutations(then_expr, names);
            walk_expr_mutations(else_expr, names);
        }
        ExprKind::TypeAssert { value, .. } => walk_expr_mutations(value, names),
        ExprKind::Is { expr, .. } => walk_expr_mutations(expr, names),
        ExprKind::ArrayLit(values) => values
            .iter()
            .for_each(|value| walk_expr_mutations(value, names)),
        ExprKind::ArrayRepeat { value, count } => {
            walk_expr_mutations(value, names);
            walk_expr_mutations(count, names);
        }
        ExprKind::ObjectLit(fields) => fields
            .iter()
            .for_each(|(_, value)| walk_expr_mutations(value, names)),
        ExprKind::ObjectUpdate { base, fields } => {
            walk_expr_mutations(base, names);
            fields
                .iter()
                .for_each(|(_, value)| walk_expr_mutations(value, names));
        }
        ExprKind::FnCall { args, .. } => {
            args.iter().for_each(|arg| walk_expr_mutations(arg, names))
        }
        ExprKind::NewSet { initial, .. } | ExprKind::NewMap { initial, .. } => {
            if let Some(initial) = initial {
                walk_expr_mutations(initial, names);
            }
        }
        ExprKind::ArrowFn { body, .. } => walk_block_mutations(body, names),
        ExprKind::If {
            cond,
            then_block,
            else_block,
        } => {
            walk_expr_mutations(cond, names);
            walk_block_mutations(then_block, names);
            if let Some(else_block) = else_block {
                walk_block_mutations(else_block, names);
            }
        }
        ExprKind::Loop { body } => walk_block_mutations(body, names),
        ExprKind::In { key, object } => {
            walk_expr_mutations(key, names);
            walk_expr_mutations(object, names);
        }
        ExprKind::Range { start, end, .. } => {
            walk_expr_mutations(start, names);
            walk_expr_mutations(end, names);
        }
        ExprKind::TemplateLit(parts) => {
            for part in parts {
                if let TemplatePart::Expr(expr, _) = part {
                    walk_expr_mutations(expr, names);
                }
            }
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
        | ExprKind::Topic
        | ExprKind::Ident(_)
        | ExprKind::Borrow { .. } => {}
    }
}

fn expression_subject_name(context: &str) -> Option<&str> {
    context.split_whitespace().last()
}

fn optional_value_type(value: ValueType, optional: bool) -> ValueType {
    if !optional {
        return value;
    }
    match value {
        ValueType::Known(Type::Optional(inner)) => ValueType::Known(Type::Optional(inner)),
        ValueType::Known(ty) => ValueType::Known(Type::Optional(Box::new(ty))),
        other => other,
    }
}

fn is_same_value_type(a: &ValueType, b: &ValueType) -> bool {
    match (a, b) {
        (ValueType::Error, _) | (_, ValueType::Error) => true,
        (ValueType::Unknown, _) | (_, ValueType::Unknown) => true,
        _ => a.display() == b.display(),
    }
}

fn tuple_index_type(elements: &[Type], index_expr: &Expr, checker: &mut TypeChecker) -> ValueType {
    let Expr {
        kind: ExprKind::IntLit(index),
        ..
    } = index_expr
    else {
        checker.error(
            "E2493",
            "tuple index must be an integer literal".to_string(),
            expression_subject(index_expr),
        );
        return ValueType::Error;
    };
    if *index < 0 {
        checker.error(
            "E2493",
            format!("tuple index `{index}` is out of bounds"),
            expression_subject(index_expr),
        );
        return ValueType::Error;
    }
    elements
        .get(*index as usize)
        .cloned()
        .map(ValueType::Known)
        .unwrap_or_else(|| {
            checker.error(
                "E2493",
                format!(
                    "tuple type of length {} has no element at index {index}",
                    elements.len()
                ),
                expression_subject(index_expr),
            );
            ValueType::Error
        })
}

fn null_narrowing(condition: &Expr) -> Option<(String, bool)> {
    if let Some(path) = expression_path(condition) {
        return Some((path, true));
    }
    let Expr {
        kind: ExprKind::BinOp {
            op, left, right, ..
        },
        ..
    } = condition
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
                kind: ExprKind::Null,
                ..
            },
        )
        | (
            Expr {
                kind: ExprKind::Null,
                ..
            },
            Expr {
                kind: ExprKind::Ident(name),
                ..
            },
        ) => name.clone(),
        _ => return None,
    };
    match op {
        BinOp::Neq => Some((name, true)),
        BinOp::Eq => Some((name, false)),
        _ => None,
    }
}

fn result_narrowing(condition: &Expr) -> Option<ResultNarrowing> {
    match condition.kind() {
        ExprKind::Ident(name) => Some(ResultNarrowing {
            name: name.clone(),
            success_in_then: true,
        }),
        ExprKind::Not(inner) => match inner.kind() {
            ExprKind::Ident(name) => Some(ResultNarrowing {
                name: name.clone(),
                success_in_then: false,
            }),
            _ => None,
        },
        _ => None,
    }
}

/// Detects `typeof x === "typename"` / `typeof x !== "typename"` patterns
/// and returns `(variable_name, type_name, narrow_to_type_when_true)`.
fn typeof_narrowing(condition: &Expr) -> Option<(String, String, bool)> {
    let Expr {
        kind: ExprKind::BinOp {
            op, left, right, ..
        },
        ..
    } = condition
    else {
        return None;
    };
    // typeof expr === "string"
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
        ) => (inner, name),
        (
            Expr {
                kind: ExprKind::StrLit(name),
                ..
            },
            Expr {
                kind: ExprKind::Typeof(inner),
                ..
            },
        ) => (inner, name),
        _ => return None,
    };
    let var_name = match typeof_expr.as_ref().kind() {
        ExprKind::Ident(name) => name.clone(),
        _ => return None,
    };
    match op {
        BinOp::Eq => Some((var_name, type_name.clone(), true)),
        BinOp::Neq => Some((var_name, type_name.clone(), false)),
        _ => None,
    }
}

/// Detects `x is Type` / `x not is Type` (via `Not(Is { .. })`) in a condition.
/// Returns `(variable_name, target_type, narrow_in_then_branch)`.
fn is_narrowing(condition: &Expr) -> Option<(String, Type, bool)> {
    match condition.kind() {
        ExprKind::Is { expr, ty } => {
            let var_name = match expr.kind() {
                ExprKind::Ident(name) => name.clone(),
                _ => return None,
            };
            Some((var_name, ty.clone(), true))
        }
        ExprKind::Not(inner) => {
            if let ExprKind::Is { expr, ty } = inner.kind() {
                let var_name = match expr.kind() {
                    ExprKind::Ident(name) => name.clone(),
                    _ => return None,
                };
                Some((var_name, ty.clone(), false))
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Narrows a type based on an `is` check. In the then-branch, the type is
/// narrowed to the intersection; in the else-branch, the type is narrowed to
/// the subtraction.
fn narrowed_is_type(current: &Type, target: &Type, in_then_branch: bool) -> Option<Type> {
    match current {
        Type::Union(variants) => {
            if in_then_branch {
                let narrowed = variants
                    .iter()
                    .filter(|v| types_intersect(v, target))
                    .cloned()
                    .collect::<Vec<_>>();
                type_from_narrowed_variants(narrowed)
            } else {
                let narrowed = variants
                    .iter()
                    .filter(|v| !types_intersect(v, target))
                    .cloned()
                    .collect::<Vec<_>>();
                type_from_narrowed_variants(narrowed)
            }
        }
        ty if in_then_branch && types_intersect(ty, target) => Some(ty.clone()),
        ty if !in_then_branch && !types_intersect(ty, target) => Some(ty.clone()),
        _ => None,
    }
}

/// Whether two types could possibly overlap at runtime.
fn types_intersect(a: &Type, b: &Type) -> bool {
    match (transparent_type(a), transparent_type(b)) {
        (Type::Union(variants), _) => variants.iter().any(|v| types_intersect(v, b)),
        (_, Type::Union(variants)) => variants.iter().any(|v| types_intersect(a, v)),
        (Type::Never, _) | (_, Type::Never) => false,
        (Type::Unknown, _) | (_, Type::Unknown) => true,
        (Type::Object(_), Type::Object(_)) => true,
        (Type::Array(_), Type::Array(_)) => true,
        (Type::Map(_, _), Type::Map(_, _)) => true,
        (Type::Set(_), Type::Set(_)) => true,
        (Type::Result { .. }, Type::Result { .. }) => true,
        (Type::Named(a_name), Type::Named(b_name)) => a_name == b_name,
        _ => {
            std::mem::discriminant(transparent_type(a))
                == std::mem::discriminant(transparent_type(b))
        }
    }
}

fn discriminant_narrowing(condition: &Expr) -> Option<DiscriminantNarrowing> {
    let Expr {
        kind: ExprKind::BinOp {
            op, left, right, ..
        },
        ..
    } = condition
    else {
        return None;
    };
    let (object, field, literal) = match (left.as_ref(), right.as_ref()) {
        (
            Expr {
                kind: ExprKind::FieldAccess { object, field },
                ..
            },
            literal,
        ) if is_narrowing_literal(literal) => (object, field, literal),
        (
            literal,
            Expr {
                kind: ExprKind::FieldAccess { object, field },
                ..
            },
        ) if is_narrowing_literal(literal) => (object, field, literal),
        _ => return None,
    };
    let name = match object.as_ref().kind() {
        ExprKind::Ident(name) => name.clone(),
        _ => return None,
    };
    match op {
        BinOp::Eq => Some(DiscriminantNarrowing {
            name,
            field: field.clone(),
            literal: literal.clone(),
            matches_in_then: true,
        }),
        BinOp::Neq => Some(DiscriminantNarrowing {
            name,
            field: field.clone(),
            literal: literal.clone(),
            matches_in_then: false,
        }),
        _ => None,
    }
}

fn is_narrowing_literal(expr: &Expr) -> bool {
    matches!(
        expr,
        Expr {
            kind: ExprKind::StrLit(_),
            ..
        } | Expr {
            kind: ExprKind::IntLit(_),
            ..
        } | Expr {
            kind: ExprKind::FloatLit(_),
            ..
        } | Expr {
            kind: ExprKind::BoolLit(_),
            ..
        } | Expr {
            kind: ExprKind::Null,
            ..
        } | Expr {
            kind: ExprKind::None,
            ..
        }
    )
}

fn narrowed_typeof_type(current: &Type, type_name: &str, type_in_branch: bool) -> Option<Type> {
    match transparent_type(current) {
        Type::Union(variants) => {
            let narrowed = variants
                .iter()
                .filter(|variant| type_matches_typeof_name(variant, type_name) == type_in_branch)
                .cloned()
                .collect::<Vec<_>>();
            type_from_narrowed_variants(narrowed)
        }
        // Nothing is known about an `unknown` value beyond what the check
        // proves. A scalar category names its one type; a composite category
        // (`"object"`, `"function"`) or the branch where the check failed
        // leaves the value `unknown`, since excluding a category from an
        // unknown set produces no representable type.
        Type::Unknown if type_in_branch => crate::typeof_category::typeof_category_type(type_name),
        Type::Unknown => None,
        ty if type_in_branch && type_matches_typeof_name(ty, type_name) => Some(ty.clone()),
        _ => None,
    }
}

fn variant_discriminant_matches(variant: &Type, field: &str, literal: &Expr) -> bool {
    let Type::Object(fields) = transparent_type(variant) else {
        return false;
    };
    let Some(field_ty) = fields
        .iter()
        .find(|candidate| candidate.name == field)
        .map(field_value_type)
    else {
        return false;
    };
    matches!(transparent_type(&field_ty), Type::Lit(expected) if literal_expr_matches(expected, literal))
}

fn match_pattern_variant_indices(pattern: &MatchPattern, variants: &[Type]) -> Vec<usize> {
    match pattern {
        MatchPattern::Wildcard | MatchPattern::Binding(_) => (0..variants.len()).collect(),
        MatchPattern::ResultVariant { success, .. } => vec![usize::from(!success)],
        MatchPattern::Lit(literal) => variants
            .iter()
            .enumerate()
            .filter_map(|(index, variant)| match_variant_literal(variant, literal).then_some(index))
            .collect(),
        MatchPattern::Object(fields) => variants
            .iter()
            .enumerate()
            .filter_map(|(index, variant)| {
                match_variant_object_fields(variant, fields).then_some(index)
            })
            .collect(),
        MatchPattern::Or(patterns) => {
            let mut indices = Vec::new();
            for pattern in patterns {
                for index in match_pattern_variant_indices(pattern, variants) {
                    if !indices.contains(&index) {
                        indices.push(index);
                    }
                }
            }
            indices
        }
        MatchPattern::Array { .. } | MatchPattern::Tuple(_) | MatchPattern::Range { .. } => {
            Vec::new()
        }
        MatchPattern::EnumVariant {
            enum_name, variant, ..
        } => {
            // For algebraic enums, variants are Type::Named("EnumName.VariantName").
            let full_name = format!("{}.{}", enum_name, variant);
            variants
                .iter()
                .enumerate()
                .filter_map(|(index, v)| {
                    if matches!(v, Type::Named(name) if name == &full_name) {
                        Some(index)
                    } else {
                        None
                    }
                })
                .collect()
        }
    }
}

/// Placeholder binding names for an enum payload of `count` fields, used by
/// the `help:` of the arity diagnostics: `a`, `a, b`, `a, b, c`, and so on.
fn enum_payload_binding_list(count: usize) -> String {
    (0..count)
        .map(|index| {
            let letter = char::from(b'a' + (index % 26) as u8);
            let round = index / 26;
            if round == 0 {
                letter.to_string()
            } else {
                format!("{letter}{round}")
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn match_variant_literal(variant: &Type, literal: &Expr) -> bool {
    match transparent_type(variant) {
        Type::Lit(expected) => literal_expr_matches(expected, literal),
        Type::Str => matches!(literal.kind(), ExprKind::StrLit(_)),
        Type::Regex => matches!(literal.kind(), ExprKind::RegexLit { .. }),
        Type::Bool => matches!(literal.kind(), ExprKind::BoolLit(_)),
        Type::I8
        | Type::I16
        | Type::I32
        | Type::I64
        | Type::I128
        | Type::Isize
        | Type::U8
        | Type::U16
        | Type::U32
        | Type::U64 => {
            matches!(literal.kind(), ExprKind::IntLit(_))
        }
        Type::U128 | Type::Usize => {
            matches!(literal.kind(), ExprKind::IntLit(_) | ExprKind::UIntLit(_))
        }
        Type::F32 | Type::F64 | Type::F128 => matches!(literal.kind(), ExprKind::FloatLit(_)),
        Type::Never => matches!(literal.kind(), ExprKind::Null | ExprKind::None),
        Type::Optional(_) => matches!(literal.kind(), ExprKind::Null | ExprKind::None),
        _ => false,
    }
}

fn match_variant_object_fields(
    variant: &Type,
    pattern_fields: &[crate::ast::ObjectMatchField],
) -> bool {
    let Type::Object(fields) = transparent_type(variant) else {
        return false;
    };
    pattern_fields.iter().all(|pattern_field| {
        let Some(field) = fields
            .iter()
            .find(|candidate| candidate.name == pattern_field.key)
        else {
            return false;
        };
        pattern_field.literal.as_ref().is_none_or(|literal| {
            matches!(transparent_type(&field_value_type(field)), Type::Lit(expected) if literal_expr_matches(expected, literal))
        })
    })
}

fn match_pattern_subject(pattern: &MatchPattern) -> Option<String> {
    match pattern {
        MatchPattern::Binding(name) => Some(name.clone()),
        MatchPattern::ResultVariant { success, binding } => binding
            .clone()
            .or_else(|| Some(if *success { "Ok" } else { "Err" }.to_string())),
        MatchPattern::Object(fields) => fields
            .iter()
            .find_map(|field| field.binding.clone().or_else(|| Some(field.key.clone()))),
        MatchPattern::Lit(Expr {
            kind: ExprKind::StrLit(value),
            ..
        }) => Some(value.clone()),
        MatchPattern::Lit(Expr {
            kind: ExprKind::IntLit(value),
            ..
        }) => Some(value.to_string()),
        MatchPattern::Lit(Expr {
            kind: ExprKind::UIntLit(value),
            ..
        }) => Some(value.to_string()),
        MatchPattern::Lit(Expr {
            kind: ExprKind::FloatLit(value),
            ..
        }) => Some(value.text().to_string()),
        MatchPattern::Lit(Expr {
            kind: ExprKind::BoolLit(value),
            ..
        }) => Some(value.to_string()),
        MatchPattern::Lit(Expr {
            kind: ExprKind::Null,
            ..
        }) => Some("null".to_string()),
        MatchPattern::Lit(Expr {
            kind: ExprKind::None,
            ..
        }) => Some("None".to_string()),
        MatchPattern::Wildcard => Some("_".to_string()),
        MatchPattern::Array { .. } | MatchPattern::Or(_) | MatchPattern::Tuple(_) => None,
        MatchPattern::EnumVariant { variant, .. } => Some(variant.clone()),
        MatchPattern::Lit(_) => None,
        MatchPattern::Range {
            start,
            end,
            inclusive,
        } => {
            let start = start
                .as_ref()
                .map(crate::ast::expr_display)
                .unwrap_or_default();
            let op = if *inclusive { "..=" } else { ".." };
            let end = end
                .as_ref()
                .map(crate::ast::expr_display)
                .unwrap_or_default();
            Some(format!("{start}{op}{end}"))
        }
    }
}

fn type_from_narrowed_variants(variants: Vec<Type>) -> Option<Type> {
    match variants.len() {
        0 => Some(Type::Never),
        1 => variants.into_iter().next(),
        _ => Some(Type::Union(variants)),
    }
}

/// Whether a value of `ty` answers `typeof` with `type_name`.
///
/// The answer comes from [`crate::typeof_name`], which code generation also
/// uses to produce the string. Two tables for one question is what let
/// `decimal` be narrowable by the checker and unproducible by the runtime.
fn type_matches_typeof_name(ty: &Type, type_name: &str) -> bool {
    crate::typeof_name::matches_typeof_name(transparent_type(ty), type_name)
}

fn block_always_returns(body: &[Stmt], exhaustive: &HashSet<Span>) -> bool {
    body.last()
        .is_some_and(|statement| stmt_always_returns(statement, exhaustive))
}

fn stmt_always_returns(statement: &Stmt, exhaustive: &HashSet<Span>) -> bool {
    match statement.kind() {
        StmtKind::Return(_) | StmtKind::Throw(_) => true,
        // `process.exit(code)` ends the process, so nothing after it runs and
        // the path it is on owes no return value. Without this, the natural way
        // to handle a fatal startup error ("report it and exit") was rejected
        // by E0310 in any function with a return type.
        StmtKind::Expr(Expr {
            kind: ExprKind::MethodCall { object, method, .. },
            ..
        }) => {
            method == "exit" && matches!(object.kind(), ExprKind::Ident(name) if name == "process")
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
            block_always_returns(then_block, exhaustive)
                && block_always_returns(else_block, exhaustive)
        }
        // A `while (true)` with no `break` targeting it never falls through: it
        // loops forever or diverges via an inner `return`/`throw`, so it
        // satisfies any return type (including `never`).
        StmtKind::While { cond, body } => {
            matches!(cond.kind(), ExprKind::BoolLit(true)) && !block_has_loop_break(body)
        }
        // `loop` is the same divergence written without the condition, and has
        // to be read the same way here. Missing this arm made `loop { return
        // x; }` fail E0310 while the `while (true)` spelling of the very same
        // function compiled, a difference the language does not otherwise
        // admit, since `loop` is specified as equivalent to `while (true)`.
        StmtKind::Expr(Expr {
            kind: ExprKind::Loop { body },
            ..
        }) => !block_has_loop_break(body),
        // Catching an error and returning a fallback is the idiom this language
        // asks for (a decorated call has to be handled) so a `try` whose body
        // and handler both return does return on every path. A `finally` that
        // returns settles it on its own, because it runs whichever way the
        // `try` went.
        StmtKind::TryCatch {
            try_body,
            catch_body,
            finally_body,
            ..
        } => {
            finally_body
                .as_deref()
                .is_some_and(|body| block_always_returns(body, exhaustive))
                || (block_always_returns(try_body, exhaustive)
                    && block_always_returns(catch_body, exhaustive))
        }
        // A `switch`/`match` falls through when a value matches no arm, so it
        // only returns on every path if it has a default arm and every arm,
        // default included, returns.
        StmtKind::Switch { cases, default, .. } => {
            default
                .as_deref()
                .is_some_and(|body| block_always_returns(body, exhaustive))
                && cases
                    .iter()
                    .all(|case| block_always_returns(&case.body, exhaustive))
        }
        StmtKind::Match { arms, default, .. } => {
            // The catch-all may be a `default` clause, a `_` arm, or an
            // unguarded binding arm, all three take whatever the others left.
            // A guard makes an arm refutable, so it catches nothing on its own.
            let catches_everything = default.is_some()
                || arms.iter().any(|arm| {
                    arm.guard.is_none()
                        && matches!(
                            arm.pattern,
                            MatchPattern::Wildcard | MatchPattern::Binding(_)
                        )
                });
            // Or the arms already cover every variant the subject's type has,
            // which the type checker worked out and recorded, a `match` over a
            // closed enum with all variants listed may be total.
            (catches_everything || exhaustive.contains(&statement.span))
                && default
                    .as_deref()
                    .is_none_or(|body| block_always_returns(body, exhaustive))
                && arms
                    .iter()
                    .all(|arm| block_always_returns(&arm.body, exhaustive))
        }
        _ => false,
    }
}

/// Whether a statement block contains a `break` that would exit the enclosing
/// loop, one not nested inside another loop or a `switch`/`match`, which would
/// capture the `break` themselves.
fn block_has_loop_break(body: &[Stmt]) -> bool {
    body.iter().any(stmt_has_loop_break)
}

fn stmt_has_loop_break(statement: &Stmt) -> bool {
    match statement.kind() {
        StmtKind::Break(_) => true,
        StmtKind::Expr(Expr {
            kind:
                ExprKind::If {
                    then_block,
                    else_block,
                    ..
                },
            ..
        }) => {
            block_has_loop_break(then_block)
                || else_block
                    .as_ref()
                    .is_some_and(|block| block_has_loop_break(block))
        }
        StmtKind::TryCatch {
            try_body,
            catch_body,
            finally_body,
            ..
        } => {
            block_has_loop_break(try_body)
                || block_has_loop_break(catch_body)
                || finally_body
                    .as_ref()
                    .is_some_and(|block| block_has_loop_break(block))
        }
        // Nested loops and `switch`/`match` capture their own `break`.
        _ => false,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/type_checker.rs"]
mod tests;
