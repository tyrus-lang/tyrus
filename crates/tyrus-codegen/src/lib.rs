//! LLVM code generation for tyrus.
//!
//! The public facade owns the shared code-generation state. Implementation
//! details are grouped by backend responsibility in sibling modules.

use inkwell::attributes::{Attribute, AttributeLoc};
use inkwell::basic_block::BasicBlock;
use inkwell::builder::Builder;
use inkwell::context::Context;
use inkwell::intrinsics::Intrinsic;
use inkwell::module::Module;
use inkwell::passes::PassBuilderOptions;
use inkwell::targets::{CodeModel, RelocMode, Target, TargetMachine};
use inkwell::types::{
    BasicMetadataTypeEnum, BasicType, BasicTypeEnum, FloatType, FunctionType, IntType, PointerType,
    StructType,
};
use inkwell::values::{
    AsValueRef, BasicMetadataValueEnum, BasicValueEnum, FloatValue, FunctionValue, GlobalValue,
    IntValue, PointerValue, StructValue,
};
use inkwell::IntPredicate;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use tyrus_core::ast::*;
use tyrus_core::env::EnvSchema;

/// Compilation target for the Tyrus compiler.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompileTarget {
    /// Compile for the host platform (default).
    Native,
    /// Compile to WebAssembly (wasm32-unknown-unknown).
    Wasm,
}

impl CompileTarget {
    /// LLVM target triple for this compilation target.
    pub fn triple(self) -> &'static str {
        match self {
            CompileTarget::Native => "", // empty = host default
            CompileTarget::Wasm => "wasm32-unknown-unknown",
        }
    }
}

#[path = "algorithm/algorithm.rs"]
mod algorithm;
#[path = "arrays/arrays.rs"]
mod arrays;
#[path = "cli/cli.rs"]
mod cli;
#[path = "core/core.rs"]
mod core;
#[path = "crypto/crypto.rs"]
mod crypto;
#[path = "encoding/encoding.rs"]
mod encoding;
#[path = "env/env.rs"]
mod env;
#[path = "expressions/expressions.rs"]
mod expressions;
#[path = "filesystem/filesystem.rs"]
mod filesystem;
#[path = "functional_arrays/functional_arrays.rs"]
mod functional_arrays;
#[path = "helpers/helpers.rs"]
mod helpers;
#[path = "http/http.rs"]
mod http;
#[path = "maps/maps.rs"]
mod maps;
#[path = "memory/memory.rs"]
mod memory;
#[path = "methods/methods.rs"]
mod methods;
#[path = "process/process.rs"]
mod process;
#[path = "repl_session/repl_session.rs"]
mod repl_session;
#[path = "statements/statements.rs"]
mod statements;
use statements::{AsyncRejection, ThrownValue};
#[path = "string_repr/string_repr.rs"]
mod string_repr;
#[path = "strings/strings.rs"]
mod strings;
#[path = "test/test.rs"]
mod test;
#[path = "validators/validators.rs"]
mod validators;

use helpers::{
    closure_captures, const_float_literal, field_storage_type, infer_codegen_generics,
    is_float_type, is_functional_array_method, is_integer_type, is_unsigned_int_type, mangle_type,
    native_collection_handle, numeric_constant_type, substitute_type, transparent_codegen_type,
};

/// How to release something the current scope owns.
///
/// Ownership used to be a plain "this scope owns it" flag, and the release
/// worked the rest out from the value's *type*. That is enough while every
/// allocable thing inside a value is an allocation, and wrong as soon as one is
/// not: `["a", "b"]` allocates its buffer but not its elements, so a release
/// driven by the type alone either frees static strings (corruption) or frees
/// nothing and leaks the buffer.
///
/// Recording the plan at the point ownership is *taken*, where what was
/// allocated is still known, is what lets the two be told apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ReleasePlan {
    /// Release everything the type says is allocable. What ownership has always
    /// meant, and still correct whenever every part came from an allocation.
    Deep,
    /// Release an array's buffer and leave its elements alone, for a literal
    /// whose elements are static.
    Buffer,
    /// Free this pointer, and nothing reachable through it.
    ///
    /// Distinct from `Deep` on a string, which routes through the drop glue.
    /// A field released by its aggregate has already been accounted for, and
    /// sending it through the glue frees it a second time.
    Value,
    /// Release only the listed fields, each under its own plan.
    ///
    /// What lets an aggregate be claimed when its parts disagree. The release
    /// used to free an object's string fields as a group, so an object mixing
    /// an allocated and a static string could not be claimed at all without
    /// freeing the static one, it was left to leak. Naming the fields makes
    /// the mixed case expressible, and reaches fields the group rule never
    /// looked at, such as an array held by an object.
    Fields(Vec<(usize, ReleasePlan)>),
    /// Release an array's buffer, plus the elements at the listed buffer
    /// offsets (each freed `Deep` under the array's own element type).
    ///
    /// `Fields` cannot express this: it reaches into an aggregate by
    /// `extract_value` on a fixed struct index, while an array element lives
    /// at a runtime `gep` offset into a malloc'd buffer. A literal mixing
    /// static and freshly-allocated elements (`["a", b.toUpperCase(), "c"]`)
    /// needed the same "name the parts that disagree" idea `Fields` gave
    /// objects, applied to buffer offsets instead of struct fields, without
    /// it, this shape could only be claimed all-or-nothing, and a mix left
    /// both the buffer and every owned element to leak.
    ArrayElements(Vec<usize>),
    /// Release an `Optional` box: free what the boxed value owns under the
    /// given inner plan, then free the box pointer itself.
    ///
    /// `emit_optional_box` never registers its own release, its result is
    /// used inside conditional branches a caller further merges into a phi
    /// in some call sites, and a pre-merge registration does not dominate a
    /// post-merge free. Boxing a value that *itself* already carries its own
    /// pending registration (an object literal with an owned optional field,
    /// coerced into `T?`) left that inner registration on the pre-box value,
    /// a different SSA value than the box pointer everything downstream
    /// actually holds. Nothing ever matched it by identity to forget or
    /// transfer it, so it survived as an orphaned pending entry, eventually
    /// swept by an unrelated later statement's cleanup, which crashed the
    /// LLVM verifier ("does not dominate all uses") when that statement
    /// happened to sit in a sibling branch, and silently reused already-freed
    /// memory (wrong output, not caught by valgrind) when it did not. `Box`
    /// re-registers the inner plan against the box's own pointer instead, so
    /// the existing identity-based forget/transfer machinery reaches it.
    Box(Box<ReleasePlan>),
}

pub struct Codegen<'ctx> {
    context: &'ctx Context,
    module: Module<'ctx>,
    builder: Builder<'ctx>,
    /// Variable name to stack slot.
    vars: Vec<HashMap<String, (PointerValue<'ctx>, Type)>>,
    /// Track concrete value type for variables with union declared types.
    /// Parallel to `vars`, same scope stack, same variable names.
    var_concrete_types: Vec<HashMap<String, Type>>,
    /// Variables known to be non-zero from validator facts in the current scope.
    non_zero_vars: Vec<HashSet<String>>,
    /// Field paths an enclosing condition proved present, mirroring `vars`.
    ///
    /// Narrowing a binding replaces the type recorded for its name, which a
    /// path has none of: `request.query.name` is not a name the scope holds.
    /// The checker records the same paths, and the two must agree, a read the
    /// checker types as the payload has to be emitted as the payload.
    narrowed_paths: Vec<HashSet<String>>,
    /// Heap closure environments owned by bindings in each lexical scope.
    owned_closure_vars: Vec<HashSet<String>>,
    /// Typed environment destructors for closures with recursively-owned captures.
    owned_closure_drop_fns: Vec<HashMap<String, FunctionValue<'ctx>>>,
    /// Synchronous locals that own a native allocation, and how to release each.
    owned_native_vars: Vec<HashMap<String, ReleasePlan>>,
    /// Native temporaries awaiting transfer or end-of-expression cleanup.
    /// The type a `for` counter should be declared with, parked here by
    /// [`Codegen::emit_for`] for the initializer that is about to be emitted.
    /// Mirrors `TypeChecker::for_index_hint`, which documents the rule.
    for_index_hint: Option<Type>,
    pending_owned_native_results: Vec<(BasicValueEnum<'ctx>, Type, ReleasePlan)>,
    /// The iterable arrays of the `for...of` loops currently being emitted,
    /// outermost first.
    ///
    /// A `for...of` over an owned native result releases that array in the
    /// loop's exit block, which `break` reaches and `return` does not, the
    /// return path jumps straight out of the function. The array cannot simply
    /// stay in `pending_owned_native_results` instead: the per-statement sweep
    /// inside the loop body would free it on the first iteration, while the
    /// loop is still reading from it. So it is parked here, invisible to that
    /// sweep, and every `return` nested inside the loop releases it on its way
    /// out. Entries stay after being emitted, because each `return` sits in its
    /// own block and the exit block still needs its own release.
    for_of_iterable_cleanups: Vec<(BasicValueEnum<'ctx>, Type, ReleasePlan)>,
    /// One global per distinct literal text, so two separately written literals
    /// of the same text share an address. See `const_string_named`.
    interned_strings: std::cell::RefCell<HashMap<String, inkwell::values::GlobalValue<'ctx>>>,
    /// Stack of pending-list ranges protected by a statement that owns them.
    /// `discard_owned_native_result` normally drains the whole pending list;
    /// a `for...of` whose iterable is an owned native result (a direct
    /// `for (const x of g.nodes())`) pushes `(start, guard)` here, the list
    /// length before and after evaluating the iterable, so that
    /// expression-statements inside the loop body only drain the entries they
    /// created themselves, leaving the iterable's array alive until the
    /// loop's exit block releases that `start..guard` range exactly once.
    /// `return` clears the stack so a return out of the loop releases the
    /// iterable instead of leaking it. `discard_owned_native_result` uses the
    /// top `guard` as the split point, and an empty stack keeps the ordinary
    /// "drain everything" behaviour.
    pending_owned_native_guard: Vec<(usize, usize)>,
    /// A call result from a function in `fn_conditionally_owned_returns`,
    /// awaiting transfer to a binding, alongside the runtime bit, loaded from
    /// `tyrus.return.owned` right after the call, saying whether the callee
    /// actually allocated it. Parallel to `pending_owned_native_results`,
    /// which always releases unconditionally: this releases only when the bit
    /// says so, decided at run time rather than compile time.
    pending_conditionally_owned_results: Vec<(BasicValueEnum<'ctx>, Type, IntValue<'ctx>)>,
    /// Synchronous locals bound from a conditionally-owned call result, with
    /// the bit that decides whether scope exit may release them. Parallel to
    /// `owned_native_vars`.
    conditionally_owned_vars: Vec<HashMap<String, IntValue<'ctx>>>,
    /// A mutable (`let`) synchronous `string` local's ownership bit, a
    /// stack slot holding an `i1`, mirroring the async `string_ownership`
    /// mechanism but for ordinary functions. `owned_native_vars`'s plan is
    /// decided once, at the single point in the AST where a binding is
    /// declared or assigned; a plain `Assign` inside a loop compiles to that
    /// same point exactly once, so a static plan cannot tell "owned, because
    /// a *previous runtime iteration* of this very store put something
    /// there" from "not owned, because the declaration's literal never
    /// was", the two look identical at compile time. Reading the bit at
    /// run time, and rewriting it on every reassignment, is what makes the
    /// release decision follow the value actually there instead of the
    /// state of compilation. A name tracked here is never also entered into
    /// `owned_native_vars`: the two are mutually exclusive per binding.
    mutable_string_ownership: Vec<HashMap<String, PointerValue<'ctx>>>,
    /// A synchronous `string[]` local's ownership *mode*, a stack slot holding
    /// an `i8`, the array sibling of `mutable_string_ownership` and the
    /// synchronous mirror of the async frame's tracked string-array mode.
    ///
    /// `1` means the elements are static (a literal of `.rodata` pointers) and
    /// only the buffer may be freed; `2` means every element is its own
    /// allocation, so the whole array is released through
    /// `tyrus_array_drop_string_contents`. A static `ReleasePlan` cannot answer
    /// this, for the same reason it cannot answer the mutable-string question
    /// above: `parts.push(x)` inside an `if` compiles to one point in the AST
    /// but only sometimes runs, so "were the elements replaced by clones?" is a
    /// property of the execution, not of the compilation. Freeing on the wrong
    /// answer is not a leak but a crash, `free` on a `.rodata` pointer, which
    /// is why the mode is read back at run time instead of assumed.
    ///
    /// Mode `1` is what keeps a purely static array allocation-free: it is
    /// promoted to `2` only when something actually mutates the array, and the
    /// promotion clones the existing elements exactly once
    /// (`normalize_string_array_for_mutation`). A name tracked here is never
    /// also entered into `owned_native_vars`: the two are mutually exclusive
    /// per binding.
    string_array_ownership: Vec<HashMap<String, PointerValue<'ctx>>>,
    /// Destructor emitted together with the most recent closure expression.
    pending_closure_drop_fn: Option<FunctionValue<'ctx>>,
    /// True while emitting the body of a runnable test callback. Assertions in
    /// that body report their failures to the test runner and execution
    /// continues, so one test can show every failed assertion.
    capture_test_assertions: bool,
    /// The array declarations whose buffers never leave their scope, from
    /// `tyrus_core::escape_analysis`.
    contained_arrays: tyrus_core::escape_analysis::ContainedArrays,
    /// How many leading parameters of the async function being emitted are the
    /// captures of a closure rather than declared parameters.
    ///
    /// An async closure is lowered as an async function whose parameter list is
    /// `captures ++ declared`, and its captures are owned by the closure's
    /// environment, which has a drop function of its own. The frame must
    /// therefore *borrow* them: releasing them again when the frame is dropped
    /// frees a reference nobody took.
    async_capture_param_count: usize,
    /// Top-level `const` arrays whose buffer is emitted into read-only memory.
    constant_global_arrays: tyrus_core::escape_analysis::ConstantGlobalArrays,
    /// The index expressions a surrounding loop already proved are in range,
    /// from `tyrus_core::bounds_check`. Those skip the bounds check the
    /// emitter would otherwise write around every element access.
    checked_indexes: tyrus_core::bounds_check::CheckedIndexes,
    /// The closure declarations whose value never leaves the function that
    /// declared it, from `tyrus_core::escape_analysis`. Those may capture by
    /// reference; everything else keeps the by-value environment.
    confined_closures: tyrus_core::escape_analysis::ConfinedClosures,
    /// Set just before emitting the initializer of a confined closure
    /// declaration, and read by the arrow-function emitter that follows.
    ///
    /// Same arrangement as `stack_array_pending` above, and for the same
    /// reason: the emitter is reached from several places and none of them
    /// knows which declaration it is initializing.
    confined_closure_pending: bool,
    /// What the closure emitter actually built, as opposed to what it was asked
    /// to build: `true` when the environment is a stack `alloca` of pointers
    /// rather than a reference-counted heap struct.
    ///
    /// The declaration reads this to decide whether the binding owns anything,
    /// and the two questions are not the same, the same distinction, and the
    /// same hazard, as `array_literal_on_stack` above. Releasing a stack
    /// environment would decrement whatever the first captured pointer happens
    /// to be and then hand a stack address to `free`.
    closure_env_on_stack: bool,
    /// Set just before emitting the initializer of a contained declaration, and
    /// taken by the array literal that follows.
    ///
    /// The literal emitter is reached from four places and none of them knows
    /// which declaration it is initializing, so the answer travels this way
    /// rather than through four signatures, the same arrangement
    /// `pending_closure_drop_fn` above already uses.
    stack_array_pending: bool,
    /// What the array literal just emitted actually did, as opposed to what it
    /// was asked to do. The declaration reads this to decide whether to claim
    /// the buffer, and the two questions are not the same: the literal refuses
    /// the stack for shapes the analysis never sees, and a declaration that
    /// skipped the claim for a buffer that ended up on the heap would leak it.
    array_literal_on_stack: bool,
    /// Declared functions.
    fns: HashMap<String, FunctionValue<'ctx>>,
    fn_signatures: HashMap<String, (Vec<Type>, Type)>,
    extension_methods: Vec<ExtensionMethod>,
    behavior_targets: HashMap<String, Vec<Type>>,
    /// Functions that hand the caller a container it must release, rather than
    /// a handle someone else still owns. See `returns_owned_container`.
    fn_owned_returns: HashSet<String>,
    /// Functions whose `return`s are a genuine mix of allocated and borrowed,
    /// disjoint from `fn_owned_returns`. The caller cannot tell which ran, so
    /// the callee tells it through the `tyrus.return.owned` TLS bit.
    fn_conditionally_owned_returns: HashSet<String>,
    /// Types each function declares with `throws`. Only `assertThrows` needs
    /// it, to know which type its generated `catch` must bind.
    fn_throws: HashMap<String, Vec<Type>>,
    /// One frame per function being emitted: what it declares it throws, and
    /// the `catch` type of every `try` open around the current position. A
    /// `throw` builds its value as the type it will be caught as.
    throw_frames: Vec<crate::statements::ThrowFrame>,
    /// Interfaces of this program that extend `Error`, which a `catch (error)`
    /// takes with their `message` and `code`.
    error_subtypes: std::collections::HashSet<String>,
    /// For each `catch (error)` whose body is being emitted, where the type tag
    /// and the whole value of an `Error` subtype were kept, so `error is S`
    /// can answer and narrow.
    catch_error_subtypes: Vec<crate::statements::ErrorSubtypeStorage<'ctx>>,
    /// Counter making each `assertThrows` call site's generated bindings
    /// unique within a function.
    next_assert_throws_id: usize,
    async_functions: HashSet<String>,
    fn_param_metadata: HashMap<String, Vec<Param>>,
    generic_fns: HashMap<String, GenericFunctionDefinition>,
    generic_specializations: HashMap<String, FunctionValue<'ctx>>,
    type_substitutions: Vec<HashMap<String, Type>>,
    return_types: Vec<Type>,
    /// Result Promise for the currently emitted async poll function.
    async_results: Vec<PointerValue<'ctx>>,
    /// Nesting depth of `await`-free statements currently being emitted inside
    /// an async function.
    ///
    /// Inside an async function `record_owned_native_result` is otherwise a
    /// no-op, because a value *moved* into the heap frame must not also be
    /// freed at its source. The cost of that blanket rule was that an owned
    /// temporary which never becomes a binding, `(base + "x").length`,
    /// `take(a + b)`, `(maybe ?? "").length`, had nobody to release it, and
    /// leaked once per evaluation. A statement with no `await` anywhere in it,
    /// including its nested blocks, is emitted as straight-line code within a
    /// single state-machine block, so the statement-end sweep dominates every
    /// value the statement produced and the ordinary synchronous bookkeeping
    /// applies unchanged. A statement that does suspend keeps the blanket rule.
    async_temporaries_tracked: usize,
    /// Heap-frame slots reserved for locals that cross an async suspension.
    async_frame_slots: Vec<HashMap<String, (PointerValue<'ctx>, Type)>>,
    /// Ownership bits paired with mutable string locals stored in async frames.
    async_frame_string_ownership: Vec<HashMap<String, PointerValue<'ctx>>>,
    /// Mutable Copy-element arrays whose frame-owned buffer must be replaced safely.
    async_frame_tracked_copy_arrays: Vec<HashSet<String>>,
    /// Cleanup modes paired with mutable string-array locals in async frames.
    async_frame_string_array_ownership: Vec<HashMap<String, PointerValue<'ctx>>>,
    /// Immutable recursively-owned locals whose frame slot uses generated clone/drop glue.
    async_frame_owned_values: Vec<HashSet<String>>,
    /// Initialization bits guarding recursive drop glue for owned frame locals.
    async_frame_owned_initialization: Vec<HashMap<String, PointerValue<'ctx>>>,
    /// Storage strategy for each local persisted in the active async frame.
    async_frame_local_storage: Vec<HashMap<String, core::AsyncLocalStorage>>,
    /// Await expressions replaced by resumed payload slots while emitting a continuation.
    async_await_values: Vec<HashMap<tyrus_core::span::Span, (PointerValue<'ctx>, Type)>>,
    /// Types of the parameters and locals of an async body, resolved before any of
    /// them has a slot. The suspension scan runs ahead of emission, so `load_var`
    /// still answers `None` for a local the body declares later on; without these
    /// types an `await` on such a local would not be recognized as a suspension.
    async_prescan_types: HashMap<String, Type>,
    type_aliases: HashMap<String, Type>,
    /// Interface fields in **storage order**, the order the LLVM struct type is
    /// built from, and therefore the order every positional field access has to
    /// agree with. For a user-declared interface this is not the order the
    /// source wrote: fields are sorted widest-alignment-first so the padding
    /// between them collapses. Anything that computes a field's index reads it
    /// from here and is correct by construction; anything that presents fields
    /// to a human reads `declared_interfaces` instead.
    interfaces: HashMap<String, Vec<Field>>,
    /// The same fields in the order the source declared them, for the paths
    /// where that order is itself the contract, rendering a struct, and the
    /// order validation issues are raised in. Holds only user-declared
    /// interfaces; a name missing from here is stored exactly as declared.
    declared_interfaces: HashMap<String, Vec<Field>>,
    /// Interfaces whose field order is an ABI contract with the runtime, and so
    /// must never be permuted. Captured from whatever `Codegen::new` seeded
    /// before any user interface is registered, which is exactly the native
    /// set, a gate that cannot fall out of date as native modules are added.
    native_layout_interfaces: HashSet<String>,
    /// Resolved enums, keyed by name, for member lowering and repr resolution.
    enums: HashMap<String, ResolvedEnum>,
    /// Monotonic suffix for anonymous function symbols.
    arrow_fn_count: usize,
    /// Depth of optional-chain lowering currently open.
    ///
    /// A `?.` call is emitted inside a conditional branch, while a scope's
    /// cleanup runs after the branches rejoin. Recording ownership there
    /// produced LLVM IR where the value did not dominate its own release, so
    /// ownership is not tracked inside a chain: the value is left to leak
    /// rather than emitting invalid code or freeing on a path that never ran.
    optional_chain_depth: usize,
    /// Where emission into `main` left off, which is not the last block appended
    /// to it: a validated top-level declaration appends its failure block after
    /// the block that carries on.
    main_block: Option<BasicBlock<'ctx>>,
    /// Loop nest stack: (continue_bb, break_bb)
    /// Continue block, break block, and the scope depth outside the loop body.
    /// A `continue` unwinds to that depth, which a nested `switch` inside the
    /// loop would otherwise obscure, `break_targets` tracks the innermost
    /// construct accepting `break`, and that is not always the loop.
    loop_stack: Vec<(BasicBlock<'ctx>, BasicBlock<'ctx>, usize)>,
    /// Innermost construct that accepts `break` (`loop` or `switch`).
    break_targets: Vec<BreakTarget<'ctx>>,
    deferred_scopes: Vec<Vec<DeferredFinalizer>>,
    finally_scopes: Vec<FinallyScope>,
    async_finally_completion_scopes: Vec<AsyncFinallyCompletionScope<'ctx>>,
    async_catch_cleanup_scopes: Vec<AsyncCatchCleanupScope<'ctx>>,
    /// Active TLS catch contexts that must be restored before an early return
    /// leaves the stack allocation that owns them.
    catch_context_restores: Vec<(PointerValue<'ctx>, PointerValue<'ctx>, usize)>,
    /// The binding type of each active `catch`, pushed and popped in lockstep
    /// with `catch_context_restores`. A `throw` consults the innermost one to
    /// store its value in the representation that `catch` reads.
    catch_binding_types: Vec<Type>,
    /// The `try` regions of each async poll being emitted whose synchronous
    /// stretches reach their `catch` through the guarded poll wrapper.
    async_throw_regions: Vec<core::throw_regions::AsyncThrowRegions<'ctx>>,
    /// A live `catch` binding's name and the slot holding whether its value is
    /// an allocation, for a `string` catch type only. Consulted when that exact
    /// binding is rethrown, so the runtime bit a `throw` set travels through a
    /// rethrow instead of being recomputed, recomputing it statically would
    /// always answer "not owned", since a catch binding is never registered as
    /// a scope-owned local.
    catch_error_owned_slots: Vec<(String, PointerValue<'ctx>)>,
    /// The synchronous `catch` bindings that may own their value, innermost
    /// last, for the exits that must release it (see `CatchBindingRelease`).
    catch_binding_releases: Vec<statements::CatchBindingRelease<'ctx>>,
    validation_cleanup_scopes: Vec<ValidationCleanupScope<'ctx>>,
    /// Startup work for the env schema (init + per-variable validation).
    /// `take`n by the first `main` block, so it is emitted exactly once.
    env_startup: Option<EnvStartup>,
    /// `runtime.workerThreads` from the project configuration, baked into the
    /// program as a call at the start of `main`. `take`n alongside the env
    /// startup, so it is emitted exactly once.
    worker_threads: Option<u32>,
    development_https: bool,
    /// Declared type of each env variable, for `process.env.<NAME>` lowering.
    env_var_types: HashMap<String, Type>,
    env_validation_mode: bool,
    /// Logical field/index path while nested values are emitted.
    validation_target_path: Vec<String>,
    /// How deep inside a validated construction the emission is. Only the
    /// outermost one opens and closes the issue collection: a nested object
    /// literal contributes its issues to the operation that contains it instead
    /// of throwing on its own, which is what makes an object report every field
    /// that failed and not just the first nested one.
    validation_depth: usize,
    /// Pipeline topic values. The innermost value is used by `%`.
    topic_values: Vec<(BasicValueEnum<'ctx>, Type)>,
    /// Compilation target (native or wasm32). Controls `usize_type()` and
    /// pointer-sized integer widths in generated layouts.
    target: CompileTarget,
}

#[derive(Clone)]
struct ExtensionMethod {
    owner: String,
    target: Type,
    name: String,
    symbol: String,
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

#[derive(Clone)]
struct BreakTarget<'ctx> {
    block: BasicBlock<'ctx>,
    finally_depth: usize,
    validation_depth: usize,
    /// Scopes live when the target was pushed. A `break` releases everything
    /// owned by the scopes it jumps out of, down to this depth and no further:
    /// the loop's own bindings, a `for` counter among them, outlive the jump.
    scope_depth: usize,
    /// Where a `break value` stores its payload before leaving the loop, set
    /// only by `loop` expressions. A plain `loop`/`while`/`for`/`switch`
    /// target carries `None`.
    value_slot: Option<(PointerValue<'ctx>, Type)>,
}

#[derive(Clone)]
struct FinallyScope {
    body: Vec<Stmt>,
    catches_throw: bool,
    loop_depth: usize,
}

#[derive(Clone)]
struct DeferredFinalizer {
    kind: DeferKind,
    body: Vec<Stmt>,
}

#[derive(Clone)]
struct AsyncFinallyCompletionScope<'ctx> {
    mode_slot: PointerValue<'ctx>,
    return_slot: Option<(PointerValue<'ctx>, Type)>,
    return_storage: Option<String>,
    entry: BasicBlock<'ctx>,
    throw_entry: Option<BasicBlock<'ctx>>,
    throw_storage: String,
    break_target: Option<BreakTarget<'ctx>>,
    continue_target: Option<(BasicBlock<'ctx>, usize)>,
    throw_slot: PointerValue<'ctx>,
    intercept_throw: bool,
}

#[derive(Clone)]
struct AsyncCatchCleanupScope<'ctx> {
    slot: PointerValue<'ctx>,
    ty: Type,
    binding: String,
    storage_name: String,
    break_depth: usize,
    loop_depth: usize,
    transferred: bool,
}

#[derive(Clone, Copy)]
struct ValidationCleanupScope<'ctx> {
    error_slot: PointerValue<'ctx>,
    loop_depth: usize,
    transferred: bool,
}

struct EnvStartup {
    init: EnvInit,
    vars: Vec<EnvStartupVar>,
}

enum EnvInit {
    /// The `security.envFile` path, resolved by the binary relative to its
    /// working directory.
    File { path: String },
    /// Sealed env startup resolves `.env.sealed` next to the current binary and
    /// loads the project-specific private key from the OS config directory.
    Sealed {
        project_name: String,
        fingerprint: String,
    },
}

struct EnvStartupVar {
    name: String,
    ty: Type,
    message: Option<String>,
    decorators: Vec<ValidatorDecorator>,
}

pub struct SealedEnvMetadata {
    pub project_name: String,
    pub fingerprint: String,
}

#[derive(Clone)]
struct GenericFunctionDefinition {
    type_params: Vec<TypeParam>,
    params: Vec<Param>,
    ret_type: Type,
    body: Vec<Stmt>,
}

/// Compiles a checked tyrus program to LLVM IR.
pub fn compile(
    program: &Program,
    project_name: &str,
    output_path: &str,
    optimize: bool,
) -> Result<(), String> {
    compile_with_env(program, project_name, output_path, optimize, None)
}

/// Compiles a checked tyrus program to LLVM IR with an env schema: the
/// generated `main` loads the env file, validates every declared variable, and
/// `process.env.<NAME>` accesses lower to typed runtime getters.
pub fn compile_with_env(
    program: &Program,
    project_name: &str,
    output_path: &str,
    optimize: bool,
    env_schema: Option<&EnvSchema>,
) -> Result<(), String> {
    compile_with_env_options(
        program,
        project_name,
        output_path,
        optimize,
        env_schema,
        None,
    )
}

pub fn compile_with_env_options(
    program: &Program,
    project_name: &str,
    output_path: &str,
    optimize: bool,
    env_schema: Option<&EnvSchema>,
    sealed_env: Option<&SealedEnvMetadata>,
) -> Result<(), String> {
    compile_with_env_options_and_target(
        program,
        project_name,
        output_path,
        optimize,
        env_schema,
        sealed_env,
        CompileTarget::Native,
    )
}

pub fn compile_with_env_options_and_target(
    program: &Program,
    project_name: &str,
    output_path: &str,
    optimize: bool,
    env_schema: Option<&EnvSchema>,
    sealed_env: Option<&SealedEnvMetadata>,
    target: CompileTarget,
) -> Result<(), String> {
    compile_with_runtime_options(
        program,
        project_name,
        output_path,
        optimize,
        env_schema,
        sealed_env,
        target,
        None,
        false,
    )
}

/// Compile a program, baking the project's asynchronous runtime settings in.
///
/// `worker_threads` is `runtime.workerThreads`; `None` leaves the program on
/// the runtime's own default of one worker per logical CPU.
#[allow(clippy::too_many_arguments)]
pub fn compile_with_runtime_options(
    program: &Program,
    project_name: &str,
    output_path: &str,
    optimize: bool,
    env_schema: Option<&EnvSchema>,
    sealed_env: Option<&SealedEnvMetadata>,
    target: CompileTarget,
    worker_threads: Option<u32>,
    development_https: bool,
) -> Result<(), String> {
    let context = Context::create();
    let mut codegen = Codegen::new(&context, project_name, optimize, target);
    if let Some(threads) = worker_threads {
        codegen.set_worker_threads(threads);
    }
    if development_https {
        codegen.set_development_https();
    }
    if let Some(schema) = env_schema {
        if let Some(sealed) = sealed_env {
            codegen.set_sealed_env_schema(schema, sealed);
        } else {
            codegen.set_env_schema(schema);
        }
    }
    codegen.compile(program, output_path)
}

/// JIT-compile and run a program in-process. Returns captured stdout.
/// This is the entry point for the REPL's JIT mode.
pub fn jit_run(program: &Program, project_name: &str) -> Result<String, String> {
    let context = Context::create();
    let codegen = Codegen::new(&context, project_name, false, CompileTarget::Native);
    codegen.jit_and_run(program)
}

/// Persistent in-process JIT engine used by the REPL across evaluations.
pub use repl_session::ReplJitSession;

#[cfg(test)]
#[path = "../tests/unit/codegen.rs"]
mod tests;
