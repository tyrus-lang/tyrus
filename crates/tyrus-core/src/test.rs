//! Shared definitions for the `tyrus:test` builtins.
//!
//! This module is the single source of truth for the test engine surface: the
//! runtime symbol every `tyrus:test` export lowers to, the type the analyzer
//! and code generator must agree on for `expect(...)`'s assertion object, and
//! the catalog of matchers the type checker validates method chains against.
//!
//! The engine follows the Jest/Vitest shape: `describe`, `test`/`it`,
//! `beforeAll`/`afterAll`/`beforeEach`/`afterEach` register suites, tests and
//! hooks at program startup, and `expect(value).matcher(expected)` asserts a
//! condition, failing the current test with a message when it does not hold.

use crate::ast::{Expr, ExprKind, Item, Program, Stmt, StmtKind, TemplatePart, Type};
use crate::module_loader::ExportInfo;
use std::collections::HashMap;

pub const MODULE: &str = "tyrus:test";

/// Whether `path` names a test file: any file whose name ends in `.test.tyr`.
///
/// The name is the whole contract. It decides what `tyrus test` runs and who
/// may import [`MODULE`], so the compiler, the CLI and the editor all answer
/// the question here rather than each spelling the suffix out again.
pub fn is_test_file(path: &std::path::Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.ends_with(".test.tyr"))
}

/// Chain modifiers written without parentheses between `expect(...)` and the
/// matcher: `.not` inverts, `.rejects` settles a promise and asserts that it
/// failed, and `.resolves` settles one and asserts on the value it produced.
pub const NOT_MODIFIER: &str = "not";
pub const REJECTS_MODIFIER: &str = "rejects";
pub const RESOLVES_MODIFIER: &str = "resolves";

/// Whether `field` is one of the chain modifiers above.
pub fn is_chain_modifier(field: &str) -> bool {
    matches!(field, NOT_MODIFIER | REJECTS_MODIFIER | RESOLVES_MODIFIER)
}

/// The declared return type of `expect(...)`. Methods on it are the matchers;
/// the type is compiler-controlled and is not a constructable interface.
pub const ASSERTION_TYPE: &str = "TyrusTestAssertion";

pub const DESCRIBE_TARGET: &str = "__tyrus_test_describe";
pub const TEST_TARGET: &str = "__tyrus_test_test";
pub const IT_TARGET: &str = "__tyrus_test_it";
pub const BEFORE_ALL_TARGET: &str = "__tyrus_test_beforeAll";
pub const AFTER_ALL_TARGET: &str = "__tyrus_test_afterAll";
pub const BEFORE_EACH_TARGET: &str = "__tyrus_test_beforeEach";
pub const AFTER_EACH_TARGET: &str = "__tyrus_test_afterEach";
pub const EXPECT_TARGET: &str = "__tyrus_test_expect";

fn fn_void(params: Vec<Type>) -> Type {
    Type::Function {
        params,
        ret: Box::new(Type::Void),
    }
}

/// The declared type of `describe(name, callback)`.
///
/// The callback parameter is `unknown` so both `() => void` and
/// `async () => Promise<void>` closures are accepted; the body of the closure
/// is still fully analyzed on its own.
pub fn describe_type() -> Type {
    fn_void(vec![Type::Str, Type::Unknown])
}

pub fn test_type() -> Type {
    fn_void(vec![Type::Str, Type::Unknown])
}

/// The declared type of `beforeAll(fn)`, `afterAll(fn)`, `beforeEach(fn)` and
/// `afterEach(fn)`. Same `unknown` callback rationale as `describe`.
pub fn hook_type() -> Type {
    fn_void(vec![Type::Unknown])
}

pub fn expect_type() -> Type {
    Type::Function {
        params: vec![Type::Unknown],
        ret: Box::new(Type::Named(ASSERTION_TYPE.to_string())),
    }
}

/// What the argument of a matcher must be, as far as the type checker can say
/// cheaply from its own side alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatcherArg {
    /// No argument: `toBeNull()`, `toBeDefined()`, `toBeUndefined()`,
    /// `toBeTruthy()`, `toBeFalsy()`.
    None,
    /// Any value: `toBe`, `toEqual`, `toStrictEqual`.
    Any,
    /// A numeric value: the ordering comparisons and `toBeCloseTo`.
    Numeric,
    /// An integer length: `toHaveLength`.
    Length,
    /// A string needle: `toMatch`.
    Text,
    /// A value looked for inside the actual one: `toContain`, whose argument
    /// is a substring of a `string` or an element of an array. Which one it is
    /// depends on the type of the value under test, which this phase does not
    /// know, so the argument is checked on its own and the code generator
    /// reports a mismatch against the receiver it can see.
    Contained,
    /// An optional expected message: `toThrow`. The actual value must name a
    /// function that declares `throws`, which the matcher calls.
    Throws,
}

#[derive(Debug, Clone, Copy)]
pub struct MatcherDef {
    pub name: &'static str,
    pub arg: MatcherArg,
}

pub const MATCHERS: &[MatcherDef] = &[
    MatcherDef {
        name: "toBe",
        arg: MatcherArg::Any,
    },
    MatcherDef {
        name: "toEqual",
        arg: MatcherArg::Any,
    },
    MatcherDef {
        name: "toStrictEqual",
        arg: MatcherArg::Any,
    },
    MatcherDef {
        name: "toBeTruthy",
        arg: MatcherArg::None,
    },
    MatcherDef {
        name: "toBeFalsy",
        arg: MatcherArg::None,
    },
    MatcherDef {
        name: "toBeNull",
        arg: MatcherArg::None,
    },
    MatcherDef {
        name: "toBeDefined",
        arg: MatcherArg::None,
    },
    MatcherDef {
        name: "toBeUndefined",
        arg: MatcherArg::None,
    },
    MatcherDef {
        name: "toBeGreaterThan",
        arg: MatcherArg::Numeric,
    },
    MatcherDef {
        name: "toBeGreaterThanOrEqual",
        arg: MatcherArg::Numeric,
    },
    MatcherDef {
        name: "toBeLessThan",
        arg: MatcherArg::Numeric,
    },
    MatcherDef {
        name: "toBeLessThanOrEqual",
        arg: MatcherArg::Numeric,
    },
    MatcherDef {
        name: "toBeCloseTo",
        arg: MatcherArg::Numeric,
    },
    MatcherDef {
        name: "toHaveLength",
        arg: MatcherArg::Length,
    },
    MatcherDef {
        name: "toContain",
        arg: MatcherArg::Contained,
    },
    MatcherDef {
        name: "toMatch",
        arg: MatcherArg::Text,
    },
    MatcherDef {
        name: "toThrow",
        arg: MatcherArg::Throws,
    },
];

/// How a matcher reads in an editor: `toBe(expected)`, `toThrow(message?)`.
pub fn matcher_signature(def: &MatcherDef) -> String {
    let params = match def.arg {
        MatcherArg::None => "",
        MatcherArg::Any | MatcherArg::Numeric => "expected",
        MatcherArg::Length => "length",
        MatcherArg::Text => "text",
        MatcherArg::Contained => "value",
        MatcherArg::Throws => "message?",
    };
    format!("{}({params})", def.name)
}

/// One sentence on when a matcher passes, for completion and hover.
pub fn matcher_summary(name: &str) -> &'static str {
    match name {
        "toBe" => "Passes when the scalar value equals `expected`.",
        "toEqual" => "Passes when the scalar value equals `expected`.",
        "toStrictEqual" => "Passes when the scalar value equals `expected`.",
        "toBeTruthy" => "Passes when the value is truthy.",
        "toBeFalsy" => "Passes when the value is falsy.",
        "toBeNull" => "Passes when the optional value is absent.",
        "toBeUndefined" => "Passes when the optional value is absent.",
        "toBeDefined" => "Passes when the optional value is present.",
        "toBeGreaterThan" => "Passes when the number is greater than `expected`.",
        "toBeGreaterThanOrEqual" => "Passes when the number is greater than or equal to `expected`.",
        "toBeLessThan" => "Passes when the number is less than `expected`.",
        "toBeLessThanOrEqual" => "Passes when the number is less than or equal to `expected`.",
        "toBeCloseTo" => "Passes when the float is within `0.005` of `expected`.",
        "toHaveLength" => "Passes when the string or array has `length` elements.",
        "toContain" => "Passes when the string contains `text`.",
        "toMatch" => "Passes when the string contains `text`.",
        "toThrow" => "Calls the function, which must declare `throws` and take no arguments, and passes when it throws; with `message`, the thrown `string` must equal it.",
        _ => "",
    }
}

/// Signature and summary of a registrar modifier, for completion and hover.
pub fn modifier_help(owner: &str, modifier: TestModifier) -> (String, &'static str) {
    match modifier {
        TestModifier::Skip => (
            format!("{owner}.skip(name, callback)"),
            "Lists the test as skipped without running it; the callback still has to compile.",
        ),
        TestModifier::Only => (
            format!("{owner}.only(name, callback)"),
            "Focuses the file: when anything is focused, only focused tests run. `--ci` refuses it.",
        ),
                TestModifier::Todo => (
            format!("{owner}.todo(name)"),
            "Lists a test that has not been written yet.",
        ),
        TestModifier::Each => (
            format!("{owner}.each(name, cases, callback)"),
            "Registers one test per case, named `name [0]`, `name [1]`, and so on. The cases must be an array literal.",
        ),
    }
}

pub fn matcher_def(name: &str) -> Option<&'static MatcherDef> {
    MATCHERS.iter().find(|candidate| candidate.name == name)
}

/// Matchers other test frameworks have that tyrus deliberately does not, with
/// the help text that names what to write instead. Kept here so documents and
/// diagnostics share one list rather than drifting into prose.
///
/// Both ask a question that only a dynamically typed language can ask. Whether
/// a value has a field is settled by the type checker, so the assertion is
/// either always true or a type error before it ever runs; and there are no
/// class instances to test for, `class` and `instanceof` being reserved for
/// future use and not features of the language. Implementing them would mean
/// adding runtime type and field lookup to a language that has neither, for
/// name parity alone.
pub const INAPPLICABLE_MATCHERS: &[(&str, &str, &str)] = &[
    (
        "toHaveProperty",
        "a field is resolved at compile time, so this can only ever be true",
        "assert the field itself, as in `expect(user.email).toBeDefined()`",
    ),
    (
        "toBeInstanceOf",
        "tyrus has no class instances to test for",
        "narrow the value instead, with `match` or an optional check, and assert what the narrowed value holds",
    ),
];

/// The reason and the suggestion for a matcher tyrus will not have, if `name`
/// is one of them.
pub fn inapplicable_matcher(name: &str) -> Option<(&'static str, &'static str)> {
    INAPPLICABLE_MATCHERS
        .iter()
        .find(|(candidate, ..)| *candidate == name)
        .map(|(_, reason, help)| (*reason, *help))
}

/// Whether `target` is the runtime symbol of a `tyrus:test` registration or
/// assertion entry, which the code generator handles specially.
pub fn is_test_target(target: &str) -> bool {
    matches!(
        target,
        DESCRIBE_TARGET
            | TEST_TARGET
            | IT_TARGET
            | BEFORE_ALL_TARGET
            | AFTER_ALL_TARGET
            | BEFORE_EACH_TARGET
            | AFTER_EACH_TARGET
            | EXPECT_TARGET
    )
}

/// Whether `name` is the runtime symbol of `describe`, `test` or `it`, the
/// registrars that accept a modifier such as `test.skip(...)`.
///
/// The loader renames every imported reference to its export target, aliases
/// included, so `import { test as check }` still reaches the checker and the
/// code generator as this symbol.
pub fn is_registrar_target(name: &str) -> bool {
    matches!(name, DESCRIBE_TARGET | TEST_TARGET | IT_TARGET)
}

/// The name a diagnostic uses for a registrar target.
pub fn registrar_display(target: &str) -> &'static str {
    match target {
        DESCRIBE_TARGET => "describe",
        IT_TARGET => "it",
        _ => "test",
    }
}

/// A modifier on a registrar: `test.skip`, `it.only`, `test.todo`,
/// `describe.skip` and `describe.only`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestModifier {
    /// Registered and listed, never run.
    Skip,
    /// Focused: when any test in a file is focused, only focused tests run.
    Only,
    /// A placeholder with a name and no body.
    Todo,
    /// One test per case: `test.each(name, cases, callback)`.
    Each,
}

/// The modifier `target.method` names, or `None` when there is no such one.
/// `describe.todo` does not exist: a suite with no tests is already empty.
pub fn test_modifier(target: &str, method: &str) -> Option<TestModifier> {
    let modifier = match method {
        "skip" => TestModifier::Skip,
        "only" => TestModifier::Only,
        "todo" => TestModifier::Todo,
        "each" => TestModifier::Each,
        _ => return None,
    };
    match target {
        TEST_TARGET | IT_TARGET => Some(modifier),
        DESCRIBE_TARGET if !matches!(modifier, TestModifier::Todo | TestModifier::Each) => {
            Some(modifier)
        }
        _ => None,
    }
}

/// Modifiers of the documented surface the engine does not implement yet, so
/// the diagnostic can say "not implemented" instead of "no such modifier".
pub const UNIMPLEMENTED_MODIFIERS: &[&str] =
    &["concurrent", "fails", "sequential", "skipIf", "runIf"];

/// The expression passed to `expect(...)` at the root of a matcher chain,
/// looking through any number of `.not` modifiers.
///
/// `is_expect` decides whether a callee is `expect`. The type checker runs on
/// the names the source wrote, where the callee is still `expect` (or the
/// alias it was imported under), while later passes see the renamed target,
/// so each caller supplies the resolution it can make.
pub fn expectation_actual(
    expr: &Expr,
    is_expect: impl Fn(&str) -> bool,
) -> Option<(&Expr, Expectation)> {
    let mut receiver = expr;
    let mut expectation = Expectation::default();
    loop {
        match receiver.kind() {
            ExprKind::MethodCall {
                object: inner_object,
                method: inner_method,
                ..
            }
            | ExprKind::FieldAccess {
                object: inner_object,
                field: inner_method,
            } if is_chain_modifier(inner_method) => {
                match inner_method.as_str() {
                    REJECTS_MODIFIER => expectation.rejects = true,
                    RESOLVES_MODIFIER => expectation.resolves = true,
                    _ => {}
                }
                receiver = inner_object;
            }
            _ => break,
        }
    }
    match receiver.kind() {
        ExprKind::FnCall { callee, args, .. } if is_expect(callee) && args.len() == 1 => {
            Some((&args[0], expectation))
        }
        _ => None,
    }
}

/// What each chain modifier does, for hover and completion.
pub fn chain_modifier_summary(modifier: &str) -> Option<&'static str> {
    match modifier {
        NOT_MODIFIER => Some("Inverts the matcher that follows."),
        REJECTS_MODIFIER => Some(
            "Settles the promise and asserts that it failed. Followed by `toThrow()`, or `toThrow(message)` to require the message as well.",
        ),
        RESOLVES_MODIFIER => Some(
            "Settles the promise and hands the matcher that follows the value it resolved to. A promise that failed instead fails the assertion.",
        ),
        _ => None,
    }
}

/// What the chain modifiers before a matcher asked for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Expectation {
    /// `.rejects`: the value is a promise, and it must have failed.
    pub rejects: bool,
    /// `.resolves`: the value is a promise, and the matcher applies to what it
    /// resolved to rather than to the promise.
    pub resolves: bool,
}

/// Whether any expression in `program` calls into the `tyrus:test` framework.
///
/// The semantic loader returns a bundle without a dedicated list of framework
/// call sites, so the CLI walks the AST to answer two questions: whether a
/// test file registered anything, and whether a program that is not a test
/// file reaches for the framework, which it may not.
pub fn program_uses_test_framework(program: &Program) -> bool {
    program.items.iter().any(item_uses_framework)
}

fn item_uses_framework(item: &Item) -> bool {
    match item {
        Item::FnDecl { body, .. } => stmts_use_framework(body),
        Item::Stmt(stmt) => stmt_uses_framework(stmt),
        _ => false,
    }
}

fn stmts_use_framework(stmts: &[Stmt]) -> bool {
    stmts.iter().any(stmt_uses_framework)
}

fn stmt_uses_framework(stmt: &Stmt) -> bool {
    match &stmt.kind {
        StmtKind::VarDecl { value, onfail, .. } => {
            value.as_ref().is_some_and(expr_uses_framework)
                || onfail.as_ref().is_some_and(|onfail| match &onfail.handler {
                    crate::ast::OnFailHandler::Expr(expr) => expr_uses_framework(expr),
                    crate::ast::OnFailHandler::Block(stmts) => stmts_use_framework(stmts),
                })
        }
        StmtKind::ArrayDestructure { value, .. } | StmtKind::ObjectDestructure { value, .. } => {
            expr_uses_framework(value)
        }
        StmtKind::Assign { value, .. } | StmtKind::Throw(value) => expr_uses_framework(value),
        StmtKind::IndexAssign { index, value, .. } => {
            expr_uses_framework(index) || expr_uses_framework(value)
        }
        StmtKind::FieldAssign { object, value, .. } => {
            expr_uses_framework(object) || expr_uses_framework(value)
        }
        StmtKind::Return(Some(value)) | StmtKind::Break(Some(value)) => expr_uses_framework(value),
        StmtKind::Return(None) | StmtKind::Break(None) | StmtKind::Continue => false,
        StmtKind::Defer { body, .. } => stmts_use_framework(body),
        StmtKind::TryCatch {
            try_body,
            catch_body,
            finally_body,
            ..
        } => {
            stmts_use_framework(try_body)
                || stmts_use_framework(catch_body)
                || finally_body.as_deref().is_some_and(stmts_use_framework)
        }
        StmtKind::While { cond, body } | StmtKind::DoWhile { body, cond } => {
            expr_uses_framework(cond) || stmts_use_framework(body)
        }
        StmtKind::For {
            init,
            cond,
            update,
            body,
        } => {
            stmt_uses_framework(init)
                || expr_uses_framework(cond)
                || stmt_uses_framework(update)
                || stmts_use_framework(body)
        }
        StmtKind::ForOf { iterable, body, .. } => {
            expr_uses_framework(iterable) || stmts_use_framework(body)
        }
        StmtKind::ForIn { object, body, .. } => {
            expr_uses_framework(object) || stmts_use_framework(body)
        }
        StmtKind::Switch {
            expr,
            cases,
            default,
            ..
        } => {
            expr_uses_framework(expr)
                || cases
                    .iter()
                    .any(|case| expr_uses_framework(&case.value) || stmts_use_framework(&case.body))
                || default.as_deref().is_some_and(stmts_use_framework)
        }
        StmtKind::Match {
            expr,
            arms,
            default,
        } => {
            expr_uses_framework(expr)
                || arms.iter().any(|arm| {
                    arm.guard.as_ref().is_some_and(expr_uses_framework)
                        || stmts_use_framework(&arm.body)
                })
                || default.as_deref().is_some_and(stmts_use_framework)
        }
        StmtKind::Expr(expr) => expr_uses_framework(expr),
    }
}

fn expr_uses_framework(expr: &Expr) -> bool {
    match &expr.kind {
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
        | ExprKind::Borrow { .. } => false,
        // `test.skip(...)` reaches here as a method call on the registrar's
        // symbol, so a bare reference to one counts as using the framework.
        ExprKind::Ident(name) => is_test_target(name),
        ExprKind::FnCall { callee, args, .. } => {
            is_test_target(callee) || args.iter().any(expr_uses_framework)
        }
        ExprKind::MethodCall { object, args, .. }
        | ExprKind::OptionalMethodCall { object, args, .. } => {
            expr_uses_framework(object) || args.iter().any(expr_uses_framework)
        }
        ExprKind::CallValue { callee, args, .. } => {
            expr_uses_framework(callee) || args.iter().any(expr_uses_framework)
        }
        ExprKind::FieldAccess { object, .. }
        | ExprKind::Typeof(object)
        | ExprKind::Await(object) => expr_uses_framework(object),
        ExprKind::IndexAccess { object, index }
        | ExprKind::BinOp {
            left: object,
            right: index,
            ..
        }
        | ExprKind::In {
            key: object,
            object: index,
        }
        | ExprKind::Range {
            start: object,
            end: index,
            ..
        } => expr_uses_framework(object) || expr_uses_framework(index),
        ExprKind::ChainedComparison { terms, .. } => terms.iter().any(expr_uses_framework),
        ExprKind::Pipeline { left, right } => {
            expr_uses_framework(left) || expr_uses_framework(right)
        }
        ExprKind::Not(inner)
        | ExprKind::Neg(inner)
        | ExprKind::BitNot(inner)
        | ExprKind::PrefixIncr(inner)
        | ExprKind::PrefixDecr(inner)
        | ExprKind::PostfixIncr(inner)
        | ExprKind::PostfixDecr(inner)
        | ExprKind::Unwrap(inner)
        | ExprKind::Try(inner)
        | ExprKind::Spread(inner)
        | ExprKind::ConstAssert(inner)
        | ExprKind::Comptime(inner) => expr_uses_framework(inner),
        ExprKind::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            expr_uses_framework(cond)
                || expr_uses_framework(then_expr)
                || expr_uses_framework(else_expr)
        }
        ExprKind::TypeAssert { value, .. } | ExprKind::Is { expr: value, .. } => {
            expr_uses_framework(value)
        }
        ExprKind::ObjectLit(fields) => fields.iter().any(|(_, value)| expr_uses_framework(value)),
        ExprKind::ObjectUpdate { base, fields } => {
            expr_uses_framework(base) || fields.iter().any(|(_, value)| expr_uses_framework(value))
        }
        ExprKind::ArrayLit(values) => values.iter().any(expr_uses_framework),
        ExprKind::ArrayRepeat { value, .. } => expr_uses_framework(value),
        ExprKind::NewSet { initial, .. } | ExprKind::NewMap { initial, .. } => initial
            .as_ref()
            .is_some_and(|initial| expr_uses_framework(initial)),
        ExprKind::TemplateLit(parts) => parts.iter().any(|part| match part {
            TemplatePart::Text(_) => false,
            TemplatePart::Expr(expr, _) => expr_uses_framework(expr),
        }),
        ExprKind::OptionalFieldAccess { object, .. } => expr_uses_framework(object),
        ExprKind::ArrowFn { body, .. } => stmts_use_framework(body),
        ExprKind::If {
            cond,
            then_block,
            else_block,
        } => {
            expr_uses_framework(cond)
                || stmts_use_framework(then_block)
                || else_block.as_deref().is_some_and(stmts_use_framework)
        }
        ExprKind::Loop { body } => stmts_use_framework(body),
    }
}

fn export(target: &str, ty: Type) -> ExportInfo {
    ExportInfo {
        target: target.to_string(),
        ty,
        interface_fields: None,
        behavior_info: None,
        type_alias_ty: None,
        enum_info: None,
        throws: Vec::new(),
    }
}

/// The `tyrus:test` module exports: suite/test/hook registrars, the assertion
/// factory. Matchers are not exports here; they only exist as methods on the
/// `TyrusTestAssertion` value `expect` returns (see `matcher_def`).
pub(crate) fn test_builtins() -> HashMap<String, ExportInfo> {
    let mut builtins = HashMap::new();
    builtins.insert(
        "describe".to_string(),
        export(DESCRIBE_TARGET, describe_type()),
    );
    builtins.insert("test".to_string(), export(TEST_TARGET, test_type()));
    builtins.insert("it".to_string(), export(IT_TARGET, test_type()));
    builtins.insert(
        "beforeAll".to_string(),
        export(BEFORE_ALL_TARGET, hook_type()),
    );
    builtins.insert(
        "afterAll".to_string(),
        export(AFTER_ALL_TARGET, hook_type()),
    );
    builtins.insert(
        "beforeEach".to_string(),
        export(BEFORE_EACH_TARGET, hook_type()),
    );
    builtins.insert(
        "afterEach".to_string(),
        export(AFTER_EACH_TARGET, hook_type()),
    );
    builtins.insert("expect".to_string(), export(EXPECT_TARGET, expect_type()));
    builtins
}
