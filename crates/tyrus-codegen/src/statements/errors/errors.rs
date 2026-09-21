use super::*;

impl<'ctx> Codegen<'ctx> {
    /// Lowers a `Result<T, E>` declaration with an `onfail` handler. The
    /// protected expression is emitted once, then its tag selects either the
    /// success binding or the contextual error binding. The error path is
    /// terminal: after the handler it propagates `Err(error)` through the
    /// ordinary return emitter so defers, errdefers, finally blocks, and
    /// ownership cleanup keep their normal semantics.
    pub(super) fn emit_result_onfail(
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
    pub(super) fn emit_throwing_onfail(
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

    pub(super) fn result_error_type(&self, name: &str) -> Option<Type> {
        let (_, ty) = self.load_var(name)?;
        match self.resolve_type(&ty) {
            Type::Result { error, .. } => Some(*error),
            _ => None,
        }
    }

    /// The slots a `catch (error)` keeps its `Error` subtypes in, allocated in
    /// the function's entry block; `None` for any other catch type.
    pub(crate) fn error_subtype_storage(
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
    pub(crate) fn kept_error_subtype_names(&self) -> Vec<String> {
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
    pub(crate) fn kept_error_tag_local(storage_name: &str) -> String {
        format!("{storage_name}.error.tag")
    }

    /// The async frame local holding one kept `Error` subtype.
    pub(crate) fn kept_error_subtype_local(storage_name: &str, subtype: &str) -> String {
        format!("{storage_name}.error.{subtype}")
    }

    /// The storage a `catch (error)` that suspends keeps in the async frame,
    /// where it outlives the poll call the handler started in. `None` when the
    /// frame has no such locals, which is every other catch type.
    pub(crate) fn frame_error_subtype_storage(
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
    pub(super) fn kept_error_subtypes(&self, name: &str) -> Option<ErrorSubtypeStorage<'ctx>> {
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
    pub(crate) fn emit_error_subtype_storage_release(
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
    pub(super) fn emit_error_subtype_extra_fields_release(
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
    pub(crate) fn emit_error_subtype_is(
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
    pub(super) fn apply_error_subtype_narrowing(
        &mut self,
        name: &str,
        target: &Type,
        holds: bool,
    ) -> bool {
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
    pub(crate) fn catch_ctx_type(&self) -> StructType<'ctx> {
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
    pub(crate) fn get_or_declare_catch_top(&self) -> GlobalValue<'ctx> {
        if let Some(g) = self.module.get_global("tyrus.catch.top") {
            return g;
        }
        let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
        let g = self.module.add_global(ptr_ty, None, "tyrus.catch.top");
        g.set_initializer(&ptr_ty.const_null());
        g.set_thread_local(true);
        g
    }

    pub(crate) fn emit_throw(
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
        let async_throw = self.async_throw_rejection(&thrown_ty, value, thrown)?;
        self.emit_throw_value_in_async(value, thrown, fn_val, async_throw, owned, &thrown_ty)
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
    pub(super) fn emit_conditional_catch_binding_release(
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
    pub(super) fn emit_conditional_catch_unknown_release(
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
    pub(crate) fn emit_catch_binding_releases_on_exit(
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
    pub(super) fn returned_catch_binding(&self, value: &Expr) -> Option<CatchBindingRelease<'ctx>> {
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

    pub(crate) fn thrown_value_kind(ty: &Type) -> ThrownValue {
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
    pub(crate) fn interface_extends_error(&self, name: &str) -> bool {
        name != "Error"
            && (tyrus_core::builtin_interfaces::native_error_extends_error(name)
                || self.error_subtypes.contains(name))
    }

    /// The prefix every code of a native module error starts with, `ERR_FS_`
    /// for `FsError`. A rejection a native operation produced carries no value,
    /// only its code, and this is what still names its type.
    pub(crate) fn native_error_code_prefix(name: &str) -> Option<String> {
        if !tyrus_core::builtin_interfaces::native_error_extends_error(name) {
            return None;
        }
        let module = name.strip_suffix("Error")?;
        Some(format!("ERR_{}_", module.to_ascii_uppercase()))
    }

    pub(crate) fn thrown_type_tag(&self, ty: &Type) -> u64 {
        thrown_type_tag_of(&self.resolve_type(ty).to_string())
    }

    pub(crate) fn push_throw_frame(&mut self, throws: Vec<Type>) {
        self.throw_frames.push(ThrowFrame {
            throws,
            catches: Vec::new(),
        });
    }

    pub(crate) fn pop_throw_frame(&mut self) {
        self.throw_frames.pop();
    }

    pub(crate) fn push_throw_catch_target(&mut self, ty: &Type) {
        if let Some(frame) = self.throw_frames.last_mut() {
            frame.catches.push(ty.clone());
        }
    }

    pub(crate) fn pop_throw_catch_target(&mut self) {
        if let Some(frame) = self.throw_frames.last_mut() {
            frame.catches.pop();
        }
    }

    /// The type a `throw` here is caught as: the innermost `catch` of this
    /// function, or else what the function declares it throws.
    pub(super) fn throw_target(&self) -> Option<Type> {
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
    pub(super) fn thrown_expr_type(&self, expr: &Expr) -> Type {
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
    pub(super) fn object_literal_throw_target(&self, expr: &Expr) -> Option<Type> {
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
    pub(super) fn emit_rethrow_kept_error_subtype(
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

    pub(super) fn emit_throw_union_variants(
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
    pub(super) fn emit_thrown_value_owned_bit(
        &self,
        thrown: ThrownValue,
        expr: &Expr,
    ) -> IntValue<'ctx> {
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
    pub(super) fn thrown_value_is_owned(&self, expr: &Expr) -> bool {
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
    pub(crate) fn async_throw_rejection(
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

    pub(crate) fn emit_throw_value(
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
    pub(crate) fn emit_throw_value_in_async(
        &mut self,
        value: BasicValueEnum<'ctx>,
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
        // The value travels as it was thrown, never pre-converted: a `catch`
        // whose declared type is a union (`catch (error: unknown)`) dispatches
        // on the tag and wraps the variant itself, in
        // `emit_receive_thrown_cell`. Wrapping it here as well stored a union
        // inside a union, and the handler read the tag byte as the payload.
        let value_size = value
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
        self.builder.build_store(cell, value).unwrap();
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

    pub(super) fn emit_validation_error_cleanup_slot(&self, error_slot: PointerValue<'ctx>) {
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

    pub(super) fn emit_pending_validation_cleanups_for_throw(&self, expr: &Expr) {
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
    pub(crate) fn emit_attach_thrown_cell(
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
    pub(super) fn emit_jump_to_catch(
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
    pub(crate) fn emit_receive_thrown_cell(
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
    pub(super) fn emit_forward_thrown_cell(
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

    pub(crate) fn emit_try_catch(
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
