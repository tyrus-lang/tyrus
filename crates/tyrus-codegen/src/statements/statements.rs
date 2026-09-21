//! Statement, loop, assignment, and conditional emission.

use super::*;
use tyrus_core::ast::{Expr, ExprKind, OnFail, OnFailHandler, Stmt, StmtKind};
use tyrus_core::type_checker::TupleSequence;

/// What an uncaught throw is able to say about the value leaving the program.
/// A string prints itself, a `ValidationError` can describe the rule it broke,
/// and a native module error names its stable code and message; anything else
/// has no message to offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ThrownValue {
    Str,
    Validation,
    /// A `<Module>Error` held by value as `{ code: string, message: string }`,
    /// named by the interface it was thrown as.
    Coded(&'static str),
    /// The built-in `Error`, held by value with its `message` first.
    ErrorMessage,
    Other,
}

/// The native module errors held by value as `{ code: string, message: string }`,
/// so an uncaught one can print both instead of `<error>`.
pub(super) fn native_coded_error(name: &str) -> Option<&'static str> {
    Some(match name {
        "AlgorithmError" => "AlgorithmError",
        "EncodingError" => "EncodingError",
        "FsError" => "FsError",
        "MemoryError" => "MemoryError",
        "OsError" => "OsError",
        "TemporalError" => "TemporalError",
        "ZipError" => "ZipError",
        _ => return None,
    })
}

/// A live `catch` binding whose value may be an allocation the handler owns,
/// with what releasing it needs wherever control leaves the handler.
#[derive(Debug, Clone)]
pub(super) struct CatchBindingRelease<'ctx> {
    /// The function the handler is emitted in. A closure written inside the
    /// handler is a different function, and its exits must not release it.
    function: FunctionValue<'ctx>,
    name: String,
    owned_slot: PointerValue<'ctx>,
    error_slot: PointerValue<'ctx>,
    catch_type: Type,
}

/// Where a `catch (error)` kept what the projection to `Error` drops: the type
/// tag of the value that arrived and, for each `Error` subtype, a slot the
/// whole value is written to when it is that subtype.
#[derive(Clone)]
pub(crate) struct ErrorSubtypeStorage<'ctx> {
    pub(crate) binding: String,
    pub(crate) tag_slot: PointerValue<'ctx>,
    pub(crate) slots: Vec<(String, PointerValue<'ctx>)>,
    /// The scope depth the storage was made at; `pop_scope` drops it when
    /// that scope closes, so a later `catch` never reads another's slots.
    pub(crate) scope_depth: usize,
    /// The function whose entry block holds the slots.
    pub(crate) function: FunctionValue<'ctx>,
}

/// What a `throw` needs to know about the function it is in.
pub(crate) struct ThrowFrame {
    /// The types the function declares with `throws`.
    pub(crate) throws: Vec<Type>,
    /// The `catch` type of each `try` open around the current position,
    /// innermost last.
    pub(crate) catches: Vec<Type>,
}

/// The identity of a thrown value's type, compared by a `catch` to decide
/// whether it handles what reached it.
///
/// FNV-1a over the resolved type's spelling: computed during compilation, so
/// the error path does no allocation and no string comparison, and the throw
/// and the catch agree because both resolve the type the same way.
pub(crate) fn thrown_type_tag_of(spelling: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in spelling.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// The first two spellings in `spellings` whose tags are equal. Two types of one
/// program with the same tag would be taken for each other by a `catch`, so a
/// collision stops the build instead.
pub(crate) fn first_thrown_tag_collision<'a>(
    spellings: impl IntoIterator<Item = &'a str>,
    tag: impl Fn(&str) -> u64,
) -> Option<(String, String)> {
    let mut seen = std::collections::HashMap::new();
    for spelling in spellings {
        if let Some(previous) = seen.insert(tag(spelling), spelling) {
            if previous != spelling {
                return Some((previous.to_string(), spelling.to_string()));
            }
        }
    }
    None
}

/// How an uncaught throw inside an `async` function rejects its Promise.
///
/// `Message` carries only text, which is all a thrown `string` or `Error`
/// has. `Structured` names where the thrown value keeps its `code` and
/// `message`, so the rejection carries both: a caller awaiting the Promise
/// then binds a `code`/`message` error to its `catch` as that type, instead of
/// finding a rejection with no code and treating the throw as uncaught.
#[derive(Debug, Clone, Copy)]
pub(super) enum AsyncRejection<'ctx> {
    Message(BasicValueEnum<'ctx>),
    Structured { code_index: u32, message_index: u32 },
}

#[derive(Debug, Clone)]
struct DiscriminantNarrowing {
    name: String,
    field: String,
    literal: Expr,
    matches_in_then: bool,
}

#[path = "control_flow/control_flow.rs"]
mod control_flow;
#[path = "errors/errors.rs"]
mod errors;

impl<'ctx> Codegen<'ctx> {
    /// Emits one statement, marking it as a place where owned temporaries can
    /// be tracked when it cannot suspend.
    ///
    /// See `async_temporaries_tracked`: inside an async function the ordinary
    /// pending-result bookkeeping is switched off, because a value moved into
    /// the heap frame must not also be freed at its source. That rule is only
    /// needed for a statement whose emission is split across state-machine
    /// blocks by an `await`. A statement with no `await` anywhere in it, its
    /// own expressions and every nested block, becomes straight-line code in
    /// one block, so the statement-end sweep dominates whatever the statement
    /// allocated, and the synchronous rules are both sound and necessary: they
    /// are the only thing that releases a temporary which never becomes a
    /// binding.
    ///
    /// The counter is a depth rather than a flag because statements nest. An
    /// outer `for` that suspends leaves it at zero for itself while each
    /// await-free statement in its body still raises it for its own emission.
    pub(super) fn emit_stmt(
        &mut self,
        stmt: &Stmt,
        fn_val: FunctionValue<'ctx>,
    ) -> Result<(), String> {
        let tracked = !self.async_results.is_empty()
            && crate::core::first_await_in_block(std::slice::from_ref(stmt)).is_none();
        if tracked {
            self.async_temporaries_tracked += 1;
        }
        if matches!(stmt.kind(), StmtKind::Throw(_)) {
            self.emit_async_throw_region_marker(stmt.span, fn_val);
        }
        let result = self.emit_stmt_kind(stmt, fn_val);
        if tracked {
            self.async_temporaries_tracked -= 1;
        }
        result
    }

    fn emit_stmt_kind(&mut self, stmt: &Stmt, fn_val: FunctionValue<'ctx>) -> Result<(), String> {
        match stmt.kind() {
            StmtKind::Defer { kind, body, .. } => {
                if !self.async_results.is_empty() {
                    return Err("error: `defer` and `errdefer` inside async functions are not supported yet".to_string());
                }
                self.deferred_scopes
                    .last_mut()
                    .expect("internal: deferred finalizer registered without a scope")
                    .push(DeferredFinalizer {
                        kind: *kind,
                        body: body.clone(),
                    });
                Ok(())
            }
            StmtKind::VarDecl {
                mutable,
                name,
                ty,
                value,
                onfail,
            } => {
                if let (Some(value), Some(onfail)) = (value, onfail) {
                    if matches!(
                        self.expr_type_hint(value).map(|ty| self.resolve_type(&ty)),
                        Some(Type::Result { .. })
                    ) {
                        return self.emit_result_onfail(*mutable, name, ty, value, onfail, fn_val);
                    }
                    let exception = match value.kind() {
                        ExprKind::FnCall { callee, .. } => self
                            .fn_throws
                            .get(callee)
                            .filter(|effects| effects.len() == 1)
                            .map(|effects| effects[0].clone()),
                        _ => None,
                    }
                    .ok_or("internal: unsupported `onfail` source reached code generation")?;
                    return self.emit_throwing_onfail(name, ty, value, onfail, exception, fn_val);
                }
                // The analysis answered for this declaration before anything
                // was emitted; the flag carries the answer to the array literal
                // that is about to be built for it.
                // Taken before anything else so it is consumed exactly once,
                // by the declaration `emit_for` parked it for.
                let index_hint = self.for_index_hint.take();
                self.stack_array_pending = self.contained_arrays.contains(stmt.span);
                // A closure that never leaves this function may point at the
                // slots it captures instead of copying them, which is what
                // makes a write from inside it reach the binding outside.
                self.confined_closure_pending = self.confined_closures.contains(stmt.span);
                // Cleared here rather than trusted: a stale `true` from an
                // earlier declaration would suppress a claim this one needs.
                self.array_literal_on_stack = false;
                let Some(value) = value else {
                    // Deferred initialization (`let x: T;`): reserve the slot and
                    // register the variable; the first assignment stores into it
                    // (the checker guarantees it precedes any read).
                    let resolved = self.resolve_type(ty);
                    let alloca = if let Some((slot, _)) = self.async_frame_slot(name) {
                        slot
                    } else if let Type::Union(variants) =
                        transparent_codegen_type(&resolved).clone()
                    {
                        let union_ty = self.union_llvm_type(&variants);
                        self.entry_alloca(union_ty, name)?
                    } else {
                        let llvm_ty = self.llvm_type(&resolved);
                        let alloca = self.entry_alloca(llvm_ty, name)?;
                        // An optional binding declared without an initializer
                        // starts empty (absent), represented as a null pointer,
                        // so a read observes absence instead of uninitialized
                        // memory. tyrus has no `null` literal, so this deferred
                        // form is one of the ways to produce an empty optional.
                        if matches!(transparent_codegen_type(&resolved), Type::Optional(_)) {
                            let null = self
                                .context
                                .ptr_type(inkwell::AddressSpace::default())
                                .const_null();
                            self.builder.build_store(alloca, null).unwrap();
                        }
                        // A `Map`/`Set` binding is built empty right here, for
                        // the same reason the optional above starts absent: the
                        // annotation already says everything the empty value
                        // needs. `let scores: Map<string, i32>;` names the key
                        // and the value, so `= Map<string, i32>()` after it only
                        // repeats the annotation, and repeating it is the kind
                        // of ceremony that reads as required rather than chosen.
                        //
                        // The collection owns a native hash table, so it is
                        // registered as owned exactly as the explicit
                        // constructor's result is; scope exit releases it.
                        match transparent_codegen_type(&resolved).clone() {
                            Type::Map(key, value) => {
                                let map = self.emit_new_map(&key, &value, None)?;
                                self.builder.build_store(alloca, map).unwrap();
                                self.mark_owned_synchronous_value(name);
                            }
                            Type::Set(element) => {
                                let set = self.emit_new_set(&element, None)?;
                                self.builder.build_store(alloca, set).unwrap();
                                self.mark_owned_synchronous_value(name);
                            }
                            _ => {}
                        }
                        alloca
                    };
                    self.store_var(name, alloca, resolved);
                    return Ok(());
                };
                let ty = match index_hint {
                    Some(hint) if matches!(ty, Type::Infer) => self.resolve_type(&hint),
                    _ => self.resolve_binding_type(ty, Some(value))?,
                };
                if let Type::Union(variants) = transparent_codegen_type(&ty).clone() {
                    let union_ty = self.union_llvm_type(&variants);
                    let alloca = self
                        .async_frame_slot(name)
                        .map(|(slot, _)| slot)
                        .map_or_else(|| self.entry_alloca(union_ty, name), Ok)?;
                    let (val, concrete) = if self
                        .expr_type_hint(value)
                        .map(|hint| {
                            matches!(
                                transparent_codegen_type(&self.resolve_type(&hint)),
                                Type::Union(_)
                            )
                        })
                        .unwrap_or(false)
                        // A ternary is typed as the union but is not one value:
                        // each branch has its own variant, and only
                        // `build_union_value` builds each branch and joins them.
                        // The generic emitter produced a `phi` mixing a union
                        // with a bare string, which LLVM rejects outright.
                        && !matches!(value.kind(), ExprKind::Ternary { .. })
                    {
                        (self.emit_expr_as(value, &ty)?, None)
                    } else {
                        let (val, concrete) = self.build_union_value(&variants, value, name)?;
                        (val, Some(concrete))
                    };
                    let nested_owned = self.has_nested_owned_native_results(val, &ty);
                    if self.async_frame_owns_value(name) {
                        self.emit_async_clone_value_into(alloca, val, &ty)?;
                        self.emit_async_cleanup_source_expression(val, &ty, value)?;
                        self.mark_async_frame_value_initialized(name, true);
                    } else if nested_owned {
                        self.emit_async_clone_value_into(alloca, val, &ty)?;
                        self.emit_async_cleanup_source_expression(val, &ty, value)?;
                        self.mark_owned_synchronous_value(name);
                    } else {
                        self.builder.build_store(alloca, val).unwrap();
                        self.transfer_owned_native_result(name, val);
                        self.transfer_conditionally_owned_result(name, val);
                    }
                    if let Some(concrete) = concrete {
                        self.store_concrete_type(name, concrete);
                    }
                    self.store_var(name, alloca, ty);
                } else {
                    let llvm_ty = self.llvm_type(&ty);
                    let alloca = self
                        .async_frame_slot(name)
                        .map(|(slot, _)| slot)
                        .map_or_else(|| self.entry_alloca(llvm_ty, name), Ok)?;
                    self.clear_async_frame_local_before_store(fn_val, name, alloca, &ty)?;
                    let val = self.emit_expr_as(value, &ty)?;
                    self.take_field_moved_by_declaration(name, value, val, &ty)?;
                    // A `let`-declared `string` may be reassigned later, and a
                    // reassignment inside a loop needs the ownership question
                    // ("does the *current* value need freeing before this
                    // overwrites it?") answered at run time, see
                    // `mutable_string_ownership` for why a static plan cannot
                    // do this. Async locals already have their own bit
                    // (`async_frame_string_ownership`); this is the plain,
                    // synchronous sibling of that mechanism.
                    if *mutable
                        && matches!(transparent_codegen_type(&ty), Type::Str)
                        && self.async_results.is_empty()
                        && !self.async_frame_owns_value(name)
                        && self.async_frame_string_ownership(name).is_none()
                    {
                        self.builder.build_store(alloca, val).unwrap();
                        let is_owned = self
                            .pending_owned_native_results
                            .iter()
                            .any(|(pending, _, _)| pending.as_value_ref() == val.as_value_ref());
                        if is_owned {
                            self.forget_owned_native_result(val);
                        }
                        // A value whose ownership is only known at runtime
                        // (`reduce` with a string accumulator, for one) is
                        // tracked in a separate pending list under its own
                        // `i1` rather than a plan, reusing that bit directly
                        // instead of collapsing it to the constant `is_owned`
                        // above is what makes this correct: the constant
                        // would either free a borrowed value or leak an owned
                        // one, depending on which runtime path actually ran.
                        let conditional_bit = self
                            .pending_conditionally_owned_results
                            .iter()
                            .position(|(pending, _, _)| {
                                pending.as_value_ref() == val.as_value_ref()
                            })
                            .map(|index| {
                                let (_, _, bit) =
                                    self.pending_conditionally_owned_results.remove(index);
                                bit
                            });
                        let owned_bit = conditional_bit.unwrap_or_else(|| {
                            self.context.bool_type().const_int(is_owned as u64, false)
                        });
                        let bit_slot = self
                            .builder
                            .build_alloca(self.context.bool_type(), &format!("{name}.owned"))
                            .unwrap();
                        self.builder.build_store(bit_slot, owned_bit).unwrap();
                        self.register_mutable_string_ownership(name, bit_slot);
                        self.store_var(name, alloca, ty);
                        self.discard_owned_native_result();
                        return Ok(());
                    }
                    // A synchronous `string[]` local carries its ownership mode
                    // at run time, for the same reason the mutable `string`
                    // above carries an ownership bit: `parts.push(x)` inside a
                    // branch or a loop is one point in the AST that only
                    // sometimes runs, so whether the elements are still the
                    // literal's static `.rodata` pointers or clones the array
                    // owns is a fact about the execution. Getting it wrong here
                    // is worse than a leak, `free` on `.rodata`, so the mode
                    // is stored and read back rather than assumed. See
                    // `string_array_ownership`.
                    //
                    // Only a plan the initializer actually recorded may be
                    // tracked. `Buffer` means the elements are not this
                    // binding's to free (a static literal, an empty literal, or
                    // one built by spreading someone else's array) and `Deep`
                    // means every element is its own allocation; a mixed
                    // literal's `ArrayElements` has no mode that describes it
                    // and keeps its existing static plan. The absence of a plan
                    // is the load-bearing case: `const alias: string[] = other`
                    // owns nothing, and tracking it would release another
                    // binding's buffer twice.
                    if matches!(
                        transparent_codegen_type(&ty),
                        Type::Array(element)
                            if matches!(transparent_codegen_type(element), Type::Str)
                    ) && self.async_results.is_empty()
                        && !self.async_frame_owns_value(name)
                        && self.async_frame_string_array_ownership(name).is_none()
                    {
                        let mode = self
                            .pending_owned_native_results
                            .iter()
                            .position(|(pending, _, _)| {
                                pending.as_value_ref() == val.as_value_ref()
                            })
                            .and_then(|index| match &self.pending_owned_native_results[index].2 {
                                ReleasePlan::Buffer => Some((index, 1u64)),
                                ReleasePlan::Deep => Some((index, 2u64)),
                                _ => None,
                            });
                        if let Some((index, mode)) = mode {
                            self.pending_owned_native_results.remove(index);
                            self.builder.build_store(alloca, val).unwrap();
                            let mode_slot = self
                                .entry_alloca(self.context.i8_type(), &format!("{name}.array.mode"))
                                .unwrap();
                            self.builder
                                .build_store(
                                    mode_slot,
                                    self.context.i8_type().const_int(mode, false),
                                )
                                .unwrap();
                            self.register_string_array_ownership(name, mode_slot);
                            self.store_var(name, alloca, ty);
                            self.discard_owned_native_result();
                            return Ok(());
                        }
                    }
                    // A `T?` coerced from a bare value, a literal, a numeric
                    // cast, anything whose own type is not already `Optional`,
                    // passed through `emit_optional_box`, which never
                    // registers its own release: some of its callers use the
                    // box *inside* a branch a caller later merges into a phi,
                    // and registering there could reach past that merge and
                    // read a value that does not dominate the reference, two
                    // attempts each broke a different IR snapshot test with
                    // "does not dominate all uses". Registering here instead is
                    // sound regardless of what branching happened *inside*
                    // `emit_expr_as`: `val` is what it returned, and a callee's
                    // return value always dominates its own call site.
                    //
                    // Gated to values whose own type is not already `Optional`,
                    // an `OptionalMethodCall` or `OptionalFieldAccess` result
                    // registers its own release already, and a plain `Ident`
                    // read of an existing optional binding is a borrow this
                    // scope must not also claim.
                    //
                    // Also gated to nothing *else* pending: boxing an
                    // expression that itself allocates and separately
                    // registers, `"a".toUpperCase()` coerced into `string?`
                    // registers the *string*, distinct from the box wrapping
                    // it, left both entries live, and the existing
                    // nested-owned handling below (built for a different
                    // shape, an aggregate holding an already-owned part) does
                    // not know how to reconcile a `Value`-plan box with a
                    // separately owned payload inside it: it double freed.
                    // Declining here leaves the box leaking exactly as it did
                    // before this fix, which is what it takes to keep this to
                    // a leak and not a second corruption in the same file.
                    let value_is_boxed_here =
                        matches!(transparent_codegen_type(&ty), Type::Optional(_))
                            && !matches!(value.kind(), ExprKind::Null | ExprKind::None)
                            && !self
                                .expr_type_hint(value)
                                .map(|hint| self.resolve_type(&hint))
                                .is_some_and(|hint| {
                                    matches!(transparent_codegen_type(&hint), Type::Optional(_))
                                })
                            && self.pending_owned_native_results.is_empty();
                    if value_is_boxed_here {
                        self.record_owned_native_result_with(
                            val,
                            ty.clone(),
                            crate::ReleasePlan::Value,
                        );
                    }
                    let nested_owned = self.has_nested_owned_native_results(val, &ty);
                    if self.async_frame_owns_value(name) {
                        // A freshly allocated optional already has one sole
                        // owner. Move that box into the frame instead of
                        // cloning it and abandoning the source allocation.
                        // This is especially important for the unique guards
                        // returned by tryLock/tryRead/tryWrite: cloning the
                        // pointer inside their optional would also invent a
                        // second owner for the same guard.
                        let moved_owned_optional =
                            matches!(transparent_codegen_type(&ty), Type::Optional(_))
                                && self.take_owned_native_result(val).is_some();
                        if moved_owned_optional {
                            self.builder.build_store(alloca, val).unwrap();
                        } else {
                            self.emit_async_clone_value_into(alloca, val, &ty)?;
                            self.emit_async_cleanup_source_expression(val, &ty, value)?;
                        }
                        self.mark_async_frame_value_initialized(name, true);
                        // A bare identifier initializer of a move-only handle
                        // is a move, and the borrow checker has already refused
                        // every later use of the source: naming `app` after
                        // `const alias: HttpRouter = app;` does not compile.
                        // A counted handle gets a reference of its own on the
                        // way into the slot, which is what lets the source keep
                        // a release of its own; this one gets none, so the two
                        // slots name a single allocation. Leaving the source's
                        // bit set had the frame drop release it through both
                        // names, reported as a use-after-free the moment
                        // `HttpRouter` gained drop glue at all.
                        if let ExprKind::Ident(source) = value.kind() {
                            if crate::core::async_move_only_native_handle(&ty) {
                                self.mark_async_frame_value_initialized(source, false);
                            }
                        }
                    } else if nested_owned {
                        self.emit_async_clone_value_into(alloca, val, &ty)?;
                        self.emit_async_cleanup_source_expression(val, &ty, value)?;
                        self.mark_owned_synchronous_value(name);
                    } else {
                        self.builder.build_store(alloca, val).unwrap();
                        // A bare identifier initializer on this path is a move:
                        // the header is copied and the buffer is not, so exactly
                        // one of the two names may release it. The release used
                        // to stay with the source, which is only harmless while
                        // both names keep pointing at the same block. A `push`
                        // that reallocates breaks that: the source's pointer is
                        // freed by `realloc`, the destination gets a new one,
                        // and scope exit frees the source's stale pointer while
                        // the destination's buffer leaks. ASan reports it as a
                        // double free, and it reproduced identically for a
                        // `const` local and for a `const` global.
                        //
                        // Restricted to this branch on purpose: the two above
                        // clone into the destination rather than move, so there
                        // the source still owns its own copy and must keep its
                        // release.
                        if let ExprKind::Ident(source) = value.kind() {
                            self.transfer_owned_binding(source, name);
                        }
                    }
                    if !nested_owned {
                        self.transfer_owned_native_result(name, val);
                        self.transfer_conditionally_owned_result(name, val);
                    }
                    // A literal of `Copy` elements owns its buffer by
                    // construction, whatever plan the literal itself recorded,
                    // unless the buffer is not an allocation at all. This claim
                    // is what freed a stack slot and crashed the first attempt
                    // at the contained-array optimization: the literal declined
                    // to register a plan, and this line claimed the binding
                    // anyway, by syntax and type.
                    if matches!(
                        value.kind(),
                        ExprKind::ArrayLit(_) | ExprKind::ArrayRepeat { .. }
                    ) && matches!(transparent_codegen_type(&ty), Type::Array(element) if element.is_copy())
                        && !self.array_literal_on_stack
                    {
                        self.mark_owned_synchronous_value(name);
                    }
                    if let Some(ownership) = self.async_frame_string_ownership(name) {
                        let owned = self.async_owned_string_expression(value);
                        self.builder
                            .build_store(
                                ownership,
                                self.context.bool_type().const_int(owned as u64, false),
                            )
                            .unwrap();
                    }
                    if let Some(ownership) = self.async_frame_string_array_ownership(name) {
                        let mode = self.async_string_array_ownership_mode(value).ok_or_else(|| {
                            format!(
                                "error: mutable async string-array local `{name}` requires an initializer with known element ownership"
                            )
                        })?;
                        self.builder
                            .build_store(ownership, self.context.i8_type().const_int(mode, false))
                            .unwrap();
                    }
                    self.store_var(name, alloca, ty);
                    if matches!(value.kind(), ExprKind::ArrowFn { .. }) {
                        // A fresh closure: its environment is created with a
                        // reference count of one, so this scope owns it outright,
                        // unless the environment is on the stack, which has no
                        // count to own and is reclaimed with the frame.
                        if !self.closure_env_on_stack {
                            self.mark_owned_closure(name);
                        }
                    } else if self
                        .expr_type_hint(value)
                        .map(|hint| self.resolve_type(&hint))
                        .is_some_and(|hint| {
                            matches!(transparent_codegen_type(&hint), Type::Function { .. })
                        })
                    {
                        // Any other closure-typed binding owns a reference this
                        // scope must release. A call hands back a reference the
                        // callee already accounted for; anything else, an alias,
                        // a field, a ternary, copies an existing closure, so a
                        // reference is added for this new owner.
                        if !matches!(
                            value.kind(),
                            ExprKind::FnCall { .. }
                                | ExprKind::MethodCall { .. }
                                | ExprKind::CallValue { .. }
                        ) {
                            self.emit_closure_retain(val);
                        }
                        self.mark_owned_dynamic_closure(name);
                    }
                }
                self.discard_owned_native_result();
                Ok(())
            }

            StmtKind::Assign { name, op, value } => {
                let string_ownership = self.async_frame_string_ownership(name);
                let tracked_copy_array = self.async_frame_tracks_copy_array(name);
                let string_array_ownership = self.async_frame_string_array_ownership(name);
                let mutable_string_ownership = self.mutable_string_ownership_slot(name);
                let sync_string_array_ownership = self.string_array_ownership_slot(name);
                if string_ownership.is_some()
                    && !matches!(op, AssignOp::Assign | AssignOp::AddAssign)
                {
                    return Err(format!(
                        "error: compound assignment for mutable async string local `{name}` does not have ownership-safe lowering yet"
                    ));
                }
                if mutable_string_ownership.is_some() && !matches!(op, AssignOp::Assign) {
                    return Err(format!(
                        "error: compound assignment for mutable string local `{name}` does not have ownership-safe lowering yet"
                    ));
                }
                if tracked_copy_array && !matches!(op, AssignOp::Assign) {
                    return Err(format!(
                        "error: compound assignment for mutable async array local `{name}` does not have ownership-safe lowering yet"
                    ));
                }
                if string_array_ownership.is_some() && !matches!(op, AssignOp::Assign) {
                    return Err(format!(
                        "error: compound assignment for mutable async string-array local `{name}` does not have ownership-safe lowering yet"
                    ));
                }
                if matches!(
                    op,
                    AssignOp::AndAssign | AssignOp::OrAssign | AssignOp::NullCoalesceAssign
                ) {
                    return self.emit_logical_assignment(name, op, value, fn_val);
                }
                let (ptr, target_ty) = self
                    .load_var(name)
                    .ok_or_else(|| format!("internal: variable `{name}` not found in codegen"))?;
                let resolved_target = transparent_codegen_type(&target_ty).clone();
                if let Type::Union(variants) = &resolved_target {
                    if !matches!(op, AssignOp::Assign) {
                        return Err(
                            "error: compound assignment is not supported for union types"
                                .to_string(),
                        );
                    }
                    if self
                        .expr_type_hint(value)
                        .map(|hint| {
                            matches!(
                                transparent_codegen_type(&self.resolve_type(&hint)),
                                Type::Union(_)
                            )
                        })
                        .unwrap_or(false)
                        // A ternary is typed as the union but is not one value:
                        // each branch has its own variant, and only
                        // `build_union_value` builds each branch and joins them.
                        // The generic emitter produced a `phi` mixing a union
                        // with a bare string, which LLVM rejects outright.
                        && !matches!(value.kind(), ExprKind::Ternary { .. })
                    {
                        let val = self.emit_expr_as(value, &target_ty)?;
                        self.builder.build_store(ptr, val).unwrap();
                        self.clear_concrete_type(name);
                    } else {
                        let (val, concrete) = self.build_union_value(variants, value, name)?;
                        self.builder.build_store(ptr, val).unwrap();
                        self.store_concrete_type(name, concrete);
                    }
                    return Ok(());
                }
                let val = match op {
                    AssignOp::Assign => self.emit_expr_as(value, &target_ty)?,
                    AssignOp::AddAssign => self.emit_binop(
                        &BinOp::Add,
                        &Expr::synthetic(ExprKind::Ident(name.clone())),
                        value,
                    )?,
                    AssignOp::SubAssign => self.emit_binop(
                        &BinOp::Sub,
                        &Expr::synthetic(ExprKind::Ident(name.clone())),
                        value,
                    )?,
                    AssignOp::MulAssign => self.emit_binop(
                        &BinOp::Mul,
                        &Expr::synthetic(ExprKind::Ident(name.clone())),
                        value,
                    )?,
                    AssignOp::DivAssign => self.emit_binop(
                        &BinOp::Div,
                        &Expr::synthetic(ExprKind::Ident(name.clone())),
                        value,
                    )?,
                    AssignOp::ModAssign => self.emit_binop(
                        &BinOp::Mod,
                        &Expr::synthetic(ExprKind::Ident(name.clone())),
                        value,
                    )?,
                    AssignOp::PowAssign => self.emit_binop(
                        &BinOp::Pow,
                        &Expr::synthetic(ExprKind::Ident(name.clone())),
                        value,
                    )?,
                    AssignOp::BitAndAssign => self.emit_binop(
                        &BinOp::BitAnd,
                        &Expr::synthetic(ExprKind::Ident(name.clone())),
                        value,
                    )?,
                    AssignOp::BitOrAssign => self.emit_binop(
                        &BinOp::BitOr,
                        &Expr::synthetic(ExprKind::Ident(name.clone())),
                        value,
                    )?,
                    AssignOp::BitXorAssign => self.emit_binop(
                        &BinOp::BitXor,
                        &Expr::synthetic(ExprKind::Ident(name.clone())),
                        value,
                    )?,
                    AssignOp::ShlAssign => self.emit_binop(
                        &BinOp::Shl,
                        &Expr::synthetic(ExprKind::Ident(name.clone())),
                        value,
                    )?,
                    AssignOp::ShrAssign => self.emit_binop(
                        &BinOp::Shr,
                        &Expr::synthetic(ExprKind::Ident(name.clone())),
                        value,
                    )?,
                    AssignOp::UShrAssign => self.emit_binop(
                        &BinOp::UShr,
                        &Expr::synthetic(ExprKind::Ident(name.clone())),
                        value,
                    )?,
                    AssignOp::AndAssign | AssignOp::OrAssign | AssignOp::NullCoalesceAssign => {
                        unreachable!()
                    }
                };
                if matches!(op, AssignOp::Assign) {
                    // A `T?` reassigned from a bare value, a literal, a
                    // numeric cast, anything whose own type is not already
                    // `Optional`, passes through `emit_optional_box` inside
                    // `emit_expr_as` above, which never registers its own
                    // release. `VarDecl` already guards this exact shape for
                    // an initializer; a later reassignment of the same
                    // binding needs the identical registration; otherwise
                    // `prepare_owned_native_assignment` below has no pending
                    // entry to find and the box leaks every time.
                    let value_is_boxed_here =
                        matches!(transparent_codegen_type(&target_ty), Type::Optional(_))
                            && !matches!(value.kind(), ExprKind::Null | ExprKind::None)
                            && !self
                                .expr_type_hint(value)
                                .map(|hint| self.resolve_type(&hint))
                                .is_some_and(|hint| {
                                    matches!(transparent_codegen_type(&hint), Type::Optional(_))
                                })
                            && self.pending_owned_native_results.is_empty();
                    if value_is_boxed_here {
                        self.record_owned_native_result_with(
                            val,
                            target_ty.clone(),
                            crate::ReleasePlan::Value,
                        );
                    }
                    self.prepare_owned_native_assignment(name, ptr, &target_ty, val);
                    self.prepare_conditionally_owned_assignment(name, ptr, &target_ty, val);
                }
                if self.async_frame_owns_value(name) && matches!(op, AssignOp::Assign) {
                    let temporary = self
                        .builder
                        .build_alloca(self.llvm_type(&target_ty), "async.local.replacement")
                        .unwrap();
                    self.builder
                        .build_store(temporary, self.llvm_type(&target_ty).const_zero())
                        .unwrap();
                    self.emit_async_clone_value_into(temporary, val, &target_ty)?;
                    self.emit_async_cleanup_source_expression(val, &target_ty, value)?;
                    self.clear_async_frame_local_before_store(fn_val, name, ptr, &target_ty)?;
                    let replacement = self
                        .builder
                        .build_load(
                            self.llvm_type(&target_ty),
                            temporary,
                            "async.local.replacement.value",
                        )
                        .unwrap();
                    self.builder.build_store(ptr, replacement).unwrap();
                    self.mark_async_frame_value_initialized(name, true);
                } else if let Some(ownership) = string_ownership {
                    let new_owned = if matches!(op, AssignOp::AddAssign) {
                        true
                    } else if matches!(value.kind(), ExprKind::StrLit(_)) {
                        false
                    } else if self.async_owned_string_expression(value) {
                        true
                    } else {
                        return Err(format!(
                            "error: assignment to mutable async string local `{name}` requires a value with known ownership"
                        ));
                    };
                    // The frame slot takes this value over: its ownership
                    // bit (or mode) now decides the single release, at scope
                    // exit. Dropping the pending registration is what keeps the
                    // statement-end sweep from releasing it a second time, the
                    // same discipline the `mutable_string_ownership` branch
                    // below has always applied on the synchronous side.
                    self.forget_owned_native_result(val);
                    self.replace_async_string_local(
                        fn_val,
                        name,
                        ptr,
                        ownership,
                        val.into_struct_value(),
                        new_owned,
                    );
                } else if tracked_copy_array {
                    if !self.async_owned_copy_array_expression(value) {
                        return Err(format!(
                            "error: assignment to mutable async array local `{name}` requires a fresh owned buffer"
                        ));
                    }
                    // The frame slot takes this value over: its ownership
                    // bit (or mode) now decides the single release, at scope
                    // exit. Dropping the pending registration is what keeps the
                    // statement-end sweep from releasing it a second time, the
                    // same discipline the `mutable_string_ownership` branch
                    // below has always applied on the synchronous side.
                    self.forget_owned_native_result(val);
                    self.replace_async_copy_array_local(fn_val, name, ptr, val.into_struct_value());
                } else if let Some(ownership) = string_array_ownership {
                    let new_mode = self.async_string_array_ownership_mode(value).ok_or_else(|| {
                        format!(
                            "error: assignment to mutable async string-array local `{name}` requires known element ownership"
                        )
                    })?;
                    // The frame slot takes this value over: its ownership
                    // bit (or mode) now decides the single release, at scope
                    // exit. Dropping the pending registration is what keeps the
                    // statement-end sweep from releasing it a second time, the
                    // same discipline the `mutable_string_ownership` branch
                    // below has always applied on the synchronous side.
                    self.forget_owned_native_result(val);
                    self.replace_async_string_array_local(
                        fn_val,
                        name,
                        ptr,
                        ownership,
                        val.into_struct_value(),
                        new_mode,
                    );
                } else if let Some(mode_slot) = sync_string_array_ownership {
                    let stored_type = self
                        .load_var(name)
                        .map(|(_, ty)| ty)
                        .unwrap_or_else(|| Type::Array(Box::new(Type::Str)));
                    self.replace_string_array_ownership(
                        fn_val,
                        name,
                        ptr,
                        mode_slot,
                        val,
                        &stored_type,
                    );
                } else if let Some(bit_slot) = mutable_string_ownership {
                    let is_owned = self
                        .pending_owned_native_results
                        .iter()
                        .any(|(pending, _, _)| pending.as_value_ref() == val.as_value_ref());
                    if is_owned {
                        self.forget_owned_native_result(val);
                    }
                    self.replace_mutable_string_ownership(
                        fn_val,
                        name,
                        ptr,
                        bit_slot,
                        val.into_struct_value(),
                        is_owned,
                    );
                } else {
                    self.builder.build_store(ptr, val).unwrap();
                }
                self.discard_owned_native_result();
                Ok(())
            }

            StmtKind::IndexAssign { name, index, value } => {
                if let Some(ownership) = self.async_frame_string_array_ownership(name) {
                    let (slot, ty) = self.async_frame_slot(name).ok_or_else(|| {
                        format!("internal: async string-array local `{name}` has no frame slot")
                    })?;
                    self.normalize_async_string_array_for_mutation(
                        fn_val, name, slot, ownership, &ty,
                    )?;
                }
                let (array_slot, array_type) = self
                    .load_var(name)
                    .ok_or_else(|| format!("internal: `{name}` not found in codegen"))?;
                // `row["name"] = v` on a struct is `row.name = v`: a store at a
                // fixed offset, the same one the dot form uses.
                if let ExprKind::StrLit(field) = index.kind() {
                    if let Some(field_index) = self.struct_field_index(&array_type, field) {
                        let field_ptr = self
                            .builder
                            .build_struct_gep(
                                self.llvm_type(&array_type),
                                array_slot,
                                field_index,
                                field,
                            )
                            .map_err(|error| error.to_string())?;
                        let field_type = self
                            .struct_field_type(&array_type, field)
                            .ok_or_else(|| format!("internal: field `{field}` has no type"))?;
                        let new_value = self.emit_expr_as(value, &field_type)?;
                        self.builder
                            .build_store(field_ptr, new_value)
                            .map_err(|error| error.to_string())?;
                        return Ok(());
                    }
                }
                // `m[k] = v` on a dynamic map inserts into the runtime hash map.
                if let Type::Map(key_ty, value_ty) = transparent_codegen_type(&array_type).clone() {
                    let handle = self
                        .builder
                        .build_load(self.llvm_type(&array_type), array_slot, name)
                        .unwrap()
                        .into_pointer_value();
                    return self.emit_map_insert(handle, index, &key_ty, value, &value_ty);
                }
                // Tuple element assignment: fixed positions, literal index, so
                // store directly into the struct field via GEP.
                if let Type::Tuple(elements) = transparent_codegen_type(&array_type).clone() {
                    let Expr {
                        kind: ExprKind::IntLit(literal),
                        ..
                    } = index
                    else {
                        return Err("error: tuple index must be an integer literal".to_string());
                    };
                    let position = usize::try_from(*literal)
                        .map_err(|_| "error: tuple index out of bounds".to_string())?;
                    let element = elements
                        .get(position)
                        .ok_or_else(|| "error: tuple index out of bounds".to_string())?;
                    let struct_type = self.llvm_type(&array_type).into_struct_type();
                    let field_ptr = self
                        .builder
                        .build_struct_gep(
                            struct_type,
                            array_slot,
                            position as u32,
                            "tuple_index_target",
                        )
                        .unwrap();
                    let value = self.emit_expr_as(value, element)?;
                    self.builder.build_store(field_ptr, value).unwrap();
                    return Ok(());
                }
                let Type::Array(element) = transparent_codegen_type(&array_type) else {
                    return Err(format!("error: cannot index into type `{array_type}`"));
                };
                let array = self
                    .builder
                    .build_load(self.llvm_type(&array_type), array_slot, name)
                    .unwrap()
                    .into_struct_value();
                let data = self
                    .builder
                    .build_extract_value(array, 0, "array_data")
                    .unwrap()
                    .into_pointer_value();
                let length = self
                    .builder
                    .build_extract_value(array, 1, "array_length")
                    .unwrap()
                    .into_int_value();
                let proved = self.checked_indexes.contains(index.span);
                let index = self.emit_expr_as(index, &Type::Usize)?.into_int_value();
                if !proved {
                    self.emit_array_bounds_check(index, length)?;
                }
                let target = unsafe {
                    self.builder
                        .build_gep(
                            self.llvm_type(element),
                            data,
                            &[index],
                            "array_index_target",
                        )
                        .unwrap()
                };
                let source_value = self.emit_expr_as(value, element)?;
                let mut stored_value = source_value;
                if self.async_frame_string_array_ownership(name).is_some()
                    && matches!(transparent_codegen_type(element), Type::Str)
                {
                    stored_value = self.emit_string_clone(
                        source_value.into_struct_value(),
                        "async.string.array.element.clone",
                    )?;
                    let previous = self
                        .builder
                        .build_load(
                            self.string_abi_type(),
                            target,
                            "async.string.array.element.previous",
                        )
                        .unwrap()
                        .into_struct_value();
                    self.emit_string_release(previous)?;
                    self.emit_async_cleanup_source_expression(source_value, element, value)?;
                }
                self.builder.build_store(target, stored_value).unwrap();
                Ok(())
            }

            StmtKind::FieldAssign {
                object,
                field,
                op,
                value,
            } => {
                let target = Expr::synthetic(ExprKind::FieldAccess {
                    object: Box::new(object.clone()),
                    field: field.clone(),
                });
                let (field_ptr, field_ty) = self.emit_place_ptr(&target)?;
                if !transparent_codegen_type(&field_ty).is_copy() {
                    if !matches!(op, AssignOp::Assign) {
                        return Err(format!(
                            "error: compound assignment `{op:?}` is not supported for owned field `{field}`"
                        ));
                    }
                    if !self.async_owned_value_supported(&field_ty) {
                        return Err(format!(
                            "error: assignment to owned field `{field}` requires supported clone and drop glue"
                        ));
                    }
                    // Evaluate and clone the replacement before touching the old
                    // field. This preserves assignment evaluation order, handles
                    // self-derived right-hand sides, and gives the destination an
                    // independent owned value regardless of the source provenance.
                    let replacement = self.emit_expr_as(value, &field_ty)?;
                    let temporary = self
                        .builder
                        .build_alloca(self.llvm_type(&field_ty), "owned.field.replacement")
                        .unwrap();
                    self.builder
                        .build_store(temporary, self.llvm_type(&field_ty).const_zero())
                        .unwrap();
                    self.emit_async_clone_value_into(temporary, replacement, &field_ty)?;
                    self.emit_async_cleanup_source_expression(replacement, &field_ty, value)?;
                    self.emit_async_drop_value_in_place(fn_val, field_ptr, &field_ty)?;
                    let replacement = self
                        .builder
                        .build_load(
                            self.llvm_type(&field_ty),
                            temporary,
                            "owned.field.replacement.value",
                        )
                        .unwrap();
                    self.emit_assigned_field_validator_checks(object, field, replacement)?;
                    self.builder.build_store(field_ptr, replacement).unwrap();
                    // The aggregate may have been built entirely from static
                    // values and therefore needed no cleanup at declaration
                    // time. Replacing one of its fields with an owned clone
                    // changes that answer: its root binding now needs deep drop
                    // glue when its declaring scope exits. Static strings are
                    // still safe on that path because their ownership bit makes
                    // release a no-op.
                    if let Some(root) = tyrus_core::ast::place_root_ident(object) {
                        self.promote_owned_synchronous_binding(root);
                    }
                    return Ok(());
                }
                let stored = match op {
                    AssignOp::Assign => self.emit_expr_as(value, &field_ty)?,
                    _ => {
                        let binop = assign_op_binop(op).ok_or_else(|| {
                            format!(
                                "error: compound assignment `{op:?}` is not supported for field `{field}`"
                            )
                        })?;
                        self.emit_binop(&binop, &target, value)?
                    }
                };
                self.emit_assigned_field_validator_checks(object, field, stored)?;
                self.builder.build_store(field_ptr, stored).unwrap();
                Ok(())
            }

            StmtKind::Return(expr) => {
                let transferred_local =
                    expr.as_ref()
                        .and_then(|expression| match expression.kind() {
                            ExprKind::Ident(name) => Some(name.as_str()),
                            ExprKind::FnCall { callee, args, .. }
                                if matches!(callee.as_str(), "Ok" | "Err") && args.len() == 1 =>
                            {
                                let ExprKind::Ident(name) = args[0].kind() else {
                                    return None;
                                };
                                Some(name.as_str())
                            }
                            _ => None,
                        });
                if let Some(completion) = self.async_finally_completion_scopes.last().cloned() {
                    match (expr.as_ref(), completion.return_slot.as_ref()) {
                        (Some(value), Some((slot, expected))) => {
                            if matches!(
                                self.expr_type_hint(value).map(|ty| self.resolve_type(&ty)),
                                Some(Type::Apply { name, args }) if name == "Promise" && args.len() == 1
                            ) {
                                return Err("error: direct Promise return through a suspending `finally` is not implemented yet".to_string());
                            }
                            let emitted = self.emit_expr_as(value, expected)?;
                            if self.async_owned_value_supported(expected) {
                                self.emit_async_clone_value_into(*slot, emitted, expected)?;
                                if let Some(storage) = completion.return_storage.as_deref() {
                                    self.mark_async_frame_value_initialized(storage, true);
                                }
                                self.emit_async_cleanup_source_expression(
                                    emitted, expected, value,
                                )?;
                            } else {
                                self.builder.build_store(*slot, emitted).unwrap();
                            }
                        }
                        (None, None) => {}
                        (None, Some((slot, expected)))
                            if matches!(transparent_codegen_type(expected), Type::Optional(_)) =>
                        {
                            self.builder
                                .build_store(*slot, self.llvm_type(expected).const_zero())
                                .unwrap();
                        }
                        _ => {
                            return Err(
                                "internal: async finally return completion has an incompatible payload"
                                    .to_string(),
                            );
                        }
                    }
                    self.builder
                        .build_store(
                            completion.mode_slot,
                            self.context.i32_type().const_int(2, false),
                        )
                        .unwrap();
                    self.emit_active_async_catch_cleanup(fn_val)?;
                    self.emit_pending_validation_cleanups(None);
                    self.emit_owned_value_cleanups(None)?;
                    self.emit_owned_closure_cleanups(transferred_local)?;
                    self.builder
                        .build_unconditional_branch(completion.entry)
                        .unwrap();
                    return Ok(());
                }
                if let (Some(result), Some(value)) =
                    (self.async_results.last().copied(), expr.as_ref())
                {
                    let expected = self
                        .return_types
                        .last()
                        .cloned()
                        .ok_or("internal: async return payload type is missing")?;
                    if matches!(
                        self.expr_type_hint(value).map(|ty| self.resolve_type(&ty)),
                        Some(Type::Apply { name, args }) if name == "Promise" && args.len() == 1
                    ) {
                        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                        let source = self.emit_expr(value)?.into_pointer_value();
                        self.emit_deferred_finalizers_since(
                            fn_val,
                            0,
                            self.return_exit_reason(expr.as_ref()),
                        )?;
                        self.emit_pending_finally(fn_val, false, None)?;
                        if self.current_block_terminated() {
                            return Ok(());
                        }
                        self.emit_pending_validation_cleanups(None);
                        self.emit_owned_closure_cleanups(transferred_local)?;
                        let adopt = self.declare_libc_fn(
                            "tyrus_promise_adopt",
                            &[pointer.into(), pointer.into()],
                            Some(self.context.i32_type().into()),
                        );
                        self.builder
                            .build_call(
                                adopt,
                                &[source.into(), result.into()],
                                "async.return.adopt",
                            )
                            .unwrap();
                        if !matches!(value.kind(), ExprKind::Ident(_)) {
                            let free =
                                self.declare_libc_fn("tyrus_promise_free", &[pointer.into()], None);
                            self.builder
                                .build_call(free, &[source.into()], "async.return.release")
                                .unwrap();
                        }
                        self.builder
                            .build_return(Some(&self.context.i32_type().const_int(1, false)))
                            .unwrap();
                        return Ok(());
                    }
                    let emitted = self.emit_expr_as(value, &expected)?;
                    self.emit_deferred_finalizers_since(
                        fn_val,
                        0,
                        self.return_exit_reason(expr.as_ref()),
                    )?;
                    self.emit_pending_finally(fn_val, false, None)?;
                    if self.current_block_terminated() {
                        return Ok(());
                    }
                    if let Some(release) = self
                        .returned_catch_binding(value)
                        .filter(|_| self.async_owned_value_supported(&expected))
                    {
                        // The Promise receives a clone, so returning a catch
                        // binding from an async function does not move it the
                        // way a synchronous `return` does. The handler still owns
                        // whatever the thrower handed over, and releasing it has
                        // to follow the clone: this is the last point before the
                        // frame leaves, and until now it was never released.
                        let slot = self
                            .builder
                            .build_alloca(self.llvm_type(&expected), "catch.async.return")
                            .unwrap();
                        self.emit_async_clone_value_into(slot, emitted, &expected)?;
                        let owned = self
                            .builder
                            .build_load(self.llvm_type(&expected), slot, "catch.async.return.value")
                            .unwrap();
                        self.emit_pending_validation_cleanups(None);
                        self.emit_conditional_catch_binding_release(
                            fn_val,
                            release.owned_slot,
                            release.error_slot,
                            &release.catch_type,
                        )?;
                        self.emit_owned_closure_cleanups(transferred_local)?;
                        self.emit_async_transferred_value_ready(result, owned, &expected);
                        return Ok(());
                    }
                    if self.async_owned_value_supported(&expected)
                        && !self.validation_cleanup_scopes.is_empty()
                    {
                        // `error.issues` is borrowed from the catch binding.
                        // Clone it before catch cleanup releases the original,
                        // then transfer that clone directly into the Promise.
                        let slot = self
                            .builder
                            .build_alloca(self.llvm_type(&expected), "owned.async.return")
                            .unwrap();
                        self.emit_async_clone_value_into(slot, emitted, &expected)?;
                        let owned = self
                            .builder
                            .build_load(self.llvm_type(&expected), slot, "owned.async.return.value")
                            .unwrap();
                        self.emit_pending_validation_cleanups(None);
                        self.emit_async_cleanup_source_expression(emitted, &expected, value)?;
                        self.emit_owned_closure_cleanups(transferred_local)?;
                        self.emit_async_transferred_value_ready(result, owned, &expected);
                    } else {
                        self.emit_pending_validation_cleanups(None);
                        self.transfer_owned_native_return(emitted);
                        self.emit_owned_closure_cleanups(transferred_local)?;
                        self.emit_async_value_ready(result, emitted, &expected, value);
                    }
                    return Ok(());
                }
                if expr.is_none() {
                    if let Some(result) = self.async_results.last().copied() {
                        self.emit_deferred_finalizers_since(
                            fn_val,
                            0,
                            self.return_exit_reason(expr.as_ref()),
                        )?;
                        self.emit_pending_finally(fn_val, false, None)?;
                        if self.current_block_terminated() {
                            return Ok(());
                        }
                        self.emit_pending_validation_cleanups(None);
                        self.emit_owned_closure_cleanups(None)?;
                        // `return;` in a `Promise<T?>` function resolves with an
                        // empty optional, not with a void payload: the awaiting side
                        // reads the value through the payload box, so fulfilling with
                        // a null box would make it dereference null.
                        match self.return_types.last().cloned() {
                            Some(payload)
                                if matches!(
                                    transparent_codegen_type(&payload),
                                    Type::Optional(_)
                                ) =>
                            {
                                self.emit_async_empty_optional_ready(result, &payload);
                            }
                            _ => self.emit_async_void_ready(result),
                        }
                        return Ok(());
                    }
                }
                match expr {
                    Some(e) => {
                        if matches!(self.return_types.last(), Some(Type::Void)) {
                            self.emit_expr(e)?;
                            self.discard_all_owned_native_results();
                            self.emit_deferred_finalizers_since(
                                fn_val,
                                0,
                                self.return_exit_reason(expr.as_ref()),
                            )?;
                            self.emit_pending_finally(fn_val, false, None)?;
                            if self.current_block_terminated() {
                                return Ok(());
                            }
                            self.emit_pending_validation_cleanups(None);
                            self.emit_owned_closure_cleanups(None)?;
                            if fn_val.get_name().to_bytes() == b"main" {
                                self.builder
                                    .build_return(Some(&self.context.i32_type().const_zero()))
                                    .unwrap();
                            } else {
                                self.builder.build_return(None).unwrap();
                            }
                            return Ok(());
                        }
                        let expected = self.return_types.last().cloned();
                        let val = if let Some(expected) = expected.as_ref() {
                            self.emit_expr_as(e, expected)?
                        } else {
                            self.emit_expr(e)?
                        };
                        self.emit_deferred_finalizers_since(
                            fn_val,
                            0,
                            self.return_exit_reason(expr.as_ref()),
                        )?;
                        self.emit_pending_finally(fn_val, false, None)?;
                        if self.current_block_terminated() {
                            return Ok(());
                        }
                        if let Some(expected) = expected
                            .as_ref()
                            .filter(|expected| self.async_owned_value_supported(expected))
                        {
                            let slot = self
                                .builder
                                .build_alloca(self.llvm_type(expected), "owned.return")
                                .unwrap();
                            self.emit_async_clone_value_into(slot, val, expected)?;
                            let owned = self
                                .builder
                                .build_load(self.llvm_type(expected), slot, "owned.return.value")
                                .unwrap();
                            // The return value must be cloned before cleanup of
                            // a `ValidationError` catch releases `error.issues`.
                            self.emit_pending_validation_cleanups(None);
                            self.emit_async_cleanup_source_expression(val, expected, e)?;
                            self.emit_owned_closure_cleanups(None)?;
                            // Like every other `return` path, release any owned
                            // native temporaries still pending, most notably
                            // the array of a `for...of` whose iterable is an
                            // owned native result and whose body returns before
                            // the loop's exit block (where that array would
                            // otherwise be released) is ever reached.
                            self.discard_all_owned_native_results();
                            self.emit_for_of_iterable_cleanups();
                            self.builder.build_return(Some(&owned)).unwrap();
                        } else {
                            self.emit_pending_validation_cleanups(None);
                            // A closure returned by borrow (a parameter) or by
                            // copy (a field, a ternary) hands the caller a new
                            // owner, so a reference is added for it. A fresh
                            // closure already carries one, and an owned local is
                            // moved (`transferred_local` skips its release) so
                            // neither of those is retained.
                            if expected.as_ref().is_some_and(|ty| {
                                matches!(transparent_codegen_type(ty), Type::Function { .. })
                            }) {
                                let is_fresh = matches!(
                                    e.kind(),
                                    ExprKind::ArrowFn { .. }
                                        | ExprKind::FnCall { .. }
                                        | ExprKind::MethodCall { .. }
                                        | ExprKind::CallValue { .. }
                                );
                                let is_owned_local = matches!(
                                    e.kind(),
                                    ExprKind::Ident(name) if self.is_owned_closure_binding(name)
                                );
                                if !is_fresh && !is_owned_local {
                                    self.emit_closure_retain(val);
                                }
                            }
                            self.transfer_owned_native_return(val);
                            self.emit_conditional_return_owned_bit(fn_val, e);
                            self.emit_owned_closure_cleanups(transferred_local)?;
                            self.emit_for_of_iterable_cleanups();
                            self.builder.build_return(Some(&val)).unwrap();
                        }
                    }
                    None => {
                        self.emit_deferred_finalizers_since(
                            fn_val,
                            0,
                            self.return_exit_reason(expr.as_ref()),
                        )?;
                        self.emit_pending_finally(fn_val, false, None)?;
                        if self.current_block_terminated() {
                            return Ok(());
                        }
                        self.emit_pending_validation_cleanups(None);
                        self.emit_owned_closure_cleanups(None)?;
                        self.emit_for_of_iterable_cleanups();
                        let returns_optional = matches!(
                            self.return_types.last(),
                            Some(ty) if matches!(transparent_codegen_type(ty), Type::Optional(_))
                        );
                        let returns_result_void = self.return_types.last().and_then(|ty| {
                            let Type::Result { success, error } = self.resolve_type(ty) else {
                                return None;
                            };
                            matches!(success.as_ref(), Type::Void).then_some(error)
                        });
                        if let Some(error) = returns_result_void {
                            let variants = vec![Type::Void, (*error).clone()];
                            let result_ty = self.union_llvm_type(&variants);
                            let result = result_ty.const_zero();
                            let result = self
                                .builder
                                .build_insert_value(
                                    result,
                                    self.context.i8_type().const_zero(),
                                    0,
                                    "result.success.void",
                                )
                                .map_err(|error| error.to_string())?;
                            self.builder.build_return(Some(&result)).unwrap();
                        } else if fn_val.get_name().to_bytes() == b"main" {
                            self.builder
                                .build_return(Some(&self.context.i32_type().const_zero()))
                                .unwrap();
                        } else if returns_optional {
                            // `return;` in an optional-returning function yields
                            // the absent value (a null pointer). tyrus has no
                            // `null` literal, so this is how absence is returned.
                            let null = self
                                .context
                                .ptr_type(inkwell::AddressSpace::default())
                                .const_null();
                            self.builder.build_return(Some(&null)).unwrap();
                        } else {
                            self.builder.build_return(None).unwrap();
                        }
                    }
                }
                Ok(())
            }

            StmtKind::Break(value) => {
                let target = self
                    .break_targets
                    .last()
                    .cloned()
                    .ok_or("internal: break outside loop or switch")?;
                if let Some(value_expr) = value {
                    let (slot, expected) = target
                        .value_slot
                        .ok_or("internal: break with a value outside a loop expression")?;
                    if self.async_owned_value_supported(&expected) {
                        // The slot outlives the loop body scope, so the value
                        // stored into it must be an independent owned copy:
                        // release the source right here instead of letting the
                        // break's owned-value cleanup sweep a pointer that the
                        // slot now also holds.
                        let emitted = self.emit_expr_as(value_expr, &expected)?;
                        self.emit_async_clone_value_into(slot, emitted, &expected)?;
                        self.emit_async_cleanup_source_expression(emitted, &expected, value_expr)?;
                    } else {
                        let emitted = self.emit_expr_as(value_expr, &expected)?;
                        self.builder.build_store(slot, emitted).unwrap();
                        self.transfer_owned_native_return(emitted);
                    }
                }
                if self
                    .async_catch_cleanup_scopes
                    .last()
                    .is_some_and(|scope| self.break_targets.len() <= scope.break_depth)
                {
                    self.emit_active_async_catch_cleanup(fn_val)?;
                }
                if let Some(completion) = self.async_finally_completion_scopes.last().cloned() {
                    if completion
                        .break_target
                        .is_some_and(|completion_target| completion_target.block == target.block)
                    {
                        self.builder
                            .build_store(
                                completion.mode_slot,
                                self.context.i32_type().const_int(3, false),
                            )
                            .unwrap();
                        self.emit_pending_validation_cleanups_since(target.validation_depth);
                        self.emit_owned_value_cleanups_to_depth(target.scope_depth, None)?;
                        self.builder
                            .build_unconditional_branch(completion.entry)
                            .unwrap();
                        return Ok(());
                    }
                }
                self.emit_deferred_finalizers_since(
                    fn_val,
                    target.scope_depth,
                    ScopeExitReason::Break,
                )?;
                self.emit_pending_finally_since(fn_val, target.finally_depth)?;
                if self.current_block_terminated() {
                    return Ok(());
                }
                self.emit_pending_validation_cleanups_since(target.validation_depth);
                self.emit_owned_value_cleanups_to_depth(target.scope_depth, None)?;
                self.builder
                    .build_unconditional_branch(target.block)
                    .unwrap();
                Ok(())
            }

            StmtKind::Continue => {
                let loop_depth = self.loop_stack.len();
                if self
                    .async_catch_cleanup_scopes
                    .last()
                    .is_some_and(|scope| loop_depth <= scope.loop_depth)
                {
                    self.emit_active_async_catch_cleanup(fn_val)?;
                }
                if let Some(completion) = self.async_finally_completion_scopes.last().cloned() {
                    if completion.continue_target.is_some_and(|(target, _)| {
                        self.loop_stack
                            .last()
                            .is_some_and(|(current, _, _)| *current == target)
                    }) {
                        self.builder
                            .build_store(
                                completion.mode_slot,
                                self.context.i32_type().const_int(4, false),
                            )
                            .unwrap();
                        self.emit_pending_validation_cleanups(Some(loop_depth));
                        let (_, _, scope_depth) = *self
                            .loop_stack
                            .last()
                            .ok_or("internal: continue outside loop")?;
                        self.emit_owned_value_cleanups_to_depth(scope_depth, None)?;
                        self.builder
                            .build_unconditional_branch(completion.entry)
                            .unwrap();
                        return Ok(());
                    }
                }
                let (_, _, scope_depth) = *self
                    .loop_stack
                    .last()
                    .ok_or("internal: continue outside loop")?;
                self.emit_deferred_finalizers_since(
                    fn_val,
                    scope_depth,
                    ScopeExitReason::Continue,
                )?;
                self.emit_pending_finally(fn_val, false, Some(loop_depth))?;
                if self.current_block_terminated() {
                    return Ok(());
                }
                self.emit_pending_validation_cleanups(Some(loop_depth));
                let (continue_bb, _, scope_depth) = *self
                    .loop_stack
                    .last()
                    .ok_or("internal: continue outside loop")?;
                self.emit_owned_value_cleanups_to_depth(scope_depth, None)?;
                self.builder
                    .build_unconditional_branch(continue_bb)
                    .unwrap();
                Ok(())
            }

            StmtKind::While { cond, body } => self.emit_while(cond, body, fn_val),
            StmtKind::DoWhile { body, cond } => self.emit_do_while(cond, body, fn_val),

            StmtKind::For {
                init,
                cond,
                update,
                body,
            } => self.emit_for(init, cond, update, body, fn_val),

            StmtKind::ForOf {
                name,
                iterable,
                body,
                ..
            } => self.emit_for_of(name, iterable, body, fn_val),

            StmtKind::ForIn { name, object, body } => self.emit_for_in(name, object, body, fn_val),

            StmtKind::ArrayDestructure {
                mutable: _,
                bindings,
                value,
            } => {
                let array_type = self
                    .expr_type_hint(value)
                    .ok_or_else(|| "error: cannot infer array type for destructure".to_string())?;
                if let Type::Tuple(elements) = transparent_codegen_type(&array_type) {
                    let tuple = self.emit_expr(value)?;
                    // A direct call's tuple return registers itself wholesale
                    // (`record_owned_native_result`) so *something* frees its
                    // owned elements; nothing here used to claim that
                    // registration, so it stayed pending past this statement.
                    // Whatever next called `discard_owned_native_result`,
                    // possibly, if this destructure was the last statement in
                    // an imported function, code emitted for an entirely
                    // different function afterward, froze a stale LLVM value
                    // reference into an unrelated free, an invalid
                    // cross-function reference the verifier rejects outright
                    // (a bound local read from a plain variable, never
                    // registered here, never took this path). Taking the plan
                    // now and redistributing it per element is what a field
                    // extracted from an object literal already does; each
                    // non-`Copy` element becomes its own owner, released at
                    // its own binding's scope exit instead of through a
                    // dangling reference to the whole tuple.
                    let tuple_owned = self.take_owned_native_result(tuple).is_some();
                    let tuple = tuple.into_struct_value();
                    for (index, binding) in bindings.iter().enumerate() {
                        let Some(element_ty) = elements.get(index) else {
                            return Err("error: tuple destructure index out of bounds".to_string());
                        };
                        let resolved_ty = self.resolve_type(element_ty);
                        let value = self
                            .builder
                            .build_extract_value(tuple, index as u32, &binding.name)
                            .map_err(|error| error.to_string())?;
                        let slot = self
                            .async_frame_slot(&binding.name)
                            .map(|(slot, _)| slot)
                            .map_or_else(
                                || {
                                    self.builder
                                        .build_alloca(self.llvm_type(&resolved_ty), &binding.name)
                                        .map_err(|error| error.to_string())
                                },
                                Ok,
                            )?;
                        // A loop that redeclares the same names writes over
                        // this slot once per iteration, and the frame's single
                        // teardown only ever releases whatever the *last* one
                        // left there. `VarDecl` has always cleared first for
                        // this reason; the destructure stored straight over the
                        // previous value, so `for (...) { const [tx, rx] =
                        // channel<T>(1); }` leaked every endpoint but the last.
                        self.clear_async_frame_local_before_store(
                            fn_val,
                            &binding.name,
                            slot,
                            &resolved_ty,
                        )?;
                        self.builder.build_store(slot, value).unwrap();
                        self.store_var(&binding.name, slot, resolved_ty.clone());
                        if self.async_frame_owns_value(&binding.name) {
                            // `Sender`/`Receiver`: no deep clone needed, this
                            // extracted value is the only reference, just
                            // mark it live so the task's frame teardown frees
                            // it exactly once (see the `frame_locals` push in
                            // `core.rs`'s async-frame prescan).
                            self.mark_async_frame_value_initialized(&binding.name, true);
                        } else if tuple_owned && self.async_owned_value_supported(&resolved_ty) {
                            self.mark_owned_synchronous_value(&binding.name);
                        }
                    }
                    return Ok(());
                }
                let Type::Array(element) = transparent_codegen_type(&array_type) else {
                    return Err(format!(
                        "error: cannot destructure non-array type `{array_type}`"
                    ));
                };
                let resolved_element = self.resolve_type(element);
                let element_llvm = self.llvm_type(&resolved_element);
                let array = self.emit_expr(value)?.into_struct_value();
                let data = self
                    .builder
                    .build_extract_value(array, 0, "destr_data")
                    .unwrap()
                    .into_pointer_value();
                let length = self
                    .builder
                    .build_extract_value(array, 1, "destr_length")
                    .unwrap()
                    .into_int_value();
                let i64_type = self.context.i64_type();
                for (i, binding) in bindings.iter().enumerate() {
                    let idx = i64_type.const_int(i as u64, false);
                    self.emit_array_bounds_check(idx, length)?;
                    let slot = unsafe {
                        self.builder
                            .build_gep(element_llvm, data, &[idx], &binding.name)
                            .unwrap()
                    };
                    let val = self
                        .builder
                        .build_load(element_llvm, slot, &binding.name)
                        .map_err(|e| e.to_string())?;
                    let alloca = self
                        .builder
                        .build_alloca(element_llvm, &binding.name)
                        .unwrap();
                    self.builder.build_store(alloca, val).unwrap();
                    self.store_var(&binding.name, alloca, resolved_element.clone());
                }
                Ok(())
            }
            StmtKind::ObjectDestructure {
                mutable: _,
                bindings,
                value,
            } => {
                // `process.env` has no runtime object; each binding reads its
                // variable directly through the typed getters.
                if self.is_process_env(value) {
                    for binding in bindings {
                        let ty = self.env_declared_type(&binding.name).ok_or_else(|| {
                            format!(
                                "internal: env variable `{}` missing from the env schema",
                                binding.name
                            )
                        })?;
                        let value = self.emit_env_get(&binding.name, &ty)?;
                        let resolved_ty = self.resolve_type(&ty);
                        let llvm_ty = self.llvm_type(&resolved_ty);
                        let alloca = self.builder.build_alloca(llvm_ty, &binding.name).unwrap();
                        self.builder.build_store(alloca, value).unwrap();
                        self.store_var(&binding.name, alloca, resolved_ty.clone());
                        if matches!(resolved_ty, Type::Str) {
                            self.mark_owned_synchronous_value(&binding.name);
                        }
                    }
                    return Ok(());
                }
                let object_type = self
                    .expr_type_hint(value)
                    .ok_or_else(|| "error: cannot infer object type for destructure".to_string())?;
                let Type::Named(name) = transparent_codegen_type(&object_type) else {
                    return Err(format!(
                        "error: cannot destructure non-object type `{object_type}`"
                    ));
                };
                let val = self.emit_expr(value)?;
                let interface = self
                    .interfaces
                    .get(name.as_str())
                    .cloned()
                    .unwrap_or_default();
                for binding in bindings {
                    let index = interface
                        .iter()
                        .position(|candidate| candidate.name == binding.name)
                        .ok_or_else(|| {
                            format!("error: type `{name}` has no field `{}`", binding.name)
                        })?;
                    let field_val = self
                        .builder
                        .build_extract_value(val.into_struct_value(), index as u32, &binding.name)
                        .map_err(|e| e.to_string())?;
                    let field_ty = field_storage_type(&interface[index]);
                    let resolved_ty = self.resolve_type(&field_ty);
                    let llvm_ty = self.llvm_type(&resolved_ty);
                    let alloca = self.builder.build_alloca(llvm_ty, &binding.name).unwrap();
                    self.builder.build_store(alloca, field_val).unwrap();
                    self.store_var(&binding.name, alloca, resolved_ty);
                }
                Ok(())
            }
            StmtKind::Expr(expr) => {
                if let ExprKind::FnCall {
                    callee,
                    type_args,
                    args,
                } = expr.kind()
                {
                    let is_user_defined = self.fn_signatures.contains_key(callee)
                        || self.generic_fns.contains_key(callee)
                        || self.load_var(callee).is_some();
                    if callee == "panic" && type_args.is_empty() && !is_user_defined {
                        return self.emit_panic_builtin(args);
                    }
                }
                self.emit_expr_for_side_effects(expr, fn_val)?;
                self.discard_owned_native_result();
                Ok(())
            }
            StmtKind::Switch {
                expr,
                cases,
                default,
                default_index,
            } => {
                let subject_type = self
                    .expr_type_hint(expr)
                    .ok_or_else(|| "error: cannot infer type for switch expression".to_string())?;

                if subject_type == Type::Str {
                    return self.emit_string_switch(expr, cases, default, *default_index, fn_val);
                }

                let subject = self.emit_expr(expr)?;
                // Any owned native result the subject expression produced, an
                // unbound constructor or allocating call inside it, is a
                // temporary: the subject's own value (an integer, enum or
                // boolean) is compared by value, so nothing here needs the
                // allocation after this point. `forget` guards the owned string
                // subject of `emit_string_switch`, which is compared through a
                // pointer across the case chain and must outlive this block.
                self.forget_owned_native_result(subject);
                self.discard_owned_native_result();
                let subject_int = subject.into_int_value();

                let end_block = self.context.append_basic_block(fn_val, "switch.end");
                let case_blocks = (0..cases.len())
                    .map(|index| {
                        self.context
                            .append_basic_block(fn_val, &format!("switch.case.{index}"))
                    })
                    .collect::<Vec<_>>();
                let default_block = default
                    .as_ref()
                    .map(|_| self.context.append_basic_block(fn_val, "switch.default"));

                // A jump table needs every label to be a compile-time integer
                // constant, because that is what the LLVM `switch` instruction
                // takes. When they all qualify, one instruction replaces the
                // whole `icmp`/`br` chain and the backend lowers dense labels to
                // an indirect jump, one bounds check and one load instead of N
                // comparisons, and the same code size no matter how many cases
                // there are.
                let jump_table = self.switch_jump_table_labels(&subject_type, cases)?;

                if let Some(labels) = jump_table {
                    let else_block = default_block.unwrap_or(end_block);
                    let arms = labels
                        .into_iter()
                        .zip(case_blocks.iter().copied())
                        .collect::<Vec<_>>();
                    self.builder
                        .build_switch(subject_int, else_block, &arms)
                        .unwrap();
                } else {
                    for (i, case) in cases.iter().enumerate() {
                        let next_comparison = if i + 1 < cases.len() {
                            self.context
                                .append_basic_block(fn_val, &format!("switch.next.{}", i))
                        } else {
                            default_block.unwrap_or(end_block)
                        };

                        // Coerce an integer-literal case to the subject's width so the
                        // comparison does not mix, say, an `i64` subject with an `i32`
                        // literal. Enum subjects already share the member's repr.
                        let case_val = if is_integer_type(&subject_type) {
                            self.emit_expr_as(&case.value, &subject_type)?
                        } else {
                            self.emit_expr(&case.value)?
                        };
                        let eq = self
                            .builder
                            .build_int_compare(
                                IntPredicate::EQ,
                                subject_int,
                                case_val.into_int_value(),
                                &format!("switch.cmp.{}", i),
                            )
                            .unwrap();
                        self.builder
                            .build_conditional_branch(eq, case_blocks[i], next_comparison)
                            .unwrap();
                        if i + 1 < cases.len() {
                            self.builder.position_at_end(next_comparison);
                        }
                    }
                    if cases.is_empty() {
                        self.builder
                            .build_unconditional_branch(default_block.unwrap_or(end_block))
                            .unwrap();
                    }
                }

                self.push_break_target(end_block);
                for (i, case) in cases.iter().enumerate() {
                    self.builder.position_at_end(case_blocks[i]);
                    self.push_scope();
                    for stmt in &case.body {
                        if self.current_block_terminated() {
                            break;
                        }
                        self.emit_stmt(stmt, fn_val)?;
                    }
                    self.pop_scope();
                    if !self.current_block_terminated() {
                        let fallthrough = if default_index == &Some(i + 1) {
                            default_block.expect("switch default index must have a block")
                        } else {
                            case_blocks.get(i + 1).copied().unwrap_or(end_block)
                        };
                        self.builder
                            .build_unconditional_branch(fallthrough)
                            .unwrap();
                    }
                }

                if let (Some(default_body), Some(default_block)) = (default, default_block) {
                    self.builder.position_at_end(default_block);
                    self.push_scope();
                    for stmt in default_body {
                        if self.current_block_terminated() {
                            break;
                        }
                        self.emit_stmt(stmt, fn_val)?;
                    }
                    self.pop_scope();
                    if !self.current_block_terminated() {
                        let fallthrough = case_blocks
                            .get(default_index.expect("switch default must have an index"))
                            .copied()
                            .unwrap_or(end_block);
                        self.builder
                            .build_unconditional_branch(fallthrough)
                            .unwrap();
                    }
                }
                self.pop_break_target();

                self.builder.position_at_end(end_block);
                Ok(())
            }
            StmtKind::Throw(expr) => {
                self.emit_throw(expr, fn_val)?;
                Ok(())
            }

            StmtKind::TryCatch {
                try_body,
                catch_binding,
                catch_type,
                catch_type_span: _,
                catch_body,
                finally_body,
            } => self.emit_try_catch(
                try_body,
                catch_binding,
                catch_type,
                catch_body,
                finally_body.as_deref(),
                fn_val,
            ),

            StmtKind::Match {
                expr,
                arms,
                default,
            } => {
                let subject_type = self
                    .expr_type_hint(expr)
                    .ok_or_else(|| "error: cannot infer type for match expression".to_string())?;
                let is_string_match = subject_type == Type::Str;

                let subject = self.emit_expr(expr)?;
                // The `match` subject has the same contract as a `switch`
                // subject: nested temporaries are released here, while an
                // owned subject itself must outlive every comparison and arm.
                // Move its release plan into a synthetic lexical binding so
                // ordinary scope cleanup releases it both at `match.end` and
                // on an early return/throw from an arm. Merely forgetting the
                // pending entry kept the value alive but leaked it afterward.
                let subject_release = self.take_owned_native_result(subject);
                self.discard_owned_native_result();
                self.push_scope();
                if let Some(plan) = subject_release {
                    const MATCH_SUBJECT: &str = "<match subject>";
                    let subject_slot =
                        self.entry_alloca(self.llvm_type(&subject_type), "match.owned.subject")?;
                    self.builder
                        .build_store(subject_slot, subject)
                        .map_err(|error| error.to_string())?;
                    self.store_var(MATCH_SUBJECT, subject_slot, subject_type.clone());
                    if let Some(scope) = self.owned_native_vars.last_mut() {
                        scope.insert(MATCH_SUBJECT.to_string(), plan);
                    }
                }

                let end_block = self.context.append_basic_block(fn_val, "match.end");
                let parent = self.builder.get_insert_block().unwrap();
                let mut current_cont = parent;

                for (i, arm) in arms.iter().enumerate() {
                    let body_block = self
                        .context
                        .append_basic_block(fn_val, &format!("match.arm.{}", i));
                    let next_block = if i < arms.len() - 1 || default.is_some() {
                        self.context
                            .append_basic_block(fn_val, &format!("match.next.{}", i))
                    } else {
                        end_block
                    };

                    self.builder.position_at_end(current_cont);

                    if let MatchPattern::Array { elements, .. } = &arm.pattern {
                        let array_type = self
                            .expr_type_hint(expr)
                            .map(|ty| self.resolve_type(&ty))
                            .ok_or_else(|| {
                                "error: cannot infer type for array match expression".to_string()
                            })?;
                        let Type::Array(element_type) = transparent_codegen_type(&array_type)
                        else {
                            return Err(format!(
                                "error: array match pattern requires an array subject, found `{array_type}`"
                            ));
                        };
                        let element_type = element_type.as_ref().clone();
                        let has_rest = elements.last().is_some_and(MatchArrayElement::is_rest);
                        let required = elements.len() - usize::from(has_rest);
                        let length = self
                            .builder
                            .build_extract_value(
                                subject.into_struct_value(),
                                1,
                                &format!("match.array.{i}.length"),
                            )
                            .map_err(|error| error.to_string())?
                            .into_int_value();
                        let length_matches = self
                            .builder
                            .build_int_compare(
                                if has_rest {
                                    IntPredicate::UGE
                                } else {
                                    IntPredicate::EQ
                                },
                                length,
                                self.context.i64_type().const_int(required as u64, false),
                                &format!("match.array.{i}.length.matches"),
                            )
                            .map_err(|error| error.to_string())?;
                        let bindings_block = self
                            .context
                            .append_basic_block(fn_val, &format!("match.array.bindings.{i}"));
                        let guard_block = self
                            .context
                            .append_basic_block(fn_val, &format!("match.array.guard.{i}"));
                        self.builder
                            .build_conditional_branch(length_matches, bindings_block, next_block)
                            .map_err(|error| error.to_string())?;

                        self.builder.position_at_end(bindings_block);
                        self.push_scope();
                        let mut rest_cleanup = None;
                        let data = self
                            .builder
                            .build_extract_value(
                                subject.into_struct_value(),
                                0,
                                &format!("match.array.{i}.data"),
                            )
                            .map_err(|error| error.to_string())?
                            .into_pointer_value();
                        let mut literals_match = self.context.bool_type().const_all_ones();
                        for (element_index, element) in elements.iter().enumerate() {
                            if element.is_rest() {
                                if let MatchPattern::Binding(name) = &element.pattern {
                                    let subject_slot = self.entry_alloca(
                                        self.llvm_type(&array_type),
                                        "match.array.rest.subject",
                                    )?;
                                    self.builder
                                        .build_store(subject_slot, subject)
                                        .map_err(|error| error.to_string())?;
                                    let output =
                                        self.entry_alloca(self.llvm_type(&array_type), name)?;
                                    let status = self.emit_array_slice_into(
                                        subject_slot,
                                        output,
                                        self.context
                                            .i64_type()
                                            .const_int(element_index as u64, false),
                                        length,
                                        self.llvm_type(&element_type).size_of().ok_or_else(
                                            || {
                                                "error: array element has no native size"
                                                    .to_string()
                                            },
                                        )?,
                                        matches!(
                                            transparent_codegen_type(&element_type),
                                            Type::Str
                                        ),
                                    )?;
                                    self.emit_abort_if_negative(
                                        status,
                                        "array match rest",
                                        "match.array.rest",
                                    )?;
                                    if !matches!(transparent_codegen_type(&element_type), Type::Str)
                                        && !self.resolve_type(&element_type).is_copy()
                                    {
                                        let clone_element =
                                            self.emit_array_element_clone(&element_type)?;
                                        let own_elements = self.declare_libc_fn(
                                            "tyrus_array_own_elements",
                                            &[
                                                self.context
                                                    .ptr_type(inkwell::AddressSpace::default())
                                                    .into(),
                                                self.context.i64_type().into(),
                                                self.context
                                                    .ptr_type(inkwell::AddressSpace::default())
                                                    .into(),
                                            ],
                                            Some(self.context.i32_type().into()),
                                        );
                                        let clone_status = self
                                            .builder
                                            .build_call(
                                                own_elements,
                                                &[
                                                    output.into(),
                                                    self.llvm_type(&element_type)
                                                        .size_of()
                                                        .unwrap()
                                                        .into(),
                                                    clone_element
                                                        .as_global_value()
                                                        .as_pointer_value()
                                                        .into(),
                                                ],
                                                "match_array_rest_own_elements",
                                            )
                                            .unwrap()
                                            .try_as_basic_value()
                                            .basic()
                                            .unwrap()
                                            .into_int_value();
                                        self.emit_abort_if_negative(
                                            clone_status,
                                            "array match rest clone",
                                            "match.array.rest.clone",
                                        )?;
                                    }
                                    let value = self
                                        .builder
                                        .build_load(
                                            self.llvm_type(&array_type),
                                            output,
                                            "match.array.rest.value",
                                        )
                                        .map_err(|error| error.to_string())?;
                                    self.record_owned_native_result(value, array_type.clone());
                                    self.store_var(name, output, array_type.clone());
                                    self.transfer_owned_native_result(name, value);
                                    rest_cleanup = Some(output);
                                }
                                break;
                            }
                            let slot = unsafe {
                                self.builder.build_gep(
                                    self.llvm_type(&element_type),
                                    data,
                                    &[self
                                        .context
                                        .i64_type()
                                        .const_int(element_index as u64, false)],
                                    &format!("match.array.{i}.element.{element_index}"),
                                )
                            }
                            .map_err(|error| error.to_string())?;
                            if let MatchPattern::Lit(literal) = &element.pattern {
                                let value = self
                                    .builder
                                    .build_load(
                                        self.llvm_type(&element_type),
                                        slot,
                                        "match.array.literal.value",
                                    )
                                    .map_err(|error| error.to_string())?;
                                let literal_value = self.emit_expr_as(literal, &element_type)?;
                                let equals =
                                    if matches!(transparent_codegen_type(&element_type), Type::Str)
                                    {
                                        self.emit_string_equality(
                                            value.into_struct_value(),
                                            literal_value.into_struct_value(),
                                            true,
                                        )?
                                        .into_int_value()
                                    } else {
                                        self.emit_comparison(
                                            value,
                                            literal_value,
                                            IntPredicate::EQ,
                                            inkwell::FloatPredicate::OEQ,
                                            &format!("match.array.{i}.literal.{element_index}"),
                                        )?
                                        .into_int_value()
                                    };
                                literals_match = self
                                    .builder
                                    .build_and(literals_match, equals, "match.array.literals")
                                    .map_err(|error| error.to_string())?;
                            }
                            if let MatchPattern::Binding(name) = &element.pattern {
                                self.store_var(name, slot, element_type.clone());
                            }
                        }
                        let failed_pattern_block = rest_cleanup.map(|_| {
                            self.context.append_basic_block(
                                fn_val,
                                &format!("match.array.rest.cleanup.{i}"),
                            )
                        });
                        let failed_pattern_target = failed_pattern_block.unwrap_or(next_block);
                        self.builder
                            .build_conditional_branch(
                                literals_match,
                                guard_block,
                                failed_pattern_target,
                            )
                            .map_err(|error| error.to_string())?;
                        self.builder.position_at_end(guard_block);
                        let guard_matches = if let Some(guard) = &arm.guard {
                            self.emit_expr(guard)?.into_int_value()
                        } else {
                            self.context.bool_type().const_all_ones()
                        };
                        self.builder
                            .build_conditional_branch(
                                guard_matches,
                                body_block,
                                failed_pattern_target,
                            )
                            .map_err(|error| error.to_string())?;

                        if let (Some(cleanup_block), Some(output)) =
                            (failed_pattern_block, rest_cleanup)
                        {
                            self.builder.position_at_end(cleanup_block);
                            let value = self
                                .builder
                                .build_load(
                                    self.llvm_type(&array_type),
                                    output,
                                    "match.array.rest.cleanup.value",
                                )
                                .map_err(|error| error.to_string())?;
                            self.emit_owned_native_value_free(value, &array_type);
                            self.builder
                                .build_unconditional_branch(next_block)
                                .map_err(|error| error.to_string())?;
                        }

                        self.builder.position_at_end(body_block);
                        for stmt in &arm.body {
                            if self.current_block_terminated() {
                                break;
                            }
                            self.emit_stmt(stmt, fn_val)?;
                        }
                        self.pop_scope();
                        if !self.current_block_terminated() {
                            self.builder.build_unconditional_branch(end_block).unwrap();
                        }
                        current_cont = next_block;
                        continue;
                    }

                    let condition = self.emit_match_condition(
                        &arm.pattern,
                        &arm.guard,
                        expr,
                        subject,
                        is_string_match,
                        i,
                    )?;
                    self.builder
                        .build_conditional_branch(condition, body_block, next_block)
                        .unwrap();

                    self.builder.position_at_end(body_block);
                    self.push_scope();
                    for stmt in &arm.body {
                        if self.current_block_terminated() {
                            break;
                        }
                        self.emit_stmt(stmt, fn_val)?;
                    }
                    self.pop_scope();
                    if !self.current_block_terminated() {
                        self.builder.build_unconditional_branch(end_block).unwrap();
                    }

                    current_cont = next_block;
                }

                if let Some(default_body) = default {
                    self.builder.position_at_end(current_cont);
                    self.push_scope();
                    for stmt in default_body {
                        if self.current_block_terminated() {
                            break;
                        }
                        self.emit_stmt(stmt, fn_val)?;
                    }
                    self.pop_scope();
                    if !self.current_block_terminated() {
                        self.builder.build_unconditional_branch(end_block).unwrap();
                    }
                }

                self.builder.position_at_end(end_block);
                self.pop_scope();
                Ok(())
            }
        }
    }

    pub(super) fn replace_async_string_local(
        &mut self,
        function: FunctionValue<'ctx>,
        name: &str,
        slot: PointerValue<'ctx>,
        ownership: PointerValue<'ctx>,
        value: StructValue<'ctx>,
        new_owned: bool,
    ) {
        let old_owned = self
            .builder
            .build_load(
                self.context.bool_type(),
                ownership,
                &format!("async.local.{name}.old.owned"),
            )
            .unwrap()
            .into_int_value();
        let release = self
            .context
            .append_basic_block(function, "release.reassigned.async.string");
        let store = self
            .context
            .append_basic_block(function, "store.reassigned.async.string");
        self.builder
            .build_conditional_branch(old_owned, release, store)
            .unwrap();
        self.builder.position_at_end(release);
        let old_value = self
            .builder
            .build_load(
                self.string_abi_type(),
                slot,
                &format!("async.local.{name}.old"),
            )
            .unwrap()
            .into_struct_value();
        self.emit_string_release(old_value)
            .expect("releasing a superseded string is always emittable");
        self.builder.build_unconditional_branch(store).unwrap();
        self.builder.position_at_end(store);
        self.builder.build_store(slot, value).unwrap();
        self.builder
            .build_store(
                ownership,
                self.context.bool_type().const_int(new_owned as u64, false),
            )
            .unwrap();
    }

    pub(super) fn replace_async_copy_array_local(
        &mut self,
        function: FunctionValue<'ctx>,
        name: &str,
        slot: PointerValue<'ctx>,
        value: StructValue<'ctx>,
    ) {
        let array_type = value.get_type();
        let old_value = self
            .builder
            .build_load(array_type, slot, &format!("async.local.{name}.old"))
            .unwrap()
            .into_struct_value();
        let old_data = self
            .builder
            .build_extract_value(old_value, 0, &format!("async.local.{name}.old.data"))
            .unwrap()
            .into_pointer_value();
        let release = self
            .context
            .append_basic_block(function, "release.reassigned.async.array");
        let store = self
            .context
            .append_basic_block(function, "store.reassigned.async.array");
        let present = self
            .builder
            .build_is_not_null(old_data, &format!("async.local.{name}.old.present"))
            .unwrap();
        self.builder
            .build_conditional_branch(present, release, store)
            .unwrap();
        self.builder.position_at_end(release);
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let free = self.declare_libc_fn("free", &[pointer.into()], None);
        self.builder
            .build_call(free, &[old_data.into()], "")
            .unwrap();
        self.builder.build_unconditional_branch(store).unwrap();
        self.builder.position_at_end(store);
        self.builder.build_store(slot, value).unwrap();
    }

    pub(super) fn normalize_async_string_array_for_mutation(
        &mut self,
        function: FunctionValue<'ctx>,
        name: &str,
        slot: PointerValue<'ctx>,
        ownership: PointerValue<'ctx>,
        ty: &Type,
    ) -> Result<(), String> {
        let mode = self
            .builder
            .build_load(
                self.context.i8_type(),
                ownership,
                &format!("async.local.{name}.array.mutation.ownership"),
            )
            .unwrap()
            .into_int_value();
        let shallow = self
            .builder
            .build_int_compare(
                inkwell::IntPredicate::EQ,
                mode,
                self.context.i8_type().const_int(1, false),
                &format!("async.local.{name}.array.mutation.shallow"),
            )
            .unwrap();
        let normalize = self
            .context
            .append_basic_block(function, "normalize.async.string.array.for.mutation");
        let ready = self
            .context
            .append_basic_block(function, "mutate.async.string.array");
        self.builder
            .build_conditional_branch(shallow, normalize, ready)
            .unwrap();

        self.builder.position_at_end(normalize);
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let array_type = self.llvm_type(ty);
        let cloned = self
            .builder
            .build_alloca(array_type, "async.string.array.mutation.clone")
            .unwrap();
        let clone = self.declare_libc_fn(
            "tyrus_array_clone_strings",
            &[pointer.into(), pointer.into()],
            Some(self.context.i32_type().into()),
        );
        let status = self
            .builder
            .build_call(
                clone,
                &[slot.into(), cloned.into()],
                "async.string.array.mutation.clone.status",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();
        self.emit_abort_if_negative(status, "async string-array mutation", "async.string.array")?;
        let previous = self
            .builder
            .build_load(array_type, slot, "async.string.array.mutation.previous")
            .unwrap()
            .into_struct_value();
        let previous_data = self
            .builder
            .build_extract_value(previous, 0, "async.string.array.mutation.previous.data")
            .unwrap()
            .into_pointer_value();
        let free = self.declare_libc_fn("free", &[pointer.into()], None);
        self.builder
            .build_call(free, &[previous_data.into()], "")
            .unwrap();
        let cloned_value = self
            .builder
            .build_load(array_type, cloned, "async.string.array.mutation.cloned")
            .unwrap();
        self.builder.build_store(slot, cloned_value).unwrap();
        self.builder
            .build_store(ownership, self.context.i8_type().const_int(2, false))
            .unwrap();
        self.builder.build_unconditional_branch(ready).unwrap();
        self.builder.position_at_end(ready);
        Ok(())
    }

    pub(super) fn replace_async_string_array_local(
        &mut self,
        function: FunctionValue<'ctx>,
        name: &str,
        slot: PointerValue<'ctx>,
        ownership: PointerValue<'ctx>,
        value: StructValue<'ctx>,
        new_mode: u64,
    ) {
        let old_mode = self
            .builder
            .build_load(
                self.context.i8_type(),
                ownership,
                &format!("async.local.{name}.array.old.ownership"),
            )
            .unwrap()
            .into_int_value();
        let release_deep = self
            .context
            .append_basic_block(function, "release.reassigned.async.string.array.deep");
        let check_shallow = self
            .context
            .append_basic_block(function, "check.reassigned.async.string.array.shallow");
        let release_shallow = self
            .context
            .append_basic_block(function, "release.reassigned.async.string.array.shallow");
        let store = self
            .context
            .append_basic_block(function, "store.reassigned.async.string.array");
        let deep = self
            .builder
            .build_int_compare(
                inkwell::IntPredicate::EQ,
                old_mode,
                self.context.i8_type().const_int(2, false),
                &format!("async.local.{name}.array.old.deep"),
            )
            .unwrap();
        self.builder
            .build_conditional_branch(deep, release_deep, check_shallow)
            .unwrap();
        self.builder.position_at_end(release_deep);
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let drop_owned =
            self.declare_libc_fn("tyrus_array_drop_string_contents", &[pointer.into()], None);
        self.builder
            .build_call(drop_owned, &[slot.into()], "")
            .unwrap();
        self.builder.build_unconditional_branch(store).unwrap();
        self.builder.position_at_end(check_shallow);
        let shallow = self
            .builder
            .build_int_compare(
                inkwell::IntPredicate::EQ,
                old_mode,
                self.context.i8_type().const_int(1, false),
                &format!("async.local.{name}.array.old.shallow"),
            )
            .unwrap();
        self.builder
            .build_conditional_branch(shallow, release_shallow, store)
            .unwrap();
        self.builder.position_at_end(release_shallow);
        let old_value = self
            .builder
            .build_load(
                value.get_type(),
                slot,
                &format!("async.local.{name}.array.old"),
            )
            .unwrap()
            .into_struct_value();
        let old_data = self
            .builder
            .build_extract_value(old_value, 0, &format!("async.local.{name}.array.old.data"))
            .unwrap()
            .into_pointer_value();
        let free = self.declare_libc_fn("free", &[pointer.into()], None);
        self.builder
            .build_call(free, &[old_data.into()], "")
            .unwrap();
        self.builder.build_unconditional_branch(store).unwrap();
        self.builder.position_at_end(store);
        self.builder.build_store(slot, value).unwrap();
        self.builder
            .build_store(ownership, self.context.i8_type().const_int(new_mode, false))
            .unwrap();
    }

    pub(super) fn emit_logical_assignment(
        &mut self,
        name: &str,
        op: &AssignOp,
        value: &Expr,
        function: FunctionValue<'ctx>,
    ) -> Result<(), String> {
        let (pointer, target_type) = self
            .load_var(name)
            .ok_or_else(|| format!("internal: variable `{name}` not found in codegen"))?;
        let current = self
            .builder
            .build_load(self.llvm_type(&target_type), pointer, name)
            .unwrap();
        let assign_block = self.context.append_basic_block(function, "logical.assign");
        let continue_block = self
            .context
            .append_basic_block(function, "logical.continue");

        let assign_when_true = match op {
            AssignOp::AndAssign => current.into_int_value(),
            AssignOp::OrAssign => self
                .builder
                .build_not(current.into_int_value(), "logical.not")
                .unwrap(),
            AssignOp::NullCoalesceAssign => self
                .builder
                .build_is_null(current.into_pointer_value(), "is_null")
                .unwrap(),
            _ => unreachable!(),
        };
        self.builder
            .build_conditional_branch(assign_when_true, assign_block, continue_block)
            .unwrap();

        self.builder.position_at_end(assign_block);
        let assigned = self.emit_expr_as(value, &target_type)?;
        self.builder.build_store(pointer, assigned).unwrap();
        self.builder
            .build_unconditional_branch(continue_block)
            .unwrap();

        self.builder.position_at_end(continue_block);
        Ok(())
    }

    pub(super) fn current_block_terminated(&self) -> bool {
        self.builder
            .get_insert_block()
            .and_then(|block| block.get_terminator())
            .is_some()
    }

    pub(super) fn emit_do_while(
        &mut self,
        cond: &Expr,
        body: &[Stmt],
        fn_val: FunctionValue<'ctx>,
    ) -> Result<(), String> {
        let body_bb = self.context.append_basic_block(fn_val, "dowhile.body");
        let cond_bb = self.context.append_basic_block(fn_val, "dowhile.cond");
        let end_bb = self.context.append_basic_block(fn_val, "dowhile.end");

        self.builder.build_unconditional_branch(body_bb).unwrap();

        self.builder.position_at_end(body_bb);
        self.push_scope();
        self.push_loop_control(cond_bb, end_bb);
        for stmt in body {
            if self.current_block_terminated() {
                break;
            }
            self.emit_stmt(stmt, fn_val)?;
        }
        self.pop_loop_control();
        self.pop_scope();
        if !self.current_block_terminated() {
            self.builder.build_unconditional_branch(cond_bb).unwrap();
        }

        self.builder.position_at_end(cond_bb);
        let cond_val = self.emit_condition_value(cond)?;
        // See `emit_while`.
        self.discard_owned_native_result();
        self.builder
            .build_conditional_branch(cond_val, body_bb, end_bb)
            .unwrap();

        self.builder.position_at_end(end_bb);
        Ok(())
    }

    /// The type a `for` counter should be declared with, read off the loop
    /// condition.
    ///
    /// This is the code generation half of `TypeChecker::for_index_hint`, which
    /// carries the rationale. The two must answer identically for every loop:
    /// the checker does not write the counter's inferred type back into the
    /// AST, so a disagreement here is not a diagnostic but an `i32` counter
    /// compared against a `usize` bound in the emitted IR. Keep the shapes
    /// matched below in step with that function.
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

    /// The type of a `for` bound, resolved from the variables in scope alone.
    /// The checker's `for_bound_type` recognises exactly these shapes.
    fn for_bound_type(&self, expr: &Expr) -> Option<Type> {
        match expr.kind() {
            ExprKind::Ident(name) => {
                let (_, ty) = self.load_var(name)?;
                Some(transparent_codegen_type(&ty).clone())
            }
            ExprKind::FieldAccess { object, field }
                if matches!(field.as_str(), "length" | "capacity") =>
            {
                let object_ty = self.for_bound_type(object)?;
                matches!(object_ty, Type::Array(_) | Type::Tuple(_) | Type::Str)
                    .then_some(Type::Usize)
            }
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

    /// The single element type a tuple exposes when iterated. The uniform/mixed
    /// rule itself lives in `tyrus_core` so the checker, codegen and the LSP all
    /// agree; here we only resolve aliases first and turn a mixed tuple into a
    /// codegen error, because the union representation is not lowered yet.
    pub(super) fn tuple_iteration_element_type(&self, elements: &[Type]) -> Result<Type, String> {
        let resolved = elements
            .iter()
            .map(|element| self.resolve_type(element))
            .collect::<Vec<_>>();
        match tyrus_core::type_checker::tuple_sequence(&resolved) {
            TupleSequence::Uniform { element } => Ok(element),
            TupleSequence::Mixed { .. } => Err(
                "error: iterating a tuple whose positions have different types is not supported yet"
                    .to_string(),
            ),
            TupleSequence::Empty => Err("error: cannot iterate an empty tuple".to_string()),
        }
    }

    pub(super) fn emit_if_stmt(
        &mut self,
        cond: &Expr,
        then_block: &[Stmt],
        else_block: Option<&[Stmt]>,
        fn_val: FunctionValue<'ctx>,
    ) -> Result<(), String> {
        let typeof_narrowing = Self::detect_typeof_narrowing(cond);
        let is_narrowing = Self::detect_is_narrowing(cond);
        let optional_narrowing = Self::detect_optional_presence_narrowing(cond);
        let optional_path_narrowing =
            codegen_expression_path(cond).filter(|path| path.contains('.'));
        let result_narrowing = Self::detect_result_narrowing(cond);
        let discriminant_narrowing = self.detect_discriminant_narrowing(cond);
        let cond_val = if let Some(narrowing) = &discriminant_narrowing {
            self.emit_discriminant_condition(narrowing)?
        } else {
            self.emit_condition_value(cond)?
        };
        // `pending_owned_native_results` is a single flat, compile-time list:
        // whichever statement's own end-of-statement discard happens to run
        // *next* is the one that emits the `free` for anything still on it,
        // wherever that statement's own codegen lands. Left un-flushed here,
        // a temporary the condition alone produced (`(x ?? "z").length > 99`
        // clones the fallback/present branch into a fresh owned string) is
        // "freed" by the first statement inside `then`/`else` that happens to
        // discard, landing the `free` inside a block only one runtime branch
        // ever reaches, every other branch leaks it every time it is taken,
        // confirmed by dumping IR: the `free` existed only in the `then`
        // block, and `else` (this project's `??`-in-`if` leak corpus entry,
        // was `2` B/iter, always took that path in the reproduction) branched
        // straight to `merge` with nothing releasing the phi result at all.
        // Flushing right here, before `then_bb`/`else_bb` exist, puts the
        // `free` (if any) in the block both branches originate from, it runs
        // exactly once, regardless of which one is taken.
        self.discard_owned_native_result();

        let then_bb = self.context.append_basic_block(fn_val, "then");
        let else_bb = self.context.append_basic_block(fn_val, "else");
        let merge_bb = self.context.append_basic_block(fn_val, "merge");

        self.builder
            .build_conditional_branch(cond_val, then_bb, else_bb)
            .unwrap();

        // then
        self.builder.position_at_end(then_bb);
        self.push_scope();
        if let Some((name, type_name, type_in_then)) = &typeof_narrowing {
            if let Some(concrete) = self.typeof_branch_type(name, type_name, *type_in_then) {
                self.store_concrete_type(name, concrete);
            }
        }
        if let Some((name, target, target_in_then)) = &is_narrowing {
            if !self.apply_error_subtype_narrowing(name, target, *target_in_then) {
                if let Some(concrete) = self.is_branch_type(name, target, *target_in_then) {
                    self.store_concrete_type(name, concrete);
                }
            }
        }
        if let Some(name) = &optional_narrowing {
            if let Some(concrete) = self.optional_present_type(name) {
                self.store_concrete_type(name, concrete);
            }
        }
        if let Some(path) = &optional_path_narrowing {
            // Matches what the checker recorded for the same condition. Its
            // guard on an immutable root is what makes this sound; here the
            // path only has to be read back.
            if let Some(scope) = self.narrowed_paths.last_mut() {
                scope.insert(path.clone());
            }
        }
        if let Some((name, success_in_then)) = &result_narrowing {
            if *success_in_then {
                if let Some(concrete) = self.result_success_type(name) {
                    self.store_concrete_type(name, concrete);
                }
            } else if let Some(concrete) = self.result_error_type(name) {
                self.store_concrete_type(name, concrete);
            }
        }
        if let Some(narrowing) = &discriminant_narrowing {
            if let Some(concrete) = self.discriminant_branch_type(
                &narrowing.name,
                &narrowing.field,
                &narrowing.literal,
                narrowing.matches_in_then,
            ) {
                self.store_concrete_type(&narrowing.name, concrete);
            }
        }
        for stmt in then_block {
            self.emit_stmt(stmt, fn_val)?;
        }
        self.pop_scope();
        if self
            .builder
            .get_insert_block()
            .and_then(|b| b.get_terminator())
            .is_none()
        {
            self.builder.build_unconditional_branch(merge_bb).unwrap();
        }

        // else
        self.builder.position_at_end(else_bb);
        if let Some(else_stmts) = else_block {
            self.push_scope();
            if let Some((name, success_in_then)) = &result_narrowing {
                if !*success_in_then {
                    if let Some(concrete) = self.result_success_type(name) {
                        self.store_concrete_type(name, concrete);
                    }
                } else if let Some(concrete) = self.result_error_type(name) {
                    self.store_concrete_type(name, concrete);
                }
            }
            if let Some((name, type_name, type_in_then)) = &typeof_narrowing {
                if let Some(concrete) = self.typeof_branch_type(name, type_name, !*type_in_then) {
                    self.store_concrete_type(name, concrete);
                }
            }
            if let Some((name, target, target_in_then)) = &is_narrowing {
                if !self.apply_error_subtype_narrowing(name, target, !*target_in_then) {
                    if let Some(concrete) = self.is_branch_type(name, target, !*target_in_then) {
                        self.store_concrete_type(name, concrete);
                    }
                }
            }
            if let Some(narrowing) = &discriminant_narrowing {
                if let Some(concrete) = self.discriminant_branch_type(
                    &narrowing.name,
                    &narrowing.field,
                    &narrowing.literal,
                    !narrowing.matches_in_then,
                ) {
                    self.store_concrete_type(&narrowing.name, concrete);
                }
            }
            for stmt in else_stmts {
                self.emit_stmt(stmt, fn_val)?;
            }
            self.pop_scope();
        }
        if self
            .builder
            .get_insert_block()
            .and_then(|b| b.get_terminator())
            .is_none()
        {
            self.builder.build_unconditional_branch(merge_bb).unwrap();
        }

        self.builder.position_at_end(merge_bb);
        Ok(())
    }

    /// Emits `cond` as an `i1` truth value. Optional conditions are truthy when
    /// present, and Result conditions are truthy for their success variant.
    /// Shared by `if`/`while`/`for`, the ternary condition, `!`, and `&&`/`||`.
    pub(super) fn emit_condition_value(&mut self, cond: &Expr) -> Result<IntValue<'ctx>, String> {
        let value = self.emit_expr(cond)?;
        // A condition is a boolean test: any owned native result it produced,
        // an unbound constructor or method call inside the test, is a
        // temporary by construction, because expression position has no
        // bindings to hand it to. `if`/`while`/`for`/ternary/`&&`/`||`/`!` all
        // funnel through here and none of them released such a temporary, so a
        // `while (BloomFilter(...).contains(...))` leaked its filter handle on
        // every iteration. Freeing here is dominated: by the time the builder
        // is at this point the whole condition (including any short-circuit
        // merge) has been evaluated, and `discard_owned_native_result` is a
        // no-op when nothing is pending (the ordinary `if (x)` case).
        self.discard_owned_native_result();
        if matches!(self.expr_type_hint(cond), Some(Type::Optional(_))) {
            return Ok(self
                .builder
                .build_is_not_null(value.into_pointer_value(), "optional.is_present")
                .unwrap());
        }
        if matches!(self.expr_type_hint(cond), Some(Type::Result { .. })) {
            let tag = self
                .builder
                .build_extract_value(value.into_struct_value(), 0, "result.condition.tag")
                .unwrap()
                .into_int_value();
            return Ok(self
                .builder
                .build_int_compare(
                    IntPredicate::EQ,
                    tag,
                    self.context.i8_type().const_zero(),
                    "result.is_success",
                )
                .unwrap());
        }
        Ok(value.into_int_value())
    }

    /// Records, in the current scope, what a condition proves about the names
    /// it tests.
    ///
    /// The synchronous `if` grew this inline, and the asynchronous one never
    /// grew it at all: inside an `if` whose body awaits, `server.close()` on a
    /// narrowed `HttpServer?` failed to resolve, because the dispatch still saw
    /// the declared optional. Both call this now, so a condition proves the
    /// same thing whichever lowering reads it.
    pub(super) fn apply_condition_narrowing(&mut self, cond: &Expr, in_then: bool) {
        if in_then {
            if let Some(name) = Self::detect_optional_presence_narrowing(cond) {
                if let Some(concrete) = self.optional_present_type(&name) {
                    self.store_concrete_type(&name, concrete);
                }
            }
        }
        if let Some((name, success_in_then)) = Self::detect_result_narrowing(cond) {
            if success_in_then == in_then {
                if let Some(concrete) = self.result_success_type(&name) {
                    self.store_concrete_type(&name, concrete);
                }
            } else if let Some(concrete) = self.result_error_type(&name) {
                self.store_concrete_type(&name, concrete);
            }
        }
        if let Some((name, type_name, type_in_then)) = Self::detect_typeof_narrowing(cond) {
            if let Some(concrete) =
                self.typeof_branch_type(&name, &type_name, type_in_then == in_then)
            {
                self.store_concrete_type(&name, concrete);
            }
        }
        if let Some((name, target, target_in_then)) = Self::detect_is_narrowing(cond) {
            if !self.apply_error_subtype_narrowing(&name, &target, target_in_then == in_then) {
                if let Some(concrete) =
                    self.is_branch_type(&name, &target, target_in_then == in_then)
                {
                    self.store_concrete_type(&name, concrete);
                }
            }
        }
        if let Some(narrowing) = self.detect_discriminant_narrowing(cond) {
            if let Some(concrete) = self.discriminant_branch_type(
                &narrowing.name,
                &narrowing.field,
                &narrowing.literal,
                narrowing.matches_in_then == in_then,
            ) {
                self.store_concrete_type(&narrowing.name, concrete);
            }
        }
    }

    pub(super) fn detect_optional_presence_narrowing(cond: &Expr) -> Option<String> {
        match cond.kind() {
            ExprKind::Ident(name) => Some(name.clone()),
            _ => None,
        }
    }

    pub(super) fn detect_result_narrowing(cond: &Expr) -> Option<(String, bool)> {
        match cond.kind() {
            ExprKind::Ident(name) => Some((name.clone(), true)),
            ExprKind::Not(inner) => match inner.kind() {
                ExprKind::Ident(name) => Some((name.clone(), false)),
                _ => None,
            },
            _ => None,
        }
    }

    /// Whether a field path was proved present by an enclosing condition.
    pub(super) fn path_is_narrowed(&self, path: &str) -> bool {
        self.narrowed_paths.iter().any(|scope| scope.contains(path))
    }

    pub(super) fn optional_present_type(&self, name: &str) -> Option<Type> {
        let (_, ty) = self.load_var(name)?;
        match ty {
            Type::Optional(inner) => Some(*inner),
            _ => None,
        }
    }

    pub(super) fn result_success_type(&self, name: &str) -> Option<Type> {
        let (_, ty) = self.load_var(name)?;
        match self.resolve_type(&ty) {
            Type::Result { success, .. } => Some(*success),
            _ => None,
        }
    }

    /// Detect `typeof var === "typename"` / `typeof var !== "typename"` and
    /// return `(var_name, type_name, type_is_in_then_branch)`.
    fn detect_typeof_narrowing(cond: &Expr) -> Option<(String, String, bool)> {
        let Expr {
            kind: ExprKind::BinOp {
                op, left, right, ..
            },
            ..
        } = cond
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

    /// Detect `value.kind === "tag"` / `value.kind !== "tag"` and return the
    /// variable, discriminant field, literal, and whether matching belongs to
    /// the then branch.
    fn detect_discriminant_narrowing(&self, cond: &Expr) -> Option<DiscriminantNarrowing> {
        let Expr {
            kind: ExprKind::BinOp {
                op, left, right, ..
            },
            ..
        } = cond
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
            ) if Self::is_narrowing_literal(literal) => (object, field, literal),
            (
                literal,
                Expr {
                    kind: ExprKind::FieldAccess { object, field },
                    ..
                },
            ) if Self::is_narrowing_literal(literal) => (object, field, literal),
            _ => return None,
        };
        let name = match object.as_ref().kind() {
            ExprKind::Ident(name) => name.clone(),
            _ => return None,
        };
        let is_union = self
            .load_var(&name)
            .is_some_and(|(_, ty)| matches!(transparent_codegen_type(&ty), Type::Union(_)));
        if !is_union {
            return None;
        }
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
            }
        )
    }

    fn emit_discriminant_condition(
        &self,
        narrowing: &DiscriminantNarrowing,
    ) -> Result<IntValue<'ctx>, String> {
        let (ptr, declared_ty) = self
            .load_var(&narrowing.name)
            .ok_or_else(|| format!("internal: `{}` not in codegen scope", narrowing.name))?;
        let Type::Union(declared_variants) = transparent_codegen_type(&declared_ty) else {
            return Err(format!(
                "error: discriminant narrowing requires a union value, found `{declared_ty}`"
            ));
        };
        let current_ty = self
            .current_union_flow_type(&narrowing.name)
            .unwrap_or_else(|| declared_ty.clone());
        let current_variants = match transparent_codegen_type(&current_ty) {
            Type::Union(variants) => variants.clone(),
            Type::Never => Vec::new(),
            ty => vec![ty.clone()],
        };
        let matching_tags = declared_variants
            .iter()
            .enumerate()
            .filter(|(_, variant)| {
                current_variants.iter().any(|current| {
                    transparent_codegen_type(current) == transparent_codegen_type(variant)
                })
            })
            .filter(|(_, variant)| {
                Self::variant_discriminant_matches(variant, &narrowing.field, &narrowing.literal)
                    == narrowing.matches_in_then
            })
            .map(|(index, _)| index as u64)
            .collect::<Vec<_>>();

        let bool_ty = self.context.bool_type();
        if matching_tags.is_empty() {
            return Ok(bool_ty.const_zero());
        }

        let union_ty = self.union_llvm_type(declared_variants);
        let tag_ptr = self
            .builder
            .build_struct_gep(union_ty, ptr, 0, "union.tag")
            .map_err(|error| format!("union tag gep: {error}"))?;
        let tag = self
            .builder
            .build_load(self.context.i8_type(), tag_ptr, "union.tag.load")
            .map_err(|error| format!("union tag load: {error}"))?
            .into_int_value();

        let mut comparisons = matching_tags.into_iter().map(|tag_index| {
            self.builder
                .build_int_compare(
                    IntPredicate::EQ,
                    tag,
                    self.context.i8_type().const_int(tag_index, false),
                    "union.tag.matches",
                )
                .map_err(|error| format!("union tag compare: {error}"))
        });
        let mut condition = comparisons
            .next()
            .transpose()?
            .unwrap_or_else(|| bool_ty.const_zero());
        for comparison in comparisons {
            condition = self
                .builder
                .build_or(condition, comparison?, "union.tag.any")
                .map_err(|error| format!("union tag or: {error}"))?;
        }
        Ok(condition)
    }

    /// `x is T` / `x not is T` on a local: the name, the type checked, and
    /// whether the check holds in the `then` branch.
    fn detect_is_narrowing(cond: &Expr) -> Option<(String, Type, bool)> {
        let (inner, holds_in_then) = match cond.kind() {
            ExprKind::Not(inner) => (inner.as_ref(), false),
            _ => (cond, true),
        };
        let ExprKind::Is { expr, ty } = inner.kind() else {
            return None;
        };
        let ExprKind::Ident(name) = expr.kind() else {
            return None;
        };
        Some((name.clone(), ty.clone(), holds_in_then))
    }

    /// The type a union local has in a branch of `x is T`: the variants `T`
    /// matches when the check holds, the others when it does not. Uses the
    /// same match as `emit_is`, so the branch reads the variant the tag chose.
    fn is_branch_type(&self, name: &str, target: &Type, holds_in_branch: bool) -> Option<Type> {
        let current_ty = self.current_union_flow_type(name)?;
        match transparent_codegen_type(&current_ty) {
            Type::Union(variants) => {
                let narrowed = variants
                    .iter()
                    .filter(|variant| self.types_assignable(variant, target) == holds_in_branch)
                    .cloned()
                    .collect::<Vec<_>>();
                Self::type_from_narrowed_variants(narrowed)
            }
            _ => None,
        }
    }

    fn typeof_branch_type(
        &self,
        name: &str,
        type_name: &str,
        type_in_branch: bool,
    ) -> Option<Type> {
        let current_ty = self.current_union_flow_type(name)?;
        match transparent_codegen_type(&current_ty) {
            Type::Union(variants) => {
                let narrowed = variants
                    .iter()
                    .filter(|variant| {
                        (Self::type_string_for_variant(variant) == type_name) == type_in_branch
                    })
                    .cloned()
                    .collect::<Vec<_>>();
                // A branch no variant reaches (`typeof value === "object"` on an
                // `unknown`, which holds only scalars) keeps the declared type:
                // `never` has no representation to read the value as, and the
                // type checker leaves such a binding at its declared type too.
                Self::type_from_narrowed_variants(narrowed).filter(|ty| !matches!(ty, Type::Never))
            }
            ty if type_in_branch && Self::type_string_for_variant(ty) == type_name => {
                Some(ty.clone())
            }
            _ => None,
        }
    }

    fn discriminant_branch_type(
        &self,
        name: &str,
        field: &str,
        literal: &Expr,
        matches_branch: bool,
    ) -> Option<Type> {
        let current_ty = self.current_union_flow_type(name)?;
        let Type::Union(variants) = transparent_codegen_type(&current_ty) else {
            return None;
        };
        let narrowed = variants
            .iter()
            .filter(|variant| {
                Self::variant_discriminant_matches(variant, field, literal) == matches_branch
            })
            .cloned()
            .collect::<Vec<_>>();
        Self::type_from_narrowed_variants(narrowed)
    }

    fn current_union_flow_type(&self, name: &str) -> Option<Type> {
        self.load_concrete_type(name)
            .or_else(|| self.load_var(name).map(|(_, ty)| ty))
    }

    fn variant_discriminant_matches(variant: &Type, field: &str, literal: &Expr) -> bool {
        let Type::Object(fields) = transparent_codegen_type(variant) else {
            return false;
        };
        let Some(field_ty) = fields
            .iter()
            .find(|candidate| candidate.name == field)
            .map(field_storage_type)
        else {
            return false;
        };
        matches!(transparent_codegen_type(&field_ty), Type::Lit(expected) if Self::literal_expr_matches(expected, literal))
    }

    fn type_from_narrowed_variants(variants: Vec<Type>) -> Option<Type> {
        match variants.len() {
            0 => Some(Type::Never),
            1 => variants.into_iter().next(),
            _ => Some(Type::Union(variants)),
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
            _ => false,
        }
    }

    pub(super) fn union_variant_for_expr(&self, expr: &Expr, variants: &[Type]) -> Type {
        if matches!(
            expr.kind(),
            ExprKind::ArrayLit(_) | ExprKind::ArrayRepeat { .. }
        ) {
            let mut array_variants = variants
                .iter()
                .filter(|variant| matches!(transparent_codegen_type(variant), Type::Array(_)));
            if let (Some(array), None) = (array_variants.next(), array_variants.next()) {
                return array.clone();
            }
        }
        if let ExprKind::ObjectLit(fields) = expr.kind() {
            if let Some(discriminated) = variants.iter().find(|variant| {
                fields.iter().any(|(field, value)| {
                    Self::is_narrowing_literal(value)
                        && Self::variant_discriminant_matches(variant, field, value)
                })
            }) {
                return discriminated.clone();
            }
        }
        // A literal names its variant exactly, and it has to be asked first.
        // Every string-literal variant erases to `Type::Str`, so the search by
        // erased type below matches the *first* one whatever the value is, it
        // tagged `"pending"` in `"active" | "inactive" | "pending"` as variant
        // 0. That was invisible while the payload carried the text and the tag
        // only chose which renderer to use, all three being `string`; it stops
        // being invisible the moment the tag is the value.
        if matches!(
            expr.kind(),
            ExprKind::StrLit(_)
                | ExprKind::IntLit(_)
                | ExprKind::UIntLit(_)
                | ExprKind::FloatLit(_)
                | ExprKind::BoolLit(_)
        ) {
            if let Some(literal) = variants
                .iter()
                .find(|variant| matches!(variant, Type::Lit(value) if value.kind() == expr.kind()))
            {
                return literal.clone();
            }
        }
        let Some(hint) = self.expr_type_hint(expr) else {
            return variants[0].clone();
        };
        if let Some(exact) = variants
            .iter()
            .find(|variant| transparent_codegen_type(variant) == transparent_codegen_type(&hint))
        {
            return exact.clone();
        }
        if let Some(assignable) = variants
            .iter()
            .find(|variant| can_codegen_assign_to_variant(expr, &hint, variant))
        {
            return assignable.clone();
        }
        variants[0].clone()
    }

    pub(super) fn emit_if_expr(
        &mut self,
        cond: &Expr,
        then_block: &[Stmt],
        else_block: Option<&[Stmt]>,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        // For expression context, we just emit as a statement (no phi nodes in v1)
        let current_fn = self
            .builder
            .get_insert_block()
            .and_then(|b| b.get_parent())
            .ok_or("internal: if expression outside function")?;

        self.emit_if_stmt(cond, then_block, else_block, current_fn)?;
        Ok(self.context.i32_type().const_int(0, false).into())
    }

    /// Writes whether *this* `return`, in a function whose provenance is a
    /// genuine mix (`fn_conditionally_owned_returns`), hands back an
    /// allocation, into the `tyrus.return.owned` TLS bit, read by the caller
    /// right after the call returns.
    ///
    /// Mirrors `returns_owned_container_analysis`'s own per-return check
    /// (`NewMap`/`NewSet` directly, or an `Ident` this scope tracks as an
    /// owned local) rather than sharing it, since that one runs once, ahead of
    /// codegen, over the whole function, and this one runs per `return`
    /// site, over exactly the scope live at that point, `owned_native_vars`
    /// and `conditionally_owned_vars`, which the earlier analysis cannot see
    /// and does not need to, since it works from the source tree alone.
    ///
    /// An `Ident` already tracked in `conditionally_owned_vars` (a `Forwarded`
    /// return, per the static analysis) re-reads *that* binding's own bit
    /// instead of writing a fresh constant: it was itself produced by a
    /// conditionally-owned call, so its true/false is only known at runtime,
    /// not from the shape of this `return`.
    fn emit_conditional_return_owned_bit(&mut self, fn_val: FunctionValue<'ctx>, expr: &Expr) {
        let Ok(name) = fn_val.get_name().to_str() else {
            return;
        };
        if !self.fn_conditionally_owned_returns.contains(name) {
            return;
        }
        let owned_bit = match expr.kind() {
            ExprKind::NewMap { .. } | ExprKind::NewSet { .. } => {
                self.context.bool_type().const_int(1, false)
            }
            ExprKind::Ident(local) => {
                if let Some(bit) = self
                    .conditionally_owned_vars
                    .iter()
                    .rev()
                    .find_map(|scope| scope.get(local))
                    .copied()
                {
                    bit
                } else {
                    let owned = self
                        .owned_native_vars
                        .iter()
                        .rev()
                        .find_map(|scope| scope.get(local))
                        .is_some_and(|plan| *plan == ReleasePlan::Deep);
                    self.context.bool_type().const_int(owned as u64, false)
                }
            }
            _ => self.context.bool_type().const_int(0, false),
        };
        let global = self.get_or_declare_return_owned();
        self.builder
            .build_store(global.as_pointer_value(), owned_bit)
            .unwrap();
    }

    /// Get or create the `@tyrus.return.owned` thread-local global (type:
    /// `i1`). A function in `fn_conditionally_owned_returns` writes this bit
    /// at each `return` (see `emit_conditional_return_owned_bit`) and its
    /// caller reads it immediately after the call, a straight-line load that
    /// dominates everything after, the same discipline the catch-context TLS
    /// above already relies on.
    pub(super) fn get_or_declare_return_owned(&self) -> GlobalValue<'ctx> {
        if let Some(g) = self.module.get_global("tyrus.return.owned") {
            return g;
        }
        let bool_ty = self.context.bool_type();
        let g = self.module.add_global(bool_ty, None, "tyrus.return.owned");
        g.set_initializer(&bool_ty.const_zero());
        g.set_thread_local(true);
        g
    }

    /// Declare `i32 @_setjmp(ptr)` with `returns_twice`.
    pub(super) fn declare_setjmp(&self) -> FunctionValue<'ctx> {
        if let Some(f) = self.module.get_function("_setjmp") {
            return f;
        }
        let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
        let fn_ty = self.context.i32_type().fn_type(&[ptr_ty.into()], false);
        let f = self.module.add_function("_setjmp", fn_ty, None);
        let kind_id = Attribute::get_named_enum_kind_id("returns_twice");
        let attr = self.context.create_enum_attribute(kind_id, 0);
        f.add_attribute(AttributeLoc::Function, attr);
        f
    }

    /// Whether `code` names the module `prefix` stands for: it starts with
    /// `prefix` (`ERR_NET_TIMEOUT` for `ERR_NET_`) or is the module's own
    /// generic code (`ERR_NET`). `code` must not be absent.
    pub(super) fn emit_code_has_prefix(
        &mut self,
        code: StructValue<'ctx>,
        prefix: &str,
    ) -> IntValue<'ctx> {
        let string_type = self.string_abi_type();
        let starts_with = self.declare_libc_fn(
            "tyrus_string_starts_with",
            &[string_type, string_type],
            Some(self.context.i64_type().into()),
        );
        let prefix_value = self.const_string_abi(prefix, "error.code.prefix");
        let answer = self
            .builder
            .build_call(
                starts_with,
                &[code.into(), prefix_value.into()],
                "error.code.starts",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();
        let has_prefix = self
            .builder
            .build_int_compare(
                IntPredicate::NE,
                answer,
                self.context.i64_type().const_zero(),
                "error.code.has_prefix",
            )
            .unwrap();
        let generic = self
            .const_string_abi(prefix.trim_end_matches('_'), "error.code.generic")
            .into_struct_value();
        let is_generic = self
            .emit_string_equals(code, generic, "error.code.is_generic")
            .expect("comparing two strings is always emittable");
        self.builder
            .build_or(has_prefix, is_generic, "error.code.names_module")
            .unwrap()
    }

    /// Settles the pending `promise` as rejected with `rejection`, read from the
    /// thrown `value`. The runtime copies the strings, so `value` keeps owning
    /// what it held.
    pub(super) fn emit_async_reject_call(
        &mut self,
        promise: PointerValue<'ctx>,
        rejection: AsyncRejection<'ctx>,
        value: BasicValueEnum<'ctx>,
    ) -> Result<(), String> {
        let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
        let i32_ty = self.context.i32_type();
        match rejection {
            AsyncRejection::Message(message) => {
                let reject = self.declare_libc_fn(
                    "tyrus_promise_reject_pending",
                    &[ptr_ty.into(), self.string_abi_type()],
                    Some(i32_ty.into()),
                );
                self.builder
                    .build_call(
                        reject,
                        &[promise.into(), message.into()],
                        "async.throw.reject",
                    )
                    .unwrap();
            }
            AsyncRejection::Structured {
                code_index,
                message_index,
            } => {
                // The runtime copies both strings into the rejection, so the
                // thrown value keeps owning what it held.
                let error = value.into_struct_value();
                let code = self
                    .builder
                    .build_extract_value(error, code_index, "async.throw.code")
                    .map_err(|error| error.to_string())?;
                let message = self
                    .builder
                    .build_extract_value(error, message_index, "async.throw.message")
                    .map_err(|error| error.to_string())?;
                let reject = self.declare_libc_fn(
                    "tyrus_promise_reject_pending_structured",
                    &[
                        ptr_ty.into(),
                        self.string_abi_type(),
                        self.string_abi_type(),
                    ],
                    Some(i32_ty.into()),
                );
                self.builder
                    .build_call(
                        reject,
                        &[promise.into(), code.into(), message.into()],
                        "async.throw.reject.structured",
                    )
                    .unwrap();
            }
        }
        Ok(())
    }

    /// `const taken = order.items;` moves the field out of `order`: the new
    /// binding owns what the field owned, and the field is left zeroed so the
    /// release of `order` passes over it. Every release tolerates a zeroed
    /// value, which is what keeps a move on one branch correct when the other
    /// branch leaves the field in place, and what makes writing the field
    /// again release nothing twice. The borrow checker is what refuses a later
    /// read of the moved path.
    fn take_field_moved_by_declaration(
        &mut self,
        binding: &str,
        value: &Expr,
        val: BasicValueEnum<'ctx>,
        ty: &Type,
    ) -> Result<(), String> {
        let ExprKind::FieldAccess { object, field } = value.kind() else {
            return Ok(());
        };
        let declared = self.resolve_type(ty);
        if transparent_codegen_type(&declared).is_copy() {
            return Ok(());
        }
        let Some(root) = field_move_root(value) else {
            return Ok(());
        };
        if self.load_var(root).is_none() {
            return Ok(());
        }
        // An async frame takes its own clone of the value, so the field keeps
        // the original and the release of the whole value frees it.
        if self.async_frame_owns_value(binding) {
            return Ok(());
        }
        let Some(owner_type) = self.expr_type_hint(object).map(|ty| self.resolve_type(&ty)) else {
            return Ok(());
        };
        // A handle's capability getter or a namespace constant has no field
        // storage to take from.
        let Some(storage) = self
            .struct_field_type(&owner_type, field)
            .map(|ty| self.resolve_type(&ty))
        else {
            return Ok(());
        };
        if transparent_codegen_type(&storage) != transparent_codegen_type(&declared) {
            return Ok(());
        }
        if let Some(plan) = self.field_release_plan(value) {
            self.record_owned_native_result_with(val, declared.clone(), plan);
        }
        let (slot, _) = self.emit_place_ptr(value)?;
        let zero = self.llvm_type(&storage).const_zero();
        self.builder
            .build_store(slot, zero)
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    /// How the binding at the root of `place` releases what the field at the
    /// end of it holds, or `None` when that binding does not own it.
    fn field_release_plan(&self, place: &Expr) -> Option<ReleasePlan> {
        match place.kind() {
            ExprKind::Ident(name) => {
                if self.async_frame_owns_value(name) {
                    Some(ReleasePlan::Deep)
                } else {
                    self.owned_native_plan_for(name)
                }
            }
            ExprKind::FieldAccess { object, field } => {
                let parent = self.field_release_plan(object)?;
                let owner_type = self
                    .expr_type_hint(object)
                    .map(|ty| self.resolve_type(&ty))?;
                let index = self.struct_field_index(&owner_type, field)? as usize;
                match parent {
                    ReleasePlan::Deep => Some(ReleasePlan::Deep),
                    ReleasePlan::Fields(plans) => plans
                        .into_iter()
                        .find(|(candidate, _)| *candidate == index)
                        .map(|(_, plan)| plan),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn emit_pending_finally_since(
        &mut self,
        fn_val: FunctionValue<'ctx>,
        depth: usize,
    ) -> Result<(), String> {
        let saved = self.finally_scopes.clone();
        let result = (|| {
            while self.finally_scopes.len() > depth {
                let scope = self
                    .finally_scopes
                    .pop()
                    .expect("internal: missing finally scope");
                for stmt in &scope.body {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(stmt, fn_val)?;
                }
                if self.current_block_terminated() {
                    break;
                }
            }
            Ok(())
        })();
        self.finally_scopes = saved;
        result
    }

    fn return_exit_reason(&self, expr: Option<&Expr>) -> ScopeExitReason {
        match expr.map(Expr::kind) {
            Some(ExprKind::FnCall { callee, .. }) if callee == "Err" => {
                ScopeExitReason::ErrorReturn
            }
            Some(ExprKind::None) if matches!(self.return_types.last(), Some(Type::Optional(_))) => {
                ScopeExitReason::ErrorReturn
            }
            _ => ScopeExitReason::Return,
        }
    }

    fn emit_pending_validation_cleanups_since(&self, depth: usize) {
        for scope in self.validation_cleanup_scopes[depth..].iter().rev() {
            if !scope.transferred {
                self.emit_validation_error_cleanup_slot(scope.error_slot);
            }
        }
    }

    pub(super) fn emit_pending_finally(
        &mut self,
        fn_val: FunctionValue<'ctx>,
        for_throw: bool,
        exiting_loop_depth: Option<usize>,
    ) -> Result<(), String> {
        if self.async_catch_cleanup_scopes.last().is_some_and(|scope| {
            for_throw
                || exiting_loop_depth.is_none()
                || exiting_loop_depth.is_some_and(|depth| depth <= scope.loop_depth)
        }) {
            self.emit_active_async_catch_cleanup(fn_val)?;
        }
        let saved = self.finally_scopes.clone();
        while let Some(scope) = self.finally_scopes.pop() {
            if for_throw && !scope.catches_throw {
                break;
            }
            if exiting_loop_depth.is_some_and(|depth| scope.loop_depth < depth) {
                continue;
            }
            for stmt in &scope.body {
                if self.current_block_terminated() {
                    break;
                }
                self.emit_stmt(stmt, fn_val)?;
            }
            if self.current_block_terminated() {
                break;
            }
        }
        self.finally_scopes = saved;
        Ok(())
    }

    pub(super) fn emit_pending_validation_cleanups(&self, exiting_loop_depth: Option<usize>) {
        for scope in self.validation_cleanup_scopes.iter().rev() {
            if scope.transferred {
                continue;
            }
            if exiting_loop_depth.is_some_and(|depth| scope.loop_depth < depth) {
                continue;
            }
            self.emit_validation_error_cleanup_slot(scope.error_slot);
        }
    }
}

fn can_codegen_assign_to_variant(expr: &Expr, source: &Type, variant: &Type) -> bool {
    let source = transparent_codegen_type(source);
    let variant = transparent_codegen_type(variant);
    if source == variant {
        return true;
    }
    match expr.kind() {
        ExprKind::IntLit(_) => is_integer_type(variant) || is_float_type(variant),
        ExprKind::UIntLit(_) => matches!(variant, Type::U128),
        ExprKind::FloatLit(_) => is_float_type(variant) || is_integer_type(variant),
        _ => {
            (is_integer_type(source) && (is_integer_type(variant) || is_float_type(variant)))
                || (is_float_type(source) && (is_float_type(variant) || is_integer_type(variant)))
        }
    }
}

/// The binary operator implied by a compound assignment operator, or `None`
/// for operators whose lowering is not a plain arithmetic/bitwise combine
/// (`=`, `&&=`, `||=`, `??=`).
fn assign_op_binop(op: &AssignOp) -> Option<BinOp> {
    Some(match op {
        AssignOp::AddAssign => BinOp::Add,
        AssignOp::SubAssign => BinOp::Sub,
        AssignOp::MulAssign => BinOp::Mul,
        AssignOp::DivAssign => BinOp::Div,
        AssignOp::ModAssign => BinOp::Mod,
        AssignOp::PowAssign => BinOp::Pow,
        AssignOp::BitAndAssign => BinOp::BitAnd,
        AssignOp::BitOrAssign => BinOp::BitOr,
        AssignOp::BitXorAssign => BinOp::BitXor,
        AssignOp::ShlAssign => BinOp::Shl,
        AssignOp::ShrAssign => BinOp::Shr,
        AssignOp::UShrAssign => BinOp::UShr,
        AssignOp::Assign
        | AssignOp::AndAssign
        | AssignOp::OrAssign
        | AssignOp::NullCoalesceAssign => return None,
    })
}

/// The dotted path an expression reads, when it is a chain of field reads over
/// a binding. Mirrors the checker's own `expression_path`, which decides which
/// reads it narrows.
pub(super) fn codegen_expression_path(expr: &Expr) -> Option<String> {
    match expr.kind() {
        ExprKind::Ident(name) => Some(name.clone()),
        ExprKind::FieldAccess { object, field } => {
            Some(format!("{}.{field}", codegen_expression_path(object)?))
        }
        _ => None,
    }
}

/// The binding at the root of a chain of field accesses, when the chain is
/// only field accesses down to a name.
fn field_move_root(expr: &Expr) -> Option<&str> {
    match expr.kind() {
        ExprKind::FieldAccess { object, .. } => match object.kind() {
            ExprKind::Ident(name) => Some(name),
            ExprKind::FieldAccess { .. } => field_move_root(object),
            _ => None,
        },
        _ => None,
    }
}
