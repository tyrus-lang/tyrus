//! Which array index accesses a loop has already proved are in range.
//!
//! Every `values[i]` compiles to a comparison against the array's length, a
//! branch, and an error block that prints and exits. Inside the canonical
//! counting loop that comparison is the loop condition written a second time:
//!
//! ```text
//! for (let i: usize = 0; i < values.length; i += 1) {
//!     sum += values[i];
//! }
//! ```
//!
//! The body is only reached when `i < values.length` holds, and if neither `i`
//! nor the length can change between the test and the indexing, the check
//! cannot fail. This module finds those accesses so the code generator can skip
//! emitting a check for them.
//!
//! # Why the rule is this narrow
//!
//! Being wrong in the safe direction costs a comparison the CPU predicts
//! perfectly. Being wrong in the other direction removes the only thing
//! standing between a bad index and a read outside the buffer — memory
//! corruption, silently, with no diagnostic anywhere. So a loop qualifies only
//! in a shape that can be checked syntactically end to end:
//!
//! * the counter is declared by the loop's own `init`, from a non-negative
//!   integer literal;
//! * the condition is exactly `counter < array.length`, with `array` a plain
//!   name;
//! * the update only increases the counter by a positive constant;
//! * `array` is a binding of the enclosing function — a parameter or a local —
//!   never a global, which another function could `push` to while the loop
//!   runs;
//! * inside the body, `array` is only ever indexed or asked for its length,
//!   and the counter is never written; and
//! * neither name is rebound anywhere inside the body, so the names at the
//!   indexing still mean what they meant at the condition.
//!
//! The first five conditions reuse [`crate::escape_analysis`]'s walker, which
//! visits every AST node with no wildcard arm precisely so that a node nobody
//! thought about cannot pass unnoticed.
//!
//! # Why the counter's type carries half the proof
//!
//! `length` is a `usize`, so the counter compared against it is a `usize` too —
//! the type checker rejects the loop otherwise. An unsigned counter cannot be
//! negative, which is the other half of "in range" and the half that a
//! signed counter would have needed a separate argument for.
//!
//! # The second proof: a constant index into a binding of known length
//!
//! A loop is not the only thing that can settle an index. When a binding is
//! declared `const` from an array literal, its element count is written in the
//! source, and a literal index below that count is in range with no loop
//! involved:
//!
//! ```text
//! readonly const PRIMES: i32[] = [2, 3, 5, 7];
//! console.log(PRIMES[2]);
//! ```
//!
//! The type checker already performs exactly this arithmetic — it rejects
//! `PRIMES[7]` with `E0606` — so the check the code generator emitted for the
//! accepted indexes was comparing two numbers the compiler had already
//! compared. This module finds those accesses too.
//!
//! What makes the length trustworthy is `const`, not the annotation: the
//! binding cannot be reassigned, and a mutating method on it is rejected
//! (`E0384`, and `E2540` as well when the type is `readonly`). `readonly const`
//! is the shape this exists for because it is how a fixed table is written, but
//! nothing here reads the qualifier — a plain `const` array literal proves the
//! same thing.
//!
//! # How much of this rule is load-bearing
//!
//! Measured by removing each gate and looking for a program that reads out of
//! range: none of them produced one, because the type checker gets there first
//! and with better information. It tracks an array's length through `push` and
//! `pop`, so `TABLE[3]` after two `pop`s is `E0606` even when this analysis
//! still believes the initializer's count — and this analysis refuses any
//! binding that is mutated at all. For the constant-index rule the proof here
//! is a strict subset of one the compiler had already made, which is exactly
//! why the check it removes was redundant.
//!
//! The gate that *is* load-bearing is the whole-program escape walk, and it is
//! load-bearing for the loop half: nothing in the type checker reasons about a
//! loop counter, so `i < TABLE.length` at the top of an iteration is only still
//! true at the indexing if the length cannot move in between.
//!
//! # Why a global qualifies here and not for the loop rule
//!
//! [`analyze`] refuses to judge a loop over a global, because any function
//! could grow it while the loop runs. A `const` global cannot be grown by
//! anybody, and the same whole-program walk that
//! [`crate::escape_analysis::analyze_constant_global_arrays`] uses to decide
//! `.rodata` eligibility proves it: every mention in every function body and at
//! top level has to be an indexing or a `.length`. A global that passes that is
//! fixed-length for the life of the process, which is what both rules needed —
//! so a counting loop over one qualifies as well.

use crate::ast::{
    AssignOp, BinOp, Expr, ExprKind, Item, MatchPattern, Param, Program, Stmt, StmtKind,
};
use crate::escape_analysis::Subject;
use crate::escape_analysis::{child_expressions, expression_bodies, leaves_frame, nested_bodies};
use crate::span::Span;
use std::collections::{HashMap, HashSet};

/// The index expressions a surrounding loop proves are in range, keyed by the
/// span of the index expression itself.
///
/// The index node is the key rather than the whole access because that is what
/// the three emission sites in the code generator hold in common: one of them
/// receives the array and the index as separate expressions, and another one
/// only ever sees the index.
#[derive(Debug, Default, Clone)]
pub struct CheckedIndexes {
    spans: HashSet<Span>,
}

impl CheckedIndexes {
    /// Whether the index expression at `span` is already known to be in range.
    ///
    /// A dummy span answers `false`. Spans are only real in the compiler's own
    /// pipeline, so a caller that lost them gets bounds checks rather than
    /// silence — the safe direction.
    pub fn contains(&self, span: Span) -> bool {
        !span.is_dummy() && self.spans.contains(&span)
    }

    /// How many accesses qualified, for tests and for reporting.
    pub fn len(&self) -> usize {
        self.spans.len()
    }

    pub fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }
}

/// Finds every array index access the compiler can already prove is in range:
/// the ones a surrounding counting loop settles, and the constant ones into a
/// binding whose element count is written in the source.
pub fn analyze(program: &Program) -> CheckedIndexes {
    let mut checked = CheckedIndexes::default();
    let globals = fixed_length_globals(program);
    for item in &program.items {
        match item {
            Item::FnDecl { params, body, .. } => {
                let bound = bound_parameters(params);
                // A parameter of the same name is a different variable, and the
                // global's length says nothing about it.
                let mut lengths = globals.clone();
                for name in &bound {
                    lengths.remove(name);
                }
                analyze_body(body, &bound, &lengths, &mut checked);
            }
            // A top-level statement is not a function body: a *mutable* global
            // lives as long as the program and any function can reach it, so no
            // loop over one can promise its length holds still. The recursion
            // still descends, because `const main = (): void => { ... }` is a
            // statement and its body is an ordinary function body.
            Item::Stmt(stmt) => {
                analyze_nested_bodies(stmt, &HashSet::new(), &globals, &mut checked)
            }
            Item::InterfaceDecl { .. }
            | Item::BehaviorInterfaceDecl { .. }
            | Item::TypeAlias { .. }
            | Item::EnumDecl { .. } => {}
        }
    }
    // Top-level code indexes globals too, and it is not inside any body the
    // walk above reaches.
    let top_level = top_level_statements(program);
    for stmt in &top_level {
        collect_constant_indexes(stmt, &globals, &mut checked);
    }
    checked
}

/// The top-level `const` array bindings whose element count holds for the whole
/// run, keyed by name.
///
/// Two conditions, both syntactic. The binding is `const` from an array literal
/// with no spread, so the count is written down; and no mention anywhere in the
/// program does anything with it but index it or ask for its length, so nothing
/// can move or grow the buffer. The second condition is the same whole-program
/// walk `escape_analysis` runs for `.rodata` eligibility, and it is stricter
/// than this rule needs — reading `TABLE.map(f)` cannot change `TABLE.length`
/// and is refused anyway. Being over-strict here costs a comparison the branch
/// predictor gets right every time; being under-strict removes the last thing
/// between a bad index and a read past the end of the buffer.
fn fixed_length_globals(program: &Program) -> HashMap<String, usize> {
    let top_level = top_level_statements(program);
    let mut lengths = HashMap::new();
    for stmt in &top_level {
        let StmtKind::VarDecl {
            mutable: false,
            name,
            value: Some(value),
            ..
        } = stmt.kind()
        else {
            continue;
        };
        let Some(len) = literal_element_count(value) else {
            continue;
        };
        if mentions_beyond_reading(name, &top_level, program) {
            continue;
        }
        lengths.insert(name.clone(), len);
    }
    lengths
}

fn top_level_statements(program: &Program) -> Vec<Stmt> {
    program
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Stmt(stmt) => Some(stmt.clone()),
            _ => None,
        })
        .collect()
}

/// Whether anything in the program does more with `name` than index it or read
/// its `length`.
fn mentions_beyond_reading(name: &str, top_level: &[Stmt], program: &Program) -> bool {
    leaves_frame(name, top_level, Subject::Array)
        || program.items.iter().any(|item| match item {
            Item::FnDecl { body, .. } => leaves_frame(name, body, Subject::Array),
            Item::Stmt(_)
            | Item::InterfaceDecl { .. }
            | Item::BehaviorInterfaceDecl { .. }
            | Item::TypeAlias { .. }
            | Item::EnumDecl { .. } => false,
        })
}

/// The element count of an array literal initializer, when it is written out.
///
/// A spread contributes an unknown number of elements, so a literal containing
/// one has no count. Nothing else about the elements matters: this rule is
/// about how many there are, not what they are.
fn literal_element_count(value: &Expr) -> Option<usize> {
    match value.kind() {
        ExprKind::ArrayLit(elements) => (!elements
            .iter()
            .any(|element| matches!(element.kind(), ExprKind::Spread(_))))
        .then_some(elements.len()),
        _ => None,
    }
}

fn bound_parameters(params: &[Param]) -> HashSet<String> {
    params
        .iter()
        .flat_map(|param| param.pattern.binding_names())
        .map(str::to_string)
        .collect()
}

/// Judges every loop in `body`, carrying the set of names bound by the function
/// around it so that a loop over a global can be told apart from a loop over a
/// local.
fn analyze_body(
    body: &[Stmt],
    outer_locals: &HashSet<String>,
    outer_lengths: &HashMap<String, usize>,
    checked: &mut CheckedIndexes,
) {
    let mut locals = outer_locals.clone();
    let mut lengths = outer_lengths.clone();
    for stmt in body {
        if let StmtKind::For {
            init,
            cond,
            update,
            body: loop_body,
        } = stmt.kind()
        {
            if let Some((array, counter)) =
                proven_loop(init, cond, update, loop_body, &locals, &lengths)
            {
                collect_indexes(loop_body, array, counter, checked);
            }
        }
        // Anything `stmt` binds — its own name, a `for...of` variable, a
        // `catch` binding, a match pattern — is a different variable from the
        // one an outer table's count is about, everywhere inside `stmt`.
        let mut inner_lengths = lengths.clone();
        for name in names_bound_within(stmt) {
            inner_lengths.remove(&name);
        }
        collect_constant_indexes(stmt, &inner_lengths, checked);
        analyze_nested_bodies(stmt, &locals, &inner_lengths, checked);
        declare(stmt, &mut locals);
        declare_length(stmt, body, &mut lengths);
    }
}

/// Descends into every body hanging off `stmt` without judging `stmt` itself.
///
/// A closure body is a function body of its own, so it starts from the names
/// *it* binds. Its parameters are not collected here: a mention of either name
/// from inside a closure already disqualifies the loop, so a parameter that
/// shadows one of them can never be reached with the loop still qualifying.
fn analyze_nested_bodies(
    stmt: &Stmt,
    locals: &HashSet<String>,
    lengths: &HashMap<String, usize>,
    checked: &mut CheckedIndexes,
) {
    if let StmtKind::For { init, body, .. } = stmt.kind() {
        // The counter is in scope for the loop's own body, and for nothing
        // outside it.
        let mut inner = locals.clone();
        declare(init, &mut inner);
        let mut inner_lengths = lengths.clone();
        declare_length(init, body, &mut inner_lengths);
        analyze_body(body, &inner, &inner_lengths, checked);
        return;
    }
    for nested in nested_bodies(stmt) {
        analyze_body(nested, locals, lengths, checked);
    }
    for (nested, _) in expression_bodies(stmt) {
        analyze_body(&nested, locals, lengths, checked);
    }
}

/// Records the names `stmt` binds into the enclosing scope.
fn declare(stmt: &Stmt, locals: &mut HashSet<String>) {
    match stmt.kind() {
        StmtKind::VarDecl { name, .. } => {
            locals.insert(name.clone());
        }
        StmtKind::ArrayDestructure { bindings, .. } => {
            for binding in bindings {
                locals.insert(binding.name.clone());
            }
        }
        StmtKind::ObjectDestructure { bindings, .. } => {
            for binding in bindings {
                locals.insert(binding.name.clone());
            }
        }
        _ => {}
    }
}

/// Records — or, when the name is bound to something else, forgets — the fixed
/// element count `stmt` establishes for the scope around it.
///
/// `enclosing` is the block the declaration lives in, and is what decides
/// whether the count can be trusted: the binding qualifies only if nothing in
/// that block does more with the name than index it or read its `length`. That
/// is the same condition [`fixed_length_globals`] applies program-wide, for the
/// same reason.
///
/// Every other binding form *removes* the name. An outer table shadowed by a
/// loop variable, a destructured field or a `catch` binding is a different
/// variable, and the outer count would be a statement about the wrong one.
fn declare_length(stmt: &Stmt, enclosing: &[Stmt], lengths: &mut HashMap<String, usize>) {
    match stmt.kind() {
        StmtKind::VarDecl {
            mutable,
            name,
            value,
            ..
        } => {
            let len = (!mutable)
                .then_some(value.as_ref())
                .flatten()
                .and_then(literal_element_count)
                .filter(|_| !leaves_frame(name, enclosing, Subject::Array));
            match len {
                Some(len) => lengths.insert(name.clone(), len),
                None => lengths.remove(name),
            };
        }
        StmtKind::ArrayDestructure { bindings, .. } => {
            for binding in bindings {
                lengths.remove(&binding.name);
            }
        }
        StmtKind::ObjectDestructure { bindings, .. } => {
            for binding in bindings {
                lengths.remove(&binding.name);
            }
        }
        StmtKind::ForOf { name, .. } | StmtKind::ForIn { name, .. } => {
            lengths.remove(name);
        }
        StmtKind::TryCatch { catch_binding, .. } => {
            lengths.remove(catch_binding);
        }
        StmtKind::Assign { .. }
        | StmtKind::IndexAssign { .. }
        | StmtKind::FieldAssign { .. }
        | StmtKind::Return(_)
        | StmtKind::Break(_)
        | StmtKind::Continue
        | StmtKind::Throw(_)
        | StmtKind::Expr(_)
        | StmtKind::While { .. }
        | StmtKind::DoWhile { .. }
        | StmtKind::For { .. }
        | StmtKind::Switch { .. }
        | StmtKind::Match { .. }
        | StmtKind::Defer { .. } => {}
    }
}

/// Records the span of every `name[<literal>]` in `stmt` whose literal is below
/// the fixed element count of `name`.
///
/// The walk stays out of the bodies hanging off `stmt`; those are reached by
/// [`analyze_body`], which knows what each of them has in scope.
fn collect_constant_indexes(
    stmt: &Stmt,
    lengths: &HashMap<String, usize>,
    checked: &mut CheckedIndexes,
) {
    if let StmtKind::IndexAssign { name, index, .. } = stmt.kind() {
        if let Some(len) = lengths.get(name) {
            record_constant(index, *len, checked);
        }
    }
    for expr in statement_expressions(stmt) {
        collect_constant_in_expression(expr, lengths, checked);
    }
}

fn collect_constant_in_expression(
    expr: &Expr,
    lengths: &HashMap<String, usize>,
    checked: &mut CheckedIndexes,
) {
    if let ExprKind::IndexAccess { object, index } = expr.kind() {
        if let ExprKind::Ident(name) = object.kind() {
            if let Some(len) = lengths.get(name) {
                record_constant(index, *len, checked);
            }
        }
    }
    for child in child_expressions(expr) {
        collect_constant_in_expression(child, lengths, checked);
    }
}

fn record_constant(index: &Expr, len: usize, checked: &mut CheckedIndexes) {
    let value = match index.kind() {
        ExprKind::IntLit(value) if *value >= 0 => *value as u128,
        ExprKind::UIntLit(value) => *value as u128,
        _ => return,
    };
    if value < len as u128 && !index.span.is_dummy() {
        checked.spans.insert(index.span);
    }
}

/// The `(array, counter)` pair a loop proves, when it has the counting shape.
fn proven_loop<'a>(
    init: &'a Stmt,
    cond: &'a Expr,
    update: &'a Stmt,
    body: &'a [Stmt],
    locals: &HashSet<String>,
    lengths: &HashMap<String, usize>,
) -> Option<(&'a str, &'a str)> {
    let counter = counter_declaration(init)?;
    let array = compared_against_length(cond, counter)?;
    // A binding of the enclosing function, or a global whose element count is
    // fixed for the whole run. Anything else could be grown between the
    // condition and the indexing.
    if !locals.contains(array) && !lengths.contains_key(array) {
        return None;
    }
    if !increments_counter(update, counter) {
        return None;
    }
    if leaves_frame(array, body, Subject::Array) {
        return None;
    }
    if leaves_frame(counter, body, Subject::Counter) {
        return None;
    }
    if binds_name(body, array) || binds_name(body, counter) {
        return None;
    }
    Some((array, counter))
}

/// The name a loop's `init` declares, when it declares a mutable counter from a
/// non-negative integer literal.
fn counter_declaration(init: &Stmt) -> Option<&str> {
    let StmtKind::VarDecl {
        mutable: true,
        name,
        value: Some(value),
        ..
    } = init.kind()
    else {
        return None;
    };
    non_negative_literal(value).then_some(name.as_str())
}

fn non_negative_literal(expr: &Expr) -> bool {
    matches!(expr.kind(), ExprKind::IntLit(value) if *value >= 0)
        || matches!(expr.kind(), ExprKind::UIntLit(_))
}

fn positive_literal(expr: &Expr) -> bool {
    matches!(expr.kind(), ExprKind::IntLit(value) if *value > 0)
        || matches!(expr.kind(), ExprKind::UIntLit(value) if *value > 0)
}

/// The array name in `counter < array.length`.
fn compared_against_length<'a>(cond: &'a Expr, counter: &str) -> Option<&'a str> {
    let ExprKind::BinOp {
        op: BinOp::Lt,
        left,
        right,
    } = cond.kind()
    else {
        return None;
    };
    if !matches!(left.kind(), ExprKind::Ident(name) if name == counter) {
        return None;
    }
    let ExprKind::FieldAccess { object, field } = right.kind() else {
        return None;
    };
    if field != "length" {
        return None;
    }
    match object.kind() {
        ExprKind::Ident(name) => Some(name.as_str()),
        _ => None,
    }
}

/// Whether the loop's `update` only ever increases `counter`.
fn increments_counter(update: &Stmt, counter: &str) -> bool {
    match update.kind() {
        StmtKind::Assign {
            name,
            op: AssignOp::AddAssign,
            value,
        } => name == counter && positive_literal(value),
        StmtKind::Expr(expr) => match expr.kind() {
            ExprKind::PrefixIncr(inner) | ExprKind::PostfixIncr(inner) => {
                matches!(inner.kind(), ExprKind::Ident(name) if name == counter)
            }
            _ => false,
        },
        _ => false,
    }
}

/// Whether anything inside `body` binds `name` again.
///
/// A rebinding is not itself unsafe — the inner name is a different variable —
/// but it makes the *names* stop meaning what the loop condition proved, and
/// this analysis reasons about names. Bindings only come from statements, so
/// walking statement blocks is enough; a closure parameter that shadows either
/// name is unreachable, since a mention from inside a closure has already
/// disqualified the loop by then.
fn binds_name(body: &[Stmt], name: &str) -> bool {
    body.iter().any(|stmt| statement_binds_name(stmt, name))
}

fn statement_binds_name(stmt: &Stmt, name: &str) -> bool {
    let mut bound = HashSet::new();
    statement_own_bindings(stmt, &mut bound);
    bound.contains(name)
        || nested_bodies(stmt)
            .into_iter()
            .any(|nested| binds_name(nested, name))
        || expression_bodies(stmt)
            .into_iter()
            .any(|(nested, _)| binds_name(&nested, name))
}

/// Every name bound anywhere inside `stmt`, including by `stmt` itself.
///
/// A shadowed name means something else from here down, so an outer table's
/// element count — or an outer array's identity — stops applying to it. This
/// collects the names rather than asking about one so the caller can strip a
/// whole map at once.
fn names_bound_within(stmt: &Stmt) -> HashSet<String> {
    let mut bound = HashSet::new();
    statement_own_bindings(stmt, &mut bound);
    for nested in nested_bodies(stmt) {
        for inner in nested {
            bound.extend(names_bound_within(inner));
        }
    }
    for (nested, _) in expression_bodies(stmt) {
        for inner in &nested {
            bound.extend(names_bound_within(inner));
        }
    }
    bound
}

/// The names a single statement introduces, not counting the ones its nested
/// bodies introduce.
///
/// The `match` arm is the one that is easy to forget: a pattern binds names
/// without a `VarDecl` anywhere, and `[first, ...rest] => ...` puts `first` and
/// `rest` in scope for the arm body. Missing it let an outer name keep meaning
/// what it meant outside, which is the one thing this analysis reasons from.
fn statement_own_bindings(stmt: &Stmt, bound: &mut HashSet<String>) {
    match stmt.kind() {
        StmtKind::VarDecl { name, .. }
        | StmtKind::ForOf { name, .. }
        | StmtKind::ForIn { name, .. } => {
            bound.insert(name.clone());
        }
        StmtKind::ArrayDestructure { bindings, .. } => {
            bound.extend(bindings.iter().map(|binding| binding.name.clone()));
        }
        StmtKind::ObjectDestructure { bindings, .. } => {
            bound.extend(bindings.iter().map(|binding| binding.name.clone()));
        }
        StmtKind::TryCatch { catch_binding, .. } => {
            bound.insert(catch_binding.clone());
        }
        StmtKind::For { init, .. } => statement_own_bindings(init, bound),
        StmtKind::Match { arms, .. } => {
            for arm in arms {
                pattern_bindings(&arm.pattern, bound);
            }
        }
        StmtKind::Assign { .. }
        | StmtKind::IndexAssign { .. }
        | StmtKind::FieldAssign { .. }
        | StmtKind::Return(_)
        | StmtKind::Break(_)
        | StmtKind::Continue
        | StmtKind::Throw(_)
        | StmtKind::Expr(_)
        | StmtKind::While { .. }
        | StmtKind::DoWhile { .. }
        | StmtKind::Switch { .. }
        | StmtKind::Defer { .. } => {}
    }
}

fn pattern_bindings(pattern: &MatchPattern, bound: &mut HashSet<String>) {
    match pattern {
        MatchPattern::Binding(name) => {
            bound.insert(name.clone());
        }
        MatchPattern::ResultVariant {
            binding: Some(name),
            ..
        } => {
            bound.insert(name.clone());
        }
        MatchPattern::Object(fields) => {
            for field in fields {
                // `{ name }` binds `name`; `{ name: alias }` binds the alias.
                // A field matched against a literal binds nothing.
                bound.insert(field.binding.clone().unwrap_or_else(|| field.key.clone()));
            }
        }
        MatchPattern::Array { elements, .. } => {
            for element in elements {
                pattern_bindings(&element.pattern, bound);
            }
        }
        MatchPattern::Or(patterns) => {
            for pattern in patterns {
                pattern_bindings(pattern, bound);
            }
        }
        MatchPattern::EnumVariant { binding, .. } => {
            if let Some(binding) = binding {
                pattern_bindings(binding, bound);
            }
        }
        MatchPattern::Tuple(patterns) => {
            for pattern in patterns {
                pattern_bindings(pattern, bound);
            }
        }
        MatchPattern::Lit(_)
        | MatchPattern::Wildcard
        | MatchPattern::ResultVariant { binding: None, .. }
        | MatchPattern::Range { .. } => {}
    }
}

/// Records the span of every `array[counter]` inside `body`.
///
/// Missing one only leaves a bounds check that would have been removed, so this
/// walk may use a catch-all arm where the ones above may not.
fn collect_indexes(body: &[Stmt], array: &str, counter: &str, checked: &mut CheckedIndexes) {
    for stmt in body {
        if let StmtKind::IndexAssign { name, index, .. } = stmt.kind() {
            if name == array {
                record(index, counter, checked);
            }
        }
        for expr in statement_expressions(stmt) {
            collect_in_expression(expr, array, counter, checked);
        }
        for nested in nested_bodies(stmt) {
            collect_indexes(nested, array, counter, checked);
        }
        for (nested, _) in expression_bodies(stmt) {
            collect_indexes(&nested, array, counter, checked);
        }
    }
}

fn collect_in_expression(expr: &Expr, array: &str, counter: &str, checked: &mut CheckedIndexes) {
    if let ExprKind::IndexAccess { object, index } = expr.kind() {
        if matches!(object.kind(), ExprKind::Ident(name) if name == array) {
            record(index, counter, checked);
        }
    }
    for child in child_expressions(expr) {
        collect_in_expression(child, array, counter, checked);
    }
}

fn record(index: &Expr, counter: &str, checked: &mut CheckedIndexes) {
    if matches!(index.kind(), ExprKind::Ident(name) if name == counter) && !index.span.is_dummy() {
        checked.spans.insert(index.span);
    }
}

/// The expressions a statement carries directly. Blocks hanging off it are
/// reached through `nested_bodies`/`expression_bodies` instead.
fn statement_expressions(stmt: &Stmt) -> Vec<&Expr> {
    match stmt.kind() {
        StmtKind::VarDecl { value, .. } | StmtKind::Return(value) | StmtKind::Break(value) => {
            value.iter().collect()
        }
        StmtKind::Assign { value, .. }
        | StmtKind::Throw(value)
        | StmtKind::Expr(value)
        | StmtKind::ArrayDestructure { value, .. }
        | StmtKind::ObjectDestructure { value, .. } => vec![value],
        StmtKind::IndexAssign { index, value, .. } => vec![index, value],
        StmtKind::FieldAssign { object, value, .. } => vec![object, value],
        StmtKind::While { cond, .. } | StmtKind::DoWhile { cond, .. } => vec![cond],
        StmtKind::For {
            init, cond, update, ..
        } => {
            let mut expressions = vec![cond];
            expressions.extend(statement_expressions(init));
            expressions.extend(statement_expressions(update));
            expressions
        }
        StmtKind::ForOf { iterable, .. } => vec![iterable],
        StmtKind::ForIn { object, .. } => vec![object],
        StmtKind::Switch { expr, cases, .. } => {
            let mut expressions = vec![expr];
            expressions.extend(cases.iter().map(|case| &case.value));
            expressions
        }
        StmtKind::Match { expr, arms, .. } => {
            let mut expressions = vec![expr];
            expressions.extend(arms.iter().filter_map(|arm| arm.guard.as_ref()));
            expressions
        }
        StmtKind::TryCatch { .. } | StmtKind::Defer { .. } | StmtKind::Continue => Vec::new(),
    }
}

#[cfg(test)]
#[path = "../tests/unit/bounds_check.rs"]
mod tests;
