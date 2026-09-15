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

mod count;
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
    /// correction the generic per-code help cannot express — the name of the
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
    /// a copy is discarded — which is what the check below reports.
    confined_closures: crate::escape_analysis::ConfinedClosures,
    /// The item currently being visited by one of the declaration passes, which
    /// run before any statement is checked. It is the base anchor for a diagnostic
    /// raised there — a duplicate interface, for one — where the span stack below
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
    /// it must not be reported — an editor would flag valid code.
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
    type_aliases: HashMap<String, Type>,
    /// Generic type definitions (interfaces/aliases), for resolving generic
    /// applications and `keyof` in type positions.
    generic_defs: crate::type_resolve::GenericDefs,
    /// Active generic type-parameter constraints (`<T extends Named>`), keyed by
    /// parameter name, innermost scope last. Lets member access on a value typed
    /// as `T` resolve against the constraint's shape inside a generic body.
    type_param_constraints: Vec<HashMap<String, Type>>,
    /// Every generic type-parameter name in scope, innermost last — including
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
    /// `JoinHandle<T>` carries no ownership-move tracking of its own — unlike
    /// every other non-`Copy` value, which `borrow_checker.rs` tracks — since
    /// that pass never learns `spawn`'s real return type (see the comment on
    /// its `.join()` handling in `check_method_call`, `ExprKind::MethodCall`),
    /// so this check lives here instead, where `spawn(...)`'s type is
    /// already fully resolved. A name reused here after being marked is
    /// `E3033`: codegen forwards `.join()`'s
    /// single `*mut TyrusPromise` reference rather than retaining a second
    /// one, so a second `.join()`/an `.abort()` afterward is a real
    /// use-after-free, not just a style issue.
    /// The value is the span of the call that consumed the name. An expression
    /// can be checked more than once — an `await` nested inside another
    /// expression is visited both while its enclosing expression is inferred
    /// and while it is checked — so recording *where* a handle was consumed is
    /// what separates the same call seen twice from two different calls.
    joined_handle_names: Vec<HashMap<String, Span>>,
    /// Names of `Promise<T>` bindings already consumed by an `await`, one map
    /// per scope, with the span of the `await` that consumed each.
    ///
    /// A `Promise<T>` is consumed exactly once, the same way a `JoinHandle<T>`
    /// is: `await` takes the runtime's single reference and releases it, so a
    /// second `await` on the same binding is a use-after-free rather than a
    /// second read of a settled value. Without this it compiled and died on
    /// SIGSEGV. The span serves the same purpose it does for handles — see
    /// `is_join_handle_consumed`.
    awaited_promise_names: Vec<HashMap<String, Span>>,
    /// Names of `MutexGuard<T>`-typed locals currently in scope, one set per
    /// nested scope — populated on `VarDecl` and consulted at every `await`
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
        // `void`, same as any other function without an annotation — but that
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
        self.analyze_program_with_imports(
            program,
            ImportedProgramSymbols {
                types: &types,
                interfaces: &interfaces,
                behaviors: &behaviors,
                type_aliases: &type_aliases,
                enums: &enums,
                throws: &throws,
            },
        )
        .diagnostics
    }

    pub fn check_program_with_imports(
        self,
        program: &Program,
        import_types: &HashMap<String, Type>,
    ) -> Vec<CheckDiagnostic> {
        let interfaces = HashMap::new();
        let behaviors = HashMap::new();
        let type_aliases = HashMap::new();
        let enums = HashMap::new();
        let throws = HashMap::new();
        self.analyze_program_with_imports(
            program,
            ImportedProgramSymbols {
                types: import_types,
                interfaces: &interfaces,
                behaviors: &behaviors,
                type_aliases: &type_aliases,
                enums: &enums,
                throws: &throws,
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

    fn validate_native_promise_name_conflicts(&mut self, program: &Program) {
        for import in &program.imports {
            for specifier in &import.specifiers {
                if specifier.local == "Promise" {
                    self.error_on_declaration(
                        "E3049",
                        "`Promise<T>` is a native async result type and cannot be imported or aliased by user code".to_string(),
                        Some("Promise"),
                    );
                }
                // `JoinHandle`, `Sender` and `Receiver` are exported by
                // `tyrus:task`, and an annotation that names one needs that
                // import. What stays refused is importing the name from any
                // other module, or aliasing another export to it: the name
                // always means the native handle.
                let from_task =
                    |name: &str| import.source == "tyrus:task" && specifier.imported == name;
                if specifier.local == "JoinHandle" && !from_task("JoinHandle") {
                    self.error_on_declaration(
                        "E3042",
                        "`JoinHandle<T>` is a native task handle type returned by `spawn`; import it only from `tyrus:task` and without an alias".to_string(),
                        Some("JoinHandle"),
                    );
                }
                if matches!(specifier.local.as_str(), "Sender" | "Receiver")
                    && !from_task(&specifier.local)
                {
                    self.error_on_declaration(
                        "E3040",
                        format!(
                            "`{0}<T>` is a native channel endpoint type returned by `channel`; import it only from `tyrus:task` and without an alias",
                            specifier.local
                        ),
                        Some(&specifier.local),
                    );
                }
                // `Promise` is the one ambient type here that is never
                // imported by name. `Mutex` names its own constructor call
                // (`Mutex<T>(value)`), so the legitimate
                // `import { Mutex } from "tyrus:task";` must remain valid.
                // Only block importing (or aliasing another export as) the
                // name `Mutex` from anywhere else.
                if specifier.local == "Mutex"
                    && !(import.source == "tyrus:task" && specifier.imported == "Mutex")
                {
                    self.error_on_declaration(
                        "E3044",
                        "`Mutex<T>` is a native mutual-exclusion type and cannot be imported or aliased by user code".to_string(),
                        Some("Mutex"),
                    );
                }
                if specifier.local == "MutexGuard" {
                    self.error_on_declaration(
                        "E3044",
                        "`MutexGuard<T>` is a native lock guard type returned by `Mutex<T>.lock()`/`.tryLock()` and cannot be imported or aliased by user code".to_string(),
                        Some("MutexGuard"),
                    );
                }
                // `RwLock` mirrors `Mutex`'s own exemption above: it is also
                // both an ambient type name and its own importable
                // constructor function.
                if specifier.local == "RwLock"
                    && !(import.source == "tyrus:task" && specifier.imported == "RwLock")
                {
                    self.error_on_declaration(
                        "E3046",
                        "`RwLock<T>` is a native reader-writer lock type and cannot be imported or aliased by user code".to_string(),
                        Some("RwLock"),
                    );
                }
                if matches!(specifier.local.as_str(), "RwReadGuard" | "RwWriteGuard") {
                    self.error_on_declaration(
                        "E3046",
                        format!(
                            "`{}<T>` is a native lock guard type returned by `RwLock<T>.read()`/`.write()`/`.tryRead()`/`.tryWrite()` and cannot be imported or aliased by user code",
                            specifier.local
                        ),
                        Some(&specifier.local),
                    );
                }
                // `Semaphore` mirrors `Mutex`/`RwLock`'s own exemption:
                // both an ambient type name and its own importable
                // constructor function.
                if specifier.local == "Semaphore"
                    && !(import.source == "tyrus:task" && specifier.imported == "Semaphore")
                {
                    self.error_on_declaration(
                        "E3047",
                        "`Semaphore` is a native concurrency limiter type and cannot be imported or aliased by user code".to_string(),
                        Some("Semaphore"),
                    );
                }
                if specifier.local == "SemaphorePermit" {
                    self.error_on_declaration(
                        "E3047",
                        "`SemaphorePermit` is a native permit type returned by `Semaphore.acquire()`/`.tryAcquire()` and cannot be imported or aliased by user code".to_string(),
                        Some("SemaphorePermit"),
                    );
                }
                if matches!(specifier.local.as_str(), "Error" | "AggregateError") {
                    self.error_on_declaration(
                        "E3009",
                        format!(
                            "`{}` is a native asynchronous error type and cannot be imported or aliased by user code",
                            specifier.local
                        ),
                        Some(&specifier.local),
                    );
                }
            }
        }
        for item in &program.items {
            self.item_span = Some(item.span());
            let name = match item {
                Item::InterfaceDecl { name, .. }
                | Item::TypeAlias { name, .. }
                | Item::EnumDecl { name, .. }
                | Item::FnDecl { name, .. } => Some(name),
                Item::Stmt(Stmt {
                    kind: StmtKind::VarDecl { name, .. },
                    ..
                }) => Some(name),
                _ => None,
            };
            if name.is_some_and(|name| name == "Promise") {
                self.error_on_declaration(
                    "E3049",
                    "`Promise<T>` is a native async result type and cannot be redeclared by user code".to_string(),
                    Some("Promise"),
                );
            }
            if name.is_some_and(|name| name == "JoinHandle") {
                self.error_on_declaration(
                    "E3042",
                    "`JoinHandle<T>` is a native task handle type returned by `spawn` and cannot be redeclared by user code".to_string(),
                    Some("JoinHandle"),
                );
            }
            if let Some(name @ ("Sender" | "Receiver")) = name.map(String::as_str) {
                self.error_on_declaration(
                    "E3040",
                    format!(
                        "`{name}<T>` is a native channel endpoint type returned by `channel` and cannot be redeclared by user code"
                    ),
                    Some(name),
                );
            }
            if name.is_some_and(|name| name == "Mutex") {
                self.error_on_declaration(
                    "E3044",
                    "`Mutex<T>` is a native mutual-exclusion type and cannot be redeclared by user code".to_string(),
                    Some("Mutex"),
                );
            }
            if name.is_some_and(|name| name == "MutexGuard") {
                self.error_on_declaration(
                    "E3044",
                    "`MutexGuard<T>` is a native lock guard type returned by `Mutex<T>.lock()`/`.tryLock()` and cannot be redeclared by user code".to_string(),
                    Some("MutexGuard"),
                );
            }
            if name.is_some_and(|name| name == "RwLock") {
                self.error_on_declaration(
                    "E3046",
                    "`RwLock<T>` is a native reader-writer lock type and cannot be redeclared by user code".to_string(),
                    Some("RwLock"),
                );
            }
            if let Some(name @ ("RwReadGuard" | "RwWriteGuard")) = name.map(String::as_str) {
                self.error_on_declaration(
                    "E3046",
                    format!(
                        "`{name}<T>` is a native lock guard type returned by `RwLock<T>.read()`/`.write()`/`.tryRead()`/`.tryWrite()` and cannot be redeclared by user code"
                    ),
                    Some(name),
                );
            }
            if name.is_some_and(|name| name == "Semaphore") {
                self.error_on_declaration(
                    "E3047",
                    "`Semaphore` is a native concurrency limiter type and cannot be redeclared by user code".to_string(),
                    Some("Semaphore"),
                );
            }
            if name.is_some_and(|name| name == "SemaphorePermit") {
                self.error_on_declaration(
                    "E3047",
                    "`SemaphorePermit` is a native permit type returned by `Semaphore.acquire()`/`.tryAcquire()` and cannot be redeclared by user code".to_string(),
                    Some("SemaphorePermit"),
                );
            }
            if let Some(name @ ("Error" | "AggregateError")) = name.map(String::as_str) {
                self.error_on_declaration(
                    "E3009",
                    format!(
                        "`{name}` is a native asynchronous error type and cannot be redeclared by user code"
                    ),
                    Some(name),
                );
            }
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
                kind: StmtKind::VarDecl {
                    name, ty, value, ..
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

    /// A bare literal type (`"active"`, `42`, `true`) as a standalone annotation
    /// on a binding or parameter pins the value to a single constant, which the
    /// value already is, so it is rejected. Literal types stay valid inside a
    /// union (`"a" | "b"`) and object fields (tagged unions), which are not bare.
    fn reject_bare_literal_annotation(&mut self, ty: &Type, subject: Option<&str>) {
        let resolved = match ty {
            Type::Named(name) => self
                .type_aliases
                .get(name)
                .cloned()
                .unwrap_or_else(|| ty.clone()),
            _ => ty.clone(),
        };
        if let Type::Lit(expr) = &resolved {
            let display = crate::ast::lit_display(expr);
            self.error_on_declaration(
                "E0316",
                format!(
                    "a bare literal type `{display}` cannot be used as an annotation; use its primitive type (`string`, `i32`, `boolean`, …) or a union like `\"a\" | \"b\"`"
                ),
                subject,
            );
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

    fn check_async_codegen_boundaries(&mut self, params: &[Param], ret_type: &Type, body: &[Stmt]) {
        if let Some(payload) = promise_payload(ret_type) {
            let payload = self.resolve_type_annotation(payload);
            if !self.async_codegen_payload_supported(&payload) {
                self.error(
                    "E3007",
                    format!(
                        "async return payload `{payload}` does not have ownership-safe cleanup yet"
                    ),
                    Some(&payload.to_string()),
                );
            }
        }
        for param in params {
            let name = param
                .pattern
                .binding_names()
                .first()
                .copied()
                .unwrap_or("parameter");
            let ty = self.resolve_type_annotation(&param.ty);
            let supported_form = match &param.pattern {
                ParamPattern::Name(_) if param.rest => {
                    matches!(&ty, Type::Array(element) if element.is_copy() || self.async_owned_value_supported(element))
                }
                ParamPattern::Name(_) => {
                    !param.optional
                        || param.default_value.is_some()
                        || ty.is_copy()
                        || async_http_reply_handle(&ty)
                        || self.async_owned_value_supported(&ty)
                }
                ParamPattern::Array(_) => {
                    matches!(&ty, Type::Array(element) if element.is_copy() || self.async_owned_value_supported(element))
                }
                ParamPattern::Object(_) => self.async_frame_object(&ty),
            };
            if !supported_form {
                self.error_at_with_subject(
                    "E3086",
                    format!(
                        "async parameter `{name}` requires owned argument-frame lowering that is not implemented yet"
                    ),
                    param.span,
                    name.to_string(),
                );
            } else if !ty.is_copy()
                && !async_promise_handle(&ty)
                && !async_http_reply_handle(&ty)
                && !self.async_owned_value_supported(&ty)
            {
                self.error_at_with_subject(
                    "E3087",
                    format!(
                        "async parameter `{name}` of type `{ty}` does not have ownership-safe frame cleanup yet"
                    ),
                    param.span,
                    name.to_string(),
                );
            }
        }
        for statement in body {
            if async_statement_await_is_lowerable(statement) {
                continue;
            }
            if self.async_for_of_await_is_lowerable(statement) {
                continue;
            }
            if self.async_nested_copy_await_is_lowerable(statement) {
                continue;
            }
            if self.async_loop_condition_await_is_lowerable(statement) {
                continue;
            }
            // A loop condition guarded by a short-circuiting operand gets its own
            // diagnostic: the guard decides whether the suspension happens at all,
            // so the fix is to move the suspension into the body, never to reorder
            // the operands — that would await even when the guard is false.
            if let Some(span) = async_loop_guard_before_await(statement) {
                self.error_at(
                    "E3010",
                    "this `await` runs after a short-circuiting guard, so the loop condition cannot be lowered as a single suspension"
                        .to_string(),
                    span,
                );
                continue;
            }
            if let Some(span) = first_await_in_statement(statement) {
                // A loop inside a `try` gets a `help:` of its own, because the
                // way around it is not obvious and it is not free: moving the
                // `try` inside the loop compiles, and it also changes what the
                // program does, since a failure then ends one iteration rather
                // than the whole loop. Saying so is the difference between a
                // suggestion and a trap.
                let help = if statement_awaits_inside_a_loop(statement) {
                    vec![
                        "move the `try` inside the loop, around the `await` itself; note that this changes the behaviour, since a failure then ends one iteration instead of the loop".to_string(),
                        "or move the loop into a function of its own and `try` around the call to it, which keeps a failure ending the whole loop".to_string(),
                    ]
                } else {
                    Vec::new()
                };
                self.error_at_with_help(
                    "E3002",
                    "this `await` position requires continuation lowering that is not implemented yet"
                        .to_string(),
                    span,
                    help,
                );
            }
        }
        let Some(last_await_index) = body.iter().rposition(|statement| {
            async_statement_await_is_lowerable(statement)
                && first_await_in_statement(statement).is_some()
        }) else {
            return;
        };
        for statement in &body[..=last_await_index] {
            let StmtKind::VarDecl {
                mutable,
                name,
                value,
                ..
            } = statement.kind()
            else {
                continue;
            };
            let Some(ty) = self.lookup(name).and_then(|symbol| match &symbol.ty {
                ValueType::Known(ty) => Some(ty.clone()),
                _ => None,
            }) else {
                continue;
            };
            let static_string = !*mutable
                && matches!(ty, Type::Str)
                && value
                    .as_ref()
                    .is_some_and(|value| matches!(value.kind(), ExprKind::StrLit(_)));
            let owned_string = !*mutable
                && matches!(ty, Type::Str)
                && value
                    .as_ref()
                    .is_some_and(|value| self.async_owned_string_initializer(value));
            let tracked_string = *mutable
                && matches!(ty, Type::Str)
                && value.as_ref().is_none_or(|value| {
                    matches!(value.kind(), ExprKind::StrLit(_))
                        || self.async_owned_string_initializer(value)
                        || matches!(value.kind(), ExprKind::Await(_))
                })
                && self.async_mutable_string_assignments_supported(body, name);
            let owned_array = value.as_ref().is_some_and(|value| {
                matches!(value.kind(), ExprKind::Await(_))
                    && (async_copy_array(&ty) || async_string_array(&ty))
                    || async_copy_array(&ty) && self.async_owned_copy_array_initializer(value)
                    || async_string_array(&ty) && self.async_owned_string_array_initializer(value)
            }) && (!*mutable
                || async_copy_array(&ty)
                    && self.async_mutable_copy_array_assignments_supported(body, name)
                || async_string_array(&ty)
                    && self.async_mutable_string_array_assignments_supported(body, name));
            let static_object = !*mutable
                && value
                    .as_ref()
                    .is_some_and(|value| self.async_static_object_initializer(&ty, value));
            let mutable_copy_object = *mutable
                && value.as_ref().is_some_and(|value| {
                    self.async_copy_object_initializer(&ty, value)
                        && self.async_mutable_copy_object_assignments_supported(body, name, &ty)
                });
            let mutable_owned_object = *mutable
                && matches!(ty, Type::Named(_) | Type::Object(_))
                && value.as_ref().is_some_and(|value| {
                    self.async_owned_local_initializer(&ty, value)
                        && self.async_mutable_owned_object_assignments_supported(body, name, &ty)
                });
            let owned_value = !*mutable
                && value.as_ref().is_some_and(|value| {
                    self.async_owned_local_initializer(&ty, value)
                        || first_await_in_expr(value).is_some()
                            && self.async_owned_value_supported(&ty)
                });
            if !ty.is_copy()
                && !static_string
                && !async_promise_handle(&ty)
                // A handle is one pointer the frame can hold as it is, with or
                // without a `?` around it. Reading through the `?` is what
                // stops the checker refusing `let server: HttpServer?;` while
                // accepting the same declaration without it.
                && !crate::native_handles::is_handle_type(&ty)
                && !owned_string
                && !tracked_string
                && !owned_array
                && !static_object
                && !mutable_copy_object
                && !mutable_owned_object
                && !owned_value
            {
                let local_kind = if matches!(ty, Type::Object(_))
                    || matches!(&ty, Type::Named(type_name) if self.interfaces.contains_key(type_name))
                {
                    "object local"
                } else {
                    "local"
                };
                self.error_at_with_subject(
                    "E3088",
                    format!(
                        "async {local_kind} `{name}` of type `{ty}` requires owned frame storage that is not implemented yet"
                    ),
                    statement.span,
                    name.clone(),
                );
            }
        }
    }

    /// Whether a loop suspends through an `await` nested inside its condition, in a
    /// shape code generation lowers: the suspension is the first thing the condition
    /// evaluates, and the payload it resumes with is Copy, because the condition
    /// consumes it on every iteration and no binding owns it. The shape itself comes
    /// from `async_shapes`, so the analyzer and code generation cannot disagree.
    fn async_loop_condition_await_is_lowerable(&mut self, statement: &Stmt) -> bool {
        let (condition, body) = match statement.kind() {
            StmtKind::While { cond, body } | StmtKind::DoWhile { body, cond } => (cond, body),
            StmtKind::For {
                init,
                cond,
                update,
                body,
            } => {
                if first_await_in_statement(init).is_some()
                    || first_await_in_statement(update).is_some()
                {
                    return false;
                }
                (cond, body)
            }
            _ => return false,
        };
        if first_await_in_block(body).is_some() {
            return false;
        }
        let awaited = crate::async_shapes::nested_condition_await(condition).or_else(|| {
            crate::async_shapes::guarded_nested_condition_await(condition)
                .map(|(_, _, awaited)| awaited)
        });
        let Some(awaited) = awaited else {
            return false;
        };
        let ExprKind::Await(dependency) = awaited.kind() else {
            return false;
        };
        let ValueType::Known(Type::Apply { name, args }) = self.probe_expr(dependency) else {
            return false;
        };
        name == "Promise" && args.len() == 1 && args[0].is_copy()
    }

    /// The type of an expression, asked outside the scope that declares its names —
    /// a loop condition is inspected here after the loop scope is gone, and the
    /// `for` binding it mentions no longer resolves. The question is a query, not a
    /// check, so whatever it complained about is discarded.
    fn probe_expr(&mut self, expr: &Expr) -> ValueType {
        let reported = self.diagnostics.len();
        let ty = self.check_expr(expr);
        self.diagnostics.truncate(reported);
        ty
    }

    fn async_nested_copy_await_is_lowerable(&mut self, statement: &Stmt) -> bool {
        let dependency = match statement.kind() {
            StmtKind::VarDecl { value, .. } => {
                value.as_ref().and_then(first_await_dependency_in_expr)
            }
            StmtKind::Assign { value, .. }
            | StmtKind::Throw(value)
            | StmtKind::Expr(value)
            | StmtKind::ArrayDestructure { value, .. }
            | StmtKind::ObjectDestructure { value, .. } => first_await_dependency_in_expr(value),
            StmtKind::IndexAssign { index, value, .. } => first_await_dependency_in_expr(index)
                .or_else(|| first_await_dependency_in_expr(value)),
            StmtKind::Return(value) => value.as_ref().and_then(first_await_dependency_in_expr),
            _ => None,
        };
        let Some(dependency) = dependency else {
            return false;
        };
        let ValueType::Known(Type::Apply { name, args }) = self.check_expr(dependency) else {
            return false;
        };
        if name != "Promise" || args.len() != 1 {
            return false;
        }
        args[0].is_copy()
            || matches!(
                statement.kind(),
                StmtKind::VarDecl { .. }
                    | StmtKind::Assign {
                        op: AssignOp::Assign,
                        ..
                    }
                    | StmtKind::Expr(_)
                    | StmtKind::Throw(_)
            ) && self.async_owned_value_supported(&args[0])
    }

    fn async_for_of_await_is_lowerable(&mut self, statement: &Stmt) -> bool {
        let StmtKind::ForOf { iterable, body, .. } = statement.kind() else {
            return false;
        };
        let ExprKind::Ident(name) = iterable.kind() else {
            return false;
        };
        let copy_array = self.lookup(name).is_some_and(|symbol| {
            matches!(&symbol.ty, ValueType::Known(Type::Array(element)) if element.is_copy())
        });
        copy_array
            && first_await_in_expr(iterable).is_none()
            && async_direct_void_await_block_is_lowerable(body)
    }

    fn async_owned_string_initializer(&self, expression: &Expr) -> bool {
        if let ExprKind::FnCall { callee, .. } = expression.kind() {
            return self.lookup(callee).is_some_and(|symbol| {
                matches!(
                    &symbol.ty,
                    ValueType::Known(Type::Function { ret, .. })
                        if matches!(ret.as_ref(), Type::Str)
                )
            });
        }
        let ExprKind::MethodCall { object, method, .. } = expression.kind() else {
            return false;
        };
        if !owned_string_frame_method(method) {
            return false;
        }
        match object.kind() {
            ExprKind::StrLit(_) => true,
            ExprKind::Ident(name) => self
                .lookup(name)
                .is_some_and(|symbol| matches!(&symbol.ty, ValueType::Known(Type::Str))),
            ExprKind::MethodCall { .. } => self.async_owned_string_initializer(object),
            _ => false,
        }
    }

    fn async_static_object_initializer(&mut self, ty: &Type, expression: &Expr) -> bool {
        let ExprKind::ObjectLit(values) = expression.kind() else {
            return false;
        };
        let fields = match ty {
            Type::Named(name) => self.interfaces.get(name).cloned(),
            Type::Object(fields) => Some(fields.clone()),
            _ => None,
        };
        fields.is_some_and(|fields| {
            fields.iter().all(|field| {
                if field.optional {
                    return false;
                }
                let Some((_, value)) = values.iter().find(|(name, _)| name == &field.name) else {
                    return false;
                };
                let field_type = self.resolve_type_annotation(&field_value_type(field));
                field_type.is_copy()
                    || matches!(field_type, Type::Str)
                        && matches!(value.kind(), ExprKind::StrLit(_))
                    || async_string_array(&field_type) && static_string_array_frame_literal(value)
            })
        })
    }

    fn async_copy_object_initializer(&mut self, ty: &Type, expression: &Expr) -> bool {
        let ExprKind::ObjectLit(values) = expression.kind() else {
            return false;
        };
        let fields = match ty {
            Type::Named(name) => self.interfaces.get(name).cloned(),
            Type::Object(fields) => Some(fields.clone()),
            _ => None,
        };
        fields.is_some_and(|fields| {
            fields.iter().all(|field| {
                !field.optional
                    && self
                        .resolve_type_annotation(&field_value_type(field))
                        .is_copy()
                    && values.iter().any(|(name, _)| name == &field.name)
            })
        })
    }

    fn async_mutable_copy_object_assignments_supported(
        &mut self,
        body: &[Stmt],
        name: &str,
        ty: &Type,
    ) -> bool {
        body.iter().all(|statement| match statement.kind() {
            StmtKind::Assign {
                name: target,
                op,
                value,
            } if target == name => {
                matches!(op, AssignOp::Assign) && self.async_copy_object_initializer(ty, value)
            }
            StmtKind::FieldAssign { object, field, .. }
                if crate::ast::place_root_ident(object).is_some_and(|root| root == name) =>
            {
                let fields = match ty {
                    Type::Named(type_name) => self.interfaces.get(type_name).cloned(),
                    Type::Object(fields) => Some(fields.clone()),
                    _ => None,
                };
                fields
                    .and_then(|fields| {
                        fields
                            .into_iter()
                            .find(|candidate| candidate.name == *field)
                    })
                    .is_some_and(|field| {
                        self.resolve_type_annotation(&field_value_type(&field))
                            .is_copy()
                    })
            }
            StmtKind::TryCatch {
                try_body,
                catch_body,
                finally_body,
                ..
            } => {
                self.async_mutable_copy_object_assignments_supported(try_body, name, ty)
                    && self.async_mutable_copy_object_assignments_supported(catch_body, name, ty)
                    && finally_body.as_ref().is_none_or(|body| {
                        self.async_mutable_copy_object_assignments_supported(body, name, ty)
                    })
            }
            StmtKind::While { body, .. }
            | StmtKind::DoWhile { body, .. }
            | StmtKind::ForOf { body, .. }
            | StmtKind::ForIn { body, .. } => {
                self.async_mutable_copy_object_assignments_supported(body, name, ty)
            }
            StmtKind::For {
                init, update, body, ..
            } => {
                self.async_mutable_copy_object_assignments_supported(
                    std::slice::from_ref(init.as_ref()),
                    name,
                    ty,
                ) && self.async_mutable_copy_object_assignments_supported(
                    std::slice::from_ref(update.as_ref()),
                    name,
                    ty,
                ) && self.async_mutable_copy_object_assignments_supported(body, name, ty)
            }
            StmtKind::Switch { cases, default, .. } => {
                cases.iter().all(|case| {
                    self.async_mutable_copy_object_assignments_supported(&case.body, name, ty)
                }) && default.as_ref().is_none_or(|body| {
                    self.async_mutable_copy_object_assignments_supported(body, name, ty)
                })
            }
            StmtKind::Match { arms, default, .. } => {
                arms.iter().all(|arm| {
                    self.async_mutable_copy_object_assignments_supported(&arm.body, name, ty)
                }) && default.as_ref().is_none_or(|body| {
                    self.async_mutable_copy_object_assignments_supported(body, name, ty)
                })
            }
            StmtKind::Expr(Expr {
                kind:
                    ExprKind::If {
                        then_block,
                        else_block,
                        ..
                    },
                ..
            }) => {
                self.async_mutable_copy_object_assignments_supported(then_block, name, ty)
                    && else_block.as_ref().is_none_or(|body| {
                        self.async_mutable_copy_object_assignments_supported(body, name, ty)
                    })
            }
            _ => true,
        })
    }

    fn async_mutable_owned_object_assignments_supported(
        &mut self,
        body: &[Stmt],
        name: &str,
        ty: &Type,
    ) -> bool {
        body.iter().all(|statement| match statement.kind() {
            StmtKind::Assign {
                name: target, op, ..
            } if target == name => {
                matches!(op, AssignOp::Assign) && self.async_owned_value_supported(ty)
            }
            StmtKind::FieldAssign {
                object, field, op, ..
            } if crate::ast::place_root_ident(object).is_some_and(|root| root == name) => {
                let fields = match ty {
                    Type::Named(type_name) => self.interfaces.get(type_name).cloned(),
                    Type::Object(fields) => Some(fields.clone()),
                    _ => None,
                };
                fields
                    .and_then(|fields| {
                        fields
                            .into_iter()
                            .find(|candidate| candidate.name == *field)
                    })
                    .is_some_and(|field| {
                        let field_type = self.resolve_type_annotation(&field_value_type(&field));
                        field_type.is_copy()
                            || matches!(op, AssignOp::Assign)
                                && self.async_owned_value_supported(&field_type)
                    })
            }
            StmtKind::Expr(Expr {
                kind: ExprKind::MethodCall { object, method, .. },
                ..
            }) if crate::ast::place_root_ident(object).is_some_and(|root| root == name) => {
                matches!(
                    method.as_str(),
                    "push"
                        | "unshift"
                        | "pop"
                        | "shift"
                        | "reverse"
                        | "rotate"
                        | "fill"
                        | "copyWithin"
                        | "sort"
                        | "splice"
                )
            }
            StmtKind::TryCatch {
                try_body,
                catch_body,
                finally_body,
                ..
            } => {
                self.async_mutable_owned_object_assignments_supported(try_body, name, ty)
                    && self.async_mutable_owned_object_assignments_supported(catch_body, name, ty)
                    && finally_body.as_ref().is_none_or(|body| {
                        self.async_mutable_owned_object_assignments_supported(body, name, ty)
                    })
            }
            StmtKind::While { body, .. }
            | StmtKind::DoWhile { body, .. }
            | StmtKind::ForOf { body, .. }
            | StmtKind::ForIn { body, .. } => {
                self.async_mutable_owned_object_assignments_supported(body, name, ty)
            }
            StmtKind::For {
                init, update, body, ..
            } => {
                self.async_mutable_owned_object_assignments_supported(
                    std::slice::from_ref(init.as_ref()),
                    name,
                    ty,
                ) && self.async_mutable_owned_object_assignments_supported(
                    std::slice::from_ref(update.as_ref()),
                    name,
                    ty,
                ) && self.async_mutable_owned_object_assignments_supported(body, name, ty)
            }
            StmtKind::Switch { cases, default, .. } => {
                cases.iter().all(|case| {
                    self.async_mutable_owned_object_assignments_supported(&case.body, name, ty)
                }) && default.as_ref().is_none_or(|body| {
                    self.async_mutable_owned_object_assignments_supported(body, name, ty)
                })
            }
            StmtKind::Match { arms, default, .. } => {
                arms.iter().all(|arm| {
                    self.async_mutable_owned_object_assignments_supported(&arm.body, name, ty)
                }) && default.as_ref().is_none_or(|body| {
                    self.async_mutable_owned_object_assignments_supported(body, name, ty)
                })
            }
            StmtKind::Expr(Expr {
                kind:
                    ExprKind::If {
                        then_block,
                        else_block,
                        ..
                    },
                ..
            }) => {
                self.async_mutable_owned_object_assignments_supported(then_block, name, ty)
                    && else_block.as_ref().is_none_or(|body| {
                        self.async_mutable_owned_object_assignments_supported(body, name, ty)
                    })
            }
            _ => {
                let mut mutations = HashSet::new();
                walk_stmt_mutations(statement, &mut mutations);
                !mutations.contains(name)
            }
        })
    }

    fn async_owned_local_initializer(&mut self, ty: &Type, expression: &Expr) -> bool {
        if matches!(ty, Type::Named(name) if name == "DigestStream")
            && matches!(expression.kind(), ExprKind::MethodCall { .. })
        {
            return true;
        }
        if !self.async_owned_value_supported(ty) {
            return false;
        }
        // Every supported owned type has recursive clone/drop glue. Frame storage
        // clones the initializer, so safety no longer depends on recognizing a
        // small allowlist of expressions that happen to return owned values.
        true
    }

    fn async_owned_copy_array_initializer(&self, expression: &Expr) -> bool {
        match expression.kind() {
            ExprKind::FnCall { callee, .. } => self.lookup(callee).is_some_and(|symbol| {
                matches!(
                    &symbol.ty,
                    ValueType::Known(Type::Function { ret, .. })
                        if matches!(ret.as_ref(), Type::Array(element) if element.is_copy())
                )
            }),
            ExprKind::ArrayLit(values) => values
                .iter()
                .all(|value| !matches!(value.kind(), ExprKind::Spread(_))),
            ExprKind::MethodCall { method, .. } => owned_copy_array_frame_method(method),
            _ => false,
        }
    }

    fn async_owned_string_array_initializer(&self, expression: &Expr) -> bool {
        match expression.kind() {
            ExprKind::FnCall { callee, .. } => self.lookup(callee).is_some_and(|symbol| {
                matches!(
                    &symbol.ty,
                    ValueType::Known(Type::Function { ret, .. })
                        if matches!(ret.as_ref(), Type::Array(element) if matches!(element.as_ref(), Type::Str))
                )
            }),
            ExprKind::ArrayLit(values) => values
                .iter()
                .all(|value| matches!(value.kind(), ExprKind::StrLit(_))),
            ExprKind::MethodCall { method, .. } => owned_string_array_frame_method(method),
            _ => false,
        }
    }

    fn async_mutable_string_assignments_supported(&self, body: &[Stmt], name: &str) -> bool {
        body.iter().all(|statement| match statement.kind() {
            StmtKind::Assign {
                name: target,
                op,
                value,
            } if target == name => {
                matches!(op, AssignOp::AddAssign)
                    || matches!(op, AssignOp::Assign)
                        && (matches!(value.kind(), ExprKind::StrLit(_))
                            || self.async_owned_string_initializer(value)
                            || matches!(value.kind(), ExprKind::Await(_)))
            }
            StmtKind::TryCatch {
                try_body,
                catch_body,
                finally_body,
                ..
            } => {
                self.async_mutable_string_assignments_supported(try_body, name)
                    && self.async_mutable_string_assignments_supported(catch_body, name)
                    && finally_body.as_ref().is_none_or(|body| {
                        self.async_mutable_string_assignments_supported(body, name)
                    })
            }
            StmtKind::While { body, .. }
            | StmtKind::DoWhile { body, .. }
            | StmtKind::ForOf { body, .. }
            | StmtKind::ForIn { body, .. } => {
                self.async_mutable_string_assignments_supported(body, name)
            }
            StmtKind::For {
                init, update, body, ..
            } => {
                self.async_mutable_string_assignments_supported(
                    std::slice::from_ref(init.as_ref()),
                    name,
                ) && self.async_mutable_string_assignments_supported(
                    std::slice::from_ref(update.as_ref()),
                    name,
                ) && self.async_mutable_string_assignments_supported(body, name)
            }
            StmtKind::Switch { cases, default, .. } => {
                cases
                    .iter()
                    .all(|case| self.async_mutable_string_assignments_supported(&case.body, name))
                    && default.as_ref().is_none_or(|body| {
                        self.async_mutable_string_assignments_supported(body, name)
                    })
            }
            StmtKind::Match { arms, default, .. } => {
                arms.iter()
                    .all(|arm| self.async_mutable_string_assignments_supported(&arm.body, name))
                    && default.as_ref().is_none_or(|body| {
                        self.async_mutable_string_assignments_supported(body, name)
                    })
            }
            StmtKind::Expr(Expr {
                kind:
                    ExprKind::If {
                        then_block,
                        else_block,
                        ..
                    },
                ..
            }) => {
                self.async_mutable_string_assignments_supported(then_block, name)
                    && else_block.as_ref().is_none_or(|body| {
                        self.async_mutable_string_assignments_supported(body, name)
                    })
            }
            _ => true,
        })
    }

    fn async_mutable_copy_array_assignments_supported(&self, body: &[Stmt], name: &str) -> bool {
        body.iter().all(|statement| match statement.kind() {
            StmtKind::Assign {
                name: target,
                op,
                value,
            } if target == name => {
                matches!(op, AssignOp::Assign)
                    && (self.async_owned_copy_array_initializer(value)
                        || matches!(value.kind(), ExprKind::Await(_)))
            }
            StmtKind::TryCatch {
                try_body,
                catch_body,
                finally_body,
                ..
            } => {
                self.async_mutable_copy_array_assignments_supported(try_body, name)
                    && self.async_mutable_copy_array_assignments_supported(catch_body, name)
                    && finally_body.as_ref().is_none_or(|body| {
                        self.async_mutable_copy_array_assignments_supported(body, name)
                    })
            }
            StmtKind::While { body, .. }
            | StmtKind::DoWhile { body, .. }
            | StmtKind::ForOf { body, .. }
            | StmtKind::ForIn { body, .. } => {
                self.async_mutable_copy_array_assignments_supported(body, name)
            }
            StmtKind::For {
                init, update, body, ..
            } => {
                self.async_mutable_copy_array_assignments_supported(
                    std::slice::from_ref(init.as_ref()),
                    name,
                ) && self.async_mutable_copy_array_assignments_supported(
                    std::slice::from_ref(update.as_ref()),
                    name,
                ) && self.async_mutable_copy_array_assignments_supported(body, name)
            }
            StmtKind::Switch { cases, default, .. } => {
                cases.iter().all(|case| {
                    self.async_mutable_copy_array_assignments_supported(&case.body, name)
                }) && default.as_ref().is_none_or(|body| {
                    self.async_mutable_copy_array_assignments_supported(body, name)
                })
            }
            StmtKind::Match { arms, default, .. } => {
                arms.iter()
                    .all(|arm| self.async_mutable_copy_array_assignments_supported(&arm.body, name))
                    && default.as_ref().is_none_or(|body| {
                        self.async_mutable_copy_array_assignments_supported(body, name)
                    })
            }
            StmtKind::Expr(Expr {
                kind:
                    ExprKind::If {
                        then_block,
                        else_block,
                        ..
                    },
                ..
            }) => {
                self.async_mutable_copy_array_assignments_supported(then_block, name)
                    && else_block.as_ref().is_none_or(|body| {
                        self.async_mutable_copy_array_assignments_supported(body, name)
                    })
            }
            _ => true,
        })
    }

    fn async_mutable_string_array_assignments_supported(&self, body: &[Stmt], name: &str) -> bool {
        body.iter().all(|statement| match statement.kind() {
            StmtKind::Assign {
                name: target,
                op,
                value,
            } if target == name => {
                matches!(op, AssignOp::Assign)
                    && (self.async_owned_string_array_initializer(value)
                        || matches!(value.kind(), ExprKind::Await(_)))
            }
            StmtKind::IndexAssign { name: target, .. } if target == name => true,
            StmtKind::VarDecl {
                value:
                    Some(Expr {
                        kind: ExprKind::MethodCall { object, method, .. },
                        ..
                    }),
                ..
            } if matches!(object.kind(), ExprKind::Ident(target) if target == name)
                && matches!(method.as_str(), "pop" | "shift" | "splice") =>
            {
                true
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
            }) if matches!(object.kind(), ExprKind::Ident(target) if target == name)
                && matches!(
                    method.as_str(),
                    "push"
                        | "unshift"
                        | "pop"
                        | "shift"
                        | "reverse"
                        | "rotate"
                        | "fill"
                        | "copyWithin"
                        | "sort"
                ) =>
            {
                args.iter().all(|argument| {
                    self.async_expression_preserves_string_array_ownership(argument, name)
                })
            }
            StmtKind::TryCatch {
                try_body,
                catch_body,
                finally_body,
                ..
            } => {
                self.async_mutable_string_array_assignments_supported(try_body, name)
                    && self.async_mutable_string_array_assignments_supported(catch_body, name)
                    && finally_body.as_ref().is_none_or(|body| {
                        self.async_mutable_string_array_assignments_supported(body, name)
                    })
            }
            StmtKind::While { cond, body } | StmtKind::DoWhile { body, cond } => {
                self.async_expression_preserves_string_array_ownership(cond, name)
                    && self.async_mutable_string_array_assignments_supported(body, name)
            }
            StmtKind::ForOf { iterable, body, .. } => {
                self.async_expression_preserves_string_array_ownership(iterable, name)
                    && self.async_mutable_string_array_assignments_supported(body, name)
            }
            StmtKind::ForIn { object, body, .. } => {
                self.async_expression_preserves_string_array_ownership(object, name)
                    && self.async_mutable_string_array_assignments_supported(body, name)
            }
            StmtKind::For {
                init,
                cond,
                update,
                body,
            } => {
                self.async_mutable_string_array_assignments_supported(
                    std::slice::from_ref(init.as_ref()),
                    name,
                ) && self.async_expression_preserves_string_array_ownership(cond, name)
                    && self.async_mutable_string_array_assignments_supported(
                        std::slice::from_ref(update.as_ref()),
                        name,
                    )
                    && self.async_mutable_string_array_assignments_supported(body, name)
            }
            StmtKind::Switch {
                expr,
                cases,
                default,
                ..
            } => {
                self.async_expression_preserves_string_array_ownership(expr, name)
                    && cases.iter().all(|case| {
                        self.async_mutable_string_array_assignments_supported(&case.body, name)
                    })
                    && default.as_ref().is_none_or(|body| {
                        self.async_mutable_string_array_assignments_supported(body, name)
                    })
            }
            StmtKind::Match {
                expr,
                arms,
                default,
            } => {
                self.async_expression_preserves_string_array_ownership(expr, name)
                    && arms.iter().all(|arm| {
                        arm.guard.as_ref().is_none_or(|guard| {
                            self.async_expression_preserves_string_array_ownership(guard, name)
                        }) && self.async_mutable_string_array_assignments_supported(&arm.body, name)
                    })
                    && default.as_ref().is_none_or(|body| {
                        self.async_mutable_string_array_assignments_supported(body, name)
                    })
            }
            StmtKind::Expr(Expr {
                kind:
                    ExprKind::If {
                        cond,
                        then_block,
                        else_block,
                    },
                ..
            }) => {
                self.async_expression_preserves_string_array_ownership(cond, name)
                    && self.async_mutable_string_array_assignments_supported(then_block, name)
                    && else_block.as_ref().is_none_or(|body| {
                        self.async_mutable_string_array_assignments_supported(body, name)
                    })
            }
            _ => {
                let mut mutations = HashSet::new();
                walk_stmt_mutations(statement, &mut mutations);
                !mutations.contains(name)
            }
        })
    }

    fn async_expression_preserves_string_array_ownership(
        &self,
        expression: &Expr,
        name: &str,
    ) -> bool {
        let mut mutations = HashSet::new();
        walk_expr_mutations(expression, &mut mutations);
        !mutations.contains(name)
    }

    fn async_frame_object(&mut self, ty: &Type) -> bool {
        let fields = match ty {
            Type::Named(name) => self.interfaces.get(name).cloned(),
            Type::Object(fields) => Some(fields.clone()),
            _ => None,
        };
        fields.is_some_and(|fields| {
            fields.iter().all(|field| {
                let field_type = self.resolve_type_annotation(&field_value_type(field));
                field_type.is_copy() || self.async_owned_value_supported(&field_type)
            })
        })
    }

    fn async_owned_value_supported(&mut self, ty: &Type) -> bool {
        let ty = self.resolve_type_annotation(ty);
        match &ty {
            Type::Named(name) if name == "DigestStream" => false,
            Type::Named(name)
                if matches!(name.as_str(), "TcpStream" | "TcpListener" | "UdpSocket") =>
            {
                true
            }
            Type::Named(name) if name == "Error" => true,
            // `Semaphore`/`SemaphorePermit` carry no type parameter (unlike
            // `Mutex<T>`/`RwLock<T>`), so they are `Type::Named` rather than
            // `Type::Apply` — otherwise the same reasoning as the channel
            // endpoint/lock types below.
            Type::Named(name) if matches!(name.as_str(), "Semaphore" | "SemaphorePermit") => true,
            Type::Named(name) if name == "WebSocket" => true,
            Type::Apply { name, args }
                if matches!(
                    name.as_str(),
                    "Sender"
                        | "Receiver"
                        | "Mutex"
                        | "MutexGuard"
                        | "RwLock"
                        | "RwReadGuard"
                        | "RwWriteGuard"
                        | "ReadableStream"
                        | "WritableStream"
                ) && args.len() == 1 =>
            {
                true
            }
            Type::Apply { name, args }
                if matches!(name.as_str(), "DuplexStream" | "TransformStream")
                    && args.len() == 2 =>
            {
                true
            }
            Type::Lit(_) => true,
            Type::Str => true,
            Type::Array(element) => element.is_copy() || self.async_owned_value_supported(element),
            Type::Optional(inner) => inner.is_copy() || self.async_owned_value_supported(inner),
            Type::Result { success, error } => {
                (success.is_copy() || self.async_owned_value_supported(success))
                    && (error.is_copy() || self.async_owned_value_supported(error))
            }
            Type::Union(variants) => variants
                .iter()
                .all(|variant| variant.is_copy() || self.async_owned_value_supported(variant)),
            // A tuple is its elements, the same way an array is: code
            // generation has answered for one since it gained clone and drop
            // glue, and this side had never been told. So a `[string, i32]`
            // local was refused from a frame while every piece needed to store
            // one existed.
            Type::Tuple(elements) => elements
                .iter()
                .all(|element| element.is_copy() || self.async_owned_value_supported(element)),
            Type::Named(_) | Type::Object(_) => self.async_frame_object(&ty),
            _ => false,
        }
    }

    fn async_codegen_payload_supported(&mut self, ty: &Type) -> bool {
        let ty = self.resolve_type_annotation(ty);
        if matches!(ty, Type::Void | Type::Str) || ty.is_copy() {
            return true;
        }
        match &ty {
            Type::Array(_)
            | Type::Optional(_)
            | Type::Result { .. }
            | Type::Union(_)
            | Type::Named(_)
            | Type::Object(_) => self.async_owned_value_supported(&ty),
            _ => false,
        }
    }

    fn check_stmt(&mut self, statement: &Stmt) {
        self.span_stack.push(statement.span);
        self.check_stmt_kind(statement);
        self.span_stack.pop();
    }

    fn check_stmt_kind(&mut self, statement: &Stmt) {
        match statement.kind() {
            StmtKind::VarDecl {
                mutable,
                name,
                ty,
                value,
                onfail,
            } => {
                // Taken before anything else so it is consumed exactly once,
                // by the declaration the `for` arm parked it for.
                let index_hint = self.for_index_hint.take();
                self.reject_bare_literal_annotation(ty, Some(name));
                let anchor = self.current_span().unwrap_or(statement.span);
                self.check_type_name(ty, anchor);
                let Some(value) = value else {
                    // Deferred initialization (`let x: T;`): declare with the
                    // annotated type. The definite-assignment pass guarantees it
                    // is assigned before any read.
                    let resolved_ty = match ty {
                        Type::Named(alias) => {
                            self.type_aliases.get(alias).cloned().unwrap_or(ty.clone())
                        }
                        _ => ty.clone(),
                    };
                    self.declare(
                        name,
                        Symbol {
                            ty: ValueType::known(&resolved_ty),
                            mutable: *mutable,
                            kind: SymbolKind::Variable,
                            used: false,
                            array_len: None,
                        },
                    );
                    return;
                };
                // Without an annotation, check the initializer with no expected
                // type so literals keep their natural type (a string/boolean
                // literal would otherwise coerce to the `Infer` placeholder).
                // The one exception is a `for` counter, whose type the loop
                // condition already decided (`for_index_hint`).
                let expected_ty = (!matches!(ty, Type::Infer))
                    .then(|| self.resolve_type_annotation(ty))
                    .or(index_hint);
                // A direct call with one declared exception effect is protected
                // by `onfail` just as it would be by a one-arm `try`/`catch`.
                // Register that temporary catch before checking the expression
                // so the ordinary effect checker does not report an unhandled
                // throw before the contextual handler has a chance to consume
                // it.
                let onfail_exception = onfail
                    .as_ref()
                    .and_then(|_| self.direct_onfail_exception(value));
                if let Some(exception) = &onfail_exception {
                    // The suspension flags are pushed with the catch type so the
                    // three handler stacks stay indexable in lockstep. `onfail`
                    // runs no `await` of its own on either side.
                    self.try_catch_type.push(exception.clone());
                    self.try_body_suspends.push(false);
                    self.try_catch_suspends.push(false);
                    self.try_finally_suspends.push(false);
                }
                let actual = match expected_ty.as_ref() {
                    Some(expected) => self.check_expr_as(value, expected),
                    None => self.check_expr(value),
                };
                if onfail_exception.is_some() {
                    self.try_finally_suspends.pop();
                    self.try_catch_suspends.pop();
                    self.try_body_suspends.pop();
                    self.try_catch_type.pop();
                }
                let actual = if let Some(onfail) = onfail {
                    self.check_onfail(name, onfail, actual, onfail_exception)
                } else {
                    actual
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
                let kind = if matches!(actual, ValueType::Known(Type::Function { .. })) {
                    SymbolKind::Function
                } else {
                    SymbolKind::Variable
                };
                if is_mutex_guard_typed(&resolved_ty) || is_rwlock_guard_typed(&resolved_ty) {
                    self.mark_mutex_guard_local(name);
                }
                // Record a statically known length (array literal, or a length-
                // preserving method on another known-length array). It is kept up
                // to date as the binding is mutated.
                let array_len = self.initial_array_len(&resolved_ty, value);
                self.declare(
                    name,
                    Symbol {
                        ty: ValueType::known(&resolved_ty),
                        mutable: *mutable,
                        kind,
                        used: false,
                        array_len,
                    },
                );
            }
            StmtKind::ArrayDestructure {
                mutable,
                bindings,
                value,
            } => {
                let actual = self.check_expr(value);
                if let ValueType::Known(Type::Tuple(elements)) = &actual {
                    for (index, binding) in bindings.iter().enumerate() {
                        let Some(element_ty) = elements.get(index).cloned() else {
                            self.error(
                                "E2493",
                                format!(
                                    "tuple type of length {} has no element at index {index}",
                                    elements.len()
                                ),
                                Some(&binding.name),
                            );
                            continue;
                        };
                        let binding_type = binding.ty.clone();
                        let resolved = if matches!(binding_type, Type::Infer) {
                            element_ty.clone()
                        } else {
                            self.require_assignable(
                                &binding_type,
                                &ValueType::known(&element_ty),
                                &binding.name,
                                "E0308",
                            );
                            binding_type
                        };
                        // Report the inferred binding type so the analyzer can
                        // show it on hover (the destructuring has no annotation).
                        if matches!(binding.ty, Type::Infer) {
                            self.contextual_parameters.push(InferredParameter {
                                name: binding.name.clone(),
                                ty: resolved.clone(),
                            });
                        }
                        self.declare(
                            &binding.name,
                            Symbol {
                                ty: ValueType::known(&resolved),
                                mutable: *mutable || binding.mutable,
                                kind: SymbolKind::Variable,
                                used: false,
                                array_len: None,
                            },
                        );
                    }
                    return;
                }
                let element_ty = match &actual {
                    ValueType::Known(Type::Array(element)) => Some(element.as_ref().clone()),
                    ValueType::Known(Type::Readonly(inner)) => match inner.as_ref() {
                        Type::Array(element) => Some(element.as_ref().clone()),
                        _ => None,
                    },
                    ValueType::Array(values) => infer_array_element_type(values),
                    _ => None,
                };
                match element_ty {
                    Some(element_ty) => {
                        for binding in bindings.iter() {
                            let binding_type = binding.ty.clone();
                            let resolved = if matches!(binding_type, Type::Infer) {
                                element_ty.clone()
                            } else {
                                self.require_assignable(
                                    &binding_type,
                                    &ValueType::known(&element_ty),
                                    &binding.name,
                                    "E0308",
                                );
                                binding_type
                            };
                            self.declare(
                                &binding.name,
                                Symbol {
                                    ty: ValueType::known(&resolved),
                                    mutable: *mutable,
                                    kind: SymbolKind::Variable,
                                    used: false,
                                    array_len: None,
                                },
                            );
                        }
                    }
                    None => match &actual {
                        ValueType::Error | ValueType::Unknown => {
                            for binding in bindings {
                                self.declare(
                                    &binding.name,
                                    Symbol {
                                        ty: ValueType::Unknown,
                                        mutable: *mutable,
                                        kind: SymbolKind::Variable,
                                        used: false,
                                        array_len: None,
                                    },
                                );
                            }
                        }
                        other => {
                            self.error(
                                "E0308",
                                format!("cannot destructure array from type `{}`", other.display()),
                                expression_subject(value),
                            );
                        }
                    },
                }
            }
            StmtKind::ObjectDestructure {
                mutable,
                bindings,
                value,
            } => {
                let actual = self.check_expr(value);
                match &actual {
                    ValueType::Object(fields) => {
                        for binding in bindings {
                            let field_type = fields
                                .iter()
                                .find(|(name, _)| name == &binding.name)
                                .map(|(_, ty)| ty.clone())
                                .unwrap_or(ValueType::Unknown);
                            let binding_type = binding.ty.clone();
                            let resolved = if matches!(binding_type, Type::Infer) {
                                match &field_type {
                                    ValueType::Known(ty) => ty.clone(),
                                    _ => {
                                        self.error(
                                            "E0425",
                                            format!(
                                                "cannot destructure field `{}` from object literal",
                                                binding.name
                                            ),
                                            Some(&binding.name),
                                        );
                                        Type::Void
                                    }
                                }
                            } else {
                                self.require_assignable(
                                    &binding_type,
                                    &field_type,
                                    &binding.name,
                                    "E0308",
                                );
                                binding_type
                            };
                            self.contextual_parameters.push(InferredParameter {
                                name: binding.name.clone(),
                                ty: resolved.clone(),
                            });
                            self.declare(
                                &binding.name,
                                Symbol {
                                    ty: ValueType::known(&resolved),
                                    mutable: *mutable,
                                    kind: SymbolKind::Variable,
                                    used: false,
                                    array_len: None,
                                },
                            );
                        }
                    }
                    ValueType::Known(Type::Named(name)) => {
                        let name_str = name.clone();
                        let field_map = {
                            let iface = self.interfaces.get(name);
                            iface
                                .map(|f| {
                                    f.iter()
                                        .map(|f| (f.name.clone(), field_value_type(f)))
                                        .collect::<std::collections::HashMap<String, Type>>()
                                })
                                .unwrap_or_default()
                        };
                        for binding in bindings {
                            let field_type =
                                field_map.get(&binding.name).cloned().unwrap_or(Type::Void);
                            if matches!(field_type, Type::Void) {
                                self.error(
                                    "E0425",
                                    format!(
                                        "cannot destructure field `{}` from type `{name_str}`",
                                        binding.name
                                    ),
                                    Some(&binding.name),
                                );
                            }
                            let binding_type = binding.ty.clone();
                            let resolved = if matches!(binding_type, Type::Infer) {
                                field_type
                            } else {
                                self.require_assignable(
                                    &binding_type,
                                    &ValueType::known(&field_type),
                                    &binding.name,
                                    "E0308",
                                );
                                binding_type
                            };
                            if !matches!(resolved, Type::Void) {
                                self.contextual_parameters.push(InferredParameter {
                                    name: binding.name.clone(),
                                    ty: resolved.clone(),
                                });
                            }
                            self.declare(
                                &binding.name,
                                Symbol {
                                    ty: ValueType::known(&resolved),
                                    mutable: *mutable,
                                    kind: SymbolKind::Variable,
                                    used: false,
                                    array_len: None,
                                },
                            );
                        }
                    }
                    ValueType::Known(Type::Object(fields)) => {
                        let from_process_env = self.is_process_env(value);
                        for binding in bindings {
                            let field = fields
                                .iter()
                                .find(|candidate| candidate.name == binding.name)
                                .cloned();
                            let Some(field_type) = field.as_ref().map(field_value_type) else {
                                if from_process_env {
                                    // Anchor on the binding in the destructuring
                                    // pattern, not a later use of the same name.
                                    self.error_on_declaration(
                                        "E3141",
                                        format!(
                                            "environment variable `{}` is not declared in the env file",
                                            binding.name
                                        ),
                                        Some(&binding.name),
                                    );
                                } else {
                                    self.error(
                                        "E0425",
                                        format!(
                                            "cannot destructure field `{}` from object type",
                                            binding.name
                                        ),
                                        Some(&binding.name),
                                    );
                                }
                                self.declare(
                                    &binding.name,
                                    Symbol {
                                        ty: ValueType::Unknown,
                                        mutable: *mutable,
                                        kind: SymbolKind::Variable,
                                        used: false,
                                        array_len: None,
                                    },
                                );
                                continue;
                            };
                            let binding_type = binding.ty.clone();
                            let resolved = if matches!(binding_type, Type::Infer) {
                                field_type
                            } else {
                                self.require_assignable(
                                    &binding_type,
                                    &ValueType::known(&field_type),
                                    &binding.name,
                                    "E0308",
                                );
                                binding_type
                            };
                            // Record the resolved type so an omitted annotation
                            // is surfaced (hover/inlay) instead of `<inferred>`.
                            self.contextual_parameters.push(InferredParameter {
                                name: binding.name.clone(),
                                ty: resolved.clone(),
                            });
                            self.declare(
                                &binding.name,
                                Symbol {
                                    ty: ValueType::known(&resolved),
                                    mutable: *mutable,
                                    kind: SymbolKind::Variable,
                                    used: false,
                                    array_len: None,
                                },
                            );
                            if let Some(field) = field {
                                self.declare_validator_facts(
                                    &binding.name,
                                    facts_from_decorators(&field.decorators),
                                );
                            }
                        }
                    }
                    ValueType::Error | ValueType::Unknown => {
                        for binding in bindings {
                            self.declare(
                                &binding.name,
                                Symbol {
                                    ty: ValueType::Unknown,
                                    mutable: *mutable,
                                    kind: SymbolKind::Variable,
                                    used: false,
                                    array_len: None,
                                },
                            );
                        }
                    }
                    other => {
                        self.error(
                            "E0308",
                            format!("cannot destructure object from type `{}`", other.display()),
                            expression_subject(value),
                        );
                    }
                }
            }
            StmtKind::Assign { name, op, value } => {
                let target = self.lookup(name).cloned();
                let Some(target) = target else {
                    self.error(
                        "E0425",
                        format!("cannot assign to undeclared identifier `{name}`"),
                        Some(name),
                    );
                    self.check_expr(value);
                    return;
                };
                if !target.mutable {
                    self.error(
                        "E0384",
                        format!("cannot assign to immutable variable `{name}`"),
                        Some(name),
                    );
                }
                let actual = self.check_expr(value);
                let ValueType::Known(target_ty) = &target.ty else {
                    return;
                };
                if matches!(op, crate::ast::AssignOp::Assign) {
                    self.require_assignable(target_ty, &actual, name, "E0308");
                    let target_ty = target_ty.clone();
                    self.require_integer_literal_fits(&target_ty, value);
                } else {
                    self.check_compound_assignment(name, target_ty, &actual, op);
                }
                // A straight-line reassignment to a known-length value retains a
                // tracked length; a conditional one (or a non-literal value)
                // clears it.
                let new_len = if self.is_length_volatile() {
                    None
                } else {
                    self.initial_array_len(target_ty, value)
                };
                self.set_array_len(name, new_len);
            }
            StmtKind::IndexAssign { name, index, value } => {
                let target = self.lookup(name).cloned();
                let Some(target) = target else {
                    self.error(
                        "E0425",
                        format!("cannot assign to undeclared identifier `{name}`"),
                        Some(name),
                    );
                    self.check_expr(index);
                    self.check_expr(value);
                    return;
                };
                if !target.mutable {
                    self.error(
                        "E0384",
                        format!("cannot assign through immutable `{name}`"),
                        Some(name),
                    );
                }
                // `row["name"] = v` is `row.name = v`: the key is written in
                // the source, so it names a field rather than a run-time slot.
                // Only a literal key on a struct receiver — the same pair of
                // conditions the read form uses.
                if let ExprKind::StrLit(field) = index.kind() {
                    if self.is_struct_like(&target.ty) {
                        let field_ty = self.check_field_on_value(target.ty.clone(), field);
                        if let ValueType::Known(expected) = field_ty {
                            let actual = self.check_expr_as(value, &expected);
                            self.require_assignable(&expected, &actual, field, "E0308");
                        } else {
                            self.check_expr(value);
                        }
                        return;
                    }
                }
                // A dynamic map is keyed by string; every other indexable type
                // (arrays, tuples) is keyed by an integer.
                if let ValueType::Known(Type::Map(key_ty, value_ty)) = &target.ty {
                    let key_ty = key_ty.as_ref().clone();
                    let value_ty = value_ty.as_ref().clone();
                    let index_ty = self.check_expr_as(index, &key_ty);
                    self.require_assignable(&key_ty, &index_ty, name, "E0308");
                    let actual = self.check_expr_as(value, &value_ty);
                    self.require_assignable(&value_ty, &actual, name, "E0308");
                    return;
                }
                let index_ty = self.check_expr(index);
                if !matches!(index_ty, ValueType::IntegerLiteral)
                    && !matches!(index_ty, ValueType::Known(ref ty) if is_integer_type(transparent_type(ty)))
                {
                    self.error(
                        "E0277",
                        format!(
                            "array index must be an integer, found `{}`",
                            index_ty.display()
                        ),
                        expression_subject(index),
                    );
                }
                let actual = self.check_expr(value);
                match target.ty {
                    ValueType::Known(Type::Array(element)) => {
                        self.require_assignable(&element, &actual, name, "E0308");
                    }
                    ValueType::Known(Type::Tuple(elements)) => {
                        // A tuple position has a fixed type, so the index must be a
                        // literal; `tuple_index_type` validates that and the bounds.
                        if let ValueType::Known(element) = tuple_index_type(&elements, index, self)
                        {
                            self.require_assignable(&element, &actual, name, "E0308");
                        }
                    }
                    ValueType::Known(Type::Readonly(inner))
                        if matches!(inner.as_ref(), Type::Array(_) | Type::Tuple(_)) =>
                    {
                        self.error(
                            "E2540",
                            format!("cannot assign through readonly `{name}`"),
                            Some(name),
                        );
                    }
                    other => self.error(
                        "E0608",
                        format!("cannot index into type `{}`", other.display()),
                        Some(name),
                    ),
                }
            }
            StmtKind::FieldAssign {
                object,
                field,
                op,
                value,
            } => {
                // A `const` binding is deeply immutable, so mutating a field
                // through it is rejected exactly like an indexed assignment —
                // except `guard.value` on a `MutexGuard<T>`: the guard is a
                // handle to a lock, not the protected value itself, so its
                // own `const`/`let` binding is orthogonal to whether the
                // value it guards may be mutated (the same way Rust's own
                // `MutexGuard` permits `*guard = x` regardless of whether the
                // guard binding itself is `mut`). This is also the shape the
                // roadmap's own example uses: `const guard = await m.lock();
                // guard.value += 1;`.
                if let Some(root) = crate::ast::place_root_ident(object) {
                    // `RwWriteGuard<T>.value` gets the same exemption as
                    // `MutexGuard<T>.value` above, for the same reason —
                    // but `RwReadGuard<T>.value` deliberately does NOT: a
                    // read guard's whole purpose is read-only access, so
                    // `field_is_readonly` rejects an assignment through it
                    // below regardless of this exemption.
                    let is_mutex_guard_value = field == "value"
                        && self.lookup(root).is_some_and(|sym| {
                            matches!(&sym.ty, ValueType::Known(ty) if is_mutex_guard_typed(ty) || is_rwlock_write_guard_typed(ty))
                        });
                    if !is_mutex_guard_value {
                        match self.lookup(root) {
                            None => {
                                self.error(
                                    "E0425",
                                    format!("cannot assign to undeclared identifier `{root}`"),
                                    Some(root),
                                );
                                self.check_expr(value);
                                return;
                            }
                            Some(sym) if !sym.mutable => {
                                self.error(
                                    "E0384",
                                    format!("cannot assign through immutable `{root}`"),
                                    Some(root),
                                );
                            }
                            _ => {}
                        }
                    }
                }

                let object_ty = self.check_expr(object);

                // The whole receiver is deeply readonly: no reachable field may
                // be mutated through it.
                if let ValueType::Known(Type::Readonly(_)) = &object_ty {
                    self.error(
                        "E2541",
                        format!("cannot assign to `{field}` through a readonly value"),
                        Some(field),
                    );
                    self.check_expr(value);
                    return;
                }

                // The field itself is declared `readonly` on its interface, so it
                // cannot be reassigned even when the receiver is mutable.
                if self.field_is_readonly(&object_ty, field) {
                    self.error(
                        "E2542",
                        format!("cannot assign to readonly property `{field}`"),
                        Some(field),
                    );
                    self.check_expr(value);
                    return;
                }

                // Ordinary field assignment: `check_field_on_value` resolves the
                // field type and reports an unknown field, then the value must be
                // assignable to it.
                let field_ty = self.check_field_on_value(object_ty.clone(), field);
                if let ValueType::Known(field_ty) = field_ty {
                    let actual = self.check_expr(value);
                    if matches!(op, crate::ast::AssignOp::Assign) {
                        self.require_assignable(&field_ty, &actual, field, "E0308");
                        self.require_integer_literal_fits(&field_ty, value);
                    } else {
                        self.check_compound_assignment(field, &field_ty, &actual, op);
                    }
                } else {
                    self.check_expr(value);
                }
                self.check_assigned_field_decorators(&object_ty, field, value);
            }
            StmtKind::Return(value) => {
                if self.in_finalizer() {
                    self.error(
                        "E0D02",
                        format!(
                            "`return` cannot appear inside a `{}` body",
                            self.active_finalizer_name().unwrap_or("defer")
                        ),
                        Some("return"),
                    );
                }
                let expected = self.expected_return.clone();
                match (expected, value) {
                    (None, _) => self.error(
                        "E0572",
                        "return statement outside a function".to_string(),
                        None,
                    ),
                    (Some(Type::Void), None) => {}
                    (Some(Type::Void), Some(expr)) => {
                        let actual = self.check_expr(expr);
                        if !matches!(actual, ValueType::Known(Type::Void) | ValueType::Error) {
                            self.error(
                                "E0069",
                                "a void function cannot return a value".to_string(),
                                None,
                            );
                        }
                    }
                    (Some(Type::Infer), Some(expr)) => {
                        let actual = self.check_expr(expr);
                        if let Some(returns) = self.inferred_returns.last_mut() {
                            returns.push(actual);
                        }
                    }
                    (Some(Type::Infer), None) => {
                        if let Some(returns) = self.inferred_returns.last_mut() {
                            returns.push(ValueType::Known(Type::Void));
                        }
                    }
                    (Some(Type::Result { success, error }), Some(expr)) => {
                        if let ExprKind::FnCall {
                            callee,
                            args,
                            type_args,
                        } = expr.kind()
                        {
                            if matches!(callee.as_str(), "Ok" | "Err") {
                                let target = if callee == "Ok" {
                                    success.as_ref()
                                } else {
                                    error.as_ref()
                                };
                                if callee == "Ok"
                                    && type_args.is_empty()
                                    && args.is_empty()
                                    && matches!(target, Type::Void)
                                {
                                    return;
                                }
                                if !type_args.is_empty() || args.len() != 1 {
                                    self.error(
                                        "E3070",
                                        format!("`{callee}` requires exactly one payload argument, except `Ok()` for `Result<void, E>`"),
                                        Some(callee),
                                    );
                                    return;
                                }
                                let actual = self.check_expr(&args[0]);
                                let actual_ty = value_type_to_type(&actual);
                                let exact = actual_ty.as_ref().is_some_and(|ty| {
                                    ty == target
                                        || matches!(
                                            (&actual, target),
                                            (ValueType::IntegerLiteral, Type::I32)
                                                | (ValueType::NegativeIntegerLiteral, Type::I32)
                                                | (ValueType::FloatLiteral, Type::F64)
                                        )
                                });
                                if !exact && !matches!(actual, ValueType::Error) {
                                    self.error(
                                        "E0308",
                                        format!("`{callee}` payload must have exactly type `{target}`, found `{}`", actual.display()),
                                        expression_subject(&args[0]),
                                    );
                                }
                                return;
                            }
                        }
                        let actual = self.check_expr(expr);
                        let actual_ty = value_type_to_type(&actual);
                        if let Some(Type::Result {
                            success: actual_success,
                            error: actual_error,
                        }) = actual_ty.as_ref()
                        {
                            if actual_success.as_ref() == success.as_ref()
                                && actual_error.as_ref() == error.as_ref()
                            {
                                return;
                            }
                        }
                        let success_match = actual_ty.as_ref().is_some_and(|ty| {
                            ty == success.as_ref()
                                || matches!(
                                    (&actual, success.as_ref()),
                                    (ValueType::IntegerLiteral, Type::I32)
                                        | (ValueType::NegativeIntegerLiteral, Type::I32)
                                        | (ValueType::FloatLiteral, Type::F64)
                                )
                        });
                        let error_match = actual_ty.as_ref().is_some_and(|ty| {
                            ty == error.as_ref()
                                || matches!(
                                    (&actual, error.as_ref()),
                                    (ValueType::IntegerLiteral, Type::I32)
                                        | (ValueType::NegativeIntegerLiteral, Type::I32)
                                        | (ValueType::FloatLiteral, Type::F64)
                                )
                        });
                        if !matches!(actual, ValueType::Error) {
                            let (code, constructor, payload) = if success_match && !error_match {
                                ("result-return-requires-ok", "Ok", success.as_ref())
                            } else if error_match && !success_match {
                                ("result-return-requires-err", "Err", error.as_ref())
                            } else if success_match && error_match {
                                self.error_at_with_help(
                                    "E3074",
                                    format!(
                                        "a `Result<{success}, {error}>` return must use `Ok(...)` or `Err(...)`; found `{}`",
                                        actual.display()
                                    ),
                                    expr.span,
                                    vec![
                                        format!("wrap this `{success}` value in `Ok(...)`"),
                                        format!("wrap this `{error}` value in `Err(...)`"),
                                    ],
                                );
                                return;
                            } else {
                                self.error(
                                    "E0308",
                                    format!(
                                        "return value `{}` does not exactly match success type `{}` or error type `{}`",
                                        actual.display(), success, error
                                    ),
                                    Some("return"),
                                );
                                return;
                            };
                            self.error_at_with_help(
                                code,
                                format!("a `Result<{success}, {error}>` return must use `{constructor}(...)`; found `{}`", actual.display()),
                                expr.span,
                                vec![format!("wrap this `{payload}` value in `{constructor}(...)`")],
                            );
                        }
                    }
                    (Some(Type::Result { success, error }), None)
                        if matches!(success.as_ref(), Type::Void) =>
                    {
                        self.error_at_with_help(
                            "E3075",
                            format!(
                                "a `Result<{success}, {error}>` return must use `Ok()` instead of a bare return"
                            ),
                            statement.span,
                            vec!["replace `return;` with `return Ok();`".to_string()],
                        );
                    }
                    (Some(expected), Some(expr)) => {
                        // Check against the declared return type so literals coerce
                        // to it (e.g. `return false` to a `false` literal member of
                        // a union), matching how variable annotations coerce.
                        let actual = self.check_expr_as(expr, &expected);
                        let code = if self.async_function_stack.last().copied().unwrap_or(false) {
                            "E3296"
                        } else {
                            "E0308"
                        };
                        self.span_stack.push(expr.span);
                        let direct_promise_payload = if code == "E3296" {
                            match &actual {
                                ValueType::Known(actual_ty) => promise_payload(actual_ty),
                                _ => None,
                            }
                        } else {
                            None
                        };
                        let assignable = self.is_assignable(&expected, &actual)
                            || direct_promise_payload.is_some_and(|payload| {
                                self.is_assignable(&expected, &ValueType::Known(payload.clone()))
                            });
                        if code == "E3296"
                            && !assignable
                            && (self.missing_object_field(&expected, &actual).is_some()
                                || self.excess_object_field(&expected, &actual).is_some())
                        {
                            // A literal missing or adding a field says which one,
                            // the same as a synchronous `return` does.
                            self.require_assignable(&expected, &actual, "return", code);
                        } else if code == "E3296" && !assignable {
                            let expected_subject = expected.to_string();
                            self.error(
                                code,
                                format!(
                                    "async return type mismatch: expected `{expected}`, found `{}`",
                                    actual.display()
                                ),
                                Some(&expected_subject),
                            );
                        } else {
                            if !assignable {
                                self.require_assignable(&expected, &actual, "return", code);
                            }
                        }
                        self.span_stack.pop();
                    }
                    (Some(expected), None) => {
                        // A bare `return;` in a function whose return type is
                        // optional yields the absent value — tyrus has no `null`
                        // literal, so this is how absence is produced explicitly.
                        if !matches!(transparent_type(&expected), Type::Optional(_)) {
                            let is_async =
                                self.async_function_stack.last().copied().unwrap_or(false);
                            let code = if is_async { "E3296" } else { "E0069" };
                            let message = if is_async {
                                format!(
                                    "async return type mismatch: expected `{expected}`, found `void`"
                                )
                            } else {
                                format!("expected return value of type `{expected}`")
                            };
                            let expected_subject = expected.to_string();
                            self.error(
                                code,
                                message,
                                is_async.then_some(expected_subject.as_str()),
                            );
                        }
                    }
                }
            }
            StmtKind::Break(value) => {
                if self.in_finalizer() {
                    self.error(
                        "E0D03",
                        format!(
                            "`break` cannot appear inside a `{}` body",
                            self.active_finalizer_name().unwrap_or("defer")
                        ),
                        Some("break"),
                    );
                }
                let value_type = value.as_ref().map(|value| self.check_expr(value));
                match self.control_stack.last() {
                    Some(ControlContext::LoopExpr { value_type: slot }) => {
                        if let Some((value_expr, value_ty)) =
                            value.as_ref().zip(value_type.as_ref())
                        {
                            let slot = slot.clone();
                            let slot_ty = slot.borrow().clone();
                            match slot_ty {
                                Some(expected) => {
                                    self.require_assignable(
                                        &expected,
                                        value_ty,
                                        "break value",
                                        "E0308",
                                    );
                                }
                                None => {
                                    // Resolve literal breaks the way an inferred
                                    // binding does (`break 10` widens to `i64`),
                                    // so the loop's value type is concrete.
                                    if let Some(ty) = infer_binding_type(value_expr, value_ty) {
                                        *slot.borrow_mut() = Some(ty);
                                    }
                                }
                            }
                        }
                    }
                    Some(ControlContext::Loop | ControlContext::Switch) => {
                        if value.is_some() {
                            self.error(
                                "E0571",
                                "`break` with a value can only be used inside a `loop` expression"
                                    .to_string(),
                                Some("break"),
                            );
                        }
                    }
                    // A `break` under a non-breakable branch would otherwise target
                    // an outer loop or switch, which is too surprising to accept.
                    Some(ControlContext::Branch(kind))
                        if self.control_stack.iter().any(|context| {
                            matches!(
                                context,
                                ControlContext::Loop
                                    | ControlContext::LoopExpr { .. }
                                    | ControlContext::Switch
                            )
                        }) =>
                    {
                        self.error(
                            "E0269",
                            format!(
                                "`break` inside a `{kind}` arm would exit the enclosing control structure, not the `{kind}`"
                            ),
                            Some("break"),
                        )
                    }
                    _ => self.error(
                        "E0268",
                        "`break` outside a loop or switch".to_string(),
                        Some("break"),
                    ),
                }
            }
            StmtKind::Continue => {
                if self.in_finalizer() {
                    self.error(
                        "E0D04",
                        format!(
                            "`continue` cannot appear inside a `{}` body",
                            self.active_finalizer_name().unwrap_or("defer")
                        ),
                        Some("continue"),
                    );
                }
                if !self.control_stack.iter().any(|context| {
                    matches!(
                        context,
                        ControlContext::Loop | ControlContext::LoopExpr { .. }
                    )
                }) {
                    self.error(
                        "E0268",
                        "`continue` outside a loop".to_string(),
                        Some("continue"),
                    );
                }
            }
            StmtKind::While { cond, body } => {
                self.invalidate_loop_mutations(body);
                let condition = self.check_expr(cond);
                if !is_optional_value(&condition) {
                    self.require_bool(&condition, "while condition");
                }
                self.control_stack.push(ControlContext::Loop);
                self.branch_depth += 1;
                self.check_block(body);
                self.branch_depth -= 1;
                self.control_stack.pop();
                self.check_busy_wait_loop(cond, body, statement.span);
            }
            StmtKind::DoWhile { body, cond } => {
                self.invalidate_loop_mutations(body);
                self.control_stack.push(ControlContext::Loop);
                self.branch_depth += 1;
                self.check_block(body);
                self.branch_depth -= 1;
                self.control_stack.pop();
                let condition = self.check_expr(cond);
                if !is_optional_value(&condition) {
                    self.require_bool(&condition, "do-while condition");
                }
                self.check_busy_wait_loop(cond, body, statement.span);
            }
            StmtKind::For {
                init,
                cond,
                update,
                body,
            } => {
                self.push_scope();
                self.invalidate_loop_mutations(body);
                // A counter written without an annotation (`let i = 0`) would
                // settle on `i32` and then fail to compare against the `usize`
                // that `length` yields. Read the bound's type off the condition
                // and start the counter there instead.
                self.for_index_hint = self.for_index_hint(init, cond);
                self.check_stmt(init);
                // Cleared unconditionally: an initializer that is not a
                // declaration never consumes the hint, and it must not survive
                // into the condition or the body.
                self.for_index_hint = None;
                let condition = self.check_expr(cond);
                if !is_optional_value(&condition) {
                    self.require_bool(&condition, "for condition");
                }
                self.check_stmt(update);
                self.control_stack.push(ControlContext::Loop);
                self.branch_depth += 1;
                self.check_block(body);
                self.branch_depth -= 1;
                self.control_stack.pop();
                self.pop_scope();
            }
            StmtKind::ForOf {
                mutable,
                name,
                iterable,
                body,
            } => {
                let iterable_ty = self.check_expr(iterable);
                // A mixed tuple has no single element to bind, and no contiguous
                // run for the lowering to walk. It is reported here with a reason
                // of its own, instead of falling through to the generic "requires
                // an array" message or, worse, reaching codegen.
                if let Some(elements) = tuple_positions(&iterable_ty) {
                    if matches!(tuple_sequence(elements), TupleSequence::Mixed { .. }) {
                        self.error(
                            "E0277",
                            format!(
                                "cannot iterate `{}`: its positions have different types",
                                iterable_ty.display()
                            ),
                            expression_subject(iterable),
                        );
                        return;
                    }
                }
                let element_ty = match &iterable_ty {
                    ValueType::Known(Type::Array(element)) => Some(element.as_ref().clone()),
                    // A tuple iterates its fixed positions, so only a uniform one
                    // has a single element to bind.
                    ValueType::Known(Type::Tuple(elements)) => match tuple_sequence(elements) {
                        TupleSequence::Uniform { element } => Some(element),
                        TupleSequence::Mixed { .. } | TupleSequence::Empty => None,
                    },
                    // Iterating a deeply readonly array or tuple yields readonly
                    // elements, keeping `readonly` transitive through `for...of`.
                    ValueType::Known(Type::Readonly(inner)) => match inner.as_ref() {
                        Type::Array(element) => Some(deep_readonly(element.as_ref().clone())),
                        Type::Tuple(elements) => match tuple_sequence(elements) {
                            TupleSequence::Uniform { element } => Some(deep_readonly(element)),
                            TupleSequence::Mixed { .. } | TupleSequence::Empty => None,
                        },
                        _ => None,
                    },
                    ValueType::Array(values) => infer_array_element_type(values),
                    // A `Set<T>` iterates its values; a `Map<K, V>` iterates its
                    // `[K, V]` entries (matching JavaScript).
                    ValueType::Known(Type::Set(element))
                    | ValueType::Known(Type::BinaryHeap(element))
                    | ValueType::Known(Type::BinomialHeap(element))
                    | ValueType::Known(Type::UnionFind(element))
                    | ValueType::Known(Type::Counter(element))
                    | ValueType::Known(Type::Deque(element)) => Some(element.as_ref().clone()),
                    ValueType::Known(Type::Map(key, value)) => Some(Type::Tuple(vec![
                        key.as_ref().clone(),
                        value.as_ref().clone(),
                    ])),
                    // A `Range<T>` iterates its numeric values.
                    ValueType::Known(Type::Range(element)) => Some(element.as_ref().clone()),
                    ValueType::Error | ValueType::Unknown => Some(Type::Unknown),
                    _ => None,
                };

                let Some(element_ty) = element_ty else {
                    self.error(
                        "E0308",
                        format!(
                            "for...of requires an array, tuple, set, map or Range, found `{}`",
                            iterable_ty.display()
                        ),
                        expression_subject(iterable),
                    );
                    return;
                };

                self.invalidate_loop_mutations(body);
                self.push_scope();
                self.declare(
                    name,
                    Symbol {
                        ty: ValueType::known(&element_ty),
                        mutable: *mutable,
                        kind: SymbolKind::Variable,
                        used: false,
                        array_len: None,
                    },
                );
                self.control_stack.push(ControlContext::Loop);
                self.branch_depth += 1;
                self.check_block(body);
                self.branch_depth -= 1;
                self.control_stack.pop();
                self.pop_scope();
            }
            StmtKind::ForIn { name, object, body } => {
                let obj_ty = self.check_expr(object);
                let has_fields = match &obj_ty {
                    ValueType::Known(Type::Named(n)) => self.interfaces.contains_key(n.as_str()),
                    ValueType::Known(Type::Object(_)) => true,
                    _ => false,
                };
                if !has_fields {
                    self.error(
                        "E0308",
                        format!(
                            "for...in requires an object type, found `{}`",
                            obj_ty.display()
                        ),
                        expression_subject(object),
                    );
                    return;
                }
                self.invalidate_loop_mutations(body);
                self.push_scope();
                self.declare(
                    name,
                    Symbol {
                        ty: ValueType::Known(Type::Str),
                        mutable: false,
                        kind: SymbolKind::Variable,
                        used: false,
                        array_len: None,
                    },
                );
                self.control_stack.push(ControlContext::Loop);
                self.branch_depth += 1;
                self.check_block(body);
                self.branch_depth -= 1;
                self.control_stack.pop();
                self.pop_scope();
            }
            StmtKind::Expr(expr) => {
                // A logical expression statement (`cond && effect();`) runs the
                // right side for its short-circuit side effect, so — unlike the
                // expression form — the right operand need not be boolean.
                if self.check_panic_statement(expr) {
                } else if let Expr {
                    kind:
                        ExprKind::BinOp {
                            op: op @ (BinOp::And | BinOp::Or),
                            left,
                            right,
                        },
                    ..
                } = expr
                {
                    let left_ty = self.check_expr(left);
                    if !is_optional_value(&left_ty) {
                        self.require_bool(&left_ty, "left logical operand");
                    }
                    let narrow = null_narrowing(left);
                    self.check_expr_narrowed(right, narrow.as_ref(), matches!(op, BinOp::And));
                } else {
                    let value = self.check_expr(expr);
                    if matches!(value, ValueType::Known(ref ty) if promise_payload(ty).is_some()) {
                        self.error_at(
                            "E3005",
                            "unused `Promise<T>` may let asynchronous work outlive the program boundary"
                                .to_string(),
                            expr.span,
                        );
                    }
                    // A discarded `JoinHandle<T>` has the same failure shape as
                    // a discarded `Promise<T>`, plus one more: the caller also
                    // loses the only way to observe whether the spawned task
                    // panicked or its Promise rejected, since that only
                    // surfaces through `handle.join()`.
                    if matches!(value, ValueType::Known(ref ty) if join_handle_payload(ty).is_some())
                    {
                        self.error_at(
                            "E3005",
                            "unused `JoinHandle<T>` may let asynchronous work outlive the program boundary, and its result or rejection will never be observed"
                                .to_string(),
                            expr.span,
                        );
                    }
                }
            }
            StmtKind::Switch {
                expr,
                cases,
                default,
                ..
            } => {
                let _expr_ty = self.check_expr(expr);
                self.branch_depth += 1;
                self.control_stack.push(ControlContext::Switch);
                for case in cases {
                    let _ = self.check_expr(&case.value);
                    self.check_block(&case.body);
                }
                if let Some(default_body) = default {
                    self.check_block(default_body);
                }
                self.control_stack.pop();
                self.branch_depth -= 1;
            }
            StmtKind::Match {
                expr,
                arms,
                default,
            } => {
                let expr_ty = self.check_expr(expr);
                if self.check_match_exhaustiveness(&expr_ty, arms, default.is_some())
                    && !statement.span.is_dummy()
                {
                    self.exhaustive_matches.insert(statement.span);
                }
                self.branch_depth += 1;
                self.control_stack.push(ControlContext::Branch("match"));
                for (i, arm) in arms.iter().enumerate() {
                    self.push_scope();
                    self.check_match_pattern_support(&arm.pattern, &expr_ty, arm.pattern_span);
                    self.declare_match_bindings(&arm.pattern, &expr_ty, i);
                    if let Some(guard) = &arm.guard {
                        let guard_ty = self.check_expr(guard);
                        self.require_assignable(&Type::Bool, &guard_ty, "match guard", "E0308");
                    }
                    for stmt in &arm.body {
                        self.check_stmt(stmt);
                    }
                    self.pop_scope();
                }
                if let Some(default_body) = default {
                    self.check_block(default_body);
                }
                self.control_stack.pop();
                self.branch_depth -= 1;
            }
            StmtKind::Throw(expr) => {
                if self.in_finalizer() {
                    self.error_at_with_help(
                        "E0D08",
                        format!(
                            "`throw` is not allowed inside a `{}` finalizer",
                            self.active_finalizer_name().unwrap_or("defer")
                        ),
                        statement.span,
                        vec![
                            "handle the cleanup failure before the finalizer completes".to_string()
                        ],
                    );
                }
                let actual = self.check_expr(expr);
                // A thrown value carries its type, and a `catch` that does not
                // name it passes it on: any `catch` of this function that
                // accepts it handles it, and so does a `throws` clause that
                // declares it. With neither, the value is compared with the
                // innermost `catch`, which is where a reader looks first.
                let open_catches = self.try_catch_type.clone();
                let thrown_is_error =
                    matches!(&actual, ValueType::Known(actual) if self.type_extends_error(actual));
                let accepting = open_catches
                    .iter()
                    .rev()
                    .find(|expected| {
                        (thrown_is_error
                            && matches!(expected, Type::Named(name) if name == "Error"))
                            || self.is_assignable(expected, &actual)
                    })
                    .cloned();
                let propagated = matches!(&actual, ValueType::Known(actual) if self
                    .current_throws
                    .last()
                    .is_some_and(|types| types.contains(actual)));
                if let ValueType::Known(thrown) = &actual {
                    if accepting.is_some() || propagated {
                        let catching_try = open_catches.iter().rposition(|expected| {
                            (thrown_is_error
                                && matches!(expected, Type::Named(name) if name == "Error"))
                                || self.is_assignable(expected, &actual)
                        });
                        self.refuse_throw_past_awaiting_finally(
                            thrown,
                            "`throw`",
                            statement.span,
                            catching_try,
                        );
                    }
                }
                if let Some(expected) = accepting {
                    if !thrown_is_error {
                        self.require_assignable(&expected, &actual, "throw", "E0308");
                    }
                } else if let Some(expected) = open_catches.last().cloned() {
                    if !propagated {
                        self.require_assignable(&expected, &actual, "throw", "E0308");
                    }
                } else if let ValueType::Known(actual) = &actual {
                    if !propagated {
                        self.error(
                            "E3011",
                            format!("thrown error `{actual}` must be caught or declared with `throws {actual}`"),
                            expression_subject(expr),
                        );
                    }
                }
            }
            StmtKind::Defer {
                kind,
                keyword_span,
                body,
            } => {
                if self.async_function_stack.last() == Some(&true) {
                    self.error_at_with_help(
                        "E0D09",
                        "`defer` and `errdefer` are not supported inside async functions yet"
                            .to_string(),
                        *keyword_span,
                        vec!["perform cleanup in an explicit async control-flow path".to_string()],
                    );
                }
                if matches!(kind, DeferKind::OnError)
                    && !matches!(
                        self.expected_return.as_ref(),
                        Some(Type::Result { .. }) | Some(Type::Optional(_))
                    )
                {
                    self.error_at_with_help(
                        "E0D01",
                        "`errdefer` requires a function or closure with a fallible return type"
                            .to_string(),
                        *keyword_span,
                        vec!["use `errdefer` only in a function or closure that returns `Result<T, E>` or `T?`".to_string()],
                    );
                }
                if let Some(await_span) = first_await_in_block(body) {
                    self.error_at_with_help(
                        "E0D05",
                        "`await` is not supported inside a `defer` or `errdefer` body".to_string(),
                        await_span,
                        vec![
                            "move the awaited operation before registering the finalizer"
                                .to_string(),
                        ],
                    );
                }
                let captures = closure_capture_names(&[], body);
                self.register_finalizer(*kind, *keyword_span, captures.clone());
                self.finalizer_contexts.push(FinalizerContext {
                    kind: *kind,
                    keyword_span: *keyword_span,
                    captures,
                });
                self.check_block(body);
                self.finalizer_contexts.pop();
            }
            StmtKind::TryCatch {
                try_body,
                catch_binding,
                catch_type,
                catch_type_span,
                catch_body,
                finally_body,
            } => {
                self.branch_depth += 1;
                // The annotation names the type the handler binds, and until
                // now nothing checked it: an unimported `HttpError` reached the
                // body unreported and failed later as "no field `code`", which
                // pointed at the use rather than at the name that was missing.
                self.check_type_name(catch_type, *catch_type_span);
                self.try_catch_type.push(catch_type.clone());
                self.try_body_suspends
                    .push(first_await_in_block(try_body).is_some());
                // A suspending `try` gets a jump target for its synchronous
                // stretches, so a throw there reaches the handler. That target
                // is a jump inside one poll call, and a `catch` that awaits has
                // to resume on a later one, which no jump can reach: that is
                // the case still refused below.
                self.try_catch_suspends
                    .push(first_await_in_block(catch_body).is_some());
                self.try_finally_suspends.push(
                    finally_body
                        .as_ref()
                        .is_some_and(|body| first_await_in_block(body).is_some()),
                );
                self.check_block(try_body);
                self.try_finally_suspends.pop();
                self.try_catch_suspends.pop();
                self.try_body_suspends.pop();
                self.try_catch_type.pop();

                self.push_scope();
                self.declare(
                    catch_binding,
                    Symbol {
                        ty: ValueType::Known(catch_type.clone()),
                        mutable: false,
                        kind: SymbolKind::Variable,
                        used: false,
                        array_len: None,
                    },
                );
                let binds_error = matches!(catch_type, Type::Named(name) if name == "Error");
                if binds_error {
                    self.error_catch_bindings
                        .push((catch_binding.clone(), self.fn_depth));
                }
                for stmt in catch_body {
                    self.check_stmt(stmt);
                }
                if binds_error {
                    self.error_catch_bindings.pop();
                }
                self.pop_scope();

                if let Some(finally_stmts) = finally_body {
                    self.check_block(finally_stmts);
                }
                self.branch_depth -= 1;
            }
        }
    }

    /// Reports coverage problems, and answers whether the arms leave nothing
    /// uncovered — which the return-path analysis needs and cannot work out.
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

    fn check_block(&mut self, statements: &[Stmt]) {
        self.push_scope();
        for statement in statements {
            self.check_stmt(statement);
        }
        self.pop_scope();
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

    fn check_expr(&mut self, expr: &Expr) -> ValueType {
        self.check_expr_with_expected(expr, None)
    }

    fn check_expr_as(&mut self, expr: &Expr, expected: &Type) -> ValueType {
        // Resolve an alias name (e.g. `Keys = keyof T` → a literal union) so a
        // literal expression can be matched against the literal type it names.
        let resolved = match expected {
            Type::Named(name) => self
                .type_aliases
                .get(name)
                .cloned()
                .unwrap_or_else(|| expected.clone()),
            _ => expected.clone(),
        };
        // A function that throws is refused where the function type it is used
        // as does not declare what it throws: whoever calls a value of that type
        // is never told to handle it.
        if matches!(
            transparent_type(&resolved),
            Type::Function { .. } | Type::GenericFunction { .. }
        ) {
            let declared = match &resolved {
                Type::Throws { effects, .. } => effects.clone(),
                _ => Vec::new(),
            };
            let undeclared = self
                .expression_function_effects(expr)
                .into_iter()
                .filter(|effect| !declared.contains(effect))
                .map(|effect| effect.to_string())
                .collect::<Vec<_>>();
            if !undeclared.is_empty() {
                let undeclared = undeclared.join(" | ");
                let shown = transparent_type(&resolved).to_string();
                self.error_at_with_help(
                    "E3298",
                    format!(
                        "a function that throws `{undeclared}` cannot be used as `{shown}`, which does not declare it"
                    ),
                    expr.span,
                    vec![format!(
                        "write the type as `{shown} throws {undeclared}` and handle the call where it is made"
                    )],
                );
            }
        }
        // Hooked on the expected type rather than on the `cors(...)` call site so
        // that `const cors: CorsOptions = { ... }` is checked too: the example
        // that names the value is the one a program is most likely to copy.
        // Through the `?`: `fetch`'s options parameter is `FetchOptions?`, and
        // without looking past it the literal is compared to an optional and
        // the named branch below never runs.
        let resolved_named = match transparent_type(&resolved) {
            Type::Optional(inner) => (**inner).clone(),
            other => other.clone(),
        };
        if let (Type::Named(name), ExprKind::ObjectLit(fields)) = (&resolved_named, expr.kind()) {
            if name == "CorsOptions" {
                self.check_http_cors_literals(fields);
            }
            // Hooked on the expected type rather than on the call, so it
            // reaches `fetch(url, { method })` and `fetch.post(url, { method })`
            // alike. Worth its own message because a reader arriving from the
            // web `fetch` will write it, and the generic "unknown property"
            // would leave them looking for a spelling rather than a verb.
            if name == "FetchOptions" {
                if let Some((_, value)) = fields.iter().find(|(field, _)| field == "method") {
                    self.error_at_with_help(
                        "E3295",
                        "`method` is not a `fetch` option; the verb is what names it".to_string(),
                        value.span,
                        vec![
                            "write `fetch.post(url, ...)`, `fetch.put(url, ...)` and so on; a plain `fetch(url, ...)` sends `GET`".to_string(),
                        ],
                    );
                }
            }
        }
        // A `char` is written as a string literal of exactly one Unicode scalar
        // value: `const letter: char = 'A';`. The annotation is what makes it a
        // `char` — the quotes carry no meaning, so `"A"` reads the same. A
        // literal of any other length is not a character.
        if matches!(transparent_type(&resolved), Type::Char) {
            if let ExprKind::StrLit(text) = expr.kind() {
                let mut characters = text.chars();
                return match (characters.next(), characters.next()) {
                    (Some(_), None) => ValueType::Known(Type::Char),
                    _ => {
                        self.error_at(
                            "E0708",
                            format!(
                                "a `char` holds exactly one character, but `{text}` has {}",
                                text.chars().count()
                            ),
                            expr.span,
                        );
                        ValueType::Error
                    }
                };
            }
        }
        if let Type::Lit(expected_lit) = transparent_type(&resolved) {
            if literal_expr_matches(expected_lit, expr) {
                return ValueType::Known(resolved.clone());
            }
        }
        // An array literal whose elements are each a member of the expected
        // element union is an array of that union. Without pushing the
        // annotation down, the elements unify on their own to `string` and
        // `const arr: Status[] = ["active", "pending"]` was rejected — valid
        // TypeScript, and the natural way to write a table of states.
        if let Type::Array(element) = transparent_type(&resolved) {
            if matches!(transparent_type(element), Type::Union(_)) {
                if let ExprKind::ArrayLit(values) = expr.kind() {
                    if !values
                        .iter()
                        .any(|value| matches!(value.kind(), ExprKind::Spread(_)))
                    {
                        let element = element.as_ref().clone();
                        for value in values {
                            let value_ty = self.check_expr_as(value, &element);
                            self.require_assignable(
                                &element,
                                &value_ty,
                                expression_subject(value).unwrap_or("array element"),
                                "E0308",
                            );
                        }
                        return ValueType::Known(resolved.clone());
                    }
                }
            }
        }
        // A ternary whose branches are each a member of the expected union is
        // that union. Without pushing the annotation down, the two branches
        // unify on their own to `string` — a type no literal union accepts —
        // and `const s: Status = flag ? "active" : "pending"` was rejected even
        // though each branch names a variant.
        //
        // Checking the branches against the annotation also moves the
        // diagnostic to where the cause is: a bad branch is now reported on
        // that branch, not on the binding it was being assigned to.
        if matches!(transparent_type(&resolved), Type::Union(_)) {
            if let ExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } = expr.kind()
            {
                let condition = self.check_expr(cond);
                if !is_optional_value(&condition) {
                    self.require_bool(&condition, "ternary condition");
                }
                for branch in [then_expr, else_expr] {
                    let branch_ty = self.check_expr_as(branch, &resolved);
                    self.require_assignable(
                        &resolved,
                        &branch_ty,
                        expression_subject(branch).unwrap_or("ternary branch"),
                        "E0308",
                    );
                }
                return ValueType::Known(resolved.clone());
            }
        }
        // A literal expression matching a member of a literal union is typed as
        // the union, so `const c: "a" | "b" = "a"` (and `keyof T` results) assign.
        if let Type::Union(variants) = transparent_type(&resolved) {
            if variants
                .iter()
                .any(|variant| matches!(variant, Type::Lit(lit) if literal_expr_matches(lit, expr)))
            {
                return ValueType::Known(resolved.clone());
            }
        }
        // An object literal checked against a dynamic map types each value
        // against the map's value type; the keys become dynamic string keys.
        if let (
            Type::Map(_, value_ty),
            Expr {
                kind: ExprKind::ObjectLit(fields),
                ..
            },
        ) = (transparent_type(&resolved), expr)
        {
            let value_ty = value_ty.as_ref().clone();
            for (_, value) in fields {
                let actual = self.check_expr_as(value, &value_ty);
                self.require_assignable(&value_ty, &actual, "value", "E0308");
            }
            return ValueType::Known(resolved.clone());
        }
        self.check_expr_with_expected(expr, Some(expected))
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

    fn check_expr_with_expected(&mut self, expr: &Expr, expected: Option<&Type>) -> ValueType {
        if let Some(expected_ty) = expected {
            if let Some(parsed) = self.check_parse_builtin_at_width(expr, expected_ty) {
                return parsed;
            }
        }
        // A fixed-length array literal checked against a tuple type is typed
        // positionally: each element is checked against the matching tuple slot
        // (recursing into nested tuples and propagating mismatches), so hover
        // and inference report `[i32, string]` instead of `integer literal[]`.
        if let (
            Expr {
                kind: ExprKind::ArrayLit(values),
                ..
            },
            Some(expected_ty),
        ) = (expr, expected)
        {
            if let Type::Tuple(positions) = transparent_type(expected_ty) {
                if positions.len() == values.len()
                    && !values
                        .iter()
                        .any(|value| matches!(value.kind(), ExprKind::Spread(_)))
                {
                    let positions = positions.clone();
                    let element_types = values
                        .iter()
                        .zip(positions.iter())
                        .map(|(value, position)| {
                            let actual = self.check_expr_as(value, position);
                            value_type_to_type(&actual).unwrap_or_else(|| position.clone())
                        })
                        .collect();
                    let ty = ValueType::Known(Type::Tuple(element_types));
                    let ordinal = self.expressions.len() as u32;
                    self.expressions.push(InferredExpression {
                        ordinal,
                        ty: ty.display(),
                    });
                    return ty;
                }
            }
        }
        // An object literal assigned to an interface must pass that interface's
        // field contexts down to its values. This preserves string literal
        // unions inside nested arrays: without it, `{ methods: ["GET"] }`
        // inferred `methods` as `string[]` before the `CorsOptions` contract
        // could check its element literals.
        if let (
            Expr {
                kind: ExprKind::ObjectLit(values),
                ..
            },
            Some(expected_ty),
        ) = (expr, expected)
        {
            if let Some(expected_fields) = self.decorated_object_fields(expected_ty) {
                let mut fields = Vec::with_capacity(values.len());
                for (name, value) in values {
                    let actual = if let Some(field) =
                        expected_fields.iter().find(|field| field.name == *name)
                    {
                        self.check_expr_as(value, &field.ty)
                    } else {
                        self.check_object_field_expr(value)
                    };
                    fields.push((name.clone(), actual));
                }
                let ty = ValueType::Object(fields);
                self.validate_object_literal_decorators(expected_ty, values);
                self.expressions.push(InferredExpression {
                    ordinal: self.expressions.len() as u32,
                    ty: ty.display(),
                });
                return ty;
            }
        }
        let ty = if let ExprKind::ArrowFn {
            is_async,
            type_params,
            params,
            ret_type,
            throws,
            body,
        } = expr.kind()
        {
            self.check_arrow(
                type_params,
                params,
                ret_type,
                throws,
                body,
                expected,
                *is_async,
                expr.span,
            )
        } else {
            self.check_expr_inner(expr, expected)
        };
        if let (
            Expr {
                kind: ExprKind::ObjectLit(fields),
                ..
            },
            Some(expected_ty),
        ) = (expr, expected)
        {
            self.validate_object_literal_decorators(expected_ty, fields);
        }
        let ordinal = self.expressions.len() as u32;
        // An integer literal checked against an integer type reports *that*
        // type to the editor instead of the pending "integer literal" kind:
        // the expected type is what the binding actually gets, so a hover or
        // an inlay hint reading `integer literal` would be noise. Only the
        // recorded string changes here — the value type returned to the rest
        // of the checker is untouched. Same motivation as the tuple case
        // above, which types positionally so hover reads `[i32, string]`
        // rather than `integer literal[]`.
        let recorded = match (&ty, expected) {
            (ValueType::IntegerLiteral, Some(expected_ty))
                if is_integer_type(transparent_type(expected_ty)) =>
            {
                transparent_type(expected_ty).to_string()
            }
            _ => ty.display(),
        };
        self.expressions.push(InferredExpression {
            ordinal,
            ty: recorded,
        });
        ty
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
        // useful — the write lands in the environment and nothing outside can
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
                // nothing — not on the closure, and not on some later mention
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

    fn check_expr_inner(&mut self, expr: &Expr, expected: Option<&Type>) -> ValueType {
        self.span_stack.push(expr.span);
        let result = self.check_expr_kind(expr, expected);
        self.span_stack.pop();
        result
    }

    /// `expected` is the type the surrounding context requires, when it has
    /// one — the annotation on a binding, a parameter type, a return type. It
    /// is only consulted by the arms that cannot type themselves without it;
    /// everything else types bottom-up and is checked against the context by
    /// the caller.
    fn check_expr_kind(&mut self, expr: &Expr, expected: Option<&Type>) -> ValueType {
        // `styleText(...)` and `styleText.a.b(...)` are recognized by shape and
        // always produce a `string`; intercept before the generic call paths.
        if let Some(styled) = self.check_style_text(expr) {
            return styled;
        }
        // `figlet(text, "font"?)` is likewise recognized by shape.
        if let Some(rendered) = self.check_figlet(expr) {
            return rendered;
        }
        match expr.kind() {
            // Calling the result of an expression. The callee has to be a
            // function value; there is no name to look a signature up by, so
            // its type is the whole contract.
            ExprKind::CallValue {
                callee,
                type_args,
                args,
            } => {
                if !type_args.is_empty() {
                    self.error(
                        "E0308",
                        "explicit type arguments are only supported when calling a named function"
                            .to_string(),
                        None,
                    );
                }
                let callee_ty = self.check_expr(callee);
                let (params, ret) = match value_type_to_type(&callee_ty) {
                    Some(Type::Function { params, ret }) => (params, *ret),
                    Some(other) => {
                        for arg in args {
                            self.check_expr(arg);
                        }
                        if !matches!(other, Type::Unknown) {
                            self.error_at(
                                "E0618",
                                format!("this expression is not callable: it has type `{other}`"),
                                callee.span,
                            );
                        }
                        return ValueType::Error;
                    }
                    None => {
                        for arg in args {
                            self.check_expr(arg);
                        }
                        return ValueType::Error;
                    }
                };
                if args.len() != params.len() {
                    self.error(
                        "E0061",
                        format!(
                            "this call expects {} argument(s), but {} were provided",
                            params.len(),
                            args.len()
                        ),
                        None,
                    );
                }
                for (arg, param) in args.iter().zip(params.iter()) {
                    let actual = self.check_expr_as(arg, param);
                    self.require_assignable(param, &actual, "call", "E0308");
                }
                for arg in args.iter().skip(params.len()) {
                    self.check_expr(arg);
                }
                ValueType::Known(self.resolve_type_annotation(&ret))
            }
            ExprKind::StrLit(_) | ExprKind::TemplateLit(_) => {
                if let ExprKind::TemplateLit(parts) = expr.kind() {
                    for part in parts {
                        if let TemplatePart::Expr(expr, spec) = part {
                            let ty = self.check_expr(expr);
                            if let Some(spec) = spec {
                                let matches_spec = matches!(&ty, ValueType::Known(known) if match spec {
                                    FormatSpec::FixedPoint(_) => is_float_type(transparent_type(known)),
                                    FormatSpec::ZeroPadded(_) => is_integer_type(transparent_type(known)),
                                });
                                if !matches_spec {
                                    let kind = match spec {
                                        FormatSpec::FixedPoint(_) => "a float",
                                        FormatSpec::ZeroPadded(_) => "an integer",
                                    };
                                    self.error(
                                        "E0717",
                                        format!(
                                            "format specifier `:{}` requires {kind}, found `{}`",
                                            spec.as_written(),
                                            ty.display()
                                        ),
                                        expression_subject(expr),
                                    );
                                }
                            } else if !is_template_value(&ty) {
                                self.error(
                                    "E0277",
                                    format!(
                                        "type `{}` cannot be interpolated into a string",
                                        ty.display()
                                    ),
                                    expression_subject(expr),
                                );
                            }
                        }
                    }
                }
                ValueType::Known(Type::Str)
            }
            ExprKind::RegexLit { flags, .. } => {
                if let Err(message) = regex_runtime_pattern_with_context("", flags, "Regex") {
                    self.error("E0309", message, None);
                }
                ValueType::Known(Type::Regex)
            }
            ExprKind::NewSet { ty, initial } => {
                self.check_new_set(ty.as_ref(), initial.as_deref(), expected)
            }
            ExprKind::NewMap {
                key,
                value,
                initial,
            } => self.check_new_map(key.as_ref(), value.as_ref(), initial.as_deref(), expected),
            ExprKind::IntLit(value) if *value < 0 => ValueType::NegativeIntegerLiteral,
            ExprKind::IntLit(_) => ValueType::IntegerLiteral,
            ExprKind::UIntLit(_) => ValueType::UnsignedIntegerLiteral,
            ExprKind::FloatLit(_) => ValueType::FloatLiteral,
            ExprKind::DecimalLit(_) => ValueType::Known(Type::Decimal),
            ExprKind::BoolLit(_) => ValueType::Known(Type::Bool),
            ExprKind::Null => {
                self.error(
                    "E3080",
                    "`null` is not a value in tyrus; use `T?` for nullable types and omit optional values instead".to_string(),
                    Some("null"),
                );
                ValueType::Error
            }
            ExprKind::None => ValueType::Null,
            ExprKind::ObjectLit(fields) => ValueType::Object(
                fields
                    .iter()
                    .map(|(name, value)| (name.clone(), self.check_object_field_expr(value)))
                    .collect(),
            ),
            ExprKind::ObjectUpdate { base, fields } => {
                let base_ty = self.check_expr(base);
                let Some(mut object_fields) = self.resolve_value_object_fields(&base_ty) else {
                    self.error(
                        "E0308",
                        format!(
                            "object update requires an object, found `{}`",
                            base_ty.display()
                        ),
                        expression_subject(base),
                    );
                    for (_, value) in fields {
                        self.check_expr(value);
                    }
                    return ValueType::Error;
                };

                for (name, value) in fields {
                    let Some(index) = object_fields
                        .iter()
                        .position(|(candidate, _)| candidate == name)
                    else {
                        self.error(
                            "E0609",
                            format!("no field `{name}` in object update"),
                            Some(name),
                        );
                        self.check_expr(value);
                        continue;
                    };
                    let actual = self.check_expr(value);
                    let expected = value_type_to_type(&object_fields[index].1);
                    if let Some(expected) = expected {
                        self.require_assignable(&expected, &actual, name, "E0308");
                        self.require_integer_literal_fits(&expected, value);
                    }
                    object_fields[index].1 = actual;
                }

                if let ValueType::Known(base_type) = &base_ty {
                    self.validate_object_literal_decorators(base_type, fields);
                }

                match base_ty {
                    ValueType::Known(_) => base_ty,
                    _ => ValueType::Object(object_fields),
                }
            }
            ExprKind::ArrayLit(values) => {
                let mut element_types = vec![];
                for value in values {
                    match value.kind() {
                        ExprKind::Spread(inner) => {
                            let inner_ty = self.check_expr(inner);
                            let spread_elem = match &inner_ty {
                                ValueType::Array(elems) if !elems.is_empty() => elems[0].clone(),
                                ValueType::Array(_) => ValueType::Unknown,
                                _ => {
                                    if let Some(Type::Array(elem_ty)) =
                                        transparent_value_type(&inner_ty)
                                    {
                                        ValueType::Known(*elem_ty.clone())
                                    } else if matches!(inner_ty, ValueType::Unknown) {
                                        ValueType::Unknown
                                    } else {
                                        self.error(
                                            "E0308",
                                            format!(
                                                "Spread requires an array, found `{}`",
                                                inner_ty.display()
                                            ),
                                            expression_subject(inner),
                                        );
                                        ValueType::Known(Type::I64)
                                    }
                                }
                            };
                            element_types.push(spread_elem);
                        }
                        _ => {
                            element_types.push(self.check_expr(value));
                        }
                    }
                }
                ValueType::Array(element_types)
            }
            ExprKind::ArrayRepeat { value, count } => {
                // A repeated literal has a statically materialized backing
                // store. Bound its cardinality before code generation so a
                // malformed source cannot make the compiler construct an
                // impractically large IR module or allocation.
                match integer_constant_value(count) {
                    None => {
                        self.error(
                            "E0308",
                            "Array repeat count must be a constant integer".to_string(),
                            expression_subject(count),
                        );
                    }
                    Some(Err(())) => {
                        self.error(
                            "E0308",
                            "Array repeat count overflows".to_string(),
                            expression_subject(count),
                        );
                    }
                    Some(Ok(value)) if !(1..=MAX_ARRAY_REPEAT_COUNT as i128).contains(&value) => {
                        self.error(
                            "E0308",
                            format!(
                                "Array repeat count must be between 1 and {MAX_ARRAY_REPEAT_COUNT}"
                            ),
                            expression_subject(count),
                        );
                    }
                    Some(Ok(_)) => {}
                }
                let element_type = self.check_expr(value);
                // Return array with single element type (inference will fill the rest)
                ValueType::Array(vec![element_type])
            }
            ExprKind::Ident(name) => self.read_symbol(name),
            ExprKind::FieldAccess { object, field } => {
                // `process` is the compiler-provided environment namespace
                // unless a user declaration shadows it.
                if matches!(object.as_ref().kind(), ExprKind::Ident(name) if name == "process")
                    && !self.has_symbol("process")
                {
                    // The process arguments, as `string[]`. Index 0 is the
                    // program's own path, so the user's arguments start at 1.
                    if field == "argv" {
                        return ValueType::Known(Type::Array(Box::new(Type::Str)));
                    }
                    if field == "pid" || field == "ppid" {
                        return ValueType::Known(Type::U32);
                    }
                    if field != "env" {
                        self.error(
                            "E3145",
                            format!("`process` has no member `{field}`; only `process.env`, `process.argv`, `process.pid`, and `process.ppid` are available"),
                            Some(field),
                        );
                        return ValueType::Error;
                    }
                    return match &self.env_fields {
                        Some(fields) => ValueType::Known(Type::Object(fields.clone())),
                        None => {
                            self.error(
                                "E3140",
                                "`process.env` requires an env file configured in tyrus.json under `security.envFile`"
                                    .to_string(),
                                None,
                            );
                            ValueType::Error
                        }
                    };
                }
                if self.is_process_env(object) {
                    let object_ty = self.check_expr(object);
                    if let ValueType::Known(Type::Object(fields)) = &object_ty {
                        if let Some(field_ty) = fields
                            .iter()
                            .find(|candidate| candidate.name == *field)
                            .map(field_value_type)
                        {
                            return ValueType::Known(field_ty);
                        }
                        self.error(
                            "E3141",
                            format!(
                                "environment variable `{field}` is not declared in the env file"
                            ),
                            Some(field),
                        );
                    }
                    return ValueType::Error;
                }
                if let ExprKind::Ident(type_name) = object.as_ref().kind() {
                    if let Some(ty) = numeric_constant_type(type_name, field) {
                        return ValueType::Known(ty);
                    }
                    if matches!(type_name.as_str(), "isize" | "usize")
                        && matches!(field.as_str(), "MIN" | "MAX")
                    {
                        self.error(
                            "E0707",
                            format!(
                                "`{type_name}` has no `{field}`: it is as wide as a pointer on the machine the program is built for, so its bounds are not fixed by the language"
                            ),
                            Some(type_name),
                        );
                        return ValueType::Error;
                    }
                    // Enum member access: `Status.Success` has the enum's type.
                    if self.enums.get(type_name).is_some_and(|enum_info| {
                        enum_info.members.iter().any(|(member, _)| member == field)
                    }) {
                        self.mark_used(type_name);
                        return ValueType::Known(Type::Named(type_name.clone()));
                    }
                    if self.enums.contains_key(type_name) {
                        self.error(
                            "E0609",
                            format!("no member `{field}` on enum `{type_name}`"),
                            Some(field),
                        );
                        return ValueType::Error;
                    }
                }
                let object_ty = self.check_expr(object);
                let field_ty = self.check_field_on_value(object_ty, field);
                // A condition that proved this exact path present makes the
                // value here the payload rather than the optional wrapping it.
                match (&field_ty, expression_path(expr)) {
                    (ValueType::Known(Type::Optional(inner)), Some(path))
                        if self.path_is_narrowed(&path) =>
                    {
                        ValueType::Known(inner.as_ref().clone())
                    }
                    _ => field_ty,
                }
            }
            ExprKind::OptionalFieldAccess { object, field } => {
                let object_ty = self.check_expr(object);
                if matches!(object_ty, ValueType::Error) {
                    return ValueType::Error;
                }
                let Some(Type::Optional(inner)) = concrete_value_type(&object_ty) else {
                    self.error(
                        "E0277",
                        format!(
                            "optional chaining with `?.` requires an optional receiver, found `{}`",
                            object_ty.display()
                        ),
                        expression_subject(object),
                    );
                    return ValueType::Error;
                };
                // The field is read off the present value; the access as a whole
                // stays optional, because the receiver may be absent.
                match self.check_field_on_value(ValueType::Known(*inner), field) {
                    ValueType::Known(Type::Optional(field_ty)) => {
                        ValueType::Known(Type::Optional(field_ty))
                    }
                    ValueType::Known(field_ty) => {
                        ValueType::Known(Type::Optional(Box::new(field_ty)))
                    }
                    other => other,
                }
            }
            ExprKind::IndexAccess { object, index } => {
                // `process.env["X"]` is not supported; guide to member access.
                if self.is_process_env(object) {
                    let suggestion = match index.as_ref().kind() {
                        ExprKind::StrLit(name) => format!("process.env.{name}"),
                        _ => "process.env.<NAME>".to_string(),
                    };
                    self.error(
                        "E3144",
                        format!("`process.env` cannot be indexed; use `{suggestion}`"),
                        None,
                    );
                    return ValueType::Error;
                }
                let object_ty = self.check_expr(object);
                // `row["name"]` is `row.name` when the receiver is a struct: the
                // key is written in the source, so the field it names is known
                // at compile time and the access is a fixed offset. Only a
                // *literal* key qualifies — `row[key]` stays `E0608`, because a
                // struct has no run-time lookup — and only a struct receiver,
                // since `Record<string, T>` is a real hash map whose string
                // index is a genuine lookup and is handled just below.
                if let ExprKind::StrLit(field) = index.kind() {
                    if self.is_struct_like(&object_ty) {
                        return self.check_field_on_value(object_ty, field);
                    }
                }
                // Reading `m[k]` on a map yields `V?`, since the key may be absent
                // at runtime. The index must be assignable to the key type.
                if let ValueType::Known(Type::Map(key, value)) = &object_ty {
                    let key = key.as_ref().clone();
                    let value = value.as_ref().clone();
                    let index_ty = self.check_expr_as(index, &key);
                    self.require_assignable(&key, &index_ty, "index", "E0308");
                    return ValueType::Known(Type::Optional(Box::new(value)));
                }
                let index_ty = self.check_expr(index);
                if !matches!(index_ty, ValueType::IntegerLiteral)
                    && !matches!(
                        index_ty,
                        ValueType::Known(ref ty) if is_integer_type(transparent_type(ty))
                    )
                    && !matches!(index_ty, ValueType::Error | ValueType::Unknown)
                {
                    self.error(
                        "E0277",
                        format!(
                            "array index must be an integer, found `{}`",
                            index_ty.display()
                        ),
                        expression_subject(index),
                    );
                }
                // Catch a constant index that is provably out of bounds when the
                // array's length is statically known and stable.
                if let Some(len) = self.known_array_len(object, &object_ty) {
                    self.check_constant_index_bounds(index, len, expression_subject(object));
                }
                match object_ty {
                    ValueType::Known(Type::Tuple(elements)) => {
                        tuple_index_type(&elements, index, self)
                    }
                    ValueType::Known(Type::Array(element)) => ValueType::Known(*element),
                    // Indexing a deeply readonly array or tuple yields a readonly
                    // element, keeping `readonly` transitive through subscripts.
                    ValueType::Known(Type::Readonly(inner)) => match *inner {
                        Type::Tuple(elements) => match tuple_index_type(&elements, index, self) {
                            ValueType::Known(ty) => ValueType::Known(deep_readonly(ty)),
                            other => other,
                        },
                        Type::Array(element) => ValueType::Known(deep_readonly(*element)),
                        other => {
                            self.error(
                                "E0608",
                                format!("cannot index into type `{other}`"),
                                expression_subject(object),
                            );
                            ValueType::Error
                        }
                    },
                    ValueType::Known(Type::Ref(inner)) | ValueType::Known(Type::MutRef(inner)) => {
                        // Auto-deref a borrowed tuple/array before indexing, as Rust does.
                        match *inner {
                            Type::Array(element) => ValueType::Known(*element),
                            Type::Tuple(elements) => tuple_index_type(&elements, index, self),
                            other => {
                                self.error(
                                    "E0608",
                                    format!("cannot index into type `{other}`"),
                                    expression_subject(object),
                                );
                                ValueType::Error
                            }
                        }
                    }
                    ValueType::Array(values) => infer_array_element_type(&values)
                        .map(ValueType::Known)
                        .unwrap_or(ValueType::Unknown),
                    ValueType::Error => ValueType::Error,
                    other => {
                        self.error(
                            "E0608",
                            format!("cannot index into type `{}`", other.display()),
                            expression_subject(object),
                        );
                        ValueType::Error
                    }
                }
            }
            ExprKind::Borrow {
                mutable,
                name,
                place,
            } => {
                // The reference is to the part that was written, while the
                // binding that must outlive it is the root. Reading the place
                // is also what reports a field that does not exist, at the
                // field rather than at the `&`.
                let borrowed = match place {
                    Some(place) => self.check_expr(place),
                    None => self.read_symbol(name),
                };
                match borrowed {
                    ValueType::Known(ty) if *mutable => {
                        // A mutable borrow can grow or shrink the array elsewhere.
                        self.invalidate_array_len(name);
                        ValueType::Known(Type::MutRef(Box::new(ty)))
                    }
                    ValueType::Known(ty) => ValueType::Known(Type::Ref(Box::new(ty))),
                    other => other,
                }
            }
            ExprKind::Unwrap(inner) => {
                let subject = expression_subject(inner).map(str::to_string);
                match self.check_expr(inner) {
                    ValueType::Known(Type::Optional(optional_inner)) => {
                        self.error(
                            "E0716",
                            "forced unwrap of optional value is not allowed".to_string(),
                            subject.as_deref(),
                        );
                        ValueType::Known(*optional_inner)
                    }
                    ValueType::Error => ValueType::Error,
                    actual => {
                        self.error(
                            "E0277",
                            format!("cannot unwrap non-optional type `{}`", actual.display()),
                            expression_subject(inner),
                        );
                        ValueType::Error
                    }
                }
            }
            ExprKind::Try(inner) => {
                if self.in_finalizer() {
                    self.error(
                        "E0D06",
                        format!(
                            "`?` cannot appear inside a `{}` body",
                            self.active_finalizer_name().unwrap_or("defer")
                        ),
                        None,
                    );
                    self.check_expr(inner);
                    return ValueType::Error;
                }
                let actual = self.check_expr(inner);
                match actual {
                    ValueType::Known(Type::Result { success, error }) => {
                        let Some(expected) = self.expected_return.as_ref() else {
                            self.error(
                                "E3077",
                                "`?` can only be used inside a function returning `Result`"
                                    .to_string(),
                                expression_subject(inner),
                            );
                            return ValueType::Error;
                        };
                        let Type::Result {
                            error: expected_error,
                            ..
                        } = expected
                        else {
                            self.error(
                                "E3078",
                                "`?` requires the enclosing function to return `Result<T, E>`"
                                    .to_string(),
                                expression_subject(inner),
                            );
                            return ValueType::Error;
                        };
                        if *error != **expected_error {
                            self.error(
                                "E3071",
                                format!("`?` propagates `{error}`, but the enclosing function returns `{expected_error}` as its error type"),
                                expression_subject(inner),
                            );
                        }
                        ValueType::Known(*success)
                    }
                    ValueType::Error => ValueType::Error,
                    other => {
                        self.error(
                            "E3076",
                            format!(
                                "`?` requires a `Result<T, E>` value, found `{}`",
                                other.display()
                            ),
                            expression_subject(inner),
                        );
                        ValueType::Error
                    }
                }
            }
            ExprKind::Not(inner) => {
                let actual = self.check_expr(inner);
                // `!opt` tests absence, so an optional operand is accepted.
                if !is_optional_value(&actual) && !is_result_value(&actual) {
                    self.require_bool(&actual, "operand of `!`");
                }
                ValueType::Known(Type::Bool)
            }
            ExprKind::Neg(inner) => {
                let actual = self.check_expr(inner);
                if !is_numeric(&actual) {
                    self.error(
                        "E0308",
                        format!(
                            "operand of unary `-` must be a number, found `{}`",
                            actual.display()
                        ),
                        expression_subject(inner),
                    );
                }
                if matches!(
                    actual,
                    ValueType::IntegerLiteral | ValueType::NegativeIntegerLiteral
                ) {
                    return ValueType::NegativeIntegerLiteral;
                }
                actual
            }
            ExprKind::BitNot(inner) => {
                let actual = self.check_expr(inner);
                if !is_integer_value(&actual) {
                    self.error(
                        "E0308",
                        format!(
                            "operand of unary `~` must be an integer, found `{}`",
                            actual.display()
                        ),
                        expression_subject(inner),
                    );
                }
                actual
            }
            ExprKind::Typeof(inner) => {
                self.check_expr(inner);
                ValueType::Known(Type::Str)
            }
            ExprKind::BinOp { op, left, right } => self.check_binary(op, left, right),
            ExprKind::ChainedComparison { terms, ops } => self.check_chained_comparison(terms, ops),
            // `left |> right` has two modes. If the RHS contains `%`, evaluate
            // it with `%` bound to the LHS type. Otherwise keep the existing
            // first-argument injection fallback.
            ExprKind::Pipeline { left, right } => {
                if contains_outer_topic(right) {
                    let topic = self.check_expr(left);
                    self.topic_stack.push(topic);
                    let result = self.check_expr(right);
                    self.topic_stack.pop();
                    result
                } else {
                    match desugar_pipeline(left, right) {
                        Some(call) => self.check_expr(&call),
                        None => {
                            self.error(
                                "E3290",
                                "the right side of `|>` must be a function or contain `%`"
                                    .to_string(),
                                expression_subject(right),
                            );
                            self.check_expr(left);
                            ValueType::Error
                        }
                    }
                }
            }
            ExprKind::Topic => {
                if let Some(topic) = self.topic_stack.last() {
                    topic.clone()
                } else {
                    self.error(
                        "E3291",
                        "`%` can only be used on the right side of `|>`".to_string(),
                        Some("%"),
                    );
                    ValueType::Error
                }
            }
            ExprKind::FnCall {
                callee,
                type_args,
                args,
            } => self.check_call(callee, type_args, args, expr.span),
            ExprKind::MethodCall {
                object,
                method,
                method_span,
                type_args,
                args,
            } => {
                // `Array.withCapacity(n)` infers its element type from the
                // surrounding type annotation. Intercept before the general
                // method-call path, which discards the expected type.
                if matches!(object.kind(), ExprKind::Ident(name) if name == "Array")
                    && !self.has_symbol("Array")
                    && method == "withCapacity"
                {
                    if let Some(expected) = expected {
                        if let Type::Array(_element) = transparent_type(expected) {
                            if args.len() != 1 {
                                self.error(
                                    "E0061",
                                    format!(
                                        "`Array.withCapacity` expects 1 argument, but {} were provided",
                                        args.len()
                                    ),
                                    Some(method),
                                );
                            } else {
                                let actual =
                                    self.check_expr_as(args.first().unwrap(), &Type::Usize);
                                self.require_assignable(&Type::Usize, &actual, "capacity", "E0308");
                            }
                            return ValueType::Known(expected.clone());
                        }
                    }
                    // Without an annotation, fall through to the general
                    // path which will report the error.
                }
                let result = self.check_method_call(
                    object,
                    method,
                    Some(*method_span),
                    type_args,
                    args,
                    false,
                );
                self.update_len_after_method(object, method, args);
                result
            }
            ExprKind::OptionalMethodCall {
                object,
                method,
                type_args,
                args,
            } => {
                let result = self.check_method_call(object, method, None, type_args, args, true);
                self.update_len_after_method(object, method, args);
                result
            }
            ExprKind::ArrowFn { .. } => unreachable!("arrow functions are checked contextually"),
            ExprKind::PrefixIncr(inner) | ExprKind::PrefixDecr(inner) => {
                let actual = self.check_expr(inner);
                self.require_mutable_numeric_target(inner, &actual);
                actual
            }
            ExprKind::PostfixIncr(inner) | ExprKind::PostfixDecr(inner) => {
                let actual = self.check_expr(inner);
                self.require_mutable_numeric_target(inner, &actual);
                actual
            }
            ExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                let condition = self.check_expr(cond);
                if !is_optional_value(&condition) {
                    self.require_bool(&condition, "ternary condition");
                }
                // An optional condition narrows its variable to the present type
                // in the branch where it is truthy, exactly like an `if` body.
                let narrow = null_narrowing(cond);
                let then_ty = self.check_expr_narrowed(then_expr, narrow.as_ref(), true);
                let else_ty = self.check_expr_narrowed(else_expr, narrow.as_ref(), false);
                if is_same_value_type(&then_ty, &else_ty) {
                    then_ty
                } else if let Some(else_concrete) = concrete_value_type(&else_ty) {
                    if self.is_assignable(&else_concrete, &then_ty) {
                        ValueType::Known(else_concrete)
                    } else {
                        self.error(
                            "E0308",
                            format!(
                                "ternary types do not match: `{}` and `{}`",
                                then_ty.display(),
                                else_ty.display()
                            ),
                            expression_subject(cond),
                        );
                        ValueType::Error
                    }
                } else if let Some(then_concrete) = concrete_value_type(&then_ty) {
                    if self.is_assignable(&then_concrete, &else_ty) {
                        ValueType::Known(then_concrete)
                    } else {
                        self.error(
                            "E0308",
                            format!(
                                "ternary types do not match: `{}` and `{}`",
                                then_ty.display(),
                                else_ty.display()
                            ),
                            expression_subject(cond),
                        );
                        ValueType::Error
                    }
                } else {
                    self.error(
                        "E0308",
                        format!(
                            "ternary types do not match: `{}` and `{}`",
                            then_ty.display(),
                            else_ty.display()
                        ),
                        expression_subject(cond),
                    );
                    ValueType::Error
                }
            }
            ExprKind::If {
                cond,
                then_block,
                else_block,
            } => {
                let condition = self.check_expr(cond);
                if !is_optional_value(&condition) {
                    self.require_bool(&condition, "if condition");
                }
                let null_narrow = null_narrowing(cond);
                let result_narrow = result_narrowing(cond);
                let typeof_narrow = typeof_narrowing(cond);
                let discriminant_narrow = discriminant_narrowing(cond);
                let is_narrow = is_narrowing(cond);
                self.check_narrowed_block(
                    then_block,
                    null_narrow.as_ref(),
                    result_narrow.as_ref(),
                    typeof_narrow.as_ref(),
                    discriminant_narrow.as_ref(),
                    is_narrow.as_ref(),
                    true,
                );
                if let Some(block) = else_block {
                    self.check_narrowed_block(
                        block,
                        null_narrow.as_ref(),
                        result_narrow.as_ref(),
                        typeof_narrow.as_ref(),
                        discriminant_narrow.as_ref(),
                        is_narrow.as_ref(),
                        false,
                    );
                }
                ValueType::Known(Type::Void)
            }
            ExprKind::Loop { body } => {
                self.invalidate_loop_mutations(body);
                let value_type = Rc::new(RefCell::new(None));
                self.control_stack.push(ControlContext::LoopExpr {
                    value_type: value_type.clone(),
                });
                self.branch_depth += 1;
                self.check_block(body);
                self.branch_depth -= 1;
                self.control_stack.pop();
                let loop_type = value_type.borrow().clone();
                match loop_type {
                    Some(ty) => ValueType::Known(ty),
                    // A loop with no `break` never exits (infinite), and a loop
                    // whose breaks carry no value yields nothing: both are void.
                    None => ValueType::Known(Type::Void),
                }
            }
            ExprKind::TypeAssert { value, ty } => {
                let source = self.check_expr(value);
                self.check_type_assertion(&source, ty, value);
                ValueType::Known(ty.clone())
            }
            ExprKind::ConstAssert(value) => {
                if !is_const_assertion_value(value) {
                    self.error(
                        "E1355",
                        "`as const` can only be applied to literals, arrays, and object literals"
                            .to_string(),
                        expression_subject(value),
                    );
                }
                self.check_expr(value);
                ValueType::Known(const_assertion_type(value))
            }
            ExprKind::Comptime(value) => self.check_expr(value),
            ExprKind::Spread(inner) => self.check_expr(inner),
            ExprKind::Await(inner) => {
                if let Some(name) = self.live_mutex_guard_name() {
                    self.error_at(
                        "E3034",
                        format!(
                            "`{name}` is a lock guard still holding a lock; it cannot be alive across `await` — holding a lock across a suspension point is a common source of deadlock and starvation"
                        ),
                        expr.span,
                    );
                }
                if self.async_function_stack.last() != Some(&true) {
                    self.error_at_with_help(
                        "E3000",
                        "`await` can only be used inside an async function".to_string(),
                        expr.span,
                        vec!["move this `await` into an `async` function or mark its enclosing function `async`".to_string()],
                    );
                }
                let previous_awaited = self.awaited_operand.replace(inner.span);
                let awaits_spawn_directly = self.is_spawn_task_call(inner);
                let awaits_spawn_join_chain = matches!(
                    inner.kind(),
                    ExprKind::MethodCall { object, method, .. }
                        if method == "join" && self.is_spawn_task_call(object)
                );
                let actual = self.check_expr(inner);
                self.awaited_operand = previous_awaited;
                if let ExprKind::Ident(name) = inner.kind() {
                    if matches!(&actual, ValueType::Known(ty) if promise_payload(ty).is_some()) {
                        if self.is_promise_awaited(name, inner.span) {
                            self.error_at_with_help(
                                "E3006",
                                format!(
                                    "`{name}` was already consumed by an earlier `await`; a `Promise<T>` can only be awaited once"
                                ),
                                inner.span,
                                vec![
                                    "store the awaited value in a binding and read that instead of awaiting `{name}` again"
                                        .replace("{name}", name),
                                ],
                            );
                        } else {
                            self.mark_promise_awaited(name, inner.span);
                        }
                    }
                }
                if awaits_spawn_directly {
                    self.error_at_with_help(
                        "E3031",
                        "awaiting `spawn(...)` directly defeats the purpose of running it in the background".to_string(),
                        inner.span,
                        vec!["call the task function directly instead of `spawn(...)`, or store the `JoinHandle` and `await` its `.join()` later".to_string()],
                    );
                    return ValueType::Error;
                }
                if awaits_spawn_join_chain {
                    self.error_at_with_help(
                        "E3031",
                        "awaiting `spawn(...).join()` in the same expression defeats the purpose of running it in the background".to_string(),
                        inner.span,
                        vec!["store the `JoinHandle` in a variable, do other work, then `await` its `.join()`".to_string()],
                    );
                    // Falls through to the normal unwrapping below instead of
                    // returning early: `actual` here is `Promise<T>` (the
                    // `.join()` call's own return type), and `await` still
                    // has to peel it down to `T`, exactly as it would for any
                    // other `Promise<T>` — the diagnostic just rides along.
                }
                match actual {
                    ValueType::Known(ty) => match promise_payload(&ty) {
                        Some(payload) => ValueType::Known(payload.clone()),
                        None => {
                            if is_external_thenable(&ty, &self.interfaces) {
                                self.error(
                                    "E3008",
                                    "external thenables are not supported; `await` accepts only the native `Promise<T>` type"
                                        .to_string(),
                                    expression_subject(inner),
                                );
                            } else {
                                self.error(
                                    "E3001",
                                    format!("`await` expects `Promise<T>`, found `{ty}`"),
                                    expression_subject(inner),
                                );
                            }
                            ValueType::Error
                        }
                    },
                    ValueType::Error => ValueType::Error,
                    ValueType::Unknown => ValueType::Unknown,
                    other => {
                        self.error(
                            "E3001",
                            format!("`await` expects `Promise<T>`, found `{}`", other.display()),
                            expression_subject(inner),
                        );
                        ValueType::Error
                    }
                }
            }
            ExprKind::In { key, object } => self.check_in(key, object),
            ExprKind::Is { expr, ty } => self.check_is(expr, ty),
            ExprKind::Range { start, end, .. } => {
                let start_ty = self.check_expr(start);
                let end_ty = self.check_expr(end);
                match self.numeric_result("..", &start_ty, &end_ty, start, end) {
                    ValueType::Error => ValueType::Error,
                    ValueType::Unknown => ValueType::Known(Type::Range(Box::new(Type::Unknown))),
                    ValueType::Known(elem) => ValueType::Known(Type::Range(Box::new(elem))),
                    _ => unreachable!("numeric_result only ever returns Known, Unknown or Error"),
                }
            }
        }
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

    fn check_binary(&mut self, op: &BinOp, left: &Expr, right: &Expr) -> ValueType {
        // `&&`/`||` short-circuit, so the right operand is checked with the
        // left's narrowing applied; both accept optional operands (present/
        // absent truthiness), like an `if` condition.
        if matches!(op, BinOp::And | BinOp::Or) {
            let left_ty = self.check_expr(left);
            if !is_optional_value(&left_ty) {
                self.require_bool(&left_ty, "left logical operand");
            }
            let narrow = null_narrowing(left);
            let right_ty =
                self.check_expr_narrowed(right, narrow.as_ref(), matches!(op, BinOp::And));
            if !is_optional_value(&right_ty) {
                self.require_bool(&right_ty, "right logical operand");
            }
            self.warn_validator_fact_condition(op, left, right);
            return ValueType::Known(Type::Bool);
        }
        let left_ty = self.check_expr(left);
        let right_ty = self.check_expr(right);
        match op {
            BinOp::Add => {
                if is_string(&left_ty) || is_string(&right_ty) {
                    if is_string(&left_ty) && is_string(&right_ty) {
                        ValueType::Known(Type::Str)
                    } else {
                        self.binary_mismatch("+", &left_ty, &right_ty, left, right)
                    }
                } else {
                    self.numeric_result("+", &left_ty, &right_ty, left, right)
                }
            }
            BinOp::Sub => self.numeric_result("-", &left_ty, &right_ty, left, right),
            BinOp::Mul => self.numeric_result("*", &left_ty, &right_ty, left, right),
            BinOp::Div => self.numeric_result("/", &left_ty, &right_ty, left, right),
            BinOp::Mod => self.numeric_result("%", &left_ty, &right_ty, left, right),
            BinOp::Pow => self.numeric_result("**", &left_ty, &right_ty, left, right),
            BinOp::Gt | BinOp::Lt | BinOp::Gte | BinOp::Lte => {
                self.numeric_result("comparison", &left_ty, &right_ty, left, right);
                self.warn_validator_fact_condition(op, left, right);
                ValueType::Known(Type::Bool)
            }
            BinOp::Eq | BinOp::Neq => {
                if matches!(left.kind(), ExprKind::None) || matches!(right.kind(), ExprKind::None) {
                    let optional = if matches!(left.kind(), ExprKind::None) {
                        right
                    } else {
                        left
                    };
                    let help = if let ExprKind::Ident(name) = optional.kind() {
                        format!(
                            "use `if ({name})` to test presence or `if (!{name})` to test absence"
                        )
                    } else {
                        "use presence narrowing with `if (value)` or `if (!value)`".to_string()
                    };
                    let none = if matches!(left.kind(), ExprKind::None) {
                        left
                    } else {
                        right
                    };
                    self.error_at_with_help(
                        "E3079",
                        "optional presence cannot be compared with `None`".to_string(),
                        none.span,
                        vec![help],
                    );
                }
                if value_type_is_decimal(&left_ty) != value_type_is_decimal(&right_ty) {
                    self.error(
                        "E0308",
                        format!(
                            "cannot compare `decimal` with `{}` without an explicit conversion",
                            if value_type_is_decimal(&left_ty) {
                                right_ty.display()
                            } else {
                                left_ty.display()
                            }
                        ),
                        expression_subject(right),
                    );
                } else if !types_overlap(&left_ty, &right_ty) {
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
                self.warn_validator_fact_condition(op, left, right);
                ValueType::Known(Type::Bool)
            }
            BinOp::And | BinOp::Or => {
                // Handled above with short-circuit narrowing.
                ValueType::Known(Type::Bool)
            }
            BinOp::BitAnd
            | BinOp::BitOr
            | BinOp::BitXor
            | BinOp::Shl
            | BinOp::Shr
            | BinOp::UShr => {
                if !is_integer_value(&left_ty) || !is_integer_value(&right_ty) {
                    self.binary_mismatch(binop_display_name(op), &left_ty, &right_ty, left, right);
                }
                self.numeric_result(binop_display_name(op), &left_ty, &right_ty, left, right)
            }
            BinOp::NullCoalesce => match &left_ty {
                ValueType::Known(Type::Optional(inner)) => {
                    // The fallback is checked against the payload type, so a
                    // literal takes its meaning from it — `letter ?? 'x'` reads
                    // `'x'` as the `char` the left side promises.
                    let inner = inner.as_ref().clone();
                    let right_ty = self.check_expr_as(right, &inner);
                    self.require_assignable(&inner, &right_ty, "right operand of `??`", "E0308");
                    ValueType::Known(inner)
                }
                ValueType::Unknown | ValueType::Error => left_ty,
                _ => {
                    self.error(
                        "E0277",
                        format!(
                            "left operand of `??` must be optional, found `{}`",
                            left_ty.display()
                        ),
                        expression_subject(left),
                    );
                    ValueType::Error
                }
            },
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

    fn warn_validator_fact_condition(&mut self, op: &BinOp, left: &Expr, right: &Expr) {
        let Some((name, fact_kind, literal, op)) = fact_condition_parts(op, left, right) else {
            return;
        };
        let Some(facts) = self.lookup_validator_facts(&name) else {
            return;
        };
        let result = match fact_kind {
            FactKind::Value => facts.evaluate_value_condition(&op, &literal),
            FactKind::Length => facts.evaluate_length_condition(&op, &literal),
        };
        let Some(result) = result else {
            return;
        };
        let literal = crate::ast::expr_display(&literal);
        let condition = match fact_kind {
            FactKind::Value => format!("`{name} {} {literal}`", binop_display_name(&op)),
            FactKind::Length => format!("`{name}.length {} {literal}`", binop_display_name(&op)),
        };
        match result {
            FactCondition::AlwaysTrue => self.warning(
                "E3167",
                format!("{condition} is always true because of Validator Decorations"),
                Some(&name),
            ),
            FactCondition::AlwaysFalse => self.warning(
                "E3166",
                format!("{condition} is impossible because of Validator Decorations"),
                Some(&name),
            ),
        }
    }

    fn check_object_field_expr(&mut self, expr: &Expr) -> ValueType {
        match expr.kind() {
            ExprKind::StrLit(_)
            | ExprKind::IntLit(_)
            | ExprKind::FloatLit(_)
            | ExprKind::BoolLit(_)
            | ExprKind::Null => {
                let ty = ValueType::Known(Type::Lit(Box::new(expr.clone())));
                self.expressions.push(InferredExpression {
                    ordinal: self.expressions.len() as u32,
                    ty: ty.display(),
                });
                ty
            }
            _ => self.check_expr(expr),
        }
    }

    fn check_call(
        &mut self,
        callee: &str,
        type_args: &[Type],
        args: &[Expr],
        span: Span,
    ) -> ValueType {
        // Namespace imports rewrite `alg.SkipList<string>()` into a call on the
        // synthesized binding `__tyrus_ns$alg$SkipList`, so the builtin
        // algorithm constructors below must also match the bare member name
        // while diagnostics keep the author's `alg.SkipList` spelling.
        let callee_short = crate::module_loader::namespace_member_display(callee)
            .and_then(|display| {
                display
                    .rsplit_once('.')
                    .map(|(_, member)| member.to_owned())
            })
            .unwrap_or_else(|| callee.to_owned());
        self.check_call_effects(callee, args, span);
        self.check_file_encoding_argument(callee, args);
        // Built-in conversion and assertion functions, unless shadowed.
        if type_args.is_empty() && !self.has_symbol(callee) {
            if let Some(result) = self.check_conversion_builtin(callee, args) {
                return result;
            }
            if let Some(result) = self.check_float_predicate_builtin(callee, args) {
                return result;
            }
            if let Some(result) = self.check_assert_builtin(callee, args) {
                return result;
            }
            if let Some(result) = self.check_print_builtin(callee, args) {
                return result;
            }
        }
        let callee_ty = match self.read_symbol(callee) {
            // Its effects were checked above; the call itself only needs the
            // function's shape.
            ValueType::Known(Type::Throws { function, .. }) => ValueType::Known(*function),
            other => other,
        };
        if let ValueType::Known(Type::GenericFunction {
            type_params,
            params,
            ret,
        }) = callee_ty.clone()
        {
            if !type_args.is_empty() && type_args.len() != type_params.len() {
                self.error(
                    "E0107",
                    format!(
                        "function `{callee}` expects {} type argument(s), but {} were provided",
                        type_params.len(),
                        type_args.len()
                    ),
                    Some(callee),
                );
            }
            if matches!(
                self.import_targets.get(callee).map(String::as_str),
                Some(crate::memory::SIZE_OF_TARGET | crate::memory::ALIGN_OF_TARGET)
            ) {
                if let Some(ty) = type_args.first() {
                    if !crate::memory::has_stable_layout(ty) {
                        self.error(
                            "E3244",
                            format!(
                                "`{callee_short}` requires a primitive type with stable layout, found `{ty}`"
                            ),
                            Some(callee),
                        );
                    }
                }
            }
            if is_spawn_shaped(&type_params, &params, &ret) {
                if let Some(task) = args.first() {
                    if let ExprKind::ArrowFn {
                        is_async: false, ..
                    } = task.kind()
                    {
                        // Checked without the raw generic parameter type: it
                        // still contains the unsubstituted `Type::Generic("T")`
                        // placeholder at this point (substitution happens
                        // further down, after this early return), and letting
                        // that leak into `check_expr_with_expected` produces
                        // confusing cascading errors ("cannot find type `T`")
                        // instead of just this one clear diagnostic.
                        self.check_expr_with_expected(task, None);
                        self.error_at_with_help(
                            "E3030",
                            "the task passed to `spawn` must be an `async` function".to_string(),
                            task.span,
                            vec![
                                "mark the function `async`, e.g. `async () => { ... }`".to_string()
                            ],
                        );
                        return ValueType::Error;
                    }
                }
            }
            // `check_expr` refuses arrow-fn literals outright (they are
            // checked contextually); a native generic function whose
            // parameter is itself a function type — like `spawn<T>(task: ()
            // => Promise<T>)` — has to route such an argument through
            // `check_expr_with_expected` instead, the same way a fixed
            // (non-generic) function parameter would.
            let actuals = args
                .iter()
                .enumerate()
                .map(|(index, arg)| {
                    if matches!(arg.kind(), ExprKind::ArrowFn { .. }) {
                        self.check_expr_with_expected(arg, params.get(index))
                    } else {
                        self.check_expr(arg)
                    }
                })
                .collect::<Vec<_>>();
            let mut substitutions = HashMap::new();
            for (parameter, explicit) in type_params.iter().zip(type_args) {
                substitutions.insert(parameter.name.clone(), explicit.clone());
            }
            for (expected, actual) in params.iter().zip(&actuals) {
                infer_generic_types(expected, actual, &mut substitutions);
            }
            for parameter in &type_params {
                if !substitutions.contains_key(&parameter.name) {
                    self.error(
                        "E0282",
                        format!(
                            "cannot infer type parameter `{}` for `{callee}`",
                            parameter.name
                        ),
                        Some(callee),
                    );
                }
                if let (Some(constraint), Some(actual)) =
                    (&parameter.constraint, substitutions.get(&parameter.name))
                {
                    if !self.is_assignable(constraint, &ValueType::Known(actual.clone())) {
                        self.error(
                            "E0277",
                            format!("type `{actual}` does not satisfy constraint `{constraint}`"),
                            Some(callee),
                        );
                    }
                }
            }
            for (index, (expected, actual)) in params.iter().zip(&actuals).enumerate() {
                let expected = substitute_generics(expected, &substitutions);
                if !self.is_assignable(&expected, actual) {
                    self.error("E0308", format!("type mismatch for argument {} of `{callee}`: expected `{expected}`, found `{}`", index + 1, actual.display()), Some(callee));
                }
            }
            if let (Some(target), Some(argument), Some(actual)) = (
                self.import_targets.get(callee).cloned(),
                args.first(),
                actuals.first(),
            ) {
                let accepted = match target.as_str() {
                    crate::memory::DROP_TARGET => {
                        matches!(actual, ValueType::Known(ty) if crate::memory::supports_drop(transparent_type(ty)))
                            || matches!(actual, ValueType::Unknown | ValueType::Error)
                    }
                    crate::memory::ZEROIZE_TARGET => {
                        matches!(actual, ValueType::Known(Type::Str))
                            || matches!(
                                actual,
                                ValueType::Known(Type::Array(element))
                                    if matches!(transparent_type(element), Type::U8)
                            )
                            || matches!(actual, ValueType::Unknown | ValueType::Error)
                    }
                    _ => true,
                };
                if !accepted {
                    let expected = if target == crate::memory::DROP_TARGET {
                        "an owned string, array, collection, or native handle"
                    } else {
                        "`string` or `u8[]`"
                    };
                    self.error_at_with_help(
                        "E3243",
                        format!(
                            "`{callee_short}` does not support {}; expected {expected}",
                            actual.display()
                        ),
                        argument.span,
                        vec![format!("pass {expected} to `{callee_short}`")],
                    );
                }
                if matches!(
                    target.as_str(),
                    crate::memory::SWAP_TARGET | crate::memory::REPLACE_TARGET
                ) {
                    if target == crate::memory::SWAP_TARGET
                        && matches!(
                            args,
                            [left, right]
                                if matches!((left.kind(), right.kind()), (ExprKind::Ident(left), ExprKind::Ident(right)) if left == right)
                        )
                    {
                        self.error_at_with_help(
                            "E3247",
                            format!("`{callee_short}` requires two distinct mutable bindings"),
                            args[1].span,
                            vec![format!("pass a different mutable binding as the second argument to `{callee_short}`")],
                        );
                    }
                    let binding_arguments = if target == crate::memory::SWAP_TARGET {
                        args
                    } else {
                        &args[..1]
                    };
                    for binding in binding_arguments {
                        let ExprKind::Ident(name) = binding.kind() else {
                            self.error_at_with_help(
                                "E3245",
                                format!("`{callee_short}` requires a mutable local binding"),
                                binding.span,
                                vec![format!("pass a mutable `let` binding to `{callee_short}`")],
                            );
                            continue;
                        };
                        let supported = self.lookup(name).is_some_and(|symbol| {
                            symbol.kind == SymbolKind::Variable
                                && symbol.mutable
                                && matches!(
                                    &symbol.ty,
                                    ValueType::Known(ty)
                                        if ty.is_copy()
                                            || matches!(transparent_type(ty), Type::Str)
                                )
                        });
                        let supported = supported;
                        if !supported {
                            let expected = if target == crate::memory::SWAP_TARGET {
                                "a mutable binding of a `Copy` type or `string`"
                            } else {
                                "a mutable binding of a `Copy` type or `string`"
                            };
                            self.error_at_with_help(
                                "E3245",
                                format!("`{callee_short}` requires `{name}` to be {expected}"),
                                binding.span,
                                vec![format!("declare `{name}` with `let` and {expected}")],
                            );
                        }
                    }
                    if target == crate::memory::REPLACE_TARGET
                        && matches!(
                            actuals.first(),
                            Some(ValueType::Known(ty)) if matches!(transparent_type(ty), Type::Str)
                        )
                    {
                        let source = args.get(1);
                        let supported_source = source.is_some_and(|source| match source.kind() {
                            ExprKind::Ident(name) => self.lookup(name).is_some_and(|symbol| {
                                symbol.kind == SymbolKind::Variable
                                    && symbol.mutable
                                    && matches!(&symbol.ty, ValueType::Known(ty) if matches!(transparent_type(ty), Type::Str))
                            }),
                            _ => false,
                        });
                        if !supported_source {
                            let span = source.map(|source| source.span).unwrap_or(span);
                            self.error_at_with_help(
                                "E3246",
                                format!("`{callee_short}` requires its `string` source to be a mutable local binding"),
                                span,
                                vec![format!("pass a mutable `string` binding as the source to `{callee_short}`")],
                            );
                        }
                    }
                }
            }
            self.validate_decorated_call_arguments(callee, args);
            if is_channel_shaped(&type_params, &params, &ret) {
                if let Some(payload) = substitutions.get(&type_params[0].name) {
                    if !is_supported_channel_payload(payload) {
                        self.error(
                            "E3036",
                            format!(
                                "`channel<{payload}>` is not supported yet: channel payloads are limited to `string`, `Copy` scalars, and arrays of `Copy` elements"
                            ),
                            Some(callee),
                        );
                    }
                }
                self.check_positive_capacity(
                    args.first(),
                    "channel",
                    "a capacity of at least 1",
                    "a channel with no room holds nothing: every `send` would wait for a `recv` that has nowhere to take the value from",
                    "pass a capacity of at least 1, or omit the argument to use the default",
                );
            }
            if is_mutex_shaped(&type_params, &params, &ret) {
                if let Some(payload) = substitutions.get(&type_params[0].name) {
                    if !is_supported_mutex_payload(payload) {
                        self.error(
                            "E3037",
                            format!(
                                "`Mutex<{payload}>` is not supported yet: mutex payloads are limited to `string`, `Copy` scalars, and arrays of `Copy` elements"
                            ),
                            Some(callee),
                        );
                    }
                }
            }
            if is_rwlock_shaped(&type_params, &params, &ret) {
                if let Some(payload) = substitutions.get(&type_params[0].name) {
                    if !is_supported_rwlock_payload(payload) {
                        self.error(
                            "E3038",
                            format!(
                                "`RwLock<{payload}>` is not supported yet: RwLock payloads are limited to `string`, `Copy` scalars, and arrays of `Copy` elements"
                            ),
                            Some(callee),
                        );
                    }
                }
            }
            if is_join_handle_array_consuming_shaped(&type_params, &params) {
                if let Some(ExprKind::ArrayLit(elements)) = args.first().map(Expr::kind) {
                    for element in elements {
                        let ExprKind::Ident(name) = element.kind() else {
                            continue;
                        };
                        if self.is_join_handle_consumed(name, element.span) {
                            self.error_at(
                                "E3033",
                                format!(
                                    "`{name}` was already consumed by an earlier `.join()`, `joinAll`, or `race`; a `JoinHandle<T>` can only be consumed once"
                                ),
                                element.span,
                            );
                        } else {
                            self.mark_join_handle_consumed(name, element.span);
                        }
                    }
                }
            }
            let return_type = substitute_generics(&ret, &substitutions);
            return ValueType::Known(self.resolve_type_annotation(&return_type));
        }

        let ValueType::Known(Type::Function {
            params: sig_params,
            ret,
        }) = callee_ty
        else {
            for arg in args {
                self.check_expr(arg);
            }
            if !matches!(callee_ty, ValueType::Unknown | ValueType::Error) {
                self.error("E0618", format!("`{callee}` is not callable"), Some(callee));
            }
            return if matches!(callee_ty, ValueType::Unknown) {
                ValueType::Unknown
            } else {
                ValueType::Error
            };
        };

        // `Semaphore` is not generic, so it never reaches the shaped checks
        // above. Its signature is what identifies it, for the same reason
        // `is_channel_shaped` reads a shape instead of a name: an import can
        // rename it, and no symbol-table provenance ties the call back to the
        // module it came from.
        if matches!(sig_params.as_slice(), [Type::Usize])
            && matches!(ret.as_ref(), Type::Named(name) if name == "Semaphore")
        {
            self.check_positive_capacity(
                args.first(),
                callee,
                "at least 1 permit",
                "a semaphore with no permits can never be acquired, so every `acquire` would wait forever",
                "pass a permit count of at least 1",
            );
        }

        let has_rest = self
            .fn_param_metadata
            .get(callee)
            .and_then(|p| p.last())
            .is_some_and(|p| p.rest);
        let mandatory_count = self
            .fn_param_metadata
            .get(callee)
            .map(|meta| {
                meta.iter()
                    .filter(|p| !p.optional && p.default_value.is_none() && !p.rest)
                    .count()
            })
            .unwrap_or_else(|| {
                sig_params.len().saturating_sub(
                    // The signature says it too: a trailing `T?` is a parameter
                    // that may be left out. Reading it from there is what keeps
                    // an aliased import (`import { readdir as ls }`) working,
                    // since the table below knows functions by the name the
                    // module exports and an alias is a name it never sees.
                    native_optional_trailing_param_count(callee).max(
                        sig_params
                            .iter()
                            .rev()
                            .take_while(|parameter| matches!(parameter, Type::Optional(_)))
                            .count(),
                    ),
                )
            });

        let max_args = if has_rest {
            usize::MAX
        } else {
            sig_params.len()
        };
        if args.len() < mandatory_count {
            self.error(
                "E0061",
                format!(
                    "function `{callee}` expects at least {mandatory_count} argument(s), but {} were provided",
                    args.len()
                ),
                Some(callee),
            );
        } else if args.len() > max_args {
            self.error(
                "E0061",
                format!(
                    "function `{callee}` expects at most {max_args} argument(s), but {} were provided",
                    args.len()
                ),
                Some(callee),
            );
        }
        // Fixed (non-rest) parameters are checked positionally. When the last
        // parameter is a rest `T[]`, it is excluded here and every argument from
        // that position on is checked against the rest element type below.
        let fixed_count = if has_rest {
            sig_params.len().saturating_sub(1)
        } else {
            sig_params.len()
        };
        for (index, arg) in args.iter().enumerate().take(fixed_count) {
            let expected = sig_params.get(index);
            // Counted around the argument's own check so a specific complaint
            // about it suppresses the generic one: an options literal carrying
            // a field the interface removed is reported by name and by fix, and
            // repeating "expected X, found object" after that says nothing the
            // reader can act on.
            let before = self.diagnostics.len();
            let actual = expected
                .map(|expected| self.check_expr_as(arg, expected))
                .unwrap_or_else(|| self.check_expr(arg));
            let reported_specifically = self.diagnostics.len() > before;
            if let Some(expected) = expected {
                let label = format!("argument {} of `{callee}`", index + 1);
                if !reported_specifically && !self.is_assignable(expected, &actual) {
                    self.error(
                        "E0308",
                        format!(
                            "type mismatch for `{label}`: expected `{expected}`, found `{}`",
                            actual.display()
                        ),
                        expression_subject(arg).or(Some(callee)),
                    );
                }
                let expected = expected.clone();
                self.require_integer_literal_fits(&expected, arg);
            }
        }
        self.validate_decorated_call_arguments(callee, args);
        // Rest arguments: an individual value must match the element type, while
        // a `...spread` argument provides a whole array of that element type.
        if has_rest {
            let rest_array_type = sig_params.last().cloned();
            let rest_element = rest_array_type.as_ref().and_then(|ty| match ty {
                Type::Array(element) => Some(element.as_ref().clone()),
                _ => None,
            });
            for (index, arg) in args.iter().enumerate().skip(fixed_count) {
                let label = format!("argument {} of `{callee}`", index + 1);
                if let ExprKind::Spread(inner) = arg.kind() {
                    let actual = self.check_expr(inner);
                    if let Some(expected) = &rest_array_type {
                        if !self.is_assignable(expected, &actual) {
                            self.error(
                                "E0308",
                                format!(
                                    "type mismatch for spread `{label}`: expected `{expected}`, found `{}`",
                                    actual.display()
                                ),
                                expression_subject(inner).or(Some(callee)),
                            );
                        }
                    }
                } else if let Some(rest_element) = &rest_element {
                    let actual = self.check_expr_as(arg, rest_element);
                    if !self.is_assignable(rest_element, &actual) {
                        self.error(
                            "E0308",
                            format!(
                                "type mismatch for `{label}`: expected `{rest_element}`, found `{}`",
                                actual.display()
                            ),
                            expression_subject(arg).or(Some(callee)),
                        );
                    }
                }
            }
        }
        // BinaryHeap<T> / BinomialHeap<T> are generic: thread the type argument
        // through the return type.
        let heap_name = if callee_short == "BinaryHeap" {
            Some("BinaryHeap")
        } else if callee_short == "BinomialHeap" {
            Some("BinomialHeap")
        } else {
            None
        };
        if let Some(heap_name) = heap_name {
            let element = if type_args.is_empty() {
                self.error(
                    "E0107",
                    format!("`{heap_name}` requires exactly one explicit element type"),
                    Some(callee),
                );
                return ValueType::Error;
            } else {
                type_args[0].clone()
            };
            if !matches!(
                &element,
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
                    | Type::F32
                    | Type::F64
                    | Type::F128
            ) {
                self.error(
                    "E0277",
                    format!("`{heap_name}` element type must be an ordered numeric type, found `{element}`"),
                    Some(callee),
                );
                return ValueType::Error;
            }
            let heap_ty = if heap_name == "BinaryHeap" {
                Type::BinaryHeap(Box::new(element))
            } else {
                Type::BinomialHeap(Box::new(element))
            };
            return ValueType::Known(heap_ty);
        }
        // UnionFind<T> is generic: thread the type argument and validate unsigned integer.
        if callee_short == "UnionFind" {
            let element = if type_args.is_empty() {
                Type::Usize
            } else {
                let element = &type_args[0];
                if !matches!(
                    element,
                    Type::U8 | Type::U16 | Type::U32 | Type::U64 | Type::U128 | Type::Usize
                ) {
                    self.error(
                        "E3242",
                        format!(
                            "`UnionFind` element type must be an unsigned integer (u8, u16, u32, u64, u128, usize), found `{element}`"
                        ),
                        Some(callee),
                    );
                    return ValueType::Error;
                }
                element.clone()
            };
            return ValueType::Known(Type::UnionFind(Box::new(element)));
        }
        // Counter<T> is generic: thread the type argument.
        if callee_short == "Counter" {
            let element = if type_args.is_empty() {
                self.error(
                    "E0107",
                    "`Counter` requires exactly one explicit element type".to_string(),
                    Some(callee),
                );
                return ValueType::Error;
            } else {
                type_args[0].clone()
            };
            if !matches!(
                &element,
                Type::Bool
                    | Type::Char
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
            ) {
                self.error(
                    "E0277",
                    format!(
                        "`Counter` element type must be a scalar value type, found `{element}`"
                    ),
                    Some(callee),
                );
                return ValueType::Error;
            }
            return ValueType::Known(Type::Counter(Box::new(element)));
        }
        // Deque<T> is generic: thread the type argument.
        if callee_short == "Deque" {
            let element = if type_args.is_empty() {
                self.error(
                    "E0107",
                    "`Deque` requires exactly one explicit element type".to_string(),
                    Some(callee),
                );
                return ValueType::Error;
            } else {
                type_args[0].clone()
            };
            if !matches!(
                &element,
                Type::Bool
                    | Type::Char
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
            ) {
                self.error(
                    "E0277",
                    format!("`Deque` element type must be a scalar value type, found `{element}`"),
                    Some(callee),
                );
                return ValueType::Error;
            }
            return ValueType::Known(Type::Deque(Box::new(element)));
        }
        // FenwickTree is non-generic: it stores `i32` deltas sized by `n`.
        if callee_short == "FenwickTree" {
            if args.len() != 1 {
                self.error(
                    "E0061",
                    format!(
                        "`FenwickTree` expects 1 argument, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            if let Some(size_arg) = args.first() {
                let actual = self.check_expr_as(size_arg, &Type::Usize);
                self.require_assignable(&Type::Usize, &actual, callee, "E0308");
            }
            return ValueType::Known(Type::FenwickTree);
        }
        if callee_short == "BubbleSort" {
            if !type_args.is_empty() {
                self.error(
                    "E0107",
                    "`BubbleSort` does not accept type arguments".to_string(),
                    Some(callee),
                );
            }
            if args.len() != 1 {
                self.error(
                    "E0061",
                    format!(
                        "`BubbleSort` expects 1 argument, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            if let Some(values) = args.first() {
                let expected = Type::Array(Box::new(Type::I32));
                let actual = self.check_expr_as(values, &expected);
                self.require_assignable(&expected, &actual, callee, "E0308");
            }
            return ValueType::Known(Type::BubbleSort);
        }
        // SegmentTree is non-generic: it stores `i32` leaves built from an array.
        if callee_short == "SegmentTree" {
            if args.len() != 1 {
                self.error(
                    "E0061",
                    format!(
                        "`SegmentTree` expects 1 argument, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            if let Some(data_arg) = args.first() {
                let expected = Type::Array(Box::new(Type::I32));
                let actual = self.check_expr_as(data_arg, &expected);
                self.require_assignable(&expected, &actual, callee, "E0308");
            }
            return ValueType::Known(Type::SegmentTree);
        }
        // SparseTable is non-generic: it precomputes an immutable RMQ table
        // from an array of `i32` values.
        if callee_short == "SparseTable" {
            if args.len() != 1 {
                self.error(
                    "E0061",
                    format!(
                        "`SparseTable` expects 1 argument, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            if let Some(data_arg) = args.first() {
                let expected = Type::Array(Box::new(Type::I32));
                let actual = self.check_expr_as(data_arg, &expected);
                self.require_assignable(&expected, &actual, callee, "E0308");
            }
            return ValueType::Known(Type::SparseTable);
        }
        // SegmentTreeLazy is non-generic: it stores `i32` leaves and pending
        // `i32` deltas built from an array.
        if callee_short == "SegmentTreeLazy" {
            if args.len() != 1 {
                self.error(
                    "E0061",
                    format!(
                        "`SegmentTreeLazy` expects 1 argument, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            if let Some(data_arg) = args.first() {
                let expected = Type::Array(Box::new(Type::I32));
                let actual = self.check_expr_as(data_arg, &expected);
                self.require_assignable(&expected, &actual, callee, "E0308");
            }
            return ValueType::Known(Type::SegmentTreeLazy);
        }
        // BitSet is non-generic: `BitSet(size)` creates a bit set with capacity
        // for `size` bits, all cleared.
        if callee_short == "BitSet" {
            if args.len() != 1 {
                self.error(
                    "E0061",
                    format!(
                        "`BitSet` expects 1 argument, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            if let Some(size_arg) = args.first() {
                let actual = self.check_expr_as(size_arg, &Type::Usize);
                self.require_assignable(&Type::Usize, &actual, callee, "E0308");
            }
            return ValueType::Known(Type::BitSet);
        }
        // Trie is non-generic: it stores strings and accepts no arguments.
        if callee_short == "Trie" {
            if !args.is_empty() {
                self.error(
                    "E0061",
                    format!(
                        "`Trie` expects 0 arguments, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            return ValueType::Known(Type::Trie);
        }
        // BloomFilter is non-generic: `BloomFilter(k, m)` builds a filter with
        // `k` hash functions over `m` bits, all cleared.
        if callee_short == "BloomFilter" {
            if args.len() != 2 {
                self.error(
                    "E0061",
                    format!(
                        "`BloomFilter` expects 2 arguments, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            if let Some(k_arg) = args.first() {
                let actual = self.check_expr_as(k_arg, &Type::Usize);
                self.require_assignable(&Type::Usize, &actual, callee, "E0308");
            }
            if let Some(m_arg) = args.get(1) {
                let actual = self.check_expr_as(m_arg, &Type::Usize);
                self.require_assignable(&Type::Usize, &actual, callee, "E0308");
            }
            return ValueType::Known(Type::BloomFilter);
        }
        // suffixTreeUkkonen is non-generic: it builds a SuffixTree from a string.
        if callee_short == "suffixTreeUkkonen" {
            if args.len() != 1 {
                self.error(
                    "E0061",
                    format!(
                        "`suffixTreeUkkonen` expects 1 argument, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            if let Some(text_arg) = args.first() {
                let actual = self.check_expr_as(text_arg, &Type::Str);
                self.require_assignable(&Type::Str, &actual, callee, "E0308");
            }
            return ValueType::Known(Type::SuffixTree);
        }
        // lcaBinaryLifting is non-generic: it builds an Lca from an adjacency
        // list (`adj[v]` holds the neighbors of vertex `v`) and a root vertex.
        if callee_short == "lcaBinaryLifting" {
            if args.len() != 2 {
                self.error(
                    "E0061",
                    format!(
                        "`lcaBinaryLifting` expects 2 arguments, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            if let Some(adj_arg) = args.first() {
                let expected = Type::Array(Box::new(Type::Array(Box::new(Type::Usize))));
                let actual = self.check_expr_as(adj_arg, &expected);
                self.require_assignable(&expected, &actual, callee, "E0308");
            }
            if let Some(root_arg) = args.get(1) {
                let actual = self.check_expr_as(root_arg, &Type::Usize);
                self.require_assignable(&Type::Usize, &actual, callee, "E0308");
            }
            return ValueType::Known(Type::Lca);
        }
        // heavyLightDecomposition is non-generic: it builds an Hld from an
        // adjacency list (`adj[v]` holds the neighbors of vertex `v`) and a
        // root vertex.
        if callee_short == "heavyLightDecomposition" {
            if args.len() != 2 {
                self.error(
                    "E0061",
                    format!(
                        "`heavyLightDecomposition` expects 2 arguments, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            if let Some(adj_arg) = args.first() {
                let expected = Type::Array(Box::new(Type::Array(Box::new(Type::Usize))));
                let actual = self.check_expr_as(adj_arg, &expected);
                self.require_assignable(&expected, &actual, callee, "E0308");
            }
            if let Some(root_arg) = args.get(1) {
                let actual = self.check_expr_as(root_arg, &Type::Usize);
                self.require_assignable(&Type::Usize, &actual, callee, "E0308");
            }
            return ValueType::Known(Type::Hld);
        }
        // centroidDecomposition is non-generic: it builds a Centroid from an
        // adjacency list (`adj[v]` holds the neighbors of vertex `v`).
        if callee_short == "centroidDecomposition" {
            if args.len() != 1 {
                self.error(
                    "E0061",
                    format!(
                        "`centroidDecomposition` expects 1 argument, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            if let Some(adj_arg) = args.first() {
                let expected = Type::Array(Box::new(Type::Array(Box::new(Type::Usize))));
                let actual = self.check_expr_as(adj_arg, &expected);
                self.require_assignable(&expected, &actual, callee, "E0308");
            }
            return ValueType::Known(Type::Centroid);
        }
        // LinkedList<T> is generic: thread the type argument.
        if callee_short == "LinkedList" {
            let element = if type_args.is_empty() {
                self.error(
                    "E0107",
                    "`LinkedList` requires exactly one explicit element type".to_string(),
                    Some(callee),
                );
                return ValueType::Error;
            } else {
                type_args[0].clone()
            };
            if !matches!(
                &element,
                Type::Bool
                    | Type::Char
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
            ) {
                self.error(
                    "E0277",
                    format!(
                        "`LinkedList` element type must be a scalar value type, found `{element}`"
                    ),
                    Some(callee),
                );
                return ValueType::Error;
            }
            if !args.is_empty() {
                self.error(
                    "E0061",
                    format!(
                        "`LinkedList` expects 0 arguments, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            return ValueType::Known(Type::LinkedList(Box::new(element)));
        }
        // DoubleLinkedList<T> is generic: thread the type argument.
        if callee_short == "DoubleLinkedList" {
            let element = if type_args.is_empty() {
                self.error(
                    "E0107",
                    "`DoubleLinkedList` requires exactly one explicit element type".to_string(),
                    Some(callee),
                );
                return ValueType::Error;
            } else {
                type_args[0].clone()
            };
            if !matches!(
                &element,
                Type::Bool
                    | Type::Char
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
            ) {
                self.error(
                    "E0277",
                    format!(
                        "`DoubleLinkedList` element type must be a scalar value type, found `{element}`"
                    ),
                    Some(callee),
                );
                return ValueType::Error;
            }
            if !args.is_empty() {
                self.error(
                    "E0061",
                    format!(
                        "`DoubleLinkedList` expects 0 arguments, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            return ValueType::Known(Type::DoubleLinkedList(Box::new(element)));
        }
        // AvlTree<T>, RedBlackTree<T>, SplayTree<T> and Treap<T> are generic
        // ordered sets: thread the element type through the return type.
        let ordered_tree_name = ["AvlTree", "RedBlackTree", "SplayTree", "Treap"]
            .into_iter()
            .find(|name| callee_short == *name);
        if let Some(name) = ordered_tree_name {
            let element = if type_args.is_empty() {
                self.error(
                    "E0107",
                    format!("`{name}` requires exactly one explicit element type"),
                    Some(callee),
                );
                return ValueType::Error;
            } else {
                type_args[0].clone()
            };
            if !ordered_tree_element_allowed(&element) {
                self.error(
                    "E0277",
                    format!("`{name}` element type must be an ordered type (numeric, boolean, or string), found `{element}`"),
                    Some(callee),
                );
                return ValueType::Error;
            }
            if !args.is_empty() {
                self.error(
                    "E0061",
                    format!(
                        "`{name}` expects 0 arguments, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            return ValueType::Known(match name {
                "AvlTree" => Type::AvlTree(Box::new(element)),
                "RedBlackTree" => Type::RedBlackTree(Box::new(element)),
                "SplayTree" => Type::SplayTree(Box::new(element)),
                _ => Type::Treap(Box::new(element)),
            });
        }
        // SortedSet<T> is a generic ordered set: thread the element type through
        // the return type.
        if callee_short == "SortedSet" {
            let element = if type_args.is_empty() {
                self.error(
                    "E0107",
                    "`SortedSet` requires exactly one explicit element type".to_string(),
                    Some(callee),
                );
                return ValueType::Error;
            } else {
                type_args[0].clone()
            };
            if !ordered_tree_element_allowed(&element) {
                self.error(
                    "E0277",
                    format!("`SortedSet` element type must be an ordered type (numeric, boolean, or string), found `{element}`"),
                    Some(callee),
                );
                return ValueType::Error;
            }
            if !args.is_empty() {
                self.error(
                    "E0061",
                    format!(
                        "`SortedSet` expects 0 arguments, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            return ValueType::Known(Type::SortedSet(Box::new(element)));
        }
        // SkipList<T> is a generic ordered set backed by a probabilistic skip
        // list: thread the element type through the return type.
        if callee_short == "SkipList" {
            let element = if type_args.is_empty() {
                self.error(
                    "E0107",
                    "`SkipList` requires exactly one explicit element type".to_string(),
                    Some(callee),
                );
                return ValueType::Error;
            } else {
                type_args[0].clone()
            };
            if !ordered_tree_element_allowed(&element) {
                self.error(
                    "E0277",
                    format!("`SkipList` element type must be an ordered type (numeric, boolean, or string), found `{element}`"),
                    Some(callee),
                );
                return ValueType::Error;
            }
            if !args.is_empty() {
                self.error(
                    "E0061",
                    format!(
                        "`SkipList` expects 0 arguments, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            return ValueType::Known(Type::SkipList(Box::new(element)));
        }
        // SortedMap<K, V> is a generic ordered map: thread the key and value
        // types through the return type.
        if callee_short == "SortedMap" {
            if type_args.len() < 2 {
                self.error(
                    "E0107",
                    "`SortedMap` requires exactly two explicit type arguments, like `SortedMap<i32, string>()`"
                        .to_string(),
                    Some(callee),
                );
                return ValueType::Error;
            }
            let key = type_args[0].clone();
            let value = type_args[1].clone();
            if !ordered_tree_element_allowed(&key) {
                self.error(
                    "E0277",
                    format!("`SortedMap` key type must be an ordered type (numeric, boolean, or string), found `{key}`"),
                    Some(callee),
                );
                return ValueType::Error;
            }
            if !args.is_empty() {
                self.error(
                    "E0061",
                    format!(
                        "`SortedMap` expects 0 arguments, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            return ValueType::Known(Type::SortedMap(Box::new(key), Box::new(value)));
        }
        // Graph<N, W> is a generic directed, weighted graph: thread the node and
        // weight types through the return type.
        if callee_short == "Graph" {
            if type_args.len() < 2 {
                self.error(
                    "E0107",
                    "`Graph` requires exactly two explicit type arguments, like `Graph<string, i32>()`"
                        .to_string(),
                    Some(callee),
                );
                return ValueType::Error;
            }
            let node = type_args[0].clone();
            let weight = type_args[1].clone();
            if !ordered_tree_element_allowed(&node) {
                self.error(
                    "E0277",
                    format!("`Graph` node type must be an ordered type (numeric, boolean, or string), found `{node}`"),
                    Some(callee),
                );
                return ValueType::Error;
            }
            if !is_numeric_type(&weight) {
                self.error(
                    "E0277",
                    format!("`Graph` weight type must be a numeric type, found `{weight}`"),
                    Some(callee),
                );
                return ValueType::Error;
            }
            if !args.is_empty() {
                self.error(
                    "E0061",
                    format!(
                        "`Graph` expects 0 arguments, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            return ValueType::Known(Type::Graph(Box::new(node), Box::new(weight)));
        }
        let return_type = self.resolve_type_annotation(&ret);
        ValueType::Known(return_type)
    }

    /// The `encoding` argument of `tyrus:fs` reads and writes.
    ///
    /// The backend resolves it at compile time, so it has to be a literal and
    /// one the runtime supports. That validation lived only in code generation,
    /// which meant `readFileSync(path, "latin1")` passed `tyrus check` and then
    /// failed the build — the front end has to answer for it instead.
    fn check_file_encoding_argument(&mut self, callee: &str, args: &[Expr]) {
        // The author may have aliased the import, so the target is what
        // identifies the function.
        let target = self
            .import_targets
            .get(callee)
            .map(String::as_str)
            .unwrap_or(callee);
        let encoding_index = match target {
            "__tyrus_fs_readFileSync" => 1,
            "__tyrus_fs_writeFileSync" => 2,
            _ => return,
        };
        let Some(argument) = args.get(encoding_index) else {
            return;
        };
        match argument.kind() {
            ExprKind::StrLit(encoding) if encoding == "utf8" || encoding == "utf-8" => {}
            ExprKind::StrLit(encoding) => {
                self.error_at_with_help(
                    "E0790",
                    format!("unsupported file encoding `{encoding}`"),
                    argument.span,
                    vec![
                        "use `\"utf8\"` or `\"utf-8\"`; other encodings are not supported yet"
                            .to_string(),
                    ],
                );
            }
            _ => {
                self.error_at_with_help(
                    "E0790",
                    "file encoding must be a string literal".to_string(),
                    argument.span,
                    vec![
                        "write the encoding inline as `\"utf8\"`; it is resolved at compile time, so a variable cannot be used"
                            .to_string(),
                    ],
                );
            }
        }
    }

    fn check_call_effects(&mut self, callee: &str, args: &[Expr], span: Span) {
        let mut effects = self.fn_throws.get(callee).cloned().unwrap_or_default();
        // A value of a function type that declares `throws` (a parameter, a
        // local holding a function) has no declaration of its own to read.
        if effects.is_empty() {
            if let Some(ValueType::Known(Type::Throws {
                effects: declared, ..
            })) = self.lookup(callee).map(|symbol| symbol.ty.clone())
            {
                effects = declared;
            }
        }
        for effect in effects {
            if effect == Type::Named("ValidationError".to_string())
                && self.decorated_call_is_compile_time_validated(callee, args)
            {
                continue;
            }
            let synchronous = self.effect_reaches_the_caller_as_a_jump(callee);
            self.check_unhandled_effect(&effect, &format!("call to `{callee}`"), span, synchronous);
        }
    }

    /// Whether a call's declared effect reaches its caller as a jump.
    ///
    /// An `async` callee does not throw at its call site: the effect becomes a
    /// rejection of the promise it returns, which the awaiting path delivers to
    /// a `catch` correctly. Only a synchronous callee longjmps, and only that
    /// is what a suspending `try` fails to catch. The return type is the test
    /// rather than the `async` keyword so a native module function, whose
    /// declaration this compiler never sees, is classified the same way.
    fn effect_reaches_the_caller_as_a_jump(&self, callee: &str) -> bool {
        if self.async_fns.contains(callee) {
            return false;
        }
        let returns_promise = self
            .lookup(callee)
            .and_then(|symbol| value_type_to_type(&symbol.ty))
            .is_some_and(|ty| {
                matches!(transparent_type(&ty), Type::Function { ret, .. } if promise_payload(ret).is_some())
            });
        !returns_promise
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

    /// A synchronous error that leaves a `try` whose `catch` does not name it is
    /// carried by a jump, and a jump cannot wait for a `finally` that awaits:
    /// that `finally` would be skipped. `catching_try` is the `try` that handles
    /// the error, or `None` when it leaves the function.
    fn refuse_throw_past_awaiting_finally(
        &mut self,
        effect: &Type,
        operation: &str,
        span: Span,
        catching_try: Option<usize>,
    ) {
        // A `try` whose body suspends runs its `finally` before an error it does
        // not catch goes on: the guarded poll routes the jump there. A `try`
        // whose body does not suspend is lowered as a synchronous `try` whose
        // jump cannot wait, so passing an error through its `finally` would
        // skip it.
        let passed_from = catching_try.map_or(0, |index| index + 1);
        let skips_awaiting_finally = self
            .try_finally_suspends
            .iter()
            .zip(self.try_body_suspends.iter())
            .skip(passed_from)
            .any(|(finally_suspends, body_suspends)| *finally_suspends && !*body_suspends);
        if skips_awaiting_finally {
            self.error_at_with_help(
                "E3299",
                format!(
                    "{operation} may throw `{effect}` past a `finally` that awaits in a `try` whose body does not, which would not run"
                ),
                span,
                vec![
                    format!("catch `{effect}` in the `try` whose `finally` awaits, so that `finally` runs after the `catch`"),
                    "or move the `await` out of that `finally`".to_string(),
                ],
            );
        }
    }

    /// What a function used as a value may throw at the point it is called: a
    /// named function's `throws`, the `throws` a function type declares, or an
    /// arrow function's own `throws`. An `async` function throws nothing where
    /// it is called (its error becomes a rejection), so it contributes none.
    fn expression_function_effects(&self, expr: &Expr) -> Vec<Type> {
        match expr.kind() {
            ExprKind::Ident(name) => {
                let symbol_type = self
                    .lookup(name)
                    .and_then(|symbol| value_type_to_type(&symbol.ty));
                if let Some(Type::Throws { effects, .. }) = &symbol_type {
                    return effects.clone();
                }
                let names_a_function = symbol_type.as_ref().is_some_and(|ty| {
                    matches!(
                        transparent_type(ty),
                        Type::Function { .. } | Type::GenericFunction { .. }
                    )
                });
                if names_a_function && !self.async_fns.contains(name) {
                    self.fn_throws.get(name).cloned().unwrap_or_default()
                } else {
                    Vec::new()
                }
            }
            ExprKind::ArrowFn {
                is_async: false,
                throws,
                ..
            } => throws.clone(),
            _ => Vec::new(),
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

    fn decorated_call_is_compile_time_validated(&self, callee: &str, args: &[Expr]) -> bool {
        let Some(params) = self.fn_param_metadata.get(callee) else {
            return false;
        };
        let mut has_decorators = false;
        for (param, arg) in params.iter().zip(args) {
            if param.decorators.is_empty() {
                continue;
            }
            has_decorators = true;
            if !is_validator_literal(arg) {
                return false;
            }
        }
        has_decorators
    }

    /// Checks a method call on a dynamic map: `has(key)`, `delete(key)` and
    /// `keys()`. The receiver has already been resolved to a `Type::Map`.
    fn check_map_method(
        &mut self,
        object: &Expr,
        key: &Type,
        value: &Type,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        let _ = object;
        let (minimum, maximum, return_type) = match method {
            "set" => (
                2,
                2,
                Type::Map(Box::new(key.clone()), Box::new(value.clone())),
            ),
            "get" => (1, 1, Type::Optional(Box::new(value.clone()))),
            "getOrInsert" => (2, 2, Type::MutRef(Box::new(value.clone()))),
            "has" | "delete" => (1, 1, Type::Bool),
            "keys" => (0, 0, Type::Array(Box::new(key.clone()))),
            "values" => (0, 0, Type::Array(Box::new(value.clone()))),
            "entries" => (
                0,
                0,
                Type::Array(Box::new(Type::Tuple(vec![key.clone(), value.clone()]))),
            ),
            _ => {
                self.error(
                    "E0599",
                    format!(
                        "no method named `{method}` for a map; use `set`, `get`, `getOrInsert`, `has`, `delete`, `keys`, `values` or `entries` (iterate entries with `for...of`)"
                    ),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
        };
        if args.len() < minimum || args.len() > maximum {
            self.error(
                "E0061",
                format!(
                    "`{method}` expects {minimum} argument(s), but {} were provided",
                    args.len()
                ),
                Some(method),
            );
        }
        // The first argument is a key; `set` and `getOrInsert` take a value as
        // the second. `getOrInsert` is checked eagerly but generated lazily.
        for (index, arg) in args.iter().enumerate() {
            let expected = if index == 0 { key } else { value };
            let actual = self.check_expr_as(arg, expected);
            self.require_assignable(expected, &actual, method, "E0308");
        }
        ValueType::Known(return_type)
    }

    /// Type-checks a method call on a `Set`: `add`, `has`, `delete` and
    /// `values`. `add` returns the set for chaining.
    fn check_set_method(
        &mut self,
        _object: &Expr,
        element: &Type,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        let (minimum, maximum, return_type) = match method {
            "add" => (1, 1, Type::Set(Box::new(element.clone()))),
            "has" | "delete" => (1, 1, Type::Bool),
            "values" => (0, 0, Type::Array(Box::new(element.clone()))),
            _ => {
                self.error(
                    "E0599",
                    format!(
                        "no method named `{method}` for a set; use `add`, `has`, `delete` or `values`"
                    ),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
        };
        if args.len() < minimum || args.len() > maximum {
            self.error(
                "E0061",
                format!(
                    "`{method}` expects {minimum} argument(s), but {} were provided",
                    args.len()
                ),
                Some(method),
            );
        }
        for arg in args {
            let actual = self.check_expr_as(arg, element);
            self.require_assignable(element, &actual, method, "E0308");
        }
        ValueType::Known(return_type)
    }

    /// Type-checks a method call on a `UnionFind<T>`: `find`, `union`,
    /// `connected`, and `setCount`.
    fn check_union_find_method(
        &mut self,
        _object: &Expr,
        element: &Type,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        let (minimum, maximum, return_type) = match method {
            "find" => (1, 1, element.clone()),
            "union" | "connected" => (2, 2, Type::Bool),
            "setCount" => (0, 0, Type::Usize),
            _ => {
                self.error(
                    "E0599",
                    format!(
                        "no method named `{method}` for `UnionFind<{element}>`; use `find`, `union`, `connected`, or `setCount`"
                    ),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
        };
        if args.len() < minimum || args.len() > maximum {
            self.error(
                "E0061",
                format!(
                    "`{method}` expects {minimum} argument(s), but {} were provided",
                    args.len()
                ),
                Some(method),
            );
        }
        for arg in args {
            let actual = self.check_expr_as(arg, element);
            self.require_assignable(element, &actual, method, "E0308");
        }
        ValueType::Known(return_type)
    }

    fn check_binary_heap_method(
        &mut self,
        _object: &Expr,
        element: &Type,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        let (minimum, maximum, return_type) = match method {
            "push" => (1, 1, Type::Void),
            "pop" | "peek" => (0, 0, Type::Optional(Box::new(element.clone()))),
            "len" => (0, 0, Type::Usize),
            "isEmpty" => (0, 0, Type::Bool),
            "clear" => (0, 0, Type::Void),
            _ => {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for `BinaryHeap<{element}>`"),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
        };
        if args.len() < minimum || args.len() > maximum {
            self.error(
                "E0061",
                format!(
                    "`{method}` expects {minimum} argument(s), but {} were provided",
                    args.len()
                ),
                Some(method),
            );
        }
        for arg in args {
            let actual = self.check_expr_as(arg, element);
            self.require_assignable(element, &actual, method, "E0308");
        }
        ValueType::Known(return_type)
    }

    fn check_binomial_heap_method(
        &mut self,
        _object: &Expr,
        element: &Type,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        let (minimum, maximum, return_type) = match method {
            "push" => (1, 1, Type::Void),
            "pop" | "peek" => (0, 0, Type::Optional(Box::new(element.clone()))),
            "len" => (0, 0, Type::Usize),
            "isEmpty" => (0, 0, Type::Bool),
            "clear" => (0, 0, Type::Void),
            _ => {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for `BinomialHeap<{element}>`"),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
        };
        if args.len() < minimum || args.len() > maximum {
            self.error(
                "E0061",
                format!(
                    "`{method}` expects {minimum} argument(s), but {} were provided",
                    args.len()
                ),
                Some(method),
            );
        }
        for arg in args {
            let actual = self.check_expr_as(arg, element);
            self.require_assignable(element, &actual, method, "E0308");
        }
        ValueType::Known(return_type)
    }

    fn check_counter_method(
        &mut self,
        _object: &Expr,
        element: &Type,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        let i32_ty = Type::I32;
        let (minimum, maximum, return_type) = match method {
            "add" => (1, 2, Type::Void),
            "remove" => (1, 2, Type::Void),
            "count" => (1, 1, Type::I32),
            "mostCommon" => (
                1,
                1,
                Type::Array(Box::new(Type::Tuple(vec![element.clone(), Type::I32]))),
            ),
            "total" => (0, 0, Type::I32),
            "unique" => (0, 0, Type::Usize),
            "isEmpty" => (0, 0, Type::Bool),
            "clear" => (0, 0, Type::Void),
            _ => {
                self.error(
                    "E0599",
                    format!(
                        "no method named `{method}` for `Counter<{element}>`; use `add`, `remove`, `count`, `mostCommon`, `total`, `unique`, `isEmpty`, or `clear`"
                    ),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
        };
        if args.len() < minimum || args.len() > maximum {
            self.error(
                "E0061",
                format!(
                    "`{method}` expects {minimum} argument(s), but {} were provided",
                    args.len()
                ),
                Some(method),
            );
        }
        match method {
            "add" | "remove" => {
                if let Some(item_arg) = args.first() {
                    let actual = self.check_expr_as(item_arg, element);
                    self.require_assignable(element, &actual, method, "E0308");
                }
                if let Some(count_arg) = args.get(1) {
                    let actual = self.check_expr_as(count_arg, &i32_ty);
                    self.require_assignable(&i32_ty, &actual, method, "E0308");
                }
            }
            "count" => {
                if let Some(item_arg) = args.first() {
                    let actual = self.check_expr_as(item_arg, element);
                    self.require_assignable(element, &actual, method, "E0308");
                }
            }
            "mostCommon" => {
                if let Some(k_arg) = args.first() {
                    let actual = self.check_expr_as(k_arg, &Type::Usize);
                    self.require_assignable(&Type::Usize, &actual, method, "E0308");
                }
            }
            _ => {}
        }
        ValueType::Known(return_type)
    }

    fn check_deque_method(
        &mut self,
        _object: &Expr,
        element: &Type,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        let (minimum, maximum, return_type) = match method {
            "pushFront" | "pushBack" => (1, 1, Type::Void),
            "popFront" | "popBack" => (0, 0, Type::Optional(Box::new(element.clone()))),
            "peekFront" | "peekBack" => (0, 0, Type::Optional(Box::new(element.clone()))),
            "len" => (0, 0, Type::Usize),
            "isEmpty" => (0, 0, Type::Bool),
            "clear" => (0, 0, Type::Void),
            _ => {
                self.error(
                    "E0599",
                    format!(
                        "no method named `{method}` for `Deque<{element}>`; use `pushFront`, `pushBack`, `popFront`, `popBack`, `peekFront`, `peekBack`, `len`, `isEmpty`, or `clear`"
                    ),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
        };
        if args.len() < minimum || args.len() > maximum {
            self.error(
                "E0061",
                format!(
                    "`{method}` expects {minimum} argument(s), but {} were provided",
                    args.len()
                ),
                Some(method),
            );
        }
        match method {
            "pushFront" | "pushBack" => {
                if let Some(item_arg) = args.first() {
                    let actual = self.check_expr_as(item_arg, element);
                    self.require_assignable(element, &actual, method, "E0308");
                }
            }
            _ => {}
        }
        ValueType::Known(return_type)
    }

    fn check_fenwick_tree_method(
        &mut self,
        _object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        let usize_ty = Type::Usize;
        let (minimum, maximum, return_type) = match method {
            "add" => (2, 2, Type::Void),
            "sum" => (1, 1, Type::I32),
            "len" => (0, 0, Type::Usize),
            "isEmpty" => (0, 0, Type::Bool),
            _ => {
                self.error(
                    "E0599",
                    format!(
                        "no method named `{method}` for `FenwickTree`; use `add`, `sum`, `len`, or `isEmpty`"
                    ),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
        };
        if args.len() < minimum || args.len() > maximum {
            self.error(
                "E0061",
                format!(
                    "`{method}` expects {minimum} argument(s), but {} were provided",
                    args.len()
                ),
                Some(method),
            );
        }
        match method {
            "add" => {
                if let Some(index_arg) = args.first() {
                    let actual = self.check_expr_as(index_arg, &usize_ty);
                    self.require_assignable(&usize_ty, &actual, method, "E0308");
                }
                if let Some(delta_arg) = args.get(1) {
                    let actual = self.check_expr_as(delta_arg, &Type::I32);
                    self.require_assignable(&Type::I32, &actual, method, "E0308");
                }
            }
            "sum" => {
                if let Some(index_arg) = args.first() {
                    let actual = self.check_expr_as(index_arg, &usize_ty);
                    self.require_assignable(&usize_ty, &actual, method, "E0308");
                }
            }
            _ => {}
        }
        ValueType::Known(return_type)
    }

    fn check_bubble_sort_method(&mut self, method: &str, args: &[Expr]) -> ValueType {
        let return_type = match method {
            "step" | "done" | "swapped" => Type::Bool,
            "run" | "values" => Type::Array(Box::new(Type::I32)),
            "left" | "right" | "pass" | "comparisons" | "swaps" => Type::Usize,
            "reset" => Type::Void,
            _ => {
                self.error(
                    "E0599",
                    format!(
                        "no method named `{method}` for `BubbleSort`; use `step`, `run`, `values`, `done`, `left`, `right`, `swapped`, `pass`, `comparisons`, `swaps`, or `reset`"
                    ),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
        };
        if !args.is_empty() {
            self.error(
                "E0061",
                format!(
                    "`{method}` expects 0 arguments, but {} were provided",
                    args.len()
                ),
                Some(method),
            );
            for arg in args {
                self.check_expr(arg);
            }
        }
        ValueType::Known(return_type)
    }

    fn check_segment_tree_method(
        &mut self,
        _object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        let usize_ty = Type::Usize;
        let (minimum, maximum, return_type) = match method {
            "update" => (2, 2, Type::Void),
            "query" => (2, 2, Type::I32),
            "len" => (0, 0, Type::Usize),
            "isEmpty" => (0, 0, Type::Bool),
            _ => {
                self.error(
                    "E0599",
                    format!(
                        "no method named `{method}` for `SegmentTree`; use `update`, `query`, `len`, or `isEmpty`"
                    ),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
        };
        if args.len() < minimum || args.len() > maximum {
            self.error(
                "E0061",
                format!(
                    "`{method}` expects {minimum} argument(s), but {} were provided",
                    args.len()
                ),
                Some(method),
            );
        }
        match method {
            "update" => {
                if let Some(index_arg) = args.first() {
                    let actual = self.check_expr_as(index_arg, &usize_ty);
                    self.require_assignable(&usize_ty, &actual, method, "E0308");
                }
                if let Some(value_arg) = args.get(1) {
                    let actual = self.check_expr_as(value_arg, &Type::I32);
                    self.require_assignable(&Type::I32, &actual, method, "E0308");
                }
            }
            "query" => {
                for arg in args {
                    let actual = self.check_expr_as(arg, &usize_ty);
                    self.require_assignable(&usize_ty, &actual, method, "E0308");
                }
            }
            _ => {}
        }
        ValueType::Known(return_type)
    }

    fn check_segment_tree_lazy_method(
        &mut self,
        _object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        let usize_ty = Type::Usize;
        let (minimum, maximum, return_type) = match method {
            "updateRange" => (3, 3, Type::Void),
            "query" => (2, 2, Type::I32),
            "len" => (0, 0, Type::Usize),
            "isEmpty" => (0, 0, Type::Bool),
            _ => {
                self.error(
                    "E0599",
                    format!(
                        "no method named `{method}` for `SegmentTreeLazy`; use `updateRange`, `query`, `len`, or `isEmpty`"
                    ),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
        };
        if args.len() < minimum || args.len() > maximum {
            self.error(
                "E0061",
                format!(
                    "`{method}` expects {minimum} argument(s), but {} were provided",
                    args.len()
                ),
                Some(method),
            );
        }
        match method {
            "updateRange" => {
                for arg in args.iter().take(2) {
                    let actual = self.check_expr_as(arg, &usize_ty);
                    self.require_assignable(&usize_ty, &actual, method, "E0308");
                }
                if let Some(delta_arg) = args.get(2) {
                    let actual = self.check_expr_as(delta_arg, &Type::I32);
                    self.require_assignable(&Type::I32, &actual, method, "E0308");
                }
            }
            "query" => {
                for arg in args {
                    let actual = self.check_expr_as(arg, &usize_ty);
                    self.require_assignable(&usize_ty, &actual, method, "E0308");
                }
            }
            _ => {}
        }
        ValueType::Known(return_type)
    }

    fn check_sparse_table_method(
        &mut self,
        _object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        let usize_ty = Type::Usize;
        let (minimum, maximum, return_type) = match method {
            "query" => (2, 2, Type::I32),
            "len" => (0, 0, Type::Usize),
            "isEmpty" => (0, 0, Type::Bool),
            _ => {
                self.error(
                    "E0599",
                    format!(
                        "no method named `{method}` for `SparseTable`; use `query`, `len`, or `isEmpty`"
                    ),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
        };
        if args.len() < minimum || args.len() > maximum {
            self.error(
                "E0061",
                format!(
                    "`{method}` expects {minimum} argument(s), but {} were provided",
                    args.len()
                ),
                Some(method),
            );
        }
        if method == "query" {
            for arg in args {
                let actual = self.check_expr_as(arg, &usize_ty);
                self.require_assignable(&usize_ty, &actual, method, "E0308");
            }
        }
        ValueType::Known(return_type)
    }

    fn check_bit_set_method(&mut self, _object: &Expr, method: &str, args: &[Expr]) -> ValueType {
        let usize_ty = Type::Usize;
        let (minimum, maximum, return_type) = match method {
            "set" => (1, 2, Type::Void),
            "flip" => (1, 1, Type::Void),
            "clear" => (0, 0, Type::Void),
            "get" => (1, 1, Type::Bool),
            "count" => (0, 0, Type::Usize),
            "isEmpty" => (0, 0, Type::Bool),
            "isSubset" | "isSuperset" => (1, 1, Type::Bool),
            "union" | "intersection" | "difference" => (1, 1, Type::BitSet),
            "complement" => (0, 0, Type::BitSet),
            _ => {
                self.error(
                    "E0599",
                    format!(
                        "no method named `{method}` for `BitSet`; use `set`, `flip`, `clear`, `get`, `count`, `isEmpty`, `isSubset`, `isSuperset`, `union`, `intersection`, `difference`, or `complement`"
                    ),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
        };
        if args.len() < minimum || args.len() > maximum {
            self.error(
                "E0061",
                format!(
                    "`{method}` expects {minimum} argument(s), but {} were provided",
                    args.len()
                ),
                Some(method),
            );
        }
        match method {
            "set" => {
                if let Some(index_arg) = args.first() {
                    let actual = self.check_expr_as(index_arg, &usize_ty);
                    self.require_assignable(&usize_ty, &actual, method, "E0308");
                }
                if let Some(value_arg) = args.get(1) {
                    let actual = self.check_expr_as(value_arg, &Type::Bool);
                    self.require_assignable(&Type::Bool, &actual, method, "E0308");
                }
            }
            "flip" | "get" => {
                if let Some(index_arg) = args.first() {
                    let actual = self.check_expr_as(index_arg, &usize_ty);
                    self.require_assignable(&usize_ty, &actual, method, "E0308");
                }
            }
            "isSubset" | "isSuperset" | "union" | "intersection" | "difference" => {
                if let Some(other_arg) = args.first() {
                    let actual = self.check_expr_as(other_arg, &Type::BitSet);
                    self.require_assignable(&Type::BitSet, &actual, method, "E0308");
                }
            }
            _ => {}
        }
        ValueType::Known(return_type)
    }

    fn check_trie_method(&mut self, _object: &Expr, method: &str, args: &[Expr]) -> ValueType {
        let (minimum, maximum, return_type) = match method {
            "insert" => (1, 1, Type::Void),
            "search" | "startsWith" => (1, 1, Type::Bool),
            "len" => (0, 0, Type::Usize),
            "isEmpty" => (0, 0, Type::Bool),
            "clear" => (0, 0, Type::Void),
            _ => {
                self.error(
                    "E0599",
                    format!(
                        "no method named `{method}` for `Trie`; use `insert`, `search`, `startsWith`, `len`, `isEmpty`, or `clear`"
                    ),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
        };
        if args.len() < minimum || args.len() > maximum {
            self.error(
                "E0061",
                format!(
                    "`{method}` expects {minimum} argument(s), but {} were provided",
                    args.len()
                ),
                Some(method),
            );
        }
        match method {
            "insert" | "search" | "startsWith" => {
                if let Some(word_arg) = args.first() {
                    let actual = self.check_expr_as(word_arg, &Type::Str);
                    self.require_assignable(&Type::Str, &actual, method, "E0308");
                }
            }
            _ => {}
        }
        ValueType::Known(return_type)
    }

    fn check_suffix_tree_method(
        &mut self,
        _object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        let (minimum, maximum, return_type) = match method {
            "getSuffixArray" => (0, 0, Type::Array(Box::new(Type::Usize))),
            _ => {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for `SuffixTree`; use `getSuffixArray`"),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
        };
        if args.len() < minimum || args.len() > maximum {
            self.error(
                "E0061",
                format!(
                    "`{method}` expects {minimum} argument(s), but {} were provided",
                    args.len()
                ),
                Some(method),
            );
        }
        ValueType::Known(return_type)
    }

    fn check_lca_method(&mut self, _object: &Expr, method: &str, args: &[Expr]) -> ValueType {
        let (minimum, maximum, return_type) = match method {
            "query" => (2, 2, Type::Usize),
            _ => {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for `Lca`; use `query`"),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
        };
        if args.len() < minimum || args.len() > maximum {
            self.error(
                "E0061",
                format!(
                    "`{method}` expects {minimum} argument(s), but {} were provided",
                    args.len()
                ),
                Some(method),
            );
        }
        for arg in args.iter().take(maximum) {
            let actual = self.check_expr_as(arg, &Type::Usize);
            self.require_assignable(&Type::Usize, &actual, method, "E0308");
        }
        ValueType::Known(return_type)
    }

    fn check_hld_method(&mut self, _object: &Expr, method: &str, args: &[Expr]) -> ValueType {
        let range_type = Type::Array(Box::new(Type::Tuple(vec![Type::Usize, Type::Usize])));
        let (minimum, maximum, return_type, arg_types) = match method {
            "queryPath" => (2, 2, range_type, vec![Type::Usize, Type::Usize]),
            "position" => (1, 1, Type::Usize, vec![Type::Usize]),
            "head" => (1, 1, Type::Usize, vec![Type::Usize]),
            _ => {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for `Hld`; use `queryPath`"),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
        };
        if args.len() < minimum || args.len() > maximum {
            self.error(
                "E0061",
                format!(
                    "`{method}` expects {minimum} argument(s), but {} were provided",
                    args.len()
                ),
                Some(method),
            );
        }
        for (arg, expected) in args.iter().zip(arg_types.iter()) {
            let actual = self.check_expr_as(arg, expected);
            self.require_assignable(expected, &actual, method, "E0308");
        }
        ValueType::Known(return_type)
    }

    fn check_centroid_method(&mut self, _object: &Expr, method: &str, args: &[Expr]) -> ValueType {
        let parent_type = Type::Optional(Box::new(Type::Usize));
        let (minimum, maximum, return_type, arg_types) = match method {
            "parentOf" => (1, 1, parent_type, vec![Type::Usize]),
            "depth" => (1, 1, Type::Usize, vec![Type::Usize]),
            _ => {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for `Centroid`; use `parentOf`"),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
        };
        if args.len() < minimum || args.len() > maximum {
            self.error(
                "E0061",
                format!(
                    "`{method}` expects {minimum} argument(s), but {} were provided",
                    args.len()
                ),
                Some(method),
            );
        }
        for (arg, expected) in args.iter().zip(arg_types.iter()) {
            let actual = self.check_expr_as(arg, expected);
            self.require_assignable(expected, &actual, method, "E0308");
        }
        ValueType::Known(return_type)
    }

    fn check_bloom_filter_method(
        &mut self,
        _object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        let (minimum, maximum, return_type, arg_types) = match method {
            "insert" => (1, 1, Type::Void, vec![Type::Str]),
            "contains" => (1, 1, Type::Bool, vec![Type::Str]),
            _ => {
                self.error(
                    "E0599",
                    format!(
                        "no method named `{method}` for `BloomFilter`; use `insert` or `contains`"
                    ),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
        };
        if args.len() < minimum || args.len() > maximum {
            self.error(
                "E0061",
                format!(
                    "`{method}` expects {minimum} argument(s), but {} were provided",
                    args.len()
                ),
                Some(method),
            );
        }
        for (arg, expected) in args.iter().zip(arg_types.iter()) {
            let actual = self.check_expr_as(arg, expected);
            self.require_assignable(expected, &actual, method, "E0308");
        }
        ValueType::Known(return_type)
    }

    fn check_linked_list_method(
        &mut self,
        _object: &Expr,
        element: &Type,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        let (minimum, maximum, return_type) = match method {
            "pushFront" | "pushBack" => (1, 1, Type::Void),
            "popFront" | "popBack" | "front" | "back" => {
                (0, 0, Type::Optional(Box::new(element.clone())))
            }
            "len" => (0, 0, Type::Usize),
            "isEmpty" => (0, 0, Type::Bool),
            "clear" => (0, 0, Type::Void),
            _ => {
                self.error(
                    "E0599",
                    format!(
                        "no method named `{method}` for `LinkedList<{element}>`; use `pushFront`, `pushBack`, `popFront`, `popBack`, `front`, `back`, `len`, `isEmpty`, or `clear`"
                    ),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
        };
        if args.len() < minimum || args.len() > maximum {
            self.error(
                "E0061",
                format!(
                    "`{method}` expects {minimum} argument(s), but {} were provided",
                    args.len()
                ),
                Some(method),
            );
        }
        match method {
            "pushFront" | "pushBack" => {
                if let Some(item_arg) = args.first() {
                    let actual = self.check_expr_as(item_arg, element);
                    self.require_assignable(element, &actual, method, "E0308");
                }
            }
            _ => {}
        }
        ValueType::Known(return_type)
    }

    fn check_double_linked_list_method(
        &mut self,
        _object: &Expr,
        element: &Type,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        let (minimum, maximum, return_type) = match method {
            "pushFront" | "pushBack" => (1, 1, Type::Void),
            "popFront" | "popBack" | "front" | "back" => {
                (0, 0, Type::Optional(Box::new(element.clone())))
            }
            "len" => (0, 0, Type::Usize),
            "isEmpty" => (0, 0, Type::Bool),
            "clear" => (0, 0, Type::Void),
            _ => {
                self.error(
                    "E0599",
                    format!(
                        "no method named `{method}` for `DoubleLinkedList<{element}>`; use `pushFront`, `pushBack`, `popFront`, `popBack`, `front`, `back`, `len`, `isEmpty`, or `clear`"
                    ),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
        };
        if args.len() < minimum || args.len() > maximum {
            self.error(
                "E0061",
                format!(
                    "`{method}` expects {minimum} argument(s), but {} were provided",
                    args.len()
                ),
                Some(method),
            );
        }
        match method {
            "pushFront" | "pushBack" => {
                if let Some(item_arg) = args.first() {
                    let actual = self.check_expr_as(item_arg, element);
                    self.require_assignable(element, &actual, method, "E0308");
                }
            }
            _ => {}
        }
        ValueType::Known(return_type)
    }

    fn check_ordered_tree_method(
        &mut self,
        _object: &Expr,
        element: &Type,
        type_name: &str,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        let (minimum, maximum, return_type) = match method {
            "insert" => (1, 1, Type::Void),
            "contains" => (1, 1, Type::Bool),
            "len" => (0, 0, Type::Usize),
            "isEmpty" => (0, 0, Type::Bool),
            _ => {
                self.error(
                    "E0599",
                    format!(
                        "no method named `{method}` for `{type_name}<{element}>`; use `insert`, `contains`, `len`, or `isEmpty`"
                    ),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
        };
        if args.len() < minimum || args.len() > maximum {
            self.error(
                "E0061",
                format!(
                    "`{method}` expects {minimum} argument(s), but {} were provided",
                    args.len()
                ),
                Some(method),
            );
        }
        if method == "insert" || method == "contains" {
            if let Some(item_arg) = args.first() {
                let actual = self.check_expr_as(item_arg, element);
                self.require_assignable(element, &actual, method, "E0308");
            }
        }
        ValueType::Known(return_type)
    }

    fn check_sorted_set_method(
        &mut self,
        _object: &Expr,
        element: &Type,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        let (minimum, maximum, return_type) = match method {
            "insert" | "remove" | "contains" => (1, 1, Type::Bool),
            "min" | "max" => (0, 0, Type::Optional(Box::new(element.clone()))),
            "len" => (0, 0, Type::Usize),
            "isEmpty" => (0, 0, Type::Bool),
            "clear" => (0, 0, Type::Void),
            _ => {
                self.error(
                    "E0599",
                    format!(
                        "no method named `{method}` for `SortedSet<{element}>`; use `insert`, `remove`, `contains`, `min`, `max`, `len`, `isEmpty`, or `clear`"
                    ),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
        };
        if args.len() < minimum || args.len() > maximum {
            self.error(
                "E0061",
                format!(
                    "`{method}` expects {minimum} argument(s), but {} were provided",
                    args.len()
                ),
                Some(method),
            );
        }
        if method == "insert" || method == "remove" || method == "contains" {
            if let Some(item_arg) = args.first() {
                let actual = self.check_expr_as(item_arg, element);
                self.require_assignable(element, &actual, method, "E0308");
            }
        }
        ValueType::Known(return_type)
    }

    fn check_skip_list_method(
        &mut self,
        _object: &Expr,
        element: &Type,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        let (minimum, maximum, return_type) = match method {
            "insert" | "remove" | "contains" => (1, 1, Type::Bool),
            "min" | "max" => (0, 0, Type::Optional(Box::new(element.clone()))),
            "len" => (0, 0, Type::Usize),
            "isEmpty" => (0, 0, Type::Bool),
            "clear" => (0, 0, Type::Void),
            _ => {
                self.error(
                    "E0599",
                    format!(
                        "no method named `{method}` for `SkipList<{element}>`; use `insert`, `remove`, `contains`, `min`, `max`, `len`, `isEmpty`, or `clear`"
                    ),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
        };
        if args.len() < minimum || args.len() > maximum {
            self.error(
                "E0061",
                format!(
                    "`{method}` expects {minimum} argument(s), but {} were provided",
                    args.len()
                ),
                Some(method),
            );
        }
        if method == "insert" || method == "remove" || method == "contains" {
            if let Some(item_arg) = args.first() {
                let actual = self.check_expr_as(item_arg, element);
                self.require_assignable(element, &actual, method, "E0308");
            }
        }
        ValueType::Known(return_type)
    }

    fn check_sorted_map_method(
        &mut self,
        _object: &Expr,
        key: &Type,
        value: &Type,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        let (minimum, maximum, return_type) = match method {
            "set" => (2, 2, Type::Void),
            "get" => (1, 1, Type::Optional(Box::new(value.clone()))),
            "has" | "delete" => (1, 1, Type::Bool),
            "min" | "max" => (0, 0, Type::Optional(Box::new(key.clone()))),
            "len" => (0, 0, Type::Usize),
            "isEmpty" => (0, 0, Type::Bool),
            "clear" => (0, 0, Type::Void),
            _ => {
                self.error(
                    "E0599",
                    format!(
                        "no method named `{method}` for `SortedMap<{key}, {value}>`; use `set`, `get`, `has`, `delete`, `min`, `max`, `len`, `isEmpty`, or `clear`"
                    ),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
        };
        if args.len() < minimum || args.len() > maximum {
            self.error(
                "E0061",
                format!(
                    "`{method}` expects {minimum} argument(s), but {} were provided",
                    args.len()
                ),
                Some(method),
            );
        }
        if method == "set" {
            if let Some(key_arg) = args.first() {
                let actual = self.check_expr_as(key_arg, key);
                self.require_assignable(key, &actual, method, "E0308");
            }
            if let Some(value_arg) = args.get(1) {
                let actual = self.check_expr_as(value_arg, value);
                self.require_assignable(value, &actual, method, "E0308");
            }
        } else if method == "get" || method == "has" || method == "delete" {
            if let Some(key_arg) = args.first() {
                let actual = self.check_expr_as(key_arg, key);
                self.require_assignable(key, &actual, method, "E0308");
            }
        }
        ValueType::Known(return_type)
    }

    fn check_graph_method(
        &mut self,
        _object: &Expr,
        node: &Type,
        weight: &Type,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        let (minimum, maximum, return_type) = match method {
            "addEdge" => (3, 3, Type::Void),
            "addNode" => (1, 1, Type::Void),
            "removeNode" | "hasNode" => (1, 1, Type::Bool),
            "removeEdge" | "hasEdge" => (2, 2, Type::Bool),
            "edge" => (2, 2, Type::Optional(Box::new(weight.clone()))),
            "neighbors" => (1, 1, Type::Array(Box::new(node.clone()))),
            "degree" => (1, 1, Type::Usize),
            "nodeCount" | "edgeCount" => (0, 0, Type::Usize),
            "isEmpty" => (0, 0, Type::Bool),
            "nodes" => (0, 0, Type::Array(Box::new(node.clone()))),
            "edges" => (
                0,
                0,
                Type::Array(Box::new(Type::Tuple(vec![
                    node.clone(),
                    node.clone(),
                    weight.clone(),
                ]))),
            ),
            "reverse" => (
                0,
                0,
                Type::Graph(Box::new(node.clone()), Box::new(weight.clone())),
            ),
            "toDot" | "toString" => (0, 0, Type::Str),
            "mapEdges" => {
                let callback = match args.first() {
                    Some(callback) => callback,
                    None => {
                        self.error(
                            "E0061",
                            format!(
                                "`{method}` expects 1 argument, but {} were provided",
                                args.len()
                            ),
                            Some(method),
                        );
                        return ValueType::Error;
                    }
                };
                let new_weight = self
                    .check_array_callback(callback, &[weight.clone()], &Type::Infer, method)
                    .unwrap_or(weight.clone());
                if !is_numeric_type(&new_weight) {
                    self.error(
                        "E0277",
                        format!("`{method}` callback must return a numeric weight type, found `{new_weight}`"),
                        Some(method),
                    );
                    return ValueType::Error;
                }
                (
                    1,
                    1,
                    Type::Graph(Box::new(node.clone()), Box::new(new_weight)),
                )
            }
            "mapNodes" => {
                let callback = match args.first() {
                    Some(callback) => callback,
                    None => {
                        self.error(
                            "E0061",
                            format!(
                                "`{method}` expects 1 argument, but {} were provided",
                                args.len()
                            ),
                            Some(method),
                        );
                        return ValueType::Error;
                    }
                };
                let new_node = self
                    .check_array_callback(callback, &[node.clone()], &Type::Infer, method)
                    .unwrap_or(node.clone());
                if !ordered_tree_element_allowed(&new_node) {
                    self.error(
                        "E0277",
                        format!("`{method}` callback must return an ordered node type, found `{new_node}`"),
                        Some(method),
                    );
                    return ValueType::Error;
                }
                (
                    1,
                    1,
                    Type::Graph(Box::new(new_node), Box::new(weight.clone())),
                )
            }
            _ => {
                self.error(
                    "E0599",
                    format!(
                        "no method named `{method}` for `Graph<{node}, {weight}>`; use `addEdge`, `addNode`, `removeNode`, `removeEdge`, `hasNode`, `hasEdge`, `edge`, `neighbors`, `degree`, `nodeCount`, `edgeCount`, `isEmpty`, `nodes`, `edges`, `reverse`, `mapEdges`, `mapNodes`, `toDot`, or `toString`"
                    ),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
        };
        if args.len() < minimum || args.len() > maximum {
            self.error(
                "E0061",
                format!(
                    "`{method}` expects {minimum} argument(s), but {} were provided",
                    args.len()
                ),
                Some(method),
            );
        }
        match method {
            "addEdge" => {
                for (index, arg) in args.iter().enumerate() {
                    let expected = if index < 2 { node } else { weight };
                    let actual = self.check_expr_as(arg, expected);
                    self.require_assignable(expected, &actual, method, "E0308");
                }
            }
            "addNode" | "removeNode" | "hasNode" | "neighbors" | "degree" => {
                if let Some(arg) = args.first() {
                    let actual = self.check_expr_as(arg, node);
                    self.require_assignable(node, &actual, method, "E0308");
                }
            }
            "removeEdge" | "hasEdge" | "edge" => {
                for arg in args.iter().take(2) {
                    let actual = self.check_expr_as(arg, node);
                    self.require_assignable(node, &actual, method, "E0308");
                }
            }
            _ => {}
        }
        ValueType::Known(return_type)
    }

    fn check_algorithm_static_method(
        &mut self,
        type_name: &str,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        if method != "fromArray" {
            self.error(
                "E0599",
                format!("no static method named `{method}` on `{type_name}`; use `fromArray`"),
                Some(method),
            );
            for arg in args {
                self.check_expr(arg);
            }
            return ValueType::Error;
        }
        if args.len() != 1 {
            self.error(
                "E0061",
                format!(
                    "`{type_name}.fromArray` expects 1 argument, but {} were provided",
                    args.len()
                ),
                Some(method),
            );
        }
        let source = args.first();
        let source_ty = source.map(|arg| self.check_expr(arg));
        // Array literals surface as `ValueType::Array`, declared arrays as
        // `Known(Type::Array(_))`; `value_type_to_type` normalizes both so
        // `[1, 2, 3]` and `xs: usize[]` are treated alike.
        let source_as_type = source_ty.as_ref().and_then(value_type_to_type);
        let array_element = source_as_type.as_ref().and_then(|ty| match ty {
            Type::Array(element) => Some(element.as_ref().clone()),
            _ => None,
        });
        if let Some(ty) = &source_ty {
            if !matches!(value_type_to_type(ty), Some(Type::Array(_))) {
                self.error(
                    "E0277",
                    format!("`{type_name}.fromArray` requires an array argument"),
                    expression_subject(source.as_ref().unwrap()).or(Some(method)),
                );
            }
        }
        match type_name {
            "BitSet" => {
                if let Some(element) = &array_element {
                    self.require_assignable(
                        &Type::Usize,
                        &ValueType::Known(element.clone()),
                        method,
                        "E0308",
                    );
                }
                ValueType::Known(Type::BitSet)
            }
            "LinkedList" => {
                let element = array_element.unwrap_or(Type::Unknown);
                if element == Type::Unknown {
                    self.error(
                        "E0282",
                        "cannot infer element type of `LinkedList.fromArray`; the array argument must have a settled element type"
                            .to_string(),
                        source.and_then(expression_subject),
                    );
                }
                ValueType::Known(Type::LinkedList(Box::new(element)))
            }
            "DoubleLinkedList" => {
                let element = array_element.unwrap_or(Type::Unknown);
                if element == Type::Unknown {
                    self.error(
                        "E0282",
                        "cannot infer element type of `DoubleLinkedList.fromArray`; the array argument must have a settled element type"
                            .to_string(),
                        source.and_then(expression_subject),
                    );
                }
                ValueType::Known(Type::DoubleLinkedList(Box::new(element)))
            }
            _ => ValueType::Error,
        }
    }

    fn check_range_method(
        &mut self,
        _object: &Expr,
        element: &Type,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        if method != "contains" {
            self.error(
                "E0599",
                format!("no method named `{method}` for a Range; use `contains`"),
                Some(method),
            );
            for arg in args {
                self.check_expr(arg);
            }
            return ValueType::Error;
        }
        if args.len() != 1 {
            self.error(
                "E0061",
                format!(
                    "`{method}` expects 1 argument(s), but {} were provided",
                    args.len()
                ),
                Some(method),
            );
        }
        for arg in args {
            let actual = self.check_expr_as(arg, element);
            self.require_assignable(element, &actual, method, "E0308");
        }
        ValueType::Known(Type::Bool)
    }

    fn check_promise_static_method(
        &mut self,
        method: &str,
        type_args: &[Type],
        args: &[Expr],
    ) -> ValueType {
        if type_args.len() > 1 {
            self.error(
                "E0107",
                format!(
                    "`Promise.{method}` expects at most 1 type argument, but {} were provided",
                    type_args.len()
                ),
                Some(method),
            );
        }
        let explicit_payload = type_args.first().cloned();
        match method {
            "resolve" => {
                if args.len() > 1 {
                    self.error(
                        "E0061",
                        format!(
                            "`Promise.resolve` expects at most 1 argument, but {} were provided",
                            args.len()
                        ),
                        Some(method),
                    );
                }
                let inferred = match (args.first(), type_args.first()) {
                    (Some(argument), Some(expected)) => {
                        let actual = self.check_expr_as(argument, expected);
                        self.require_assignable(
                            expected,
                            &actual,
                            "Promise.resolve value",
                            "E0308",
                        );
                        expected.clone()
                    }
                    (Some(argument), None) => {
                        value_type_to_type(&self.check_expr(argument)).unwrap_or(Type::Unknown)
                    }
                    (None, _) => Type::Void,
                };
                let payload = explicit_payload
                    .unwrap_or_else(|| promise_payload(&inferred).cloned().unwrap_or(inferred));
                ValueType::Known(promise_of(
                    promise_payload(&payload).cloned().unwrap_or(payload),
                ))
            }
            "reject" => {
                if args.len() != 1 {
                    self.error(
                        "E0061",
                        format!(
                            "`Promise.reject` expects 1 argument, but {} were provided",
                            args.len()
                        ),
                        Some(method),
                    );
                }
                let reason = Type::Union(vec![
                    Type::Named("Error".to_string()),
                    Type::Named("AggregateError".to_string()),
                ]);
                for argument in args {
                    let actual = self.check_expr_as(argument, &reason);
                    self.require_assignable(&reason, &actual, "Promise.reject reason", "E0308");
                }
                ValueType::Known(promise_of(explicit_payload.unwrap_or(Type::Unknown)))
            }
            "all" | "race" | "allSettled" | "any" => {
                if args.len() != 1 {
                    self.error(
                        "E0061",
                        format!(
                            "`Promise.{method}` expects 1 argument, but {} were provided",
                            args.len()
                        ),
                        Some(method),
                    );
                }
                let inferred_payload = args
                    .first()
                    .map(|argument| self.check_expr(argument))
                    .and_then(|value| value_type_to_type(&value))
                    .and_then(|value| match value {
                        Type::Array(element) => promise_payload(&element).cloned(),
                        _ => None,
                    })
                    .unwrap_or(Type::Unknown);
                let payload = explicit_payload.unwrap_or(inferred_payload);
                let result = match method {
                    "all" => Type::Array(Box::new(payload)),
                    "allSettled" => Type::Array(Box::new(promise_settled_result(payload))),
                    "race" | "any" => payload,
                    _ => unreachable!(),
                };
                ValueType::Known(promise_of(result))
            }
            "withResolvers" => {
                if !args.is_empty() {
                    self.error(
                        "E0061",
                        format!(
                            "`Promise.withResolvers` expects 0 arguments, but {} were provided",
                            args.len()
                        ),
                        Some(method),
                    );
                }
                let payload = explicit_payload.unwrap_or(Type::Unknown);
                ValueType::Known(Type::Object(vec![
                    native_field("promise", promise_of(payload.clone())),
                    native_field(
                        "resolve",
                        Type::Function {
                            params: vec![payload],
                            ret: Box::new(Type::Void),
                        },
                    ),
                    native_field(
                        "reject",
                        Type::Function {
                            params: vec![Type::Named("Error".to_string())],
                            ret: Box::new(Type::Void),
                        },
                    ),
                ]))
            }
            _ => {
                self.error(
                    "E0599",
                    format!("no static Promise method named `{method}`"),
                    Some(method),
                );
                for argument in args {
                    self.check_expr(argument);
                }
                ValueType::Error
            }
        }
    }

    fn check_promise_instance_method(
        &mut self,
        payload: &Type,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        if args.len() != 1 {
            self.error(
                "E0061",
                format!(
                    "`Promise.{method}` expects 1 argument, but {} were provided",
                    args.len()
                ),
                Some(method),
            );
        }
        match method {
            "then" => {
                let callback_return = args
                    .first()
                    .map(|callback| {
                        self.check_expr_as(
                            callback,
                            &Type::Function {
                                params: if matches!(payload, Type::Void) {
                                    Vec::new()
                                } else {
                                    vec![payload.clone()]
                                },
                                ret: Box::new(Type::Infer),
                            },
                        )
                    })
                    .and_then(function_return_type)
                    .unwrap_or(Type::Unknown);
                ValueType::Known(promise_of(
                    promise_payload(&callback_return)
                        .cloned()
                        .unwrap_or(callback_return),
                ))
            }
            "catch" => {
                let callback_return = args
                    .first()
                    .map(|callback| {
                        self.check_expr_as(
                            callback,
                            &Type::Function {
                                params: vec![Type::Named("Error".to_string())],
                                ret: Box::new(Type::Infer),
                            },
                        )
                    })
                    .and_then(function_return_type)
                    .unwrap_or(Type::Unknown);
                let callback_payload = promise_payload(&callback_return)
                    .cloned()
                    .unwrap_or(callback_return);
                ValueType::Known(promise_of(if callback_payload == *payload {
                    payload.clone()
                } else {
                    Type::Union(vec![payload.clone(), callback_payload])
                }))
            }
            "finally" => {
                for callback in args {
                    self.check_expr_as(
                        callback,
                        &Type::Function {
                            params: Vec::new(),
                            ret: Box::new(Type::Infer),
                        },
                    );
                }
                ValueType::Known(promise_of(payload.clone()))
            }
            _ => {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for `Promise<{payload}>`"),
                    Some(method),
                );
                for argument in args {
                    self.check_expr(argument);
                }
                ValueType::Error
            }
        }
    }

    fn check_join_handle_instance_method(
        &mut self,
        payload: &Type,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        if !args.is_empty() {
            self.error(
                "E0061",
                format!(
                    "`JoinHandle.{method}` expects 0 arguments, but {} were provided",
                    args.len()
                ),
                Some(method),
            );
            for argument in args {
                self.check_expr(argument);
            }
        }
        match method {
            "join" => ValueType::Known(promise_of(payload.clone())),
            "abort" => ValueType::Known(Type::Void),
            _ => {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for `JoinHandle<{payload}>`"),
                    Some(method),
                );
                ValueType::Error
            }
        }
    }

    fn check_sender_instance_method(
        &mut self,
        payload: &Type,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        match method {
            "send" => {
                if args.len() != 1 {
                    self.error(
                        "E0061",
                        format!(
                            "`Sender.send` expects 1 argument, but {} were provided",
                            args.len()
                        ),
                        Some(method),
                    );
                }
                for (index, arg) in args.iter().enumerate() {
                    let actual = self.check_expr(arg);
                    if index == 0 {
                        self.require_assignable(payload, &actual, method, "E0308");
                    }
                }
                ValueType::Known(promise_of(Type::Void))
            }
            "trySend" => {
                if args.len() != 1 {
                    self.error(
                        "E0061",
                        format!(
                            "`Sender.trySend` expects 1 argument, but {} were provided",
                            args.len()
                        ),
                        Some(method),
                    );
                }
                for (index, arg) in args.iter().enumerate() {
                    let actual = self.check_expr(arg);
                    if index == 0 {
                        self.require_assignable(payload, &actual, method, "E0308");
                    }
                }
                ValueType::Known(Type::Bool)
            }
            _ => {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for `Sender<{payload}>`"),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                ValueType::Error
            }
        }
    }

    fn check_receiver_instance_method(
        &mut self,
        payload: &Type,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        if !args.is_empty() {
            self.error(
                "E0061",
                format!(
                    "`Receiver.{method}` expects 0 arguments, but {} were provided",
                    args.len()
                ),
                Some(method),
            );
            for argument in args {
                self.check_expr(argument);
            }
        }
        match method {
            "recv" => ValueType::Known(promise_of(Type::Optional(Box::new(payload.clone())))),
            "tryRecv" => ValueType::Known(Type::Optional(Box::new(payload.clone()))),
            "close" => ValueType::Known(Type::Void),
            _ => {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for `Receiver<{payload}>`"),
                    Some(method),
                );
                ValueType::Error
            }
        }
    }

    fn check_readable_stream_instance_method(
        &mut self,
        payload: &Type,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        match method {
            "read" | "close" if args.is_empty() => ValueType::Known(if method == "read" {
                promise_of(Type::Optional(Box::new(payload.clone())))
            } else {
                promise_of(Type::Void)
            }),
            "pipeTo" if args.len() == 1 => {
                self.check_expr_as(
                    &args[0],
                    &Type::Apply {
                        name: "WritableStream".to_string(),
                        args: vec![payload.clone()],
                    },
                );
                ValueType::Known(promise_of(Type::Void))
            }
            "read" | "close" | "pipeTo" => {
                self.error(
                    "E0061",
                    format!(
                        "`ReadableStream.{method}` expects {} argument(s), but {} were provided",
                        usize::from(method == "pipeTo"),
                        args.len()
                    ),
                    Some(method),
                );
                for argument in args {
                    self.check_expr(argument);
                }
                ValueType::Error
            }
            _ => {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for `ReadableStream<{payload}>`"),
                    Some(method),
                );
                for argument in args {
                    self.check_expr(argument);
                }
                ValueType::Error
            }
        }
    }

    fn check_writable_stream_instance_method(
        &mut self,
        payload: &Type,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        match method {
            "write" if args.len() == 1 => {
                self.check_expr_as(&args[0], payload);
                ValueType::Known(promise_of(Type::Void))
            }
            "close" if args.is_empty() => ValueType::Known(promise_of(Type::Void)),
            "write" | "close" => {
                self.error(
                    "E0061",
                    format!(
                        "`WritableStream.{method}` expects {} argument(s), but {} were provided",
                        usize::from(method == "write"),
                        args.len()
                    ),
                    Some(method),
                );
                for argument in args {
                    self.check_expr(argument);
                }
                ValueType::Error
            }
            _ => {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for `WritableStream<{payload}>`"),
                    Some(method),
                );
                for argument in args {
                    self.check_expr(argument);
                }
                ValueType::Error
            }
        }
    }

    fn check_composite_stream_instance_method(
        &mut self,
        stream_name: &str,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        if method == "close" && args.is_empty() {
            return ValueType::Known(promise_of(Type::Void));
        }
        if method == "close" {
            self.error(
                "E0061",
                format!(
                    "`{stream_name}.close` expects 0 arguments, but {} were provided",
                    args.len()
                ),
                Some(method),
            );
        } else {
            self.error(
                "E0599",
                format!("no method named `{method}` for `{stream_name}`"),
                Some(method),
            );
        }
        for argument in args {
            self.check_expr(argument);
        }
        ValueType::Error
    }

    fn check_mutex_instance_method(
        &mut self,
        payload: &Type,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        if !args.is_empty() {
            self.error(
                "E0061",
                format!(
                    "`Mutex.{method}` expects 0 arguments, but {} were provided",
                    args.len()
                ),
                Some(method),
            );
            for argument in args {
                self.check_expr(argument);
            }
        }
        let guard_of = |payload: &Type| Type::Apply {
            name: "MutexGuard".to_string(),
            args: vec![payload.clone()],
        };
        match method {
            "lock" => ValueType::Known(promise_of(guard_of(payload))),
            "tryLock" => ValueType::Known(Type::Optional(Box::new(guard_of(payload)))),
            _ => {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for `Mutex<{payload}>`"),
                    Some(method),
                );
                ValueType::Error
            }
        }
    }

    fn check_rwlock_instance_method(
        &mut self,
        payload: &Type,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        if !args.is_empty() {
            self.error(
                "E0061",
                format!(
                    "`RwLock.{method}` expects 0 arguments, but {} were provided",
                    args.len()
                ),
                Some(method),
            );
            for argument in args {
                self.check_expr(argument);
            }
        }
        let read_guard_of = |payload: &Type| Type::Apply {
            name: "RwReadGuard".to_string(),
            args: vec![payload.clone()],
        };
        let write_guard_of = |payload: &Type| Type::Apply {
            name: "RwWriteGuard".to_string(),
            args: vec![payload.clone()],
        };
        match method {
            "read" => ValueType::Known(promise_of(read_guard_of(payload))),
            "write" => ValueType::Known(promise_of(write_guard_of(payload))),
            "tryRead" => ValueType::Known(Type::Optional(Box::new(read_guard_of(payload)))),
            "tryWrite" => ValueType::Known(Type::Optional(Box::new(write_guard_of(payload)))),
            _ => {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for `RwLock<{payload}>`"),
                    Some(method),
                );
                ValueType::Error
            }
        }
    }

    fn check_semaphore_instance_method(&mut self, method: &str, args: &[Expr]) -> ValueType {
        if !args.is_empty() {
            self.error(
                "E0061",
                format!(
                    "`Semaphore.{method}` expects 0 arguments, but {} were provided",
                    args.len()
                ),
                Some(method),
            );
            for argument in args {
                self.check_expr(argument);
            }
        }
        let permit = Type::Named("SemaphorePermit".to_string());
        match method {
            "acquire" => ValueType::Known(promise_of(permit)),
            "tryAcquire" => ValueType::Known(Type::Optional(Box::new(permit))),
            _ => {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for type `Semaphore`"),
                    Some(method),
                );
                ValueType::Error
            }
        }
    }

    fn check_object_projection_method(
        &mut self,
        object: &Expr,
        receiver_ty: &Type,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        let fields = match transparent_type(receiver_ty) {
            Type::Object(fields) => Some(fields.clone()),
            Type::Named(name) => self.interfaces.get(name).cloned(),
            _ => None,
        };
        let Some(fields) = fields else {
            self.error_at(
                "E0599",
                format!(
                    "no method named `{method}` for type `{receiver_ty}`; `{method}` requires an object receiver"
                ),
                object.span,
            );
            for arg in args {
                self.check_expr(arg);
            }
            return ValueType::Error;
        };
        if args.len() != 1 {
            self.error(
                "E0061",
                format!(
                    "`{method}` expects 1 argument (an array of static field names), but {} were provided",
                    args.len()
                ),
                Some(method),
            );
            for arg in args {
                self.check_expr(arg);
            }
            return ValueType::Error;
        }
        let Some(keys) = self.static_object_projection_keys(&args[0], method) else {
            return ValueType::Error;
        };
        let mut valid = true;
        for key in &keys {
            if !fields.iter().any(|field| field.name == key.name) {
                self.error_at(
                    "E0609",
                    format!(
                        "no field `{}` on `{receiver_ty}`; `{method}` only accepts fields of its receiver",
                        key.name
                    ),
                    key.span,
                );
                valid = false;
            }
        }
        if !valid {
            return ValueType::Error;
        }
        let mode = if method == "pick" {
            ObjectProjectionMode::Pick
        } else {
            ObjectProjectionMode::Omit
        };
        ValueType::Known(Type::Object(project_object_fields(
            fields,
            keys.into_iter().map(|key| key.name),
            mode,
        )))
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

    fn check_method_call(
        &mut self,
        object: &Expr,
        method: &str,
        method_span: Option<Span>,
        type_args: &[Type],
        args: &[Expr],
        optional: bool,
    ) -> ValueType {
        if !optional {
            if let ExprKind::Ident(type_name) = object.kind() {
                if self.data_interfaces.contains(type_name) {
                    if let Some(result) = self.check_automatic_data_static_method(
                        type_name,
                        method,
                        method_span.unwrap_or(object.span),
                        args,
                    ) {
                        return result;
                    }
                }
            }
        }
        // `fetch.get(url)`, `fetch.post(url, options)`. The verbs hang off
        // `fetch` rather than being exported on their own, which would put
        // `get` and `post` in the scope of every file that imports one.
        //
        // Guarded on `fetch` not being a local: a program is free to name its
        // own value `fetch`, and if it does, its methods are its own.
        if !optional {
            if let ExprKind::Ident(name) = object.kind() {
                // The import, not a local of the same name: a program is free
                // to name its own value `fetch`, and if it does, its methods
                // are its own.
                if name == "fetch"
                    && self
                        .lookup(name)
                        .is_some_and(|symbol| symbol.kind == SymbolKind::Import)
                {
                    if crate::http_body::fetch_verb_method(method).is_some() {
                        return self.check_fetch_verb(method, method_span, args, object.span);
                    }
                    if method == "stream" {
                        return self.check_fetch_stream(method_span, args, object.span);
                    }
                }
            }
        }
        // `copy()` on a value that owns a buffer, answered once for every type
        // instead of per method table. A named interface keeps its own automatic
        // `copy()` below, which already exists and carries its own rules.
        //
        // The result is a plain value of the same type: a decoration belongs to
        // the field a value was read from, not to the value, so nothing about
        // the source's declaration follows the copy.
        if !optional && method == "copy" && args.is_empty() {
            let receiver = self.check_expr(object);
            if let ValueType::Known(ty) = &receiver {
                let resolved = transparent_type(ty).clone();
                if !resolved.is_copy()
                    && matches!(
                        resolved,
                        Type::Str | Type::Array(_) | Type::Tuple(_) | Type::Optional(_)
                    )
                {
                    return ValueType::Known(resolved);
                }
            }
        }
        // Enum variant constructor: `EnumName.Variant(args)` or `EnumName.Variant`.
        if !optional {
            if let ExprKind::Ident(type_name) = object.kind() {
                if let Some(enum_info) = self.enums.get(type_name).cloned() {
                    if let Some((_, _)) = enum_info.members.iter().find(|(m, _)| m == method) {
                        let member_index = enum_info
                            .members
                            .iter()
                            .position(|(m, _)| m == method)
                            .unwrap();
                        // Check payload arity.
                        match &enum_info.member_kinds[member_index] {
                            EnumPayload::Unit => {
                                if !args.is_empty() {
                                    self.error(
                                        "E0061",
                                        format!(
                                            "`{type_name}.{method}` takes no arguments, but {} were provided",
                                            args.len()
                                        ),
                                        Some(method),
                                    );
                                }
                            }
                            EnumPayload::Tuple(types) => {
                                if args.len() != types.len() {
                                    self.error(
                                        "E0061",
                                        format!(
                                            "`{type_name}.{method}` expects {} argument(s), but {} were provided",
                                            types.len(),
                                            args.len()
                                        ),
                                        Some(method),
                                    );
                                }
                                for (arg, expected) in args.iter().zip(types) {
                                    let actual = self.check_expr(arg);
                                    if !self.is_assignable(expected, &actual) {
                                        if let ValueType::Known(actual_ty) = &actual {
                                            self.error(
                                                "E0308",
                                                format!(
                                                    "expected `{expected}`, found `{actual_ty}`",
                                                ),
                                                expression_subject(arg),
                                            );
                                        }
                                    }
                                }
                            }
                            EnumPayload::Struct(fields) => {
                                if args.len() != 1 {
                                    self.error(
                                        "E0061",
                                        format!(
                                            "`{type_name}.{method}` expects 1 argument (an object), but {} were provided",
                                            args.len()
                                        ),
                                        Some(method),
                                    );
                                } else if let Some(arg) = args.first() {
                                    let actual = self.check_expr(arg);
                                    if !self.is_assignable(&Type::Object(fields.clone()), &actual) {
                                        if let ValueType::Known(actual_ty) = &actual {
                                            self.error(
                                                "E0308",
                                                format!(
                                                    "expected `{{ {} }}`, found `{actual_ty}`",
                                                    fields
                                                        .iter()
                                                        .map(|f| format!("{}: {}", f.name, f.ty))
                                                        .collect::<Vec<_>>()
                                                        .join(", "),
                                                ),
                                                expression_subject(arg),
                                            );
                                        }
                                    }
                                }
                            }
                        }
                        self.mark_used(type_name);
                        return ValueType::Known(Type::Named(type_name.clone()));
                    }
                }
            }
        }
        if !optional
            && matches!(object.kind(), ExprKind::Ident(name) if name == "Array")
            && !self.has_symbol("Array")
        {
            return self.check_array_static_method(method, args);
        }
        if !optional
            && matches!(object.kind(), ExprKind::Ident(name) if name == "Promise")
            && !self.has_symbol("Promise")
        {
            return self.check_promise_static_method(method, type_args, args);
        }
        if !optional {
            if let ExprKind::Ident(name) = object.kind() {
                if matches!(name.as_str(), "BitSet" | "LinkedList" | "DoubleLinkedList") {
                    return self.check_algorithm_static_method(name, method, args);
                }
            }
        }
        // `process.exit(code)`, `process.cwd()`, and `process.uptime()` are
        // the zero/one-argument process methods.
        if matches!(object.kind(), ExprKind::Ident(name) if name == "process")
            && !self.has_symbol("process")
        {
            let ordinal = self.expressions.len() as u32;
            self.expressions.push(InferredExpression {
                ordinal,
                ty: "process".to_string(),
            });
            if !matches!(
                method,
                "exit" | "cwd" | "uptime" | "memoryUsage" | "cpuUsage"
            ) {
                self.error(
                    "E3145",
                    format!("`process` has no method `{method}`; only `process.exit`, `process.cwd`, `process.uptime`, `process.memoryUsage`, and `process.cpuUsage` are available"),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
            if method != "exit" {
                if !args.is_empty() {
                    self.error(
                        "E0061",
                        format!(
                            "`process.{method}` expects 0 arguments, but {} were provided",
                            args.len()
                        ),
                        Some(method),
                    );
                }
                return ValueType::Known(match method {
                    "cwd" => Type::Str,
                    "uptime" => Type::U64,
                    "memoryUsage" => Type::Named("MemoryInfo".to_string()),
                    _ => Type::Named("CpuUsage".to_string()),
                });
            }
            if args.len() != 1 {
                self.error(
                    "E0061",
                    format!(
                        "`process.exit` expects 1 argument, but {} were provided",
                        args.len()
                    ),
                    Some(method),
                );
            }
            for arg in args {
                let actual = self.check_expr(arg);
                self.require_assignable(&Type::I32, &actual, "exit", "E0308");
            }
            return ValueType::Known(Type::Never);
        }
        if matches!(object.kind(), ExprKind::Ident(name) if name == "console") {
            // The analyzer records an expression node for the receiver of every
            // method call (here `console`). It is not type-checked, so emit a
            // matching expression slot to keep the node/expression zip aligned;
            // otherwise every expression hover after the first `console.log`
            // would be shifted by one.
            let ordinal = self.expressions.len() as u32;
            self.expressions.push(InferredExpression {
                ordinal,
                ty: "console".to_string(),
            });
            if !matches!(method, "log" | "error" | "warn") {
                self.error(
                    "E0599",
                    format!("unknown console method `{method}`"),
                    Some(method),
                );
            }
            for arg in args {
                let ty = self.check_expr(arg);
                if !is_console_value(&ty) {
                    self.error(
                        "E0277",
                        format!("console output does not support type `{}`", ty.display()),
                        expression_subject(arg),
                    );
                }
            }
            return ValueType::Known(Type::Void);
        }

        let object_ty = self.check_expr(object);
        // Every variant of `"active" | "inactive" | "pending"` is a `string`,
        // so the union has every method a `string` has. Without this the
        // receiver stayed the union and every method on it was `E0599`, which
        // made a literal union a value you could hold but not use.
        let object_ty = match &object_ty {
            ValueType::Known(Type::Union(variants)) => common_underlying_type(variants)
                .map(ValueType::Known)
                .unwrap_or(object_ty),
            _ => object_ty,
        };
        let (object_ty, optional_receiver) = if optional {
            match object_ty {
                ValueType::Known(Type::Optional(inner)) => (ValueType::Known(*inner), true),
                other @ (ValueType::Unknown | ValueType::Error) => (other, true),
                other => {
                    self.error(
                        "E0277",
                        format!(
                            "optional chaining requires an optional value, found `{}`",
                            other.display()
                        ),
                        expression_subject(object),
                    );
                    (other, false)
                }
            }
        } else {
            (object_ty, false)
        };
        // An array literal carries its elements' value types rather than a
        // settled `Type`, which is what lets `const xs: i64[] = [1, 2]` widen
        // the literals. Method dispatch below matches on `Type::Array`, so a
        // call straight on the literal (`[1, 2, 3].map(...)`) found no method
        // and reported `integer literal[]`. Settling the element type here is
        // the same unification the binding path already performs.
        let object_ty = match &object_ty {
            ValueType::Array(_) => match concrete_value_type(&object_ty) {
                Some(settled) => ValueType::Known(settled),
                None => object_ty,
            },
            _ => object_ty,
        };
        if let ValueType::Known(receiver_ty) = &object_ty {
            let matching_extensions = self
                .extension_methods
                .iter()
                .filter(|candidate| {
                    candidate.name == method
                        && self.is_assignable(
                            &candidate.target,
                            &ValueType::Known(receiver_ty.clone()),
                        )
                })
                .cloned()
                .collect::<Vec<_>>();
            let mut owners = matching_extensions
                .iter()
                .map(|extension| extension.owner.clone())
                .collect::<Vec<_>>();
            owners.sort();
            owners.dedup();
            if owners.len() > 1 {
                for arg in args {
                    self.check_expr(arg);
                }
                self.error_at_with_help(
                    "E0034",
                    format!(
                        "multiple extension methods named `{method}` apply to `{receiver_ty}` through {}",
                        owners
                            .iter()
                            .map(|owner| format!("`{owner}`"))
                            .collect::<Vec<_>>()
                            .join(" and ")
                    ),
                    method_span.unwrap_or(object.span),
                    vec![format!(
                        "remove one behavior interface, narrow its target, or rename `{method}` so dispatch is unambiguous"
                    )],
                );
                return ValueType::Error;
            }
            if let Some(extension) = matching_extensions.last().cloned() {
                let expected_args = extension.params.len().saturating_sub(1);
                if args.len() != expected_args {
                    self.error(
                        "E0061",
                        format!(
                            "extension method `{method}` expects {expected_args} argument(s), but {} were provided",
                            args.len()
                        ),
                        Some(method),
                    );
                }
                for (index, arg) in args.iter().enumerate() {
                    let actual = self.check_expr(arg);
                    if let Some(parameter) = extension.params.get(index + 1) {
                        self.require_assignable(&parameter.ty, &actual, method, "E0308");
                    }
                }
                return optional_value_type(
                    ValueType::Known(extension.ret_type),
                    optional_receiver,
                );
            }
        }
        if let Some(result) = self.check_automatic_data_method(
            &object_ty,
            method,
            method_span.unwrap_or(object.span),
            args,
        ) {
            return optional_value_type(result, optional_receiver);
        }
        if matches!(method, "pick" | "omit") {
            let result = match &object_ty {
                ValueType::Known(receiver_ty) => {
                    self.check_object_projection_method(object, receiver_ty, method, args)
                }
                _ => {
                    for arg in args {
                        self.check_expr(arg);
                    }
                    ValueType::Error
                }
            };
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(ty) = &object_ty {
            if let Some(payload) = promise_payload(ty) {
                let result = self.check_promise_instance_method(payload, method, args);
                return optional_value_type(result, optional_receiver);
            }
            if let Some(payload) = join_handle_payload(ty) {
                if matches!(method, "join" | "abort") {
                    if let ExprKind::Ident(name) = object.kind() {
                        let call_span = method_span.unwrap_or(object.span);
                        if self.is_join_handle_consumed(name, call_span) {
                            self.error_at(
                                "E3033",
                                format!(
                                    "`{name}` was already consumed by an earlier `.join()`; a `JoinHandle<T>` can only be joined once"
                                ),
                                call_span,
                            );
                        } else if method == "join" {
                            self.mark_join_handle_consumed(name, call_span);
                        }
                    }
                }
                let result = self.check_join_handle_instance_method(payload, method, args);
                return optional_value_type(result, optional_receiver);
            }
            if let Some(payload) = sender_payload(ty) {
                let result = self.check_sender_instance_method(payload, method, args);
                return optional_value_type(result, optional_receiver);
            }
            if let Some(payload) = readable_stream_payload(ty) {
                let result = self.check_readable_stream_instance_method(payload, method, args);
                return optional_value_type(result, optional_receiver);
            }
            if let Some(payload) = writable_stream_payload(ty) {
                let result = self.check_writable_stream_instance_method(payload, method, args);
                return optional_value_type(result, optional_receiver);
            }
            if let Type::Apply {
                name,
                args: type_args,
            } = transparent_type(ty)
            {
                if matches!(name.as_str(), "DuplexStream" | "TransformStream")
                    && type_args.len() == 2
                {
                    let result = self.check_composite_stream_instance_method(name, method, args);
                    return optional_value_type(result, optional_receiver);
                }
            }
            if let Some(payload) = receiver_payload(ty) {
                let result = self.check_receiver_instance_method(payload, method, args);
                return optional_value_type(result, optional_receiver);
            }
            if let Some(payload) = mutex_payload(ty) {
                let result = self.check_mutex_instance_method(payload, method, args);
                return optional_value_type(result, optional_receiver);
            }
            if let Some(payload) = rwlock_payload(ty) {
                let result = self.check_rwlock_instance_method(payload, method, args);
                return optional_value_type(result, optional_receiver);
            }
            if matches!(ty, Type::Named(name) if name == "Semaphore") {
                let result = self.check_semaphore_instance_method(method, args);
                return optional_value_type(result, optional_receiver);
            }
        }
        // `x.toString()` on any primitive scalar produces a string.
        if method == "toString" && is_stringifiable_scalar(&object_ty) {
            if !args.is_empty() {
                self.error(
                    "E0061",
                    format!(
                        "`toString` expects 0 arguments, but {} were provided",
                        args.len()
                    ),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
            }
            return optional_value_type(ValueType::Known(Type::Str), optional_receiver);
        }
        if matches!(
            method,
            "algebraicAdd" | "algebraicSub" | "algebraicMul" | "algebraicDiv" | "algebraicRem"
        ) && matches!(&object_ty, ValueType::Known(Type::F32 | Type::F64))
        {
            if args.len() != 1 {
                self.error(
                    "E0061",
                    format!(
                        "`{method}` expects 1 argument, but {} were provided",
                        args.len()
                    ),
                    Some(method),
                );
            }
            let receiver = match &object_ty {
                ValueType::Known(ty) => ty.clone(),
                _ => unreachable!(),
            };
            for arg in args {
                let actual = self.check_expr(arg);
                self.require_assignable(&receiver, &actual, method, "E0308");
            }
            return optional_value_type(ValueType::Known(receiver), optional_receiver);
        }
        if let ValueType::Known(Type::Map(key, value)) = &object_ty {
            let (key, value) = (key.as_ref().clone(), value.as_ref().clone());
            let result = self.check_map_method(object, &key, &value, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::Set(element)) = &object_ty {
            let element = element.as_ref().clone();
            let result = self.check_set_method(object, &element, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::BinaryHeap(element)) = &object_ty {
            let element = element.as_ref().clone();
            let result = self.check_binary_heap_method(object, &element, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::BinomialHeap(element)) = &object_ty {
            let element = element.as_ref().clone();
            let result = self.check_binomial_heap_method(object, &element, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::UnionFind(element)) = &object_ty {
            let element = element.as_ref().clone();
            let result = self.check_union_find_method(object, &element, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::Counter(element)) = &object_ty {
            let element = element.as_ref().clone();
            let result = self.check_counter_method(object, &element, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::Deque(element)) = &object_ty {
            let element = element.as_ref().clone();
            let result = self.check_deque_method(object, &element, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::FenwickTree) = &object_ty {
            let result = self.check_fenwick_tree_method(object, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::BubbleSort) = &object_ty {
            let result = self.check_bubble_sort_method(method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::SegmentTree) = &object_ty {
            let result = self.check_segment_tree_method(object, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::SparseTable) = &object_ty {
            let result = self.check_sparse_table_method(object, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::SegmentTreeLazy) = &object_ty {
            let result = self.check_segment_tree_lazy_method(object, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::BitSet) = &object_ty {
            let result = self.check_bit_set_method(object, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::Trie) = &object_ty {
            let result = self.check_trie_method(object, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::SuffixTree) = &object_ty {
            let result = self.check_suffix_tree_method(object, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::Lca) = &object_ty {
            let result = self.check_lca_method(object, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::Hld) = &object_ty {
            let result = self.check_hld_method(object, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::Centroid) = &object_ty {
            let result = self.check_centroid_method(object, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::BloomFilter) = &object_ty {
            let result = self.check_bloom_filter_method(object, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::LinkedList(element)) = &object_ty {
            let element = element.as_ref().clone();
            let result = self.check_linked_list_method(object, &element, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::DoubleLinkedList(element)) = &object_ty {
            let element = element.as_ref().clone();
            let result = self.check_double_linked_list_method(object, &element, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(ty) = &object_ty {
            let (element, type_name) = match ty {
                Type::AvlTree(element) => (Some(element.as_ref().clone()), "AvlTree"),
                Type::RedBlackTree(element) => (Some(element.as_ref().clone()), "RedBlackTree"),
                Type::SplayTree(element) => (Some(element.as_ref().clone()), "SplayTree"),
                Type::Treap(element) => (Some(element.as_ref().clone()), "Treap"),
                _ => (None, ""),
            };
            if let Some(element) = element {
                let result =
                    self.check_ordered_tree_method(object, &element, type_name, method, args);
                return optional_value_type(result, optional_receiver);
            }
        }
        if let ValueType::Known(Type::SortedSet(element)) = &object_ty {
            let element = element.as_ref().clone();
            let result = self.check_sorted_set_method(object, &element, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::SkipList(element)) = &object_ty {
            let element = element.as_ref().clone();
            let result = self.check_skip_list_method(object, &element, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::SortedMap(key, value)) = &object_ty {
            let key = key.as_ref().clone();
            let value = value.as_ref().clone();
            let result = self.check_sorted_map_method(object, &key, &value, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::Graph(node, weight)) = &object_ty {
            let node = node.as_ref().clone();
            let weight = weight.as_ref().clone();
            let result = self.check_graph_method(object, &node, &weight, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::Range(element)) = &object_ty {
            let element = element.as_ref().clone();
            let result = self.check_range_method(object, &element, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let Some(SequenceReceiver {
            element,
            readonly: readonly_receiver,
            fixed_length,
        }) = match &object_ty {
            ValueType::Known(array_ty) => sequence_receiver(array_ty),
            _ => None,
        } {
            let element = &element;
            // A tuple's length is fixed by its type, so no method may grow or
            // shrink it. This is checked before the functional dispatch below,
            // because some mutating methods (`sort`) take the functional path and
            // would otherwise slip through.
            if fixed_length && is_array_mutating_method(method) {
                self.error_at(
                    "E2543",
                    format!(
                        "cannot call mutating method `{method}` on a tuple: its length is fixed"
                    ),
                    object.span,
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
            if is_functional_array_method(method) {
                // `sort` mutates its receiver in place, and this path returns
                // before the mutation gate below ever runs — so a readonly array
                // could be sorted through a `let` binding, which `E0384` does not
                // catch either.
                if readonly_receiver && is_array_mutating_method(method) {
                    self.error_at(
                        "E2540",
                        format!("cannot call mutating method `{method}` on readonly array"),
                        object.span,
                    );
                }
                let result = self.check_functional_array_method(object, element, method, args);
                return optional_value_type(result, optional_receiver);
            }
            if matches!(method, "sortBy" | "sortedBy") {
                let mutates = method == "sortBy";
                if mutates && readonly_receiver {
                    self.error_at(
                        "E2540",
                        format!("cannot call mutating method `{method}` on readonly array"),
                        object.span,
                    );
                }
                if mutates
                    && matches!(object.kind(), ExprKind::Ident(name) if self.lookup(name).is_some_and(|symbol| !symbol.mutable))
                {
                    self.error_at(
                        "E0384",
                        format!("cannot call mutating method `{method}` on immutable array"),
                        object.span,
                    );
                }
                let result = self.check_array_keyed_sort(element, method, args);
                return optional_value_type(result, optional_receiver);
            }
            if method == "count" {
                let result = self.check_array_count(element, args);
                return optional_value_type(result, optional_receiver);
            }
            if matches!(method, "sumBy" | "avgBy") {
                let result = self.check_array_keyed_aggregate(element, method, args);
                return optional_value_type(result, optional_receiver);
            }
            let (minimum, maximum, return_type, mutates) = match method {
                "push" | "unshift" => (0, usize::MAX, Type::Usize, true),
                "pop" | "shift" => (0, 0, Type::Optional(Box::new(element.clone())), true),
                "first" | "last" => (0, 0, Type::Optional(Box::new(element.clone())), false),
                "random" => (0, 0, element.clone(), false),
                "sum" | "product" => {
                    if !is_numeric_type(element) {
                        self.error(
                            "E0277",
                            format!("array method `{method}` requires a numeric element type, found `{element}`"),
                            Some(method),
                        );
                    }
                    (0, 0, element.clone(), false)
                }
                "avg" => {
                    if !is_numeric_type(element) {
                        self.error(
                            "E0277",
                            format!("array method `avg` requires a numeric element type, found `{element}`"),
                            Some(method),
                        );
                    }
                    let average_type = if matches!(transparent_type(element), Type::F128) {
                        Type::F128
                    } else {
                        Type::F64
                    };
                    (0, 0, Type::Optional(Box::new(average_type)), false)
                }
                "rotate" => (1, 1, Type::Array(Box::new(element.clone())), true),
                "splice" => (1, usize::MAX, Type::Array(Box::new(element.clone())), true),
                "reverse" => (0, 0, Type::Array(Box::new(element.clone())), true),
                "at" => (1, 1, Type::Optional(Box::new(element.clone())), false),
                "keys" => (0, 0, Type::Array(Box::new(Type::Usize)), false),
                "values" => (0, 0, Type::Array(Box::new(element.clone())), false),
                "entries" => (
                    0,
                    0,
                    Type::Array(Box::new(Type::Tuple(vec![Type::Usize, element.clone()]))),
                    false,
                ),
                "includes" => (1, 1, Type::Bool, false),
                "indexOf" | "lastIndexOf" => (1, 1, Type::I64, false),
                // An independent duplicate. A decoration lives on the field a
                // value was read from, not on the value, so the copy carries
                // none: it is a plain array from here on.
                "copy" => (0, 0, Type::Array(Box::new(element.clone())), false),
                "slice" => (0, 2, Type::Array(Box::new(element.clone())), false),
                "concat" => (1, 1, Type::Array(Box::new(element.clone())), false),
                "fill" => (1, 3, Type::Array(Box::new(element.clone())), true),
                "copyWithin" => (2, 3, Type::Array(Box::new(element.clone())), true),
                "toReversed" => (0, 0, Type::Array(Box::new(element.clone())), false),
                "shuffle" => (0, 0, Type::Array(Box::new(element.clone())), false),
                "sample" => (1, 2, Type::Array(Box::new(element.clone())), false),
                "with" => (2, 2, Type::Array(Box::new(element.clone())), false),
                "splitAt" => (
                    1,
                    1,
                    Type::Tuple(vec![Type::Array(Box::new(element.clone())); 2]),
                    false,
                ),
                "join" if matches!(element, Type::Str) => (0, 1, Type::Str, false),
                "join" => {
                    self.error(
                        "E0277",
                        "`join` currently requires a `string[]` receiver".to_string(),
                        Some(method),
                    );
                    (0, 1, Type::Str, false)
                }
                _ => {
                    self.error(
                        "E0599",
                        format!(
                            "no method named `{method}` for type `{object_ty_display}`",
                            object_ty_display = object_ty.display()
                        ),
                        Some(method),
                    );
                    for arg in args {
                        self.check_expr(arg);
                    }
                    return ValueType::Error;
                }
            };
            if args.len() < minimum || args.len() > maximum {
                self.error(
                    "E0061",
                    format!("method `{method}` expects {minimum} to {maximum} argument(s), but {} were provided", args.len()),
                    Some(method),
                );
            }
            if mutates {
                // The receiver is what cannot be mutated, so the caret belongs on
                // it rather than on the whole call.
                //
                if readonly_receiver {
                    self.error_at(
                        "E2540",
                        format!("cannot call mutating method `{method}` on readonly array"),
                        object.span,
                    );
                }
                if let ExprKind::Ident(name) = object.kind() {
                    if self.lookup(name).is_some_and(|symbol| !symbol.mutable) {
                        self.error_at(
                            "E0384",
                            format!(
                                "cannot call mutating method `{method}` on immutable array `{name}`"
                            ),
                            object.span,
                        );
                    }
                }
            }
            for (index, arg) in args.iter().enumerate() {
                let actual = self.check_expr(arg);
                let expected = match method {
                    "push" | "unshift" => Some(element.clone()),
                    "splice" if index < 2 => Some(Type::I64),
                    "splice" => Some(element.clone()),
                    "includes" | "indexOf" | "lastIndexOf" | "fill" => {
                        (index == 0).then(|| element.clone())
                    }
                    "at" | "copyWithin" | "rotate" => Some(Type::I64),
                    "concat" => None,
                    "with" => (index == 1).then(|| element.clone()),
                    "sample" if index == 0 => Some(Type::Usize),
                    "sample" => Some(Type::Object(vec![Field {
                        name: "repeat".to_string(),
                        ty: Type::Bool,
                        readonly: false,
                        optional: true,
                        decorators: Vec::new(),
                        span: Span::DUMMY,
                    }])),
                    "join" => Some(Type::Str),
                    _ => None,
                };
                if method == "concat" {
                    self.require_assignable(
                        &Type::Array(Box::new(element.clone())),
                        &actual,
                        method,
                        "E0308",
                    );
                } else if let Some(expected) = expected {
                    self.require_assignable(&expected, &actual, method, "E0308");
                } else {
                    self.require_assignable(&Type::Usize, &actual, method, "E0308");
                }
            }
            if method == "splitAt" {
                if let Some(len) = self.known_array_len(object, &object_ty) {
                    self.check_split_at_bounds(&args[0], len);
                }
            }
            if method == "sample" {
                if let Some(len) = self.known_array_len(object, &object_ty) {
                    self.check_sample_bounds(&args[0], len);
                }
            }
            if matches!(method, "random" | "shuffle") {
                if let Some(len) = self.known_array_len(object, &object_ty) {
                    self.check_random_array_minimum_length(method, object, len);
                }
            }
            return optional_value_type(ValueType::Known(return_type), optional_receiver);
        }
        if let ValueType::Known(Type::Char) = &object_ty {
            let (arity, return_type) = match method {
                "toUpperCase" | "toLowerCase" => (0, Type::Char),
                "isDigit" | "isAlphabetic" | "isAlphanumeric" | "isWhitespace" => (0, Type::Bool),
                "toString" => (0, Type::Str),
                other => {
                    self.error(
                        "E0599",
                        format!(
                            "no method named `{other}` for a `char`; use `toUpperCase`, `toLowerCase`, `isDigit`, `isAlphabetic`, `isAlphanumeric`, `isWhitespace` or `toString`"
                        ),
                        Some(method),
                    );
                    return ValueType::Error;
                }
            };
            if args.len() != arity {
                self.error(
                    "E0061",
                    format!(
                        "`{method}` takes {arity} argument(s), but {} were supplied",
                        args.len()
                    ),
                    Some(method),
                );
            }
            for arg in args {
                self.check_expr(arg);
            }
            return optional_value_type(ValueType::Known(return_type), optional_receiver);
        }
        if let ValueType::Known(Type::Str) = &object_ty {
            let (minimum, maximum, return_type) = match method {
                "charAt" => (1, 1, Type::Str),
                "charCodeAt" => (1, 1, Type::I32),
                "indexOf" => (1, 2, Type::I64),
                "lastIndexOf" => (1, 2, Type::I64),
                "includes" => (1, 1, Type::Bool),
                "startsWith" | "endsWith" => (1, 1, Type::Bool),
                "copy" => (0, 0, Type::Str),
                "slice" => (1, 2, Type::Str),
                "substring" => (1, 2, Type::Str),
                "trim" | "trimStart" | "trimEnd" => (0, 0, Type::Str),
                "toLowerCase" | "toUpperCase" => (0, 0, Type::Str),
                "match" => (
                    1,
                    1,
                    Type::Optional(Box::new(Type::Array(Box::new(Type::Str)))),
                ),
                "search" => (1, 1, Type::I32),
                "split" => (1, 1, Type::Array(Box::new(Type::Str))),
                // The string's Unicode scalar values, in order. Indexing by
                // byte would split a character apart; this does not.
                "chars" => (0, 0, Type::Array(Box::new(Type::Char))),
                // A grapheme cluster is a `string`, not a `char`: it can hold
                // several scalar values, which is the whole point of asking.
                "graphemes" => (0, 0, Type::Array(Box::new(Type::Str))),
                "matchAll" => (
                    1,
                    1,
                    Type::Array(Box::new(Type::Array(Box::new(Type::Str)))),
                ),
                "concat" => (1, usize::MAX, Type::Str),
                "replace" => (2, 2, Type::Str),
                "repeat" => (1, 1, Type::Str),
                "padStart" | "padEnd" => (1, 2, Type::Str),
                // No argument returns the length (mirrors `array.count()`);
                // with one, the number of non-overlapping occurrences of
                // `sub`.
                "count" => (0, 1, Type::Usize),
                // Advanced string utilities.
                "toSlugCase" | "toDashCase" | "toKebabCase" | "toPascalCase" | "toCamelCase"
                | "toSnakeCase" | "stripHtml" | "escapeHtml" | "urlEncode" | "urlDecode" => {
                    (0, 0, Type::Str)
                }
                "truncate" | "truncateEllipsis" => (1, 1, Type::Str),
                _ => {
                    self.error(
                        "E0599",
                        format!("no method named `{method}` for type `string`",),
                        Some(method),
                    );
                    for arg in args {
                        self.check_expr(arg);
                    }
                    return ValueType::Error;
                }
            };
            if args.len() < minimum || args.len() > maximum {
                self.error(
                    "E0061",
                    format!("method `{method}` expects {minimum} to {maximum} argument(s), but {} were provided", args.len()),
                    Some(method),
                );
            }
            if matches!(
                method,
                "charAt"
                    | "charCodeAt"
                    | "indexOf"
                    | "lastIndexOf"
                    | "slice"
                    | "substring"
                    | "repeat"
                    | "padStart"
                    | "padEnd"
                    | "truncate"
                    | "truncateEllipsis"
            ) {
                for (index, arg) in args.iter().enumerate() {
                    let actual = self.check_expr(arg);
                    let expected = match method {
                        "charAt" | "charCodeAt" => Some(Type::Usize),
                        "indexOf" | "lastIndexOf" => {
                            if index == 0 {
                                Some(Type::Str)
                            } else {
                                Some(Type::I64)
                            }
                        }
                        "slice" | "substring" => Some(Type::I64),
                        "includes" | "startsWith" | "endsWith" => Some(Type::Str),
                        "split" => Some(Type::Str),
                        "replace" => Some(Type::Str),
                        "repeat" | "truncate" | "truncateEllipsis" => Some(Type::Usize),
                        "padStart" | "padEnd" => {
                            if index == 0 {
                                Some(Type::Usize)
                            } else {
                                Some(Type::Str)
                            }
                        }
                        "concat" => Some(Type::Str),
                        _ => None,
                    };
                    if let Some(expected) = expected {
                        self.require_assignable(&expected, &actual, method, "E0308");
                    }
                }
            } else {
                for (index, arg) in args.iter().enumerate() {
                    let actual = self.check_expr(arg);
                    let expected = match method {
                        "includes" | "startsWith" | "endsWith" => Some(Type::Str),
                        "match" | "search" => Some(Type::Regex),
                        "split" => {
                            if self.is_assignable(&Type::Regex, &actual) {
                                None
                            } else {
                                Some(Type::Str)
                            }
                        }
                        "replace" => {
                            if index == 0 {
                                if self.is_assignable(&Type::Regex, &actual) {
                                    None
                                } else {
                                    Some(Type::Str)
                                }
                            } else {
                                Some(Type::Str)
                            }
                        }
                        "matchAll" => Some(Type::Regex),
                        "concat" => Some(Type::Str),
                        "padStart" | "padEnd" => {
                            if index == 0 {
                                None
                            } else {
                                Some(Type::Str)
                            }
                        }
                        "count" => Some(Type::Str),
                        _ => None,
                    };
                    if let Some(expected) = expected {
                        self.require_assignable(&expected, &actual, method, "E0308");
                    }
                }
            }
            return optional_value_type(ValueType::Known(return_type), optional_receiver);
        }
        if let ValueType::Known(Type::Regex) = &object_ty {
            let (minimum, maximum, return_type) = match method {
                "test" => (1, 1, Type::Bool),
                "exec" => (
                    1,
                    1,
                    Type::Optional(Box::new(Type::Array(Box::new(Type::Str)))),
                ),
                "execAll" => (
                    1,
                    1,
                    Type::Optional(Box::new(Type::Array(Box::new(Type::Array(Box::new(
                        Type::Str,
                    )))))),
                ),
                "toString" => (0, 0, Type::Str),
                _ => {
                    self.error(
                        "E0599",
                        format!("no method named `{method}` for type `Regex`"),
                        Some(method),
                    );
                    for arg in args {
                        self.check_expr(arg);
                    }
                    return ValueType::Error;
                }
            };
            if args.len() < minimum || args.len() > maximum {
                self.error(
                    "E0061",
                    format!("method `{method}` expects {minimum} to {maximum} argument(s), but {} were provided", args.len()),
                    Some(method),
                );
            }
            for arg in args {
                let actual = self.check_expr(arg);
                let expected = match method {
                    "test" | "exec" | "execAll" => Some(Type::Str),
                    _ => None,
                };
                if let Some(expected) = expected {
                    self.require_assignable(&expected, &actual, method, "E0308");
                }
            }
            return optional_value_type(ValueType::Known(return_type), optional_receiver);
        }
        if matches!(object_ty, ValueType::Known(Type::Named(ref name)) if name == "HttpServer") {
            let return_type = match method {
                "close" | "closed" => Some(Type::Apply {
                    name: "Promise".to_string(),
                    args: vec![Type::Void],
                }),
                "port" => Some(Type::I32),
                _ => None,
            };
            let Some(return_type) = return_type else {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for type `HttpServer`"),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            };
            if !args.is_empty() {
                self.error(
                    "E0061",
                    format!(
                        "`{method}` expects 0 argument(s), but {} were provided",
                        args.len()
                    ),
                    Some(method),
                );
            }
            for arg in args {
                self.check_expr(arg);
            }
            return ValueType::Known(return_type);
        }
        if matches!(object_ty, ValueType::Known(Type::Named(ref name)) if name == "WebSocket") {
            let promise_of = |payload: Type| Type::Apply {
                name: "Promise".to_string(),
                args: vec![payload],
            };
            let (expected, result, rejects) = match method {
                "receive" => (
                    Vec::new(),
                    promise_of(Type::Optional(Box::new(Type::Named(
                        "WebSocketMessage".to_string(),
                    )))),
                    true,
                ),
                "sendText" => (vec![Type::Str], promise_of(Type::Void), true),
                "sendBytes" => (
                    vec![Type::Array(Box::new(Type::U8))],
                    promise_of(Type::Void),
                    true,
                ),
                // A plain close never fails: a peer that already left has
                // closed it. A code or reason can be one the protocol refuses.
                "close" => (vec![Type::I32, Type::Str], promise_of(Type::Void), false),
                "protocol" => (Vec::new(), Type::Str, false),
                _ => {
                    self.error(
                        "E0599",
                        format!("no method named `{method}` for type `WebSocket`"),
                        Some(method),
                    );
                    for arg in args {
                        self.check_expr(arg);
                    }
                    return ValueType::Error;
                }
            };
            if method == "receive" && !self.interfaces.contains_key("WebSocketMessage") {
                self.error(
                    "E0412",
                    "cannot find type `WebSocketMessage` in this scope".to_string(),
                    Some(method),
                );
            }
            let minimum = if method == "close" { 0 } else { expected.len() };
            if args.len() < minimum || args.len() > expected.len() {
                self.error(
                    "E0061",
                    if minimum == expected.len() {
                        format!(
                            "`{method}` expects {} argument(s), but {} were provided",
                            expected.len(),
                            args.len()
                        )
                    } else {
                        format!(
                            "`{method}` expects {minimum} to {} argument(s), but {} were provided",
                            expected.len(),
                            args.len()
                        )
                    },
                    Some(method),
                );
            }
            for (index, arg) in args.iter().enumerate() {
                let actual = self.check_expr(arg);
                if let Some(expected) = expected.get(index) {
                    self.require_assignable(expected, &actual, method, "E0308");
                }
            }
            if rejects || (method == "close" && !args.is_empty()) {
                self.check_unhandled_effect(
                    &Type::Named("HttpError".to_string()),
                    &format!("call to `{method}`"),
                    method_span.unwrap_or(object.span),
                    true,
                );
            }
            return optional_value_type(ValueType::Known(result), optional_receiver);
        }
        if matches!(object_ty, ValueType::Known(Type::Named(ref name)) if name == "ChildProcess") {
            let return_type = match method {
                "wait" => Type::Apply {
                    name: "Promise".to_string(),
                    args: vec![Type::I32],
                },
                "kill" => Type::Apply {
                    name: "Promise".to_string(),
                    args: vec![Type::Void],
                },
                _ => {
                    self.error(
                        "E0599",
                        format!("no method named `{method}` for type `ChildProcess`"),
                        Some(method),
                    );
                    for arg in args {
                        self.check_expr(arg);
                    }
                    return ValueType::Error;
                }
            };
            if !args.is_empty() {
                self.error(
                    "E0061",
                    format!(
                        "`{method}` expects 0 argument(s), but {} were provided",
                        args.len()
                    ),
                    Some(method),
                );
            }
            for arg in args {
                self.check_expr(arg);
            }
            return ValueType::Known(return_type);
        }
        if matches!(object_ty, ValueType::Known(Type::Named(ref name)) if name == "HttpRouter") {
            let is_route = matches!(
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
            );
            if is_route {
                self.check_http_route_options(method, args);
                return ValueType::Known(Type::Void);
            }
            if method == "ws" {
                self.check_http_websocket_route(args);
                return ValueType::Known(Type::Void);
            }
            if method == "docs" {
                self.check_http_docs(args);
                return ValueType::Known(Type::Void);
            }
            if method == "onResponse" {
                if !self.interfaces.contains_key("HttpAccessLog") {
                    self.error(
                        "E0412",
                        "cannot find type `HttpAccessLog` in this scope".to_string(),
                        Some(method),
                    );
                    for arg in args {
                        self.check_expr(arg);
                    }
                    return ValueType::Error;
                }
                if args.len() != 1 {
                    self.error(
                        "E0061",
                        format!(
                            "`onResponse` expects 1 argument(s), but {} were provided",
                            args.len()
                        ),
                        Some(method),
                    );
                    for arg in args {
                        self.check_expr(arg);
                    }
                    return ValueType::Known(Type::Void);
                }
                let actual = self.check_expr(&args[0]);
                if !matches!(args[0].kind(), ExprKind::Ident(_)) {
                    self.error(
                        "E0308",
                        "HTTP response hooks must be named functions".to_string(),
                        Some("onResponse"),
                    );
                }
                let expected = Type::Function {
                    params: vec![Type::Named("HttpAccessLog".to_string())],
                    ret: Box::new(Type::Void),
                };
                if !self.is_assignable(&expected, &actual) {
                    self.error(
                        "E0308",
                        "HTTP response hooks must accept `HttpAccessLog` and return `void`"
                            .to_string(),
                        Some("onResponse"),
                    );
                }
                return ValueType::Known(Type::Void);
            }
            if method == "cors" && !self.interfaces.contains_key("CorsOptions") {
                self.error(
                    "E0412",
                    "cannot find type `CorsOptions` in this scope".to_string(),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
            if method == "csrf" && !self.interfaces.contains_key("CsrfOptions") {
                self.error(
                    "E0412",
                    "cannot find type `CsrfOptions` in this scope".to_string(),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
            // The limit every route counts against unless it declares its own.
            // Set on the router, beside the other two server policies, rather
            // than in the `listen` options: a reader of the router sees
            // everything the server enforces, and `listen` keeps to the address
            // and the connection.
            //
            // Checked structurally rather than against the `RateLimit` name, as
            // a route's own `config.rateLimit` already is. The object is read
            // during compilation and never becomes a value, so requiring the
            // program to import a type it never writes would be friction with
            // nothing behind it.
            if method == "rateLimit" {
                if args.len() != 1 {
                    self.error(
                        "E0061",
                        format!(
                            "`rateLimit` expects 1 argument(s), but {} were provided",
                            args.len()
                        ),
                        Some(method),
                    );
                    for arg in args {
                        self.check_expr(arg);
                    }
                    return ValueType::Known(Type::Void);
                }
                self.check_http_rate_limit(&args[0], "server");
                return ValueType::Known(Type::Void);
            }
            if method == "start" {
                self.check_http_listen(args);
                if !self.interfaces.contains_key("HttpServer") {
                    self.error(
                        "E0412",
                        "cannot find type `HttpServer` in this scope".to_string(),
                        Some(method),
                    );
                    return ValueType::Error;
                }
                self.check_unhandled_effect(
                    &Type::Named("HttpError".to_string()),
                    "call to `start`",
                    method_span.unwrap_or(object.span),
                    true,
                );
                return ValueType::Known(Type::Named("HttpServer".to_string()));
            }
            if method == "listen" {
                self.check_http_listen(args);
                // Binding a port fails for reasons the program can see coming
                // (the address is taken, the port is privileged), so it is a
                // recoverable `HttpError` rather than an abort.
                self.check_unhandled_effect(
                    &Type::Named("HttpError".to_string()),
                    "call to `listen`",
                    method_span.unwrap_or(object.span),
                    true,
                );
                return ValueType::Known(Type::Void);
            }
            let expected = match method {
                "cors" => Some(vec![Type::Named("CorsOptions".to_string())]),
                "csrf" => Some(vec![Type::Named("CsrfOptions".to_string())]),
                "fetchPolicy" => Some(vec![Type::Named("FetchPolicyOptions".to_string())]),
                "trustedProxies" => Some(vec![Type::Array(Box::new(Type::Str))]),
                _ => None,
            };
            if method == "trustedProxies" {
                if let Some(arg) = args.first() {
                    self.check_http_trusted_proxy_literals(arg);
                }
            }
            let Some(expected) = expected else {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for type `HttpRouter`"),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            };
            let minimum = expected
                .iter()
                .rposition(|parameter| !matches!(parameter, Type::Optional(_)))
                .map_or(0, |index| index + 1);
            if args.len() < minimum || args.len() > expected.len() {
                self.error(
                    "E0061",
                    format!(
                        "method `{method}` expects {} to {} argument(s), but {} were provided",
                        minimum,
                        expected.len(),
                        args.len()
                    ),
                    Some(method),
                );
            }
            let expected_len = expected.len();
            for (index, arg) in args.iter().enumerate() {
                // The parameter type has to reach inside the argument, not just
                // meet it afterwards: `app.cors({ methods: ["GET"] })` infers
                // `string[]` on its own, and `CorsOptions` declares a union of
                // method literals, so the two only agree once the expectation
                // reaches the array elements. Limited to the methods whose
                // parameter is a plain named type; the route methods below read
                // the inferred shape of their handler and must keep it.
                let actual = match expected.get(index) {
                    Some(parameter)
                        if matches!(method, "cors" | "csrf" | "fetchPolicy" | "trustedProxies") =>
                    {
                        self.check_expr_as(arg, parameter)
                    }
                    _ => self.check_expr(arg),
                };
                if let Some(expected) = expected.get(index) {
                    if index == expected_len - 1
                        && matches!(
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
                                | "fallback"
                        )
                        && self.is_legacy_http_schema_handler(&actual)
                    {
                        continue;
                    }
                    self.require_assignable(expected, &actual, method, "E0308");
                }
            }
            return ValueType::Known(Type::Void);
        }
        if matches!(object_ty, ValueType::Known(Type::Named(ref name)) if name == "FSWatcher") {
            let expected: Option<Vec<Type>> = match method {
                "close" => Some(vec![]),
                _ => None,
            };
            let Some(expected) = expected else {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for type `FSWatcher`"),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            };
            let minimum = expected
                .iter()
                .rposition(|parameter| !matches!(parameter, Type::Optional(_)))
                .map_or(0, |index| index + 1);
            if args.len() < minimum || args.len() > expected.len() {
                self.error(
                    "E0061",
                    format!(
                        "method `{method}` expects {} to {} argument(s), but {} were provided",
                        minimum,
                        expected.len(),
                        args.len()
                    ),
                    Some(method),
                );
            }
            for arg in args {
                self.check_expr(arg);
            }
            return optional_value_type(ValueType::Known(Type::Void), optional_receiver);
        }
        if matches!(object_ty, ValueType::Known(Type::Named(ref name)) if name == "HttpClientResponse")
        {
            // `text` and `bytes` are two views of one body that was already
            // read, so neither suspends and neither is a `Promise`. Making them
            // asynchronous would say a wait happens where none does.
            // `json<T>()` reads the body through the same decoder a
            // `T.fromJson(text)` uses, so a response and a string carrying the
            // same document cannot disagree about what it says, and a failure
            // arrives as the same `JsonError` naming the same field.
            if method == "json" {
                return self.check_http_client_response_json(type_args, method, args);
            }
            let expected: Option<Vec<Type>> = match method {
                "status" | "ok" | "text" | "bytes" | "close" => Some(Vec::new()),
                "header" => Some(vec![Type::Str]),
                _ => None,
            };
            let Some(expected) = expected else {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for type `HttpClientResponse`"),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            };
            if args.len() != expected.len() {
                self.error(
                    "E0061",
                    format!(
                        "method `{method}` expects {} argument(s), but {} were provided",
                        expected.len(),
                        args.len()
                    ),
                    Some(method),
                );
            }
            for (index, arg) in args.iter().enumerate() {
                let actual = self.check_expr(arg);
                if let Some(expected) = expected.get(index) {
                    self.require_assignable(expected, &actual, method, "E0308");
                }
            }
            let result = match method {
                "status" => Type::I32,
                "ok" => Type::Bool,
                "text" => Type::Str,
                "bytes" => Type::Array(Box::new(Type::U8)),
                // A header the response did not carry is absent, not empty: a
                // server that sends `x-total: ` and one that sends nothing are
                // different answers.
                "header" => Type::Optional(Box::new(Type::Str)),
                _ => Type::Void,
            };
            return optional_value_type(ValueType::Known(result), optional_receiver);
        }
        if matches!(object_ty, ValueType::Known(Type::Named(ref name)) if name == "HttpClientStreamResponse")
        {
            let expected: Option<Vec<Type>> = match method {
                "status" | "ok" | "stream" | "close" => Some(Vec::new()),
                "header" => Some(vec![Type::Str]),
                _ => None,
            };
            let Some(expected) = expected else {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for type `HttpClientStreamResponse`"),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            };
            if args.len() != expected.len() {
                self.error(
                    "E0061",
                    format!(
                        "method `{method}` expects {} argument(s), but {} were provided",
                        expected.len(),
                        args.len()
                    ),
                    Some(method),
                );
            }
            for (index, arg) in args.iter().enumerate() {
                let actual = self.check_expr(arg);
                if let Some(expected) = expected.get(index) {
                    self.require_assignable(expected, &actual, method, "E0308");
                }
            }
            let result = match method {
                "status" => Type::I32,
                "ok" => Type::Bool,
                "header" => Type::Optional(Box::new(Type::Str)),
                "stream" => Type::Apply {
                    name: "Promise".to_string(),
                    args: vec![Type::Apply {
                        name: "ReadableStream".to_string(),
                        args: vec![Type::Array(Box::new(Type::U8))],
                    }],
                },
                _ => Type::Void,
            };
            return optional_value_type(ValueType::Known(result), optional_receiver);
        }
        if matches!(object_ty, ValueType::Known(Type::Named(ref name)) if name == "TcpStream") {
            let expected = match method {
                "read" => Some(vec![Type::U32, Type::Optional(Box::new(Type::U64))]),
                "write" => Some(vec![
                    Type::Array(Box::new(Type::U8)),
                    Type::Optional(Box::new(Type::U64)),
                ]),
                "shutdown" => Some(Vec::new()),
                "localAddress" => Some(Vec::new()),
                "peerAddress" => Some(Vec::new()),
                "close" => Some(Vec::new()),
                "stream" => Some(Vec::new()),
                _ => None,
            };
            let Some(expected) = expected else {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for type `TcpStream`"),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            };
            let minimum = expected
                .iter()
                .rposition(|parameter| !matches!(parameter, Type::Optional(_)))
                .map_or(0, |index| index + 1);
            if args.len() < minimum || args.len() > expected.len() {
                self.error(
                    "E0061",
                    format!(
                        "method `{method}` expects {} to {} argument(s), but {} were provided",
                        minimum,
                        expected.len(),
                        args.len()
                    ),
                    Some(method),
                );
            }
            for (index, arg) in args.iter().enumerate() {
                let actual = self.check_expr(arg);
                if let Some(expected) = expected.get(index) {
                    self.require_assignable(expected, &actual, method, "E0308");
                }
            }
            let result = match method {
                "read" => Type::Apply {
                    name: "Promise".to_string(),
                    args: vec![Type::Array(Box::new(Type::U8))],
                },
                "write" => Type::Apply {
                    name: "Promise".to_string(),
                    args: vec![Type::U64],
                },
                "shutdown" => Type::Apply {
                    name: "Promise".to_string(),
                    args: vec![Type::Void],
                },
                "localAddress" | "peerAddress" => Type::Str,
                "stream" => Type::Apply {
                    name: "Promise".to_string(),
                    args: vec![Type::Apply {
                        name: "DuplexStream".to_string(),
                        args: vec![
                            Type::Array(Box::new(Type::U8)),
                            Type::Array(Box::new(Type::U8)),
                        ],
                    }],
                },
                _ => Type::Void,
            };
            return optional_value_type(ValueType::Known(result), optional_receiver);
        }
        if matches!(object_ty, ValueType::Known(Type::Named(ref name)) if name == "TcpListener") {
            let expected = match method {
                "accept" => Some(vec![Type::Optional(Box::new(Type::U64))]),
                "localAddress" => Some(Vec::<Type>::new()),
                "close" => Some(Vec::<Type>::new()),
                _ => None,
            };
            let Some(expected) = expected else {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for type `TcpListener`"),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            };
            let minimum = expected
                .iter()
                .rposition(|parameter| !matches!(parameter, Type::Optional(_)))
                .map_or(0, |index| index + 1);
            if args.len() < minimum || args.len() > expected.len() {
                self.error(
                    "E0061",
                    format!(
                        "method `{method}` expects {} to {} argument(s), but {} were provided",
                        minimum,
                        expected.len(),
                        args.len()
                    ),
                    Some(method),
                );
            }
            for arg in args {
                self.check_expr(arg);
            }
            let result = match method {
                "accept" => Type::Apply {
                    name: "Promise".to_string(),
                    args: vec![Type::Named("TcpStream".to_string())],
                },
                "localAddress" => Type::Str,
                _ => Type::Void,
            };
            return optional_value_type(ValueType::Known(result), optional_receiver);
        }
        if matches!(object_ty, ValueType::Known(Type::Named(ref name)) if name == "UdpSocket") {
            let expected = match method {
                "sendTo" => Some(vec![
                    Type::Array(Box::new(Type::U8)),
                    Type::Str,
                    Type::Optional(Box::new(Type::U64)),
                ]),
                "receiveFrom" => Some(vec![Type::U32, Type::Optional(Box::new(Type::U64))]),
                "setBroadcast" => Some(vec![Type::Bool]),
                "setTtl" => Some(vec![Type::U32]),
                "localAddress" => Some(Vec::new()),
                "close" => Some(Vec::new()),
                _ => None,
            };
            let Some(expected) = expected else {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for type `UdpSocket`"),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            };
            let minimum = expected
                .iter()
                .rposition(|parameter| !matches!(parameter, Type::Optional(_)))
                .map_or(0, |index| index + 1);
            if args.len() < minimum || args.len() > expected.len() {
                self.error(
                    "E0061",
                    format!(
                        "method `{method}` expects {} to {} argument(s), but {} were provided",
                        minimum,
                        expected.len(),
                        args.len()
                    ),
                    Some(method),
                );
            }
            for (index, arg) in args.iter().enumerate() {
                let actual = self.check_expr(arg);
                if let Some(expected) = expected.get(index) {
                    self.require_assignable(expected, &actual, method, "E0308");
                }
            }
            let result = match method {
                "sendTo" => Type::Apply {
                    name: "Promise".to_string(),
                    args: vec![Type::U64],
                },
                "receiveFrom" => Type::Apply {
                    name: "Promise".to_string(),
                    args: vec![Type::Named("UdpPacket".to_string())],
                },
                "setBroadcast" | "setTtl" => Type::Apply {
                    name: "Promise".to_string(),
                    args: vec![Type::Void],
                },
                "localAddress" => Type::Str,
                _ => Type::Void,
            };
            return optional_value_type(ValueType::Known(result), optional_receiver);
        }
        if let Some(reply_result) =
            self.check_http_reply_method(&object_ty, method, args, optional_receiver)
        {
            return reply_result;
        }
        if matches!(&object_ty, ValueType::Known(Type::Named(name)) if name == "DigestNamespace")
            && method == "md5"
        {
            self.warning_at(
                "E3278",
                "`digest.md5` is cryptographically broken and must be restricted to legacy compatibility".to_string(),
                method_span.unwrap_or(object.span),
            );
        }
        // A field whose type is a function may be called directly
        // (`obj.onClick(x)`), not only through an intermediate variable.
        let function_field = match &object_ty {
            ValueType::Known(Type::Named(name)) => self
                .interfaces
                .get(name)
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::BinaryHeap(_)) => self
                .interfaces
                .get("BinaryHeap")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::BinomialHeap(_)) => self
                .interfaces
                .get("BinomialHeap")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::UnionFind(_)) => self
                .interfaces
                .get("UnionFind")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::Counter(_)) => self
                .interfaces
                .get("Counter")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::Deque(_)) => self
                .interfaces
                .get("Deque")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::FenwickTree) => self
                .interfaces
                .get("FenwickTree")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::BubbleSort) => self
                .interfaces
                .get("BubbleSort")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::SegmentTree) => self
                .interfaces
                .get("SegmentTree")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::SparseTable) => self
                .interfaces
                .get("SparseTable")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::SegmentTreeLazy) => self
                .interfaces
                .get("SegmentTreeLazy")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::BitSet) => self
                .interfaces
                .get("BitSet")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::LinkedList(_)) => self
                .interfaces
                .get("LinkedList")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::DoubleLinkedList(_)) => self
                .interfaces
                .get("DoubleLinkedList")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::AvlTree(_)) => self
                .interfaces
                .get("AvlTree")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::RedBlackTree(_)) => self
                .interfaces
                .get("RedBlackTree")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::SplayTree(_)) => self
                .interfaces
                .get("SplayTree")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::Treap(_)) => self
                .interfaces
                .get("Treap")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::Object(fields)) => fields
                .iter()
                .find(|field| field.name == method)
                .map(|field| field.ty.clone()),
            _ => None,
        };
        let generic_function_field =
            matches!(&object_ty, ValueType::Known(Type::Named(name)) if name == "JwtNamespace")
                .then_some(function_field.clone())
                .flatten();
        if let Some(Type::GenericFunction {
            type_params,
            params,
            ret,
        }) = generic_function_field
        {
            if !type_args.is_empty() && type_args.len() != type_params.len() {
                self.error(
                    "E0107",
                    format!(
                        "method `{method}` expects {} type argument(s), but {} were provided",
                        type_params.len(),
                        type_args.len()
                    ),
                    Some(method),
                );
            }
            let actuals = args
                .iter()
                .map(|argument| self.check_expr(argument))
                .collect::<Vec<_>>();
            let minimum = params
                .iter()
                .rposition(|parameter| !matches!(parameter, Type::Optional(_)))
                .map_or(0, |index| index + 1);
            if args.len() < minimum || args.len() > params.len() {
                let expectation = if minimum == params.len() {
                    params.len().to_string()
                } else {
                    format!("{minimum} to {}", params.len())
                };
                self.error(
                    "E0061",
                    format!(
                        "`{method}` expects {expectation} argument(s), but {} were provided",
                        args.len()
                    ),
                    Some(method),
                );
            }
            let mut substitutions = HashMap::new();
            for (parameter, explicit) in type_params.iter().zip(type_args) {
                substitutions.insert(parameter.name.clone(), explicit.clone());
            }
            for (expected, actual) in params.iter().zip(&actuals) {
                infer_generic_types(expected, actual, &mut substitutions);
            }
            for parameter in &type_params {
                if !substitutions.contains_key(&parameter.name) {
                    self.error(
                        "E0282",
                        format!(
                            "cannot infer type parameter `{}` for method `{method}`",
                            parameter.name
                        ),
                        Some(method),
                    );
                }
                if let (Some(constraint), Some(actual)) =
                    (&parameter.constraint, substitutions.get(&parameter.name))
                {
                    if !self.is_assignable(constraint, &ValueType::Known(actual.clone())) {
                        self.error(
                            "E0277",
                            format!("type `{actual}` does not satisfy constraint `{constraint}`"),
                            Some(method),
                        );
                    }
                }
            }
            for (index, (expected, actual)) in params.iter().zip(&actuals).enumerate() {
                let expected = substitute_generics(expected, &substitutions);
                if !self.is_assignable(&expected, actual) {
                    self.error(
                        "E0308",
                        format!(
                            "type mismatch for argument {} of `{method}`: expected `{expected}`, found `{}`",
                            index + 1,
                            actual.display()
                        ),
                        Some(method),
                    );
                }
            }
            let return_type = substitute_generics(&ret, &substitutions);
            if matches!(&object_ty, ValueType::Known(Type::Named(name)) if name == "JwtNamespace")
                && matches!(
                    method,
                    "sign" | "verify" | "verifyWithJwks" | "decodeUnverified"
                )
            {
                let claim_type = if method == "sign" {
                    substitutions.get("T")
                } else {
                    Some(&return_type)
                };
                if let Some(claim_type) = claim_type {
                    self.check_jwt_claim_type(claim_type, method);
                }
            }
            if let ValueType::Known(Type::Named(namespace)) = &object_ty {
                if crate::crypto::crypto_method_throws(namespace, method) {
                    self.check_unhandled_effect(
                        &Type::Named("Error".to_string()),
                        &format!("call to `{method}`"),
                        method_span.unwrap_or(object.span),
                        true,
                    );
                }
            }
            return optional_value_type(ValueType::Known(return_type), optional_receiver);
        }
        if !type_args.is_empty() {
            self.error(
                "E0107",
                format!("method `{method}` does not accept explicit type arguments"),
                Some(method),
            );
        }
        if let Some(Type::Function { params, ret }) = function_field {
            let minimum = params
                .iter()
                .rposition(|parameter| !matches!(parameter, Type::Optional(_)))
                .map_or(0, |index| index + 1);
            if args.len() < minimum || args.len() > params.len() {
                let expectation = if minimum == params.len() {
                    format!("{}", params.len())
                } else {
                    format!("{minimum} to {}", params.len())
                };
                self.error(
                    "E0061",
                    format!(
                        "`{method}` expects {expectation} argument(s), but {} were provided",
                        args.len()
                    ),
                    Some(method),
                );
            }
            for (index, arg) in args.iter().enumerate() {
                let actual = self.check_expr(arg);
                if let Some(expected) = params.get(index) {
                    self.require_assignable(expected, &actual, method, "E0308");
                }
            }
            if let ValueType::Known(Type::Named(namespace)) = &object_ty {
                if crate::crypto::crypto_method_throws(namespace, method) {
                    self.check_unhandled_effect(
                        &Type::Named("Error".to_string()),
                        &format!("call to `{method}`"),
                        method_span.unwrap_or(object.span),
                        true,
                    );
                }
            }
            return optional_value_type(ValueType::Known(*ret), optional_receiver);
        }
        for arg in args {
            self.check_expr(arg);
        }
        self.error(
            "E0599",
            format!(
                "no method named `{method}` for type `{}`",
                object_ty.display()
            ),
            Some(method),
        );
        ValueType::Error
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

    fn check_narrowed_block(
        &mut self,
        statements: &[Stmt],
        null_narrowing: Option<&(String, bool)>,
        result_narrowing: Option<&ResultNarrowing>,
        typeof_narrowing: Option<&(String, String, bool)>,
        discriminant_narrowing: Option<&DiscriminantNarrowing>,
        is_narrowing: Option<&(String, Type, bool)>,
        then_branch: bool,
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
        self.branch_depth += 1;
        for statement in statements {
            self.check_stmt(statement);
        }
        self.branch_depth -= 1;
        self.pop_scope();
    }

    /// Checks a single expression with an optional-presence narrowing applied,
    /// used by ternary branches and `&&`/`||` right operands: they narrow the
    /// same way an `if` body does, but over an expression rather than a block.
    fn check_expr_narrowed(
        &mut self,
        expr: &Expr,
        null_narrowing: Option<&(String, bool)>,
        positive_branch: bool,
    ) -> ValueType {
        self.push_scope();
        if let Some((name, non_null_in_then)) = null_narrowing {
            if *non_null_in_then == positive_branch {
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
        let ty = self.check_expr(expr);
        self.pop_scope();
        ty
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
                let thrown = self.assert_throws_thrown_type(&args[0]);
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

    /// `print(...)`, `printRaw(...)` and `printCR(...)`: ambient global
    /// aliases for the `console.log` family. `print` appends `\n`;
    /// `printRaw` does not; `printCR` also does not, and additionally
    /// erases the previous line first (in a terminal). Every argument must
    /// be printable, using the same rule as `console.log`
    /// (`is_console_value`). No arity limit, matching `console.log("...")`
    /// taking any number of arguments.
    fn check_print_builtin(&mut self, callee: &str, args: &[Expr]) -> Option<ValueType> {
        if !matches!(callee, "print" | "printRaw" | "printCR") {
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

    /// `panic(message)`: unconditionally aborts the process (see
    /// `../tyrus-roadmaps/panic.md`). Recognized only as a bare statement —
    /// `panic("x");`, not `let y = panic("x");` or `f(panic("x"))` — because
    /// codegen ends the block with an LLVM `unreachable` and the statement
    /// loop already skips whatever (dead) code follows a terminated block;
    /// consuming `panic`'s "value" from inside a larger expression would
    /// require every expression-consuming codegen site (variable
    /// initializers, call arguments, binary operands, ...) to guard against
    /// evaluating an already-terminated block, which is not audited yet.
    /// Anywhere else, `panic` is simply an unresolved name (`E0425`).
    fn check_panic_statement(&mut self, expr: &Expr) -> bool {
        let ExprKind::FnCall {
            callee,
            type_args,
            args,
        } = expr.kind()
        else {
            return false;
        };
        if callee != "panic" || !type_args.is_empty() || self.has_symbol(callee) {
            return false;
        }
        if args.len() != 1 {
            self.error(
                "E0061",
                format!(
                    "`panic` expects 1 argument, but {} were provided",
                    args.len()
                ),
                Some(callee.as_str()),
            );
        }
        for (index, arg) in args.iter().enumerate() {
            let actual = self.check_expr(arg);
            if index == 0 {
                self.require_assignable(&Type::Str, &actual, callee, "E0308");
            }
        }
        true
    }

    /// Whether `expr` is a call to a `spawn`-shaped generic function (see
    /// `is_spawn_shaped`) — used to flag `await spawn(...)` and `await
    /// spawn(...).join()` as `E3031`. A read-only
    /// `lookup`, not `read_symbol`: this only peeks at the callee's type to
    /// classify the call shape, and must not report an unrelated
    /// undeclared-identifier error as a side effect if the name happens not
    /// to resolve.
    fn is_spawn_task_call(&self, expr: &Expr) -> bool {
        let ExprKind::FnCall { callee, .. } = expr.kind() else {
            return false;
        };
        self.lookup(callee).is_some_and(|symbol| {
            matches!(
                &symbol.ty,
                ValueType::Known(Type::GenericFunction { type_params, params, ret })
                    if is_spawn_shaped(type_params, params, ret)
            )
        })
    }

    /// The single type `expr` throws, for `assertThrows`. Reports the reason
    /// and returns `None` when the argument cannot be used.
    fn assert_throws_thrown_type(&mut self, expr: &Expr) -> Option<Type> {
        let ExprKind::Ident(name) = expr.kind() else {
            self.error(
                "E0277",
                "`assertThrows` expects the name of a function that declares `throws`".to_string(),
                expression_subject(expr),
            );
            return None;
        };
        // Calling it is what the assertion does, so the arity must be zero.
        if let Some(Type::Function { params, .. }) = self
            .lookup(name)
            .and_then(|symbol| value_type_to_type(&symbol.ty))
        {
            if !params.is_empty() {
                self.error(
                    "E0061",
                    format!(
                        "`assertThrows` calls `{name}` with no arguments, but it requires {}",
                        params.len()
                    ),
                    Some(name.as_str()),
                );
                return None;
            }
        }
        let effects = self.fn_throws.get(name).cloned().unwrap_or_default();
        match effects.len() {
            0 => {
                self.error(
                    "E0277",
                    format!(
                        "`{name}` does not declare `throws`, so it cannot be asserted to throw"
                    ),
                    Some(name.as_str()),
                );
                None
            }
            1 => Some(effects[0].clone()),
            _ => {
                self.error(
                    "E0277",
                    format!(
                        "`assertThrows` needs a single thrown type, but `{name}` declares {}",
                        effects.len()
                    ),
                    Some(name.as_str()),
                );
                None
            }
        }
    }

    fn check_array_static_method(&mut self, method: &str, args: &[Expr]) -> ValueType {
        // `Array.of(a, b, ...)` builds an array from its arguments; `Array.from`
        // copies an existing array.
        if method == "of" {
            let actuals = args
                .iter()
                .map(|arg| self.check_expr(arg))
                .collect::<Vec<_>>();
            let Some(element) = infer_array_element_type(&actuals) else {
                self.error(
                    "E0282",
                    "cannot infer element type of `Array.of`; provide at least one argument"
                        .to_string(),
                    Some(method),
                );
                return ValueType::Error;
            };
            return ValueType::Known(Type::Array(Box::new(element)));
        }
        if method == "from" {
            if args.len() != 1 {
                self.error(
                    "E0061",
                    format!(
                        "`Array.from` expects 1 argument, but {} were provided",
                        args.len()
                    ),
                    Some(method),
                );
            }
            let source = args.first().map(|arg| self.check_expr(arg));
            return match source.as_ref().map(transparent_value_type) {
                Some(Some(Type::Array(element))) => {
                    ValueType::Known(Type::Array(Box::new(element.as_ref().clone())))
                }
                Some(Some(_)) | None => {
                    self.error(
                        "E0277",
                        "`Array.from` requires an array argument".to_string(),
                        args.first().and_then(expression_subject),
                    );
                    ValueType::Error
                }
                _ => ValueType::Error,
            };
        }
        if method == "withCapacity" {
            if args.len() != 1 {
                self.error(
                    "E0061",
                    format!(
                        "`Array.withCapacity` expects 1 argument, but {} were provided",
                        args.len()
                    ),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
            let actual = self.check_expr_as(args.first().unwrap(), &Type::Usize);
            self.require_assignable(&Type::Usize, &actual, "capacity", "E0308");
            return ValueType::Known(Type::Array(Box::new(Type::Unknown)));
        }
        if method != "isArray" {
            self.error(
                "E0599",
                format!("unknown Array method `{method}`"),
                Some(method),
            );
            for arg in args {
                self.check_expr(arg);
            }
            return ValueType::Error;
        }
        if args.len() != 1 {
            self.error(
                "E0061",
                format!(
                    "method `Array.isArray` expects 1 argument, but {} were provided",
                    args.len()
                ),
                Some(method),
            );
        }
        for arg in args {
            self.check_expr(arg);
        }
        ValueType::Known(Type::Bool)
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

    fn binary_mismatch(
        &mut self,
        operator: &str,
        left: &ValueType,
        right: &ValueType,
        _left_expr: &Expr,
        right_expr: &Expr,
    ) -> ValueType {
        self.error(
            "E0369",
            format!(
                "operator `{operator}` cannot be applied to `{}` and `{}`",
                left.display(),
                right.display()
            ),
            expression_subject(right_expr),
        );
        ValueType::Error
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

    fn is_legacy_http_schema_handler(&self, actual: &ValueType) -> bool {
        let ValueType::Known(Type::Function { params, ret }) = actual else {
            return false;
        };
        let [Type::Ref(request)] = params.as_slice() else {
            return false;
        };
        let Type::Named(request_name) = transparent_type(request.as_ref()) else {
            return false;
        };
        let Type::Named(response_name) = transparent_type(ret.as_ref()) else {
            return false;
        };
        (request_name == "HttpRequest" || self.is_supported_http_schema(request_name))
            && (response_name == "HttpResponse"
                || self.is_supported_http_response_schema(response_name))
    }

    fn is_supported_http_schema(&self, name: &str) -> bool {
        self.is_supported_http_interface(name, HttpSchemaUse::Read, &mut HashSet::new())
    }

    fn is_supported_http_response_schema(&self, name: &str) -> bool {
        self.is_supported_http_interface(name, HttpSchemaUse::Write, &mut HashSet::new())
    }

    /// Whether a schema can be used at all.
    ///
    /// This asks the same question `http_schema_rejection` answers, and it asks
    /// it *through* that function on purpose. The two used to be separate walks
    /// over the same rule, one deciding and one explaining, and they drifted:
    /// a field type accepted by the explaining walk was still refused by the
    /// deciding one, with a message about the interface as a whole. One rule,
    /// one walk.
    fn is_supported_http_interface(
        &self,
        name: &str,
        usage: HttpSchemaUse,
        visiting: &mut HashSet<String>,
    ) -> bool {
        self.http_schema_rejection(name, usage, "", visiting)
            .is_none()
    }

    /// Why a schema cannot be used, named at the field that makes it so.
    ///
    /// The refusal used to say only that the interface was "not supported",
    /// pointing at its name, with a `help:` about converting numbers that had
    /// nothing to do with the cause. For an interface of a dozen fields that
    /// left the reader to guess which one, and reading the rule from the
    /// compiler source was the only way to find out.
    fn http_schema_rejection(
        &self,
        name: &str,
        usage: HttpSchemaUse,
        path: &str,
        visiting: &mut HashSet<String>,
    ) -> Option<(String, String)> {
        if !visiting.insert(name.to_string()) {
            return Some((
                path.to_string(),
                format!("`{name}` contains itself, so a value of it has no finite shape"),
            ));
        }
        let Some(fields) = self.interfaces.get(name) else {
            visiting.remove(name);
            // Not "is not an interface": it may well be one, declared in
            // another file and not imported here. A schema's field types have
            // to be visible where the route is declared, because that is where
            // the reader and the writer for them are generated, and saying the
            // type does not exist sends the reader looking for the wrong thing.
            return Some((
                path.to_string(),
                format!(
                    "`{name}` is not an interface or enum in this scope; a schema's field types must be imported where the route is declared"
                ),
            ));
        };
        let fields = fields.clone();
        let rejection = fields.iter().find_map(|field| {
            let where_ = if path.is_empty() {
                field.name.clone()
            } else {
                format!("{path}.{}", field.name)
            };
            if field.optional || matches!(transparent_type(&field.ty), Type::Optional(_)) {
                let payload = optional_payload_type(&field.ty);
                return (!usage.allows_optional(payload)).then(|| {
                    (
                        where_,
                        "an optional field of a request schema must hold a single scalar"
                            .to_string(),
                    )
                });
            }
            self.http_schema_field_rejection(&field.ty, usage, &where_, visiting)
        });
        visiting.remove(name);
        rejection
    }

    fn http_schema_field_rejection(
        &self,
        ty: &Type,
        usage: HttpSchemaUse,
        path: &str,
        visiting: &mut HashSet<String>,
    ) -> Option<(String, String)> {
        match transparent_type(ty) {
            Type::Array(element) => {
                self.http_schema_field_rejection(element, usage, path, visiting)
            }
            Type::Named(name) => {
                if self.http_schema_enum_repr(name).is_some() {
                    return None;
                }
                if let Some(info) = self.enums.get(name) {
                    let reason = if info.is_algebraic {
                        format!(
                            "enum `{name}` has members carrying payloads, which have no single value to be on the wire"
                        )
                    } else {
                        format!(
                            "enum `{name}` is represented as `{}`, which JSON has no form for",
                            info.repr
                        )
                    };
                    return Some((path.to_string(), reason));
                }
                self.http_schema_rejection(name, usage, path, visiting)
            }
            Type::Optional(inner) => (!usage.allows_optional(inner)).then(|| {
                (
                    path.to_string(),
                    "an optional field of a request schema must hold a single scalar".to_string(),
                )
            }),
            // A discriminated union goes out as the object its live variant is,
            // and comes back in by the discriminant choosing the variant. A
            // discriminant naming no declared variant is refused rather than
            // guessed at, which is what writing it on the wire is for.
            Type::Union(variants) => {
                if !crate::automatic_data_methods::is_discriminated_union(variants) {
                    return Some((
                        path.to_string(),
                        "a union in a schema must be a discriminated union: every variant an object, with a shared field holding a distinct literal in each".to_string(),
                    ));
                }
                variants.iter().find_map(|variant| {
                    let Type::Object(fields) = transparent_type(variant) else {
                        return Some((
                            path.to_string(),
                            "every variant of a union in a schema must be an object".to_string(),
                        ));
                    };
                    fields.iter().find_map(|field| {
                        if matches!(transparent_type(&field.ty), Type::Lit(_)) {
                            return None;
                        }
                        let where_ = format!("{path}.{}", field.name);
                        self.http_schema_field_rejection(&field.ty, usage, &where_, visiting)
                    })
                })
            }
            other => (!is_supported_http_scalar_type(ty)).then(|| {
                (
                    path.to_string(),
                    format!("`{other}` is not a type an HTTP schema can carry"),
                )
            }),
        }
    }

    /// The scalar an enum travels as on the wire, when it can travel at all.
    ///
    /// An enum value *is* its declared value, so that is what crosses the wire:
    /// a member declared `"admin"` is the JSON string `"admin"`, and one
    /// declared `0` is the number `0`. Nothing maps a number to its member name
    /// on the way out, because then the value in the program and the value on
    /// the wire would be two different things, and only one of them would be
    /// what a `switch` in the program compares against.
    ///
    /// An enum with tuple or struct payloads has no single scalar to be, which
    /// is why it is refused here: that is the discriminated-union case, and it
    /// needs a shape on the wire that says which variant it carries.
    pub(crate) fn http_schema_enum_repr(&self, name: &str) -> Option<&Type> {
        let info = self.enums.get(name)?;
        if info.is_algebraic {
            return None;
        }
        is_supported_http_scalar_type(&info.repr).then_some(&info.repr)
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
    /// requires, with assignable types — i.e. it would satisfy `expected_name`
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

    /// An integer literal must fit the type it is written against. Nothing else
    /// rejects it: the literal is assignable to every integer type, so without
    /// this check the value silently wraps at code generation — `const a: i32 =
    /// 3_000_000_000` would run as `-1294967296`.
    ///
    /// The caret lands on the literal, which is the value that is wrong, not on
    /// the binding that holds it.
    fn require_integer_literal_fits(&mut self, expected: &Type, value: &Expr) {
        let expected = transparent_type(expected).clone();
        // An object literal carries its own literals: `{ red: 300 }` against a
        // `{ red: u8 }` is the same error, one level down.
        if let ExprKind::ObjectLit(fields) = value.kind() {
            let declared = match &expected {
                Type::Object(fields) => Some(fields.clone()),
                Type::Named(name) => self.interfaces.get(name).cloned(),
                _ => None,
            };
            if let Some(declared) = declared {
                for (name, field_value) in fields {
                    let Some(field) = declared.iter().find(|field| &field.name == name) else {
                        continue;
                    };
                    let field_ty = field.ty.clone();
                    self.require_integer_literal_fits(&field_ty, field_value);
                }
            }
            return;
        }
        let Some((min, max)) = integer_type_bounds(&expected) else {
            return;
        };
        let Some(constant) = integer_constant_value(value) else {
            return;
        };
        let literal = match constant {
            Ok(value) => value,
            Err(()) => {
                self.error_at_with_help(
                    "E0706",
                    format!("integer constant expression overflows `{expected}`"),
                    value.span,
                    vec![format!(
                        "keep the operation within the bounds of `{expected}`"
                    )],
                );
                return;
            }
        };
        if literal >= min && max.is_none_or(|max| literal <= max) {
            return;
        }
        let bounds = match max {
            Some(max) => format!("values from {min} to {max}"),
            None => format!("values from {min} up"),
        };
        let value_kind = if is_integer_literal(value) {
            "integer literal"
        } else {
            "integer constant result"
        };
        let mut help = Vec::new();
        if let Some(wider) = narrowest_integer_type_for(literal, &expected) {
            help.push(format!(
                "the narrowest type that holds this value is `{wider}`; widen the type or change the value to fit"
            ));
        } else {
            help.push(format!("keep the value within the bounds of `{expected}`"));
        }
        self.error_at_with_help(
            "E0706",
            format!("{value_kind} `{literal}` does not fit in `{expected}`, which holds {bounds}"),
            value.span,
            help,
        );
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

    /// Whether a value is a struct — an interface or an inline object type —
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

    /// Update a binding's tracked length after a method call on it. Length-
    /// changing methods (`push`/`pop`/…) apply their delta in straight-line code;
    /// in volatile positions, or for methods with an unknown effect, the length
    /// becomes unknown.
    fn update_len_after_method(&mut self, object: &Expr, method: &str, args: &[Expr]) {
        let Expr {
            kind: ExprKind::Ident(name),
            ..
        } = object
        else {
            return;
        };
        if !ARRAY_MUTATING_METHODS.contains(&method) {
            return;
        }
        let new_len = if self.is_length_volatile() {
            None
        } else {
            match array_method_len_delta(method, args) {
                Some(delta) => self
                    .lookup(name)
                    .and_then(|symbol| symbol.array_len)
                    .map(|len| (len as i64 + delta).max(0) as usize),
                None => None,
            }
        };
        self.set_array_len(name, new_len);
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
        // so it reaches here — the generic unresolved-identifier fallback — for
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
    /// The backend can only build the target value for a numeric conversion —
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
        // The reverse is not a conversion but a fabrication — an arbitrary
        // integer is not necessarily a member — so it stays an error.
        let converted = self.enum_repr_of(source).unwrap_or_else(|| source.clone());
        // Asserting a type the value already has moves no bits, so it is safe
        // even when it is redundant. Everything else must be a conversion the
        // backend can actually perform, which today means number to number —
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
    /// and panic — a compiler crash, with no span, where a typo should have
    /// produced an error. The name is checked here, at the declaration that
    /// writes it.
    fn check_type_name(&mut self, ty: &Type, span: Span) {
        let mut missing = Vec::new();
        self.collect_unknown_type_names(ty, &mut missing);
        for name in missing {
            // A native type exists but is only in scope once the file imports
            // it by name, so "cannot find type" is true and unhelpful on its
            // own. Naming the import turns it into something actionable.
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
    }

    fn collect_unknown_type_names(&self, ty: &Type, missing: &mut Vec<String>) {
        match ty {
            Type::Named(name) | Type::Generic(name) => {
                if !self.type_name_exists(name) {
                    missing.push(name.clone());
                }
            }
            Type::Apply { name, args } => {
                if !self.type_name_exists(name) {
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
                // An object literal against an inline object type — which is what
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
        // `RwReadGuard<T>.value` is read-only by design — the whole point of
        // a read guard is shared, non-exclusive read access — unlike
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
        // protects, in place, while this guard holds the lock — a synthetic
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

    /// A WebSocket route's `config`. Only `rateLimit` applies: an upgrade has no
    /// body for a `bodyLimit` to bound, and its messages are bounded by
    /// `maxMessageBytes` instead.
    fn check_http_websocket_config(&mut self, value: &Expr) {
        let ExprKind::ObjectLit(fields) = value.kind() else {
            self.check_expr(value);
            self.error(
                "E0308",
                "WebSocket route `config` must be an object literal".to_string(),
                Some("config"),
            );
            return;
        };
        for (field, value) in fields {
            match field.as_str() {
                "rateLimit" => self.check_http_rate_limit(value, "WebSocket route config"),
                _ => {
                    self.check_expr(value);
                    self.error(
                        "E0609",
                        format!("unknown WebSocket route config option `{field}`"),
                        Some(field),
                    );
                }
            }
        }
    }

    /// `app.docs({ path?, title?, version?, description?, preHandler? })`.
    ///
    /// Opt-in: the OpenAPI document and its page exist only once a program calls
    /// this, so nothing about an API is published that the program did not ask
    /// to publish. `preHandler` guards every path it adds.
    fn check_http_docs(&mut self, args: &[Expr]) {
        if args.len() > 1 {
            self.error(
                "E0061",
                format!(
                    "method `docs` expects 0 to 1 argument(s), but {} were provided",
                    args.len()
                ),
                Some("docs"),
            );
        }
        let Some(options) = args.first() else {
            return;
        };
        let ExprKind::ObjectLit(fields) = options.kind() else {
            self.check_expr(options);
            self.error(
                "E0308",
                "`docs` expects an options object".to_string(),
                Some("docs"),
            );
            return;
        };
        for (field, value) in fields {
            match field.as_str() {
                "path" | "title" | "version" | "description" => {
                    let actual = self.check_expr_as(value, &Type::Str);
                    self.require_assignable(&Type::Str, &actual, field, "E0308");
                }
                "preHandler" => self.check_http_route_pre_handlers(value),
                _ => {
                    self.check_expr(value);
                    self.error(
                        "E0609",
                        format!("unknown `docs` option `{field}`"),
                        Some(field),
                    );
                }
            }
        }
    }

    /// `app.ws(path, { handler, origins?, subprotocols?, maxMessageBytes? })`.
    ///
    /// A WebSocket route reads no request schema and sends no reply: it hands
    /// the upgraded socket to its handler, and the connection is over when the
    /// handler's Promise settles. So the handler has exactly one shape,
    /// `(socket: WebSocket) => Promise<void>`.
    fn check_http_websocket_route(&mut self, args: &[Expr]) {
        if !self.interfaces.contains_key("WebSocket") {
            self.error(
                "E0412",
                "cannot find type `WebSocket` in this scope".to_string(),
                Some("ws"),
            );
            for arg in args {
                self.check_expr(arg);
            }
            return;
        }
        if args.len() != 2 {
            self.error(
                "E0061",
                format!(
                    "method `ws` expects 2 argument(s), but {} were provided",
                    args.len()
                ),
                Some("ws"),
            );
        }
        if let Some(path) = args.first() {
            let actual = self.check_expr(path);
            self.require_assignable(&Type::Str, &actual, "ws", "E0308");
        }
        let Some(options) = args.get(1) else {
            return;
        };
        let ExprKind::ObjectLit(fields) = options.kind() else {
            self.check_expr(options);
            self.error(
                "E0308",
                "WebSocket routes expect an options object with a `handler` field".to_string(),
                Some("ws"),
            );
            return;
        };
        let mut pre_handlers = None;
        let mut has_handler = false;
        for (field, value) in fields {
            match field.as_str() {
                "handler" => {
                    has_handler = true;
                    let actual = self.check_expr(value);
                    let expected = Type::Function {
                        params: vec![Type::Named("WebSocket".to_string())],
                        ret: Box::new(Type::Apply {
                            name: "Promise".to_string(),
                            args: vec![Type::Void],
                        }),
                    };
                    if !matches!(actual, ValueType::Error)
                        && !self.is_assignable(&expected, &actual)
                    {
                        self.error(
                            "E0308",
                            "a WebSocket route handler must be `(socket: WebSocket) => Promise<void>`"
                                .to_string(),
                            Some("handler"),
                        );
                    }
                }
                "preHandler" => {
                    pre_handlers = Some(value);
                }
                "config" => {
                    self.check_http_websocket_config(value);
                }
                "origins" | "subprotocols" => {
                    let expected = Type::Array(Box::new(Type::Str));
                    let actual = self.check_expr_as(value, &expected);
                    self.require_assignable(&expected, &actual, field, "E0308");
                }
                "maxMessageBytes" => {
                    let actual = self.check_expr_as(value, &Type::I64);
                    self.require_assignable(&Type::I64, &actual, field, "E0308");
                }
                _ => {
                    self.check_expr(value);
                    self.error(
                        "E0609",
                        format!("unknown WebSocket route option `{field}`"),
                        Some(field),
                    );
                }
            }
        }
        // The same named, synchronous `HttpRequest` callbacks an HTTP route
        // takes, run against the upgrade request before it is accepted: the
        // one place a socket route can read cookies and headers to decide who
        // may connect.
        if let Some(pre_handlers) = pre_handlers {
            self.check_http_route_pre_handlers(pre_handlers);
        }
        if !has_handler {
            self.error(
                "E2741",
                "WebSocket route options object is missing required field `handler`".to_string(),
                Some("ws"),
            );
        }
    }

    fn check_http_route_options(&mut self, method: &str, args: &[Expr]) {
        if args.len() != 2 {
            self.error(
                "E0061",
                format!(
                    "method `{method}` expects 2 argument(s), but {} were provided",
                    args.len()
                ),
                Some(method),
            );
        }
        if let Some(path) = args.first() {
            let actual = self.check_expr(path);
            self.require_assignable(&Type::Str, &actual, method, "E0308");
        }
        let path_params = args
            .first()
            .and_then(|path| match path {
                Expr {
                    kind: ExprKind::StrLit(path),
                    ..
                } => Some(http_path_params(path)),
                _ => None,
            })
            .unwrap_or_default();
        let Some(options) = args.get(1) else {
            return;
        };
        let Expr {
            kind: ExprKind::ObjectLit(fields),
            ..
        } = options
        else {
            self.check_expr(options);
            self.error(
                "E0308",
                "HTTP routes expect a route options object with a `handler` field".to_string(),
                Some(method),
            );
            return;
        };
        let mut handler = None;
        let mut pre_handlers = None;
        let mut contract = HttpRouteContract::default();
        for (field, value) in fields {
            match field.as_str() {
                "handler" => {
                    handler = Some(value);
                }
                "preHandler" => {
                    pre_handlers = Some(value);
                }
                "body" | "params" | "query" | "headers" | "cookies" => {
                    if let Some(schema) = self.check_http_schema_reference(field, value) {
                        if field == "params" {
                            if let Type::Named(name) = &schema {
                                contract.params_schema = Some(name.clone());
                            }
                        }
                        // `body: TextBody` and `body: BytesBody` hand the
                        // handler the text or the bytes themselves rather than
                        // an object, which is the whole of what those two names are for.
                        let schema = match &schema {
                            Type::Named(name) => {
                                crate::http_body::request_channel_type(field, name)
                            }
                            other => other.clone(),
                        };
                        contract.request_fields.push(Field {
                            name: field.clone(),
                            ty: schema,
                            readonly: true,
                            optional: false,
                            decorators: Vec::new(),
                            span: Span::DUMMY,
                        });
                    }
                }
                "response" => {
                    contract.responses = self.check_http_response_schema_reference(value);
                }
                "config" => {
                    self.check_http_route_config(value);
                }
                _ => {
                    self.check_expr(value);
                    self.error(
                        "E0609",
                        format!("unknown HTTP route option `{field}`"),
                        Some(field),
                    );
                }
            }
        }
        self.check_http_path_params(method, &path_params, contract.params_schema.as_deref());
        if let Some(pre_handlers) = pre_handlers {
            self.check_http_route_pre_handlers(pre_handlers);
        }
        let Some(handler) = handler else {
            self.error(
                "E2741",
                "HTTP route options object is missing required field `handler`".to_string(),
                Some(method),
            );
            return;
        };
        if contract.responses.is_empty() {
            self.error(
                "E2741",
                "HTTP route options object is missing required field `response`".to_string(),
                Some(method),
            );
        }
        self.check_http_route_handler(handler, &contract);
    }

    /// A route pre-handler is deliberately a named, synchronous function. The
    /// router stores a static table of native callbacks, so accepting closures,
    /// arbitrary function values, or promises here would either lose captured
    /// state or make the request path depend on allocation and scheduling.
    fn check_http_route_pre_handlers(&mut self, value: &Expr) {
        let ExprKind::ArrayLit(pre_handlers) = value.kind() else {
            self.check_expr(value);
            self.error(
                "E0308",
                "HTTP route `preHandler` must be an array literal of named functions".to_string(),
                Some("preHandler"),
            );
            return;
        };
        let expected = Type::Function {
            params: vec![Type::Named("HttpRequest".to_string())],
            ret: Box::new(Type::Union(vec![
                Type::Named("HttpResponse".to_string()),
                Type::Lit(Box::new(Expr::synthetic(ExprKind::BoolLit(true)))),
            ])),
        };
        for pre_handler in pre_handlers {
            let actual = self.check_expr(pre_handler);
            let ExprKind::Ident(name) = pre_handler.kind() else {
                self.error(
                    "E0308",
                    "HTTP route `preHandler` entries must be named functions".to_string(),
                    Some("preHandler"),
                );
                continue;
            };
            if !self.is_assignable(&expected, &actual) {
                self.error(
                    "E0308",
                    format!(
                        "HTTP route preHandler `{name}` must accept `HttpRequest` and return `HttpResponse | true`"
                    ),
                    Some(name),
                );
            }
        }
    }

    /// Type-checks the route `config` object (`bodyLimit`, `rateLimit`). This is
    /// the contract only: the fields are validated for shape and type but do not
    /// yet affect the runtime.
    fn check_http_route_config(&mut self, value: &Expr) {
        let Expr {
            kind: ExprKind::ObjectLit(fields),
            ..
        } = value
        else {
            self.check_expr(value);
            self.error(
                "E0308",
                "HTTP route `config` must be an object literal".to_string(),
                Some("config"),
            );
            return;
        };
        for (field, value) in fields {
            match field.as_str() {
                "bodyLimit" => {
                    self.check_http_config_body_limit(value);
                }
                "rateLimit" => {
                    self.check_http_rate_limit(value, "HTTP route config");
                }
                _ => {
                    self.check_expr(value);
                    self.error(
                        "E0609",
                        format!("unknown HTTP route config option `{field}`"),
                        Some(field),
                    );
                }
            }
        }
    }

    /// `subject` names where the limit was written, so the same check serves
    /// a route's `config` and the `app.rateLimit(...)` that covers every route.
    fn check_http_rate_limit(&mut self, value: &Expr, subject: &str) {
        let Expr {
            kind: ExprKind::ObjectLit(fields),
            ..
        } = value
        else {
            self.check_expr(value);
            // Why a literal and not a value: `timeWindow` is written as text
            // (`"1 minute"`) and read during compilation, so the runtime never
            // carries a second parser that could disagree with the checker. The
            // same rule applies to `bodyLimit` and to a route's own limit.
            self.error_at_with_help(
                "E0308",
                format!("{subject} `rateLimit` must be written out here, not passed as a value"),
                value.span,
                vec![
                    "write the object at the call, as in `{ max: 100, timeWindow: \"1 minute\" }`: `timeWindow` is read during compilation, so it has to be visible here".to_string(),
                ],
            );
            return;
        };
        let mut seen_max = false;
        let mut seen_time_window = false;
        for (field, value) in fields {
            match field.as_str() {
                "max" => {
                    seen_max = true;
                    let actual = self.check_expr(value);
                    self.require_http_config_integer("max", &actual);
                    if matches!(value.kind(), ExprKind::IntLit(number) if *number <= 0)
                        || matches!(value.kind(), ExprKind::UIntLit(number) if *number == 0)
                    {
                        self.error_at_with_help(
                            "E0707",
                            format!("{subject} `rateLimit.max` must be greater than zero"),
                            value.span,
                            vec!["a limit of zero would refuse every request; leave `rateLimit` out to impose no limit".to_string()],
                        );
                    }
                }
                "timeWindow" => {
                    seen_time_window = true;
                    self.check_http_config_time_window_in(value, subject);
                }
                _ => {
                    self.check_expr(value);
                    self.error(
                        "E0609",
                        format!("unknown {subject} rateLimit option `{field}`"),
                        Some(field),
                    );
                }
            }
        }
        if !seen_max {
            self.error(
                "E2741",
                format!("{subject} `rateLimit` is missing required field `max`"),
                Some("rateLimit"),
            );
        }
        if !seen_time_window {
            self.error(
                "E2741",
                format!("{subject} `rateLimit` is missing required field `timeWindow`"),
                Some("rateLimit"),
            );
        }
    }

    /// Accepts any integer-typed value (literal or concrete `i32`/`u32`/`usize`/…).
    /// The rate-limit `max` count is commonly written as a plain literal, so a
    /// strict `u32` annotation would be too rigid.
    fn require_http_config_integer(&mut self, field: &str, actual: &ValueType) {
        let is_integer = matches!(
            actual,
            ValueType::IntegerLiteral | ValueType::UnsignedIntegerLiteral
        ) || value_type_to_type(actual)
            .is_some_and(|ty| is_integer_type(transparent_type(&ty)));
        if !is_integer && !matches!(actual, ValueType::Error | ValueType::Unknown) {
            self.error(
                "E0308",
                format!("HTTP route config `{field}` must be an integer"),
                Some(field),
            );
        }
    }

    /// `bodyLimit` is a string literal like `"5mb"`, `"512kib"`, or `"off"`. The
    /// format is validated at compile time and lowered to a byte count by codegen.
    fn check_http_config_body_limit(&mut self, value: &Expr) {
        let Expr {
            kind: ExprKind::StrLit(text),
            ..
        } = value
        else {
            self.check_expr(value);
            self.error(
                "E0308",
                "HTTP route config `bodyLimit` must be a string literal like `\"5mb\"` or `\"off\"`"
                    .to_string(),
                Some("bodyLimit"),
            );
            return;
        };
        if let Err(message) = crate::http_config::parse_body_limit(text) {
            self.error(
                "E3114",
                format!("invalid `bodyLimit`: {message}"),
                Some("bodyLimit"),
            );
        }
    }

    /// `timeWindow` is a string literal like `"1m"`, `"30s"`, or `"10 seconds"`.
    fn check_http_config_time_window_in(&mut self, value: &Expr, subject: &str) {
        let Expr {
            kind: ExprKind::StrLit(text),
            ..
        } = value
        else {
            self.check_expr(value);
            self.error_at(
                "E0308",
                format!(
                    "{subject} `timeWindow` must be a string literal like `\"1m\"` or `\"30s\"`"
                ),
                value.span,
            );
            return;
        };
        match crate::http_config::parse_time_window(text) {
            Ok(duration) if duration.is_zero() => self.error_at(
                "E0707",
                format!("{subject} `rateLimit.timeWindow` must be greater than zero"),
                value.span,
            ),
            Ok(_) => {}
            Err(message) => self.error_at(
                "E3115",
                format!("invalid `timeWindow`: {message}"),
                value.span,
            ),
        }
    }

    fn check_http_path_params(
        &mut self,
        method: &str,
        path_params: &[String],
        params_schema: Option<&str>,
    ) {
        let mut seen = HashSet::new();
        for param in path_params {
            if !seen.insert(param) {
                self.error(
                    "E2300",
                    format!("duplicate HTTP path param `{param}`"),
                    Some(param),
                );
            }
        }
        let Some(schema_name) = params_schema else {
            if let Some(param) = path_params.first() {
                self.error(
                    "E2741",
                    format!(
                        "HTTP route `{method}` path declares `:{param}` but route options are missing `params` schema"
                    ),
                    Some(param),
                );
            }
            return;
        };
        let Some(fields) = self.interfaces.get(schema_name).cloned() else {
            return;
        };
        for param in path_params {
            if !fields.iter().any(|field| field.name == *param) {
                self.error(
                    "E2741",
                    format!(
                        "HTTP route path param `:{param}` is missing from params schema `{schema_name}`"
                    ),
                    Some(param),
                );
            }
        }
        for field in fields.iter().filter(|field| !field.optional) {
            if !path_params.iter().any(|param| param == &field.name) {
                self.error(
                    "E2741",
                    format!(
                        "required params schema field `{}` is missing from HTTP route path",
                        field.name
                    ),
                    Some(&field.name),
                );
            }
        }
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

    /// `response.json<T>()`.
    ///
    /// The type argument is required and has to name a data interface: the
    /// decoder builds a reader from that interface's fields, so there is
    /// nothing to read a document against without one. The result is the same
    /// `Result<T, JsonError>` a `T.fromJson(text)` produces, because it is the
    /// same reader; a caller that already handles one handles the other.
    fn check_http_client_response_json(
        &mut self,
        type_args: &[Type],
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        if !args.is_empty() {
            self.error(
                "E0061",
                format!(
                    "method `json` expects 0 argument(s), but {} were provided",
                    args.len()
                ),
                Some(method),
            );
            for arg in args {
                self.check_expr(arg);
            }
        }
        let [type_arg] = type_args else {
            self.error_with_help(
                "E0107",
                "`json` needs the type to read the body as".to_string(),
                Some(method),
                vec![
                    "write `response.json<User>()`, naming an interface; the decoder reads a document against that interface's fields".to_string(),
                ],
            );
            return ValueType::Error;
        };
        let Type::Named(name) = transparent_type(type_arg) else {
            self.error_with_help(
                "E0308",
                format!("`json` reads a body as an interface, and `{type_arg}` is not one"),
                Some(method),
                vec!["name an interface, as in `response.json<User>()`".to_string()],
            );
            return ValueType::Error;
        };
        if !self.interfaces.contains_key(name) {
            self.error_with_help(
                "E0412",
                format!("cannot find type `{name}` in this scope"),
                Some(method),
                vec![format!(
                    "import or declare `{name}` here; the decoder is built from its fields"
                )],
            );
            return ValueType::Error;
        }
        // The same question `T.fromJson(...)` asks, asked through the same
        // function: one reader, one rule about what it can read.
        if !crate::automatic_data_methods::supports_json(
            &Type::Named(name.to_string()),
            &self.interfaces,
            &self.data_interfaces,
        ) {
            self.error_with_help(
                "E0277",
                format!("`{name}` cannot be read from JSON"),
                Some(method),
                vec![format!(
                    "every field of `{name}` has to be a type JSON carries, which is the same rule `{name}.fromJson(...)` follows"
                )],
            );
            return ValueType::Error;
        }
        ValueType::Known(Type::Result {
            success: Box::new(Type::Named(name.to_string())),
            error: Box::new(Type::Named("JsonError".to_string())),
        })
    }

    fn check_http_route_handler(&mut self, handler: &Expr, contract: &HttpRouteContract) {
        let request_ty = Type::Object(contract.request_fields.clone());
        let response_ty = http_response_union_type(&contract.responses);
        let reply_ty = Type::Apply {
            name: "HttpReply".to_string(),
            args: vec![http_response_map_type(&contract.responses)],
        };
        let reply_expected = Type::Function {
            params: vec![request_ty.clone(), reply_ty],
            ret: Box::new(Type::Void),
        };
        let async_reply_expected = Type::Function {
            params: match &reply_expected {
                Type::Function { params, .. } => params.clone(),
                _ => unreachable!(),
            },
            ret: Box::new(promise_of(Type::Void)),
        };
        let direct_expected = Type::Function {
            params: vec![request_ty.clone()],
            ret: Box::new(response_ty),
        };
        // Anchor handler diagnostics on the handler itself: a named handler
        // resolves to its `handler: name` reference; an inline handler falls
        // back to the `handler` key.
        let handler_subject: &str = match handler.kind() {
            ExprKind::Ident(name) => name,
            _ => "handler",
        };
        // The arity is decided before the handler is checked against anything.
        // A handler that takes only a request answers by returning, which the
        // language no longer has a way to do, so checking it against that shape
        // would report every way it fails to be a thing that does not exist,
        // ahead of the one message that says so.
        if self.takes_only_a_request(handler) {
            self.refuse_direct_http_route_handler(handler, handler_subject, contract);
            return;
        }
        // The server calls a handler with no `catch` around it, so an error
        // that leaves one has nowhere to go. The generic refusal would say to
        // declare the effect on a type the route owns, which no program can do.
        let effects = self.expression_function_effects(handler);
        if !effects.is_empty() {
            let thrown = effects
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(" | ");
            self.error_at_with_help(
                "E3298",
                format!(
                    "an HTTP route `handler` cannot throw `{thrown}`: the server calls it with no `catch` around it"
                ),
                handler.span,
                vec![format!(
                    "catch `{thrown}` inside the handler and answer with `reply.status(...)`"
                )],
            );
        }
        let declaring = |expected: &Type| {
            if effects.is_empty() {
                expected.clone()
            } else {
                Type::Throws {
                    function: Box::new(expected.clone()),
                    effects: effects.clone(),
                }
            }
        };
        let actual = match handler.kind() {
            ExprKind::ArrowFn {
                is_async: true,
                params,
                ..
            } if params.len() == 2 => {
                self.check_expr_as(handler, &declaring(&async_reply_expected))
            }
            ExprKind::ArrowFn { params, .. } if params.len() == 2 => {
                self.check_expr_as(handler, &declaring(&reply_expected))
            }
            ExprKind::Ident(_) => self.check_expr(handler),
            _ => self.check_expr_as(handler, &declaring(&reply_expected)),
        };
        // The same shape recognized from the type alone, for a handler whose
        // arity this file cannot see.
        if self.is_assignable(&direct_expected, &actual)
            || self.is_legacy_http_schema_handler(&actual)
        {
            self.refuse_direct_http_route_handler(handler, handler_subject, contract);
            return;
        }
        let inline_reply_handler =
            matches!(handler.kind(), ExprKind::ArrowFn { params, .. } if params.len() == 2);
        if inline_reply_handler
            || self.is_http_reply_handler_assignable(&reply_expected, &actual)
            || self.is_http_reply_handler_assignable(&async_reply_expected, &actual)
        {
            self.check_http_reply_flow(handler);
            return;
        }
        // A handler declared in another module names its request type there.
        // This file resolves the route against the handler's own signature, so
        // a type it cannot see makes the parameter unresolvable and the
        // comparison fail for a reason that has nothing to do with the shape
        // the message describes. Naming the type is what makes the error
        // actionable: the fix is one import, not a rewritten handler.
        if let Some(unresolved) = self.unresolved_http_handler_type(&actual) {
            self.error(
                "E3110",
                format!(
                    "HTTP route `handler` names `{unresolved}`, which this module does not import"
                ),
                Some(handler_subject),
            );
            return;
        }
        self.error(
            "E0308",
            "HTTP route `handler` must accept the inferred route request plus `HttpReply` and return `void` or `Promise<void>`".to_string(),
            Some(handler_subject),
        );
    }

    /// The first type named in a handler's signature that this module cannot
    /// resolve, if any. See the call site.
    fn unresolved_http_handler_type(&self, actual: &ValueType) -> Option<String> {
        let ValueType::Known(Type::Function { params, ret }) = actual else {
            return None;
        };
        params
            .iter()
            .chain(std::iter::once(ret.as_ref()))
            .find_map(|ty| self.first_unresolved_type_name(ty))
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

    fn is_http_reply_handler_assignable(&self, expected: &Type, actual: &ValueType) -> bool {
        let Type::Function {
            params: expected_params,
            ret: expected_ret,
        } = expected
        else {
            return false;
        };
        let ValueType::Known(Type::Function {
            params: actual_params,
            ret: actual_ret,
        }) = actual
        else {
            return false;
        };
        if expected_params.len() != actual_params.len() || expected_params.len() != 2 {
            return false;
        }
        let request_matches = self.is_assignable(
            &actual_params[0],
            &ValueType::Known(expected_params[0].clone()),
        );
        let reply_matches =
            self.http_reply_parameter_matches(&expected_params[1], &actual_params[1]);
        let return_matches = transparent_type(expected_ret) == transparent_type(actual_ret);
        request_matches && reply_matches && return_matches
    }

    /// Whether a handler's declared `HttpReply<T>` describes this route's
    /// responses.
    ///
    /// The route builds its expectation as a map from status to schema, which
    /// is what an inline handler infers and therefore matches exactly. A named
    /// handler writes its own annotation, and what it can write there is the
    /// schema itself, or the union of the schemas when the route declares more
    /// than one status: there is no way to spell the status map in source. So a
    /// route with `response: { 200: User, 404: ApiError }` accepted an inline
    /// handler and rejected the identical named one, which ruled out the whole
    /// controller-per-module arrangement for any route with an error response.
    fn http_reply_parameter_matches(&self, expected: &Type, actual: &Type) -> bool {
        if self.is_assignable(expected, &ValueType::Known(actual.clone())) {
            return true;
        }
        let (Some(expected_payload), Some(actual_payload)) =
            (http_reply_payload(expected), http_reply_payload(actual))
        else {
            return false;
        };
        let Type::Object(statuses) = transparent_type(expected_payload) else {
            return false;
        };
        let declared = statuses
            .iter()
            .map(|field| transparent_type(&field.ty).clone())
            .collect::<Vec<_>>();
        let written = match transparent_type(actual_payload) {
            Type::Union(variants) => variants
                .iter()
                .map(|variant| transparent_type(variant).clone())
                .collect::<Vec<_>>(),
            single => vec![single.clone()],
        };
        // Order is not part of the contract: `A | B` and `B | A` name the same
        // set of responses, and so does a route that lists 404 before 200.
        declared.iter().all(|ty| written.contains(ty))
            && written.iter().all(|ty| declared.contains(ty))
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

    /// Says what the handler has to become, on the handler itself.
    ///
    /// The range used to be the whole `app.get(...)` call, because the subject
    /// was the word `handler` and an inline arrow has no such token to resolve
    /// against; a caret a hundred and fifty characters wide says nothing about
    /// where to type. The status in the `help:` is the route's own when it
    /// declares exactly one, since that is the value the rewritten line needs
    /// and the route already knows it.
    fn refuse_direct_http_route_handler(
        &mut self,
        handler: &Expr,
        handler_subject: &str,
        contract: &HttpRouteContract,
    ) {
        // Read from the registered enum rather than from a table of its own: a
        // second copy of the status names is a second thing to keep in step
        // with the first, and this file has been bitten by exactly that.
        let status = match contract.responses.as_slice() {
            [(status, _)] => self
                .enums
                .get("HttpStatus")
                .and_then(|info| {
                    info.members.iter().find_map(|(name, value)| {
                        matches!(value.kind(), ExprKind::IntLit(code) if *code == i128::from(*status))
                            .then(|| format!("HttpStatus.{name}"))
                    })
                })
                .unwrap_or_else(|| "HttpStatus.X".to_string()),
            _ => "HttpStatus.X".to_string(),
        };
        let help = vec![format!(
            "take `(request, reply)` and replace `return value` with `reply.status({status}).send(value)`; a handler answers through the reply and returns nothing"
        )];
        let message = "HTTP route `handler` must use `(request, reply)` and send responses with `reply.status(HttpStatus.X).send(value)`".to_string();
        match handler.kind() {
            ExprKind::Ident(_) => {
                self.error_with_help("E3108", message, Some(handler_subject), help)
            }
            _ => self.error_at_with_help("E3108", message, handler.span, help),
        }
    }

    fn check_http_reply_flow(&mut self, handler: &Expr) {
        let metadata = match handler.kind() {
            ExprKind::ArrowFn { params, body, .. } => Some((params.clone(), body.clone())),
            ExprKind::Ident(name) => self
                .fn_body_metadata
                .get(name)
                .map(|metadata| (metadata.params.clone(), metadata.body.clone())),
            _ => None,
        };
        let Some((params, body)) = metadata else {
            return;
        };
        let Some(reply_name) = params.get(1).and_then(http_named_param) else {
            return;
        };
        if http_reply_flow_contains_complex_control(&body) {
            self.warning(
                "E3109",
                "HTTP route handler uses complex control flow that should be reviewed by lint-level analysis".to_string(),
                Some(&reply_name),
            );
        }
        let paths = self.analyze_http_reply_flow_block(
            &body,
            &reply_name,
            vec![HttpReplyFlowPath {
                sent: false,
                streamed: false,
                open: true,
            }],
        );
        if paths.iter().any(|path| path.open && !path.sent) {
            self.error(
                "E3100",
                "HTTP route handler must send a response with `reply.status(...).send(...)` on every success path".to_string(),
                Some(&reply_name),
            );
        }
    }

    /// Checks `listen(port)` and `listen(port, options)`.
    ///
    /// The option values that are written as human-readable strings are parsed
    /// here rather than at run time, the same way `bodyLimit` and
    /// `rateLimit.timeWindow` are: a malformed duration is a typo, and a typo
    /// belongs in a compiler error rather than in a server that starts without
    /// the limit the program asked for.
    fn check_http_listen(&mut self, args: &[Expr]) {
        let ([port] | [port, _]) = args else {
            self.error(
                "E0061",
                format!(
                    "`listen` expects 1 to 2 argument(s), but {} were provided",
                    args.len()
                ),
                Some("listen"),
            );
            for arg in args {
                self.check_expr(arg);
            }
            return;
        };
        let actual = self.check_expr_as(port, &Type::I32);
        if !self.is_assignable(&Type::I32, &actual) {
            self.error(
                "E0308",
                format!("`listen` port expects `i32`, found `{}`", actual.display()),
                expression_subject(port),
            );
        }
        // A literal outside the port range can only ever fail, so it fails now
        // rather than at run time. A port computed at run time is still checked
        // by the runtime, which reports it as `ERR_HTTP_LISTEN`.
        if let ExprKind::IntLit(value) = port.kind() {
            if !(0..=65535).contains(value) {
                self.error_at_with_help(
                    "E3111",
                    format!("`{value}` is not a valid port; a port is between 0 and 65535"),
                    port.span,
                    vec!["write a port in the range 0 to 65535, such as `3000`".to_string()],
                );
            }
        }
        let Some(options) = args.get(1) else {
            return;
        };
        if !self.interfaces.contains_key("ServerOptions") {
            self.error(
                "E0412",
                "cannot find type `ServerOptions` in this scope".to_string(),
                Some("listen"),
            );
            self.check_expr(options);
            return;
        }
        if !self.require_http_listen_options_literal(options) {
            self.check_expr(options);
            return;
        }
        // `rateLimit` and `tls` each carry a named type of their own, so a file
        // that writes one of those literals without importing the type would
        // otherwise fail as a plain mismatch against `ServerOptions`, which
        // names neither the field nor the missing import. Reporting the missing
        // type here also gives the editor the import code action it already
        // offers for `E0412`.
        // `rateLimit` is deliberately absent: it is no longer a `listen` option,
        // and telling its reader to import a type would send them further from
        // the fix rather than toward it. The migration diagnostic below names
        // where the limit goes instead.
        for (field, named) in [("tls", "TlsOptions")] {
            if self.http_listen_options_field(options, field).is_some()
                && !self.interfaces.contains_key(named)
            {
                let span = self.current_span();
                self.diagnostics.push(CheckDiagnostic {
                    code: "E0412",
                    severity: CheckSeverity::Error,
                    message: format!("cannot find type `{named}` in this scope"),
                    span,
                    subject: Some(field.to_string()),
                    help: vec![format!("add `{named}` to the import from `tyrus:http`")],
                    prefer_declaration: false,
                });
                self.check_expr(options);
                return;
            }
        }
        let expected = Type::Named("ServerOptions".to_string());
        let actual = self.check_expr_as(options, &expected);
        // The per-option checks run first because they name the option and the
        // reason: `rateLimit` written without `timeWindow` should say which
        // field is missing, not that the whole literal is not a `ServerOptions`.
        // The generic mismatch is only worth reporting when nothing more
        // specific was found.
        let before = self.diagnostics.len();
        self.check_http_server_option_literals(options);
        if self.diagnostics.len() == before && !self.is_assignable(&expected, &actual) {
            self.error(
                "E0308",
                format!(
                    "`listen` options expect `ServerOptions`, found `{}`",
                    actual.display()
                ),
                expression_subject(options),
            );
        }
    }

    /// Reports a CORS configuration that the runtime would refuse at startup, or
    /// that a browser would silently never match.
    ///
    /// The literal is visible here, which is the whole reason to check it here:
    /// a CORS mistake that is only caught at startup is caught by whoever runs
    /// the program, not by whoever wrote it, and the two are often not the same
    /// person on the same day. The runtime keeps its own copy of these rules for
    /// values this pass cannot see.
    fn check_http_cors_literals(&mut self, fields: &[(String, Expr)]) {
        let credentials = fields
            .iter()
            .find(|(name, _)| name == "credentials")
            .filter(|(_, value)| matches!(value.kind(), ExprKind::BoolLit(true)));

        for (name, value) in fields {
            let ExprKind::ArrayLit(entries) = value.kind() else {
                continue;
            };
            match name.as_str() {
                // `methods` is absent on purpose: it is a union of method
                // literals, so `"*"` is already a type error there and a second
                // diagnostic for the same token would only be noise.
                "origin" | "allowedHeaders" => {
                    // `Access-Control-Allow-Credentials: true` beside a wildcard
                    // is not a stricter-of-the-two situation: a browser refuses
                    // the pair outright, so the request fails rather than being
                    // narrowed. Writing both is always a mistake about what one
                    // of them means.
                    if credentials.is_some() {
                        if let Some(wildcard) = entries.iter().find(
                            |entry| matches!(entry.kind(), ExprKind::StrLit(text) if text == "*"),
                        ) {
                            self.error_at_with_help(
                                "E2742",
                                format!(
                                    "CORS `{name}` cannot be `\"*\"` while `credentials` is `true`"
                                ),
                                wildcard.span,
                                vec![
                                    format!(
                                        "a browser refuses this pair, so every credentialed request would fail; list the exact {} instead, or set `credentials: false`",
                                        if name == "origin" { "origins" } else { "headers" }
                                    ),
                                ],
                            );
                        }
                    }
                }
                _ => {}
            }
            match name.as_str() {
                "origin" => {
                    if entries.is_empty() {
                        self.error_at_with_help(
                            "E2743",
                            "CORS `origin` cannot be empty".to_string(),
                            value.span,
                            vec!["an empty list matches no origin at all, which refuses every cross-origin request; remove the `cors` call if that is what you want".to_string()],
                        );
                    }
                    for entry in entries {
                        let ExprKind::StrLit(origin) = entry.kind() else {
                            continue;
                        };
                        if let Some(reason) = invalid_cors_origin(origin) {
                            self.error_at_with_help(
                                "E2743",
                                format!("`{origin}` is not a valid CORS origin"),
                                entry.span,
                                vec![reason],
                            );
                        }
                    }
                }
                "allowedHeaders" | "exposedHeaders" => {
                    for entry in entries {
                        let ExprKind::StrLit(header) = entry.kind() else {
                            continue;
                        };
                        if header != "*" && !is_http_header_name(header) {
                            self.error_at_with_help(
                                "E2743",
                                format!("`{header}` is not a valid header name"),
                                entry.span,
                                vec!["a header name may contain letters, digits and `!#$%&'*+-.^_`|~`".to_string()],
                            );
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// One field of a `listen` options literal, when it is written as one.
    fn http_listen_options_field<'a>(&self, options: &'a Expr, name: &str) -> Option<&'a Expr> {
        let ExprKind::ObjectLit(fields) = options.kind() else {
            return None;
        };
        fields
            .iter()
            .find(|(field, _)| field == name)
            .map(|(_, value)| value)
    }

    /// `listen` options are read at compile time, so they are written inline.
    ///
    /// `requestTimeout` is a duration in words, and it is parsed during
    /// compilation for the same reason `bodyLimit` and `rateLimit.timeWindow`
    /// are: a malformed one should be a compiler error, not a server that
    /// starts without the limit the program asked for. That is only possible
    /// while the value is visible here.
    fn require_http_listen_options_literal(&mut self, options: &Expr) -> bool {
        if matches!(options.kind(), ExprKind::ObjectLit(_)) {
            return true;
        }
        self.error_at(
            "E3113",
            "`listen` options must be written as an object literal".to_string(),
            options.span,
        );
        false
    }

    fn check_http_server_option_literals(&mut self, options: &Expr) {
        let ExprKind::ObjectLit(fields) = options.kind() else {
            return;
        };
        for (name, value) in fields {
            match name.as_str() {
                "requestTimeout" | "shutdownTimeout" => {
                    let ExprKind::StrLit(window) = value.kind() else {
                        continue;
                    };
                    if let Err(reason) = crate::http_config::parse_time_window(window) {
                        self.error_at("E3112", reason, value.span);
                    }
                }
                "host" => {
                    let ExprKind::StrLit(host) = value.kind() else {
                        continue;
                    };
                    if host.trim().parse::<std::net::IpAddr>().is_err() {
                        self.error_at(
                            "E3112",
                            format!("`{host}` is not a valid host address"),
                            value.span,
                        );
                    }
                }
                // The server-wide limit moved to the router, beside the other
                // two server policies. `listen` carries the address and the
                // connection; what the server enforces is readable from the
                // router, in one place, instead of being split between the two.
                "rateLimit" => {
                    self.check_http_rate_limit(value, "server");
                    self.error_at_with_help(
                        "E3294",
                        "`rateLimit` is a server policy, and `listen` options carry the address and the connection".to_string(),
                        value.span,
                        vec![
                            "move it to `app.rateLimit({ max: ..., timeWindow: ... })`, beside `app.cors(...)` and `app.trustedProxies(...)`; a route that declares `config.rateLimit` still counts against its own".to_string(),
                        ],
                    );
                }
                // Both are slowloris defences, and both are on by default. The
                // check here is only that a value written down is usable: an
                // option whose "off" is a denial of service has no "off".
                "headerTimeout" => {
                    let ExprKind::StrLit(window) = value.kind() else {
                        continue;
                    };
                    match crate::http_config::parse_time_window(window) {
                        Err(reason) => self.error_at("E3112", reason, value.span),
                        Ok(duration) if duration.is_zero() => self.error_at_with_help(
                            "E3112",
                            "`headerTimeout` must be greater than zero".to_string(),
                            value.span,
                            vec!["a zero clock would cut off every connection before it could send a request".to_string()],
                        ),
                        Ok(_) => {}
                    }
                }
                "maxHeaderSize" => {
                    let ExprKind::StrLit(size) = value.kind() else {
                        continue;
                    };
                    match crate::http_config::parse_body_limit(size) {
                        Err(_) | Ok(crate::http_config::BodyLimit::Off) => self.error_at_with_help(
                            "E3112",
                            format!("`{size}` is not a valid header size"),
                            value.span,
                            vec![
                                "use a byte size like `\"32kb\"` or `\"64kib\"`".to_string(),
                                "`\"off\"` is not accepted here: an unbounded header block is what a slowloris client sends".to_string(),
                            ],
                        ),
                        Ok(crate::http_config::BodyLimit::Bytes(bytes))
                            if bytes < crate::http_config::MIN_MAX_HEADER_BYTES =>
                        {
                            self.error_at_with_help(
                                "E3112",
                                format!(
                                    "`maxHeaderSize` must be at least {} bytes",
                                    crate::http_config::MIN_MAX_HEADER_BYTES
                                ),
                                value.span,
                                vec![
                                    "the HTTP/1 parser refuses to run below this, so a smaller value would stop the server on its first connection rather than tighten anything".to_string(),
                                    "write `\"8kib\"` for the smallest accepted header block".to_string(),
                                ],
                            );
                        }
                        Ok(_) => {}
                    }
                }
                "maxConcurrentRequests" | "maxConnections" => {
                    let ExprKind::IntLit(limit) = value.kind() else {
                        continue;
                    };
                    if *limit <= 0 {
                        self.error_at(
                            "E3112",
                            format!("`{name}` must be greater than zero"),
                            value.span,
                        );
                    }
                }
                // A path is checked for being written at all, not for existing:
                // the file is read when the server starts, and a check here
                // would be answering a question about the machine that compiles
                // rather than the machine that serves.
                "tls" => {
                    let ExprKind::ObjectLit(tls) = value.kind() else {
                        continue;
                    };
                    for (field, path) in tls {
                        let ExprKind::StrLit(path) = path.kind() else {
                            continue;
                        };
                        if path.trim().is_empty() {
                            self.error_at_with_help(
                                "E3112",
                                format!("`tls.{field}` must name a file"),
                                value.span,
                                vec![format!(
                                    "write the path to the PEM file holding the {}",
                                    if field == "cert" {
                                        "certificate chain"
                                    } else {
                                        "private key"
                                    }
                                )],
                            );
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// Reports a trusted proxy written as a literal that the runtime will reject.
    ///
    /// The whole list is refused at run time when one entry is malformed,
    /// because a silently dropped network would leave those clients sharing the
    /// proxy's rate limit bucket. A literal is knowable here, so the typo is
    /// reported at the entry that has it instead of at startup.
    fn check_http_trusted_proxy_literals(&mut self, arg: &Expr) {
        let ExprKind::ArrayLit(values) = arg.kind() else {
            return;
        };
        for value in values {
            let ExprKind::StrLit(proxy) = value.kind() else {
                continue;
            };
            if parse_trusted_proxy(proxy).is_none() {
                self.error_at(
                    "E3116",
                    format!("`{proxy}` is not a valid trusted proxy address or network"),
                    value.span,
                );
            }
        }
    }

    /// Reports a header name written as a literal that the runtime will reject.
    ///
    /// The native reply calls validate every name, but a generated program
    /// discards their result, so a rejected header is a header that silently
    /// never existed. A name written in the source is knowable here, which
    /// turns that runtime rejection into an error at the literal that caused
    /// it. A name computed at run time still relies on the runtime's check.
    fn check_http_header_name_literal(&mut self, arg: &Expr, method: &str) {
        let ExprKind::StrLit(name) = arg.kind() else {
            return;
        };
        if !is_http_header_name(name) {
            self.error_at(
                "E3117",
                format!("`{name}` is not a valid HTTP header name"),
                arg.span,
            );
            return;
        }
        if is_runtime_owned_http_header(name) {
            self.error_at(
                "E3118",
                format!(
                    "`{}` is set by the runtime and cannot be changed by `reply.{method}`",
                    name.to_ascii_lowercase()
                ),
                arg.span,
            );
        }
    }

    /// Reports a finalization chain that sends without choosing a status.
    ///
    /// See [`http_reply_chain_sets_status`]: without it the response goes out
    /// with the slot's initial 500 and a success body.
    fn check_http_reply_chain_status(&mut self, expr: &Expr, reply_name: &str) {
        if http_reply_chain_sets_status(expr, reply_name) {
            return;
        }
        let message = "`reply.send(...)` or `reply.stream()` must be preceded by `reply.status(HttpStatus.X)`";
        match http_reply_send_span(expr, reply_name) {
            Some(span) => self.error_at("E3101", message.to_string(), span),
            None => self.error("E3101", message.to_string(), Some("send")),
        }
    }

    fn analyze_http_reply_flow_block(
        &mut self,
        body: &[Stmt],
        reply_name: &str,
        mut paths: Vec<HttpReplyFlowPath>,
    ) -> Vec<HttpReplyFlowPath> {
        for statement in body {
            if paths.iter().all(|path| !path.open) {
                break;
            }
            match statement.kind() {
                StmtKind::Expr(expr)
                | StmtKind::VarDecl {
                    value: Some(expr), ..
                } if http_reply_finalization_chain_count(expr, reply_name) > 0 => {
                    let send_count = http_reply_finalization_chain_count(expr, reply_name);
                    self.check_http_reply_chain_status(expr, reply_name);
                    let mut reported = false;
                    for path in paths.iter_mut().filter(|path| path.open) {
                        if (path.sent || send_count > 1) && !reported {
                            if path.streamed {
                                self.error_at(
                                    "E3119",
                                    "`reply` cannot be used after `reply.stream()` transfers the response"
                                        .to_string(),
                                    http_reply_method_span(expr, reply_name).unwrap_or(expr.span),
                                );
                            } else {
                                self.error(
                                    "E3104",
                                    "HTTP response was already sent on this controller path"
                                        .to_string(),
                                    Some("send"),
                                );
                            }
                            reported = true;
                        }
                        path.sent = true;
                        path.streamed |= http_reply_chain_opens_writable_stream(expr, reply_name);
                    }
                }
                StmtKind::Expr(expr)
                | StmtKind::VarDecl {
                    value: Some(expr), ..
                } if paths.iter().any(|path| path.open && path.streamed)
                    && http_reply_chain_rooted_expr(expr, reply_name) =>
                {
                    self.error_at(
                        "E3119",
                        "`reply` cannot be used after `reply.stream()` transfers the response"
                            .to_string(),
                        http_reply_method_span(expr, reply_name).unwrap_or(expr.span),
                    );
                }
                StmtKind::Expr(expr) if http_reply_status_without_send_expr(expr, reply_name) => {
                    self.error(
                        "E3102",
                        "`reply.status(...)` must be completed with `.send(...)`".to_string(),
                        Some("status"),
                    );
                }
                StmtKind::Return(None) => {
                    let has_missing_response = paths.iter().any(|path| path.open && !path.sent);
                    if has_missing_response {
                        self.error(
                            "E3100",
                            "HTTP route handler returns before sending a response".to_string(),
                            Some("return"),
                        );
                    }
                    for path in paths.iter_mut().filter(|path| path.open) {
                        path.open = false;
                    }
                }
                StmtKind::Return(Some(expr)) => {
                    let returns_reply_send =
                        http_reply_finalization_chain_count(expr, reply_name) > 0;
                    let has_missing_response = paths
                        .iter()
                        .any(|path| path.open && !path.sent && !returns_reply_send);
                    if has_missing_response {
                        self.error(
                            "E3100",
                            "HTTP route handler returns before sending a response".to_string(),
                            Some("return"),
                        );
                    }
                    if returns_reply_send {
                        let send_count = http_reply_finalization_chain_count(expr, reply_name);
                        self.check_http_reply_chain_status(expr, reply_name);
                        let mut reported = false;
                        for path in paths.iter_mut().filter(|path| path.open) {
                            if (path.sent || send_count > 1) && !reported {
                                if path.streamed {
                                    self.error_at(
                                        "E3119",
                                        "`reply` cannot be used after `reply.stream()` transfers the response"
                                            .to_string(),
                                        http_reply_method_span(expr, reply_name)
                                            .unwrap_or(expr.span),
                                    );
                                } else {
                                    self.error(
                                        "E3104",
                                        "HTTP response was already sent on this controller path"
                                            .to_string(),
                                        Some("send"),
                                    );
                                }
                                reported = true;
                            }
                            path.sent = true;
                            path.streamed |=
                                http_reply_chain_opens_writable_stream(expr, reply_name);
                        }
                    }
                    for path in paths.iter_mut().filter(|path| path.open) {
                        path.open = false;
                    }
                }
                StmtKind::Throw(_) => {
                    for path in paths.iter_mut().filter(|path| path.open) {
                        path.open = false;
                    }
                }
                StmtKind::Expr(Expr {
                    kind:
                        ExprKind::If {
                            then_block,
                            else_block,
                            ..
                        },
                    ..
                }) => {
                    let open_paths = paths
                        .iter()
                        .copied()
                        .filter(|path| path.open)
                        .collect::<Vec<_>>();
                    let closed_paths = paths
                        .iter()
                        .copied()
                        .filter(|path| !path.open)
                        .collect::<Vec<_>>();
                    let mut next_paths = self.analyze_http_reply_flow_block(
                        then_block,
                        reply_name,
                        open_paths.clone(),
                    );
                    if let Some(else_block) = else_block {
                        next_paths.extend(
                            self.analyze_http_reply_flow_block(else_block, reply_name, open_paths),
                        );
                    } else {
                        next_paths.extend(open_paths);
                    }
                    next_paths.extend(closed_paths);
                    paths = merge_http_reply_flow_paths(next_paths);
                }
                _ => {}
            }
        }
        merge_http_reply_flow_paths(paths)
    }

    fn check_http_reply_method(
        &mut self,
        object_ty: &ValueType,
        method: &str,
        args: &[Expr],
        optional_receiver: bool,
    ) -> Option<ValueType> {
        match method {
            "setCookie" => {
                let object_ty = transparent_value_type(object_ty)?;
                http_reply_payload(object_ty)?;
                if !(2..=3).contains(&args.len()) {
                    self.error(
                        "E0061",
                        format!(
                            "`reply.setCookie` expects 2 to 3 argument(s), but {} were provided",
                            args.len()
                        ),
                        Some(method),
                    );
                    for arg in args {
                        self.check_expr(arg);
                    }
                    return Some(ValueType::Known(object_ty.clone()));
                }
                for (index, arg) in args.iter().enumerate() {
                    let expected = if index == 2 {
                        if !self.interfaces.contains_key("CookieOptions") {
                            self.error(
                                "E0412",
                                "cannot find type `CookieOptions` in this scope".to_string(),
                                Some(method),
                            );
                            self.check_expr(arg);
                            continue;
                        }
                        Type::Named("CookieOptions".to_string())
                    } else {
                        Type::Str
                    };
                    let actual = self.check_expr_as(arg, &expected);
                    if !self.is_assignable(&expected, &actual) {
                        let label = match index {
                            0 => "name",
                            1 => "value",
                            _ => "options",
                        };
                        self.error(
                            "E0308",
                            format!(
                                "`reply.setCookie` {label} expects `{expected}`, found `{}`",
                                actual.display()
                            ),
                            expression_subject(arg),
                        );
                    }
                }
                Some(optional_value_type(
                    ValueType::Known(object_ty.clone()),
                    optional_receiver,
                ))
            }
            "clearCookie" => {
                let object_ty = transparent_value_type(object_ty)?;
                http_reply_payload(object_ty)?;
                if args.len() != 1 {
                    self.error(
                        "E0061",
                        format!(
                            "`reply.clearCookie` expects 1 argument(s), but {} were provided",
                            args.len()
                        ),
                        Some(method),
                    );
                    for arg in args {
                        self.check_expr(arg);
                    }
                    return Some(ValueType::Known(object_ty.clone()));
                }
                if let Some(arg) = args.first() {
                    let actual = self.check_expr_as(arg, &Type::Str);
                    if !self.is_assignable(&Type::Str, &actual) {
                        self.error(
                            "E0308",
                            format!(
                                "`reply.clearCookie` name expects `string`, found `{}`",
                                actual.display()
                            ),
                            expression_subject(arg),
                        );
                    }
                }
                Some(optional_value_type(
                    ValueType::Known(object_ty.clone()),
                    optional_receiver,
                ))
            }
            "header" | "appendHeader" => {
                let object_ty = transparent_value_type(object_ty)?;
                http_reply_payload(object_ty)?;
                if args.len() != 2 {
                    self.error(
                        "E0061",
                        format!(
                            "`reply.{method}` expects 2 argument(s), but {} were provided",
                            args.len()
                        ),
                        Some(method),
                    );
                    for arg in args {
                        self.check_expr(arg);
                    }
                    return Some(ValueType::Known(object_ty.clone()));
                }
                for (index, arg) in args.iter().enumerate() {
                    let actual = self.check_expr_as(arg, &Type::Str);
                    if !self.is_assignable(&Type::Str, &actual) {
                        let label = if index == 0 { "name" } else { "value" };
                        self.error(
                            "E0308",
                            format!(
                                "`reply.{method}` {label} expects `string`, found `{}`",
                                actual.display()
                            ),
                            expression_subject(arg),
                        );
                    }
                    if index == 0 {
                        self.check_http_header_name_literal(arg, method);
                    }
                }
                Some(optional_value_type(
                    ValueType::Known(object_ty.clone()),
                    optional_receiver,
                ))
            }
            "removeHeader" | "type" => {
                let object_ty = transparent_value_type(object_ty)?;
                http_reply_payload(object_ty)?;
                if args.len() != 1 {
                    self.error(
                        "E0061",
                        format!(
                            "`reply.{method}` expects 1 argument(s), but {} were provided",
                            args.len()
                        ),
                        Some(method),
                    );
                    for arg in args {
                        self.check_expr(arg);
                    }
                    return Some(ValueType::Known(object_ty.clone()));
                }
                if let Some(arg) = args.first() {
                    let actual = self.check_expr_as(arg, &Type::Str);
                    if !self.is_assignable(&Type::Str, &actual) {
                        let label = if method == "removeHeader" {
                            "name"
                        } else {
                            "value"
                        };
                        self.error(
                            "E0308",
                            format!(
                                "`reply.{method}` {label} expects `string`, found `{}`",
                                actual.display()
                            ),
                            expression_subject(arg),
                        );
                    }
                    if method == "removeHeader" {
                        self.check_http_header_name_literal(arg, method);
                    }
                }
                Some(optional_value_type(
                    ValueType::Known(object_ty.clone()),
                    optional_receiver,
                ))
            }
            "status" => {
                let object_ty = transparent_value_type(object_ty)?;
                if http_reply_status_payload(object_ty).is_some() {
                    self.error(
                        "E3103",
                        "HTTP route handler can set the reply status only once on a controller path".to_string(),
                        Some(method),
                    );
                    return Some(ValueType::Error);
                }
                let reply = http_reply_payload(object_ty)?;
                if args.len() != 1 {
                    self.error(
                        "E0061",
                        format!(
                            "`reply.status` expects 1 argument(s), but {} were provided",
                            args.len()
                        ),
                        Some(method),
                    );
                }
                let status = args.first().and_then(|arg| self.http_status_code_arg(arg));
                if let Some(arg) = args.first() {
                    if status.is_none() {
                        self.check_expr(arg);
                    }
                }
                let Some(status) = status else {
                    return Some(ValueType::Error);
                };
                let Some(schema) = http_reply_schema_for_status(reply, status) else {
                    self.error(
                        "E3106",
                        format!("HTTP response status `{status}` is not declared in the route `response` object"),
                        expression_subject(args.first().unwrap()),
                    );
                    return Some(ValueType::Error);
                };
                Some(optional_value_type(
                    ValueType::Known(Type::Apply {
                        name: "__HttpReplyStatus".to_string(),
                        args: vec![
                            Type::Lit(Box::new(Expr::synthetic(ExprKind::IntLit(status as i128)))),
                            schema,
                        ],
                    }),
                    optional_receiver,
                ))
            }
            "stream" => {
                let object_ty = transparent_value_type(object_ty)?;
                let (status, schema) = match http_reply_status_payload(object_ty) {
                    Some(payload) => payload,
                    None => (200, http_reply_payload(object_ty)?.clone()),
                };
                if !args.is_empty() {
                    self.error(
                        "E0061",
                        format!(
                            "`reply.stream` expects 0 argument(s), but {} were provided",
                            args.len()
                        ),
                        Some(method),
                    );
                    for arg in args {
                        self.check_expr(arg);
                    }
                }
                if http_status_forbids_body(status)
                    || !matches!(&schema, Type::Named(name) if name == "StreamBody")
                {
                    self.error(
                        "E0308",
                        "`reply.stream()` requires this response status to declare `StreamBody`"
                            .to_string(),
                        Some(method),
                    );
                    return Some(ValueType::Error);
                }
                Some(optional_value_type(
                    ValueType::Known(Type::Apply {
                        name: "WritableStream".to_string(),
                        args: vec![Type::Array(Box::new(Type::U8))],
                    }),
                    optional_receiver,
                ))
            }
            "send" => {
                let object_ty = transparent_value_type(object_ty)?;
                let (status, schema) = match http_reply_status_payload(object_ty) {
                    Some(payload) => payload,
                    None => (200, http_reply_payload(object_ty)?.clone()),
                };
                if http_status_forbids_body(status) {
                    if args.len() > 1 {
                        self.error(
                            "E0061",
                            format!(
                                "`reply.send` for HTTP status `{status}` expects 0 to 1 argument(s), but {} were provided",
                                args.len()
                            ),
                            Some(method),
                        );
                    }
                    if let Some(options) = args.first() {
                        self.check_http_reply_options(options, method);
                    }
                    return Some(ValueType::Known(Type::Void));
                }
                if !(1..=2).contains(&args.len()) {
                    self.error(
                        "E0061",
                        format!(
                            "`reply.send` expects 1 to 2 argument(s), but {} were provided",
                            args.len()
                        ),
                        Some(method),
                    );
                    return Some(ValueType::Known(Type::Void));
                }
                if let Some(arg) = args.first() {
                    // Shapeless bodies name the value itself instead of an
                    // object. The route still declares the response, which is
                    // what a reader consults; only the value stops being an
                    // object.
                    let expected = match &schema {
                        Type::Named(name) => crate::http_body::shapeless_body_type(name)
                            .unwrap_or_else(|| schema.clone()),
                        _ => schema.clone(),
                    };
                    let actual = self.check_expr_as(arg, &expected);
                    if !self.is_assignable(&expected, &actual) {
                        // Anchored on the value, which is what has to change.
                        // `expression_subject` resolves a name, and the value
                        // here is usually an object literal with no name to
                        // resolve, so the diagnostic fell back to the whole
                        // `reply.status(...).send(...)` chain.
                        self.error_at(
                            "E3105",
                            format!(
                                "`reply.send` expects `{}`, found `{}`",
                                expected,
                                actual.display()
                            ),
                            arg.span,
                        );
                    }
                }
                if let Some(options) = args.get(1) {
                    self.check_http_reply_options(options, method);
                }
                Some(ValueType::Known(Type::Void))
            }
            _ => None,
        }
    }

    fn http_status_code_arg(&mut self, arg: &Expr) -> Option<u16> {
        self.http_status_code_arg_for(arg, "`reply.status` expects `HttpStatus.<Name>`")
    }

    fn check_http_reply_options(&mut self, options: &Expr, method: &str) {
        let expected = Type::Named("HttpReplyOptions".to_string());
        if !self.interfaces.contains_key("HttpReplyOptions") {
            self.error(
                "E0412",
                "cannot find type `HttpReplyOptions` in this scope".to_string(),
                expression_subject(options),
            );
            self.check_expr(options);
            return;
        }
        let actual = self.check_expr_as(options, &expected);
        if !self.is_assignable(&expected, &actual) {
            self.error(
                "E0308",
                format!(
                    "`reply.{method}` options expect `HttpReplyOptions`, found `{}`",
                    actual.display()
                ),
                expression_subject(options),
            );
        }
    }

    fn http_status_code_arg_for(&mut self, arg: &Expr, expected_message: &str) -> Option<u16> {
        match arg.kind() {
            ExprKind::FieldAccess { object, field } => {
                let Expr {
                    kind: ExprKind::Ident(enum_name),
                    ..
                } = object.as_ref()
                else {
                    self.error(
                        "E3107",
                        expected_message.to_string(),
                        expression_subject(arg),
                    );
                    return None;
                };
                let Some(enum_info) = self.enums.get(enum_name) else {
                    self.error(
                        "E3107",
                        expected_message.to_string(),
                        expression_subject(arg),
                    );
                    return None;
                };
                let value = enum_info.members.iter().find_map(|(member, value)| {
                    (member == field).then_some(value).and_then(|value| {
                        if let ExprKind::IntLit(value) = value.kind() {
                            u16::try_from(*value).ok()
                        } else {
                            None
                        }
                    })
                });
                self.mark_used(enum_name);
                let Some(value) = value else {
                    self.error(
                        "E0609",
                        format!("no integer member `{field}` on enum `{enum_name}`"),
                        Some(field),
                    );
                    return None;
                };
                Some(value)
            }
            ExprKind::IntLit(_) | ExprKind::UIntLit(_) => {
                self.error(
                    "E3107",
                    format!("{expected_message}, not a raw numeric status code"),
                    expression_subject(arg),
                );
                None
            }
            _ => {
                self.error(
                    "E3107",
                    expected_message.to_string(),
                    expression_subject(arg),
                );
                None
            }
        }
    }

    fn check_http_schema_reference(&mut self, field: &str, value: &Expr) -> Option<Type> {
        let Expr {
            kind: ExprKind::Ident(name),
            ..
        } = value
        else {
            self.check_expr(value);
            self.error(
                "E0308",
                format!("HTTP route `{field}` schema must be a named interface"),
                Some(field),
            );
            return None;
        };
        // `TextBody` and `BytesBody` have no fields, so every walk that looks
        // for an unsupported one accepts them everywhere. That silence is the
        // problem: `params: TextBody` used to compile and hand the handler an
        // object with nothing in it, which is not what anyone writing it meant.
        // They describe a body, and only `body` and `response` have one.
        if crate::http_body::is_shapeless_body(name) && !matches!(field, "body" | "response") {
            self.error_with_help(
                "E3293",
                format!("`{name}` describes a body, and `{field}` is not one"),
                Some(name),
                vec![format!(
                    "declare an interface for `{field}`, whose fields are the names the request carries; `{name}` can only be a route's `body` or `response`"
                )],
            );
            return None;
        }
        // `MultipartBody` is the one shapeless body that reads only. A route
        // answering in multipart is rare enough that guessing at the contract
        // would be worse than not having one, and a response is where the
        // guess would have to be made.
        if crate::http_body::is_request_only_body(name) && field == "response" {
            self.error_with_help(
                "E3293",
                format!("`{name}` reads a request body, so a `response` cannot be one"),
                Some(name),
                vec![
                    "answer with an interface, `TextBody` or `BytesBody`; `MultipartBody` only appears as a route's `body`".to_string(),
                ],
            );
            return None;
        }
        let supported = if field == "response" {
            self.is_supported_http_response_schema(name)
        } else {
            self.is_supported_http_schema(name)
        };
        if !supported {
            let usage = if field == "response" {
                HttpSchemaUse::Write
            } else {
                HttpSchemaUse::Read
            };
            match self.http_schema_rejection(name, usage, "", &mut HashSet::new()) {
                Some((where_, reason)) if !where_.is_empty() => self.error_with_help(
                    "E0308",
                    format!("HTTP route `{field}` schema `{name}` cannot be used: field `{where_}` is not supported"),
                    Some(name),
                    vec![reason],
                ),
                Some((_, reason)) => self.error_with_help(
                    "E0308",
                    format!("HTTP route `{field}` schema `{name}` cannot be used"),
                    Some(name),
                    vec![reason],
                ),
                None => self.error(
                    "E0308",
                    format!("HTTP route `{field}` schema `{name}` is not a supported interface"),
                    Some(name),
                ),
            }
            return None;
        }
        Some(Type::Named(name.clone()))
    }

    fn check_http_response_schema_reference(&mut self, value: &Expr) -> Vec<(u16, Type)> {
        match value.kind() {
            ExprKind::Ident(_) => self
                .check_http_schema_reference("response", value)
                .map(|ty| vec![(200, ty)])
                .unwrap_or_default(),
            ExprKind::ObjectLit(responses) => {
                if responses.is_empty() {
                    self.error(
                        "E2741",
                        "HTTP route `response` object must declare at least one status code"
                            .to_string(),
                        Some("response"),
                    );
                }
                let mut schemas = Vec::new();
                let mut seen = HashSet::new();
                for (status, schema) in responses {
                    let status_code = match status.parse::<u16>() {
                        Ok(status_code) => status_code,
                        Err(_) => {
                            self.error(
                                "E0308",
                                format!(
                                    "HTTP response key `{status}` must be a numeric status code"
                                ),
                                Some(status),
                            );
                            continue;
                        }
                    };
                    if !(100..=599).contains(&status_code) {
                        self.error(
                            "E0308",
                            format!("HTTP response status code `{status_code}` must be in range 100..=599"),
                            Some(status),
                        );
                        continue;
                    }
                    if !seen.insert(status_code) {
                        self.error(
                            "E2300",
                            format!("duplicate HTTP response status code `{status_code}`"),
                            Some(status),
                        );
                        continue;
                    }
                    if matches!(schema.kind(), ExprKind::Ident(name) if name == "void") {
                        if !http_status_forbids_body(status_code) {
                            self.error(
                                "E0308",
                                format!(
                                    "HTTP response status `{status_code}` may include a body and must declare a schema interface instead of `void`"
                                ),
                                Some("void"),
                            );
                        } else {
                            schemas.push((status_code, Type::Void));
                        }
                    } else if http_status_forbids_body(status_code) {
                        self.error(
                            "E0308",
                            format!(
                                "HTTP response status `{status_code}` does not allow a body and must declare `void`"
                            ),
                            Some(status),
                        );
                    } else if let Some(schema) =
                        self.check_http_schema_reference("response", schema)
                    {
                        schemas.push((status_code, schema));
                    }
                }
                schemas
            }
            _ => {
                self.check_expr(value);
                self.error(
                    "E0308",
                    "HTTP route `response` must be a schema interface or a status-code object"
                        .to_string(),
                    Some("response"),
                );
                Vec::new()
            }
        }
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
            ExprKind::BinOp { op, left, right }
                if matches!(
                    op,
                    BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod
                ) =>
            {
                self.for_bound_type(left)
                    .or_else(|| self.for_bound_type(right))
            }
            _ => None,
        }
    }

    fn lookup(&self, name: &str) -> Option<&Symbol> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name))
    }

    fn declare_validator_facts(&mut self, name: &str, facts: ValidatorFacts) {
        if !facts.is_empty() {
            self.validator_facts
                .last_mut()
                .unwrap()
                .insert(name.to_string(), facts);
        }
    }

    fn lookup_validator_facts(&self, name: &str) -> Option<&ValidatorFacts> {
        self.validator_facts
            .iter()
            .rev()
            .find_map(|scope| scope.get(name))
            .filter(|facts| !facts.is_empty())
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
    /// the innermost scope — the same scope a plain declaration would land in.
    fn mark_join_handle_consumed(&mut self, name: &str, span: Span) {
        if let Some(scope) = self.joined_handle_names.last_mut() {
            scope.insert(name.to_string(), span);
        }
    }

    /// Whether `name` was already consumed by an `await` other than the one at
    /// `span`, in this or an enclosing scope.
    fn is_promise_awaited(&self, name: &str, span: Span) -> bool {
        self.awaited_promise_names
            .iter()
            .rev()
            .any(|scope| scope.get(name).is_some_and(|consumed| *consumed != span))
    }

    fn mark_promise_awaited(&mut self, name: &str, span: Span) {
        if let Some(scope) = self.awaited_promise_names.last_mut() {
            scope.insert(name.to_string(), span);
        }
    }

    /// Records that `name` is a `MutexGuard<T>`-typed local, in the innermost
    /// scope — the same scope its own declaration lands in, so it stops
    /// being tracked exactly when a real guard's scope-exit unlock would run.
    fn mark_mutex_guard_local(&mut self, name: &str) {
        if let Some(scope) = self.mutex_guard_names.last_mut() {
            scope.insert(name.to_string());
        }
    }

    /// The name of any `MutexGuard<T>`-typed local currently in scope (this
    /// scope or an enclosing one), if there is one — used to reject `await`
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
            MatchPattern::ResultVariant { binding, .. } => {
                if let Some(name) = binding {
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
                binding,
            } => {
                if let Some(binding) = binding {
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
                // ("Warning ou erro") — only when both bounds are literals we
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

    /// Applies a field's decorations to a value being assigned into it.
    ///
    /// The same treatment the field gets when the object is built. A decoration
    /// that only held at construction is a rule about one moment rather than
    /// about the field, and the object stays mutable long after that moment: a
    /// later assignment could put a value in it that the declaration forbids.
    ///
    /// A literal that the decoration already rejects is a compile error here,
    /// exactly as in a literal object. Anything the compiler cannot evaluate
    /// carries the same `ValidationError` the construction path carries, so the
    /// caller has to say what happens when the value does not hold.
    fn check_assigned_field_decorators(
        &mut self,
        object_ty: &ValueType,
        field: &str,
        value: &Expr,
    ) {
        let Some(fields) = self.decorated_object_fields_from_value(object_ty) else {
            return;
        };
        let Some(declared) = fields.iter().find(|candidate| candidate.name == field) else {
            return;
        };
        if declared.decorators.is_empty() {
            return;
        }
        let enum_literal = matches!(transparent_type(&declared.ty), Type::Named(enum_name) if self.enums.contains_key(enum_name))
            && matches!(value.kind(), ExprKind::FieldAccess { object, .. } if matches!(object.as_ref().kind(), ExprKind::Ident(name) if self.enums.contains_key(name)));
        if !is_validator_literal(value) && !enum_literal {
            self.check_unhandled_effect(
                &Type::Named("ValidationError".to_string()),
                &format!("assignment to validated field `{field}`"),
                value.span,
                true,
            );
        }
        for decorator in &declared.decorators.clone() {
            if let Some(message) = validate_literal_value(decorator, value, &declared.ty) {
                let validator = validator_display(decorator);
                self.error_at(
                    "E3165",
                    format!("`{validator}` failed for `{field}`: {message}"),
                    value.span,
                );
            }
        }
    }

    /// The declared fields of whatever `object_ty` names, for decoration lookup.
    fn decorated_object_fields_from_value(&self, object_ty: &ValueType) -> Option<Vec<Field>> {
        match object_ty {
            ValueType::Known(ty) => self.decorated_object_fields(ty),
            _ => None,
        }
    }

    fn validate_object_literal_decorators(&mut self, expected: &Type, actual: &[(String, Expr)]) {
        let Some(expected_fields) = self.decorated_object_fields(expected) else {
            return;
        };
        for field in expected_fields {
            if field.decorators.is_empty() {
                continue;
            }
            let Some((_, value)) = actual.iter().find(|(name, _)| name == &field.name) else {
                continue;
            };
            let enum_literal = matches!(transparent_type(&field.ty), Type::Named(enum_name) if self.enums.contains_key(enum_name))
                && matches!(value.kind(), ExprKind::FieldAccess { object, .. } if matches!(object.as_ref().kind(), ExprKind::Ident(name) if self.enums.contains_key(name)));
            if !is_validator_literal(value) && !enum_literal {
                self.check_unhandled_effect(
                    &Type::Named("ValidationError".to_string()),
                    &format!("validation of field `{}`", field.name),
                    value.span,
                    true,
                );
            }
            for decorator in &field.decorators {
                if let Some(message) = validate_literal_value(decorator, value, &field.ty) {
                    let validator = validator_display(decorator);
                    // The value's own span is the anchor. It used to be found by
                    // embedding the literal in the subject and re-scanning the
                    // tokens for it, because two object literals setting the same
                    // field were otherwise indistinguishable.
                    self.error_at(
                        "E3165",
                        format!("`{validator}` failed for `{}`: {message}", field.name),
                        value.span,
                    );
                }
            }
        }
    }

    fn validate_decorated_call_arguments(&mut self, callee: &str, args: &[Expr]) {
        let Some(params) = self.fn_param_metadata.get(callee).cloned() else {
            return;
        };
        for (param, arg) in params.iter().zip(args) {
            if param.decorators.is_empty() {
                continue;
            }
            let param_name = param
                .pattern
                .binding_names()
                .first()
                .copied()
                .unwrap_or("parameter")
                .to_string();
            for decorator in &param.decorators {
                if let Some(message) = validate_literal_value(decorator, arg, &param.ty) {
                    let validator = validator_display(decorator);
                    // The argument's own span, for the same reason.
                    self.error_at(
                        "E3165",
                        format!("`{validator}` failed for `{param_name}`: {message}"),
                        arg.span,
                    );
                }
            }
        }
    }

    fn decorated_object_fields(&self, ty: &Type) -> Option<Vec<Field>> {
        match transparent_type(ty) {
            Type::Named(name) => self.interfaces.get(name).cloned().or_else(|| {
                self.type_aliases
                    .get(name)
                    .and_then(|alias| match transparent_type(alias) {
                        Type::Object(fields) => Some(fields.clone()),
                        _ => None,
                    })
            }),
            Type::Object(fields) => Some(fields.clone()),
            _ => None,
        }
    }

    fn validate_field_decorators(&mut self, fields: &[Field]) {
        for field in fields {
            self.validate_decorators_for_target(&field.name, &field.decorators, &field.ty);
        }
    }

    fn validate_param_decorators(&mut self, params: &[Param]) {
        for param in params {
            let name = param
                .pattern
                .binding_names()
                .first()
                .copied()
                .unwrap_or("parameter")
                .to_string();
            self.validate_decorators_for_target(&name, &param.decorators, &param.ty);
        }
    }

    /// Validate every decorator on a single target, scoping each diagnostic's
    /// `subject` to the target name (and the validator's occurrence within it) so
    /// the analyzer can anchor the squiggle to the precise decorator rather than
    /// the first one with the same name elsewhere in the file.
    fn validate_decorators_for_target(
        &mut self,
        target: &str,
        decorators: &[ValidatorDecorator],
        ty: &Type,
    ) {
        for (index, decorator) in decorators.iter().enumerate() {
            let occurrence = decorators[..=index]
                .iter()
                .filter(|other| other.name == decorator.name)
                .count();
            let validation_type = if matches!(decorator.name.as_str(), "in" | "notIn") {
                match ty {
                    Type::Named(name) => self
                        .enums
                        .get(name)
                        .map(|resolved| &resolved.repr)
                        .unwrap_or(ty),
                    _ => ty,
                }
            } else {
                ty
            };
            for mut diagnostic in validate_decorator(decorator, validation_type) {
                diagnostic.subject =
                    Some(format!("{target}\u{1f}@{}#{occurrence}", decorator.name));
                self.push_validator_diagnostic(diagnostic);
            }
            self.check_unique_element_is_comparable(decorator, ty);
        }
        for mut diagnostic in validate_decorator_set(decorators) {
            if let Some(subject) = diagnostic.subject.take() {
                diagnostic.subject = Some(format!("{target}\u{1f}{subject}"));
            }
            self.push_validator_diagnostic(diagnostic);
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

    /// Resolves the Phase 2 automatic data methods after explicit extension
    /// methods, so user-provided behavior always keeps precedence.
    fn check_automatic_data_method(
        &mut self,
        receiver: &ValueType,
        method: &str,
        method_span: Span,
        args: &[Expr],
    ) -> Option<ValueType> {
        let automatic = crate::automatic_data_methods::AutomaticDataMethod::instance(method)?;
        let ValueType::Known(Type::Named(name)) = receiver else {
            return None;
        };
        if !self.data_interfaces.contains(name) {
            return None;
        }
        let supported = match automatic {
            crate::automatic_data_methods::AutomaticDataMethod::Copy => {
                crate::automatic_data_methods::supports_copy(
                    &Type::Named(name.clone()),
                    &self.interfaces,
                    &self.data_interfaces,
                )
            }
            crate::automatic_data_methods::AutomaticDataMethod::Eq => {
                crate::automatic_data_methods::supports_eq(
                    &Type::Named(name.clone()),
                    &self.interfaces,
                    &self.data_interfaces,
                )
            }
            crate::automatic_data_methods::AutomaticDataMethod::Debug => {
                crate::automatic_data_methods::supports_debug(
                    &Type::Named(name.clone()),
                    &self.interfaces,
                    &self.data_interfaces,
                )
            }
            crate::automatic_data_methods::AutomaticDataMethod::JsonEncode => {
                crate::automatic_data_methods::supports_json_encode(
                    &Type::Named(name.clone()),
                    &self.interfaces,
                    &self.data_interfaces,
                )
            }
            _ => return None,
        };
        if !supported {
            self.error_at_with_help(
                "E0277",
                format!("automatic data method `{method}` is not supported by interface `{name}`"),
                method_span,
                vec![format!(
                    "use a behavior interface to provide `{method}` for `{name}` explicitly"
                )],
            );
            for arg in args {
                self.check_expr(arg);
            }
            return Some(ValueType::Error);
        }
        let valid_arity = match automatic {
            crate::automatic_data_methods::AutomaticDataMethod::Eq => args.len() == 1,
            crate::automatic_data_methods::AutomaticDataMethod::JsonEncode => args.len() <= 1,
            _ => args.is_empty(),
        };
        if !valid_arity {
            let expected_args = match automatic {
                crate::automatic_data_methods::AutomaticDataMethod::JsonEncode => "0 or 1",
                crate::automatic_data_methods::AutomaticDataMethod::Eq => "1",
                _ => "0",
            };
            self.error_at(
                "E0061",
                format!(
                    "automatic data method `{method}` expects {expected_args} argument(s), but {} were provided",
                    args.len()
                ),
                method_span,
            );
        }
        for arg in args {
            let actual = self.check_expr(arg);
            if matches!(
                automatic,
                crate::automatic_data_methods::AutomaticDataMethod::Eq
            ) {
                self.require_assignable(&Type::Named(name.clone()), &actual, method, "E0308");
            } else if matches!(
                automatic,
                crate::automatic_data_methods::AutomaticDataMethod::JsonEncode
            ) {
                self.require_assignable(
                    &Type::Object(vec![Field {
                        name: "pretty".to_string(),
                        ty: Type::Bool,
                        readonly: false,
                        optional: true,
                        decorators: Vec::new(),
                        span: Span::DUMMY,
                    }]),
                    &actual,
                    method,
                    "E0308",
                );
            }
        }
        Some(ValueType::Known(match automatic {
            crate::automatic_data_methods::AutomaticDataMethod::Copy => Type::Named(name.clone()),
            crate::automatic_data_methods::AutomaticDataMethod::Eq => Type::Bool,
            crate::automatic_data_methods::AutomaticDataMethod::Debug => Type::Str,
            crate::automatic_data_methods::AutomaticDataMethod::JsonEncode => Type::Str,
            _ => unreachable!("only Phase 2 automatic methods reach this branch"),
        }))
    }

    fn check_automatic_data_static_method(
        &mut self,
        type_name: &str,
        method: &str,
        method_span: Span,
        args: &[Expr],
    ) -> Option<ValueType> {
        let automatic = crate::automatic_data_methods::AutomaticDataMethod::static_method(method)?;
        if !matches!(
            automatic,
            crate::automatic_data_methods::AutomaticDataMethod::JsonDecode
        ) {
            return None;
        }
        let supported = crate::automatic_data_methods::supports_json(
            &Type::Named(type_name.to_string()),
            &self.interfaces,
            &self.data_interfaces,
        );
        if !supported {
            let help = format!(
                "use a behavior interface or a supported JSON field type for `{type_name}`"
            );
            self.error_at_with_help(
                "E0277",
                format!(
                    "automatic data method `{method}` is not supported by interface `{type_name}`"
                ),
                method_span,
                vec![help],
            );
        }
        if args.len() != 1 {
            self.error_at(
                "E0061",
                format!(
                    "automatic data method `{type_name}.{method}` expects 1 argument, but {} were provided",
                    args.len()
                ),
                method_span,
            );
        }
        for argument in args {
            let actual = self.check_expr(argument);
            self.require_assignable(&Type::Str, &actual, method, "E0308");
        }
        Some(ValueType::Known(Type::Result {
            success: Box::new(Type::Named(type_name.to_string())),
            error: Box::new(Type::Named("JsonError".to_string())),
        }))
    }

    fn push_validator_diagnostic(&mut self, diagnostic: crate::validators::ValidatorDiagnostic) {
        self.diagnostics.push(CheckDiagnostic {
            code: diagnostic.code,
            severity: match diagnostic.severity {
                ValidatorDiagnosticSeverity::Error => CheckSeverity::Error,
                ValidatorDiagnosticSeverity::Warning => CheckSeverity::Warning,
            },
            message: diagnostic.message,
            // The decorator's own span. `subject` is kept alongside it because the
            // locator still refines within the decorator when it can.
            span: (!diagnostic.span.is_dummy()).then_some(diagnostic.span),
            subject: diagnostic.subject,
            help: Vec::new(),
            prefer_declaration: false,
        });
    }

    /// Reports an error anchored on the node that produced it.
    ///
    /// This is the channel every diagnostic should use. The older [`error`]
    /// below carries a name instead of a position, and `analysis.rs` has to find
    /// that name again in the token stream — which is why an error could land on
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
    /// the `help:` text — the span already answers *where*, so the subject is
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
    /// checked here, and guessing would turn a lint into a false accusation —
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
                "add an `await` inside the loop — `await sleepAsync(...)` is enough to hand control back — or give it a `break`, `return` or `throw` that can end it".to_string(),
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
/// `crates/tyrus-codegen/src/core.rs`): both are consumed exactly once — a
/// `Promise` by `await`, a `JoinHandle` by `.join()`, which the borrow
/// checker now treats as a move (see `maybe_move` in `borrow_checker.rs`) —
/// so there is nothing left to free at scope exit once that single
/// consumption has happened. `Sender<T>`/`Receiver<T>` are deliberately NOT
/// included here: unlike the other two, they are ordinary reusable
/// resources (send/recv any number of times) with no single consuming
/// operation, so they need real RAII-style scope-exit cleanup instead —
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
/// own return shape) — either way, a local of this type holds a `Mutex<T>`'s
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

/// Whether `ty` is any `RwLock<T>` guard — read or write — directly or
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
/// source) — and an aliased import (`import { spawn as launch }`) means the
/// callee name at the call site is not reliably `"spawn"` either — so a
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
/// elements, and `Copy` scalars — not arbitrary interfaces.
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
/// argument — the shared shape of `joinAll<T>` and `race<T>`. Both consume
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
/// and `Copy` scalars — not arbitrary interfaces or growable arrays of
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
    /// shrinks it cannot exist at all — a stronger reason than `readonly`.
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
        // point at — so it must not type-check either, or the checker would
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
/// are themselves readonly. Only mutable containers gain the wrapper —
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
/// supported type works. Reading a request has to tell three outcomes apart —
/// present, absent, and wrong — and absence is distinguished by the status the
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
/// Returns `None` when the type cannot be inferred — e.g. an empty array or an
/// ambiguous union — so the caller can require an explicit annotation.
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
/// values each have to agree on a single type — the same rule an array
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

/// The narrowest integer type that holds `literal` — the annotation the `help:`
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

/// Collect the names a block mutates — reassigned, grown or shrunk via a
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
        // function compiled — a difference the language does not otherwise
        // admit, since `loop` is specified as equivalent to `while (true)`.
        StmtKind::Expr(Expr {
            kind: ExprKind::Loop { body },
            ..
        }) => !block_has_loop_break(body),
        // Catching an error and returning a fallback is the idiom this language
        // asks for — a decorated call has to be handled — so a `try` whose body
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
            // unguarded binding arm — all three take whatever the others left.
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
            // which the type checker worked out and recorded — a `match` over a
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
/// loop — one not nested inside another loop or a `switch`/`match`, which would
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
#[path = "../tests/unit/type_checker.rs"]
mod tests;
