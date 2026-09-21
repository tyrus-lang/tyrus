use super::*;

impl<'ctx> Codegen<'ctx> {
    /// The statements that leave a block early: `return`, `break`, and `continue`.
    pub(super) fn emit_flow_exit_stmt(
        &mut self,
        stmt: &Stmt,
        fn_val: FunctionValue<'ctx>,
    ) -> Result<(), String> {
        match stmt.kind() {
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
            _ => Err("internal: not a return, break or continue statement".to_string()),
        }
    }
}
