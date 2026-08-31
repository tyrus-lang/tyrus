//! Which local arrays never leave the scope that created them.
//!
//! A `let numbers: i32[] = [1, 2, 3]` inside a loop allocates a heap buffer on
//! every iteration and frees it at the end of the same one. If nothing can
//! observe that buffer after the scope ends, the allocation is pure ceremony
//! and the bytes could live on the stack — measured at **3,27×** on a loop
//! dominated by exactly that shape.
//!
//! # Why this errs toward "it escapes"
//!
//! Getting this wrong in the safe direction costs an allocation nobody needed.
//! Getting it wrong in the other direction puts a value on a stack frame that
//! outlives it, and a read after that frame dies is a use-after-return: the
//! worst class of bug, and one a leak corpus cannot see, because memory spent
//! on the stack is never leaked memory.
//!
//! So the question asked here is deliberately narrow. A binding qualifies only
//! when *every* mention of its name in the whole function is one of two shapes:
//!
//! * indexing it — `numbers[i]`, including on the left of an assignment, which
//!   writes an element without moving the buffer; and
//! * reading its length — `numbers.length`.
//!
//! Anything else disqualifies it, including uses this analysis could in
//! principle prove safe. Returning it, assigning it to another name, passing it
//! to a function, putting it in an object, capturing it in a closure, calling
//! any method on it — all escape, and `push` escapes twice over, since growing
//! a buffer means replacing it and a stack slot cannot be replaced.
//!
//! # Why the walk has no wildcard arm
//!
//! The soundness of the whole analysis rests on seeing *every* mention. A match
//! arm that quietly ignores a node it does not recognize would not fail: it
//! would silently conclude that a binding is contained when it is not. So the
//! traversal below matches every variant of `ExprKind` and `StmtKind`
//! explicitly, with no `_ =>`. Adding a node to the AST therefore breaks this
//! file, which is the intended behaviour — somebody has to decide whether the
//! new node can carry an array out of its scope.

use crate::ast::{Expr, ExprKind, Item, Program, Stmt, StmtKind, Type};
use crate::span::Span;
use std::collections::HashSet;

/// The declarations whose arrays never leave their scope, keyed by the span of
/// the declaration statement.
///
/// A span identifies a declaration where a name cannot: two scopes may each
/// declare `numbers`, and they are different bindings with different answers.
#[derive(Debug, Default, Clone)]
pub struct ContainedArrays {
    spans: HashSet<Span>,
    names: Vec<String>,
}

impl ContainedArrays {
    /// Whether the array declared by the statement at `span` can be allocated
    /// on the stack.
    pub fn contains(&self, span: Span) -> bool {
        self.spans.contains(&span)
    }

    /// How many declarations qualified, for tests and for reporting.
    pub fn len(&self) -> usize {
        self.spans.len()
    }

    pub fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }

    /// The names of the qualifying declarations, for tests that mean a
    /// particular binding rather than a count.
    pub fn names(&self) -> &[String] {
        &self.names
    }
}

/// What a walk is asking about, which decides the shapes that do *not* count
/// as letting the value out.
///
/// The traversal is identical for both; only the handful of arms that consume
/// a mention instead of counting it differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Subject {
    /// A local array. `name[i]` and `name.length` read it without moving the
    /// buffer, so they keep it contained.
    Array,
    /// A loop counter. Reading it is free — a read cannot change it — so only
    /// a *write* counts, plus any mention from inside a closure, which may
    /// write through to the slot when the closure is confined. Used by
    /// [`crate::bounds_check`] to prove that the value compared against a
    /// length at the top of a loop is still that value at the indexing.
    Counter,
    /// A local closure. Calling it — `name()` — runs it inside the frame that
    /// declared it, so a call keeps it confined. Nothing else does: naming it
    /// bare hands the closure value to somebody who may outlive the frame.
    Closure,
}

/// The closure declarations whose value never leaves the function that
/// declared it, keyed by the span of the declaration statement.
///
/// A closure that stays inside its frame can capture by *reference*: the slots
/// it points at are guaranteed to still be there whenever it runs. That is
/// what makes the ordinary counter shape work —
///
/// ```text
/// let counter = 0;
/// const bump = (): i32 => { counter = counter + 1; return counter; };
/// ```
///
/// — which under a by-value environment silently loses every write, because
/// each call gets a fresh copy of `counter` and stores back into the copy. The
/// same snapshot makes *reads* wrong too: `n = 2` after the closure was built
/// is invisible to it.
///
/// A closure that escapes cannot do this, and must not: its environment can
/// outlive the frame, so a pointer into that frame would dangle. Those keep
/// the by-value environment, which is sound, and the type checker reports the
/// captures whose snapshot semantics would be surprising.
#[derive(Debug, Default, Clone)]
pub struct ConfinedClosures {
    spans: HashSet<Span>,
    /// The spans of the arrow-function literals themselves, rather than of the
    /// declarations binding them. The codegen asks by declaration, because that
    /// is the statement it is emitting; the type checker asks by literal,
    /// because that is the node it is checking.
    literals: HashSet<Span>,
    names: Vec<String>,
}

impl ConfinedClosures {
    /// Whether the closure declared by the statement at `span` may capture by
    /// reference.
    pub fn contains(&self, span: Span) -> bool {
        self.spans.contains(&span)
    }

    /// Whether the arrow-function literal at `span` is the initializer of a
    /// confined declaration.
    pub fn contains_literal(&self, span: Span) -> bool {
        self.literals.contains(&span)
    }

    /// How many declarations qualified, for tests and for reporting.
    pub fn len(&self) -> usize {
        self.spans.len()
    }

    pub fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }

    /// The names of the qualifying declarations, for tests that mean a
    /// particular binding rather than a count.
    pub fn names(&self) -> &[String] {
        &self.names
    }
}

/// Finds every local closure declaration whose value never leaves its function.
pub fn analyze_confined_closures(program: &Program) -> ConfinedClosures {
    let mut confined = ConfinedClosures::default();
    for item in &program.items {
        match item {
            Item::FnDecl { body, .. } => confined_in_body(body, &mut confined),
            Item::Stmt(stmt) => confined_in_nested_bodies(stmt, &mut confined),
            Item::InterfaceDecl { .. }
            | Item::BehaviorInterfaceDecl { .. }
            | Item::TypeAlias { .. }
            | Item::EnumDecl { .. } => {}
        }
    }
    confined
}

/// Judges every closure declaration in `body`, then recurses into the bodies
/// hanging off it — a closure declared inside another closure is confined by
/// *that* one, not by the function around them both.
///
/// Unlike the array analysis this does not stop at `async`. The question here
/// is not whether a stack slot outlives a suspension: an `async` function's
/// locals live in a heap frame that survives every one of them, and a closure
/// confined to that function is confined to that frame. What is excluded is the
/// closure being `async` *itself*, which is compiled through a different path
/// with its own owned environment.
fn confined_in_body(body: &[Stmt], confined: &mut ConfinedClosures) {
    for stmt in body {
        if let StmtKind::VarDecl { name, value, .. } = stmt.kind() {
            if is_synchronous_closure_literal(value.as_ref())
                && !leaves_frame(name, body, Subject::Closure)
            {
                confined.spans.insert(stmt.span);
                if let Some(literal) = value.as_ref() {
                    confined.literals.insert(literal.span);
                }
                confined.names.push(name.clone());
            }
        }
    }
    for stmt in body {
        confined_in_nested_bodies(stmt, confined);
    }
}

fn confined_in_nested_bodies(stmt: &Stmt, confined: &mut ConfinedClosures) {
    for nested in nested_bodies(stmt) {
        confined_in_body(nested, confined);
    }
    for (nested, _) in expression_bodies(stmt) {
        confined_in_body(&nested, confined);
    }
}

/// The names a closure body assigns to but did not declare — the writes that a
/// by-value environment silently discards.
///
/// Only whole-binding assignment counts (`x = ...`, `x += ...`, `x++`). An
/// index or field write goes through a pointer the environment copied, so it
/// reaches the same storage either way and is not lost. Names the body declares
/// for itself are excluded, since writing one of those is purely local.
pub fn closure_assigned_captures(
    params: &[crate::ast::Param],
    body: &[Stmt],
) -> Vec<(String, Span)> {
    let mut declared = HashSet::new();
    for param in params {
        for name in param.pattern.binding_names() {
            declared.insert(name.to_string());
        }
    }
    let mut assigned = Vec::new();
    collect_assignments(body, &mut declared, &mut assigned);
    // The write itself is what a diagnostic has to point at, so the first one
    // per name is kept and the rest dropped: reporting every write to the same
    // binding would say the same thing several times.
    assigned.sort_by(|left, right| left.0.cmp(&right.0));
    assigned.dedup_by(|left, right| left.0 == right.0);
    assigned
}

/// Walks statements collecting whole-binding writes to names the body did not
/// declare, descending into nested blocks but never into a nested closure — a
/// write in there belongs to *that* closure's environment, not this one's.
fn collect_assignments(
    body: &[Stmt],
    declared: &mut HashSet<String>,
    assigned: &mut Vec<(String, Span)>,
) {
    for stmt in body {
        match stmt.kind() {
            StmtKind::VarDecl { name, .. } => {
                declared.insert(name.clone());
            }
            StmtKind::Assign { name, .. } => {
                if !declared.contains(name) {
                    assigned.push((name.clone(), stmt.span));
                }
            }
            StmtKind::Expr(expr) => collect_assigning_expr(expr, declared, assigned, stmt.span),
            _ => {}
        }
        for nested in nested_bodies(stmt) {
            // A nested block may declare shadowing names of its own, so it gets
            // its own copy of the declared set rather than polluting this one.
            let mut inner = declared.clone();
            collect_assignments(nested, &mut inner, assigned);
        }
    }
}

/// `x++`/`x--` as a bare statement is a write like any other.
fn collect_assigning_expr(
    expr: &Expr,
    declared: &HashSet<String>,
    assigned: &mut Vec<(String, Span)>,
    span: Span,
) {
    if let ExprKind::PrefixIncr(inner)
    | ExprKind::PrefixDecr(inner)
    | ExprKind::PostfixIncr(inner)
    | ExprKind::PostfixDecr(inner) = expr.kind()
    {
        if let ExprKind::Ident(name) = inner.kind() {
            if !declared.contains(name) {
                assigned.push((name.clone(), span));
            }
        }
    }
}

/// Whether the declaration binds a synchronous arrow function.
///
/// An `async` arrow is compiled through `emit_async_arrow_fn`, which builds an
/// owned environment that outlives every suspension by design — a different
/// mechanism this analysis has nothing to say about.
fn is_synchronous_closure_literal(value: Option<&Expr>) -> bool {
    matches!(
        value.map(Expr::kind),
        Some(ExprKind::ArrowFn {
            is_async: false,
            ..
        })
    )
}

/// Finds every local array declaration that never escapes its function.
/// The top-level `const` array declarations whose buffer can live in read-only
/// memory, keyed by the span of the declaration.
///
/// A global `const` table is built at run time today: the top of `main` calls
/// `malloc`, stores every element one by one, and the end of `main` frees it.
/// None of that is necessary for a value that is constant, deeply immutable and
/// known at compile time — the buffer can be a constant global the loader maps
/// read-only, and the header can point at it.
#[derive(Debug, Default, Clone)]
pub struct ConstantGlobalArrays {
    spans: HashSet<Span>,
    names: Vec<String>,
}

impl ConstantGlobalArrays {
    /// Whether the global declared at `span` can be emitted as a constant.
    pub fn contains(&self, span: Span) -> bool {
        self.spans.contains(&span)
    }

    pub fn len(&self) -> usize {
        self.spans.len()
    }

    pub fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }

    /// The names that qualified, for tests that mean a particular table rather
    /// than a count.
    pub fn names(&self) -> &[String] {
        &self.names
    }
}

/// Which global `const` arrays may be emitted into read-only memory.
///
/// # Why this reuses `Subject::Array` rather than relaxing it
///
/// The question is not the same one [`analyze`] asks — nothing here is going on
/// a stack frame — but the property needed is strictly weaker, so the stricter
/// answer is sound as-is. A buffer in `.rodata` must never be freed and never
/// be reallocated. `Subject::Array` already refuses every mention that could
/// carry the buffer anywhere: binding it to another name, returning it, passing
/// it to a function, capturing it, or calling any method on it. What survives
/// is indexing and reading `.length`, and neither moves nor grows anything.
///
/// That costs real promotions — `TABLE.map(...)` cannot move or reallocate
/// `TABLE`, and is refused anyway — and buys not having to prove, arm by arm,
/// which of fifty-three expression shapes can reach a `realloc`. The trade is
/// the same one the module header describes: being wrong in the permissive
/// direction hands a `.rodata` pointer to `free` or `realloc`.
///
/// # The one shape `Subject::Array` allows that would be fatal here
///
/// It permits `name[i]` on the left of an assignment, because writing an
/// element does not move a local's buffer. Writing into `.rodata` is a fault,
/// not a write — but it cannot occur: the declaration is `const`, and `const`
/// in tyrus is deep immutability the checker enforces, rejecting `TABLE[0] = x`
/// with `E0384`/`E0500` before code generation is reached. Verified against the
/// compiler rather than assumed, along with `push`, a mutating method through a
/// callee, and moving into a `let`.
pub fn analyze_constant_global_arrays(program: &Program) -> ConstantGlobalArrays {
    let mut constant = ConstantGlobalArrays::default();
    // Top-level statements are one body for the purpose of the walk: a global
    // is mentioned across items, so every item has to be searched, not just the
    // one that declares it. This is the difference from `analyze`, which
    // deliberately refuses to judge a top-level declaration at all — there the
    // narrow search would answer "never leaves" by not looking.
    let top_level: Vec<Stmt> = program
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Stmt(stmt) => Some(stmt.clone()),
            _ => None,
        })
        .collect();
    for item in &program.items {
        let Item::Stmt(stmt) = item else {
            continue;
        };
        let StmtKind::VarDecl {
            mutable,
            name,
            ty,
            value: Some(value),
            ..
        } = stmt.kind()
        else {
            continue;
        };
        if *mutable || !is_constant_array_literal(ty, value) {
            continue;
        }
        let escapes_anywhere = leaves_frame(name, &top_level, Subject::Array)
            || program.items.iter().any(|other| match other {
                Item::FnDecl { body, .. } => leaves_frame(name, body, Subject::Array),
                _ => false,
            });
        if !escapes_anywhere {
            constant.spans.insert(stmt.span);
            constant.names.push(name.clone());
        }
    }
    constant
}

/// Whether the initializer is an array literal every element of which is a
/// literal value.
///
/// Deliberately syntactic. Code generation checks again that each element
/// actually emitted is an LLVM constant and declines the promotion if any is
/// not, so this pass only has to be cheap and conservative, not exact.
fn is_constant_array_literal(ty: &Type, value: &Expr) -> bool {
    // `readonly const TABLE: i32[]` and `const TABLE: readonly i32[]` both reach
    // here as `readonly i32[]`. A readonly array is the *best* candidate for
    // read-only memory, so peel the qualifier instead of letting it disqualify
    // the declaration.
    let ty = match ty {
        Type::Readonly(inner) => inner.as_ref(),
        ty => ty,
    };
    if !matches!(ty, Type::Array(_)) {
        return false;
    }
    let ExprKind::ArrayLit(elements) = value.kind() else {
        return false;
    };
    !elements.is_empty() && elements.iter().all(is_constant_element)
}

fn is_constant_element(element: &Expr) -> bool {
    match element.kind() {
        ExprKind::IntLit(_)
        | ExprKind::UIntLit(_)
        | ExprKind::FloatLit(_)
        | ExprKind::BoolLit(_)
        | ExprKind::StrLit(_) => true,
        // `-1` is a negation of a literal, which is most of what a table of
        // offsets or deltas is made of. Folding is code generation's job; this
        // only has to recognize the shape.
        ExprKind::Neg(inner) => matches!(
            inner.kind(),
            ExprKind::IntLit(_) | ExprKind::UIntLit(_) | ExprKind::FloatLit(_)
        ),
        _ => false,
    }
}

pub fn analyze(program: &Program) -> ContainedArrays {
    let mut contained = ContainedArrays::default();
    for item in &program.items {
        match item {
            Item::FnDecl { body, is_async, .. } => analyze_body(body, &mut contained, *is_async),
            // A top-level declaration is never contained, and asking would give
            // the wrong answer rather than no answer: `escapes` searches the
            // body it is handed, and here that body is the single statement
            // being judged. Every other mention of the name — the function that
            // reads it, the one that returns it — lives in a *different* item,
            // so the search would find nothing and conclude the array never
            // leaves, when a global is exactly the thing that outlives every
            // frame.
            //
            // This is a hole closed by reasoning, not one observed failing: the
            // shape that looked like it was failing here turned out to be an
            // unrelated bug, and no test caught the analysis itself giving a
            // wrong answer. The guard stays because the reasoning holds on its
            // own, and because being wrong in this direction costs a
            // use-after-return.
            //
            // The recursion still descends, because a function in this language
            // is a `const` bound to an arrow — `const main = (): void => {...}`
            // is an `Item::Stmt`, and its body is where the optimization is
            // actually worth something.
            Item::Stmt(stmt) => analyze_nested_bodies(stmt, &mut contained, false),
            Item::InterfaceDecl { .. }
            | Item::BehaviorInterfaceDecl { .. }
            | Item::TypeAlias { .. }
            | Item::EnumDecl { .. } => {}
        }
    }
    contained
}

/// Considers every array declaration in `body`, and recurses into the bodies of
/// any closures it contains — a closure is its own frame, so an array declared
/// inside one is contained by *it*, not by the function around it.
fn analyze_body(body: &[Stmt], contained: &mut ContainedArrays, in_async: bool) {
    // An `async` function has no single native frame to be contained by: its
    // locals live in a heap frame that survives every suspension, while the
    // stack the poll ran on is gone by the time the next poll resumes. A slot
    // reserved in that stack would be read back through the frame after the
    // function returned to the executor — the exact use-after-return this
    // optimization exists to avoid — so an async body never contains anything.
    if !in_async {
        for stmt in body {
            if let StmtKind::VarDecl {
                name, ty, value, ..
            } = stmt.kind()
            {
                if is_fixed_size_array_literal(ty, value.as_ref()) && !escapes(name, body) {
                    contained.spans.insert(stmt.span);
                    contained.names.push(name.clone());
                }
            }
        }
    }
    for stmt in body {
        analyze_nested_bodies(stmt, contained, in_async);
    }
}

/// Descends into every body hanging off `stmt` without judging `stmt` itself.
///
/// Blocks also hang off *expressions* in this AST — `if` is one, and so is a
/// closure — so descending only through statements misses every declaration
/// inside them. That was two of the holes the tests found.
fn analyze_nested_bodies(stmt: &Stmt, contained: &mut ContainedArrays, in_async: bool) {
    for nested in nested_bodies(stmt) {
        analyze_body(nested, contained, in_async);
    }
    // A closure declared inside an async body keeps the async answer even when
    // it is synchronous itself. Its own frame would in fact be a real stack
    // frame, so this gives up an optimization that would have been valid — the
    // trade the whole analysis is built on, since being wrong costs a
    // use-after-return and being conservative costs an allocation.
    for (nested, is_async) in expression_bodies(stmt) {
        analyze_body(&nested, contained, in_async || is_async);
    }
}

/// Whether the declaration is an array literal whose size is known now.
///
/// A spread makes the length depend on a value, and a stack slot's size has to
/// be a constant the entry block can reserve once.
fn is_fixed_size_array_literal(ty: &Type, value: Option<&Expr>) -> bool {
    if !matches!(ty, Type::Array(_)) {
        return false;
    }
    match value.map(Expr::kind) {
        Some(ExprKind::ArrayLit(elements)) => !elements
            .iter()
            .any(|element| matches!(element.kind(), ExprKind::Spread(_))),
        // The checker already restricts the count to a positive constant. The
        // repeated value itself is emitted once and the storage size is known
        // before entering the function, so it has the same stack-safety shape
        // as an ordinary literal without a spread.
        Some(ExprKind::ArrayRepeat { .. }) => true,
        _ => false,
    }
}

/// Whether `name` is mentioned anywhere in `body` in a way that could carry the
/// array out of the scope.
fn escapes(name: &str, body: &[Stmt]) -> bool {
    leaves_frame(name, body, Subject::Array)
}

/// Whether `name` is mentioned anywhere in `body` in a way that could carry the
/// value out of the frame that declared it.
pub(crate) fn leaves_frame(name: &str, body: &[Stmt], subject: Subject) -> bool {
    let mut walker = Walker {
        name,
        escaped: false,
        in_closure: false,
        subject,
    };
    walker.statements(body);
    walker.escaped
}

struct Walker<'a> {
    name: &'a str,
    escaped: bool,
    /// Whether the walk is currently inside a closure body.
    ///
    /// Inside one, *every* mention escapes — indexing included. A closure can
    /// outlive the frame that declared the array, so reading an element from
    /// within it is a read that may happen after the stack slot is gone. This
    /// is the hole the tests found: the walk descends into closure bodies, and
    /// without this flag `captured[0]` in there looked as innocent as
    /// `captured[0]` in the function itself.
    in_closure: bool,
    /// Which kind of value the walk is about, which decides the arms below
    /// that consume a mention rather than counting it as an escape.
    subject: Subject,
}

impl Walker<'_> {
    fn statements(&mut self, statements: &[Stmt]) {
        for statement in statements {
            self.statement(statement);
        }
    }

    /// A mention of the binding that is not one of the two contained shapes.
    ///
    /// A `Counter` is the exception: it is an integer nobody can carry away by
    /// naming it, so a bare read is not an escape. What would end the proof is
    /// a *write*, handled by the increment/assignment arms below, or a mention
    /// from inside a closure, which a confined closure turns into a write it
    /// can perform at any call.
    fn mention(&mut self, expr: &Expr) {
        if !matches!(expr.kind(), ExprKind::Ident(ident) if ident == self.name) {
            return;
        }
        if self.subject == Subject::Counter && !self.in_closure {
            return;
        }
        self.escaped = true;
    }

    /// A write through the binding's own name, which no `Ident` arm sees as an
    /// escape because reading the old value is part of writing the new one.
    fn write(&mut self, target: &Expr) {
        if matches!(target.kind(), ExprKind::Ident(ident) if ident == self.name) {
            self.escaped = true;
        }
    }

    /// Walks an expression, treating `name[...]` and `name.length` as reads
    /// that do not let the buffer out, and every other mention as one that
    /// does.
    fn expr(&mut self, expr: &Expr) {
        if self.escaped {
            return;
        }
        match expr.kind() {
            // The two contained shapes: the receiver is consumed here rather
            // than walked, so it is not counted as a bare mention.
            ExprKind::IndexAccess { object, index } => {
                if self.subject != Subject::Array
                    || self.in_closure
                    || !matches!(object.kind(), ExprKind::Ident(ident) if ident == self.name)
                {
                    self.expr(object);
                }
                self.expr(index);
            }
            ExprKind::FieldAccess { object, field } => {
                if self.subject != Subject::Array
                    || self.in_closure
                    || field != "length"
                    || !matches!(object.kind(), ExprKind::Ident(ident) if ident == self.name)
                {
                    self.expr(object);
                }
            }

            // A bare mention is the escape.
            ExprKind::Ident(_) => self.mention(expr),
            // A borrow names the binding without an `Ident` node of its own.
            ExprKind::Borrow { name, .. } => {
                if name == self.name {
                    self.escaped = true;
                }
            }

            // Leaves that cannot mention anything.
            ExprKind::StrLit(_)
            | ExprKind::RegexLit { .. }
            | ExprKind::IntLit(_)
            | ExprKind::UIntLit(_)
            | ExprKind::FloatLit(_)
            | ExprKind::BoolLit(_)
            | ExprKind::DecimalLit(_)
            | ExprKind::Null
            | ExprKind::None
            | ExprKind::Topic => {}

            ExprKind::Try(inner) | ExprKind::Comptime(inner) => self.expr(inner),

            // A `loop` is a block, and `break <value>` inside it can carry a
            // binding out of the function — so its body is walked in full.
            ExprKind::Loop { body } => self.statements(body),

            // Everything else is walked in full: any `Ident` reached from here
            // is a mention that escapes.
            ExprKind::NewSet { initial, .. } => {
                if let Some(initial) = initial {
                    self.expr(initial);
                }
            }
            ExprKind::NewMap { initial, .. } => {
                if let Some(initial) = initial {
                    self.expr(initial);
                }
            }
            ExprKind::TemplateLit(parts) => {
                for part in parts {
                    if let crate::ast::TemplatePart::Expr(expr, _) = part {
                        self.expr(expr);
                    }
                }
            }
            ExprKind::ObjectLit(fields) => {
                for (_, value) in fields {
                    self.expr(value);
                }
            }
            ExprKind::ObjectUpdate { base, fields } => {
                self.expr(base);
                for (_, value) in fields {
                    self.expr(value);
                }
            }
            ExprKind::ArrayLit(elements) => {
                for element in elements {
                    self.expr(element);
                }
            }
            ExprKind::ArrayRepeat { value, count } => {
                self.expr(value);
                self.expr(count);
            }
            ExprKind::BinOp { left, right, .. } | ExprKind::Pipeline { left, right } => {
                self.expr(left);
                self.expr(right);
            }
            ExprKind::ChainedComparison { terms, .. } => {
                for term in terms {
                    self.expr(term);
                }
            }
            ExprKind::PrefixIncr(inner)
            | ExprKind::PrefixDecr(inner)
            | ExprKind::PostfixIncr(inner)
            | ExprKind::PostfixDecr(inner) => {
                self.write(inner);
                self.expr(inner);
            }
            ExprKind::Not(inner)
            | ExprKind::Neg(inner)
            | ExprKind::BitNot(inner)
            | ExprKind::Unwrap(inner)
            | ExprKind::Typeof(inner)
            | ExprKind::Await(inner)
            | ExprKind::Spread(inner)
            | ExprKind::ConstAssert(inner) => self.expr(inner),
            ExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                self.expr(cond);
                self.expr(then_expr);
                self.expr(else_expr);
            }
            ExprKind::TypeAssert { value, .. } => self.expr(value),
            ExprKind::Is { expr, .. } => self.expr(expr),
            ExprKind::OptionalFieldAccess { object, .. } => self.expr(object),
            ExprKind::OptionalMethodCall { object, args, .. }
            | ExprKind::MethodCall { object, args, .. } => {
                self.expr(object);
                for arg in args {
                    self.expr(arg);
                }
            }
            ExprKind::FnCall { args, .. } => {
                for arg in args {
                    self.expr(arg);
                }
            }
            ExprKind::CallValue { callee, args, .. } => {
                self.expr(callee);
                for arg in args {
                    self.expr(arg);
                }
            }
            ExprKind::ArrowFn { body, .. } => {
                let outer = self.in_closure;
                self.in_closure = true;
                self.statements(body);
                self.in_closure = outer;
            }
            ExprKind::If {
                cond,
                then_block,
                else_block,
            } => {
                self.expr(cond);
                self.statements(then_block);
                if let Some(else_block) = else_block {
                    self.statements(else_block);
                }
            }
            ExprKind::In { key, object } => {
                self.expr(key);
                self.expr(object);
            }
            ExprKind::Range { start, end, .. } => {
                self.expr(start);
                self.expr(end);
            }
        }
    }

    fn statement(&mut self, statement: &Stmt) {
        if self.escaped {
            return;
        }
        match statement.kind() {
            StmtKind::VarDecl { value, .. } => {
                if let Some(value) = value {
                    self.expr(value);
                }
            }
            // The target is a name, not an expression, so no arm below would
            // see it. Assigning to the binding replaces the value the walk is
            // reasoning about — for an array that is a different buffer, for a
            // counter a different number — so it ends the proof either way.
            StmtKind::Assign { name, value, .. } => {
                if name == self.name {
                    self.escaped = true;
                }
                self.expr(value);
            }
            StmtKind::IndexAssign { name, index, value } => {
                if self.in_closure && name == self.name {
                    self.escaped = true;
                }
                // Writing an element does not move the buffer, so the binding
                // appearing as the target here is contained, exactly as
                // reading it is. The target is a name rather than an
                // expression, so there is nothing to walk for it.
                let _ = name;
                self.expr(index);
                self.expr(value);
            }
            StmtKind::FieldAssign { object, value, .. } => {
                self.expr(object);
                self.expr(value);
            }
            StmtKind::Return(value) => {
                if let Some(value) = value {
                    self.expr(value);
                }
            }
            StmtKind::Throw(value) | StmtKind::Expr(value) => self.expr(value),
            StmtKind::ArrayDestructure { value, .. }
            | StmtKind::ObjectDestructure { value, .. } => self.expr(value),
            StmtKind::While { cond, body } | StmtKind::DoWhile { cond, body } => {
                self.expr(cond);
                self.statements(body);
            }
            StmtKind::For {
                init,
                cond,
                update,
                body,
            } => {
                self.statement(init);
                self.expr(cond);
                self.statement(update);
                self.statements(body);
            }
            StmtKind::ForOf { iterable, body, .. } => {
                self.expr(iterable);
                self.statements(body);
            }
            StmtKind::ForIn { object, body, .. } => {
                self.expr(object);
                self.statements(body);
            }
            StmtKind::Switch {
                expr,
                cases,
                default,
                ..
            } => {
                self.expr(expr);
                for case in cases {
                    self.expr(&case.value);
                    self.statements(&case.body);
                }
                if let Some(default) = default {
                    self.statements(default);
                }
            }
            StmtKind::Match {
                expr,
                arms,
                default,
            } => {
                self.expr(expr);
                for arm in arms {
                    if let Some(guard) = &arm.guard {
                        self.expr(guard);
                    }
                    self.statements(&arm.body);
                }
                if let Some(default) = default {
                    self.statements(default);
                }
            }
            StmtKind::TryCatch {
                try_body,
                catch_body,
                finally_body,
                ..
            } => {
                self.statements(try_body);
                self.statements(catch_body);
                if let Some(finally_body) = finally_body {
                    self.statements(finally_body);
                }
            }
            StmtKind::Defer { body, .. } => self.statements(body),
            StmtKind::Break(value) => {
                if let Some(value) = value {
                    self.expr(value);
                }
            }
            StmtKind::Continue => {}
        }
    }
}

/// The statement blocks reachable through the expressions a statement holds.
///
/// Each is analysed as a body of its own, which is what makes the question
/// scope-local: a declaration inside an `if` can only be mentioned inside that
/// `if`, and one inside a closure only inside the closure.
pub(crate) fn expression_bodies(statement: &Stmt) -> Vec<(Vec<Stmt>, bool)> {
    let mut bodies = Vec::new();
    let mut collect = |expr: &Expr| collect_expression_bodies(expr, &mut bodies);
    match statement.kind() {
        StmtKind::VarDecl { value, .. } => {
            if let Some(value) = value {
                collect(value);
            }
        }
        StmtKind::Assign { value, .. }
        | StmtKind::Throw(value)
        | StmtKind::Expr(value)
        | StmtKind::ArrayDestructure { value, .. }
        | StmtKind::ObjectDestructure { value, .. } => collect(value),
        StmtKind::Return(value) => {
            if let Some(value) = value {
                collect(value);
            }
        }
        StmtKind::IndexAssign { index, value, .. } => {
            collect(index);
            collect(value);
        }
        StmtKind::FieldAssign { object, value, .. } => {
            collect(object);
            collect(value);
        }
        StmtKind::While { cond, .. } | StmtKind::DoWhile { cond, .. } => collect(cond),
        StmtKind::For { cond, .. } => collect(cond),
        StmtKind::ForOf { iterable, .. } => collect(iterable),
        StmtKind::ForIn { object, .. } => collect(object),
        StmtKind::Switch { expr, .. } | StmtKind::Match { expr, .. } => collect(expr),
        StmtKind::TryCatch { .. }
        | StmtKind::Defer { .. }
        | StmtKind::Break(_)
        | StmtKind::Continue => {}
    }
    bodies
}

/// Gathers the statement blocks an expression carries, at any depth, each
/// paired with whether it is the body of an `async` closure.
fn collect_expression_bodies(expr: &Expr, bodies: &mut Vec<(Vec<Stmt>, bool)>) {
    match expr.kind() {
        ExprKind::ArrowFn { body, is_async, .. } => bodies.push((body.clone(), *is_async)),
        ExprKind::If {
            then_block,
            else_block,
            ..
        } => {
            bodies.push((then_block.clone(), false));
            if let Some(else_block) = else_block {
                bodies.push((else_block.clone(), false));
            }
        }
        _ => {}
    }
    for child in child_expressions(expr) {
        collect_expression_bodies(child, bodies);
    }
}

/// The immediate sub-expressions of `expr`.
pub(crate) fn child_expressions(expr: &Expr) -> Vec<&Expr> {
    let mut children: Vec<&Expr> = Vec::new();
    match expr.kind() {
        ExprKind::DecimalLit(_) | ExprKind::None => {}
        ExprKind::Try(inner) | ExprKind::Comptime(inner) => children.push(inner),
        // The body is a block, not an expression: `collect_expression_bodies`
        // reaches it through the statement walk, not through this list.
        ExprKind::Loop { .. } => {}
        ExprKind::NewSet { initial, .. } | ExprKind::NewMap { initial, .. } => {
            if let Some(initial) = initial {
                children.push(initial);
            }
        }
        ExprKind::TemplateLit(parts) => {
            for part in parts {
                if let crate::ast::TemplatePart::Expr(expr, _) = part {
                    children.push(expr);
                }
            }
        }
        ExprKind::ObjectLit(fields) => children.extend(fields.iter().map(|(_, value)| value)),
        ExprKind::ObjectUpdate { base, fields } => {
            children.push(base);
            children.extend(fields.iter().map(|(_, value)| value));
        }
        ExprKind::ArrayLit(elements) => children.extend(elements.iter()),
        ExprKind::ArrayRepeat { value, count } => {
            children.push(value);
            children.push(count);
        }
        ExprKind::BinOp { left, right, .. } | ExprKind::Pipeline { left, right } => {
            children.push(left);
            children.push(right);
        }
        ExprKind::ChainedComparison { terms, .. } => children.extend(terms.iter()),
        ExprKind::Not(inner)
        | ExprKind::Neg(inner)
        | ExprKind::BitNot(inner)
        | ExprKind::PrefixIncr(inner)
        | ExprKind::PrefixDecr(inner)
        | ExprKind::PostfixIncr(inner)
        | ExprKind::PostfixDecr(inner)
        | ExprKind::Unwrap(inner)
        | ExprKind::Typeof(inner)
        | ExprKind::Await(inner)
        | ExprKind::Spread(inner)
        | ExprKind::ConstAssert(inner) => children.push(inner),
        ExprKind::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            children.push(cond);
            children.push(then_expr);
            children.push(else_expr);
        }
        ExprKind::TypeAssert { value, .. } => children.push(value),
        ExprKind::Is { expr, .. } => children.push(expr),
        ExprKind::IndexAccess { object, index } => {
            children.push(object);
            children.push(index);
        }
        ExprKind::FieldAccess { object, .. } | ExprKind::OptionalFieldAccess { object, .. } => {
            children.push(object)
        }
        ExprKind::OptionalMethodCall { object, args, .. }
        | ExprKind::MethodCall { object, args, .. } => {
            children.push(object);
            children.extend(args.iter());
        }
        ExprKind::FnCall { args, .. } => children.extend(args.iter()),
        ExprKind::CallValue { callee, args, .. } => {
            children.push(callee);
            children.extend(args.iter());
        }
        ExprKind::In { key, object } => {
            children.push(key);
            children.push(object);
        }
        ExprKind::Range { start, end, .. } => {
            children.push(start);
            children.push(end);
        }
        ExprKind::StrLit(_)
        | ExprKind::RegexLit { .. }
        | ExprKind::IntLit(_)
        | ExprKind::UIntLit(_)
        | ExprKind::FloatLit(_)
        | ExprKind::BoolLit(_)
        | ExprKind::Null
        | ExprKind::Topic
        | ExprKind::Ident(_)
        | ExprKind::Borrow { .. }
        | ExprKind::ArrowFn { .. }
        | ExprKind::If { .. } => {}
    }
    children
}

/// The statement blocks a statement holds directly, for finding declarations
/// nested inside control flow.
pub(crate) fn nested_bodies(statement: &Stmt) -> Vec<&[Stmt]> {
    match statement.kind() {
        StmtKind::While { body, .. }
        | StmtKind::DoWhile { body, .. }
        | StmtKind::For { body, .. }
        | StmtKind::ForOf { body, .. }
        | StmtKind::ForIn { body, .. } => vec![body.as_slice()],
        StmtKind::Switch { cases, default, .. } => {
            let mut bodies: Vec<&[Stmt]> = cases.iter().map(|case| case.body.as_slice()).collect();
            if let Some(default) = default {
                bodies.push(default.as_slice());
            }
            bodies
        }
        StmtKind::Match { arms, default, .. } => {
            let mut bodies: Vec<&[Stmt]> = arms.iter().map(|arm| arm.body.as_slice()).collect();
            if let Some(default) = default {
                bodies.push(default.as_slice());
            }
            bodies
        }
        StmtKind::TryCatch {
            try_body,
            catch_body,
            finally_body,
            ..
        } => {
            let mut bodies = vec![try_body.as_slice(), catch_body.as_slice()];
            if let Some(finally_body) = finally_body {
                bodies.push(finally_body.as_slice());
            }
            bodies
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
#[path = "../tests/unit/escape_analysis.rs"]
mod tests;
