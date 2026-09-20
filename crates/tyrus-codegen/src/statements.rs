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

    /// Lowers a `Result<T, E>` declaration with an `onfail` handler. The
    /// protected expression is emitted once, then its tag selects either the
    /// success binding or the contextual error binding. The error path is
    /// terminal: after the handler it propagates `Err(error)` through the
    /// ordinary return emitter so defers, errdefers, finally blocks, and
    /// ownership cleanup keep their normal semantics.
    fn emit_result_onfail(
        &mut self,
        _mutable: bool,
        name: &str,
        ty: &Type,
        value: &Expr,
        onfail: &OnFail,
        fn_val: FunctionValue<'ctx>,
    ) -> Result<(), String> {
        let source_ty = self
            .expr_type_hint(value)
            .map(|ty| self.resolve_type(&ty))
            .ok_or("internal: cannot determine the Result type used by `onfail`")?;
        let Type::Result { success, error } = source_ty.clone() else {
            return Err("internal: non-Result `onfail` reached code generation".to_string());
        };
        // The protected initializer has type `Result<T, E>`, whereas the
        // declaration itself binds `T`. Ordinary inference would retain the
        // initializer type here, so infer from the already-resolved success
        // payload instead.
        let success_ty = if matches!(ty, Type::Infer) {
            success.as_ref().clone()
        } else {
            self.resolve_binding_type(ty, Some(value))?
        };
        let variants = vec![success.as_ref().clone(), error.as_ref().clone()];
        let result = self.emit_expr_as(value, &source_ty)?;
        // The Result temporary owns whichever payload its tag selects. The
        // `onfail` branch moves that ownership either into the propagated
        // error or into the success binding, so consume the aggregate's
        // pending plan before ordinary return cleanup can release it.
        let result_release = self.take_owned_native_result(result);
        let result_slot =
            self.native_value_slot(self.llvm_type(&source_ty), result, "onfail.result")?;
        let tag = self.load_union_tag(&variants, result_slot)?;
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: `onfail` outside a function")?;
        let success_block = self.context.append_basic_block(function, "onfail.success");
        let error_block = self.context.append_basic_block(function, "onfail.error");
        let is_success = self
            .builder
            .build_int_compare(
                IntPredicate::EQ,
                tag,
                self.context.i8_type().const_zero(),
                "onfail.is_success",
            )
            .map_err(|error| error.to_string())?;
        self.builder
            .build_conditional_branch(is_success, success_block, error_block)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(error_block);
        self.push_scope();
        let error_value =
            self.load_union_payload(&variants, result_slot, error.as_ref(), "onfail.error.value")?;
        let error_slot = self.entry_alloca(self.llvm_type(error.as_ref()), name)?;
        self.builder.build_store(error_slot, error_value).unwrap();
        self.store_var(name, error_slot, error.as_ref().clone());
        if self.async_owned_value_supported(error.as_ref()) {
            if let Some(plan) = result_release.clone() {
                self.mark_owned_synchronous_value_with(name, plan);
            }
        }
        match &onfail.handler {
            OnFailHandler::Expr(handler) => {
                self.emit_expr_for_side_effects(handler, fn_val)?;
                self.discard_owned_native_result();
            }
            OnFailHandler::Block(handler) => {
                self.push_scope();
                for statement in handler {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, fn_val)?;
                }
                self.pop_scope();
            }
        }
        if !self.current_block_terminated() {
            let implicit_error_return =
                Stmt::synthetic(StmtKind::Return(Some(Expr::synthetic(ExprKind::FnCall {
                    callee: "Err".to_string(),
                    type_args: Vec::new(),
                    args: vec![Expr::synthetic(ExprKind::Ident(name.to_string()))],
                }))));
            self.emit_stmt_kind(&implicit_error_return, fn_val)?;
        }
        self.pop_scope();

        self.builder.position_at_end(success_block);
        if matches!(success_ty, Type::Void) {
            return Ok(());
        }
        let success_value = self.load_union_payload(
            &variants,
            result_slot,
            success.as_ref(),
            "onfail.success.value",
        )?;
        let success_slot = self.entry_alloca(self.llvm_type(&success_ty), name)?;
        self.builder
            .build_store(success_slot, success_value)
            .unwrap();
        self.store_var(name, success_slot, success_ty);
        if self.async_owned_value_supported(success.as_ref()) {
            if let Some(plan) = result_release {
                self.mark_owned_synchronous_value_with(name, plan);
            }
        }
        Ok(())
    }

    /// Lowers a direct synchronous call with one declared exception effect.
    /// This is the declaration-shaped counterpart of `try { call() } catch`:
    /// the success value is stored in the declaration's outer scope while the
    /// catch binding exists only while the `onfail` handler runs.
    fn emit_throwing_onfail(
        &mut self,
        name: &str,
        ty: &Type,
        value: &Expr,
        onfail: &OnFail,
        exception: Type,
        fn_val: FunctionValue<'ctx>,
    ) -> Result<(), String> {
        if !self.async_results.is_empty() {
            return Err("error: `onfail` for async exceptions is not lowered yet".to_string());
        }
        let binding_ty = self.resolve_binding_type(ty, Some(value))?;
        let binding_slot = self.entry_alloca(self.llvm_type(&binding_ty), name)?;
        let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
        let ctx_ty = self.catch_ctx_type();
        let error_ty = self.llvm_type(&exception);
        let error_slot = self
            .builder
            .build_alloca(error_ty, "onfail.throw.error")
            .unwrap();
        let ctx_slot = self
            .builder
            .build_alloca(ctx_ty, "onfail.throw.context")
            .unwrap();
        let owned_slot = self
            .builder
            .build_alloca(self.context.bool_type(), "onfail.throw.error.owned")
            .unwrap();
        self.builder
            .build_store(owned_slot, self.context.bool_type().const_zero())
            .unwrap();
        let catch_top = self.get_or_declare_catch_top().as_pointer_value();
        let previous = self
            .builder
            .build_load(ptr_ty, catch_top, "onfail.throw.previous")
            .unwrap();
        let previous_field = self
            .builder
            .build_struct_gep(ctx_ty, ctx_slot, 2, "onfail.throw.previous.field")
            .unwrap();
        self.builder.build_store(previous_field, previous).unwrap();
        let error_field = self
            .builder
            .build_struct_gep(ctx_ty, ctx_slot, 1, "onfail.throw.error.field")
            .unwrap();
        self.builder.build_store(error_field, error_slot).unwrap();
        let owned_field = self
            .builder
            .build_struct_gep(ctx_ty, ctx_slot, 3, "onfail.throw.owned.field")
            .unwrap();
        self.builder.build_store(owned_field, owned_slot).unwrap();
        self.builder.build_store(catch_top, ctx_slot).unwrap();
        let jump_buffer = self
            .builder
            .build_struct_gep(ctx_ty, ctx_slot, 0, "onfail.throw.jmp")
            .unwrap();
        let resumed = self
            .builder
            .build_call(
                self.declare_setjmp(),
                &[jump_buffer.into()],
                "onfail.throw.setjmp",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();
        let caught = self
            .builder
            .build_int_compare(
                IntPredicate::NE,
                resumed,
                self.context.i32_type().const_zero(),
                "onfail.throw.caught",
            )
            .unwrap();
        let success_block = self
            .context
            .append_basic_block(fn_val, "onfail.throw.success");
        let error_block = self
            .context
            .append_basic_block(fn_val, "onfail.throw.error");
        let after_block = self
            .context
            .append_basic_block(fn_val, "onfail.throw.after");
        self.builder
            .build_conditional_branch(caught, error_block, success_block)
            .unwrap();

        self.builder.position_at_end(success_block);
        self.push_throw_catch_target(&exception);
        let success = self.emit_expr_as(value, &binding_ty);
        self.pop_throw_catch_target();
        let success = success?;
        self.builder.build_store(catch_top, previous).unwrap();
        self.builder.build_store(binding_slot, success).unwrap();
        self.builder
            .build_unconditional_branch(after_block)
            .unwrap();

        self.builder.position_at_end(error_block);
        self.builder.build_store(catch_top, previous).unwrap();
        self.emit_receive_thrown_cell(ctx_slot, &exception, error_slot, &[], fn_val, None)?;
        self.push_scope();
        let error = self.builder.build_load(error_ty, error_slot, name).unwrap();
        let handler_slot = self.entry_alloca(error_ty, name)?;
        self.builder.build_store(handler_slot, error).unwrap();
        self.store_var(name, handler_slot, exception.clone());
        let tracks_owned_error = matches!(exception, Type::Str)
            || matches!(exception, Type::Named(ref name) if name == "Error");
        if tracks_owned_error {
            self.catch_error_owned_slots
                .push((name.to_string(), owned_slot));
        }
        match &onfail.handler {
            OnFailHandler::Expr(handler) => {
                self.emit_expr_for_side_effects(handler, fn_val)?;
                self.discard_owned_native_result();
            }
            OnFailHandler::Block(handler) => {
                self.push_scope();
                for statement in handler {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, fn_val)?;
                }
                self.pop_scope();
            }
        }
        if !self.current_block_terminated() {
            let implicit_exit = if matches!(self.return_types.last(), Some(Type::Void)) {
                if matches!(exception, Type::Str) {
                    self.emit_conditional_catch_string_release(fn_val, owned_slot, handler_slot)?;
                } else if matches!(exception, Type::Named(ref name) if name == "Error") {
                    self.emit_conditional_catch_error_release(fn_val, owned_slot, handler_slot)?;
                }
                Stmt::synthetic(StmtKind::Return(None))
            } else {
                Stmt::synthetic(StmtKind::Throw(Expr::synthetic(ExprKind::Ident(
                    name.to_string(),
                ))))
            };
            self.emit_stmt_kind(&implicit_exit, fn_val)?;
        }
        if tracks_owned_error {
            self.catch_error_owned_slots.pop();
        }
        self.pop_scope();

        self.builder.position_at_end(after_block);
        self.store_var(name, binding_slot, binding_ty);
        Ok(())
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

    pub(super) fn emit_while(
        &mut self,
        cond: &Expr,
        body: &[Stmt],
        fn_val: FunctionValue<'ctx>,
    ) -> Result<(), String> {
        let cond_bb = self.context.append_basic_block(fn_val, "while.cond");
        let body_bb = self.context.append_basic_block(fn_val, "while.body");
        let end_bb = self.context.append_basic_block(fn_val, "while.end");

        self.builder.build_unconditional_branch(cond_bb).unwrap();
        self.builder.position_at_end(cond_bb);
        let cond_val = self.emit_condition_value(cond)?;
        // See the identical call in `emit_if_stmt` for why this has to run
        // before the branch: otherwise a temporary the condition alone
        // produced is only freed if some statement inside `body` happens to
        // flush it first, landing the `free` in a block `end_bb` never
        // reaches. Here it lands in `cond_bb` itself, which both `body_bb`
        // and `end_bb` originate from and which every iteration re-enters, so
        // it runs exactly once per evaluation regardless of whether the body
        // executes.
        self.discard_owned_native_result();
        self.builder
            .build_conditional_branch(cond_val, body_bb, end_bb)
            .unwrap();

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

        self.builder.position_at_end(end_bb);
        Ok(())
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

    pub(super) fn emit_for(
        &mut self,
        init: &Stmt,
        cond: &Expr,
        update: &Stmt,
        body: &[Stmt],
        fn_val: FunctionValue<'ctx>,
    ) -> Result<(), String> {
        self.push_scope();
        // Mirrors the checker: a counter written without an annotation takes
        // its type from the loop bound, so `for (let i = 0; i < xs.length; i++)`
        // allocates a `usize` here and not the `i32` the bare literal would
        // otherwise infer. The checker never writes that type back into the
        // AST, so this side has to reach the same answer on its own, see
        // `TypeChecker::for_index_hint`.
        self.for_index_hint = self.for_index_hint(init, cond);
        self.emit_stmt(init, fn_val)?;
        // Cleared unconditionally: an initializer that is not a declaration
        // never consumes the hint.
        self.for_index_hint = None;

        let cond_bb = self.context.append_basic_block(fn_val, "for.cond");
        let body_bb = self.context.append_basic_block(fn_val, "for.body");
        let update_bb = self.context.append_basic_block(fn_val, "for.update");
        let end_bb = self.context.append_basic_block(fn_val, "for.end");

        self.builder.build_unconditional_branch(cond_bb).unwrap();
        self.builder.position_at_end(cond_bb);
        let cond_val = self.emit_condition_value(cond)?;
        // See `emit_while`.
        self.discard_owned_native_result();
        self.builder
            .build_conditional_branch(cond_val, body_bb, end_bb)
            .unwrap();

        self.builder.position_at_end(body_bb);
        self.push_scope();
        self.push_loop_control(update_bb, end_bb);
        for stmt in body {
            if self.current_block_terminated() {
                break;
            }
            self.emit_stmt(stmt, fn_val)?;
        }
        self.pop_loop_control();
        self.pop_scope();
        if !self.current_block_terminated() {
            self.builder.build_unconditional_branch(update_bb).unwrap();
        }

        self.builder.position_at_end(update_bb);
        self.emit_stmt(update, fn_val)?;
        if !self.current_block_terminated() {
            self.builder.build_unconditional_branch(cond_bb).unwrap();
        }

        self.builder.position_at_end(end_bb);
        self.pop_scope();
        Ok(())
    }

    pub(super) fn emit_for_of(
        &mut self,
        name: &str,
        iterable: &Expr,
        body: &[Stmt],
        fn_val: FunctionValue<'ctx>,
    ) -> Result<(), String> {
        let array_type = self
            .expr_type_hint(iterable)
            .ok_or_else(|| "error: cannot infer array type for for...of".to_string())?;
        // A Range is a Copy stack value: iterating it is a plain counting
        // loop, never an array to materialize or a pointer to walk.
        if let Type::Range(element) = transparent_codegen_type(&array_type) {
            let element = element.as_ref().clone();
            let range_value = self.emit_expr(iterable)?.into_struct_value();
            return self.emit_for_of_range(name, range_value, element, body, fn_val);
        }
        // A tuple has no heap buffer: it is a fixed inline struct, so it is walked
        // in place through its slice view instead of being copied into an array.
        if let Some(slice) = self.tuple_slice(iterable, "forof_tuple")? {
            return self.emit_for_of_indexed(
                name,
                slice.data,
                slice.element_llvm,
                slice.element_type,
                slice.length,
                body,
                fn_val,
            );
        }
        // A set iterates its values; a map iterates its `[K, V]` entries. Both
        // are materialized into an array and iterated the same way.
        //
        // Either shape can hand back a fresh allocation nothing has claimed
        // yet, and the loop body below runs arbitrary statements of its own,
        // each with the ordinary per-statement sweep that frees whatever
        // temporary is still pending once it finishes. Left registered (the
        // `.keys()`/`.values()` method-call case, claimed the moment
        // `emit_expr` returns) that sweep fired on the *first* iteration's own
        // statements, freeing the array data/length this loop had already
        // captured as plain SSA values, a genuine use-after-free on every
        // iteration after the first, reproduced by `for (const item of
        // stock.keys())`. Left unregistered (a `Set`/`Map` iterated directly,
        // materialized fresh by `emit_collection_array`/`emit_map_entries`
        // with no registration of their own) it was simply never freed at
        // all. Both are closed the same way: take whatever registration
        // exists (forgetting it before the loop body can sweep it early), or
        // supply the correct one when there is none to take, and release it
        // exactly once, after the loop has fully finished with it.
        let (array, element_type, release_type, always_owned) =
            if let Some((array, element)) = self.emit_collection_iterable(iterable, &array_type)? {
                let release_type = Type::Array(Box::new(element.clone()));
                (array.into_struct_value(), element, release_type, true)
            } else {
                let Type::Array(element) = transparent_codegen_type(&array_type) else {
                    return Err(format!(
                        "error: cannot iterate non-array type `{array_type}`"
                    ));
                };
                let element_type = self.resolve_type(element);
                let array = self.emit_expr(iterable)?.into_struct_value();
                (array, element_type, array_type.clone(), false)
            };
        let release_plan = if always_owned {
            self.forget_owned_native_result(array.into());
            Some(crate::ReleasePlan::Deep)
        } else {
            self.take_owned_native_result(array.into())
        };
        let element_llvm = self.llvm_type(&element_type);
        let data = self
            .builder
            .build_extract_value(array, 0, "forof_data")
            .unwrap()
            .into_pointer_value();
        let length = self
            .builder
            .build_extract_value(array, 1, "forof_length")
            .unwrap()
            .into_int_value();
        // Parked for the duration of the body so a `return` inside it releases
        // the array on its way out, the exit block below is unreachable from
        // there. See `for_of_iterable_cleanups`.
        if let Some(plan) = release_plan.clone() {
            self.for_of_iterable_cleanups
                .push((array.into(), release_type.clone(), plan));
        }
        let result =
            self.emit_for_of_indexed(name, data, element_llvm, element_type, length, body, fn_val);
        if release_plan.is_some() {
            self.for_of_iterable_cleanups.pop();
        }
        result?;
        if let Some(plan) = release_plan {
            self.emit_owned_native_release(array.into(), &release_type, &plan);
        }
        Ok(())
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

    /// The shared indexed `for...of` loop: `data` points at contiguous elements
    /// and `length` is how many there are.
    #[allow(clippy::too_many_arguments)]
    fn emit_for_of_indexed(
        &mut self,
        name: &str,
        data: PointerValue<'ctx>,
        element_llvm: BasicTypeEnum<'ctx>,
        element_type: Type,
        length: IntValue<'ctx>,
        body: &[Stmt],
        fn_val: FunctionValue<'ctx>,
    ) -> Result<(), String> {
        // Must match `length`'s width, not be hardcoded to i64: on the wasm32
        // target `length` (extracted from the array struct above) is i32, and
        // an i64 index here would make `forof_has_next`'s ICmp compare operands
        // of different widths, invalid LLVM IR, rejected at verification.
        let index_type = length.get_type();
        let index_slot = self
            .builder
            .build_alloca(index_type, "forof_index")
            .unwrap();
        self.builder
            .build_store(index_slot, index_type.const_zero())
            .unwrap();

        let cond_bb = self.context.append_basic_block(fn_val, "forof.cond");
        let body_bb = self.context.append_basic_block(fn_val, "forof.body");
        let update_bb = self.context.append_basic_block(fn_val, "forof.update");
        let end_bb = self.context.append_basic_block(fn_val, "forof.end");

        self.builder.build_unconditional_branch(cond_bb).unwrap();

        self.builder.position_at_end(cond_bb);
        let index = self
            .builder
            .build_load(index_type, index_slot, "forof_index_value")
            .unwrap()
            .into_int_value();
        let has_next = self
            .builder
            .build_int_compare(IntPredicate::ULT, index, length, "forof_has_next")
            .unwrap();
        self.builder
            .build_conditional_branch(has_next, body_bb, end_bb)
            .unwrap();

        self.builder.position_at_end(body_bb);
        self.push_scope();
        let current_index = self
            .builder
            .build_load(index_type, index_slot, "forof_current_index")
            .unwrap()
            .into_int_value();
        let element_slot = unsafe {
            self.builder
                .build_gep(element_llvm, data, &[current_index], "forof_element_ptr")
                .unwrap()
        };
        let element_value = self
            .builder
            .build_load(element_llvm, element_slot, name)
            .map_err(|error| error.to_string())?;
        let local = self.builder.build_alloca(element_llvm, name).unwrap();
        self.builder.build_store(local, element_value).unwrap();
        self.store_var(name, local, element_type);
        self.push_loop_control(update_bb, end_bb);
        for stmt in body {
            if self.current_block_terminated() {
                break;
            }
            self.emit_stmt(stmt, fn_val)?;
        }
        self.pop_loop_control();
        self.pop_scope();
        if !self.current_block_terminated() {
            self.builder.build_unconditional_branch(update_bb).unwrap();
        }

        self.builder.position_at_end(update_bb);
        let index = self
            .builder
            .build_load(index_type, index_slot, "forof_update_index")
            .unwrap()
            .into_int_value();
        let next = self
            .builder
            .build_int_add(index, index_type.const_int(1, false), "forof_next_index")
            .unwrap();
        self.builder.build_store(index_slot, next).unwrap();
        self.builder.build_unconditional_branch(cond_bb).unwrap();

        self.builder.position_at_end(end_bb);
        Ok(())
    }

    /// `for (const i of a..b)` / `for (const i of a..=b)`: a Copy counting
    /// loop over a Range's own element type, no array, pointer or
    /// allocation of any kind. The loop condition reuses `emit_range_contains`
    /// (the same bounds check `.contains()`/`in` use), so `inclusive` never
    /// needs handling here directly.
    fn emit_for_of_range(
        &mut self,
        name: &str,
        range_value: inkwell::values::StructValue<'ctx>,
        element: Type,
        body: &[Stmt],
        fn_val: FunctionValue<'ctx>,
    ) -> Result<(), String> {
        let element_llvm = self.llvm_type(&element);
        let start = self
            .builder
            .build_extract_value(range_value, 0, "forof_range_start")
            .unwrap();

        let index_slot = self
            .builder
            .build_alloca(element_llvm, "forof_range_index")
            .unwrap();
        self.builder.build_store(index_slot, start).unwrap();

        let cond_bb = self.context.append_basic_block(fn_val, "forof_range.cond");
        let body_bb = self.context.append_basic_block(fn_val, "forof_range.body");
        let update_bb = self
            .context
            .append_basic_block(fn_val, "forof_range.update");
        let end_bb = self.context.append_basic_block(fn_val, "forof_range.end");

        self.builder.build_unconditional_branch(cond_bb).unwrap();

        self.builder.position_at_end(cond_bb);
        let current = self
            .builder
            .build_load(element_llvm, index_slot, "forof_range_current")
            .map_err(|error| error.to_string())?;
        let has_next = self
            .emit_range_contains(range_value, current, &element)?
            .into_int_value();
        self.builder
            .build_conditional_branch(has_next, body_bb, end_bb)
            .unwrap();

        self.builder.position_at_end(body_bb);
        self.push_scope();
        let current_value = self
            .builder
            .build_load(element_llvm, index_slot, name)
            .map_err(|error| error.to_string())?;
        let local = self.builder.build_alloca(element_llvm, name).unwrap();
        self.builder.build_store(local, current_value).unwrap();
        self.store_var(name, local, element.clone());
        self.push_loop_control(update_bb, end_bb);
        for stmt in body {
            if self.current_block_terminated() {
                break;
            }
            self.emit_stmt(stmt, fn_val)?;
        }
        self.pop_loop_control();
        self.pop_scope();
        if !self.current_block_terminated() {
            self.builder.build_unconditional_branch(update_bb).unwrap();
        }

        self.builder.position_at_end(update_bb);
        let current = self
            .builder
            .build_load(element_llvm, index_slot, "forof_range_update")
            .map_err(|error| error.to_string())?;
        let next: BasicValueEnum<'ctx> = if current.is_float_value() {
            self.builder
                .build_float_add(
                    current.into_float_value(),
                    element_llvm.into_float_type().const_float(1.0),
                    "forof_range_next",
                )
                .unwrap()
                .into()
        } else {
            self.builder
                .build_int_add(
                    current.into_int_value(),
                    element_llvm.into_int_type().const_int(1, false),
                    "forof_range_next",
                )
                .unwrap()
                .into()
        };
        self.builder.build_store(index_slot, next).unwrap();
        self.builder.build_unconditional_branch(cond_bb).unwrap();

        self.builder.position_at_end(end_bb);
        Ok(())
    }

    /// Emit `for (const key in obj) { body }`.
    ///
    /// Since tyrus objects are statically-typed structs, the field names are
    /// known at compile time. We emit a static string array of the field names
    /// and loop over it, binding `key: string` on each iteration.
    pub(super) fn emit_for_in(
        &mut self,
        name: &str,
        object: &Expr,
        body: &[Stmt],
        fn_val: FunctionValue<'ctx>,
    ) -> Result<(), String> {
        let i64_ty = self.context.i64_type();

        // Resolve the object type to get its field names.
        let obj_ty = self
            .expr_type_hint(object)
            .ok_or_else(|| "error: cannot infer object type for for...in".to_string())?;
        let obj_ty = self.resolve_type(&obj_ty);
        let fields: Vec<String> = match &obj_ty {
            Type::Named(n) => self
                .interfaces
                .get(n.as_str())
                .map(|f| f.iter().map(|field| field.name.clone()).collect())
                .unwrap_or_default(),
            Type::Object(fields) => fields.iter().map(|f| f.name.clone()).collect(),
            _ => {
                return Err(format!(
                    "error: for...in requires an object type, found `{obj_ty}`"
                ));
            }
        };

        let count = fields.len() as u64;
        if count == 0 {
            // Empty object, emit nothing.
            return Ok(());
        }

        // Build a static array of the field-name strings, one per field.
        let key_ty = self.string_abi_type();
        let keys: Vec<StructValue<'ctx>> = fields
            .iter()
            .map(|f| self.const_string_abi(f, "forin.key").into_struct_value())
            .collect();

        // Alloca the array on the stack: [count x { ptr, i64 }]. A key is a
        // whole string value now, not a pointer to one, so the element stride
        // is the string's own size.
        let arr_ty = key_ty.array_type(count as u32);
        let arr_slot = self.builder.build_alloca(arr_ty, "forin.arr").unwrap();
        for (i, key) in keys.iter().enumerate() {
            let gep = unsafe {
                self.builder
                    .build_gep(
                        key_ty,
                        arr_slot,
                        &[i64_ty.const_int(i as u64, false)],
                        "forin.slot",
                    )
                    .unwrap()
            };
            self.builder.build_store(gep, *key).unwrap();
        }

        // Loop: index from 0 to count.
        let index_slot = self.builder.build_alloca(i64_ty, "forin.index").unwrap();
        self.builder
            .build_store(index_slot, i64_ty.const_zero())
            .unwrap();

        let cond_bb = self.context.append_basic_block(fn_val, "forin.cond");
        let body_bb = self.context.append_basic_block(fn_val, "forin.body");
        let update_bb = self.context.append_basic_block(fn_val, "forin.update");
        let end_bb = self.context.append_basic_block(fn_val, "forin.end");

        self.builder.build_unconditional_branch(cond_bb).unwrap();

        self.builder.position_at_end(cond_bb);
        let index = self
            .builder
            .build_load(i64_ty, index_slot, "forin.idx")
            .unwrap()
            .into_int_value();
        let has_next = self
            .builder
            .build_int_compare(
                IntPredicate::ULT,
                index,
                i64_ty.const_int(count, false),
                "forin.has_next",
            )
            .unwrap();
        self.builder
            .build_conditional_branch(has_next, body_bb, end_bb)
            .unwrap();

        self.builder.position_at_end(body_bb);
        self.push_scope();
        let current_index = self
            .builder
            .build_load(i64_ty, index_slot, "forin.cur_idx")
            .unwrap()
            .into_int_value();
        let key_gep = unsafe {
            self.builder
                .build_gep(key_ty, arr_slot, &[current_index], "forin.key_gep")
                .unwrap()
        };
        let key_val = self.builder.build_load(key_ty, key_gep, name).unwrap();
        let key_slot = self.builder.build_alloca(key_ty, name).unwrap();
        self.builder.build_store(key_slot, key_val).unwrap();
        self.store_var(name, key_slot, Type::Str);

        self.push_loop_control(update_bb, end_bb);
        for stmt in body {
            if self.current_block_terminated() {
                break;
            }
            self.emit_stmt(stmt, fn_val)?;
        }
        self.pop_loop_control();
        self.pop_scope();
        if !self.current_block_terminated() {
            self.builder.build_unconditional_branch(update_bb).unwrap();
        }

        self.builder.position_at_end(update_bb);
        let idx = self
            .builder
            .build_load(i64_ty, index_slot, "forin.update_idx")
            .unwrap()
            .into_int_value();
        let next = self
            .builder
            .build_int_add(idx, i64_ty.const_int(1, false), "forin.next_idx")
            .unwrap();
        self.builder.build_store(index_slot, next).unwrap();
        self.builder.build_unconditional_branch(cond_bb).unwrap();

        self.builder.position_at_end(end_bb);
        Ok(())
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

    pub(super) fn result_error_type(&self, name: &str) -> Option<Type> {
        let (_, ty) = self.load_var(name)?;
        match self.resolve_type(&ty) {
            Type::Result { error, .. } => Some(*error),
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

    /// The slots a `catch (error)` keeps its `Error` subtypes in, allocated in
    /// the function's entry block; `None` for any other catch type.
    pub(super) fn error_subtype_storage(
        &mut self,
        binding: &str,
        catch_type: &Type,
    ) -> Result<Option<ErrorSubtypeStorage<'ctx>>, String> {
        if !matches!(self.resolve_type(catch_type), Type::Named(name) if name == "Error") {
            return Ok(None);
        }
        let tag_slot = self.entry_alloca(self.context.i64_type(), "catch.error.tag")?;
        let mut slots = Vec::new();
        for name in self.kept_error_subtype_names() {
            let subtype = Type::Named(name.clone());
            let slot = self.entry_alloca(self.llvm_type(&subtype), "catch.error.subtype")?;
            slots.push((name, slot));
        }
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: catch storage outside a function")?;
        Ok(Some(ErrorSubtypeStorage {
            binding: binding.to_string(),
            tag_slot,
            slots,
            scope_depth: self.vars.len(),
            function,
        }))
    }

    /// The `Error` subtypes a `catch (error)` keeps whole for `is`: every one
    /// with both `message` and `code`, in a stable order.
    pub(super) fn kept_error_subtype_names(&self) -> Vec<String> {
        let mut names = self
            .interfaces
            .keys()
            .filter(|name| self.interface_extends_error(name))
            .cloned()
            .collect::<Vec<_>>();
        names.sort();
        names.retain(|name| {
            let subtype = Type::Named(name.clone());
            self.struct_field_index(&subtype, "message").is_some()
                && self.struct_field_index(&subtype, "code").is_some()
        });
        names
    }

    /// The async frame local holding the type tag a suspending `catch (error)`
    /// keeps for `is`.
    pub(super) fn kept_error_tag_local(storage_name: &str) -> String {
        format!("{storage_name}.error.tag")
    }

    /// The async frame local holding one kept `Error` subtype.
    pub(super) fn kept_error_subtype_local(storage_name: &str, subtype: &str) -> String {
        format!("{storage_name}.error.{subtype}")
    }

    /// The storage a `catch (error)` that suspends keeps in the async frame,
    /// where it outlives the poll call the handler started in. `None` when the
    /// frame has no such locals, which is every other catch type.
    pub(super) fn frame_error_subtype_storage(
        &self,
        storage_name: &str,
        binding: &str,
    ) -> Option<ErrorSubtypeStorage<'ctx>> {
        let (tag_slot, _) = self.async_frame_slot(&Self::kept_error_tag_local(storage_name))?;
        let slots = self
            .kept_error_subtype_names()
            .into_iter()
            .filter_map(|name| {
                let (slot, _) =
                    self.async_frame_slot(&Self::kept_error_subtype_local(storage_name, &name))?;
                Some((name, slot))
            })
            .collect();
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())?;
        Some(ErrorSubtypeStorage {
            binding: binding.to_string(),
            tag_slot,
            slots,
            scope_depth: self.vars.len(),
            function,
        })
    }

    /// The storage the innermost `catch (name)` of the current function keeps.
    fn kept_error_subtypes(&self, name: &str) -> Option<ErrorSubtypeStorage<'ctx>> {
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())?;
        self.catch_error_subtypes
            .iter()
            .rev()
            .find(|storage| storage.binding == name)
            .filter(|storage| storage.function == function)
            .cloned()
    }

    /// Releases the fields of the kept `Error` subtype that arrived, chosen by
    /// the kept tag. `owned_slot` is the ownership bit of a synchronous
    /// `catch`, whose `Error` already releases `message` and `code`, so only
    /// the other fields go; without it the kept value is a copy of its own and
    /// every field goes.
    pub(super) fn emit_error_subtype_storage_release(
        &mut self,
        fn_val: FunctionValue<'ctx>,
        storage: &ErrorSubtypeStorage<'ctx>,
        owned_slot: Option<PointerValue<'ctx>>,
    ) -> Result<(), String> {
        if storage.slots.is_empty() {
            return Ok(());
        }
        let done = self
            .context
            .append_basic_block(fn_val, "catch.error.subtype.release.done");
        if let Some(owned_slot) = owned_slot {
            let owned = self
                .builder
                .build_load(
                    self.context.bool_type(),
                    owned_slot,
                    "catch.error.subtype.owned",
                )
                .unwrap()
                .into_int_value();
            let release = self
                .context
                .append_basic_block(fn_val, "catch.error.subtype.release");
            self.builder
                .build_conditional_branch(owned, release, done)
                .unwrap();
            self.builder.position_at_end(release);
        }
        let tag = self
            .builder
            .build_load(
                self.context.i64_type(),
                storage.tag_slot,
                "catch.error.subtype.kept",
            )
            .unwrap()
            .into_int_value();
        for (name, slot) in &storage.slots {
            let subtype = Type::Named(name.clone());
            let matched = self
                .context
                .append_basic_block(fn_val, "catch.error.subtype.drop");
            let next = self
                .context
                .append_basic_block(fn_val, "catch.error.subtype.drop.next");
            let is_subtype = self
                .builder
                .build_int_compare(
                    IntPredicate::EQ,
                    tag,
                    self.context
                        .i64_type()
                        .const_int(self.thrown_type_tag(&subtype), false),
                    "catch.error.subtype.is",
                )
                .unwrap();
            self.builder
                .build_conditional_branch(is_subtype, matched, next)
                .unwrap();
            self.builder.position_at_end(matched);
            if owned_slot.is_some() {
                self.emit_error_subtype_extra_fields_release(fn_val, &subtype, *slot)?;
            } else {
                self.emit_async_drop_value_in_place(fn_val, *slot, &subtype)?;
            }
            if !self.current_block_terminated() {
                self.builder.build_unconditional_branch(next).unwrap();
            }
            self.builder.position_at_end(next);
        }
        self.builder.build_unconditional_branch(done).unwrap();
        self.builder.position_at_end(done);
        Ok(())
    }

    /// Releases every field of an `Error` subtype value except `message` and
    /// `code`, which the projection to `Error` took.
    fn emit_error_subtype_extra_fields_release(
        &mut self,
        fn_val: FunctionValue<'ctx>,
        subtype: &Type,
        value: PointerValue<'ctx>,
    ) -> Result<(), String> {
        let Type::Named(name) = subtype else {
            return Ok(());
        };
        let Some(fields) = self.interfaces.get(name).cloned() else {
            return Ok(());
        };
        let struct_type = self.llvm_type(subtype).into_struct_type();
        for field in fields {
            if field.name == "message" || field.name == "code" || field.ty.is_copy() {
                continue;
            }
            let Some(index) = self.struct_field_index(subtype, &field.name) else {
                continue;
            };
            let pointer = self
                .builder
                .build_struct_gep(struct_type, value, index, "catch.error.subtype.field")
                .unwrap();
            self.emit_async_drop_value_in_place(fn_val, pointer, &field.ty)?;
        }
        Ok(())
    }

    /// `error is S` on a `catch (error)` binding: compares the kept type tag.
    /// `None` when `name` is not such a binding, so the ordinary `is` runs.
    pub(super) fn emit_error_subtype_is(
        &mut self,
        name: &str,
        target: &Type,
    ) -> Result<Option<BasicValueEnum<'ctx>>, String> {
        let binds_error = matches!(
            self.load_var(name).map(|(_, ty)| self.resolve_type(&ty)),
            Some(Type::Named(bound)) if bound == "Error"
        );
        if !binds_error {
            return Ok(None);
        }
        let resolved = self.resolve_type(target);
        if matches!(&resolved, Type::Named(target) if target == "Error") {
            return Ok(Some(self.context.bool_type().const_int(1, false).into()));
        }
        let Some(storage) = self.kept_error_subtypes(name) else {
            return Err(format!(
                "error: `{name} is {resolved}` needs the value `catch ({name})` keeps in this function; catch the union of the error types instead"
            ));
        };
        let tag = self
            .builder
            .build_load(self.context.i64_type(), storage.tag_slot, "is.error.tag")
            .unwrap()
            .into_int_value();
        let matches = self
            .builder
            .build_int_compare(
                IntPredicate::EQ,
                tag,
                self.context
                    .i64_type()
                    .const_int(self.thrown_type_tag(&resolved), false),
                "is.error.subtype",
            )
            .unwrap();
        Ok(Some(matches.into()))
    }

    /// Rebinds a `catch (error)` binding to the kept value of `target` in the
    /// branch where `error is target` holds. Answers whether it did.
    fn apply_error_subtype_narrowing(&mut self, name: &str, target: &Type, holds: bool) -> bool {
        if !holds {
            return false;
        }
        let binds_error = matches!(
            self.load_var(name).map(|(_, ty)| self.resolve_type(&ty)),
            Some(Type::Named(bound)) if bound == "Error"
        );
        if !binds_error {
            return false;
        }
        let Some(storage) = self.kept_error_subtypes(name) else {
            return false;
        };
        let resolved = self.resolve_type(target);
        let Type::Named(target_name) = &resolved else {
            return false;
        };
        let Some((_, slot)) = storage.slots.iter().find(|(kept, _)| kept == target_name) else {
            return false;
        };
        self.store_var(name, *slot, resolved.clone());
        true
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

    /// Emits a `loop` expression. A value-less `loop` is `while true` with
    /// `cond_bb` looping straight back to the body. A value-producing `loop`
    /// allocates a slot (zeroed) that every `break value` stores into; the
    /// break's owned-value cleanup unwinds only the body scope, so the slot's
    /// payload (owned independently of the body) survives to be loaded here
    /// after the loop.
    pub(super) fn emit_loop_expr(
        &mut self,
        expr: &Expr,
        body: &[Stmt],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let current_fn = self
            .builder
            .get_insert_block()
            .and_then(|b| b.get_parent())
            .ok_or("internal: loop expression outside function")?;

        let cond_bb = self.context.append_basic_block(current_fn, "loop.cond");
        let body_bb = self.context.append_basic_block(current_fn, "loop.body");
        let end_bb = self.context.append_basic_block(current_fn, "loop.end");

        let value_type = self.expr_type_hint(expr).map(|ty| self.resolve_type(&ty));
        // Reserved in the entry block, not here. An `alloca` runs every time
        // control reaches it and its memory is only reclaimed when the function
        // returns, so a `loop` expression inside an enclosing loop was claiming
        // a fresh slot per iteration: `const v: i32 = loop { break i; };` under
        // a three-million-iteration `for` exhausted the stack and died of
        // SIGSEGV. The store that zeroes the slot stays in the flow, because
        // each execution of the loop must start from a clean value.
        let slot = value_type
            .map(|ty| -> Result<_, String> {
                let slot = self.entry_alloca(self.llvm_type(&ty), "loop.value")?;
                self.builder
                    .build_store(slot, self.llvm_type(&ty).const_zero())
                    .map_err(|error| error.to_string())?;
                Ok((slot, ty))
            })
            .transpose()?;

        self.builder.build_unconditional_branch(cond_bb).unwrap();
        self.builder.position_at_end(cond_bb);
        self.builder.build_unconditional_branch(body_bb).unwrap();

        self.builder.position_at_end(body_bb);
        self.push_scope();
        if let Some((slot, ty)) = &slot {
            self.push_value_loop_control(cond_bb, end_bb, *slot, ty.clone());
        } else {
            self.push_loop_control(cond_bb, end_bb);
        }
        for stmt in body {
            if self.current_block_terminated() {
                break;
            }
            self.emit_stmt(stmt, current_fn)?;
        }
        self.pop_loop_control();
        self.pop_scope();
        if !self.current_block_terminated() {
            self.builder.build_unconditional_branch(cond_bb).unwrap();
        }

        self.builder.position_at_end(end_bb);
        match slot {
            Some((slot, ty)) => {
                let value = self
                    .builder
                    .build_load(self.llvm_type(&ty), slot, "loop.value.load")
                    .map_err(|error| error.to_string())?;
                // The loaded value is an allocation nobody owns yet, and saying
                // so here is what keeps it from leaking. `break <value>` stores
                // an independent *clone* into the slot and releases the source
                // (see `StmtKind::Break`), precisely so the payload outlives the
                // body scope, but the registration that would later free it
                // died with that scope. Whatever binding takes this value now
                // claims it through the ordinary pending/transfer machinery.
                //
                // Without this, `const text: string = loop { break
                // "value".toUpperCase(); };` leaked its buffer every iteration,
                // while the same call bound directly leaked nothing: the trip
                // through the loop's slot was the whole difference.
                //
                // `Deep` is the plan the clone earns: it copies every allocable
                // part, so every allocable part is this value's to release.
                if self.async_owned_value_supported(&ty) {
                    self.record_owned_native_result_with(
                        value,
                        ty.clone(),
                        crate::ReleasePlan::Deep,
                    );
                }
                Ok(value)
            }
            None => Ok(self.context.i32_type().const_int(0, false).into()),
        }
    }

    /// The constant labels a `switch` needs to become a jump table, or `None`
    /// when even one case does not qualify and the `icmp`/`br` chain has to be
    /// emitted instead.
    ///
    /// The chain evaluates one label per comparison, so a label is only reached
    /// when every earlier one missed. A jump table has no such order: all the
    /// labels are operands of a single instruction, which means they are
    /// materialised together, before the branch. That is only sound for labels
    /// that do no run-time work, hence the syntactic gate below, which admits
    /// nothing that could allocate, call, trap or observe mutable state.
    fn switch_jump_table_labels(
        &mut self,
        subject_type: &Type,
        cases: &[SwitchCase],
    ) -> Result<Option<Vec<IntValue<'ctx>>>, String> {
        if cases.is_empty() {
            return Ok(None);
        }
        if !cases
            .iter()
            .all(|case| self.switch_label_is_constant(&case.value))
        {
            return Ok(None);
        }

        let mut labels = Vec::with_capacity(cases.len());
        let mut seen = Vec::with_capacity(cases.len());
        for case in cases {
            // The same widening the chain does: an integer literal is coerced to
            // the subject's width, or LLVM would reject a `switch` whose label
            // and subject disagree on bit width.
            let value = if is_integer_type(subject_type) {
                self.emit_expr_as(&case.value, subject_type)?
            } else {
                self.emit_expr(&case.value)?
            };
            let BasicValueEnum::IntValue(value) = value else {
                return Ok(None);
            };
            // The syntactic gate says the label does no work; this says the
            // emitted value really is a constant LLVM will accept as an operand.
            // They can disagree, a constant the codegen chooses to compute,
            // and when they do, the chain is the answer.
            let Some(bits) = value.get_zero_extended_constant() else {
                return Ok(None);
            };
            // LLVM rejects a `switch` carrying the same label twice, and a
            // duplicate case reaches the codegen as ordinary input. The chain
            // gives it the reachable meaning (the first arm wins), so fall back
            // rather than emit invalid IR.
            if seen.contains(&bits) {
                return Ok(None);
            }
            seen.push(bits);
            labels.push(value);
        }

        Ok(Some(labels))
    }

    /// Whether a `case` label is fixed at compile time and free of side effects,
    /// so that hoisting it above the branch cannot change what the program does.
    fn switch_label_is_constant(&self, expr: &Expr) -> bool {
        match expr.kind() {
            ExprKind::IntLit(_) | ExprKind::UIntLit(_) | ExprKind::BoolLit(_) => true,
            ExprKind::Neg(inner) | ExprKind::BitNot(inner) | ExprKind::Not(inner) => {
                self.switch_label_is_constant(inner)
            }
            ExprKind::TypeAssert { value, .. } => self.switch_label_is_constant(value),
            // `Color.Red` is an ordinal decided at compile time, and `i32.MAX` a
            // numeric constant. Any other `object.field` is a load from memory
            // whose value can change between the dispatch point and the case it
            // labels, so it stays on the chain.
            ExprKind::FieldAccess { object, field } => {
                let ExprKind::Ident(name) = object.kind() else {
                    return false;
                };
                numeric_constant_type(name, field).is_some()
                    || self
                        .enums
                        .get(name)
                        .is_some_and(|info| info.members.iter().any(|(member, _)| member == field))
            }
            _ => false,
        }
    }

    fn emit_string_switch(
        &mut self,
        expr: &Expr,
        cases: &[SwitchCase],
        default: &Option<Vec<Stmt>>,
        default_index: Option<usize>,
        fn_val: FunctionValue<'ctx>,
    ) -> Result<(), String> {
        let subject = self.emit_expr(expr)?;
        // See the numeric `switch` sibling for the rationale: temporaries the
        // subject produced are released here, while the subject itself, a
        // possibly-owned string compared across the whole case chain, is
        // forgotten, not freed, so it survives every comparison and never
        // lingers as a pending entry.
        self.forget_owned_native_result(subject);
        self.discard_owned_native_result();
        let subject_ptr = subject.into_struct_value();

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

        for (i, case) in cases.iter().enumerate() {
            let next_comparison = if i + 1 < cases.len() {
                self.context
                    .append_basic_block(fn_val, &format!("switch.next.{}", i))
            } else {
                default_block.unwrap_or(end_block)
            };

            let case_val = self.emit_expr(&case.value)?;
            let eq = self.emit_string_equality(subject_ptr, case_val.into_struct_value(), true)?;
            self.emit_async_cleanup_source_expression(case_val, &Type::Str, &case.value)?;
            self.builder
                .build_conditional_branch(eq.into_int_value(), case_blocks[i], next_comparison)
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
                let fallthrough = if default_index == Some(i + 1) {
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

    fn emit_match_condition(
        &mut self,
        pattern: &MatchPattern,
        guard: &Option<Expr>,
        subject_expr: &Expr,
        subject: BasicValueEnum<'ctx>,
        is_string_match: bool,
        index: usize,
    ) -> Result<IntValue<'ctx>, String> {
        match pattern {
            MatchPattern::Lit(lit) => {
                let subject_ty = self
                    .expr_type_hint(subject_expr)
                    .map(|ty| self.resolve_type(&ty));
                let is_optional_none_pattern =
                    matches!(lit.kind(), ExprKind::Null | ExprKind::None)
                        && subject_ty.as_ref().is_some_and(|ty| {
                            matches!(transparent_codegen_type(ty), Type::Optional(_))
                        });
                // A union subject is neither an integer nor a string: it is a
                // tag plus whatever the tag selects. Matching a literal against
                // it is asking whether the tag is that variant's index, one
                // integer compare, and for a union of literals it replaces a
                // string comparison outright, because the tag *is* the value.
                //
                // Without this the emitter reached for `into_int_value()` on
                // the union struct and panicked the compiler, which is what
                // `match` and `switch` over any union did.
                let union_variants =
                    subject_ty
                        .as_ref()
                        .and_then(|ty| match transparent_codegen_type(ty) {
                            Type::Union(variants) => Some(variants),
                            _ => None,
                        });
                let eq = if is_optional_none_pattern {
                    self.builder
                        .build_is_null(subject.into_pointer_value(), &format!("match.none.{index}"))
                        .unwrap()
                } else if let Some(variants) = union_variants {
                    let wanted = variants
                        .iter()
                        .position(|variant| {
                            matches!(variant, Type::Lit(value) if value.kind() == lit.kind())
                        })
                        .ok_or_else(|| {
                            format!(
                                "internal: `{:?}` is not a variant of the union being matched",
                                lit.kind()
                            )
                        })?;
                    let tag = self
                        .builder
                        .build_extract_value(
                            subject.into_struct_value(),
                            0,
                            &format!("match.union.tag.{index}"),
                        )
                        .map_err(|error| error.to_string())?
                        .into_int_value();
                    self.builder
                        .build_int_compare(
                            IntPredicate::EQ,
                            tag,
                            self.context.i8_type().const_int(wanted as u64, false),
                            &format!("match.union.is.{index}"),
                        )
                        .map_err(|error| error.to_string())?
                } else if is_string_match {
                    let case_val = self.emit_expr(lit)?;
                    self.emit_string_equality(
                        subject.into_struct_value(),
                        case_val.into_struct_value(),
                        true,
                    )?
                    .into_int_value()
                } else {
                    let case_val = self.emit_expr(lit)?;
                    self.builder
                        .build_int_compare(
                            IntPredicate::EQ,
                            subject.into_int_value(),
                            case_val.into_int_value(),
                            &format!("match.cmp.{}", index),
                        )
                        .unwrap()
                };
                if let Some(guard_expr) = guard {
                    let guard_val = self.emit_expr(guard_expr)?.into_int_value();
                    Ok(self
                        .builder
                        .build_and(eq, guard_val, &format!("match.guard.{}", index))
                        .unwrap())
                } else {
                    Ok(eq)
                }
            }
            MatchPattern::Wildcard => {
                if let Some(guard_expr) = guard {
                    let guard_val = self.emit_expr(guard_expr)?.into_int_value();
                    Ok(guard_val)
                } else {
                    Ok(self.context.bool_type().const_all_ones())
                }
            }
            MatchPattern::Binding(name)
            | MatchPattern::ResultVariant {
                binding: Some(name),
                ..
            } => {
                let subject_type = self.expr_type_hint(subject_expr).ok_or_else(|| {
                    format!("error: cannot infer type for match binding `{name}`")
                })?;
                let resolved_subject_ty = self.resolve_type(&subject_type);
                let (resolved_ty, bound_value) =
                    match transparent_codegen_type(&resolved_subject_ty) {
                        Type::Optional(inner) => {
                            let payload_ty = inner.as_ref().clone();
                            let payload = self
                                .builder
                                .build_load(
                                    self.llvm_type(&payload_ty),
                                    subject.into_pointer_value(),
                                    &format!("match.binding.{name}.payload"),
                                )
                                .unwrap();
                            (payload_ty, payload)
                        }
                        Type::Result { success, error } => {
                            let variants = vec![success.as_ref().clone(), error.as_ref().clone()];
                            let variant_index = match pattern {
                                MatchPattern::ResultVariant { success, .. } => {
                                    usize::from(!success)
                                }
                                _ => index.min(1),
                            };
                            let payload_ty = variants[variant_index].clone();
                            let slot = self.native_value_slot(
                                self.llvm_type(&resolved_subject_ty),
                                subject,
                                &format!("match.binding.{name}.result"),
                            )?;
                            let payload = self.load_union_payload(
                                &variants,
                                slot,
                                &payload_ty,
                                &format!("match.binding.{name}.payload"),
                            )?;
                            (payload_ty, payload)
                        }
                        _ => (resolved_subject_ty.clone(), subject),
                    };
                let llvm_ty = self.llvm_type(&resolved_ty);
                let alloca = self.entry_alloca(llvm_ty, name)?;
                self.builder.build_store(alloca, bound_value).unwrap();
                self.store_var(name, alloca, resolved_ty);

                if let Some(guard_expr) = guard {
                    let guard_val = self.emit_expr(guard_expr)?.into_int_value();
                    if matches!(
                        transparent_codegen_type(&resolved_subject_ty),
                        Type::Result { .. }
                    ) {
                        let tag = self
                            .builder
                            .build_extract_value(subject.into_struct_value(), 0, "match.result.tag")
                            .unwrap()
                            .into_int_value();
                        let variant_index = match pattern {
                            MatchPattern::ResultVariant { success, .. } => usize::from(!success),
                            _ => index.min(1),
                        };
                        let variant = self
                            .context
                            .i8_type()
                            .const_int(variant_index as u64, false);
                        let matches_variant = self
                            .builder
                            .build_int_compare(
                                IntPredicate::EQ,
                                tag,
                                variant,
                                "match.result.variant",
                            )
                            .unwrap();
                        Ok(self
                            .builder
                            .build_and(matches_variant, guard_val, "match.result.guard")
                            .unwrap())
                    } else {
                        Ok(guard_val)
                    }
                } else {
                    if matches!(
                        transparent_codegen_type(&resolved_subject_ty),
                        Type::Result { .. }
                    ) {
                        let tag = self
                            .builder
                            .build_extract_value(subject.into_struct_value(), 0, "match.result.tag")
                            .unwrap()
                            .into_int_value();
                        Ok(self
                            .builder
                            .build_int_compare(
                                IntPredicate::EQ,
                                tag,
                                self.context.i8_type().const_int(
                                    match pattern {
                                        MatchPattern::ResultVariant { success, .. } => {
                                            usize::from(!success)
                                        }
                                        _ => index.min(1),
                                    } as u64,
                                    false,
                                ),
                                "match.result.variant",
                            )
                            .unwrap())
                    } else {
                        Ok(self.context.bool_type().const_all_ones())
                    }
                }
            }
            MatchPattern::ResultVariant {
                success,
                binding: None,
            } => {
                let tag = self
                    .builder
                    .build_extract_value(subject.into_struct_value(), 0, "match.result.tag")
                    .unwrap()
                    .into_int_value();
                let matches_variant = self
                    .builder
                    .build_int_compare(
                        IntPredicate::EQ,
                        tag,
                        self.context
                            .i8_type()
                            .const_int(usize::from(!success) as u64, false),
                        "match.result.variant",
                    )
                    .unwrap();
                if let Some(guard_expr) = guard {
                    let guard_val = self.emit_expr(guard_expr)?.into_int_value();
                    Ok(self
                        .builder
                        .build_and(matches_variant, guard_val, "match.result.guard")
                        .unwrap())
                } else {
                    Ok(matches_variant)
                }
            }
            MatchPattern::Array { .. } => {
                Err("error: match array pattern not yet supported in codegen".to_string())
            }
            MatchPattern::Tuple(_) => {
                // Tuple patterns inside enum variant bindings don't need a condition;
                // the tag check from EnumVariant already matched the variant.
                Ok(self.context.bool_type().const_all_ones())
            }
            MatchPattern::Or(_) => {
                Err("error: match OR pattern not yet supported in codegen".to_string())
            }
            MatchPattern::Range {
                start,
                end,
                inclusive,
            } => {
                let subject_type = self.expr_type_hint(subject_expr).ok_or_else(|| {
                    "error: cannot infer type for match range pattern".to_string()
                })?;
                let resolved = self.resolve_type(&subject_type);
                let unsigned = is_unsigned_int_type(transparent_codegen_type(&resolved));
                let (ge_pred, le_pred, lt_pred) = if unsigned {
                    (IntPredicate::UGE, IntPredicate::ULE, IntPredicate::ULT)
                } else {
                    (IntPredicate::SGE, IntPredicate::SLE, IntPredicate::SLT)
                };
                let ge = match start {
                    Some(start) => {
                        let start_val = self.emit_expr_as(start, &resolved)?;
                        self.emit_comparison(
                            subject,
                            start_val,
                            ge_pred,
                            inkwell::FloatPredicate::OGE,
                            &format!("match.range.ge.{index}"),
                        )?
                        .into_int_value()
                    }
                    None => self.context.bool_type().const_all_ones(),
                };
                let end_ok = match end {
                    Some(end) => {
                        let end_val = self.emit_expr_as(end, &resolved)?;
                        let (int_pred, float_pred) = if *inclusive {
                            (le_pred, inkwell::FloatPredicate::OLE)
                        } else {
                            (lt_pred, inkwell::FloatPredicate::OLT)
                        };
                        self.emit_comparison(
                            subject,
                            end_val,
                            int_pred,
                            float_pred,
                            &format!("match.range.end.{index}"),
                        )?
                        .into_int_value()
                    }
                    None => self.context.bool_type().const_all_ones(),
                };
                let range_ok = self
                    .builder
                    .build_and(ge, end_ok, &format!("match.range.{index}"))
                    .unwrap();
                if let Some(guard_expr) = guard {
                    let guard_val = self.emit_expr(guard_expr)?.into_int_value();
                    Ok(self
                        .builder
                        .build_and(range_ok, guard_val, &format!("match.guard.{index}"))
                        .unwrap())
                } else {
                    Ok(range_ok)
                }
            }
            MatchPattern::EnumVariant {
                enum_name,
                variant,
                binding,
            } => {
                let subject_type = self.expr_type_hint(subject_expr).ok_or_else(|| {
                    "error: cannot infer type for match enum variant pattern".to_string()
                })?;
                let resolved_subject_ty = self.resolve_type(&subject_type);

                // For algebraic enums, check the tag.
                let mut condition = if let Type::Named(type_name) =
                    transparent_codegen_type(&resolved_subject_ty)
                {
                    if let Some(enum_info) = self.enums.get(type_name) {
                        if enum_info.is_algebraic {
                            let variant_index = enum_info
                                .members
                                .iter()
                                .position(|(name, _)| name == variant)
                                .ok_or_else(|| {
                                    format!(
                                        "error: variant `{}` not found in enum `{}`",
                                        variant, type_name
                                    )
                                })?;
                            let tag = self
                                .builder
                                .build_extract_value(
                                    subject.into_struct_value(),
                                    0,
                                    &format!("match.enum.{enum_name}.{variant}.tag"),
                                )
                                .unwrap()
                                .into_int_value();
                            let expected_tag = self
                                .context
                                .i8_type()
                                .const_int(variant_index as u64, false);
                            Some(
                                self.builder
                                    .build_int_compare(
                                        IntPredicate::EQ,
                                        tag,
                                        expected_tag,
                                        &format!("match.enum.{enum_name}.{variant}.cond"),
                                    )
                                    .unwrap(),
                            )
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                } else {
                    None
                };

                // If there's a binding, extract payload fields.
                if let Some(binding) = binding {
                    // `Variant(x)` parses as a single pattern rather than a
                    // one-element tuple, but a one-field payload still lives in
                    // the tagged union like any other tuple payload. Normalize
                    // it here: without this the plain-binding path below binds
                    // the whole enum value under the payload's type, which reads
                    // the tag byte as if it were the payload.
                    let single_field_payload = if let Type::Named(type_name) =
                        transparent_codegen_type(&resolved_subject_ty)
                    {
                        self.enums.get(type_name).is_some_and(|enum_info| {
                            enum_info
                                .members
                                .iter()
                                .position(|(name, _)| name == variant)
                                .is_some_and(|index| {
                                    matches!(
                                        &enum_info.member_kinds[index],
                                        EnumPayload::Tuple(types) if types.len() == 1
                                    )
                                })
                        })
                    } else {
                        false
                    };
                    let normalized;
                    let binding = match binding.as_ref() {
                        pattern @ (MatchPattern::Binding(_) | MatchPattern::Wildcard)
                            if single_field_payload =>
                        {
                            normalized = MatchPattern::Tuple(vec![pattern.clone()]);
                            &normalized
                        }
                        pattern => pattern,
                    };
                    match binding {
                        MatchPattern::Tuple(elements) => {
                            // Extract individual fields from the tagged union payload.
                            if let Type::Named(type_name) =
                                transparent_codegen_type(&resolved_subject_ty)
                            {
                                if let Some(enum_info) = self.enums.get(type_name).cloned() {
                                    if let Some(member_idx) = enum_info
                                        .members
                                        .iter()
                                        .position(|(name, _)| name == variant)
                                    {
                                        if let EnumPayload::Tuple(payload_types) =
                                            &enum_info.member_kinds[member_idx]
                                        {
                                            if payload_types.len() == elements.len() {
                                                let tag_size = self
                                                    .context
                                                    .i8_type()
                                                    .size_of()
                                                    .get_zero_extended_constant()
                                                    .unwrap_or(1);
                                                let byte_ptr_ty = self
                                                    .context
                                                    .ptr_type(inkwell::AddressSpace::default());
                                                let payload_alloca = self.builder.build_alloca(
                                                    self.llvm_type(&Type::Named(type_name.clone())),
                                                    &format!("match.{enum_name}.{variant}.payload.alloca"),
                                                ).unwrap();
                                                self.builder
                                                    .build_store(payload_alloca, subject)
                                                    .unwrap();
                                                let payload_struct_ptr = self.builder.build_pointer_cast(
                                                    payload_alloca,
                                                    byte_ptr_ty,
                                                    &format!("match.{enum_name}.{variant}.payload.ptr"),
                                                ).map_err(|e| format!("pointer cast: {e}"))?;
                                                // The payload starts at offset 1 (after the i8 tag).
                                                let mut offset: u64 = tag_size;
                                                for (elem, payload_ty) in
                                                    elements.iter().zip(payload_types.iter())
                                                {
                                                    if let MatchPattern::Binding(name) = elem {
                                                        let elem_llvm_ty =
                                                            self.llvm_type(payload_ty);
                                                        let elem_size =
                                                            self.type_layout(payload_ty).0 as u64;
                                                        let elem_ptr = unsafe {
                                                            self.builder.build_gep(
                                                                self.context.i8_type(),
                                                                payload_struct_ptr,
                                                                &[self.context.i64_type().const_int(offset, false)],
                                                                &format!("match.{enum_name}.{variant}.{name}.ptr"),
                                                            ).unwrap()
                                                        };
                                                        let alloca =
                                                            self.entry_alloca(elem_llvm_ty, name)?;
                                                        let alloca_byte_ptr = self.builder.build_pointer_cast(
                                                            alloca,
                                                            byte_ptr_ty,
                                                            &format!("match.{enum_name}.{variant}.{name}.alloca.ptr"),
                                                        ).map_err(|e| format!("pointer cast: {e}"))?;
                                                        let size_val = self
                                                            .context
                                                            .i64_type()
                                                            .const_int(elem_size, false);
                                                        self.builder
                                                            .build_memcpy(
                                                                alloca_byte_ptr,
                                                                1,
                                                                elem_ptr,
                                                                1,
                                                                size_val,
                                                            )
                                                            .map_err(|e| format!("memcpy: {e}"))?;
                                                        self.store_var(
                                                            name,
                                                            alloca,
                                                            payload_ty.clone(),
                                                        );
                                                        offset += elem_size;
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        MatchPattern::Object(fields) => {
                            if let Type::Named(type_name) =
                                transparent_codegen_type(&resolved_subject_ty)
                            {
                                if let Some(enum_info) = self.enums.get(type_name).cloned() {
                                    if let Some(member_idx) = enum_info
                                        .members
                                        .iter()
                                        .position(|(name, _)| name == variant)
                                    {
                                        if let EnumPayload::Struct(payload_fields) =
                                            &enum_info.member_kinds[member_idx]
                                        {
                                            let byte_ptr_ty = self
                                                .context
                                                .ptr_type(inkwell::AddressSpace::default());
                                            let payload_alloca = self
                                                .builder
                                                .build_alloca(
                                                    self.llvm_type(&Type::Named(type_name.clone())),
                                                    &format!(
                                                        "match.{enum_name}.{variant}.payload.alloca"
                                                    ),
                                                )
                                                .unwrap();
                                            self.builder
                                                .build_store(payload_alloca, subject)
                                                .unwrap();
                                            let payload_ptr = self
                                                .builder
                                                .build_pointer_cast(
                                                    payload_alloca,
                                                    byte_ptr_ty,
                                                    &format!(
                                                        "match.{enum_name}.{variant}.payload.ptr"
                                                    ),
                                                )
                                                .map_err(|e| format!("pointer cast: {e}"))?;
                                            let mut offset = self
                                                .context
                                                .i8_type()
                                                .size_of()
                                                .get_zero_extended_constant()
                                                .unwrap_or(1);
                                            for payload_field in payload_fields {
                                                let field_llvm_ty =
                                                    self.llvm_type(&payload_field.ty);
                                                let field_size =
                                                    self.type_layout(&payload_field.ty).0 as u64;
                                                if let Some(pattern_field) = fields
                                                    .iter()
                                                    .find(|field| field.key == payload_field.name)
                                                {
                                                    if let Some(name) = &pattern_field.binding {
                                                        let field_ptr = unsafe {
                                                            self.builder.build_gep(
                                                                self.context.i8_type(),
                                                                payload_ptr,
                                                                &[self.context.i64_type().const_int(offset, false)],
                                                                &format!("match.{enum_name}.{variant}.{name}.ptr"),
                                                            ).unwrap()
                                                        };
                                                        let alloca =
                                                            self.entry_alloca(field_llvm_ty, name)?;
                                                        let alloca_byte_ptr = self.builder.build_pointer_cast(
                                                            alloca,
                                                            byte_ptr_ty,
                                                            &format!("match.{enum_name}.{variant}.{name}.alloca.ptr"),
                                                        ).map_err(|e| format!("pointer cast: {e}"))?;
                                                        let size_val = self
                                                            .context
                                                            .i64_type()
                                                            .const_int(field_size, false);
                                                        self.builder
                                                            .build_memcpy(
                                                                alloca_byte_ptr,
                                                                1,
                                                                field_ptr,
                                                                1,
                                                                size_val,
                                                            )
                                                            .map_err(|e| format!("memcpy: {e}"))?;
                                                        self.store_var(
                                                            name,
                                                            alloca,
                                                            payload_field.ty.clone(),
                                                        );
                                                    }
                                                }
                                                offset += field_size;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        _ => {
                            // Single binding: recurse.
                            let binding_cond = self.emit_match_condition(
                                binding,
                                guard,
                                subject_expr,
                                subject,
                                is_string_match,
                                index,
                            )?;
                            condition = Some(match condition {
                                Some(c) => self
                                    .builder
                                    .build_and(
                                        c,
                                        binding_cond,
                                        &format!("match.{enum_name}.{variant}.combined"),
                                    )
                                    .unwrap(),
                                None => binding_cond,
                            });
                        }
                    }
                }

                match condition {
                    Some(c) => Ok(c),
                    None => Ok(self.context.bool_type().const_all_ones()),
                }
            }
            MatchPattern::Object(fields) => {
                let subject_type = self.expr_type_hint(subject_expr).ok_or_else(|| {
                    "error: cannot infer type for match object pattern".to_string()
                })?;

                let resolved_subject_type = self.resolve_type(&subject_type);
                let mut condition: Option<IntValue<'ctx>> = None;
                let (subject_struct, struct_fields): (_, Vec<(String, Type)>) =
                    match transparent_codegen_type(&resolved_subject_type) {
                        Type::Union(variants) => {
                            let variant = fields
                                .iter()
                                .filter_map(|field| {
                                    field.literal.as_ref().map(|lit| (&field.key, lit))
                                })
                                .find_map(|(field, lit)| {
                                    variants.iter().find(|variant| {
                                        Self::variant_discriminant_matches(variant, field, lit)
                                    })
                                })
                                .ok_or_else(|| {
                                    "error: match object pattern over a union requires a literal discriminant"
                                        .to_string()
                                })?;
                            let union_value = subject.into_struct_value();
                            let tag = self
                                .builder
                                .build_extract_value(union_value, 0, "match.union.tag")
                                .map_err(|error| error.to_string())?
                                .into_int_value();
                            let expected_tag = self.context.i8_type().const_int(
                                Self::union_variant_index(variants, variant) as u64,
                                false,
                            );
                            condition = Some(
                                self.builder
                                    .build_int_compare(
                                        IntPredicate::EQ,
                                        tag,
                                        expected_tag,
                                        "match.union.tag.cmp",
                                    )
                                    .unwrap(),
                            );
                            let union_ty = self.union_llvm_type(variants);
                            let union_slot =
                                self.builder.build_alloca(union_ty, "match.union").unwrap();
                            self.builder.build_store(union_slot, subject).unwrap();
                            let payload = self.load_union_payload(
                                variants,
                                union_slot,
                                variant,
                                "match.union.payload",
                            )?;
                            let Type::Object(variant_fields) = transparent_codegen_type(variant)
                            else {
                                return Err(
                                    "error: match object pattern requires an object union variant"
                                        .to_string(),
                                );
                            };
                            (
                                payload.into_struct_value(),
                                variant_fields
                                    .iter()
                                    .map(|field| (field.name.clone(), field_storage_type(field)))
                                    .collect(),
                            )
                        }
                        Type::Named(name) => {
                            let fields = self.interfaces.get(name).ok_or_else(|| {
                                format!("error: unknown interface `{name}` for match pattern")
                            })?;
                            (
                                subject.into_struct_value(),
                                fields
                                    .iter()
                                    .map(|f| (f.name.clone(), field_storage_type(f)))
                                    .collect(),
                            )
                        }
                        Type::Object(fs) => (
                            subject.into_struct_value(),
                            fs.iter()
                                .map(|f| (f.name.clone(), field_storage_type(f)))
                                .collect(),
                        ),
                        _ => {
                            return Err(
                                "error: match object pattern requires an object or interface type"
                                    .to_string(),
                            );
                        }
                    };

                // Check all literal fields against the subject struct
                for field in fields {
                    if let Some(lit) = &field.literal {
                        let field_index = struct_fields
                            .iter()
                            .position(|(name, _)| name == &field.key)
                            .ok_or_else(|| {
                                format!(
                                    "error: field `{}` not found in match subject type",
                                    field.key
                                )
                            })?;
                        let field_ty = &struct_fields[field_index].1;
                        let field_val = self
                            .builder
                            .build_extract_value(subject_struct, field_index as u32, &field.key)
                            .unwrap();
                        let lit_val = self.emit_expr(lit)?;
                        let comparison_ty = match field_ty {
                            Type::Lit(expr) => self.lit_underlying_type(expr),
                            ty => ty.clone(),
                        };
                        let is_string_field = matches!(comparison_ty, Type::Str);
                        let eq = if is_string_field {
                            self.emit_string_equality(
                                field_val.into_struct_value(),
                                lit_val.into_struct_value(),
                                true,
                            )?
                            .into_int_value()
                        } else {
                            self.builder
                                .build_int_compare(
                                    IntPredicate::EQ,
                                    field_val.into_int_value(),
                                    lit_val.into_int_value(),
                                    &format!("match.field.cmp.{}", field.key),
                                )
                                .unwrap()
                        };
                        condition = Some(match condition {
                            Some(prev) => self
                                .builder
                                .build_and(prev, eq, &format!("match.field.and.{}", field.key))
                                .unwrap(),
                            None => eq,
                        });
                    }
                }

                // Store bindings from the subject struct
                for field in fields {
                    if let Some(binding) = &field.binding {
                        let field_index = struct_fields
                            .iter()
                            .position(|(name, _)| name == &field.key)
                            .ok_or_else(|| {
                                format!(
                                    "error: field `{}` not found in match subject type",
                                    field.key
                                )
                            })?;
                        let field_ty = &struct_fields[field_index].1;
                        let field_val = self
                            .builder
                            .build_extract_value(subject_struct, field_index as u32, &field.key)
                            .unwrap();
                        let llvm_ty = self.llvm_type(field_ty);
                        let alloca = self.builder.build_alloca(llvm_ty, binding).unwrap();
                        self.builder.build_store(alloca, field_val).unwrap();
                        self.store_var(binding, alloca, field_ty.clone());
                    }
                }

                // AND with guard if present
                if let Some(guard_expr) = guard {
                    let guard_val = self.emit_expr(guard_expr)?.into_int_value();
                    Ok(match condition {
                        Some(cond) => self
                            .builder
                            .build_and(cond, guard_val, &format!("match.guard.{}", index))
                            .unwrap(),
                        None => guard_val,
                    })
                } else {
                    Ok(condition.unwrap_or_else(|| self.context.bool_type().const_all_ones()))
                }
            }
        }
    }

    /// Emit a `throw` statement.
    ///
    /// Inside a `try` block the error value is stored in the active catch frame
    /// and control branches to the catch-check block.  Outside a `try` block the
    /// thrown message is printed to stderr and the process exits with code 1.
    /// Returns the `%TyrusCatchCtx` struct type: `{ [25 x i64], ptr, ptr, ptr }`.
    /// Field 0: jmp_buf (200 bytes, 8-byte aligned).
    /// Field 1: err_ptr  , pointer to the catch clause's error value slot.
    /// Field 2: prev     , pointer to the previous (outer) context, or null.
    /// Field 3: owned_ptr, pointer to a byte the thrower sets to say whether
    ///          the value at `err_ptr` is an allocation the catch may free.
    ///          Set on every throw that reaches this context, string or not;
    ///          the catch only acts on it for a `string` binding.
    pub(super) fn catch_ctx_type(&self) -> StructType<'ctx> {
        let jbuf_ty = self.context.i64_type().array_type(25);
        let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
        // `{ jbuf, err_ptr, prev, owned_ptr, tag, cell }`: a throw leaves the
        // type tag of the value and the heap cell holding it.
        self.context.struct_type(
            &[
                jbuf_ty.into(),
                ptr_ty.into(),
                ptr_ty.into(),
                ptr_ty.into(),
                self.context.i64_type().into(),
                ptr_ty.into(),
            ],
            false,
        )
    }

    /// Get or create the `@tyrus.catch.top` thread-local global (type: `ptr`).
    pub(super) fn get_or_declare_catch_top(&self) -> GlobalValue<'ctx> {
        if let Some(g) = self.module.get_global("tyrus.catch.top") {
            return g;
        }
        let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
        let g = self.module.add_global(ptr_ty, None, "tyrus.catch.top");
        g.set_initializer(&ptr_ty.const_null());
        g.set_thread_local(true);
        g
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

    pub(super) fn emit_throw(
        &mut self,
        expr: &Expr,
        fn_val: FunctionValue<'ctx>,
    ) -> Result<(), String> {
        let thrown_ty = self.thrown_expr_type(expr);
        // An object literal has no type of its own here; it is built as the
        // type it will be caught as, so the catch reads it with its own layout.
        let value =
            if matches!(expr.kind(), ExprKind::ObjectLit(_)) && !matches!(thrown_ty, Type::Str) {
                self.emit_expr_as(expr, &thrown_ty)?
            } else {
                self.emit_expr(expr)?
            };
        // A fresh allocation thrown directly (`throw "a".toUpperCase();`,
        // never bound to a name) registers a pending native result the same
        // way any other allocating call does. Nothing here transfers it to a
        // binding, so left alone it stays pending indefinitely, and gets
        // discovered and freed later by an unrelated cleanup pass, at
        // whatever position the builder happens to be in by then (typically
        // inside the `catch` body this value never actually reached as an
        // SSA value, since the runtime crosses the `longjmp` boundary through
        // memory, not registers), an "Instruction does not dominate all
        // uses" build failure, not a runtime bug. This value's lifetime is
        // handled by the throw/catch ownership bit below instead, so the
        // pending registration is forgotten here, the same way
        // `emit_null_coalesce` forgets a value it is about to handle itself.
        self.forget_owned_native_result(value);
        let thrown = Self::thrown_value_kind(&thrown_ty);
        if let Some(completion) = self
            .async_finally_completion_scopes
            .last()
            .filter(|completion| completion.intercept_throw)
            .cloned()
        {
            let message = match thrown {
                ThrownValue::Str => value,
                ThrownValue::ErrorMessage => {
                    self.builder
                        .build_extract_value(value.into_struct_value(), 0, "async.finally.throw.message")
                        .map_err(|error| {
                            format!("error: failed to preserve the message thrown through a suspending `finally`: {error}")
                        })?
                }
                _ => {
                    return Err("error: this thrown value cannot be preserved through a suspending `finally` yet".to_string());
                }
            };
            let preserved =
                self.emit_string_clone(message.into_struct_value(), "async.finally.throw.clone")?;
            self.builder
                .build_store(completion.throw_slot, preserved)
                .unwrap();
            self.mark_async_frame_value_initialized(&completion.throw_storage, true);
            self.builder
                .build_store(
                    completion.mode_slot,
                    self.context.i32_type().const_int(5, false),
                )
                .unwrap();
            self.emit_active_async_catch_cleanup(fn_val)?;
            self.emit_pending_validation_cleanups_for_throw(expr);
            let thrown_type = self
                .expr_type_hint(expr)
                .map(|ty| self.resolve_type(&ty))
                .unwrap_or(Type::Str);
            self.emit_async_cleanup_source_expression(value, &thrown_type, expr)?;
            self.emit_owned_value_cleanups(None)?;
            self.builder
                .build_unconditional_branch(completion.throw_entry.unwrap_or(completion.entry))
                .unwrap();
            return Ok(());
        }
        self.transfer_active_async_catch_binding(expr);
        self.emit_pending_finally(fn_val, true, None)?;
        if self.current_block_terminated() {
            return Ok(());
        }
        self.emit_pending_validation_cleanups_for_throw(expr);
        // A `throw` leaves the scope for good, so whatever it owns has to go
        // first, the same duty a `return` has, and one this path did not
        // perform at all. The thrown value is excluded: it travels to the
        // `catch`, and releasing it here would hand the handler freed memory.
        //
        // Excluding it also means it is not released by anyone. Whether the
        // handler may claim it depends on where it came from, `throw "oops"`
        // hands over a static string, which is the provenance question the
        // remaining open cases share.
        let thrown_local = match expr.kind() {
            ExprKind::Ident(name) => Some(name.as_str()),
            _ => None,
        };
        // Whether the *handler* may release the thrown value once it is done
        // with it, see `emit_thrown_value_owned_bit`.
        let owned = self.emit_thrown_value_owned_bit(thrown, expr);
        // Only the scopes this throw actually abandons. A throw caught by a
        // `try` in this same function does not leave the function: control
        // resumes in the `catch` and then continues past it, where every
        // binding declared *outside* that `try` is still live and still owned.
        // Unwinding to zero here released them anyway, and the code after the
        // `catch` released them a second time, `let items: i32[] = [];
        // items.push(1); try { throw "x"; } catch (e: string) {}` emitted two
        // `free` calls on one buffer, and read `items.length` in between.
        //
        // This is the rule `emit_recoverable_runtime_error_cleanups` already
        // follows for a native recoverable error, from the same source of
        // truth; a `throw` statement simply never asked.
        self.emit_owned_value_cleanups_to_depth(self.enclosing_catch_scope_depth(), thrown_local)?;
        // `throw error;` in a `catch (error)` hands on the subtype that arrived,
        // whole, so the next `catch` still tells it apart with `is`. An async
        // rejection already carries the module in its code.
        if self.async_results.is_empty()
            && matches!(self.resolve_type(&thrown_ty), Type::Named(ref name) if name == "Error")
        {
            if let Some(storage) = thrown_local.and_then(|name| self.kept_error_subtypes(name)) {
                self.emit_rethrow_kept_error_subtype(&storage, fn_val, owned)?;
            }
        }
        if let Type::Union(variants) = &thrown_ty {
            if !Self::union_is_payload_free(variants) {
                return self.emit_throw_union_variants(value, variants, fn_val, owned);
            }
        }
        // An `unknown` catch reads a tagged union. The value is wrapped only
        // now, after its pending registration was forgotten above: wrapping it
        // through `emit_expr_as` instead would register the inner value again,
        // and a later unrelated cleanup would free what the handler still reads.
        let caught_value = match self.enclosing_unknown_catch_type() {
            Some(catch_type) => {
                let Type::Union(variants) = transparent_codegen_type(&catch_type).clone() else {
                    return Err("internal: an `unknown` catch type is not a union".to_string());
                };
                let source = self.resolve_type(&thrown_ty);
                Some(self.emit_value_into_union(value, &source, &variants)?)
            }
            None => None,
        };
        let async_throw = self.async_throw_rejection(&thrown_ty, value, thrown)?;
        self.emit_throw_value_caught_as(
            value,
            caught_value,
            thrown,
            fn_val,
            async_throw,
            owned,
            &thrown_ty,
        )
    }

    /// Whether the catch handler may free the value about to be thrown,
    /// packaged as the `i1` stored into the ctx's ownership byte. Non-`string`
    /// throws always answer false (the bit is only ever read for a `string`
    /// catch) and a `string` throw answers one of two ways:
    ///
    /// Dynamic: `expr` is exactly a live `catch` binding being rethrown
    /// (`throw error;`). Whether that value is an allocation was decided by
    /// whichever `throw` up the call stack first produced it, not by anything
    /// visible here, so the bit is loaded from that catch's own slot instead of
    /// recomputed: recomputing would always answer "not owned", since a catch
    /// binding is never a registered scope-owned local.
    ///
    /// Static: everything else, via `thrown_value_is_owned`.
    /// Releases what a `catch` binding holds when the thrower handed it over,
    /// by the representation of the catch type.
    fn emit_conditional_catch_binding_release(
        &mut self,
        fn_val: FunctionValue<'ctx>,
        owned_slot: PointerValue<'ctx>,
        error_slot: PointerValue<'ctx>,
        catch_type: &Type,
    ) -> Result<(), String> {
        match transparent_codegen_type(catch_type) {
            Type::Str => self.emit_conditional_catch_string_release(fn_val, owned_slot, error_slot),
            Type::Named(name) if name == "Error" => {
                self.emit_conditional_catch_error_release(fn_val, owned_slot, error_slot)
            }
            Type::Union(variants)
                if tyrus_core::typeof_category::is_unknown_runtime_union(
                    transparent_codegen_type(catch_type),
                ) =>
            {
                let variants = variants.clone();
                self.emit_conditional_catch_unknown_release(
                    fn_val, owned_slot, error_slot, &variants,
                )
            }
            _ => Ok(()),
        }
    }

    /// An `unknown` catch holds a tagged union, and only its `string` variant
    /// can be an allocation a `throw` hands over; every other variant is a
    /// scalar. The ownership bit says whether the thrower gave the value away,
    /// and the tag says whether there is a string to release.
    fn emit_conditional_catch_unknown_release(
        &mut self,
        fn_val: FunctionValue<'ctx>,
        owned_slot: PointerValue<'ctx>,
        error_slot: PointerValue<'ctx>,
        variants: &[Type],
    ) -> Result<(), String> {
        let Some(string_index) = variants
            .iter()
            .position(|variant| matches!(variant, Type::Str))
        else {
            return Ok(());
        };
        let owned = self
            .builder
            .build_load(self.context.bool_type(), owned_slot, "catch.unknown.owned")
            .map_err(|error| format!("catch unknown owned load: {error}"))?
            .into_int_value();
        let check = self
            .context
            .append_basic_block(fn_val, "catch.unknown.check");
        let release = self
            .context
            .append_basic_block(fn_val, "catch.unknown.free");
        let done = self
            .context
            .append_basic_block(fn_val, "catch.unknown.done");
        self.builder
            .build_conditional_branch(owned, check, done)
            .map_err(|error| format!("catch unknown branch: {error}"))?;

        self.builder.position_at_end(check);
        let tag = self.load_union_tag(variants, error_slot)?;
        let is_string = self
            .builder
            .build_int_compare(
                IntPredicate::EQ,
                tag,
                self.context.i8_type().const_int(string_index as u64, false),
                "catch.unknown.is.string",
            )
            .map_err(|error| format!("catch unknown tag compare: {error}"))?;
        self.builder
            .build_conditional_branch(is_string, release, done)
            .map_err(|error| format!("catch unknown branch: {error}"))?;

        self.builder.position_at_end(release);
        let value = self
            .load_union_payload(variants, error_slot, &Type::Str, "catch.unknown.value")?
            .into_struct_value();
        self.emit_string_release(value)?;
        self.builder
            .build_unconditional_branch(done)
            .map_err(|error| format!("catch unknown branch: {error}"))?;

        self.builder.position_at_end(done);
        Ok(())
    }

    /// Releases every live `catch` binding of the function being left, except
    /// the one a `return` hands to its caller.
    ///
    /// Called from every function exit (`return`, `?` propagation, falling off
    /// the end) after the returned value is evaluated, so a handler's value is
    /// released whichever nested block the exit is written in.
    pub(super) fn emit_catch_binding_releases_on_exit(
        &mut self,
        transferred: Option<&str>,
    ) -> Result<(), String> {
        let Some(function) = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
        else {
            return Ok(());
        };
        let releases = self
            .catch_binding_releases
            .iter()
            .rev()
            .filter(|release| {
                release.function == function && transferred != Some(release.name.as_str())
            })
            .cloned()
            .collect::<Vec<_>>();
        for release in releases {
            self.emit_conditional_catch_binding_release(
                function,
                release.owned_slot,
                release.error_slot,
                &release.catch_type,
            )?;
        }
        Ok(())
    }

    /// The live `catch` binding a `return` names, when it is that binding and
    /// not a later one that shadows its name.
    fn returned_catch_binding(&self, value: &Expr) -> Option<CatchBindingRelease<'ctx>> {
        let ExprKind::Ident(name) = value.kind() else {
            return None;
        };
        let (slot, _) = self.load_var(name)?;
        self.catch_binding_releases
            .iter()
            .rev()
            .find(|release| release.name == *name && release.error_slot == slot)
            .cloned()
    }

    pub(super) fn thrown_value_kind(ty: &Type) -> ThrownValue {
        match ty {
            Type::Str => ThrownValue::Str,
            Type::Named(name) if name == "ValidationError" => ThrownValue::Validation,
            Type::Named(name) if name == "Error" => ThrownValue::ErrorMessage,
            // Rethrowing a caught native error keeps its code and message on
            // the abort line, the same as the runtime throw that produced it.
            Type::Named(name) => {
                native_coded_error(name).map_or(ThrownValue::Other, ThrownValue::Coded)
            }
            _ => ThrownValue::Other,
        }
    }

    /// Whether a `catch (error)` takes a value of interface `name`: a native
    /// module error, or an interface of this program that extends `Error`.
    pub(super) fn interface_extends_error(&self, name: &str) -> bool {
        name != "Error"
            && (tyrus_core::builtin_interfaces::native_error_extends_error(name)
                || self.error_subtypes.contains(name))
    }

    /// The prefix every code of a native module error starts with, `ERR_FS_`
    /// for `FsError`. A rejection a native operation produced carries no value,
    /// only its code, and this is what still names its type.
    pub(super) fn native_error_code_prefix(name: &str) -> Option<String> {
        if !tyrus_core::builtin_interfaces::native_error_extends_error(name) {
            return None;
        }
        let module = name.strip_suffix("Error")?;
        Some(format!("ERR_{}_", module.to_ascii_uppercase()))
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

    pub(super) fn thrown_type_tag(&self, ty: &Type) -> u64 {
        thrown_type_tag_of(&self.resolve_type(ty).to_string())
    }

    pub(super) fn push_throw_frame(&mut self, throws: Vec<Type>) {
        self.throw_frames.push(ThrowFrame {
            throws,
            catches: Vec::new(),
        });
    }

    pub(super) fn pop_throw_frame(&mut self) {
        self.throw_frames.pop();
    }

    pub(super) fn push_throw_catch_target(&mut self, ty: &Type) {
        if let Some(frame) = self.throw_frames.last_mut() {
            frame.catches.push(ty.clone());
        }
    }

    pub(super) fn pop_throw_catch_target(&mut self) {
        if let Some(frame) = self.throw_frames.last_mut() {
            frame.catches.pop();
        }
    }

    /// The type a `throw` here is caught as: the innermost `catch` of this
    /// function, or else what the function declares it throws.
    fn throw_target(&self) -> Option<Type> {
        let frame = self.throw_frames.last()?;
        if let Some(target) = frame.catches.last() {
            return Some(self.resolve_type(target));
        }
        match frame.throws.as_slice() {
            [] => None,
            [only] => Some(self.resolve_type(only)),
            many => Some(Type::Union(
                many.iter().map(|ty| self.resolve_type(ty)).collect(),
            )),
        }
    }

    /// The static type a thrown expression travels as, which is the type its
    /// tag names.
    fn thrown_expr_type(&self, expr: &Expr) -> Type {
        let hint = self.expr_type_hint(expr).map(|ty| self.resolve_type(&ty));
        let object_literal = matches!(expr.kind(), ExprKind::ObjectLit(_));
        if hint.is_none() {
            if let Some(target) = self.object_literal_throw_target(expr) {
                return target;
            }
        }
        match (hint, self.throw_target()) {
            (Some(hint), _) => hint,
            (None, Some(Type::Union(variants))) if object_literal => variants
                .iter()
                .find(|variant| matches!(variant, Type::Named(_) | Type::Object(_)))
                .cloned()
                .unwrap_or(Type::Str),
            (None, Some(target)) if object_literal => target,
            (None, _) => Type::Str,
        }
    }

    /// The interface an object literal is thrown as: the first one, from the
    /// innermost `catch` outwards and then the function's `throws`, whose
    /// fields are exactly the literal's. An outer `catch` may be the one that
    /// handles the value when the inner one names another type.
    fn object_literal_throw_target(&self, expr: &Expr) -> Option<Type> {
        let ExprKind::ObjectLit(fields) = expr.kind() else {
            return None;
        };
        let mut names = fields
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>();
        names.sort_unstable();
        let frame = self.throw_frames.last()?;
        for candidate in frame.catches.iter().rev().chain(frame.throws.iter()) {
            let resolved = self.resolve_type(candidate);
            let variants = match &resolved {
                Type::Union(variants) => variants.clone(),
                other => vec![other.clone()],
            };
            for variant in variants {
                let Type::Named(name) = &variant else {
                    continue;
                };
                let Some(declared) = self.interfaces.get(name) else {
                    continue;
                };
                let mut declared = declared
                    .iter()
                    .map(|field| field.name.as_str())
                    .collect::<Vec<_>>();
                declared.sort_unstable();
                if declared == names {
                    return Some(variant);
                }
            }
        }
        None
    }

    /// Throws the live variant of a union, so a `catch` naming that variant
    /// recognizes it.
    /// Throws the kept subtype of a caught `Error` whole when one arrived, and
    /// leaves the builder on the path where none did.
    fn emit_rethrow_kept_error_subtype(
        &mut self,
        storage: &ErrorSubtypeStorage<'ctx>,
        fn_val: FunctionValue<'ctx>,
        owned: IntValue<'ctx>,
    ) -> Result<(), String> {
        let tag = self
            .builder
            .build_load(
                self.context.i64_type(),
                storage.tag_slot,
                "rethrow.kept.tag",
            )
            .unwrap()
            .into_int_value();
        for (name, slot) in &storage.slots {
            let subtype = Type::Named(name.clone());
            let matched = self
                .context
                .append_basic_block(fn_val, "rethrow.kept.subtype");
            let next = self
                .context
                .append_basic_block(fn_val, "rethrow.kept.subtype.next");
            let is_subtype = self
                .builder
                .build_int_compare(
                    IntPredicate::EQ,
                    tag,
                    self.context
                        .i64_type()
                        .const_int(self.thrown_type_tag(&subtype), false),
                    "rethrow.kept.is_subtype",
                )
                .unwrap();
            self.builder
                .build_conditional_branch(is_subtype, matched, next)
                .unwrap();
            self.builder.position_at_end(matched);
            let value = self
                .builder
                .build_load(self.llvm_type(&subtype), *slot, "rethrow.kept.value")
                .unwrap();
            self.emit_throw_value_in_async(
                value,
                ThrownValue::Other,
                fn_val,
                None,
                owned,
                &subtype,
            )?;
            self.builder.position_at_end(next);
        }
        Ok(())
    }

    fn emit_throw_union_variants(
        &mut self,
        value: BasicValueEnum<'ctx>,
        variants: &[Type],
        fn_val: FunctionValue<'ctx>,
        owned: IntValue<'ctx>,
    ) -> Result<(), String> {
        let union_ty = self.union_llvm_type(variants);
        let slot = self.builder.build_alloca(union_ty, "throw.union").unwrap();
        self.builder.build_store(slot, value).unwrap();
        let tag = self.load_union_tag(variants, slot)?;
        for (index, variant) in variants.iter().enumerate() {
            let matched = self
                .context
                .append_basic_block(fn_val, "throw.union.variant");
            let next = self.context.append_basic_block(fn_val, "throw.union.next");
            let is_variant = self
                .builder
                .build_int_compare(
                    IntPredicate::EQ,
                    tag,
                    self.context.i8_type().const_int(index as u64, false),
                    "throw.union.is",
                )
                .unwrap();
            self.builder
                .build_conditional_branch(is_variant, matched, next)
                .unwrap();
            self.builder.position_at_end(matched);
            let payload =
                self.load_union_payload(variants, slot, variant, "throw.union.payload")?;
            let thrown = Self::thrown_value_kind(variant);
            let async_throw = self.async_throw_rejection(variant, payload, thrown)?;
            self.emit_throw_value_in_async(payload, thrown, fn_val, async_throw, owned, variant)?;
            self.builder.position_at_end(next);
        }
        self.builder.build_unreachable().unwrap();
        Ok(())
    }

    /// Whether the catch handler may free the value about to be thrown,
    /// packaged as the `i1` stored into the ctx's ownership byte. Non-`string`
    /// throws always answer false, the bit is only ever read for a `string`
    /// catch, and a `string` throw answers one of two ways:
    ///
    /// Dynamic: `expr` is exactly a live `catch` binding being rethrown
    /// (`throw error;`). Whether that value is an allocation was decided by
    /// whichever `throw` up the call stack first produced it, not by anything
    /// visible here, so the bit is loaded from that catch's own slot instead of
    /// recomputed, recomputing would always answer "not owned", since a catch
    /// binding is never a registered scope-owned local.
    ///
    /// Static: everything else, via `thrown_value_is_owned`.
    fn emit_thrown_value_owned_bit(&self, thrown: ThrownValue, expr: &Expr) -> IntValue<'ctx> {
        let bool_ty = self.context.bool_type();
        if let ExprKind::Ident(name) = expr.kind() {
            if self
                .async_catch_cleanup_scopes
                .iter()
                .rev()
                .any(|scope| scope.binding == *name && scope.transferred)
            {
                return bool_ty.const_int(1, false);
            }
            if let Some((_, slot)) = self
                .catch_error_owned_slots
                .iter()
                .rev()
                .find(|(bound, _)| bound == name)
            {
                return self
                    .builder
                    .build_load(bool_ty, *slot, "throw.rethrow.owned")
                    .unwrap()
                    .into_int_value();
            }
        }
        if matches!(thrown, ThrownValue::Str) {
            bool_ty.const_int(self.thrown_value_is_owned(expr) as u64, false)
        } else {
            bool_ty.const_zero()
        }
    }

    /// Whether `expr`, thrown as a `string`, is provably an allocation the
    /// catch handler may free, as opposed to a literal, a parameter, or
    /// anything else this pass cannot vouch for.
    ///
    /// Two shapes qualify: a fresh allocation at the throw site itself
    /// (`throw "a".toUpperCase()`), and a local bound from one earlier in this
    /// scope (`throw held`), found by checking the same `owned_native_vars`
    /// bookkeeping that decides whether this scope's own cleanup would have
    /// freed it. Anything else defaults to false, which only costs a leak.
    fn thrown_value_is_owned(&self, expr: &Expr) -> bool {
        if self.async_owned_string_expression(expr) {
            return true;
        }
        let ExprKind::Ident(name) = expr.kind() else {
            return false;
        };
        self.owned_native_vars
            .iter()
            .rev()
            .find_map(|scope| scope.get(name))
            .is_some_and(|plan| *plan == ReleasePlan::Deep)
    }

    /// The Promise to reject and the message to reject it with, when this throw is
    /// emitted inside an async poll and the thrown value carries a message the
    /// rejection contract can transport. A rejection is textual, so a thrown
    /// `Error` contributes its `message` and a thrown `string` contributes itself.
    pub(super) fn async_throw_rejection(
        &mut self,
        travels_as: &Type,
        value: BasicValueEnum<'ctx>,
        thrown: ThrownValue,
    ) -> Result<Option<(PointerValue<'ctx>, AsyncRejection<'ctx>)>, String> {
        let Some(async_result) = self.async_results.last().copied() else {
            return Ok(None);
        };
        let thrown_type = Some(self.resolve_type(travels_as));
        let rejection = match thrown {
            ThrownValue::Str => AsyncRejection::Message(value),
            // `Error` is `message` then `code`: both travel, so an awaiting
            // `catch (error)` reads the code that was thrown.
            ThrownValue::ErrorMessage => AsyncRejection::Structured {
                code_index: 1,
                message_index: 0,
            },
            // The same shape the awaiting `catch` materializes (see
            // `is_structured_error_binding`), so the two sides agree on where
            // `code` and `message` are.
            ThrownValue::Other | ThrownValue::Coded(_)
                if thrown_type
                    .as_ref()
                    .is_some_and(|ty| self.is_structured_error_binding(ty)) =>
            {
                AsyncRejection::Structured {
                    code_index: 0,
                    message_index: 1,
                }
            }
            // Any other interface still fails the Promise: the rejection's text
            // is its `message` when it has one, and the value itself travels
            // in the thrown cell attached right after.
            ThrownValue::Other | ThrownValue::Coded(_) if matches!(&thrown_type, Some(Type::Named(name)) if self.interfaces.contains_key(name)) =>
            {
                let thrown_type = thrown_type.clone().expect("matched a named type");
                let message_index =
                    self.struct_field_index(&thrown_type, "message")
                        .filter(|index| {
                            matches!(&thrown_type, Type::Named(name) if self
                            .interfaces
                            .get(name)
                            .and_then(|fields| fields.get(*index as usize))
                            .is_some_and(|field| matches!(field.ty, Type::Str)))
                        });
                let message = match message_index {
                    Some(index) => self
                        .builder
                        .build_extract_value(
                            value.into_struct_value(),
                            index,
                            "async.throw.message",
                        )
                        .map_err(|error| error.to_string())?,
                    None => self.const_string_abi("a thrown value", "async.throw.message.default"),
                };
                AsyncRejection::Message(message)
            }
            _ => return Ok(None),
        };
        Ok(Some((async_result, rejection)))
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

    pub(super) fn emit_throw_value(
        &mut self,
        value: BasicValueEnum<'ctx>,
        thrown: ThrownValue,
        fn_val: FunctionValue<'ctx>,
        thrown_type: &Type,
    ) -> Result<(), String> {
        self.emit_throw_value_in_async(
            value,
            thrown,
            fn_val,
            None,
            self.context.bool_type().const_zero(),
            thrown_type,
        )
    }

    /// `async_throw` carries the Promise this poll settles and the message to
    /// reject it with, when the throw happens inside an async frame.
    ///
    /// `owned` says whether the value is an allocation the catch may free, see
    /// `emit_thrown_value_owned_bit`. Every non-`string` throw passes a constant
    /// `false`: it is simply not acted on for those, so `false` is exactly "not
    /// applicable". A rethrow of a tracked catch binding passes a *loaded*
    /// value instead of a constant, which is the whole reason this is an
    /// `IntValue` rather than a plain `bool`.
    pub(super) fn emit_throw_value_in_async(
        &mut self,
        value: BasicValueEnum<'ctx>,
        thrown: ThrownValue,
        fn_val: FunctionValue<'ctx>,
        async_throw: Option<(PointerValue<'ctx>, AsyncRejection<'ctx>)>,
        owned: IntValue<'ctx>,
        thrown_type: &Type,
    ) -> Result<(), String> {
        self.emit_throw_value_caught_as(
            value,
            None,
            thrown,
            fn_val,
            async_throw,
            owned,
            thrown_type,
        )
    }

    /// [`Self::emit_throw_value_in_async`] with the representation the catch
    /// reads, when it differs from the thrown value's own (an `unknown` catch
    /// reads a tagged union). Only the caught path stores `caught_value`: the
    /// uncaught paths report and release the value as the type it was thrown as.
    pub(super) fn emit_throw_value_caught_as(
        &mut self,
        value: BasicValueEnum<'ctx>,
        caught_value: Option<BasicValueEnum<'ctx>>,
        thrown: ThrownValue,
        fn_val: FunctionValue<'ctx>,
        async_throw: Option<(PointerValue<'ctx>, AsyncRejection<'ctx>)>,
        owned: IntValue<'ctx>,
        thrown_type: &Type,
    ) -> Result<(), String> {
        let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
        let i32_ty = self.context.i32_type();
        let catch_top_global = self.get_or_declare_catch_top();

        // Load the current catch context pointer from TLS.
        let catch_top = self
            .builder
            .build_load(ptr_ty, catch_top_global.as_pointer_value(), "throw.ctx")
            .unwrap()
            .into_pointer_value();

        let is_null = self
            .builder
            .build_is_null(catch_top, "throw.is_null")
            .unwrap();

        let do_throw_bb = self.context.append_basic_block(fn_val, "throw.longjmp");
        let uncaught_bb = self.context.append_basic_block(fn_val, "throw.uncaught");
        self.builder
            .build_conditional_branch(is_null, uncaught_bb, do_throw_bb)
            .unwrap();

        // ── Caught: move the value into a cell and jump to the catch ─────────
        self.builder.position_at_end(do_throw_bb);
        // The thrower's stack is gone once the jump lands, so the value moves
        // to the heap. The tag says which type it is, so the catch that takes
        // it never reads it with another type's layout, and frees the cell.
        //
        // What travels is the representation the *catch* reads: an `unknown`
        // catch holds a tagged union, so the cell is sized and written for the
        // union, not for the scalar that was thrown. The uncaught paths below
        // keep reading `value`, which is the type it was thrown as.
        let stored = caught_value.unwrap_or(value);
        let value_size = stored
            .get_type()
            .size_of()
            .ok_or("internal: a thrown value has no size")?;
        let (malloc, size) = self.declare_malloc(value_size);
        let cell = self
            .builder
            .build_call(malloc, &[size.into()], "throw.cell")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .ok_or("internal: malloc returned no value")?
            .into_pointer_value();
        self.builder.build_store(cell, stored).unwrap();
        let tag = self
            .context
            .i64_type()
            .const_int(self.thrown_type_tag(thrown_type), false);
        self.emit_jump_to_catch(catch_top, tag, cell, owned);

        // ── Uncaught here: inside an async function it rejects the Promise ───
        //
        // A `throw` that no `catch` of this function handles is how an async
        // function fails: it settles the Promise the poll owns as rejected, and
        // the caller observes it through `await`. Only a throw outside any async
        // frame reaches the abort below.
        self.builder.position_at_end(uncaught_bb);
        if let Some((async_result, rejection)) = async_throw {
            // The rejection also carries the thrown value, so an awaiting
            // `catch` that names its type reads every field and not only the
            // text below.
            //
            // Handed over before the rejection, never after. `reject_pending`
            // releases the lock and wakes the waiters as it returns, so a tag
            // attached afterwards can be read as 0 by an awaiting task already
            // running on another worker, and a union `catch` then read a thrown
            // `string` as the module error with `ERR_RUNTIME` for a code. The
            // runtime stages the cell on the pending promise and the rejection
            // publishes both under one lock.
            self.emit_attach_thrown_cell(async_result, value, thrown_type)?;
            self.emit_async_reject_call(async_result, rejection, value)?;
            let release = self
                .context
                .append_basic_block(fn_val, "async.throw.release");
            let completed = self
                .context
                .append_basic_block(fn_val, "async.throw.completed");
            self.builder
                .build_conditional_branch(owned, release, completed)
                .unwrap();
            self.builder.position_at_end(release);
            // The rejection copied the thrown value's public error fields, so
            // an owned `Error` rethrow gives up both strings here. Releasing
            // only `message` left the cloned `code` behind on every async
            // rethrow; releasing the catch binding before this call instead
            // handed freed strings to the runtime while it copied them.
            if matches!(self.resolve_type(thrown_type), Type::Named(ref name) if name == "Error") {
                let error = value.into_struct_value();
                for (index, label) in [(0, "message"), (1, "code")] {
                    let field = self
                        .builder
                        .build_extract_value(error, index, &format!("async.throw.owned.{label}"))
                        .map_err(|error| error.to_string())?
                        .into_struct_value();
                    self.emit_string_release(field)?;
                }
            } else if matches!(thrown, ThrownValue::Str) {
                self.emit_string_release(value.into_struct_value())?;
            } else if matches!(thrown, ThrownValue::Validation) {
                let free = self.declare_libc_fn("free", &[ptr_ty.into()], None);
                self.builder.build_call(free, &[value.into()], "").unwrap();
            }
            self.builder.build_unconditional_branch(completed).unwrap();
            self.builder.position_at_end(completed);
            self.builder
                .build_return(Some(&i32_ty.const_int(1, false)))
                .unwrap();
            return Ok(());
        }
        let dprintf = self.declare_dprintf();
        let msg: BasicValueEnum<'ctx> = match thrown {
            ThrownValue::Str if self.is_string_value(value) => value,
            ThrownValue::Str => self.const_string_abi("<error>", "throw.generic"),
            // A `ValidationError` knows the field, the rule and the reason, so
            // the abort line says them instead of `<error>`.
            ThrownValue::Validation => {
                // A `ValidationError` is held by value as
                // `{ name, message, { data, len, cap } }`. Its fields go to the
                // runtime one by one, so the layout stays the compiler's.
                let error = value.into_struct_value();
                let message = self
                    .builder
                    .build_extract_value(error, 1, "throw.validation.message")
                    .unwrap();
                let issues = self
                    .builder
                    .build_extract_value(error, 2, "throw.validation.issues")
                    .unwrap()
                    .into_struct_value();
                let data = self
                    .builder
                    .build_extract_value(issues, 0, "throw.validation.issues.data")
                    .unwrap();
                let count = self
                    .builder
                    .build_extract_value(issues, 1, "throw.validation.issues.len")
                    .unwrap();
                // The runtime takes the count as `usize`, which is narrower than
                // the extracted `i64` on wasm.
                let count = self.truncate_to_usize(count.into_int_value());
                let describe = self.declare_libc_fn(
                    "tyrus_validation_error_describe",
                    &[
                        self.string_abi_type(),
                        ptr_ty.into(),
                        self.usize_type().into(),
                    ],
                    Some(self.string_abi_type()),
                );
                self.builder
                    .build_call(
                        describe,
                        &[message.into(), data.into(), count.into()],
                        "throw.validation.describe",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .ok_or_else(|| {
                        "internal: tyrus_validation_error_describe did not return a value"
                            .to_string()
                    })?
            }
            ThrownValue::Other => self.const_string_abi("<error>", "throw.generic"),
            ThrownValue::ErrorMessage => self
                .builder
                .build_extract_value(value.into_struct_value(), 0, "throw.error.message")
                .map_err(|error| error.to_string())?,
            // The code is printed ahead of the message, below.
            ThrownValue::Coded(_) => self
                .builder
                .build_extract_value(value.into_struct_value(), 1, "throw.coded.message")
                .map_err(|error| error.to_string())?,
        };
        // A `string` carries no terminator, so every read is bounded by `%.*s`
        // and the recorded byte count. `%s` ran past the end of the buffer and
        // printed whatever followed it in memory: a thrown literal came out as
        // `<error>zz<error>`, the bytes of the next literal in `.rodata`.
        let bounded =
            |text: BasicValueEnum<'ctx>| -> Result<[BasicMetadataValueEnum<'ctx>; 2], String> {
                let text = text.into_struct_value();
                let length = self.string_byte_len(text)?;
                let precision = self
                    .builder
                    .build_int_truncate(length, i32_ty, "throw.print.precision")
                    .map_err(|error| error.to_string())?;
                Ok([precision.into(), self.string_data_ptr(text)?.into()])
            };
        let format = match thrown {
            ThrownValue::Coded(name) => format!("uncaught exception: {name} (%.*s): %.*s\n"),
            ThrownValue::ErrorMessage => "uncaught exception: Error: %.*s\n".to_string(),
            _ => "uncaught exception: %.*s\n".to_string(),
        };
        let fmt_str = self
            .builder
            .build_global_string_ptr(&format, "throw.fmt")
            .unwrap();
        let mut args: Vec<BasicMetadataValueEnum<'ctx>> = vec![
            i32_ty.const_int(2, false).into(),
            fmt_str.as_pointer_value().into(),
        ];
        if let ThrownValue::Coded(_) = thrown {
            let code = self
                .builder
                .build_extract_value(value.into_struct_value(), 0, "throw.coded.code")
                .map_err(|error| error.to_string())?;
            args.extend(bounded(code)?);
        }
        args.extend(bounded(msg)?);
        self.builder.build_call(dprintf, &args, "").unwrap();
        let exit = self.declare_libc_fn("exit", &[i32_ty.into()], None);
        self.builder
            .build_call(exit, &[i32_ty.const_int(1, false).into()], "")
            .unwrap();
        self.builder.build_unreachable().unwrap();

        let _ = fn_val;
        Ok(())
    }

    /// Must be called immediately after the loop body's `push_scope`, which
    /// every loop does. That scope is where a `break` or a `continue` unwinds
    /// to: releasing from it inwards frees what the iteration owns, and
    /// releasing past it would free the loop's own bindings, a `for` counter
    /// among them, while the loop is still running.
    pub(super) fn push_loop_control(
        &mut self,
        continue_block: BasicBlock<'ctx>,
        break_block: BasicBlock<'ctx>,
    ) {
        self.push_loop_control_with_finally_depth(
            continue_block,
            break_block,
            self.finally_scopes.len(),
        );
    }

    /// Loop-control push for a `loop` expression: the break target carries the
    /// slot `break value` stores into, outliving the body scope, so the value
    /// survives the body's owned-value cleanup.
    pub(super) fn push_value_loop_control(
        &mut self,
        continue_block: BasicBlock<'ctx>,
        break_block: BasicBlock<'ctx>,
        value_slot: PointerValue<'ctx>,
        value_type: Type,
    ) {
        let body_scope = self
            .owned_native_vars
            .len()
            .checked_sub(1)
            .expect("internal: loop control pushed without a body scope");
        self.loop_stack
            .push((continue_block, break_block, body_scope));
        let finally_depth = self.finally_scopes.len();
        self.break_targets.push(BreakTarget {
            block: break_block,
            finally_depth,
            validation_depth: self.validation_cleanup_scopes.len(),
            scope_depth: body_scope,
            value_slot: Some((value_slot, value_type)),
        });
        self.break_targets
            .last_mut()
            .expect("internal: loop break target was not pushed")
            .finally_depth = finally_depth;
    }

    pub(super) fn push_loop_control_with_finally_depth(
        &mut self,
        continue_block: BasicBlock<'ctx>,
        break_block: BasicBlock<'ctx>,
        finally_depth: usize,
    ) {
        let body_scope = self
            .owned_native_vars
            .len()
            .checked_sub(1)
            .expect("internal: loop control pushed without a body scope");
        self.loop_stack
            .push((continue_block, break_block, body_scope));
        self.push_break_target_at(break_block, body_scope);
        self.break_targets
            .last_mut()
            .expect("internal: loop break target was not pushed")
            .finally_depth = finally_depth;
    }

    pub(super) fn pop_loop_control(&mut self) {
        self.loop_stack
            .pop()
            .expect("internal: missing loop control target");
        self.break_targets
            .pop()
            .expect("internal: missing loop break target");
    }

    /// A `switch` pushes its target before its case scopes exist, so the depth
    /// it unwinds to is simply the current one. A loop pushes its target after
    /// its body scope, and passes that scope's depth explicitly through
    /// [`Self::push_break_target_at`].
    pub(super) fn push_break_target(&mut self, block: BasicBlock<'ctx>) {
        self.push_break_target_at(block, self.owned_native_vars.len());
    }

    pub(super) fn push_break_target_at(&mut self, block: BasicBlock<'ctx>, scope_depth: usize) {
        self.break_targets.push(BreakTarget {
            block,
            finally_depth: self.finally_scopes.len(),
            validation_depth: self.validation_cleanup_scopes.len(),
            scope_depth,
            value_slot: None,
        });
    }

    pub(super) fn pop_break_target(&mut self) {
        self.break_targets
            .pop()
            .expect("internal: missing break target");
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

    pub(super) fn emit_deferred_finalizers_in_current_scope(
        &mut self,
        reason: ScopeExitReason,
    ) -> Result<(), String> {
        let depth = self
            .deferred_scopes
            .len()
            .checked_sub(1)
            .ok_or("internal: deferred finalizer scope stack is empty")?;
        if self.deferred_scopes[depth].is_empty() {
            return Ok(());
        }
        let fn_val = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: deferred finalizer outside a function")?;
        self.emit_deferred_finalizers_since(fn_val, depth, reason)
    }

    pub(super) fn emit_deferred_finalizers_since(
        &mut self,
        fn_val: FunctionValue<'ctx>,
        depth: usize,
        reason: ScopeExitReason,
    ) -> Result<(), String> {
        let saved = self.deferred_scopes.clone();
        let exiting_scopes = self.deferred_scopes[depth..].to_vec();
        let result = (|| {
            for scope in exiting_scopes.into_iter().rev() {
                if reason.runs_errdefer() {
                    for finalizer in scope
                        .iter()
                        .rev()
                        .filter(|finalizer| matches!(finalizer.kind, DeferKind::OnError))
                    {
                        for stmt in &finalizer.body {
                            if self.current_block_terminated() {
                                return Ok(());
                            }
                            self.emit_stmt(stmt, fn_val)?;
                        }
                    }
                }
                for finalizer in scope
                    .iter()
                    .rev()
                    .filter(|finalizer| matches!(finalizer.kind, DeferKind::Always))
                {
                    for stmt in &finalizer.body {
                        if self.current_block_terminated() {
                            return Ok(());
                        }
                        self.emit_stmt(stmt, fn_val)?;
                    }
                }
            }
            Ok(())
        })();
        self.deferred_scopes = saved;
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

    fn emit_validation_error_cleanup_slot(&self, error_slot: PointerValue<'ctx>) {
        let error_type = self
            .llvm_type(&Type::Named("ValidationError".to_string()))
            .into_struct_type();
        let error = self
            .builder
            .build_load(error_type, error_slot, "validation.cleanup.error")
            .unwrap()
            .into_struct_value();
        let issues = self
            .builder
            .build_extract_value(error, 2, "validation.cleanup.issues")
            .unwrap()
            .into_struct_value();
        let data = self
            .builder
            .build_extract_value(issues, 0, "validation.cleanup.data")
            .unwrap()
            .into_pointer_value();
        let count = self
            .builder
            .build_extract_value(issues, 1, "validation.cleanup.count")
            .unwrap()
            .into_int_value();
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let free = self.declare_libc_fn(
            "tyrus_validation_issues_free",
            &[ptr_type.into(), self.usize_type().into()],
            None,
        );
        self.builder
            .build_call(free, &[data.into(), count.into()], "")
            .unwrap();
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

    fn emit_pending_validation_cleanups_for_throw(&self, expr: &Expr) {
        let transferred = match expr.kind() {
            ExprKind::Ident(name) => self.load_var(name).map(|(slot, _)| slot),
            _ => None,
        };
        for scope in self.validation_cleanup_scopes.iter().rev() {
            if scope.transferred {
                continue;
            }
            if transferred.is_some_and(|slot| slot == scope.error_slot) {
                continue;
            }
            self.emit_validation_error_cleanup_slot(scope.error_slot);
        }
    }

    /// Emit `try { … } catch (binding: T) { … } [finally { … }]`.
    ///
    /// Uses setjmp/longjmp so that `throw` propagates across function call
    /// boundaries. On the happy path no branching overhead is incurred; the
    /// setjmp frame is allocated on the stack and linked into the thread-local
    /// `tyrus.catch.top` linked list.
    /// Attaches a deep copy of `value` to the rejected `promise`, with the tag
    /// of `thrown_type`. A copy, because the value may borrow storage this poll
    /// is about to leave, and the rejection outlives it.
    pub(super) fn emit_attach_thrown_cell(
        &mut self,
        promise: PointerValue<'ctx>,
        value: BasicValueEnum<'ctx>,
        thrown_type: &Type,
    ) -> Result<(), String> {
        let resolved = self.resolve_type(thrown_type);
        // An `Error` is fully described by the text the rejection already holds.
        // A `string` travels too: without its tag a union `catch` of a module
        // error and text read it as the module error, and a `catch` naming
        // only a module error took it.
        let carries_shape = match &resolved {
            Type::Str => true,
            Type::Named(name) => name != "Error" && self.interfaces.contains_key(name),
            Type::Union(variants) => !Self::union_is_payload_free(variants),
            _ => false,
        };
        if !carries_shape {
            return Ok(());
        }
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let size = value
            .get_type()
            .size_of()
            .ok_or("internal: a thrown value has no size")?;
        let (malloc, size) = self.declare_malloc(size);
        let cell = self
            .builder
            .build_call(malloc, &[size.into()], "async.throw.cell")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .ok_or("internal: malloc returned no value")?
            .into_pointer_value();
        self.emit_async_clone_value_into(cell, value, &resolved)?;
        let drop = self.emit_async_object_payload_drop(&resolved)?;
        let attach = self.declare_libc_fn(
            "tyrus_promise_attach_thrown",
            &[
                pointer.into(),
                self.context.i64_type().into(),
                pointer.into(),
                pointer.into(),
            ],
            None,
        );
        let tag = self
            .context
            .i64_type()
            .const_int(self.thrown_type_tag(&resolved), false);
        self.builder
            .build_call(
                attach,
                &[
                    promise.into(),
                    tag.into(),
                    cell.into(),
                    drop.as_global_value().as_pointer_value().into(),
                ],
                "",
            )
            .unwrap();
        Ok(())
    }

    /// Leaves `tag`, `cell` and the ownership bit in the catch context
    /// `catch_top` and jumps to it.
    fn emit_jump_to_catch(
        &self,
        catch_top: PointerValue<'ctx>,
        tag: IntValue<'ctx>,
        cell: PointerValue<'ctx>,
        owned: IntValue<'ctx>,
    ) {
        let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
        let i32_ty = self.context.i32_type();
        let ctx_ty = self.catch_ctx_type();
        let tag_field = self
            .builder
            .build_struct_gep(ctx_ty, catch_top, 4, "throw.tag_field")
            .unwrap();
        self.builder.build_store(tag_field, tag).unwrap();
        let cell_field = self
            .builder
            .build_struct_gep(ctx_ty, catch_top, 5, "throw.cell_field")
            .unwrap();
        self.builder.build_store(cell_field, cell).unwrap();
        let owned_ptr_field = self
            .builder
            .build_struct_gep(ctx_ty, catch_top, 3, "throw.owned_ptr_field")
            .unwrap();
        let owned_ptr = self
            .builder
            .build_load(ptr_ty, owned_ptr_field, "throw.owned_ptr")
            .unwrap()
            .into_pointer_value();
        self.builder.build_store(owned_ptr, owned).unwrap();
        let jbuf = self
            .builder
            .build_struct_gep(ctx_ty, catch_top, 0, "throw.jbuf")
            .unwrap();
        let longjmp = self.declare_libc_fn("longjmp", &[ptr_ty.into(), i32_ty.into()], None);
        self.builder
            .build_call(
                longjmp,
                &[jbuf.into(), i32_ty.const_int(1, false).into()],
                "",
            )
            .unwrap();
        self.builder.build_unreachable().unwrap();
    }

    /// Takes what a `throw` left in `context_slot` into `error_slot` as
    /// `catch_type`, or passes it on when it is not a type this `catch`
    /// handles. `forward_finally` is the `finally` of this `try`, which runs
    /// before the value leaves.
    ///
    /// Leaves the builder on the path where the value was accepted.
    pub(super) fn emit_receive_thrown_cell(
        &mut self,
        context_slot: PointerValue<'ctx>,
        catch_type: &Type,
        error_slot: PointerValue<'ctx>,
        forward_finally: &[Stmt],
        fn_val: FunctionValue<'ctx>,
        subtype_storage: Option<&ErrorSubtypeStorage<'ctx>>,
    ) -> Result<(), String> {
        let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
        let i64_ty = self.context.i64_type();
        let ctx_ty = self.catch_ctx_type();
        let tag_field = self
            .builder
            .build_struct_gep(ctx_ty, context_slot, 4, "catch.tag_field")
            .unwrap();
        let tag = self
            .builder
            .build_load(i64_ty, tag_field, "catch.tag")
            .unwrap()
            .into_int_value();
        if let Some(storage) = subtype_storage {
            self.builder.build_store(storage.tag_slot, tag).unwrap();
        }
        let cell_field = self
            .builder
            .build_struct_gep(ctx_ty, context_slot, 5, "catch.cell_field")
            .unwrap();
        let cell = self
            .builder
            .build_load(ptr_ty, cell_field, "catch.cell")
            .unwrap()
            .into_pointer_value();
        let accepted = self.context.append_basic_block(fn_val, "catch.accepted");
        let forward = self.context.append_basic_block(fn_val, "catch.forward");
        let resolved = self.resolve_type(catch_type);
        match &resolved {
            Type::Union(variants) if !Self::union_is_payload_free(variants) => {
                for (index, variant) in variants.iter().enumerate() {
                    let matched = self.context.append_basic_block(fn_val, "catch.variant");
                    let next = self
                        .context
                        .append_basic_block(fn_val, "catch.variant.next");
                    let is_variant = self
                        .builder
                        .build_int_compare(
                            IntPredicate::EQ,
                            tag,
                            i64_ty.const_int(self.thrown_type_tag(variant), false),
                            "catch.is_variant",
                        )
                        .unwrap();
                    self.builder
                        .build_conditional_branch(is_variant, matched, next)
                        .unwrap();
                    self.builder.position_at_end(matched);
                    let payload = self
                        .builder
                        .build_load(self.llvm_type(variant), cell, "catch.variant.value")
                        .unwrap();
                    self.store_union_variant(variants, error_slot, index as u8, payload)?;
                    self.builder.build_unconditional_branch(accepted).unwrap();
                    self.builder.position_at_end(next);
                }
                self.builder.build_unconditional_branch(forward).unwrap();
            }
            _ => {
                // `catch (error)` also takes every `Error` subtype, projected to
                // its `message` and `code` by field name, since a subtype lays
                // them out in its own order.
                if matches!(&resolved, Type::Named(name) if name == "Error") {
                    let mut subtypes = self
                        .interfaces
                        .keys()
                        .filter(|name| self.interface_extends_error(name))
                        .cloned()
                        .collect::<Vec<_>>();
                    subtypes.sort();
                    for subtype in subtypes {
                        let subtype = Type::Named(subtype);
                        let (Some(message_index), Some(code_index)) = (
                            self.struct_field_index(&subtype, "message"),
                            self.struct_field_index(&subtype, "code"),
                        ) else {
                            continue;
                        };
                        let projected = self
                            .context
                            .append_basic_block(fn_val, "catch.error.subtype");
                        let next = self
                            .context
                            .append_basic_block(fn_val, "catch.error.subtype.next");
                        let is_subtype = self
                            .builder
                            .build_int_compare(
                                IntPredicate::EQ,
                                tag,
                                i64_ty.const_int(self.thrown_type_tag(&subtype), false),
                                "catch.is_error_subtype",
                            )
                            .unwrap();
                        self.builder
                            .build_conditional_branch(is_subtype, projected, next)
                            .unwrap();
                        self.builder.position_at_end(projected);
                        let value = self
                            .builder
                            .build_load(self.llvm_type(&subtype), cell, "catch.error.subtype.value")
                            .unwrap()
                            .into_struct_value();
                        // Kept whole, so `error is S` can read what the
                        // projection below drops.
                        if let (Some(storage), Type::Named(subtype_name)) =
                            (subtype_storage, &subtype)
                        {
                            if let Some((_, slot)) =
                                storage.slots.iter().find(|(name, _)| name == subtype_name)
                            {
                                self.builder.build_store(*slot, value).unwrap();
                            }
                        }
                        let message = self
                            .builder
                            .build_extract_value(
                                value,
                                message_index,
                                "catch.error.subtype.message",
                            )
                            .unwrap();
                        let code = self
                            .builder
                            .build_extract_value(value, code_index, "catch.error.subtype.code")
                            .unwrap();
                        let error = self
                            .builder
                            .build_insert_value(
                                self.llvm_type(&resolved).into_struct_type().const_zero(),
                                message,
                                0,
                                "catch.error.projected.message",
                            )
                            .unwrap();
                        let error = self
                            .builder
                            .build_insert_value(error, code, 1, "catch.error.projected.code")
                            .unwrap();
                        self.builder.build_store(error_slot, error).unwrap();
                        // Nothing keeps the whole value for `is` here, so the
                        // fields the projection dropped go now, under the
                        // same ownership bit that releases the `Error`.
                        if subtype_storage.is_none() {
                            let owned_ptr_field = self
                                .builder
                                .build_struct_gep(
                                    ctx_ty,
                                    context_slot,
                                    3,
                                    "catch.subtype.owned_ptr_field",
                                )
                                .unwrap();
                            let owned_ptr = self
                                .builder
                                .build_load(ptr_ty, owned_ptr_field, "catch.subtype.owned_ptr")
                                .unwrap()
                                .into_pointer_value();
                            let owned = self
                                .builder
                                .build_load(
                                    self.context.bool_type(),
                                    owned_ptr,
                                    "catch.subtype.owned",
                                )
                                .unwrap()
                                .into_int_value();
                            let release = self
                                .context
                                .append_basic_block(fn_val, "catch.subtype.release");
                            let released = self
                                .context
                                .append_basic_block(fn_val, "catch.subtype.released");
                            self.builder
                                .build_conditional_branch(owned, release, released)
                                .unwrap();
                            self.builder.position_at_end(release);
                            let whole = self
                                .builder
                                .build_alloca(self.llvm_type(&subtype), "catch.subtype.whole")
                                .unwrap();
                            self.builder.build_store(whole, value).unwrap();
                            self.emit_error_subtype_extra_fields_release(fn_val, &subtype, whole)?;
                            self.builder.build_unconditional_branch(released).unwrap();
                            self.builder.position_at_end(released);
                        }
                        self.builder.build_unconditional_branch(accepted).unwrap();
                        self.builder.position_at_end(next);
                    }
                }
                let matched = self.context.append_basic_block(fn_val, "catch.exact");
                let is_type = self
                    .builder
                    .build_int_compare(
                        IntPredicate::EQ,
                        tag,
                        i64_ty.const_int(self.thrown_type_tag(&resolved), false),
                        "catch.is_type",
                    )
                    .unwrap();
                self.builder
                    .build_conditional_branch(is_type, matched, forward)
                    .unwrap();
                self.builder.position_at_end(matched);
                let value = self
                    .builder
                    .build_load(self.llvm_type(&resolved), cell, "catch.value")
                    .unwrap();
                self.builder.build_store(error_slot, value).unwrap();
                self.builder.build_unconditional_branch(accepted).unwrap();
            }
        }

        // ── Not this catch's type: run this try's `finally` and pass it on ────
        self.builder.position_at_end(forward);
        let owned_ptr_field = self
            .builder
            .build_struct_gep(ctx_ty, context_slot, 3, "catch.forward.owned_ptr_field")
            .unwrap();
        let owned_ptr = self
            .builder
            .build_load(ptr_ty, owned_ptr_field, "catch.forward.owned_ptr")
            .unwrap()
            .into_pointer_value();
        let owned = self
            .builder
            .build_load(self.context.bool_type(), owned_ptr, "catch.forward.owned")
            .unwrap()
            .into_int_value();
        self.push_scope();
        for statement in forward_finally {
            if self.current_block_terminated() {
                break;
            }
            self.emit_stmt(statement, fn_val)?;
        }
        self.pop_scope();
        if !self.current_block_terminated() {
            self.emit_forward_thrown_cell(tag, cell, owned, fn_val)?;
        }

        self.builder.position_at_end(accepted);
        let free = self.declare_libc_fn("free", &[ptr_ty.into()], None);
        self.builder.build_call(free, &[cell.into()], "").unwrap();
        Ok(())
    }

    /// Passes a thrown cell to the next enclosing catch, the way a `throw`
    /// would: pending `finally` blocks and owned locals first, then the jump, or
    /// the uncaught path when no catch is left.
    fn emit_forward_thrown_cell(
        &mut self,
        tag: IntValue<'ctx>,
        cell: PointerValue<'ctx>,
        owned: IntValue<'ctx>,
        fn_val: FunctionValue<'ctx>,
    ) -> Result<(), String> {
        self.emit_pending_finally(fn_val, true, None)?;
        if self.current_block_terminated() {
            return Ok(());
        }
        self.emit_owned_value_cleanups_to_depth(self.enclosing_catch_scope_depth(), None)?;
        let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
        let i32_ty = self.context.i32_type();
        let catch_top = self
            .builder
            .build_load(
                ptr_ty,
                self.get_or_declare_catch_top().as_pointer_value(),
                "forward.ctx",
            )
            .unwrap()
            .into_pointer_value();
        let is_null = self
            .builder
            .build_is_null(catch_top, "forward.is_null")
            .unwrap();
        let jump = self.context.append_basic_block(fn_val, "forward.longjmp");
        let uncaught = self.context.append_basic_block(fn_val, "forward.uncaught");
        self.builder
            .build_conditional_branch(is_null, uncaught, jump)
            .unwrap();
        self.builder.position_at_end(jump);
        self.emit_jump_to_catch(catch_top, tag, cell, owned);
        self.builder.position_at_end(uncaught);
        const MESSAGE: &str = "a thrown value reached no `catch` that handles its type";
        if let Some(promise) = self.async_results.last().copied() {
            // What may leave an async function is what it declares with
            // `throws`: each of those rejects the way a direct `throw` does,
            // with the value attached, so the awaiting `catch` reads it whole.
            let declared = self
                .throw_frames
                .last()
                .map(|frame| frame.throws.clone())
                .unwrap_or_default();
            for declared_type in declared {
                let resolved = self.resolve_type(&declared_type);
                let thrown_kind = match &resolved {
                    Type::Str => ThrownValue::Str,
                    Type::Named(name) if name == "ValidationError" => continue,
                    _ => ThrownValue::Other,
                };
                let matched = self.context.append_basic_block(fn_val, "forward.declared");
                let next = self
                    .context
                    .append_basic_block(fn_val, "forward.declared.next");
                let is_declared = self
                    .builder
                    .build_int_compare(
                        IntPredicate::EQ,
                        tag,
                        self.context
                            .i64_type()
                            .const_int(self.thrown_type_tag(&resolved), false),
                        "forward.is_declared",
                    )
                    .unwrap();
                self.builder
                    .build_conditional_branch(is_declared, matched, next)
                    .unwrap();
                self.builder.position_at_end(matched);
                let value = self
                    .builder
                    .build_load(self.llvm_type(&resolved), cell, "forward.declared.value")
                    .unwrap();
                match self.async_throw_rejection(&resolved, value, thrown_kind)? {
                    Some(rejection) => {
                        let free = self.declare_libc_fn("free", &[ptr_ty.into()], None);
                        self.builder.build_call(free, &[cell.into()], "").unwrap();
                        self.emit_throw_value_in_async(
                            value,
                            thrown_kind,
                            fn_val,
                            Some(rejection),
                            owned,
                            &resolved,
                        )?;
                    }
                    None => {
                        self.builder.build_unconditional_branch(next).unwrap();
                    }
                }
                self.builder.position_at_end(next);
            }
            let reject = self.declare_libc_fn(
                "tyrus_promise_reject_pending",
                &[ptr_ty.into(), self.string_abi_type()],
                Some(i32_ty.into()),
            );
            let message = self.const_string_abi(MESSAGE, "forward.uncaught.message");
            self.builder
                .build_call(reject, &[promise.into(), message.into()], "forward.reject")
                .unwrap();
            self.builder
                .build_return(Some(&i32_ty.const_int(1, false)))
                .unwrap();
        } else {
            let dprintf = self.declare_dprintf();
            let format = self
                .builder
                .build_global_string_ptr(&format!("uncaught exception: {MESSAGE}\n"), "forward.fmt")
                .unwrap();
            self.builder
                .build_call(
                    dprintf,
                    &[
                        i32_ty.const_int(2, false).into(),
                        format.as_pointer_value().into(),
                    ],
                    "",
                )
                .unwrap();
            let exit = self.declare_libc_fn("exit", &[i32_ty.into()], None);
            self.builder
                .build_call(exit, &[i32_ty.const_int(1, false).into()], "")
                .unwrap();
            self.builder.build_unreachable().unwrap();
        }
        Ok(())
    }

    pub(super) fn emit_try_catch(
        &mut self,
        try_body: &[Stmt],
        catch_binding: &str,
        catch_type: &Type,
        catch_body: &[Stmt],
        finally_body: Option<&[Stmt]>,
        fn_val: FunctionValue<'ctx>,
    ) -> Result<(), String> {
        let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
        let i32_ty = self.context.i32_type();
        let ctx_ty = self.catch_ctx_type();
        let err_llvm_ty = self.llvm_type(catch_type);

        // ── Allocate error slot and catch context on the stack ────────────────
        let err_slot = self.builder.build_alloca(err_llvm_ty, "try.err").unwrap();
        let ctx_slot = self.builder.build_alloca(ctx_ty, "try.ctx").unwrap();
        let owned_slot = self
            .builder
            .build_alloca(self.context.bool_type(), "try.err.owned")
            .unwrap();
        // Defaults to "not owned": a throw that somehow bypassed this context
        // (there is none today, but this is the safe default regardless) then
        // leaves the value unfreed rather than freeing memory it never owned.
        self.builder
            .build_store(owned_slot, self.context.bool_type().const_zero())
            .unwrap();

        let catch_top_global = self.get_or_declare_catch_top();
        let catch_top_ptr = catch_top_global.as_pointer_value();

        // ctx.prev = tyrus.catch.top
        let prev = self
            .builder
            .build_load(ptr_ty, catch_top_ptr, "try.prev")
            .unwrap();
        let prev_field = self
            .builder
            .build_struct_gep(ctx_ty, ctx_slot, 2, "try.ctx.prev")
            .unwrap();
        self.builder.build_store(prev_field, prev).unwrap();

        // ctx.err_ptr = err_slot
        let err_ptr_field = self
            .builder
            .build_struct_gep(ctx_ty, ctx_slot, 1, "try.ctx.err_ptr")
            .unwrap();
        self.builder.build_store(err_ptr_field, err_slot).unwrap();

        // ctx.owned_ptr = owned_slot
        let owned_ptr_field = self
            .builder
            .build_struct_gep(ctx_ty, ctx_slot, 3, "try.ctx.owned_ptr")
            .unwrap();
        self.builder
            .build_store(owned_ptr_field, owned_slot)
            .unwrap();

        // tyrus.catch.top = ctx
        self.builder.build_store(catch_top_ptr, ctx_slot).unwrap();

        // ── Call setjmp ───────────────────────────────────────────────────────
        let jbuf = self
            .builder
            .build_struct_gep(ctx_ty, ctx_slot, 0, "try.jbuf")
            .unwrap();
        let setjmp = self.declare_setjmp();
        let setjmp_ret = self
            .builder
            .build_call(setjmp, &[jbuf.into()], "try.setjmp")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();

        let caught = self
            .builder
            .build_int_compare(
                IntPredicate::NE,
                setjmp_ret,
                i32_ty.const_zero(),
                "try.caught",
            )
            .unwrap();

        let try_body_bb = self.context.append_basic_block(fn_val, "try.body");
        let catch_body_bb = self.context.append_basic_block(fn_val, "try.catch.body");
        let after_bb = self.context.append_basic_block(fn_val, "try.after");
        let merge_bb = if finally_body.is_some() {
            self.context.append_basic_block(fn_val, "try.merge")
        } else {
            after_bb
        };

        self.builder
            .build_conditional_branch(caught, catch_body_bb, try_body_bb)
            .unwrap();

        // ── Try body ──────────────────────────────────────────────────────────
        self.builder.position_at_end(try_body_bb);
        // Every active `try` is a throw boundary, even without `finally`.
        // The empty sentinel prevents a throw handled by this `catch` from
        // unwinding an enclosing `finally` before the local handler runs.
        self.finally_scopes.push(FinallyScope {
            body: finally_body.unwrap_or_default().to_vec(),
            catches_throw: false,
            loop_depth: self.loop_stack.len(),
        });
        self.push_scope();
        let catch_scope_depth = self.owned_native_vars.len().saturating_sub(1);
        self.push_throw_catch_target(catch_type);
        self.catch_context_restores.push((
            catch_top_ptr,
            prev.into_pointer_value(),
            catch_scope_depth,
        ));
        self.catch_binding_types.push(catch_type.clone());
        for stmt in try_body {
            if self.current_block_terminated() {
                break;
            }
            self.emit_stmt(stmt, fn_val)?;
        }
        self.catch_binding_types.pop();
        self.catch_context_restores.pop();
        self.pop_throw_catch_target();
        self.pop_scope();
        self.finally_scopes.pop();
        if !self.current_block_terminated() {
            // Normal exit: restore tyrus.catch.top to prev before continuing.
            self.builder.build_store(catch_top_ptr, prev).unwrap();
            self.builder.build_unconditional_branch(after_bb).unwrap();
        }

        // ── Catch body ────────────────────────────────────────────────────────
        self.builder.position_at_end(catch_body_bb);
        // Restore tyrus.catch.top first so that a throw inside catch targets
        // the outer frame rather than re-entering this one.
        self.builder.build_store(catch_top_ptr, prev).unwrap();
        let subtype_storage = self.error_subtype_storage(catch_binding, catch_type)?;
        self.emit_receive_thrown_cell(
            ctx_slot,
            catch_type,
            err_slot,
            finally_body.unwrap_or_default(),
            fn_val,
            subtype_storage.as_ref(),
        )?;
        if let Some(body) = finally_body {
            self.finally_scopes.push(FinallyScope {
                body: body.to_vec(),
                catches_throw: true,
                loop_depth: self.loop_stack.len(),
            });
        }
        self.push_scope();
        let e_val = self
            .builder
            .build_load(err_llvm_ty, err_slot, catch_binding)
            .unwrap();
        let e_slot = self
            .builder
            .build_alloca(err_llvm_ty, catch_binding)
            .unwrap();
        self.builder.build_store(e_slot, e_val).unwrap();
        self.store_var(catch_binding, e_slot, catch_type.clone());
        let keeps_subtypes = subtype_storage.is_some();
        let kept_subtypes = subtype_storage.clone();
        if let Some(storage) = subtype_storage {
            self.catch_error_subtypes.push(storage);
        }
        let owns_validation_issues =
            matches!(catch_type, Type::Named(name) if name == "ValidationError");
        if owns_validation_issues {
            self.validation_cleanup_scopes.push(ValidationCleanupScope {
                error_slot: e_slot,
                loop_depth: self.loop_stack.len(),
                transferred: false,
            });
        }
        if let Some(completion) = self.async_finally_completion_scopes.last_mut() {
            completion.intercept_throw = true;
        }
        // Lets a `throw catch_binding;` inside this body forward the runtime
        // ownership bit this catch received, instead of a static recheck, a
        // catch binding is never a registered scope-owned local, so a static
        // check would always answer "not owned" and the string would leak
        // further up rather than continuing to be tracked. Only meaningful for
        // a `string` catch type, since that is the only one the bit is read for.
        //
        // An `unknown` catch joins them: its `string` variant is handed over
        // exactly like a `string` catch's value, and nothing released it before.
        let tracks_owned_rethrow = matches!(catch_type, Type::Str)
            || matches!(catch_type, Type::Named(name) if name == "Error")
            || tyrus_core::typeof_category::is_unknown_runtime_union(transparent_codegen_type(
                catch_type,
            ));
        if tracks_owned_rethrow {
            self.catch_error_owned_slots
                .push((catch_binding.to_string(), owned_slot));
            self.catch_binding_releases.push(CatchBindingRelease {
                function: fn_val,
                name: catch_binding.to_string(),
                owned_slot,
                error_slot: e_slot,
                catch_type: catch_type.clone(),
            });
        }
        for stmt in catch_body {
            if self.current_block_terminated() {
                break;
            }
            let transfers_binding = match stmt.kind() {
                StmtKind::Return(Some(expression)) | StmtKind::Throw(expression) => {
                    matches!(expression.kind(), ExprKind::Ident(name) if name == catch_binding)
                }
                _ => false,
            };
            // A `return` releases the binding where it is emitted instead, at
            // any depth and after its value is evaluated: releasing here, before
            // the statement, missed a `return` nested in an `if` (the usual
            // shape of `typeof error === "string"`) and freed what
            // `return error.toUpperCase()` was about to read.
            if !transfers_binding
                && matches!(
                    stmt.kind(),
                    StmtKind::Throw(_) | StmtKind::Break(_) | StmtKind::Continue
                )
            {
                self.emit_conditional_catch_binding_release(
                    fn_val, owned_slot, e_slot, catch_type,
                )?;
            }
            // What the projection to `Error` dropped is not part of what a
            // `return` hands on, so it goes on every exit but a rethrow of the
            // binding, which throws the subtype whole.
            let rethrows_subtype = transfers_binding
                && matches!(stmt.kind(), StmtKind::Throw(_))
                && self.async_results.is_empty();
            if let Some(storage) = kept_subtypes.as_ref().filter(|_| {
                !rethrows_subtype
                    && matches!(
                        stmt.kind(),
                        StmtKind::Return(_)
                            | StmtKind::Throw(_)
                            | StmtKind::Break(_)
                            | StmtKind::Continue
                    )
            }) {
                self.emit_error_subtype_storage_release(fn_val, storage, Some(owned_slot))?;
            }
            self.emit_stmt(stmt, fn_val)?;
        }
        if tracks_owned_rethrow {
            self.catch_binding_releases.pop();
            self.catch_error_owned_slots.pop();
        }
        if keeps_subtypes {
            self.catch_error_subtypes.pop();
        }
        if let Some(completion) = self.async_finally_completion_scopes.last_mut() {
            completion.intercept_throw = false;
        }
        let validation_cleanup =
            owns_validation_issues.then(|| self.validation_cleanup_scopes.pop().unwrap());
        self.pop_scope();
        if finally_body.is_some() {
            self.finally_scopes.pop();
        }
        if !self.current_block_terminated() {
            if validation_cleanup.is_some_and(|scope| !scope.transferred) {
                self.emit_validation_error_cleanup_slot(e_slot);
            } else if tracks_owned_rethrow {
                // Whether to free is decided at runtime, by the bit the thrower
                // set: this catch may be reached by several `throw` sites up the
                // call stack, some owned and some not, and there is no static
                // way to tell which one fired.
                self.emit_conditional_catch_binding_release(
                    fn_val, owned_slot, e_slot, catch_type,
                )?;
            }
            if let Some(storage) = kept_subtypes.as_ref() {
                self.emit_error_subtype_storage_release(fn_val, storage, Some(owned_slot))?;
            }
            self.builder.build_unconditional_branch(after_bb).unwrap();
        }

        // ── Finally (runs on both paths) ──────────────────────────────────────
        self.builder.position_at_end(after_bb);
        if let Some(stmts) = finally_body {
            for stmt in stmts {
                if self.current_block_terminated() {
                    break;
                }
                self.emit_stmt(stmt, fn_val)?;
            }
            if !self.current_block_terminated() {
                self.builder.build_unconditional_branch(merge_bb).unwrap();
            }
            self.builder.position_at_end(merge_bb);
        }

        Ok(())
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
