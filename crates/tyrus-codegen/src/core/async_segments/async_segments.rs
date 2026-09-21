use super::*;

impl<'ctx> Codegen<'ctx> {
    /// The suspension of a loop condition that awaits inside a larger expression,
    /// with the payload type the condition reads back. Restricted to Copy payloads:
    /// the value is consumed by the condition on every iteration and has no owner to
    /// release it.
    /// The `i1` a resumed loop condition tests. When the `await` was nested inside a
    /// larger condition, the payload goes into a slot the re-emitted condition reads
    /// through the `await` it replaces.
    pub(super) fn emit_async_loop_condition(
        &mut self,
        condition: Option<&AsyncConditionExpr>,
        value: BasicValueEnum<'ctx>,
    ) -> Result<inkwell::values::IntValue<'ctx>, String> {
        let Some(condition) = condition else {
            return Ok(value.into_int_value());
        };
        let slot = self
            .builder
            .build_alloca(
                self.llvm_type(&condition.payload),
                "async.condition.payload",
            )
            .map_err(|error| error.to_string())?;
        self.builder
            .build_store(slot, value)
            .map_err(|error| error.to_string())?;
        self.async_await_values
            .last_mut()
            .ok_or_else(|| "internal: async condition emitted outside an async frame".to_string())?
            .insert(condition.span, (slot, condition.payload.clone()));
        let tested = self.emit_expr(&condition.expression);
        if let Some(values) = self.async_await_values.last_mut() {
            values.remove(&condition.span);
        }
        Ok(tested?.into_int_value())
    }

    pub(super) fn emit_async_suspend_dependency(
        &mut self,
        poll: FunctionValue<'ctx>,
        frame_type: inkwell::types::StructType<'ctx>,
        frame: PointerValue<'ctx>,
        state_pointer: PointerValue<'ctx>,
        state: u64,
        expression: &Expr,
    ) -> Result<(), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let dependency = self.emit_expr(expression)?.into_pointer_value();
        if matches!(expression.kind(), ExprKind::Ident(identifier) if self.load_var(identifier).is_some_and(|(_, ty)| async_promise_handle(&ty)))
        {
            let retain = self.declare_libc_fn(
                "tyrus_promise_retain",
                &[pointer.into()],
                Some(pointer.into()),
            );
            self.builder
                .build_call(retain, &[dependency.into()], "async.await.retain")
                .unwrap();
        }
        let dependency_pointer = self
            .builder
            .build_struct_gep(frame_type, frame, 1, "async.frame.dependency")
            .unwrap();
        self.builder
            .build_store(dependency_pointer, dependency)
            .unwrap();
        self.builder
            .build_store(
                state_pointer,
                self.context.i32_type().const_int(state, false),
            )
            .unwrap();
        let task = poll.get_nth_param(2).unwrap().into_pointer_value();
        let await_dependency = self.declare_libc_fn(
            "tyrus_async_task_await",
            &[pointer.into(), pointer.into()],
            None,
        );
        self.builder
            .build_call(
                await_dependency,
                &[task.into(), dependency.into()],
                "async.await.register",
            )
            .unwrap();
        self.builder
            .build_return(Some(&self.context.i32_type().const_zero()))
            .unwrap();
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn emit_async_begin_finally(
        &mut self,
        poll: FunctionValue<'ctx>,
        frame_type: inkwell::types::StructType<'ctx>,
        frame: PointerValue<'ctx>,
        state_pointer: PointerValue<'ctx>,
        state: u64,
        group: &AsyncFinallyAwaitGroup,
        pending_failure: Option<PointerValue<'ctx>>,
    ) -> Result<(), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let (mode_slot, _) = self
            .async_frame_slot(&group.mode_storage)
            .ok_or_else(|| "internal: async finally mode has no frame slot".to_string())?;
        let (failure_slot, _) = self
            .async_frame_slot(&group.failure_storage)
            .ok_or_else(|| "internal: async finally failure has no frame slot".to_string())?;
        self.builder
            .build_store(
                mode_slot,
                self.context
                    .i32_type()
                    .const_int(u64::from(pending_failure.is_some()), false),
            )
            .unwrap();
        self.builder
            .build_store(
                failure_slot,
                pending_failure.unwrap_or_else(|| pointer.const_null()),
            )
            .unwrap();
        if pending_failure.is_some() {
            let dependency_slot = self
                .builder
                .build_struct_gep(frame_type, frame, 1, "async.frame.dependency")
                .unwrap();
            self.builder
                .build_store(dependency_slot, pointer.const_null())
                .unwrap();
        }
        for statement in &group.sites[0].before {
            if self.current_block_terminated() {
                break;
            }
            self.emit_stmt(statement, poll)?;
        }
        if !self.current_block_terminated() {
            self.emit_async_suspend_dependency(
                poll,
                frame_type,
                frame,
                state_pointer,
                state,
                &group.sites[0].dependency,
            )?;
        }
        Ok(())
    }

    /// Open the block a catch body belongs in, which a cancellation skips.
    ///
    /// Cancellation unwinds rather than fails: it runs `finally` and leaves. A
    /// `catch` is written for the failures the program expects from its own
    /// work, and letting "you were told to stop" arrive as one of them means a
    /// handler that logs and carries on, or retries, starts fresh work on a task
    /// that is already ending. The `finally` after this join still runs, which
    /// is what releases what the task held.
    ///
    /// Returns the block to continue in once the body is done.
    pub(super) fn emit_async_catch_body_entry(
        &mut self,
        poll: FunctionValue<'ctx>,
        cancelled_flag: PointerValue<'ctx>,
    ) -> Result<BasicBlock<'ctx>, String> {
        let cancelled = self
            .builder
            .build_load(
                self.context.bool_type(),
                cancelled_flag,
                "async.cancel.flag",
            )
            .map_err(|error| error.to_string())?
            .into_int_value();
        let body = self.context.append_basic_block(poll, "async.catch.body");
        let join = self.context.append_basic_block(poll, "async.catch.join");
        self.builder
            .build_conditional_branch(cancelled, join, body)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(body);
        Ok(join)
    }

    /// Close the block opened by [`Self::emit_async_catch_body_entry`].
    pub(super) fn emit_async_catch_body_exit(
        &mut self,
        join: BasicBlock<'ctx>,
    ) -> Result<(), String> {
        if !self.current_block_terminated() {
            self.builder
                .build_unconditional_branch(join)
                .map_err(|error| error.to_string())?;
        }
        self.builder.position_at_end(join);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn emit_async_resume_segment(
        &mut self,
        segment_index: usize,
        await_sites: &[AsyncAwaitSite],
        catch_await_groups: &[AsyncCatchAwaitGroup],
        finally_await_groups: &[AsyncFinallyAwaitGroup],
        catch_resume_blocks: &[BasicBlock<'ctx>],
        blocks: &mut AsyncBlockRegistry<'ctx>,
        poll: FunctionValue<'ctx>,
        frame_type: inkwell::types::StructType<'ctx>,
        frame: PointerValue<'ctx>,
        state_pointer: PointerValue<'ctx>,
        async_result: PointerValue<'ctx>,
        payload_type: &Type,
        async_expression_slots: &HashMap<Span, PointerValue<'ctx>>,
        async_for_of_slots: &HashMap<
            AsyncForOfSlotKey,
            (PointerValue<'ctx>, PointerValue<'ctx>, PointerValue<'ctx>),
        >,
    ) -> Result<AsyncSegmentFlow, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let await_site = &await_sites[segment_index - 1];
        let dependency_pointer = self
            .builder
            .build_struct_gep(frame_type, frame, 1, "async.frame.dependency")
            .unwrap();
        let dependency = self
            .builder
            .build_load(pointer, dependency_pointer, "async.await.dependency")
            .unwrap()
            .into_pointer_value();
        let promise_state = self.declare_libc_fn(
            "tyrus_promise_state",
            &[pointer.into()],
            Some(self.context.i32_type().into()),
        );
        let state = self
            .builder
            .build_call(promise_state, &[dependency.into()], "async.await.state")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();
        let fulfilled = self
            .context
            .append_basic_block(poll, "async.await.fulfilled");
        let failed = self.context.append_basic_block(poll, "async.await.failed");
        let is_fulfilled = self
            .builder
            .build_int_compare(
                inkwell::IntPredicate::EQ,
                state,
                self.context.i32_type().const_int(1, false),
                "async.await.is_fulfilled",
            )
            .unwrap();
        self.builder
            .build_conditional_branch(is_fulfilled, fulfilled, failed)
            .unwrap();
        self.builder.position_at_end(failed);
        let promise_free = self.declare_libc_fn("tyrus_promise_free", &[pointer.into()], None);
        let recovered = self.emit_async_failure_recovery(
            await_site,
            await_sites,
            catch_await_groups,
            finally_await_groups,
            catch_resume_blocks,
            &blocks.try_blocks,
            &blocks.if_blocks,
            &blocks.if_branch_path_blocks,
            &blocks.recursive_control_blocks,
            poll,
            frame_type,
            frame,
            state_pointer,
            async_result,
            dependency,
            dependency_pointer,
            promise_free,
        )?;
        self.builder.position_at_end(fulfilled);
        let mut switch_context_control = false;
        if let AsyncAwaitKind::Switch {
            switch_id,
            previous,
            before,
            ..
        } = &await_site.kind
        {
            switch_context_control =
                self.push_async_switch_context_control(await_site.outer_index, *switch_id, blocks);
            let end = blocks
                .switch_blocks
                .get(switch_id)
                .map(|switch| switch.end)
                .ok_or_else(|| {
                    "internal: async switch continuation was not initialized".to_string()
                })?;
            self.push_break_target(end);
            self.push_scope();
            self.bind_async_switch_previous_locals(previous);
            self.bind_async_switch_previous_locals(before);
        }
        let returns_awaited = matches!(await_site.kind, AsyncAwaitKind::Direct { returns: true });
        let binding_type = match &await_site.kind {
            AsyncAwaitKind::Binding { ty, .. } => Some(self.resolve_type(ty)),
            AsyncAwaitKind::Assignment { name } => self
                .async_frame_slot(name)
                .map(|(_, ty)| self.resolve_type(&ty)),
            AsyncAwaitKind::Expression { ty, .. } => Some(self.resolve_type(ty)),
            AsyncAwaitKind::SwitchSubject { subject_type, .. } => {
                Some(self.resolve_type(subject_type))
            }
            AsyncAwaitKind::SwitchCaseExpression { payload_type, .. } => {
                Some(self.resolve_type(payload_type))
            }
            // A condition that *is* the `await` resumes with the boolean it
            // tests; one that awaits inside a larger expression resumes with
            // the payload that expression reads.
            AsyncAwaitKind::WhileCondition { condition, .. }
            | AsyncAwaitKind::DoWhileCondition { condition, .. }
            | AsyncAwaitKind::ForCondition { condition, .. }
            | AsyncAwaitKind::IfCondition { condition, .. } => Some(
                condition
                    .as_ref()
                    .map(|condition| condition.payload.clone())
                    .unwrap_or(Type::Bool),
            ),
            AsyncAwaitKind::WhileBody { action, .. }
            | AsyncAwaitKind::DoWhileBody { action, .. }
            | AsyncAwaitKind::ForBody { action, .. }
            | AsyncAwaitKind::ForOfBody { action, .. }
            | AsyncAwaitKind::ControlFlow { action, .. }
            | AsyncAwaitKind::FinallyCompletion { action, .. }
            | AsyncAwaitKind::IfBranch { action, .. }
            | AsyncAwaitKind::Switch { action, .. }
            | AsyncAwaitKind::Try { action, .. } => match action {
                AsyncNestedAwaitAction::Discard => None,
                AsyncNestedAwaitAction::Binding { ty, .. } if !matches!(ty, Type::Infer) => {
                    Some(self.resolve_type(ty))
                }
                AsyncNestedAwaitAction::Binding { .. } => self
                    .expr_type_hint(&await_site.dependency)
                    .and_then(|promise| {
                        promise_payload_type(transparent_codegen_type(&promise)).cloned()
                    })
                    .map(|ty| self.resolve_type(&ty)),
                AsyncNestedAwaitAction::Assignment { name } => self
                    .async_frame_slot(name)
                    .map(|(_, ty)| self.resolve_type(&ty)),
            },
            AsyncAwaitKind::IfBothBranches { action, .. } => match action {
                AsyncNestedAwaitAction::Discard => None,
                AsyncNestedAwaitAction::Binding { ty, .. } if !matches!(ty, Type::Infer) => {
                    Some(self.resolve_type(ty))
                }
                AsyncNestedAwaitAction::Binding { .. } => self
                    .expr_type_hint(&await_site.dependency)
                    .and_then(|promise| {
                        promise_payload_type(transparent_codegen_type(&promise)).cloned()
                    })
                    .map(|ty| self.resolve_type(&ty)),
                AsyncNestedAwaitAction::Assignment { name } => self
                    .async_frame_slot(name)
                    .map(|(_, ty)| self.resolve_type(&ty)),
            },
            _ => None,
        };
        let await_ready = self.declare_libc_fn(
            if (returns_awaited && !matches!(payload_type, Type::Void)) || binding_type.is_some() {
                "tyrus_promise_take_value"
            } else {
                "tyrus_promise_await"
            },
            &[pointer.into()],
            Some(pointer.into()),
        );
        let awaited_payload = self
            .builder
            .build_call(await_ready, &[dependency.into()], "async.await.ready")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        if let Some(binding_type) = binding_type {
            // The promise box holds a `T`, which is not always the type of
            // the binding that receives it: `const s: string? = await p;`
            // widens `string` into an optional. Reading the box with the
            // binding's layout would reinterpret the bytes.
            let payload_type = self
                .expr_type_hint(&await_site.dependency)
                .and_then(|promise| {
                    promise_payload_type(transparent_codegen_type(&promise)).cloned()
                })
                .map(|ty| self.resolve_type(&ty))
                .unwrap_or_else(|| binding_type.clone());
            let value = self
                .builder
                .build_load(
                    self.llvm_type(&payload_type),
                    awaited_payload,
                    "async.await.binding.payload",
                )
                .unwrap();
            let optional_inner = match transparent_codegen_type(&binding_type) {
                Type::Optional(inner)
                    if !matches!(transparent_codegen_type(&payload_type), Type::Optional(_)) =>
                {
                    Some(self.resolve_type(inner))
                }
                _ => None,
            };
            let value = if let Some(inner) = optional_inner {
                let converted = if inner == payload_type {
                    value
                } else {
                    self.coerce_value_with_source(
                        &await_site.dependency,
                        value,
                        Some(&payload_type),
                        &inner,
                    )?
                };
                self.emit_optional_box(converted, &inner)?.into()
            } else if payload_type == binding_type {
                value
            } else {
                self.coerce_value_with_source(
                    &await_site.dependency,
                    value,
                    Some(&payload_type),
                    &binding_type,
                )?
            };
            self.builder
                .build_call(promise_free, &[dependency.into()], "")
                .unwrap();
            self.builder
                .build_store(dependency_pointer, pointer.const_null())
                .unwrap();
            let free = self.declare_libc_fn("free", &[pointer.into()], None);
            self.builder
                .build_call(free, &[awaited_payload.into()], "")
                .unwrap();
            let nested_action = match &await_site.kind {
                AsyncAwaitKind::WhileBody { action, .. }
                | AsyncAwaitKind::DoWhileBody { action, .. }
                | AsyncAwaitKind::ForBody { action, .. }
                | AsyncAwaitKind::ForOfBody { action, .. }
                | AsyncAwaitKind::ControlFlow { action, .. }
                | AsyncAwaitKind::FinallyCompletion { action, .. }
                | AsyncAwaitKind::IfBranch { action, .. }
                | AsyncAwaitKind::IfBothBranches { action, .. }
                | AsyncAwaitKind::Switch { action, .. }
                | AsyncAwaitKind::Try { action, .. } => Some(action.clone()),
                _ => None,
            };
            if let Some(action) = nested_action.as_ref() {
                self.store_async_nested_await_action(poll, action, value, &binding_type)?;
            }
            match &await_site.kind {
                AsyncAwaitKind::Binding { name, .. } => {
                    let (slot, _) = self.async_frame_slot(name).ok_or_else(|| {
                        format!("internal: async binding `{name}` has no frame slot")
                    })?;
                    self.clear_async_frame_local_before_store(poll, name, slot, &binding_type)?;
                    self.builder.build_store(slot, value).unwrap();
                    self.mark_async_frame_value_initialized(name, true);
                    self.store_var(name, slot, binding_type);
                }
                AsyncAwaitKind::Assignment { name } => {
                    let (slot, _) = self.async_frame_slot(name).ok_or_else(|| {
                        format!("internal: async assignment `{name}` has no frame slot")
                    })?;
                    self.clear_async_frame_local_before_store(poll, name, slot, &binding_type)?;
                    self.builder.build_store(slot, value).unwrap();
                    self.mark_async_frame_value_initialized(name, true);
                    if let Some(ownership) = self.async_frame_string_ownership(name) {
                        self.builder
                            .build_store(ownership, self.context.bool_type().const_int(1, false))
                            .unwrap();
                    }
                    if let Some(ownership) = self.async_frame_string_array_ownership(name) {
                        self.builder
                            .build_store(ownership, self.context.i8_type().const_int(2, false))
                            .unwrap();
                    }
                    self.store_var(name, slot, binding_type);
                }
                AsyncAwaitKind::SwitchSubject {
                    switch_id,
                    cases,
                    default,
                    default_index,
                    subject_type,
                    subject_storage,
                    context,
                } => {
                    if let Some(subject_storage) = subject_storage {
                        self.store_async_switch_subject(
                            poll,
                            subject_storage,
                            subject_type,
                            value,
                            true,
                            false,
                        )?;
                        self.emit_async_switch_case_dispatch(
                            await_site.outer_index,
                            *switch_id,
                            subject_type,
                            subject_storage,
                            cases,
                            default,
                            *default_index,
                            0,
                            await_sites,
                            blocks,
                            poll,
                            frame_type,
                            frame,
                            state_pointer,
                            async_expression_slots,
                            async_for_of_slots,
                        )?;
                        return Ok(AsyncSegmentFlow::SkipRest);
                    }
                    let has_clause_suspension = await_sites.iter().any(|site| {
                        site.outer_index == await_site.outer_index
                            && matches!(site.kind, AsyncAwaitKind::Switch { switch_id: candidate, .. } if candidate == *switch_id)
                    });
                    self.emit_async_switch_dispatch_value(
                        await_site.outer_index,
                        *switch_id,
                        subject_type,
                        value,
                        !subject_type.is_copy(),
                        cases,
                        default,
                        *default_index,
                        await_sites,
                        blocks,
                        poll,
                        frame_type,
                        frame,
                        state_pointer,
                        async_for_of_slots,
                    )?;
                    if has_clause_suspension {
                        return Ok(AsyncSegmentFlow::SkipRest);
                    }
                    self.finish_async_switch_context(
                        await_site.outer_index,
                        *switch_id,
                        context.as_ref(),
                        await_sites,
                        catch_await_groups,
                        finally_await_groups,
                        blocks,
                        poll,
                        frame_type,
                        frame,
                        state_pointer,
                        async_for_of_slots,
                    )?;
                }
                AsyncAwaitKind::SwitchCaseExpression {
                    switch_id,
                    cases,
                    default,
                    default_index,
                    subject_type,
                    subject_storage,
                    case_index,
                    span,
                    payload_type,
                    prefixes,
                    guard,
                    final_in_case_expression,
                    context,
                    ..
                } => {
                    self.emit_async_switch_case_resume(
                        await_site.outer_index,
                        *switch_id,
                        subject_type,
                        subject_storage,
                        cases,
                        default,
                        *default_index,
                        *case_index,
                        *span,
                        payload_type,
                        prefixes,
                        guard.as_ref(),
                        *final_in_case_expression,
                        value,
                        await_sites,
                        blocks,
                        poll,
                        frame_type,
                        frame,
                        state_pointer,
                        async_expression_slots,
                        async_for_of_slots,
                    )?;
                    let future_suspension = !final_in_case_expression
                        || await_sites.iter().any(|site| {
                            site.outer_index == await_site.outer_index
                                && match site.kind {
                                    AsyncAwaitKind::SwitchCaseExpression {
                                        case_index: candidate,
                                        switch_id: candidate_switch,
                                        ..
                                    } => candidate_switch == *switch_id && candidate > *case_index,
                                    AsyncAwaitKind::Switch {
                                        switch_id: candidate,
                                        ..
                                    } => candidate == *switch_id,
                                    _ => false,
                                }
                        });
                    if future_suspension {
                        return Ok(AsyncSegmentFlow::SkipRest);
                    }
                    let end = blocks
                        .switch_blocks
                        .get(switch_id)
                        .map(|switch| switch.end)
                        .ok_or_else(|| {
                            "internal: async switch continuation was not initialized".to_string()
                        })?;
                    self.builder.position_at_end(end);
                    self.finish_async_switch_context(
                        await_site.outer_index,
                        *switch_id,
                        context.as_ref(),
                        await_sites,
                        catch_await_groups,
                        finally_await_groups,
                        blocks,
                        poll,
                        frame_type,
                        frame,
                        state_pointer,
                        async_for_of_slots,
                    )?;
                }
                AsyncAwaitKind::IfCondition {
                    then_block,
                    else_block,
                    condition,
                } => {
                    let tested = self.emit_async_loop_condition(condition.as_ref(), value)?;
                    let selected = self.context.append_basic_block(poll, "async.if.selected");
                    let alternative = self
                        .context
                        .append_basic_block(poll, "async.if.alternative");
                    let after = self.context.append_basic_block(poll, "async.if.after");
                    self.builder
                        .build_conditional_branch(tested, selected, alternative)
                        .unwrap();
                    for (block, statements) in [(selected, then_block), (alternative, else_block)] {
                        self.builder.position_at_end(block);
                        self.push_scope();
                        for statement in statements {
                            if self.current_block_terminated() {
                                break;
                            }
                            self.emit_stmt(statement, poll)?;
                        }
                        self.pop_scope();
                        if !self.current_block_terminated() {
                            self.builder.build_unconditional_branch(after).unwrap();
                        }
                    }
                    self.builder.position_at_end(after);
                }
                AsyncAwaitKind::WhileCondition { body, condition } => {
                    let tested = self.emit_async_loop_condition(condition.as_ref(), value)?;
                    let loop_body = self.context.append_basic_block(poll, "async.while.body");
                    let schedule = self
                        .context
                        .append_basic_block(poll, "async.while.schedule");
                    let after = condition
                        .as_ref()
                        .filter(|condition| condition.guard.is_some())
                        .and_then(|_| {
                            blocks
                                .expression_guard_blocks
                                .get(&(segment_index - 1))
                                .copied()
                        })
                        .unwrap_or_else(|| {
                            self.context.append_basic_block(poll, "async.while.after")
                        });
                    self.builder
                        .build_conditional_branch(tested, loop_body, after)
                        .unwrap();
                    self.builder.position_at_end(loop_body);
                    self.push_loop_control(schedule, after);
                    for statement in body {
                        if self.current_block_terminated() {
                            break;
                        }
                        self.emit_stmt(statement, poll)?;
                    }
                    self.pop_loop_control();
                    if !self.current_block_terminated() {
                        self.builder.build_unconditional_branch(schedule).unwrap();
                    }
                    self.builder.position_at_end(schedule);
                    if let Some(guard) = condition
                        .as_ref()
                        .and_then(|condition| condition.guard.as_ref())
                    {
                        let reschedule = self
                            .context
                            .append_basic_block(poll, "async.while.guard.schedule");
                        let guard = self.emit_condition_value(guard)?;
                        self.builder
                            .build_conditional_branch(guard, reschedule, after)
                            .unwrap();
                        self.builder.position_at_end(reschedule);
                    }
                    self.emit_async_suspend_dependency(
                        poll,
                        frame_type,
                        frame,
                        state_pointer,
                        segment_index as u64,
                        &await_site.dependency,
                    )?;
                    self.builder.position_at_end(after);
                }
                AsyncAwaitKind::DoWhileCondition { condition, .. } => {
                    let condition = self.emit_async_loop_condition(condition.as_ref(), value)?;
                    let (loop_body, _, after) = blocks
                        .loop_blocks
                        .get(&(segment_index - 1))
                        .copied()
                        .ok_or_else(|| {
                            "internal: async do/while blocks were not initialized".to_string()
                        })?;
                    self.builder
                        .build_conditional_branch(condition, loop_body, after)
                        .unwrap();
                    self.builder.position_at_end(after);
                }
                AsyncAwaitKind::ForCondition {
                    update,
                    body,
                    condition,
                    ..
                } => {
                    let condition = self.emit_async_loop_condition(condition.as_ref(), value)?;
                    let (loop_body, update_block, schedule, after) = blocks
                        .for_blocks
                        .get(&(segment_index - 1))
                        .copied()
                        .ok_or_else(|| {
                            "internal: async for blocks were not initialized".to_string()
                        })?;
                    self.builder
                        .build_conditional_branch(condition, loop_body, after)
                        .unwrap();
                    self.builder.position_at_end(loop_body);
                    self.push_scope();
                    self.push_loop_control(update_block, after);
                    for statement in body {
                        if self.current_block_terminated() {
                            break;
                        }
                        self.emit_stmt(statement, poll)?;
                    }
                    self.pop_loop_control();
                    if !self.current_block_terminated() {
                        self.builder
                            .build_unconditional_branch(update_block)
                            .unwrap();
                    }
                    self.builder.position_at_end(update_block);
                    self.emit_stmt(update, poll)?;
                    if !self.current_block_terminated() {
                        self.builder.build_unconditional_branch(schedule).unwrap();
                    }
                    self.builder.position_at_end(after);
                    self.pop_scope();
                }
                AsyncAwaitKind::Expression {
                    statement,
                    span,
                    guard,
                    final_in_statement,
                    ..
                } => {
                    let slot = *async_expression_slots.get(span).ok_or_else(|| {
                        "internal: async expression payload has no frame slot".to_string()
                    })?;
                    self.builder.build_store(slot, value).unwrap();
                    self.async_await_values
                        .last_mut()
                        .unwrap()
                        .insert(*span, (slot, binding_type));
                    if *final_in_statement {
                        self.emit_stmt(statement, poll)?;
                        if let Some(expression) = simple_async_statement_expression(statement) {
                            let mut awaits = Vec::new();
                            collect_await_expressions(expression, &mut awaits);
                            for awaited in awaits {
                                if let Some((slot, ty)) = self
                                    .async_await_values
                                    .last()
                                    .and_then(|values| values.get(&awaited.span))
                                    .cloned()
                                {
                                    if !ty.is_copy() && !self.current_block_terminated() {
                                        self.emit_async_drop_value_in_place(poll, slot, &ty)?;
                                        self.mark_async_frame_slot_uninitialized(slot);
                                        self.builder
                                            .build_store(slot, self.llvm_type(&ty).const_zero())
                                            .unwrap();
                                    }
                                }
                                self.async_await_values
                                    .last_mut()
                                    .unwrap()
                                    .remove(&awaited.span);
                            }
                        }
                        if guard.is_some() {
                            let join = blocks.expression_guard_blocks
                                            .get(&(segment_index - 1))
                                            .copied()
                                            .ok_or_else(|| {
                                                "internal: guarded async expression continuation was not initialized"
                                                    .to_string()
                                            })?;
                            if !self.current_block_terminated() {
                                self.builder.build_unconditional_branch(join).unwrap();
                            }
                            self.builder.position_at_end(join);
                        }
                    }
                }
                // The resumed value was already stored by the action above.
                AsyncAwaitKind::WhileBody { .. }
                | AsyncAwaitKind::DoWhileBody { .. }
                | AsyncAwaitKind::ForBody { .. }
                | AsyncAwaitKind::ForOfBody { .. }
                | AsyncAwaitKind::ControlFlow { .. }
                | AsyncAwaitKind::FinallyCompletion { .. }
                | AsyncAwaitKind::IfBranch { .. }
                | AsyncAwaitKind::IfBothBranches { .. }
                | AsyncAwaitKind::Switch { .. }
                | AsyncAwaitKind::Try { .. } => {}
                kind => {
                    return Err(format!(
                        "internal: async continuation for `{}` reached the nested-action path",
                        async_await_kind_name(kind)
                    ));
                }
            }
        } else if returns_awaited {
            if matches!(payload_type, Type::Void) {
                self.builder
                    .build_call(promise_free, &[dependency.into()], "")
                    .unwrap();
                self.builder
                    .build_store(dependency_pointer, pointer.const_null())
                    .unwrap();
                self.emit_async_void_ready(async_result);
            } else {
                let value = self
                    .builder
                    .build_load(
                        self.llvm_type(payload_type),
                        awaited_payload,
                        "async.await.payload",
                    )
                    .unwrap();
                self.builder
                    .build_call(promise_free, &[dependency.into()], "")
                    .unwrap();
                self.builder
                    .build_store(dependency_pointer, pointer.const_null())
                    .unwrap();
                let free = self.declare_libc_fn("free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[awaited_payload.into()], "")
                    .unwrap();
                self.emit_async_transferred_value_ready(async_result, value, payload_type);
            }
            return Ok(AsyncSegmentFlow::SkipRest);
        } else {
            self.builder
                .build_call(promise_free, &[dependency.into()], "")
                .unwrap();
            self.builder
                .build_store(dependency_pointer, pointer.const_null())
                .unwrap();
        }
        if let AsyncAwaitKind::Try {
            after,
            catch_binding,
            catch_type,
            catch_body,
            finally_body,
            final_in_try,
            ..
        } = &await_site.kind
        {
            if *final_in_try {
                // The stretch after the suspension runs on this poll call, so
                // it gets a jump target of its own, exactly like the stretch
                // before it. Without one, a throw here walked past a `catch`
                // written directly around it.
                let synchronous_catch =
                    self.emit_async_synchronous_catch_entry(await_site, catch_await_groups, poll)?;
                if !finally_body.is_empty() {
                    self.finally_scopes.push(FinallyScope {
                        body: finally_body.clone(),
                        catches_throw: true,
                        loop_depth: self.loop_stack.len(),
                    });
                }
                for statement in after {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                if !finally_body.is_empty() {
                    self.finally_scopes.pop();
                }
                if let Some(entry) = &synchronous_catch {
                    self.end_async_synchronous_catch_stretch(entry);
                }
                if !self.current_block_terminated() {
                    for statement in finally_body {
                        if self.current_block_terminated() {
                            break;
                        }
                        self.emit_stmt(statement, poll)?;
                    }
                }
                let pending_handler = synchronous_catch.map(|entry| {
                    (
                        entry,
                        catch_binding.clone(),
                        catch_type.clone(),
                        catch_body.clone(),
                        finally_body.clone(),
                    )
                });
                // The merge block exists as soon as the try has a suspension,
                // so the success path always joins it, including when the
                // catch ends in `return` and nothing else branches there.
                // Skipping it would leave the block empty and unterminated.
                if let Some(recovered) = blocks
                    .try_blocks
                    .get(&await_site.outer_index)
                    .copied()
                    .or(recovered)
                {
                    if !self.current_block_terminated() {
                        if let Some(finally_group) = finally_await_groups
                            .iter()
                            .find(|group| group.outer_index == await_site.outer_index)
                        {
                            let preceding = finally_await_groups
                                .iter()
                                .take_while(|candidate| {
                                    candidate.mode_storage != finally_group.mode_storage
                                })
                                .map(|candidate| candidate.sites.len())
                                .sum::<usize>();
                            let finally_state =
                                await_sites.len() + catch_resume_blocks.len() + preceding + 1;
                            self.emit_async_begin_finally(
                                poll,
                                frame_type,
                                frame,
                                state_pointer,
                                finally_state as u64,
                                finally_group,
                                None,
                            )?;
                        } else {
                            self.builder.build_unconditional_branch(recovered).unwrap();
                        }
                    }
                    if let Some((entry, binding, ty, body, finally)) = &pending_handler {
                        self.emit_async_synchronous_catch_handler(
                            entry,
                            binding,
                            ty,
                            body,
                            finally,
                            await_site.outer_index,
                            blocks,
                            poll,
                        )?;
                    }
                    self.builder.position_at_end(recovered);
                }
            }
        }
        if let AsyncAwaitKind::ControlFlow {
            contexts,
            after,
            exit_depth,
            ..
        } = &await_site.kind
        {
            self.emit_recursive_control_statements(
                after,
                await_site.outer_index,
                contexts,
                blocks,
                poll,
            )?;
            self.finish_recursive_control_path_to(
                await_site.outer_index,
                contexts,
                *exit_depth,
                await_sites,
                catch_await_groups,
                finally_await_groups,
                blocks,
                poll,
                frame_type,
                frame,
                state_pointer,
                async_for_of_slots,
            )?;
        }
        if let AsyncAwaitKind::FinallyCompletion {
            contexts,
            exit_depth,
            after,
            mode_storage,
            throw_storage,
            return_storage,
            final_in_finally,
            ..
        } = &await_site.kind
        {
            if *final_in_finally {
                self.emit_recursive_control_statements(
                    after,
                    await_site.outer_index,
                    contexts,
                    blocks,
                    poll,
                )?;
                if !self.current_block_terminated() {
                    let completion = blocks
                        .finally_completion_blocks
                        .get(mode_storage)
                        .copied()
                        .ok_or_else(|| {
                            "internal: async finally completion blocks are missing".to_string()
                        })?;
                    let (mode_slot, _) = self.async_frame_slot(mode_storage).ok_or_else(|| {
                        "internal: async finally completion mode has no frame slot".to_string()
                    })?;
                    let mode = self
                        .builder
                        .build_load(
                            self.context.i32_type(),
                            mode_slot,
                            "async.finally.completion",
                        )
                        .unwrap()
                        .into_int_value();
                    let return_block = self
                        .context
                        .append_basic_block(poll, "async.finally.completion.return");
                    let transfer_block = self
                        .context
                        .append_basic_block(poll, "async.finally.completion.transfer");
                    let is_return = self
                        .builder
                        .build_int_compare(
                            inkwell::IntPredicate::EQ,
                            mode,
                            self.context.i32_type().const_int(2, false),
                            "async.finally.completion.is_return",
                        )
                        .unwrap();
                    self.builder
                        .build_conditional_branch(is_return, return_block, transfer_block)
                        .unwrap();
                    self.builder.position_at_end(return_block);
                    if let Some(return_storage) = return_storage {
                        let (return_slot, return_type) =
                            self.async_frame_slot(return_storage).ok_or_else(|| {
                                "internal: async finally return value has no frame slot".to_string()
                            })?;
                        let return_type = self.resolve_type(&return_type);
                        let value = self
                            .builder
                            .build_load(
                                self.llvm_type(&return_type),
                                return_slot,
                                "async.finally.return.value",
                            )
                            .unwrap();
                        self.builder
                            .build_store(return_slot, self.llvm_type(&return_type).const_zero())
                            .unwrap();
                        self.mark_async_frame_value_initialized(return_storage, false);
                        self.emit_async_transferred_value_ready(async_result, value, &return_type);
                    } else {
                        self.emit_async_void_ready(async_result);
                    }
                    self.builder.position_at_end(transfer_block);
                    let break_dispatch = self
                        .context
                        .append_basic_block(poll, "async.finally.completion.break");
                    let continue_dispatch = self
                        .context
                        .append_basic_block(poll, "async.finally.completion.continue");
                    let throw_dispatch = self
                        .context
                        .append_basic_block(poll, "async.finally.completion.throw");
                    let is_break = self
                        .builder
                        .build_int_compare(
                            inkwell::IntPredicate::EQ,
                            mode,
                            self.context.i32_type().const_int(3, false),
                            "async.finally.completion.is_break",
                        )
                        .unwrap();
                    self.builder
                        .build_conditional_branch(is_break, break_dispatch, continue_dispatch)
                        .unwrap();
                    self.builder.position_at_end(break_dispatch);
                    self.builder
                        .build_unconditional_branch(
                            completion.break_target.unwrap_or(completion.normal),
                        )
                        .unwrap();
                    self.builder.position_at_end(continue_dispatch);
                    let is_continue = self
                        .builder
                        .build_int_compare(
                            inkwell::IntPredicate::EQ,
                            mode,
                            self.context.i32_type().const_int(4, false),
                            "async.finally.completion.is_continue",
                        )
                        .unwrap();
                    self.builder
                        .build_conditional_branch(
                            is_continue,
                            completion.continue_target.unwrap_or(completion.normal),
                            throw_dispatch,
                        )
                        .unwrap();
                    self.builder.position_at_end(throw_dispatch);
                    let is_throw = self
                        .builder
                        .build_int_compare(
                            inkwell::IntPredicate::EQ,
                            mode,
                            self.context.i32_type().const_int(5, false),
                            "async.finally.completion.is_throw",
                        )
                        .unwrap();
                    let throw_value = self
                        .context
                        .append_basic_block(poll, "async.finally.completion.throw.value");
                    self.builder
                        .build_conditional_branch(is_throw, throw_value, completion.normal)
                        .unwrap();
                    self.builder.position_at_end(throw_value);
                    let (throw_slot, _) =
                        self.async_frame_slot(throw_storage).ok_or_else(|| {
                            "internal: async finally throw value has no frame slot".to_string()
                        })?;
                    let message = self
                        .builder
                        .build_load(
                            self.string_abi_type(),
                            throw_slot,
                            "async.finally.throw.value",
                        )
                        .unwrap();
                    let reject = self.declare_libc_fn(
                        "tyrus_promise_reject_pending",
                        &[pointer.into(), self.string_abi_type()],
                        Some(self.context.i32_type().into()),
                    );
                    self.builder
                        .build_call(
                            reject,
                            &[async_result.into(), message.into()],
                            "async.finally.throw.reject",
                        )
                        .unwrap();
                    self.emit_string_release(message.into_struct_value())?;
                    self.builder
                        .build_store(throw_slot, self.null_string())
                        .unwrap();
                    self.mark_async_frame_value_initialized(throw_storage, false);
                    self.builder
                        .build_return(Some(&self.context.i32_type().const_int(1, false)))
                        .unwrap();
                    self.builder.position_at_end(completion.normal);
                    if *exit_depth < contexts.len() {
                        self.finish_recursive_control_path_to(
                            await_site.outer_index,
                            contexts,
                            *exit_depth,
                            await_sites,
                            catch_await_groups,
                            finally_await_groups,
                            blocks,
                            poll,
                            frame_type,
                            frame,
                            state_pointer,
                            async_for_of_slots,
                        )?;
                    }
                } else {
                    let completion = blocks
                        .finally_completion_blocks
                        .get(mode_storage)
                        .copied()
                        .ok_or_else(|| {
                            "internal: async finally completion blocks are missing".to_string()
                        })?;
                    self.builder.position_at_end(completion.normal);
                    self.builder.build_unreachable().unwrap();
                }
            }
        }
        if let AsyncAwaitKind::IfBranch {
            after,
            final_in_branch,
            try_context,
            control_context,
            ..
        } = &await_site.kind
        {
            if *final_in_branch {
                let join = blocks
                    .if_blocks
                    .get(&await_site.outer_index)
                    .copied()
                    .ok_or_else(|| {
                        "internal: async if continuation was not initialized".to_string()
                    })?;
                if control_context.is_some() {
                    let (_, condition, _, loop_after) = blocks
                        .control_body_blocks
                        .get(&await_site.outer_index)
                        .copied()
                        .ok_or_else(|| {
                            "internal: async nested control continuation was not initialized"
                                .to_string()
                        })?;
                    self.push_loop_control(condition, loop_after);
                }
                for statement in after {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                if control_context.is_some() {
                    self.pop_loop_control();
                }
                self.pop_scope();
                if !self.current_block_terminated() {
                    self.builder.build_unconditional_branch(join).unwrap();
                }
                self.builder.position_at_end(join);
                if let Some(context) = control_context {
                    let (loop_body, continue_target, condition_block, loop_after) = blocks
                        .control_body_blocks
                        .get(&await_site.outer_index)
                        .copied()
                        .ok_or_else(|| {
                            "internal: async nested control continuation was not initialized"
                                .to_string()
                        })?;
                    self.push_loop_control(continue_target, loop_after);
                    let after = match context {
                        AsyncControlContext::While { after, .. }
                        | AsyncControlContext::DoWhile { after, .. }
                        | AsyncControlContext::For { after, .. }
                        | AsyncControlContext::ForOf { after, .. } => after,
                        AsyncControlContext::Block { .. }
                        | AsyncControlContext::If { .. }
                        | AsyncControlContext::Try { .. } => {
                            unreachable!(
                                "legacy async control context cannot contain blocks or ifs"
                            )
                        }
                    };
                    self.bind_async_frame_locals();
                    for statement in after {
                        if self.current_block_terminated() {
                            break;
                        }
                        self.emit_stmt(statement, poll)?;
                    }
                    self.pop_loop_control();
                    if !self.current_block_terminated() {
                        self.builder
                            .build_unconditional_branch(continue_target)
                            .unwrap();
                    }
                    self.bind_async_frame_locals();
                    match context {
                        AsyncControlContext::While { .. } => {}
                        AsyncControlContext::DoWhile { condition, .. } => {
                            self.builder.position_at_end(continue_target);
                            let value = self.emit_condition_value(condition)?;
                            self.builder
                                .build_conditional_branch(value, loop_body, loop_after)
                                .unwrap();
                        }
                        AsyncControlContext::For { update, .. } => {
                            self.builder.position_at_end(continue_target);
                            self.emit_stmt(update, poll)?;
                            if !self.current_block_terminated() {
                                self.builder
                                    .build_unconditional_branch(condition_block)
                                    .unwrap();
                            }
                        }
                        AsyncControlContext::ForOf { .. } => {
                            self.builder.position_at_end(continue_target);
                            let (_, _, index_slot) = async_for_of_slots
                                .get(&AsyncForOfSlotKey::Statement(await_site.outer_index))
                                .copied()
                                .ok_or_else(|| {
                                    "internal: async nested for...of frame slots are missing"
                                        .to_string()
                                })?;
                            let index = self
                                .builder
                                .build_load(
                                    self.context.i64_type(),
                                    index_slot,
                                    "async.control.for_of.update.index",
                                )
                                .unwrap()
                                .into_int_value();
                            let next = self
                                .builder
                                .build_int_add(
                                    index,
                                    self.context.i64_type().const_int(1, false),
                                    "async.control.for_of.next.index",
                                )
                                .unwrap();
                            self.builder.build_store(index_slot, next).unwrap();
                            self.builder
                                .build_unconditional_branch(condition_block)
                                .unwrap();
                        }
                        AsyncControlContext::Block { .. }
                        | AsyncControlContext::If { .. }
                        | AsyncControlContext::Try { .. } => {
                            unreachable!(
                                "legacy async control context cannot contain blocks or ifs"
                            )
                        }
                    }
                    self.pop_scope();
                    self.bind_async_frame_locals();
                    self.builder.position_at_end(loop_after);
                }
                // A suspending `if` inside a `try` converges here from both the
                // fulfilled branch and the recovered catch, so the finally
                // starts once for the whole try/catch/finally.
                if let Some(context) = try_context {
                    if !self.current_block_terminated() {
                        if let Some(finally_group) = finally_await_groups
                            .iter()
                            .find(|group| group.outer_index == await_site.outer_index)
                        {
                            let preceding = finally_await_groups
                                .iter()
                                .take_while(|candidate| {
                                    candidate.mode_storage != finally_group.mode_storage
                                })
                                .map(|candidate| candidate.sites.len())
                                .sum::<usize>();
                            let finally_state =
                                await_sites.len() + catch_resume_blocks.len() + preceding + 1;
                            self.emit_async_begin_finally(
                                poll,
                                frame_type,
                                frame,
                                state_pointer,
                                finally_state as u64,
                                finally_group,
                                None,
                            )?;
                            let recovered = blocks
                                .try_blocks
                                .get(&await_site.outer_index)
                                .copied()
                                .ok_or_else(|| {
                                    "internal: async finally has no recovered block".to_string()
                                })?;
                            self.builder.position_at_end(recovered);
                        } else if !context.finally_body.is_empty() {
                            for statement in &context.finally_body {
                                self.emit_stmt(statement, poll)?;
                            }
                        }
                    }
                }
            }
        }
        if let AsyncAwaitKind::IfBothBranches {
            contexts,
            exit_depth,
            if_id,
            after,
            in_then,
            final_in_branch,
            try_context,
            ..
        } = &await_site.kind
        {
            let loop_targets =
                self.recursive_control_loop_targets(await_site.outer_index, contexts, blocks);
            if let Some((continue_target, after_target, finally_depth)) = loop_targets {
                self.push_loop_control_with_finally_depth(
                    continue_target,
                    after_target,
                    finally_depth,
                );
            }
            self.push_scope();
            for statement in after {
                if self.current_block_terminated() {
                    break;
                }
                self.emit_stmt(statement, poll)?;
            }
            self.pop_scope();
            if loop_targets.is_some() {
                self.pop_loop_control();
            }
            if !final_in_branch {
                if !self.current_block_terminated() {
                    let (next_state, next_site) = await_sites
                        .iter()
                        .enumerate()
                        .skip(segment_index)
                        .find(|(_, candidate)| {
                            matches!(
                                candidate.kind,
                                AsyncAwaitKind::IfBothBranches {
                                    if_id: candidate_id,
                                    in_then: candidate_then,
                                    ..
                                } if candidate_id == *if_id && candidate_then == *in_then
                            )
                        })
                        .map(|(index, site)| (index + 1, site))
                        .ok_or_else(|| {
                            "internal: async branch continuation state is missing".to_string()
                        })?;
                    self.emit_async_suspend_dependency(
                        poll,
                        frame_type,
                        frame,
                        state_pointer,
                        next_state as u64,
                        &next_site.dependency,
                    )?;
                }
                return Ok(AsyncSegmentFlow::SkipRest);
            }
            // The selected path completed; converge at the shared join so code
            // following the `if` and enclosing completion handling run once.
            let join = blocks
                .if_branch_path_blocks
                .get(if_id)
                .copied()
                .ok_or_else(|| "internal: async if continuation was not initialized".to_string())?;
            if !self.current_block_terminated() {
                self.builder.build_unconditional_branch(join).unwrap();
            }
            // Sites are collected as the complete `then` chain followed by the
            // complete `else` chain. The first completed path only contributes
            // its edge; the last path materializes the shared continuation once.
            if *in_then {
                return Ok(AsyncSegmentFlow::SkipRest);
            }
            self.builder.position_at_end(join);
            if *exit_depth < contexts.len() {
                self.finish_recursive_control_path_to(
                    await_site.outer_index,
                    contexts,
                    *exit_depth,
                    await_sites,
                    catch_await_groups,
                    finally_await_groups,
                    blocks,
                    poll,
                    frame_type,
                    frame,
                    state_pointer,
                    async_for_of_slots,
                )?;
            }
            if let Some(context) = try_context {
                if !self.current_block_terminated() {
                    if let Some(finally_group) = finally_await_groups
                        .iter()
                        .find(|group| group.outer_index == await_site.outer_index)
                    {
                        let preceding = finally_await_groups
                            .iter()
                            .take_while(|candidate| {
                                candidate.mode_storage != finally_group.mode_storage
                            })
                            .map(|candidate| candidate.sites.len())
                            .sum::<usize>();
                        let finally_state =
                            await_sites.len() + catch_resume_blocks.len() + preceding + 1;
                        self.emit_async_begin_finally(
                            poll,
                            frame_type,
                            frame,
                            state_pointer,
                            finally_state as u64,
                            finally_group,
                            None,
                        )?;
                        let recovered = blocks
                            .try_blocks
                            .get(&await_site.outer_index)
                            .copied()
                            .ok_or_else(|| {
                                "internal: async finally has no recovered block".to_string()
                            })?;
                        self.builder.position_at_end(recovered);
                    } else if !context.finally_body.is_empty() {
                        for statement in &context.finally_body {
                            self.emit_stmt(statement, poll)?;
                        }
                    }
                }
            }
        }
        if let AsyncAwaitKind::Switch {
            switch_id,
            await_clause,
            after,
            final_in_clause,
            final_in_switch,
            entry_guard,
            context,
            ..
        } = &await_site.kind
        {
            let switch = blocks
                .switch_blocks
                .get(switch_id)
                .cloned()
                .ok_or_else(|| {
                    "internal: async switch continuation was not initialized".to_string()
                })?;
            if *final_in_clause {
                self.bind_async_switch_guard_for_of(entry_guard.as_ref())?;
                let nested_loop =
                    entry_guard
                        .as_ref()
                        .filter(|guard| guard.repeat)
                        .and_then(|_| {
                            blocks
                                .switch_clause_loop_blocks
                                .get(&(*switch_id, *await_clause))
                                .copied()
                        });
                if let Some((condition, bypass)) = nested_loop {
                    self.push_loop_control(condition, bypass);
                }
                for statement in after {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                if nested_loop.is_some() {
                    self.pop_loop_control();
                }
                if !self.current_block_terminated() {
                    let fallthrough = nested_loop
                        .map(|(condition, _)| condition)
                        .or_else(|| switch.clause_fallthrough.get(*await_clause).copied())
                        .ok_or_else(|| {
                            "internal: async switch clause continuation is missing".to_string()
                        })?;
                    self.builder
                        .build_unconditional_branch(fallthrough)
                        .unwrap();
                }
            }
            self.pop_scope();
            self.pop_break_target();
            if switch_context_control {
                self.pop_loop_control();
            }
            if *final_in_switch {
                self.builder.position_at_end(switch.end);
                self.finish_async_switch_context(
                    await_site.outer_index,
                    *switch_id,
                    context.as_ref(),
                    await_sites,
                    catch_await_groups,
                    finally_await_groups,
                    blocks,
                    poll,
                    frame_type,
                    frame,
                    state_pointer,
                    async_for_of_slots,
                )?;
            } else if *final_in_clause {
                return Ok(AsyncSegmentFlow::SkipRest);
            }
        }
        if let AsyncAwaitKind::WhileBody {
            after,
            final_in_body,
            ..
        } = &await_site.kind
        {
            if *final_in_body {
                let (condition, loop_after) = blocks
                    .while_body_blocks
                    .get(&await_site.outer_index)
                    .copied()
                    .ok_or_else(|| {
                        "internal: async while-body continuation was not initialized".to_string()
                    })?;
                self.push_loop_control(condition, loop_after);
                for statement in after {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                self.pop_loop_control();
                self.pop_scope();
                if !self.current_block_terminated() {
                    self.builder.build_unconditional_branch(condition).unwrap();
                }
                self.builder.position_at_end(loop_after);
            }
        }
        if let AsyncAwaitKind::DoWhileBody {
            cond,
            after,
            final_in_body,
            ..
        } = &await_site.kind
        {
            if *final_in_body {
                let (loop_body, condition, loop_after) = blocks
                    .do_while_body_blocks
                    .get(&await_site.outer_index)
                    .copied()
                    .ok_or_else(|| {
                        "internal: async do/while-body continuation was not initialized".to_string()
                    })?;
                self.push_loop_control(condition, loop_after);
                for statement in after {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                self.pop_loop_control();
                self.pop_scope();
                if !self.current_block_terminated() {
                    self.builder.build_unconditional_branch(condition).unwrap();
                }
                self.builder.position_at_end(condition);
                let condition_value = self.emit_condition_value(cond)?;
                self.builder
                    .build_conditional_branch(condition_value, loop_body, loop_after)
                    .unwrap();
                self.builder.position_at_end(loop_after);
            }
        }
        if let AsyncAwaitKind::ForBody {
            update,
            after,
            final_in_body,
            ..
        } = &await_site.kind
        {
            if *final_in_body {
                let (_, update_block, condition, loop_after) = blocks
                    .for_body_blocks
                    .get(&await_site.outer_index)
                    .copied()
                    .ok_or_else(|| {
                        "internal: async for-body continuation was not initialized".to_string()
                    })?;
                self.push_loop_control(update_block, loop_after);
                for statement in after {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                self.pop_loop_control();
                self.pop_scope();
                if !self.current_block_terminated() {
                    self.builder
                        .build_unconditional_branch(update_block)
                        .unwrap();
                }
                self.builder.position_at_end(update_block);
                self.emit_stmt(update, poll)?;
                if !self.current_block_terminated() {
                    self.builder.build_unconditional_branch(condition).unwrap();
                }
                self.builder.position_at_end(loop_after);
                self.pop_scope();
            }
        }
        if let AsyncAwaitKind::ForOfBody {
            after,
            final_in_body,
            ..
        } = &await_site.kind
        {
            if *final_in_body {
                let (condition, update, loop_after) = blocks
                    .for_of_blocks
                    .get(&await_site.outer_index)
                    .copied()
                    .ok_or_else(|| {
                        "internal: async for...of continuation was not initialized".to_string()
                    })?;
                self.push_loop_control(update, loop_after);
                for statement in after {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                self.pop_loop_control();
                self.pop_scope();
                if !self.current_block_terminated() {
                    self.builder.build_unconditional_branch(update).unwrap();
                }
                self.builder.position_at_end(update);
                let (_, _, index_slot) = async_for_of_slots
                    .get(&AsyncForOfSlotKey::Statement(await_site.outer_index))
                    .copied()
                    .ok_or_else(|| {
                        "internal: async for...of frame slots are missing".to_string()
                    })?;
                let index = self
                    .builder
                    .build_load(
                        self.context.i64_type(),
                        index_slot,
                        "async.for_of.update.index",
                    )
                    .unwrap()
                    .into_int_value();
                let next = self
                    .builder
                    .build_int_add(
                        index,
                        self.context.i64_type().const_int(1, false),
                        "async.for_of.next.index",
                    )
                    .unwrap();
                self.builder.build_store(index_slot, next).unwrap();
                self.builder.build_unconditional_branch(condition).unwrap();
                self.builder.position_at_end(loop_after);
            }
        }
        Ok(AsyncSegmentFlow::Proceed)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn emit_async_switch_dispatch(
        &mut self,
        outer_index: usize,
        switch_id: Span,
        expr: &Expr,
        cases: &[SwitchCase],
        default: &Option<Vec<Stmt>>,
        default_index: Option<usize>,
        await_sites: &[AsyncAwaitSite],
        blocks: &mut AsyncBlockRegistry<'ctx>,
        poll: FunctionValue<'ctx>,
        frame_type: inkwell::types::StructType<'ctx>,
        frame: PointerValue<'ctx>,
        state_pointer: PointerValue<'ctx>,
        async_for_of_slots: &HashMap<
            AsyncForOfSlotKey,
            (PointerValue<'ctx>, PointerValue<'ctx>, PointerValue<'ctx>),
        >,
    ) -> Result<(), String> {
        let subject_type = self
            .expr_type_hint(expr)
            .ok_or_else(|| "error: cannot infer type for async switch expression".to_string())?;
        let subject = self.emit_expr(expr)?;
        self.emit_async_switch_dispatch_value(
            outer_index,
            switch_id,
            &subject_type,
            subject,
            false,
            cases,
            default,
            default_index,
            await_sites,
            blocks,
            poll,
            frame_type,
            frame,
            state_pointer,
            async_for_of_slots,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn emit_async_switch_clause_guard_entry(
        &mut self,
        outer_index: usize,
        switch_id: Span,
        clause_index: usize,
        site_index: usize,
        dependency: &Expr,
        guard: &AsyncSwitchClauseGuard,
        fallthrough: BasicBlock<'ctx>,
        blocks: &mut AsyncBlockRegistry<'ctx>,
        poll: FunctionValue<'ctx>,
        frame_type: inkwell::types::StructType<'ctx>,
        frame: PointerValue<'ctx>,
        state_pointer: PointerValue<'ctx>,
        async_for_of_slots: &HashMap<
            AsyncForOfSlotKey,
            (PointerValue<'ctx>, PointerValue<'ctx>, PointerValue<'ctx>),
        >,
    ) -> Result<(), String> {
        let selected = self
            .context
            .append_basic_block(poll, "async.switch.nested.selected");
        let bypass = self
            .context
            .append_basic_block(poll, "async.switch.nested.bypass");
        let for_of = guard.for_of.as_ref();
        let for_of_slots = for_of
            .map(|_| {
                async_for_of_slots
                    .get(&AsyncForOfSlotKey::SwitchClause(outer_index, clause_index))
                    .copied()
                    .ok_or_else(|| {
                        "internal: nested switch for...of frame slots are missing".to_string()
                    })
            })
            .transpose()?;
        if let (Some(for_of), Some((data_slot, length_slot, index_slot))) = (for_of, for_of_slots) {
            let array = self.emit_expr(&for_of.iterable)?.into_struct_value();
            let data = self
                .builder
                .build_extract_value(array, 0, "async.switch.nested.for_of.data")
                .unwrap();
            let length = self
                .builder
                .build_extract_value(array, 1, "async.switch.nested.for_of.length")
                .unwrap();
            self.builder.build_store(data_slot, data).unwrap();
            self.builder.build_store(length_slot, length).unwrap();
            self.builder
                .build_store(index_slot, self.context.i64_type().const_zero())
                .unwrap();
        }
        let condition_block = guard.repeat.then(|| {
            self.context
                .append_basic_block(poll, "async.switch.nested.loop.condition")
        });
        if let Some(condition_block) = condition_block {
            let repeat_block = if guard.repeat_update.is_some() || for_of.is_some() {
                self.context
                    .append_basic_block(poll, "async.switch.nested.loop.update")
            } else {
                condition_block
            };
            blocks
                .switch_clause_loop_blocks
                .insert((switch_id, clause_index), (repeat_block, bypass));
            self.builder
                .build_unconditional_branch(if guard.enter_before_condition {
                    selected
                } else {
                    condition_block
                })
                .unwrap();
            if repeat_block != condition_block {
                self.builder.position_at_end(repeat_block);
                if let Some(update) = &guard.repeat_update {
                    self.emit_stmt(update, poll)?;
                } else if let Some((_, _, index_slot)) = for_of_slots {
                    let index = self
                        .builder
                        .build_load(
                            self.context.i64_type(),
                            index_slot,
                            "async.switch.nested.for_of.update.index",
                        )
                        .unwrap()
                        .into_int_value();
                    let next = self
                        .builder
                        .build_int_add(
                            index,
                            self.context.i64_type().const_int(1, false),
                            "async.switch.nested.for_of.next.index",
                        )
                        .unwrap();
                    self.builder.build_store(index_slot, next).unwrap();
                }
                if !self.current_block_terminated() {
                    self.builder
                        .build_unconditional_branch(condition_block)
                        .unwrap();
                }
            }
            self.builder.position_at_end(condition_block);
        }
        let condition = if let Some((_, length_slot, index_slot)) = for_of_slots {
            let index = self
                .builder
                .build_load(
                    self.context.i64_type(),
                    index_slot,
                    "async.switch.nested.for_of.index",
                )
                .unwrap()
                .into_int_value();
            let length = self
                .builder
                .build_load(
                    self.context.i64_type(),
                    length_slot,
                    "async.switch.nested.for_of.length",
                )
                .unwrap()
                .into_int_value();
            self.builder
                .build_int_compare(
                    IntPredicate::ULT,
                    index,
                    length,
                    "async.switch.nested.for_of.has_next",
                )
                .unwrap()
        } else {
            self.emit_condition_value(&guard.condition)?
        };
        let (then_block, else_block) = if guard.schedule_when_true {
            (selected, bypass)
        } else {
            (bypass, selected)
        };
        self.builder
            .build_conditional_branch(condition, then_block, else_block)
            .unwrap();
        self.builder.position_at_end(selected);
        if let (Some(for_of), Some((data_slot, _, index_slot))) = (for_of, for_of_slots) {
            let iterable_type = self
                .expr_type_hint(&for_of.iterable)
                .map(|ty| self.resolve_type(&ty))
                .ok_or_else(|| {
                    "internal: cannot infer nested switch for...of iterable type".to_string()
                })?;
            let Type::Array(element_type) = transparent_codegen_type(&iterable_type) else {
                return Err("internal: nested switch for...of iterable is not an array".to_string());
            };
            let element_type = self.resolve_type(element_type);
            if !element_type.is_copy() {
                return Err("internal: nested switch for...of element must be Copy".to_string());
            }
            let data = self
                .builder
                .build_load(
                    self.context.ptr_type(inkwell::AddressSpace::default()),
                    data_slot,
                    "async.switch.nested.for_of.data.load",
                )
                .unwrap()
                .into_pointer_value();
            let index = self
                .builder
                .build_load(
                    self.context.i64_type(),
                    index_slot,
                    "async.switch.nested.for_of.element.index",
                )
                .unwrap()
                .into_int_value();
            let element_pointer = unsafe {
                self.builder
                    .build_gep(
                        self.llvm_type(&element_type),
                        data,
                        &[index],
                        "async.switch.nested.for_of.element.pointer",
                    )
                    .unwrap()
            };
            let element = self
                .builder
                .build_load(
                    self.llvm_type(&element_type),
                    element_pointer,
                    "async.switch.nested.for_of.element",
                )
                .unwrap();
            let (binding_slot, _) = self.async_frame_slot(&for_of.name).ok_or_else(|| {
                "internal: nested switch for...of binding has no frame slot".to_string()
            })?;
            self.builder.build_store(binding_slot, element).unwrap();
            self.store_var(&for_of.name, binding_slot, element_type);
        }
        if condition_block.is_some() {
            let (repeat, _) = blocks.switch_clause_loop_blocks[&(switch_id, clause_index)];
            self.push_loop_control(repeat, bypass);
        }
        for statement in &guard.selected_before {
            if self.current_block_terminated() {
                break;
            }
            self.emit_stmt(statement, poll)?;
        }
        if condition_block.is_some() {
            self.pop_loop_control();
        }
        if !self.current_block_terminated() {
            self.emit_async_suspend_dependency(
                poll,
                frame_type,
                frame,
                state_pointer,
                (site_index + 1) as u64,
                dependency,
            )?;
        }
        self.builder.position_at_end(bypass);
        for statement in &guard.bypass {
            if self.current_block_terminated() {
                break;
            }
            self.emit_stmt(statement, poll)?;
        }
        if !self.current_block_terminated() {
            self.builder
                .build_unconditional_branch(fallthrough)
                .unwrap();
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn emit_async_switch_dispatch_value(
        &mut self,
        outer_index: usize,
        switch_id: Span,
        subject_type: &Type,
        subject: BasicValueEnum<'ctx>,
        owned_subject: bool,
        cases: &[SwitchCase],
        default: &Option<Vec<Stmt>>,
        default_index: Option<usize>,
        await_sites: &[AsyncAwaitSite],
        blocks: &mut AsyncBlockRegistry<'ctx>,
        poll: FunctionValue<'ctx>,
        frame_type: inkwell::types::StructType<'ctx>,
        frame: PointerValue<'ctx>,
        state_pointer: PointerValue<'ctx>,
        async_for_of_slots: &HashMap<
            AsyncForOfSlotKey,
            (PointerValue<'ctx>, PointerValue<'ctx>, PointerValue<'ctx>),
        >,
    ) -> Result<(), String> {
        let end = self.context.append_basic_block(poll, "async.switch.end");
        let case_blocks = (0..cases.len())
            .map(|index| {
                self.context
                    .append_basic_block(poll, &format!("async.switch.case.{index}"))
            })
            .collect::<Vec<_>>();
        let default_block = default.as_ref().map(|_| {
            self.context
                .append_basic_block(poll, "async.switch.default")
        });
        let unmatched = default_block.unwrap_or(end);
        let match_cleanup_blocks = owned_subject
            .then(|| {
                (0..cases.len())
                    .map(|index| {
                        self.context.append_basic_block(
                            poll,
                            &format!("async.switch.subject.drop.case.{index}"),
                        )
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let unmatched_cleanup = owned_subject.then(|| {
            self.context
                .append_basic_block(poll, "async.switch.subject.drop.unmatched")
        });

        for (index, case) in cases.iter().enumerate() {
            let next_comparison = if index + 1 < cases.len() {
                self.context
                    .append_basic_block(poll, &format!("async.switch.next.{index}"))
            } else {
                unmatched_cleanup.unwrap_or(unmatched)
            };
            let equals = self.emit_async_switch_case_equality(
                subject_type,
                subject,
                &case.value,
                &format!("async.switch.cmp.{index}"),
            )?;
            let selected = match_cleanup_blocks
                .get(index)
                .copied()
                .unwrap_or(case_blocks[index]);
            self.builder
                .build_conditional_branch(equals, selected, next_comparison)
                .unwrap();
            if index + 1 < cases.len() {
                self.builder.position_at_end(next_comparison);
            }
        }
        if cases.is_empty() {
            self.builder
                .build_unconditional_branch(unmatched_cleanup.unwrap_or(unmatched))
                .unwrap();
        }
        if owned_subject {
            for (cleanup, selected) in match_cleanup_blocks.iter().zip(&case_blocks) {
                self.builder.position_at_end(*cleanup);
                self.emit_owned_native_value_free(subject, subject_type);
                self.builder.build_unconditional_branch(*selected).unwrap();
            }
            let cleanup = unmatched_cleanup
                .ok_or_else(|| "internal: owned switch subject has no cleanup block".to_string())?;
            self.builder.position_at_end(cleanup);
            self.emit_owned_native_value_free(subject, subject_type);
            self.builder.build_unconditional_branch(unmatched).unwrap();
        }

        let mut clauses = cases
            .iter()
            .enumerate()
            .map(|(index, case)| (case_blocks[index], case.body.as_slice()))
            .collect::<Vec<_>>();
        if let (Some(default_body), Some(default_block), Some(default_index)) =
            (default.as_ref(), default_block, default_index)
        {
            clauses.insert(default_index, (default_block, default_body));
        }
        let clause_fallthrough = (0..clauses.len())
            .map(|clause_index| {
                clauses
                    .get(clause_index + 1)
                    .map(|(block, _)| *block)
                    .unwrap_or(end)
            })
            .collect::<Vec<_>>();
        blocks.switch_blocks.insert(
            switch_id,
            AsyncSwitchBlocks {
                end,
                case_blocks: case_blocks.clone(),
                unmatched,
                clause_fallthrough: clause_fallthrough.clone(),
            },
        );

        let first_sites = await_sites
            .iter()
            .enumerate()
            .filter_map(|(site_index, site)| match &site.kind {
                AsyncAwaitKind::Switch {
                    switch_id: candidate,
                    await_clause,
                    before,
                    entry_guard,
                    first_in_clause: true,
                    ..
                } if site.outer_index == outer_index && *candidate == switch_id => Some((
                    *await_clause,
                    (site_index, site, before.as_slice(), entry_guard.as_ref()),
                )),
                _ => None,
            })
            .collect::<HashMap<_, _>>();
        let context_control =
            self.push_async_switch_context_control(outer_index, switch_id, blocks);
        self.push_break_target(end);
        for (clause_index, (block, body)) in clauses.iter().enumerate() {
            self.builder.position_at_end(*block);
            self.push_scope();
            let (statements, suspension) = if let Some((site_index, site, before, entry_guard)) =
                first_sites.get(&clause_index)
            {
                (*before, Some((*site_index, *site, *entry_guard)))
            } else {
                (*body, None)
            };
            for statement in statements {
                if self.current_block_terminated() {
                    break;
                }
                self.emit_stmt(statement, poll)?;
            }
            if !self.current_block_terminated() {
                if let Some((site_index, site, entry_guard)) = suspension {
                    if let Some(entry_guard) = entry_guard {
                        self.emit_async_switch_clause_guard_entry(
                            outer_index,
                            switch_id,
                            clause_index,
                            site_index,
                            &site.dependency,
                            entry_guard,
                            clause_fallthrough[clause_index],
                            blocks,
                            poll,
                            frame_type,
                            frame,
                            state_pointer,
                            async_for_of_slots,
                        )?;
                    } else {
                        self.emit_async_suspend_dependency(
                            poll,
                            frame_type,
                            frame,
                            state_pointer,
                            (site_index + 1) as u64,
                            &site.dependency,
                        )?;
                    }
                }
            }
            self.pop_scope();
            if !self.current_block_terminated() {
                self.builder
                    .build_unconditional_branch(clause_fallthrough[clause_index])
                    .unwrap();
            }
        }
        self.pop_break_target();
        if context_control {
            self.pop_loop_control();
        }
        if first_sites.is_empty() {
            self.builder.position_at_end(end);
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn emit_async_switch_case_dispatch(
        &mut self,
        outer_index: usize,
        switch_id: Span,
        subject_type: &Type,
        subject_storage: &str,
        cases: &[SwitchCase],
        default: &Option<Vec<Stmt>>,
        default_index: Option<usize>,
        start_case: usize,
        await_sites: &[AsyncAwaitSite],
        blocks: &mut AsyncBlockRegistry<'ctx>,
        poll: FunctionValue<'ctx>,
        frame_type: inkwell::types::StructType<'ctx>,
        frame: PointerValue<'ctx>,
        state_pointer: PointerValue<'ctx>,
        async_expression_slots: &HashMap<Span, PointerValue<'ctx>>,
        async_for_of_slots: &HashMap<
            AsyncForOfSlotKey,
            (PointerValue<'ctx>, PointerValue<'ctx>, PointerValue<'ctx>),
        >,
    ) -> Result<(), String> {
        self.initialize_async_switch_case_blocks(
            outer_index,
            switch_id,
            cases,
            default,
            default_index,
            await_sites,
            blocks,
            poll,
            frame_type,
            frame,
            state_pointer,
            async_for_of_slots,
        )?;
        let (subject_slot, _) = self.async_frame_slot(subject_storage).ok_or_else(|| {
            "internal: suspending switch subject has no async frame slot".to_string()
        })?;
        let subject = self
            .builder
            .build_load(
                self.llvm_type(subject_type),
                subject_slot,
                "async.switch.subject.load",
            )
            .unwrap();
        let switch = blocks
            .switch_blocks
            .get(&switch_id)
            .cloned()
            .ok_or_else(|| "internal: async switch blocks were not initialized".to_string())?;
        for (case_index, case) in cases.iter().enumerate().skip(start_case) {
            if let Some((site_index, site)) = await_sites.iter().enumerate().find(|(_, site)| {
                site.outer_index == outer_index
                    && matches!(
                        site.kind,
                        AsyncAwaitKind::SwitchCaseExpression {
                            case_index: candidate,
                            switch_id: candidate_switch,
                            ..
                        } if candidate_switch == switch_id && candidate == case_index
                    )
            }) {
                if let AsyncAwaitKind::SwitchCaseExpression {
                    span,
                    payload_type,
                    prefixes,
                    guard,
                    ..
                } = &site.kind
                {
                    self.store_async_expression_prefixes(prefixes, async_expression_slots)?;
                    if let Some(guard) = guard {
                        let schedule = self
                            .context
                            .append_basic_block(poll, "async.switch.case.guard.schedule");
                        let bypass = self
                            .context
                            .append_basic_block(poll, "async.switch.case.guard.bypass");
                        let condition = match &guard.kind {
                            AsyncExpressionGuardKind::Boolean { .. } => {
                                self.emit_condition_value(&guard.condition)?
                            }
                            AsyncExpressionGuardKind::Optional { .. } => {
                                let value = self.emit_expr(&guard.condition)?.into_pointer_value();
                                self.builder
                                    .build_is_null(value, "async.switch.case.guard.is_null")
                                    .unwrap()
                            }
                        };
                        let schedule_when_true = match &guard.kind {
                            AsyncExpressionGuardKind::Boolean { schedule_when_true } => {
                                *schedule_when_true
                            }
                            AsyncExpressionGuardKind::Optional { schedule_when_null } => {
                                *schedule_when_null
                            }
                        };
                        let (then_block, else_block) = if schedule_when_true {
                            (schedule, bypass)
                        } else {
                            (bypass, schedule)
                        };
                        self.builder
                            .build_conditional_branch(condition, then_block, else_block)
                            .unwrap();
                        self.builder.position_at_end(schedule);
                        self.emit_async_suspend_dependency(
                            poll,
                            frame_type,
                            frame,
                            state_pointer,
                            (site_index + 1) as u64,
                            &site.dependency,
                        )?;
                        self.builder.position_at_end(bypass);
                        let await_slot = *async_expression_slots.get(span).ok_or_else(|| {
                            "internal: guarded async switch case has no payload slot".to_string()
                        })?;
                        self.async_await_values
                            .last_mut()
                            .unwrap()
                            .insert(*span, (await_slot, payload_type.clone()));
                        let next = self.context.append_basic_block(
                            poll,
                            &format!("async.switch.guarded.next.{case_index}"),
                        );
                        let selected = self.context.append_basic_block(
                            poll,
                            &format!("async.switch.guarded.selected.{case_index}"),
                        );
                        let equals = self.emit_async_switch_case_equality(
                            subject_type,
                            subject,
                            &case.value,
                            &format!("async.switch.guarded.cmp.{case_index}"),
                        )?;
                        self.async_await_values.last_mut().unwrap().remove(span);
                        self.drop_async_switch_case_expression_temporaries(
                            poll,
                            case_index,
                            await_sites,
                            async_expression_slots,
                        )?;
                        self.builder
                            .build_conditional_branch(equals, selected, next)
                            .unwrap();
                        self.builder.position_at_end(selected);
                        self.finish_async_switch_subject(poll, subject_storage, subject_type)?;
                        self.builder
                            .build_unconditional_branch(switch.case_blocks[case_index])
                            .unwrap();
                        self.builder.position_at_end(next);
                        return self.emit_async_switch_case_dispatch(
                            outer_index,
                            switch_id,
                            subject_type,
                            subject_storage,
                            cases,
                            default,
                            default_index,
                            case_index + 1,
                            await_sites,
                            blocks,
                            poll,
                            frame_type,
                            frame,
                            state_pointer,
                            async_expression_slots,
                            async_for_of_slots,
                        );
                    }
                }
                return self.emit_async_suspend_dependency(
                    poll,
                    frame_type,
                    frame,
                    state_pointer,
                    (site_index + 1) as u64,
                    &site.dependency,
                );
            }
            let next = self
                .context
                .append_basic_block(poll, &format!("async.switch.next.{case_index}"));
            let selected = self.context.append_basic_block(
                poll,
                &format!("async.switch.subject.drop.case.{case_index}"),
            );
            let equals = self.emit_async_switch_case_equality(
                subject_type,
                subject,
                &case.value,
                &format!("async.switch.cmp.{case_index}"),
            )?;
            self.builder
                .build_conditional_branch(equals, selected, next)
                .unwrap();
            self.builder.position_at_end(selected);
            self.finish_async_switch_subject(poll, subject_storage, subject_type)?;
            self.builder
                .build_unconditional_branch(switch.case_blocks[case_index])
                .unwrap();
            self.builder.position_at_end(next);
        }
        self.finish_async_switch_subject(poll, subject_storage, subject_type)?;
        self.builder
            .build_unconditional_branch(switch.unmatched)
            .unwrap();
        Ok(())
    }

    pub(super) fn emit_async_switch_case_equality(
        &mut self,
        subject_type: &Type,
        subject: BasicValueEnum<'ctx>,
        case_value: &Expr,
        name: &str,
    ) -> Result<IntValue<'ctx>, String> {
        if *subject_type == Type::Str {
            let value = self.emit_expr(case_value)?;
            let equals = self
                .emit_string_equality(subject.into_struct_value(), value.into_struct_value(), true)?
                .into_int_value();
            self.emit_async_cleanup_source_expression(value, subject_type, case_value)?;
            Ok(equals)
        } else {
            let case_value = if is_integer_type(subject_type) {
                self.emit_expr_as(case_value, subject_type)?
            } else {
                self.emit_expr(case_value)?
            };
            Ok(self
                .builder
                .build_int_compare(
                    IntPredicate::EQ,
                    subject.into_int_value(),
                    case_value.into_int_value(),
                    name,
                )
                .unwrap())
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn emit_async_switch_case_resume(
        &mut self,
        outer_index: usize,
        switch_id: Span,
        subject_type: &Type,
        subject_storage: &str,
        cases: &[SwitchCase],
        default: &Option<Vec<Stmt>>,
        default_index: Option<usize>,
        case_index: usize,
        span: Span,
        payload_type: &Type,
        _prefixes: &[(Expr, Type)],
        _guard: Option<&AsyncExpressionGuard>,
        final_in_case_expression: bool,
        case_value: BasicValueEnum<'ctx>,
        await_sites: &[AsyncAwaitSite],
        blocks: &mut AsyncBlockRegistry<'ctx>,
        poll: FunctionValue<'ctx>,
        frame_type: inkwell::types::StructType<'ctx>,
        frame: PointerValue<'ctx>,
        state_pointer: PointerValue<'ctx>,
        async_expression_slots: &HashMap<Span, PointerValue<'ctx>>,
        async_for_of_slots: &HashMap<
            AsyncForOfSlotKey,
            (PointerValue<'ctx>, PointerValue<'ctx>, PointerValue<'ctx>),
        >,
    ) -> Result<(), String> {
        self.initialize_async_switch_case_blocks(
            outer_index,
            switch_id,
            cases,
            default,
            default_index,
            await_sites,
            blocks,
            poll,
            frame_type,
            frame,
            state_pointer,
            async_for_of_slots,
        )?;
        let case_slot = *async_expression_slots
            .get(&span)
            .ok_or_else(|| "internal: async switch case payload has no frame slot".to_string())?;
        self.builder.build_store(case_slot, case_value).unwrap();
        self.async_await_values
            .last_mut()
            .unwrap()
            .insert(span, (case_slot, payload_type.clone()));
        if !final_in_case_expression {
            let current_site_index = await_sites
                .iter()
                .position(|site| {
                    site.outer_index == outer_index
                        && matches!(
                            site.kind,
                            AsyncAwaitKind::SwitchCaseExpression {
                                case_index: candidate,
                                span: candidate_span,
                                switch_id: candidate_switch,
                                ..
                            } if candidate_switch == switch_id && candidate == case_index && candidate_span == span
                        )
                })
                .ok_or_else(|| {
                    "internal: resumed async switch case has no await state".to_string()
                })?;
            let (site_index, next_site) = await_sites
                .iter()
                .enumerate()
                .skip(current_site_index + 1)
                .find(|(_, site)| {
                    site.outer_index == outer_index
                        && matches!(
                            site.kind,
                            AsyncAwaitKind::SwitchCaseExpression {
                                case_index: candidate,
                                switch_id: candidate_switch,
                                ..
                            } if candidate_switch == switch_id && candidate == case_index
                        )
                })
                .ok_or_else(|| {
                    "internal: async switch case continuation has no next await state".to_string()
                })?;
            if let AsyncAwaitKind::SwitchCaseExpression { prefixes, .. } = &next_site.kind {
                self.store_async_expression_prefixes(prefixes, async_expression_slots)?;
            }
            return self.emit_async_suspend_dependency(
                poll,
                frame_type,
                frame,
                state_pointer,
                (site_index + 1) as u64,
                &next_site.dependency,
            );
        }
        let (subject_slot, _) = self.async_frame_slot(subject_storage).ok_or_else(|| {
            "internal: suspending switch subject has no async frame slot".to_string()
        })?;
        let subject = self
            .builder
            .build_load(
                self.llvm_type(subject_type),
                subject_slot,
                "async.switch.subject.resume",
            )
            .unwrap();
        let equals = self.emit_async_switch_case_equality(
            subject_type,
            subject,
            &cases[case_index].value,
            &format!("async.switch.awaited.cmp.{case_index}"),
        )?;
        self.drop_async_switch_case_expression_temporaries(
            poll,
            case_index,
            await_sites,
            async_expression_slots,
        )?;
        let selected = self
            .context
            .append_basic_block(poll, "async.switch.awaited.selected");
        let next = self
            .context
            .append_basic_block(poll, "async.switch.awaited.next");
        self.builder
            .build_conditional_branch(equals, selected, next)
            .unwrap();
        self.builder.position_at_end(selected);
        self.finish_async_switch_subject(poll, subject_storage, subject_type)?;
        let selected_case = blocks
            .switch_blocks
            .get(&switch_id)
            .and_then(|switch| switch.case_blocks.get(case_index))
            .copied()
            .ok_or_else(|| "internal: awaited switch case block is missing".to_string())?;
        self.builder
            .build_unconditional_branch(selected_case)
            .unwrap();
        self.builder.position_at_end(next);
        self.emit_async_switch_case_dispatch(
            outer_index,
            switch_id,
            subject_type,
            subject_storage,
            cases,
            default,
            default_index,
            case_index + 1,
            await_sites,
            blocks,
            poll,
            frame_type,
            frame,
            state_pointer,
            async_expression_slots,
            async_for_of_slots,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn emit_async_segment_body(
        &mut self,
        segment_index: usize,
        body: &[Stmt],
        await_sites: &[AsyncAwaitSite],
        catch_await_groups: &[AsyncCatchAwaitGroup],
        finally_await_groups: &[AsyncFinallyAwaitGroup],
        blocks: &mut AsyncBlockRegistry<'ctx>,
        poll: FunctionValue<'ctx>,
        frame_type: inkwell::types::StructType<'ctx>,
        frame: PointerValue<'ctx>,
        state_pointer: PointerValue<'ctx>,
        async_expression_slots: &HashMap<Span, PointerValue<'ctx>>,
        async_for_of_slots: &HashMap<
            AsyncForOfSlotKey,
            (PointerValue<'ctx>, PointerValue<'ctx>, PointerValue<'ctx>),
        >,
    ) -> Result<(), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let end = await_sites
            .get(segment_index)
            .map(|site| site.outer_index)
            .unwrap_or(body.len());
        let start = if segment_index == 0 {
            0
        } else {
            let previous = await_sites[segment_index - 1].outer_index;
            if previous == end {
                end
            } else {
                previous + 1
            }
        };
        for (offset, stmt) in body[start..end].iter().enumerate() {
            let outer_index = start + offset;
            let catch_only = catch_await_groups
                .iter()
                .find(|group| {
                    group.outer_index == outer_index && group.recursive_try_depth.is_none()
                })
                .filter(|_| {
                    !await_sites.iter().any(|site| {
                        site.outer_index == outer_index
                            && matches!(site.kind, AsyncAwaitKind::Try { .. })
                    })
                });
            if let Some(group) = catch_only {
                let StmtKind::TryCatch { try_body, .. } = stmt.kind() else {
                    return Err(
                        "internal: async catch group is not attached to a try statement"
                            .to_string(),
                    );
                };
                self.emit_async_catch_only_try(
                    group,
                    try_body,
                    await_sites,
                    catch_await_groups,
                    blocks,
                    poll,
                    frame_type,
                    frame,
                    state_pointer,
                )?;
            } else {
                self.emit_stmt(stmt, poll)?;
            }
            if self.current_block_terminated() {
                break;
            }
        }
        if self.current_block_terminated() || segment_index == await_sites.len() {
            return Ok(());
        }

        let await_site = &await_sites[segment_index];
        let initial_switch_context = match &await_site.kind {
            AsyncAwaitKind::SwitchSubject {
                switch_id, context, ..
            } => Some((*switch_id, context.as_ref())),
            AsyncAwaitKind::SwitchCaseExpression {
                first_in_switch: true,
                switch_id,
                context,
                ..
            }
            | AsyncAwaitKind::Switch {
                first_in_switch: true,
                switch_id,
                context,
                ..
            } => Some((*switch_id, context.as_ref())),
            _ => None,
        };
        if let Some((switch_id, context)) = initial_switch_context {
            self.begin_async_switch_context(
                await_site.outer_index,
                switch_id,
                context,
                await_sites,
                catch_await_groups,
                finally_await_groups,
                blocks,
                poll,
                frame_type,
                frame,
                state_pointer,
                async_for_of_slots,
            )?;
        }
        if let AsyncAwaitKind::ControlFlow {
            contexts,
            before,
            enter_depth,
            ..
        } = &await_site.kind
        {
            if *enter_depth < contexts.len() {
                self.begin_recursive_control_path_from(
                    await_site.outer_index,
                    contexts,
                    *enter_depth,
                    await_sites,
                    catch_await_groups,
                    finally_await_groups,
                    blocks,
                    poll,
                    frame_type,
                    frame,
                    state_pointer,
                    async_for_of_slots,
                )?;
            }
            self.emit_recursive_control_statements(
                before,
                await_site.outer_index,
                contexts,
                blocks,
                poll,
            )?;
            if self.current_block_terminated() {
                return Ok(());
            }
        }
        if let AsyncAwaitKind::FinallyCompletion {
            contexts,
            enter_depth,
            try_body,
            catch_binding,
            catch_type,
            catch_body,
            before,
            mode_storage,
            throw_storage,
            return_storage,
            first_in_finally,
            ..
        } = &await_site.kind
        {
            if *first_in_finally {
                if *enter_depth < contexts.len() {
                    self.begin_recursive_control_path_from(
                        await_site.outer_index,
                        contexts,
                        *enter_depth,
                        await_sites,
                        catch_await_groups,
                        finally_await_groups,
                        blocks,
                        poll,
                        frame_type,
                        frame,
                        state_pointer,
                        async_for_of_slots,
                    )?;
                }
                let entry = self
                    .context
                    .append_basic_block(poll, "async.finally.completion.entry");
                let normal = self
                    .context
                    .append_basic_block(poll, "async.finally.completion.normal");
                let break_target = self.break_targets.last().map(|target| target.block);
                let continue_target = self.loop_stack.last().map(|(target, _, _)| *target);
                blocks.finally_completion_blocks.insert(
                    mode_storage.clone(),
                    AsyncFinallyCompletionBlocks {
                        entry,
                        normal,
                        break_target,
                        continue_target,
                    },
                );
                let (mode_slot, _) = self.async_frame_slot(mode_storage).ok_or_else(|| {
                    "internal: async finally completion mode has no frame slot".to_string()
                })?;
                let return_slot = return_storage
                    .as_ref()
                    .map(|storage| {
                        self.async_frame_slot(storage)
                            .map(|(slot, ty)| (slot, self.resolve_type(&ty)))
                            .ok_or_else(|| {
                                "internal: async finally return value has no frame slot".to_string()
                            })
                    })
                    .transpose()?;
                let (throw_slot, _) = self.async_frame_slot(throw_storage).ok_or_else(|| {
                    "internal: async finally throw value has no frame slot".to_string()
                })?;
                let loop_targets =
                    self.recursive_control_loop_targets(await_site.outer_index, contexts, blocks);
                if let Some((continue_target, break_target, finally_depth)) = loop_targets {
                    self.push_loop_control_with_finally_depth(
                        continue_target,
                        break_target,
                        finally_depth,
                    );
                }
                self.async_finally_completion_scopes
                    .push(AsyncFinallyCompletionScope {
                        mode_slot,
                        return_slot,
                        return_storage: return_storage.clone(),
                        entry,
                        throw_entry: None,
                        throw_storage: throw_storage.clone(),
                        break_target: self.break_targets.last().cloned(),
                        continue_target: self
                            .loop_stack
                            .last()
                            .map(|(target, _, depth)| (*target, *depth)),
                        throw_slot,
                        intercept_throw: false,
                    });
                self.emit_try_catch(try_body, catch_binding, catch_type, catch_body, None, poll)?;
                self.async_finally_completion_scopes.pop();
                if loop_targets.is_some() {
                    self.pop_loop_control();
                }
                if !self.current_block_terminated() {
                    self.builder
                        .build_store(mode_slot, self.context.i32_type().const_zero())
                        .unwrap();
                    self.builder.build_unconditional_branch(entry).unwrap();
                }
                self.builder.position_at_end(entry);
            }
            for statement in before {
                if self.current_block_terminated() {
                    break;
                }
                self.emit_stmt(statement, poll)?;
            }
            if self.current_block_terminated() {
                return Ok(());
            }
        }
        if let AsyncAwaitKind::SwitchCaseExpression {
            switch_id,
            expr,
            cases,
            default,
            default_index,
            subject_type,
            subject_storage,
            first_in_switch,
            ..
        } = &await_site.kind
        {
            if !first_in_switch {
                return Err(
                    "internal: async switch case continuation was reached before dispatch"
                        .to_string(),
                );
            }
            let subject = self.emit_expr(expr)?;
            self.store_async_switch_subject(
                poll,
                subject_storage,
                subject_type,
                subject,
                false,
                self.async_owned_local_expression(subject_type, expr),
            )?;
            return self.emit_async_switch_case_dispatch(
                await_site.outer_index,
                *switch_id,
                subject_type,
                subject_storage,
                cases,
                default,
                *default_index,
                0,
                await_sites,
                blocks,
                poll,
                frame_type,
                frame,
                state_pointer,
                async_expression_slots,
                async_for_of_slots,
            );
        }
        if let AsyncAwaitKind::Switch {
            switch_id,
            expr,
            cases,
            default,
            default_index,
            previous,
            before,
            await_clause,
            entry_guard,
            first_in_clause,
            first_in_switch,
            ..
        } = &await_site.kind
        {
            if *first_in_switch {
                return self.emit_async_switch_dispatch(
                    await_site.outer_index,
                    *switch_id,
                    expr,
                    cases,
                    default,
                    *default_index,
                    await_sites,
                    blocks,
                    poll,
                    frame_type,
                    frame,
                    state_pointer,
                    async_for_of_slots,
                );
            }
            if *first_in_clause {
                return Err(
                    "internal: async switch clause entry was emitted more than once".to_string(),
                );
            }
            let end = blocks
                .switch_blocks
                .get(switch_id)
                .map(|switch| switch.end)
                .ok_or_else(|| {
                    "internal: async switch continuation was not initialized".to_string()
                })?;
            let context_control =
                self.push_async_switch_context_control(await_site.outer_index, *switch_id, blocks);
            self.push_break_target(end);
            self.push_scope();
            self.bind_async_switch_previous_locals(previous);
            self.bind_async_switch_guard_for_of(entry_guard.as_ref())?;
            let nested_loop = entry_guard
                .as_ref()
                .filter(|guard| guard.repeat)
                .and_then(|_| {
                    blocks
                        .switch_clause_loop_blocks
                        .get(&(*switch_id, *await_clause))
                        .copied()
                });
            if let Some((condition, bypass)) = nested_loop {
                self.push_loop_control(condition, bypass);
            }
            for statement in before {
                if self.current_block_terminated() {
                    break;
                }
                self.emit_stmt(statement, poll)?;
            }
            if nested_loop.is_some() {
                self.pop_loop_control();
            }
            if !self.current_block_terminated() {
                self.emit_async_suspend_dependency(
                    poll,
                    frame_type,
                    frame,
                    state_pointer,
                    (segment_index + 1) as u64,
                    &await_site.dependency,
                )?;
            }
            self.pop_scope();
            self.pop_break_target();
            if context_control {
                self.pop_loop_control();
            }
            return Ok(());
        }
        if let AsyncAwaitKind::Try {
            before,
            catch_binding,
            catch_type,
            catch_body,
            finally_body,
            ..
        } = &await_site.kind
        {
            blocks
                .try_blocks
                .entry(await_site.outer_index)
                .or_insert_with(|| self.context.append_basic_block(poll, "async.try.recovered"));
            // The statements before the suspension run inside this poll call,
            // so a jump target captured here is still valid when one of them
            // throws. Installing it is what makes the `catch` of a suspending
            // `try` reachable from its synchronous stretch: without it the
            // throw walked past the handler and became an unhandled rejection,
            // with the `catch` sitting right there in the source.
            //
            // The context lives only until the suspension, which is exactly as
            // long as this stack frame does. A later poll call resumes on a
            // different frame, and the rejection of the awaited value is what
            // reaches the `catch` from there.
            let synchronous_catch =
                self.emit_async_synchronous_catch_entry(await_site, catch_await_groups, poll)?;
            if !finally_body.is_empty() {
                self.finally_scopes.push(FinallyScope {
                    body: finally_body.clone(),
                    catches_throw: true,
                    loop_depth: self.loop_stack.len(),
                });
            }
            for statement in before {
                if self.current_block_terminated() {
                    break;
                }
                self.emit_stmt(statement, poll)?;
            }
            if !finally_body.is_empty() {
                self.finally_scopes.pop();
            }
            if let Some(entry) = &synchronous_catch {
                let resume = self
                    .context
                    .append_basic_block(poll, "async.sync.try.continue");
                self.end_async_synchronous_catch_stretch(entry);
                if !self.current_block_terminated() {
                    self.builder.build_unconditional_branch(resume).unwrap();
                }
                self.emit_async_synchronous_catch_handler(
                    entry,
                    catch_binding,
                    catch_type,
                    catch_body,
                    finally_body,
                    await_site.outer_index,
                    blocks,
                    poll,
                )?;
                self.builder.position_at_end(resume);
            }
            if self.current_block_terminated() {
                return Ok(());
            }
        }
        if let AsyncAwaitKind::ForOfBody {
            name,
            iterable,
            element_type,
            before,
            first_in_body,
            ..
        } = &await_site.kind
        {
            let (condition, update, after) = if *first_in_body {
                let (data_slot, length_slot, index_slot) = async_for_of_slots
                    .get(&AsyncForOfSlotKey::Statement(await_site.outer_index))
                    .copied()
                    .ok_or_else(|| {
                        "internal: async for...of frame slots are missing".to_string()
                    })?;
                let array = self.emit_expr(iterable)?.into_struct_value();
                let data = self
                    .builder
                    .build_extract_value(array, 0, "async.for_of.source.data")
                    .unwrap();
                let length = self
                    .builder
                    .build_extract_value(array, 1, "async.for_of.source.length")
                    .unwrap();
                self.builder.build_store(data_slot, data).unwrap();
                self.builder.build_store(length_slot, length).unwrap();
                self.builder
                    .build_store(index_slot, self.context.i64_type().const_zero())
                    .unwrap();
                let condition = self
                    .context
                    .append_basic_block(poll, "async.for_of.condition");
                let loop_body = self
                    .context
                    .append_basic_block(poll, "async.for_of.selected");
                let update = self.context.append_basic_block(poll, "async.for_of.update");
                let after = self.context.append_basic_block(poll, "async.for_of.after");
                blocks
                    .for_of_blocks
                    .insert(await_site.outer_index, (condition, update, after));
                self.builder.build_unconditional_branch(condition).unwrap();
                self.builder.position_at_end(condition);
                let index = self
                    .builder
                    .build_load(
                        self.context.i64_type(),
                        index_slot,
                        "async.for_of.condition.index",
                    )
                    .unwrap()
                    .into_int_value();
                let length = self
                    .builder
                    .build_load(
                        self.context.i64_type(),
                        length_slot,
                        "async.for_of.condition.length",
                    )
                    .unwrap()
                    .into_int_value();
                let has_next = self
                    .builder
                    .build_int_compare(
                        inkwell::IntPredicate::ULT,
                        index,
                        length,
                        "async.for_of.has_next",
                    )
                    .unwrap();
                self.builder
                    .build_conditional_branch(has_next, loop_body, after)
                    .unwrap();
                self.builder.position_at_end(loop_body);
                let data = self
                    .builder
                    .build_load(pointer, data_slot, "async.for_of.data.load")
                    .unwrap()
                    .into_pointer_value();
                let element_pointer = unsafe {
                    self.builder
                        .build_gep(
                            self.llvm_type(element_type),
                            data,
                            &[index],
                            "async.for_of.element.pointer",
                        )
                        .unwrap()
                };
                let element = self
                    .builder
                    .build_load(
                        self.llvm_type(element_type),
                        element_pointer,
                        "async.for_of.element",
                    )
                    .unwrap();
                let (binding_slot, _) = self.async_frame_slot(name).ok_or_else(|| {
                    format!("internal: async for...of binding `{name}` has no frame slot")
                })?;
                self.builder.build_store(binding_slot, element).unwrap();
                self.push_scope();
                self.store_var(name, binding_slot, element_type.clone());
                (condition, update, after)
            } else {
                blocks
                    .for_of_blocks
                    .get(&await_site.outer_index)
                    .copied()
                    .ok_or_else(|| {
                        "internal: async for...of continuation was not initialized".to_string()
                    })?
            };
            let _ = condition;
            self.push_loop_control(update, after);
            for statement in before {
                if self.current_block_terminated() {
                    break;
                }
                self.emit_stmt(statement, poll)?;
            }
            self.pop_loop_control();
            if self.current_block_terminated() {
                return Ok(());
            }
        } else if let AsyncAwaitKind::ForBody {
            init,
            cond,
            before,
            first_in_body,
            ..
        } = &await_site.kind
        {
            let (loop_body, update, _condition, after) = if *first_in_body {
                let loop_body = self
                    .context
                    .append_basic_block(poll, "async.for_body.selected");
                let update = self
                    .context
                    .append_basic_block(poll, "async.for_body.update");
                let condition = self
                    .context
                    .append_basic_block(poll, "async.for_body.condition");
                let after = self
                    .context
                    .append_basic_block(poll, "async.for_body.after");
                blocks.for_body_blocks.insert(
                    await_site.outer_index,
                    (loop_body, update, condition, after),
                );
                self.push_scope();
                self.emit_stmt(init, poll)?;
                if self.current_block_terminated() {
                    return Ok(());
                }
                self.builder.build_unconditional_branch(condition).unwrap();
                self.builder.position_at_end(condition);
                let condition_value = self.emit_condition_value(cond)?;
                self.builder
                    .build_conditional_branch(condition_value, loop_body, after)
                    .unwrap();
                self.builder.position_at_end(loop_body);
                (loop_body, update, condition, after)
            } else {
                blocks
                    .for_body_blocks
                    .get(&await_site.outer_index)
                    .copied()
                    .ok_or_else(|| {
                        "internal: async for-body continuation was not initialized".to_string()
                    })?
            };
            let _ = loop_body;
            if *first_in_body {
                self.push_scope();
            }
            self.push_loop_control(update, after);
            for statement in before {
                if self.current_block_terminated() {
                    break;
                }
                self.emit_stmt(statement, poll)?;
            }
            self.pop_loop_control();
            if self.current_block_terminated() {
                return Ok(());
            }
        } else if let AsyncAwaitKind::DoWhileBody {
            before,
            first_in_body,
            ..
        } = &await_site.kind
        {
            let (_loop_body, condition, after) = if *first_in_body {
                let loop_body = self
                    .context
                    .append_basic_block(poll, "async.do_while_body.selected");
                let condition = self
                    .context
                    .append_basic_block(poll, "async.do_while_body.condition");
                let after = self
                    .context
                    .append_basic_block(poll, "async.do_while_body.after");
                blocks
                    .do_while_body_blocks
                    .insert(await_site.outer_index, (loop_body, condition, after));
                self.builder.build_unconditional_branch(loop_body).unwrap();
                self.builder.position_at_end(loop_body);
                (loop_body, condition, after)
            } else {
                blocks
                    .do_while_body_blocks
                    .get(&await_site.outer_index)
                    .copied()
                    .ok_or_else(|| {
                        "internal: async do/while-body continuation was not initialized".to_string()
                    })?
            };
            if *first_in_body {
                self.push_scope();
            }
            self.push_loop_control(condition, after);
            for statement in before {
                if self.current_block_terminated() {
                    break;
                }
                self.emit_stmt(statement, poll)?;
            }
            self.pop_loop_control();
            if self.current_block_terminated() {
                return Ok(());
            }
        } else if let AsyncAwaitKind::WhileBody {
            cond,
            before,
            first_in_body,
            ..
        } = &await_site.kind
        {
            let (condition, after) = if *first_in_body {
                let condition = self
                    .context
                    .append_basic_block(poll, "async.while_body.condition");
                let selected = self
                    .context
                    .append_basic_block(poll, "async.while_body.selected");
                let after = self
                    .context
                    .append_basic_block(poll, "async.while_body.after");
                blocks
                    .while_body_blocks
                    .insert(await_site.outer_index, (condition, after));
                self.builder.build_unconditional_branch(condition).unwrap();
                self.builder.position_at_end(condition);
                let condition_value = self.emit_condition_value(cond)?;
                self.builder
                    .build_conditional_branch(condition_value, selected, after)
                    .unwrap();
                self.builder.position_at_end(selected);
                (condition, after)
            } else {
                blocks
                    .while_body_blocks
                    .get(&await_site.outer_index)
                    .copied()
                    .ok_or_else(|| {
                        "internal: async while-body continuation was not initialized".to_string()
                    })?
            };
            if *first_in_body {
                self.push_scope();
            }
            self.push_loop_control(condition, after);
            for statement in before {
                if self.current_block_terminated() {
                    break;
                }
                self.emit_stmt(statement, poll)?;
            }
            self.pop_loop_control();
            if self.current_block_terminated() {
                return Ok(());
            }
        } else if let AsyncAwaitKind::IfBranch {
            cond,
            before,
            other,
            await_in_then,
            first_in_branch,
            try_context,
            control_context,
            ..
        } = &await_site.kind
        {
            if *first_in_branch {
                if let Some(context) = control_context {
                    let loop_body = self.context.append_basic_block(poll, "async.control.body");
                    let loop_condition = self
                        .context
                        .append_basic_block(poll, "async.control.condition");
                    let loop_continue = match context {
                        AsyncControlContext::For { .. } | AsyncControlContext::ForOf { .. } => self
                            .context
                            .append_basic_block(poll, "async.control.update"),
                        _ => loop_condition,
                    };
                    let loop_after = self.context.append_basic_block(poll, "async.control.after");
                    blocks.control_body_blocks.insert(
                        await_site.outer_index,
                        (loop_body, loop_continue, loop_condition, loop_after),
                    );
                    self.push_scope();
                    match context {
                        AsyncControlContext::While { condition, .. } => {
                            self.builder
                                .build_unconditional_branch(loop_condition)
                                .unwrap();
                            self.builder.position_at_end(loop_condition);
                            let value = self.emit_condition_value(condition)?;
                            self.builder
                                .build_conditional_branch(value, loop_body, loop_after)
                                .unwrap();
                        }
                        AsyncControlContext::DoWhile { .. } => {
                            self.builder.build_unconditional_branch(loop_body).unwrap();
                        }
                        AsyncControlContext::For {
                            init, condition, ..
                        } => {
                            self.emit_stmt(init, poll)?;
                            if self.current_block_terminated() {
                                return Ok(());
                            }
                            self.bind_async_frame_locals();
                            self.builder
                                .build_unconditional_branch(loop_condition)
                                .unwrap();
                            self.builder.position_at_end(loop_condition);
                            let value = self.emit_condition_value(condition)?;
                            self.builder
                                .build_conditional_branch(value, loop_body, loop_after)
                                .unwrap();
                        }
                        AsyncControlContext::ForOf {
                            name,
                            iterable,
                            element_type,
                            ..
                        } => {
                            let (data_slot, length_slot, index_slot) = async_for_of_slots
                                .get(&AsyncForOfSlotKey::Statement(await_site.outer_index))
                                .copied()
                                .ok_or_else(|| {
                                    "internal: async nested for...of frame slots are missing"
                                        .to_string()
                                })?;
                            let array = self.emit_expr(iterable)?.into_struct_value();
                            let data = self
                                .builder
                                .build_extract_value(array, 0, "async.control.for_of.data")
                                .unwrap();
                            let length = self
                                .builder
                                .build_extract_value(array, 1, "async.control.for_of.length")
                                .unwrap();
                            self.builder.build_store(data_slot, data).unwrap();
                            self.builder.build_store(length_slot, length).unwrap();
                            self.builder
                                .build_store(index_slot, self.context.i64_type().const_zero())
                                .unwrap();
                            self.builder
                                .build_unconditional_branch(loop_condition)
                                .unwrap();
                            self.builder.position_at_end(loop_condition);
                            let index = self
                                .builder
                                .build_load(
                                    self.context.i64_type(),
                                    index_slot,
                                    "async.control.for_of.index",
                                )
                                .unwrap()
                                .into_int_value();
                            let length = self
                                .builder
                                .build_load(
                                    self.context.i64_type(),
                                    length_slot,
                                    "async.control.for_of.length",
                                )
                                .unwrap()
                                .into_int_value();
                            let has_next = self
                                .builder
                                .build_int_compare(
                                    inkwell::IntPredicate::ULT,
                                    index,
                                    length,
                                    "async.control.for_of.has_next",
                                )
                                .unwrap();
                            self.builder
                                .build_conditional_branch(has_next, loop_body, loop_after)
                                .unwrap();
                            self.builder.position_at_end(loop_body);
                            let data = self
                                .builder
                                .build_load(pointer, data_slot, "async.control.for_of.data.load")
                                .unwrap()
                                .into_pointer_value();
                            let element_pointer = unsafe {
                                self.builder
                                    .build_gep(
                                        self.llvm_type(element_type),
                                        data,
                                        &[index],
                                        "async.control.for_of.element.pointer",
                                    )
                                    .unwrap()
                            };
                            let element = self
                                .builder
                                .build_load(
                                    self.llvm_type(element_type),
                                    element_pointer,
                                    "async.control.for_of.element",
                                )
                                .unwrap();
                            let (binding_slot, _) = self.async_frame_slot(name).ok_or_else(|| {
                                format!("internal: async nested for...of binding `{name}` has no frame slot")
                            })?;
                            self.builder.build_store(binding_slot, element).unwrap();
                            self.store_var(name, binding_slot, element_type.clone());
                        }
                        AsyncControlContext::Block { .. }
                        | AsyncControlContext::If { .. }
                        | AsyncControlContext::Try { .. } => {
                            unreachable!(
                                "legacy async control context cannot contain blocks or ifs"
                            )
                        }
                    }
                    self.builder.position_at_end(loop_body);
                    self.push_loop_control(loop_continue, loop_after);
                    let outer_before = match context {
                        AsyncControlContext::While { before, .. }
                        | AsyncControlContext::DoWhile { before, .. }
                        | AsyncControlContext::For { before, .. }
                        | AsyncControlContext::ForOf { before, .. } => before,
                        AsyncControlContext::Block { .. }
                        | AsyncControlContext::If { .. }
                        | AsyncControlContext::Try { .. } => {
                            unreachable!(
                                "legacy async control context cannot contain blocks or ifs"
                            )
                        }
                    };
                    for statement in outer_before {
                        if self.current_block_terminated() {
                            break;
                        }
                        self.emit_stmt(statement, poll)?;
                    }
                    self.pop_loop_control();
                    if self.current_block_terminated() {
                        return Ok(());
                    }
                }
                let selected = self.context.append_basic_block(poll, "async.if.selected");
                let alternative = self
                    .context
                    .append_basic_block(poll, "async.if.alternative");
                let join = self.context.append_basic_block(poll, "async.if.after");
                blocks.if_blocks.insert(await_site.outer_index, join);
                if try_context.is_some() {
                    let recovered = finally_await_groups
                        .iter()
                        .any(|group| group.outer_index == await_site.outer_index)
                        .then(|| self.context.append_basic_block(poll, "async.try.recovered"))
                        .unwrap_or(join);
                    blocks.try_blocks.insert(await_site.outer_index, recovered);
                }
                let condition = self.emit_condition_value(cond)?;
                let (then_block, else_block) = if *await_in_then {
                    (selected, alternative)
                } else {
                    (alternative, selected)
                };
                self.builder
                    .build_conditional_branch(condition, then_block, else_block)
                    .unwrap();
                self.builder.position_at_end(alternative);
                self.push_scope();
                // The branch without the suspension is the `else` when the
                // `await` is in the `then`, and the `then` otherwise.
                self.apply_condition_narrowing(cond, !*await_in_then);
                if control_context.is_some() {
                    let (_, condition, _, after) = blocks
                        .control_body_blocks
                        .get(&await_site.outer_index)
                        .copied()
                        .ok_or_else(|| {
                            "internal: async nested control continuation was not initialized"
                                .to_string()
                        })?;
                    self.push_loop_control(condition, after);
                }
                for statement in other {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                if control_context.is_some() {
                    self.pop_loop_control();
                }
                self.pop_scope();
                if !self.current_block_terminated() {
                    self.builder.build_unconditional_branch(join).unwrap();
                }
                self.builder.position_at_end(selected);
            }
            if *first_in_branch {
                self.push_scope();
                // The branch that suspends: the `then` when the `await` is
                // there, the `else` otherwise.
                self.apply_condition_narrowing(cond, *await_in_then);
            }
            if control_context.is_some() {
                let (_, condition, _, after) = blocks
                    .control_body_blocks
                    .get(&await_site.outer_index)
                    .copied()
                    .ok_or_else(|| {
                        "internal: async nested control continuation was not initialized"
                            .to_string()
                    })?;
                self.push_loop_control(condition, after);
            }
            for statement in before {
                if self.current_block_terminated() {
                    break;
                }
                self.emit_stmt(statement, poll)?;
            }
            if control_context.is_some() {
                self.pop_loop_control();
            }
            if self.current_block_terminated() {
                return Ok(());
            }
        } else if let AsyncAwaitKind::IfBothBranches {
            contexts,
            enter_depth,
            if_id,
            cond,
            first_in_if,
            try_context,
            ..
        } = &await_site.kind
        {
            if !first_in_if {
                return Ok(());
            }
            if *enter_depth < contexts.len() {
                self.begin_recursive_control_path_from(
                    await_site.outer_index,
                    contexts,
                    *enter_depth,
                    await_sites,
                    catch_await_groups,
                    finally_await_groups,
                    blocks,
                    poll,
                    frame_type,
                    frame,
                    state_pointer,
                    async_for_of_slots,
                )?;
            }
            let then_entry = self.context.append_basic_block(poll, "async.if.selected");
            let else_entry = self
                .context
                .append_basic_block(poll, "async.if.alternative");
            let join = self.context.append_basic_block(poll, "async.if.after");
            blocks.if_branch_path_blocks.insert(*if_id, join);
            if try_context.is_some() {
                let recovered = finally_await_groups
                    .iter()
                    .any(|group| group.outer_index == await_site.outer_index)
                    .then(|| self.context.append_basic_block(poll, "async.try.recovered"))
                    .unwrap_or(join);
                blocks.try_blocks.insert(await_site.outer_index, recovered);
            }
            let condition = self.emit_condition_value(cond)?;
            self.builder
                .build_conditional_branch(condition, then_entry, else_entry)
                .unwrap();
            // Each path enters its own first state. This permits an arbitrary
            // number of suspensions and unrelated payload types in either branch.
            for (entry, selected_then) in [(then_entry, true), (else_entry, false)] {
                let (site_state, selected_site) = await_sites
                    .iter()
                    .enumerate()
                    .find(|(_, candidate)| {
                        matches!(
                            candidate.kind,
                            AsyncAwaitKind::IfBothBranches {
                                if_id: candidate_id,
                                in_then,
                                first_in_branch: true,
                                ..
                            } if candidate_id == *if_id && in_then == selected_then
                        )
                    })
                    .map(|(index, site)| (index + 1, site))
                    .ok_or_else(|| {
                        "internal: async branch has no initial continuation state".to_string()
                    })?;
                let AsyncAwaitKind::IfBothBranches { before, .. } = &selected_site.kind else {
                    unreachable!()
                };
                self.builder.position_at_end(entry);
                self.push_scope();
                for statement in before {
                    if self.current_block_terminated() {
                        break;
                    }
                    self.emit_stmt(statement, poll)?;
                }
                if !self.current_block_terminated() {
                    self.emit_async_suspend_dependency(
                        poll,
                        frame_type,
                        frame,
                        state_pointer,
                        site_state as u64,
                        &selected_site.dependency,
                    )?;
                }
                self.pop_scope();
            }
            return Ok(());
        } else if let AsyncAwaitKind::DoWhileCondition {
            body, condition, ..
        } = &await_site.kind
        {
            let loop_body = self.context.append_basic_block(poll, "async.do_while.body");
            let schedule = self
                .context
                .append_basic_block(poll, "async.do_while.schedule");
            let after = condition
                .as_ref()
                .filter(|condition| condition.guard.is_some())
                .and_then(|_| blocks.expression_guard_blocks.get(&segment_index).copied())
                .unwrap_or_else(|| {
                    self.context
                        .append_basic_block(poll, "async.do_while.after")
                });
            blocks
                .loop_blocks
                .insert(segment_index, (loop_body, schedule, after));
            self.builder.build_unconditional_branch(loop_body).unwrap();
            self.builder.position_at_end(loop_body);
            self.push_scope();
            self.push_loop_control(schedule, after);
            for statement in body {
                if self.current_block_terminated() {
                    break;
                }
                self.emit_stmt(statement, poll)?;
            }
            self.pop_loop_control();
            self.pop_scope();
            if !self.current_block_terminated() {
                self.builder.build_unconditional_branch(schedule).unwrap();
            }
            self.builder.position_at_end(schedule);
        } else if let AsyncAwaitKind::ForCondition {
            init, condition, ..
        } = &await_site.kind
        {
            let loop_body = self.context.append_basic_block(poll, "async.for.body");
            let update = self.context.append_basic_block(poll, "async.for.update");
            let schedule = self.context.append_basic_block(poll, "async.for.schedule");
            let after = condition
                .as_ref()
                .filter(|condition| condition.guard.is_some())
                .and_then(|_| blocks.expression_guard_blocks.get(&segment_index).copied())
                .unwrap_or_else(|| self.context.append_basic_block(poll, "async.for.after"));
            blocks
                .for_blocks
                .insert(segment_index, (loop_body, update, schedule, after));
            self.push_scope();
            self.emit_stmt(init, poll)?;
            if self.current_block_terminated() {
                return Ok(());
            }
            self.builder.build_unconditional_branch(schedule).unwrap();
            self.builder.position_at_end(schedule);
        }
        if let AsyncAwaitKind::Expression { prefixes, .. } = &await_site.kind {
            for (prefix, prefix_type) in prefixes {
                if self
                    .async_await_values
                    .last()
                    .is_some_and(|values| values.contains_key(&prefix.span))
                {
                    continue;
                }
                let value = self.emit_expr_as(prefix, prefix_type)?;
                let slot = *async_expression_slots.get(&prefix.span).ok_or_else(|| {
                    "internal: async evaluation prefix has no frame slot".to_string()
                })?;
                self.builder.build_store(slot, value).unwrap();
                self.async_await_values
                    .last_mut()
                    .unwrap()
                    .insert(prefix.span, (slot, prefix_type.clone()));
            }
        }
        if let AsyncAwaitKind::Expression {
            statement,
            span,
            ty,
            guard: Some(guard),
            ..
        } = &await_site.kind
        {
            let schedule = self
                .context
                .append_basic_block(poll, "async.expression.guard.schedule");
            let bypass = self
                .context
                .append_basic_block(poll, "async.expression.guard.bypass");
            let join = self
                .context
                .append_basic_block(poll, "async.expression.guard.after");
            blocks.expression_guard_blocks.insert(segment_index, join);
            let condition = match &guard.kind {
                AsyncExpressionGuardKind::Boolean { .. } => {
                    self.emit_condition_value(&guard.condition)?
                }
                AsyncExpressionGuardKind::Optional { .. } => {
                    let value = self.emit_expr(&guard.condition)?.into_pointer_value();
                    self.builder
                        .build_is_null(value, "async.expression.guard.is_null")
                        .unwrap()
                }
            };
            let schedule_when_true = match &guard.kind {
                AsyncExpressionGuardKind::Boolean { schedule_when_true } => *schedule_when_true,
                AsyncExpressionGuardKind::Optional { schedule_when_null } => *schedule_when_null,
            };
            let (then_block, else_block) = if schedule_when_true {
                (schedule, bypass)
            } else {
                (bypass, schedule)
            };
            self.builder
                .build_conditional_branch(condition, then_block, else_block)
                .unwrap();
            self.builder.position_at_end(bypass);
            let await_slot = *async_expression_slots.get(span).ok_or_else(|| {
                "internal: guarded async expression has no payload slot".to_string()
            })?;
            self.async_await_values
                .last_mut()
                .unwrap()
                .insert(*span, (await_slot, ty.clone()));
            self.emit_stmt(statement, poll)?;
            if !self.current_block_terminated() {
                self.builder.build_unconditional_branch(join).unwrap();
            }
            self.builder.position_at_end(schedule);
        }
        let loop_guard = match &await_site.kind {
            AsyncAwaitKind::WhileCondition {
                condition: Some(condition),
                ..
            }
            | AsyncAwaitKind::DoWhileCondition {
                condition: Some(condition),
                ..
            }
            | AsyncAwaitKind::ForCondition {
                condition: Some(condition),
                ..
            } => condition.guard.as_ref(),
            _ => None,
        };
        if let Some(guard) = loop_guard {
            let schedule = self
                .context
                .append_basic_block(poll, "async.loop.guard.schedule");
            let after = blocks
                .expression_guard_blocks
                .get(&segment_index)
                .copied()
                .ok_or_else(|| "internal: guarded async loop has no exit block".to_string())?;
            let condition = self.emit_condition_value(guard)?;
            self.builder
                .build_conditional_branch(condition, schedule, after)
                .unwrap();
            self.builder.position_at_end(schedule);
        }
        self.emit_async_suspend_dependency(
            poll,
            frame_type,
            frame,
            state_pointer,
            (segment_index + 1) as u64,
            &await_site.dependency,
        )?;
        Ok(())
    }

    pub(crate) fn emit_async_function(
        &mut self,
        name: &str,
        params: &[Param],
        ret_type: &Type,
        body: &[Stmt],
    ) -> Result<(), String> {
        let Some(payload_type) = promise_payload_type(ret_type) else {
            return Err("error: async codegen requires a `Promise<T>` return type".to_string());
        };
        let payload_type = self.resolve_type(payload_type);
        let lowered_body = self.lower_async_onfail_body(body, &payload_type)?;
        let body = lowered_body.as_slice();
        if name == "main" && (!params.is_empty() || !matches!(payload_type, Type::Void)) {
            return Err(
                "error: `async main` must have no parameters and return `Promise<void>`"
                    .to_string(),
            );
        }
        if !self.async_payload_supported(&payload_type) {
            return Err(format!(
                "error: async return payload `{payload_type}` does not have an ownership-safe cleanup implementation yet"
            ));
        }
        let mut frame_params = Vec::new();
        for (index, param) in params.iter().enumerate() {
            let declared_type = self.resolve_type(&param.ty);
            let param_type = if param.optional && param.default_value.is_none() {
                Type::Optional(Box::new(declared_type))
            } else {
                declared_type
            };
            let storage_name = match &param.pattern {
                ParamPattern::Name(name) => name.clone(),
                ParamPattern::Array(_) | ParamPattern::Object(_) => {
                    format!("__tyrus_async_param_{index}")
                }
            };
            let supported = match &param.pattern {
                ParamPattern::Array(_) => {
                    matches!(transparent_codegen_type(&param_type), Type::Array(element) if element.is_copy() || self.async_owned_value_supported(element))
                }
                ParamPattern::Object(_) => self.async_frame_object(&param_type),
                ParamPattern::Name(_) => {
                    param_type.is_copy()
                        || async_promise_handle(&param_type)
                        || async_http_reply_handle(&param_type)
                        || self.async_owned_value_supported(&param_type)
                }
            };
            if !supported {
                return Err(format!(
                    "error: async parameter `{storage_name}` requires ownership-safe frame storage"
                ));
            }
            frame_params.push(AsyncFrameParam {
                storage_name,
                ty: param_type,
                pattern: param.pattern.clone(),
            });
        }

        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let poll_type = self
            .context
            .i32_type()
            .fn_type(&[pointer.into(), pointer.into(), pointer.into()], false);
        let poll = self
            .module
            .add_function(&format!("__tyrus_async_poll_{name}"), poll_type, None);
        let poll_entry = self.context.append_basic_block(poll, "entry");
        self.builder.position_at_end(poll_entry);
        self.push_scope();
        self.return_types.push(payload_type.clone());
        self.push_throw_frame(self.fn_throws.get(name).cloned().unwrap_or_default());
        let async_result = poll.get_nth_param(1).unwrap().into_pointer_value();
        self.async_results.push(async_result);
        self.async_await_values.push(HashMap::new());
        // The scan below runs before a single statement is emitted, so no local has
        // a slot yet: without these types an `await` on a local declared earlier in
        // the body would go unrecognized and reach `emit_expr` as a bare `Await`.
        let previous_prescan = std::mem::take(&mut self.async_prescan_types);
        for parameter in &frame_params {
            self.async_prescan_types
                .insert(parameter.storage_name.clone(), parameter.ty.clone());
        }
        self.prescan_async_local_types(body);
        for statement in body {
            if let StmtKind::TryCatch {
                catch_binding,
                catch_type,
                ..
            } = statement.kind()
            {
                self.async_prescan_types
                    .insert(catch_binding.clone(), catch_type.clone());
            }
        }
        let await_sites = self.collect_async_await_sites(body);
        let catch_await_groups = self.collect_async_catch_await_groups(body, &await_sites);
        let finally_await_groups = self.collect_async_finally_await_groups(body, &await_sites);
        let throw_regions = self.collect_async_throw_regions(
            body,
            &await_sites,
            &catch_await_groups,
            &finally_await_groups,
        );
        let guards_throws = !throw_regions.is_empty();
        if guards_throws {
            self.begin_async_throw_regions(poll, throw_regions);
        }
        let mut frame_locals = Vec::new();
        let last_suspending_outer = await_sites
            .last()
            .map(|site| site.outer_index)
            .into_iter()
            .chain(catch_await_groups.iter().map(|group| group.outer_index))
            .chain(finally_await_groups.iter().map(|group| group.outer_index))
            .max();
        {
            let mut frame_candidates: Vec<(&Stmt, bool)> = Vec::new();
            let preserved_end = if let Some(last_suspending_outer) = last_suspending_outer {
                for statement in &body[..=last_suspending_outer] {
                    frame_candidates.push((statement, false));
                    let mut nested = Vec::new();
                    collect_nested_async_statements(statement, &mut nested);
                    frame_candidates.extend(nested.into_iter().map(|statement| (statement, false)));
                }
                last_suspending_outer + 1
            } else {
                0
            };
            for statement in &body[preserved_end..] {
                frame_candidates.push((statement, true));
                let mut nested = Vec::new();
                collect_nested_async_statements(statement, &mut nested);
                frame_candidates.extend(nested.into_iter().map(|statement| (statement, true)));
            }
            for (stmt, after_last_suspension) in frame_candidates {
                if let StmtKind::VarDecl {
                    mutable,
                    name,
                    ty,
                    value,
                    ..
                } = stmt.kind()
                {
                    let resolved = self.resolve_binding_type(ty, value.as_ref())?;
                    if after_last_suspension && resolved.is_copy() {
                        continue;
                    }
                    let static_string = !*mutable
                        && matches!(resolved, Type::Str)
                        && value
                            .as_ref()
                            .is_some_and(|value| matches!(value.kind(), ExprKind::StrLit(_)));
                    // `Sender<T>`/`Receiver<T>`/`Mutex<T>`/`MutexGuard<T>`
                    // deliberately do not join this bypass, see the doc
                    // comment on `async_promise_handle` in `type_checker.rs`
                    // for why only `Promise`/`JoinHandle` belong here. They
                    // still need a working *frame slot* though (unlike the
                    // ownership-cleanup skip `promise_handle` governs
                    // elsewhere), so `channel_endpoint` below covers that
                    // narrower need on its own.
                    let promise_handle = matches!(
                        transparent_codegen_type(&resolved),
                        Type::Apply { name, args }
                            if matches!(name.as_str(), "Promise" | "JoinHandle") && args.len() == 1
                    );
                    // One pointer, whether it is written `HttpServer` or
                    // `HttpServer?`: the frame stores the pointer and absence
                    // is the null one.
                    let channel_endpoint = tyrus_core::native_handles::is_handle_type(
                        transparent_codegen_type(&resolved),
                    );
                    // A borrow owns nothing, so the frame stores its bytes and
                    // releases none of them. This arm comes first for that
                    // reason: `transparent_codegen_type` looks straight through
                    // the `&`, so without it a `&string` initialized from an
                    // owned call would be classified `OwnedString` and the frame
                    // would free a buffer belonging to the value it borrowed.
                    //
                    // Keeping the bytes in the frame at all is only sound
                    // because the borrow checker refuses to let a
                    // reference-typed local be live at an `await`
                    // (`validate_no_borrow_across_await`, `borrow_checker.rs`):
                    // the slot is written and read inside a single poll, never
                    // carried across a suspension the referent might not
                    // survive.
                    let borrowed_local = matches!(resolved, Type::Ref(_) | Type::MutRef(_));
                    let local_storage = if borrowed_local {
                        AsyncLocalStorage::None
                    } else if channel_endpoint
                        || value.as_ref().is_some_and(|value| {
                            first_await_expression(value).is_some()
                                && self.async_owned_value_supported(&resolved)
                        })
                    {
                        AsyncLocalStorage::OwnedValue
                    } else if matches!(transparent_codegen_type(&resolved), Type::Str) {
                        if *mutable {
                            AsyncLocalStorage::TrackedString
                        } else if value
                            .as_ref()
                            .is_some_and(|value| self.async_owned_string_expression(value))
                        {
                            AsyncLocalStorage::OwnedString
                        } else {
                            AsyncLocalStorage::None
                        }
                    } else if async_copy_array(&resolved)
                        && value
                            .as_ref()
                            .is_some_and(|value| self.async_owned_copy_array_expression(value))
                    {
                        if *mutable {
                            AsyncLocalStorage::TrackedCopyArray
                        } else {
                            AsyncLocalStorage::CopyArray
                        }
                    } else if async_string_array(&resolved) {
                        match value
                            .as_ref()
                            .and_then(|value| self.async_string_array_ownership_mode(value))
                        {
                            Some(_) if *mutable => AsyncLocalStorage::TrackedStringArray,
                            Some(1) => AsyncLocalStorage::StaticStringArray,
                            Some(2) => AsyncLocalStorage::OwnedStringArray,
                            _ => AsyncLocalStorage::None,
                        }
                    } else if !*mutable
                        && value.as_ref().is_some_and(|value| {
                            self.async_static_object_expression(&resolved, value)
                        })
                    {
                        AsyncLocalStorage::StaticObject
                    } else if *mutable
                        && value.as_ref().is_some_and(|value| {
                            self.async_copy_object_expression(&resolved, value)
                        })
                    {
                        AsyncLocalStorage::None
                    } else if ((!*mutable
                        || async_frame_ownable_shape(transparent_codegen_type(&resolved)))
                        && value.as_ref().is_some_and(|value| {
                            self.async_owned_local_expression(&resolved, value)
                        }))
                        || (async_frame_ownable_shape(transparent_codegen_type(&resolved))
                            && self.async_owned_value_supported(&resolved))
                    {
                        AsyncLocalStorage::OwnedValue
                    } else {
                        AsyncLocalStorage::None
                    };
                    let supported_string = static_string
                        || matches!(
                            local_storage,
                            AsyncLocalStorage::OwnedString | AsyncLocalStorage::TrackedString
                        );
                    let supported_array = matches!(
                        local_storage,
                        AsyncLocalStorage::CopyArray
                            | AsyncLocalStorage::TrackedCopyArray
                            | AsyncLocalStorage::StaticStringArray
                            | AsyncLocalStorage::OwnedStringArray
                            | AsyncLocalStorage::TrackedStringArray
                    );
                    let supported_object = matches!(
                        local_storage,
                        AsyncLocalStorage::StaticObject | AsyncLocalStorage::OwnedValue
                    ) || *mutable
                        && value.as_ref().is_some_and(|value| {
                            self.async_copy_object_expression(&resolved, value)
                        });
                    if !resolved.is_copy()
                        && !borrowed_local
                        && !promise_handle
                        && !channel_endpoint
                        && !supported_string
                        && !supported_array
                        && !supported_object
                    {
                        return Err(format!(
                            "error: async frame storage for non-Copy local `{name}` of type `{}` is not implemented yet",
                            resolved
                        ));
                    }
                    if matches!(local_storage, AsyncLocalStorage::TrackedString)
                        && value.as_ref().is_some_and(|value| {
                            !matches!(value.kind(), ExprKind::StrLit(_))
                                && !self.async_owned_string_expression(value)
                        })
                    {
                        return Err(format!(
                            "error: mutable async string local `{name}` requires an initializer with known ownership"
                        ));
                    }
                    if let Some((_, existing, _)) = frame_locals
                        .iter()
                        .find(|(local_name, _, _)| local_name == name)
                    {
                        if existing != &resolved {
                            return Err(format!(
                                "error: async frame locals named `{name}` have incompatible shadowed types `{existing}` and `{resolved}`"
                            ));
                        }
                    } else {
                        frame_locals.push((name.clone(), resolved, local_storage));
                    }
                }
                if let StmtKind::ArrayDestructure {
                    bindings, value, ..
                } = stmt.kind()
                {
                    // `let [tx, rx] = channel<T>();` needs the same real frame
                    // slot a plain `VarDecl` gets above, otherwise the plain
                    // stack `alloca` this destructure emits (`statements.rs`)
                    // does not dominate a later use reached across a suspend
                    // point, an LLVM verifier error. Only `Sender`/`Receiver`
                    // (and any `Copy` element) are supported for now, matching
                    // the scope of Fase 5.
                    if let Some(Type::Tuple(elements)) = self
                        .expr_type_hint(value)
                        .map(|ty| self.resolve_type(&ty))
                        .map(|ty| transparent_codegen_type(&ty).clone())
                    {
                        for (binding, element_ty) in bindings.iter().zip(elements.iter()) {
                            let resolved = self.resolve_type(element_ty);
                            let channel_endpoint = matches!(
                                transparent_codegen_type(&resolved),
                                Type::Apply { name, args }
                                    if matches!(name.as_str(), "Sender" | "Receiver") && args.len() == 1
                            );
                            if !resolved.is_copy() && !channel_endpoint {
                                return Err(format!(
                                    "error: async frame storage for tuple-destructured local `{}` of type `{resolved}` is not implemented yet",
                                    binding.name
                                ));
                            }
                            if !frame_locals
                                .iter()
                                .any(|(local_name, _, _)| local_name == &binding.name)
                            {
                                // `Sender`/`Receiver` own a refcounted runtime
                                // handle that must be released exactly once
                                // when the async task's frame is torn down,
                                // unlike `Promise`/`JoinHandle`'s consumed-
                                // once bypass, so this needs the same
                                // `OwnedValue` storage (and its "initialized"
                                // tracking bit) a plain owned `VarDecl` local
                                // gets, not `None`.
                                let storage = if channel_endpoint {
                                    AsyncLocalStorage::OwnedValue
                                } else {
                                    AsyncLocalStorage::None
                                };
                                frame_locals.push((binding.name.clone(), resolved, storage));
                            }
                        }
                    }
                }
                if let StmtKind::For { init, .. } = stmt.kind() {
                    if let StmtKind::VarDecl {
                        name, ty, value, ..
                    } = init.kind()
                    {
                        let resolved = self.resolve_binding_type(ty, value.as_ref())?;
                        if !resolved.is_copy() {
                            return Err(format!(
                                "error: async for initializer `{name}` of type `{resolved}` requires owned frame storage"
                            ));
                        }
                        if !frame_locals
                            .iter()
                            .any(|(local_name, _, _)| local_name == name)
                        {
                            frame_locals.push((name.clone(), resolved, AsyncLocalStorage::None));
                        }
                    }
                }
                if let StmtKind::ForOf { name, iterable, .. } = stmt.kind() {
                    let element_type = self
                        .expr_type_hint(iterable)
                        .or_else(|| {
                            let ExprKind::Ident(iterable_name) = iterable.kind() else {
                                return None;
                            };
                            frame_locals
                                .iter()
                                .find(|(local_name, _, _)| local_name == iterable_name)
                                .map(|(_, ty, _)| ty.clone())
                        })
                        .and_then(|ty| match transparent_codegen_type(&ty) {
                            Type::Array(element) if element.is_copy() => {
                                Some(self.resolve_type(element))
                            }
                            _ => None,
                        })
                        .ok_or_else(|| {
                            format!(
                                "error: async for...of binding `{name}` requires a Copy array element"
                            )
                        })?;
                    if !frame_locals
                        .iter()
                        .any(|(local_name, _, _)| local_name == name)
                    {
                        frame_locals.push((name.clone(), element_type, AsyncLocalStorage::None));
                    }
                }
            }
        }
        for site in &await_sites {
            if let AsyncAwaitKind::FinallyCompletion {
                mode_storage,
                throw_storage,
                return_storage,
                first_in_finally: true,
                ..
            } = &site.kind
            {
                frame_locals.push((mode_storage.clone(), Type::I32, AsyncLocalStorage::None));
                frame_locals.push((throw_storage.clone(), Type::Str, AsyncLocalStorage::None));
                if let Some(return_storage) = return_storage {
                    frame_locals.push((
                        return_storage.clone(),
                        payload_type.clone(),
                        if payload_type.is_copy() {
                            AsyncLocalStorage::None
                        } else {
                            AsyncLocalStorage::OwnedValue
                        },
                    ));
                }
            }
            if let AsyncAwaitKind::SwitchCaseExpression {
                subject_storage,
                subject_type,
                ..
            } = &site.kind
            {
                let resolved = self.resolve_type(subject_type);
                if !resolved.is_copy() && !self.async_owned_value_supported(&resolved) {
                    return Err(format!(
                        "error: async switch subject of type `{resolved}` cannot be preserved across a suspending case expression"
                    ));
                }
                if !frame_locals
                    .iter()
                    .any(|(name, _, _)| name == subject_storage)
                {
                    frame_locals.push((
                        subject_storage.clone(),
                        resolved.clone(),
                        if resolved.is_copy() {
                            AsyncLocalStorage::None
                        } else {
                            AsyncLocalStorage::OwnedValue
                        },
                    ));
                }
            }
        }
        for group in &catch_await_groups {
            let catch_type = self.resolve_type(&group.catch_type);
            let binds_error = matches!(&catch_type, Type::Named(name) if name == "Error");
            frame_locals.push((
                group.storage_name.clone(),
                catch_type,
                AsyncLocalStorage::OwnedValue,
            ));
            // A handler that suspends reads the kept subtype on a later poll
            // call, so it lives in the frame and the frame releases it.
            if binds_error {
                frame_locals.push((
                    Self::kept_error_tag_local(&group.storage_name),
                    Type::I64,
                    AsyncLocalStorage::None,
                ));
                for name in self.kept_error_subtype_names() {
                    frame_locals.push((
                        Self::kept_error_subtype_local(&group.storage_name, &name),
                        Type::Named(name),
                        AsyncLocalStorage::OwnedValue,
                    ));
                }
            }
        }
        for group in &finally_await_groups {
            frame_locals.push((
                group.mode_storage.clone(),
                Type::I32,
                AsyncLocalStorage::None,
            ));
            frame_locals.push((
                group.failure_storage.clone(),
                Type::Apply {
                    name: "Promise".to_string(),
                    args: vec![Type::Void],
                },
                AsyncLocalStorage::None,
            ));
            if let Some(completion) = &group.completion {
                frame_locals.push((
                    completion.mode_storage.clone(),
                    Type::I32,
                    AsyncLocalStorage::None,
                ));
                frame_locals.push((
                    completion.throw_storage.clone(),
                    Type::Str,
                    AsyncLocalStorage::OwnedValue,
                ));
                if !matches!(transparent_codegen_type(&payload_type), Type::Void) {
                    frame_locals.push((
                        completion.return_storage.clone(),
                        payload_type.clone(),
                        if payload_type.is_copy() {
                            AsyncLocalStorage::None
                        } else {
                            AsyncLocalStorage::OwnedValue
                        },
                    ));
                }
            }
        }
        let mut expression_temporaries = Vec::new();
        for site in &await_sites {
            let (span, ty, prefixes) = match &site.kind {
                AsyncAwaitKind::Expression {
                    span, ty, prefixes, ..
                } => (span, ty, prefixes),
                AsyncAwaitKind::SwitchCaseExpression {
                    span,
                    payload_type,
                    prefixes,
                    ..
                } => (span, payload_type, prefixes),
                _ => continue,
            };
            for (expression, prefix_type) in prefixes {
                if !expression_temporaries
                    .iter()
                    .any(|(existing, _)| existing == &expression.span)
                {
                    expression_temporaries.push((expression.span, prefix_type.clone()));
                }
            }
            if !expression_temporaries
                .iter()
                .any(|(existing, _)| existing == span)
            {
                expression_temporaries.push((*span, ty.clone()));
            }
        }
        let mut for_of_awaits = Vec::new();
        for site in &await_sites {
            if let Some(contexts) = control_flow_contexts(site) {
                for (depth, _) in contexts
                    .iter()
                    .enumerate()
                    .filter(|(_, context)| matches!(context, AsyncControlContext::ForOf { .. }))
                {
                    let key = AsyncForOfSlotKey::RecursiveControl(site.outer_index, depth);
                    if !for_of_awaits.contains(&key) {
                        for_of_awaits.push(key);
                    }
                }
                continue;
            }
            let key = match &site.kind {
                AsyncAwaitKind::ForOfBody { .. } => {
                    Some(AsyncForOfSlotKey::Statement(site.outer_index))
                }
                AsyncAwaitKind::IfBranch {
                    control_context: Some(AsyncControlContext::ForOf { .. }),
                    ..
                } => Some(AsyncForOfSlotKey::Statement(site.outer_index)),
                AsyncAwaitKind::SwitchSubject { context, .. }
                | AsyncAwaitKind::SwitchCaseExpression { context, .. }
                | AsyncAwaitKind::Switch { context, .. } => context
                    .as_ref()
                    .filter(|context| matches!(context, AsyncSwitchContext::ForOf { .. }))
                    .map(|_| AsyncForOfSlotKey::SwitchContext(site.outer_index)),
                _ => None,
            };
            if let Some(key) = key {
                if !for_of_awaits.contains(&key) {
                    for_of_awaits.push(key);
                }
            }
            if let AsyncAwaitKind::Switch {
                await_clause,
                entry_guard: Some(guard),
                ..
            } = &site.kind
            {
                if guard.for_of.is_some() {
                    let key = AsyncForOfSlotKey::SwitchClause(site.outer_index, *await_clause);
                    if !for_of_awaits.contains(&key) {
                        for_of_awaits.push(key);
                    }
                }
            }
        }
        self.async_prescan_types = previous_prescan;
        // A local that owns something needs the teardown a frame provides, even
        // in a function that never actually suspends. Without this clause an
        // `async` function with no `await` got no frame, so no drop glue was
        // emitted and `tyrus_async_task_new` was handed a null one, every
        // owned local it declared leaked, with nothing anywhere to release it.
        // `const [tx, rx] = channel<T>(1);` in an `async main` with no
        // suspension leaked the sender, the receiver and tokio's own buffer;
        // adding a single `await` to the same program freed all three, which is
        // what located this.
        let owns_frame_local = frame_locals
            .iter()
            .any(|(_, _, storage)| !matches!(storage, AsyncLocalStorage::None));
        let frame_type = (!await_sites.is_empty()
            || !catch_await_groups.is_empty()
            || !finally_await_groups.is_empty()
            || !frame_params.is_empty()
            || owns_frame_local)
            .then(|| {
                let mut fields: Vec<BasicTypeEnum<'ctx>> =
                    vec![self.context.i32_type().into(), pointer.into()];
                fields.extend(
                    frame_params
                        .iter()
                        .map(|parameter| self.llvm_type(&parameter.ty)),
                );
                fields.extend(frame_locals.iter().map(|(_, ty, _)| self.llvm_type(ty)));
                fields.extend(
                    expression_temporaries
                        .iter()
                        .map(|(_, ty)| self.llvm_type(ty)),
                );
                for _ in &for_of_awaits {
                    fields.push(pointer.into());
                    fields.push(self.context.i64_type().into());
                    fields.push(self.context.i64_type().into());
                }
                fields.extend(
                    frame_locals
                        .iter()
                        .filter(|(_, _, storage)| {
                            matches!(storage, AsyncLocalStorage::TrackedString)
                        })
                        .map(|_| BasicTypeEnum::IntType(self.context.bool_type())),
                );
                fields.extend(
                    frame_locals
                        .iter()
                        .filter(|(_, _, storage)| {
                            matches!(storage, AsyncLocalStorage::TrackedStringArray)
                        })
                        .map(|_| BasicTypeEnum::IntType(self.context.i8_type())),
                );
                fields.extend(
                    frame_locals
                        .iter()
                        .filter(|(_, _, storage)| matches!(storage, AsyncLocalStorage::OwnedValue))
                        .map(|_| BasicTypeEnum::IntType(self.context.bool_type())),
                );
                self.context.struct_type(&fields, false)
            });
        if let Some(frame_type) = frame_type {
            let frame = poll.get_nth_param(0).unwrap().into_pointer_value();
            for (index, parameter) in frame_params.iter().enumerate() {
                let slot = self
                    .builder
                    .build_struct_gep(
                        frame_type,
                        frame,
                        (index + 2) as u32,
                        &format!("async.frame.param.{}", parameter.storage_name),
                    )
                    .unwrap();
                self.bind_async_frame_parameter(parameter, slot)?;
            }
            let mut frame_slots = HashMap::new();
            for (index, (local_name, local_type, _)) in frame_locals.iter().enumerate() {
                let slot = self
                    .builder
                    .build_struct_gep(
                        frame_type,
                        frame,
                        (index + frame_params.len() + 2) as u32,
                        &format!("async.frame.local.{local_name}"),
                    )
                    .unwrap();
                frame_slots.insert(local_name.clone(), (slot, local_type.clone()));
            }
            self.async_frame_slots.push(frame_slots);
            let async_expression_slots = expression_temporaries
                .iter()
                .enumerate()
                .map(|(index, (span, _))| {
                    let slot = self
                        .builder
                        .build_struct_gep(
                            frame_type,
                            frame,
                            (index + frame_params.len() + frame_locals.len() + 2) as u32,
                            "async.frame.await.value",
                        )
                        .unwrap();
                    (*span, slot)
                })
                .collect::<HashMap<_, _>>();
            let for_of_slot_base =
                frame_params.len() + frame_locals.len() + expression_temporaries.len() + 2;
            let async_for_of_slots = for_of_awaits
                .iter()
                .enumerate()
                .map(|(offset, slot_key)| {
                    let field = for_of_slot_base + offset * 3;
                    let data = self
                        .builder
                        .build_struct_gep(frame_type, frame, field as u32, "async.for_of.data")
                        .unwrap();
                    let length = self
                        .builder
                        .build_struct_gep(
                            frame_type,
                            frame,
                            (field + 1) as u32,
                            "async.for_of.length",
                        )
                        .unwrap();
                    let index = self
                        .builder
                        .build_struct_gep(
                            frame_type,
                            frame,
                            (field + 2) as u32,
                            "async.for_of.index",
                        )
                        .unwrap();
                    (*slot_key, (data, length, index))
                })
                .collect::<HashMap<_, _>>();
            let mut string_ownership = HashMap::new();
            let mut ownership_index = frame_params.len()
                + frame_locals.len()
                + expression_temporaries.len()
                + for_of_awaits.len() * 3
                + 2;
            for (local_name, _, storage) in &frame_locals {
                if !matches!(storage, AsyncLocalStorage::TrackedString) {
                    continue;
                }
                let slot = self
                    .builder
                    .build_struct_gep(
                        frame_type,
                        frame,
                        ownership_index as u32,
                        &format!("async.frame.local.{local_name}.owned"),
                    )
                    .unwrap();
                string_ownership.insert(local_name.clone(), slot);
                ownership_index += 1;
            }
            self.async_frame_string_ownership.push(string_ownership);
            let mut string_array_ownership = HashMap::new();
            for (local_name, _, storage) in &frame_locals {
                if !matches!(storage, AsyncLocalStorage::TrackedStringArray) {
                    continue;
                }
                let slot = self
                    .builder
                    .build_struct_gep(
                        frame_type,
                        frame,
                        ownership_index as u32,
                        &format!("async.frame.local.{local_name}.array.ownership"),
                    )
                    .unwrap();
                string_array_ownership.insert(local_name.clone(), slot);
                ownership_index += 1;
            }
            self.async_frame_string_array_ownership
                .push(string_array_ownership);
            let mut owned_initialization = HashMap::new();
            for (local_name, _, storage) in &frame_locals {
                if !matches!(storage, AsyncLocalStorage::OwnedValue) {
                    continue;
                }
                let slot = self
                    .builder
                    .build_struct_gep(
                        frame_type,
                        frame,
                        ownership_index as u32,
                        &format!("async.frame.local.{local_name}.initialized"),
                    )
                    .unwrap();
                owned_initialization.insert(local_name.clone(), slot);
                ownership_index += 1;
            }
            self.async_frame_owned_initialization
                .push(owned_initialization);
            self.async_frame_tracked_copy_arrays.push(
                frame_locals
                    .iter()
                    .filter(|(_, _, storage)| {
                        matches!(storage, AsyncLocalStorage::TrackedCopyArray)
                    })
                    .map(|(name, _, _)| name.clone())
                    .collect(),
            );
            self.async_frame_owned_values.push(
                frame_locals
                    .iter()
                    .filter(|(_, _, storage)| matches!(storage, AsyncLocalStorage::OwnedValue))
                    .map(|(name, _, _)| name.clone())
                    .collect(),
            );
            self.async_frame_local_storage.push(
                frame_locals
                    .iter()
                    .map(|(name, _, storage)| (name.clone(), *storage))
                    .collect(),
            );
            let state_pointer = self
                .builder
                .build_struct_gep(frame_type, frame, 0, "async.frame.state")
                .unwrap();
            let state = self
                .builder
                .build_load(
                    self.context.i32_type(),
                    state_pointer,
                    "async.frame.state.load",
                )
                .unwrap()
                .into_int_value();
            let segments: Vec<_> = (0..=await_sites.len())
                .map(|index| {
                    self.context
                        .append_basic_block(poll, &format!("async.state.{index}"))
                })
                .collect();
            let mut catch_resume_blocks = Vec::new();
            for group in &catch_await_groups {
                for index in 0..group.sites.len() {
                    catch_resume_blocks.push(self.context.append_basic_block(
                        poll,
                        &format!("async.catch.{}.state.{index}", group.outer_index),
                    ));
                }
            }
            let mut finally_resume_blocks = Vec::new();
            for group in &finally_await_groups {
                for index in 0..group.sites.len() {
                    finally_resume_blocks.push(self.context.append_basic_block(
                        poll,
                        &format!("async.finally.{}.state.{index}", group.outer_index),
                    ));
                }
            }
            let resumable_count =
                await_sites.len() + catch_resume_blocks.len() + finally_resume_blocks.len();
            let outward_routes = self.assign_async_throw_outward_states(poll, resumable_count + 1);
            let outward_blocks = outward_routes
                .iter()
                .map(|_| self.context.append_basic_block(poll, "async.throw.outward"))
                .collect::<Vec<_>>();
            let dispatch_count = resumable_count + outward_routes.len();
            if dispatch_count == 0 {
                self.builder
                    .build_unconditional_branch(segments[0])
                    .unwrap();
            }
            for next_state in 1..=dispatch_count {
                let matches_state = self
                    .builder
                    .build_int_compare(
                        inkwell::IntPredicate::EQ,
                        state,
                        self.context.i32_type().const_int(next_state as u64, false),
                        &format!("async.is_state.{next_state}"),
                    )
                    .unwrap();
                let destination = if next_state <= await_sites.len() {
                    segments[next_state]
                } else if next_state <= await_sites.len() + catch_resume_blocks.len() {
                    catch_resume_blocks[next_state - await_sites.len() - 1]
                } else if next_state <= resumable_count {
                    finally_resume_blocks
                        [next_state - await_sites.len() - catch_resume_blocks.len() - 1]
                } else {
                    outward_blocks[next_state - resumable_count - 1]
                };
                let fallback = if next_state == dispatch_count {
                    segments[0]
                } else {
                    self.context
                        .append_basic_block(poll, &format!("async.dispatch.{next_state}"))
                };
                self.builder
                    .build_conditional_branch(matches_state, destination, fallback)
                    .unwrap();
                if next_state != dispatch_count {
                    self.builder.position_at_end(fallback);
                }
            }

            let mut blocks = AsyncBlockRegistry::default();
            for (site_index, site) in await_sites.iter().enumerate() {
                let guarded = match &site.kind {
                    AsyncAwaitKind::WhileCondition {
                        condition: Some(condition),
                        ..
                    }
                    | AsyncAwaitKind::DoWhileCondition {
                        condition: Some(condition),
                        ..
                    }
                    | AsyncAwaitKind::ForCondition {
                        condition: Some(condition),
                        ..
                    } => condition.guard.is_some(),
                    _ => false,
                };
                if guarded {
                    blocks.expression_guard_blocks.insert(
                        site_index,
                        self.context
                            .append_basic_block(poll, "async.loop.guard.after"),
                    );
                }
            }
            for (segment_index, segment) in segments.iter().enumerate() {
                self.builder.position_at_end(*segment);
                if segment_index == 0 {
                    let collects_parameter_issues =
                        params.iter().any(|param| !param.decorators.is_empty());
                    if collects_parameter_issues {
                        self.emit_validation_issues_begin();
                    }
                    for param in params {
                        let ParamPattern::Name(param_name) = &param.pattern else {
                            continue;
                        };
                        if param.decorators.is_empty() {
                            continue;
                        }
                        let (slot, storage_type) = self.load_var(param_name).ok_or_else(|| {
                            format!("internal: async parameter `{param_name}` is missing")
                        })?;
                        let value = self
                            .builder
                            .build_load(self.llvm_type(&storage_type), slot, param_name)
                            .unwrap();
                        self.emit_parameter_validator_call(
                            name,
                            param_name,
                            value,
                            &storage_type,
                            &param.decorators,
                        )?;
                    }
                    if collects_parameter_issues {
                        self.emit_validation_issues_finish();
                    }
                }
                if segment_index > 0
                    && matches!(
                        self.emit_async_resume_segment(
                            segment_index,
                            &await_sites,
                            &catch_await_groups,
                            &finally_await_groups,
                            &catch_resume_blocks,
                            &mut blocks,
                            poll,
                            frame_type,
                            frame,
                            state_pointer,
                            async_result,
                            &payload_type,
                            &async_expression_slots,
                            &async_for_of_slots,
                        )?,
                        AsyncSegmentFlow::SkipRest
                    )
                {
                    continue;
                }

                self.emit_async_segment_body(
                    segment_index,
                    body,
                    &await_sites,
                    &catch_await_groups,
                    &finally_await_groups,
                    &mut blocks,
                    poll,
                    frame_type,
                    frame,
                    state_pointer,
                    &async_expression_slots,
                    &async_for_of_slots,
                )?;
            }
            if (!catch_await_groups.is_empty() || !finally_await_groups.is_empty())
                && !self.current_block_terminated()
            {
                self.emit_owned_closure_cleanups(None)?;
                if matches!(payload_type, Type::Void) {
                    self.emit_async_void_ready(async_result);
                } else {
                    self.builder.build_unreachable().unwrap();
                }
            }
            self.emit_async_catch_resume(
                &await_sites,
                &catch_await_groups,
                &finally_await_groups,
                &catch_resume_blocks,
                &blocks,
                poll,
                frame_type,
                frame,
                state_pointer,
                async_result,
            )?;
            self.emit_async_finally_resume(
                &await_sites,
                &catch_await_groups,
                &finally_await_groups,
                &catch_resume_blocks,
                &finally_resume_blocks,
                &blocks,
                poll,
                frame_type,
                frame,
                state_pointer,
                async_result,
            )?;
            self.emit_async_throw_outward_routes(
                &outward_routes,
                &outward_blocks,
                &await_sites,
                &catch_await_groups,
                &finally_await_groups,
                &blocks,
                poll,
                frame_type,
                frame,
                state_pointer,
                async_result,
            )?;
        } else {
            self.async_frame_slots.push(HashMap::new());
            self.async_frame_string_ownership.push(HashMap::new());
            self.async_frame_tracked_copy_arrays.push(HashSet::new());
            self.async_frame_string_array_ownership.push(HashMap::new());
            self.async_frame_owned_values.push(HashSet::new());
            self.async_frame_owned_initialization.push(HashMap::new());
            self.async_frame_local_storage.push(HashMap::new());
            for stmt in body {
                self.emit_stmt(stmt, poll)?;
            }
        }
        if !self.current_block_terminated() {
            self.emit_owned_closure_cleanups(None)?;
            if matches!(payload_type, Type::Void) {
                self.emit_async_void_ready(async_result);
            } else {
                self.builder.build_unreachable().unwrap();
            }
        }
        self.async_frame_slots.pop();
        self.async_frame_string_ownership.pop();
        self.async_frame_tracked_copy_arrays.pop();
        self.async_frame_string_array_ownership.pop();
        self.async_frame_owned_values.pop();
        self.async_frame_owned_initialization.pop();
        self.async_frame_local_storage.pop();
        self.async_results.pop();
        self.async_await_values.pop();
        self.return_types.pop();
        self.pop_throw_frame();
        self.pop_scope();
        let guarded = guards_throws
            .then(|| self.end_async_throw_regions())
            .flatten();
        let task_poll = match (guarded, frame_type) {
            (Some(guarded), Some(frame_type)) => {
                self.emit_async_guarded_poll(name, poll, frame_type, &guarded)?
            }
            _ => poll,
        };

        let function = *self
            .fns
            .get(name)
            .ok_or_else(|| format!("internal: async function `{name}` was not forward-declared"))?;
        // An `async main` still has the top-level declarations emitted into it
        // before its body. Appending a fresh entry block would orphan them:
        // they would sit in `main` with nothing to carry them into the driver
        // below and no terminator of their own, which is invalid IR. Carry on
        // from where they left off.
        let entry = self
            .main_continuation(function)
            .filter(|_| name == "main")
            .filter(|block| block.get_terminator().is_none())
            .unwrap_or_else(|| self.context.append_basic_block(function, "entry"));
        self.builder.position_at_end(entry);
        if name == "main" {
            self.emit_env_startup()?;
        }
        let pending = self.declare_libc_fn("tyrus_promise_pending", &[], Some(pointer.into()));
        let promise = self
            .builder
            .build_call(pending, &[], "async.main.promise")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        let task_new = self.declare_libc_fn(
            "tyrus_async_task_new",
            &[
                pointer.into(),
                pointer.into(),
                pointer.into(),
                pointer.into(),
            ],
            Some(pointer.into()),
        );
        let frame = if let Some(frame_type) = frame_type {
            let (calloc, nmemb, size) = self.declare_calloc(
                self.context.i64_type().const_int(1, false),
                frame_type.size_of().unwrap(),
            );
            let frame = self
                .builder
                .build_call(calloc, &[nmemb.into(), size.into()], "async.frame")
                .unwrap()
                .try_as_basic_value()
                .basic()
                .unwrap()
                .into_pointer_value();
            let state_pointer = self
                .builder
                .build_struct_gep(frame_type, frame, 0, "async.frame.state")
                .unwrap();
            self.builder
                .build_store(state_pointer, self.context.i32_type().const_zero())
                .unwrap();
            for (index, parameter) in frame_params.iter().enumerate() {
                let slot = self
                    .builder
                    .build_struct_gep(
                        frame_type,
                        frame,
                        (index + 2) as u32,
                        "async.frame.param.store",
                    )
                    .unwrap();
                let value = function.get_nth_param(index as u32).unwrap();
                self.store_async_frame_parameter(function, parameter, slot, value)?;
            }
            frame
        } else {
            pointer.const_null()
        };
        let drop_frame = if let Some(frame_type) = frame_type {
            let wrapper_block = self.builder.get_insert_block().unwrap();
            let drop = self.emit_async_frame_drop(
                name,
                frame_type,
                &frame_params,
                &frame_locals,
                &expression_temporaries,
                for_of_awaits.len() * 3,
            );
            self.builder.position_at_end(wrapper_block);
            drop.as_global_value().as_pointer_value()
        } else {
            pointer.const_null()
        };
        let task = self
            .builder
            .build_call(
                task_new,
                &[
                    task_poll.as_global_value().as_pointer_value().into(),
                    drop_frame.into(),
                    frame.into(),
                    promise.into(),
                ],
                "async.main.task",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        let schedule = self.declare_libc_fn("tyrus_async_task_schedule", &[pointer.into()], None);
        self.builder
            .build_call(schedule, &[task.into()], "")
            .unwrap();
        let block_on = self.declare_libc_fn(
            "tyrus_async_block_on",
            &[pointer.into()],
            Some(self.context.i32_type().into()),
        );
        let task_free = self.declare_libc_fn("tyrus_async_task_free", &[pointer.into()], None);
        self.builder
            .build_call(task_free, &[task.into()], "")
            .unwrap();
        if name == "main" {
            let status = self
                .builder
                .build_call(block_on, &[promise.into()], "async.main.status")
                .unwrap()
                .try_as_basic_value()
                .basic()
                .unwrap();
            let promise_free = self.declare_libc_fn("tyrus_promise_free", &[pointer.into()], None);
            self.builder
                .build_call(promise_free, &[promise.into()], "")
                .unwrap();
            self.emit_runtime_shutdown();
            self.builder.build_return(Some(&status)).unwrap();
        } else {
            self.builder.build_return(Some(&promise)).unwrap();
        }
        Ok(())
    }

    pub(crate) fn emit_async_void_ready(&mut self, result: PointerValue<'ctx>) {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let fulfill = self.declare_libc_fn(
            "tyrus_promise_fulfill",
            &[pointer.into(), pointer.into(), pointer.into()],
            Some(self.context.i32_type().into()),
        );
        self.builder
            .build_call(
                fulfill,
                &[
                    result.into(),
                    pointer.const_null().into(),
                    pointer.const_null().into(),
                ],
                "async.fulfill.void",
            )
            .unwrap();
        self.builder
            .build_return(Some(&self.context.i32_type().const_int(1, false)))
            .unwrap();
    }

    pub(crate) fn emit_async_value_ready(
        &mut self,
        result: PointerValue<'ctx>,
        value: BasicValueEnum<'ctx>,
        value_type: &Type,
        source: &Expr,
    ) {
        self.emit_async_value_ready_with_ownership(result, value, value_type, Some(source));
    }

    pub(crate) fn emit_async_transferred_value_ready(
        &mut self,
        result: PointerValue<'ctx>,
        value: BasicValueEnum<'ctx>,
        value_type: &Type,
    ) {
        self.emit_async_value_ready_with_ownership(result, value, value_type, None);
    }

    /// Fulfils a `Promise<T?>` with an empty optional. A bare `return;` in such a
    /// function means "no value", which is an optional holding null, not a void
    /// payload. Fulfilling with a null payload box instead would leave the awaiting
    /// side dereferencing null when it reads the value out of the box.
    pub(crate) fn emit_async_empty_optional_ready(
        &mut self,
        result: PointerValue<'ctx>,
        payload_type: &Type,
    ) {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        self.emit_async_value_ready_with_ownership(
            result,
            pointer.const_null().into(),
            payload_type,
            None,
        );
    }

    pub(super) fn emit_async_value_ready_with_ownership(
        &mut self,
        result: PointerValue<'ctx>,
        value: BasicValueEnum<'ctx>,
        value_type: &Type,
        source: Option<&Expr>,
    ) {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let payload = self
            .heap_alloc(self.llvm_type(value_type), "async.payload")
            .unwrap();
        if let Some(source) = source {
            self.emit_async_clone_value_into(payload, value, value_type)
                .unwrap();
            self.emit_async_cleanup_source_expression(value, value_type, source)
                .unwrap();
        } else {
            self.builder.build_store(payload, value).unwrap();
        }
        let drop_symbol = match transparent_codegen_type(value_type) {
            Type::Str => "tyrus_drop_async_string",
            Type::Array(element) if element.is_copy() => "tyrus_drop_async_copy_array",
            Type::Array(element) if matches!(transparent_codegen_type(element), Type::Str) => {
                "tyrus_drop_async_string_array"
            }
            Type::Array(_) | Type::Optional(_) | Type::Named(_) | Type::Object(_) => {
                let drop_payload = self.emit_async_object_payload_drop(value_type).unwrap();
                // `_owned`, not the plain `tyrus_promise_fulfill`: a task
                // cancelled at the exact moment it settles (`race`/`timeout`
                // cancelling the loser right as it finishes, confirmed with
                // valgrind) makes `fulfill` a no-op, the promise is no
                // longer `Pending`, and the box built just above it would
                // otherwise never be freed. `_owned` frees it itself whenever
                // the transition does not go through.
                let fulfill = self.declare_libc_fn(
                    "tyrus_promise_fulfill_owned",
                    &[pointer.into(), pointer.into(), pointer.into()],
                    Some(self.context.i32_type().into()),
                );
                self.builder
                    .build_call(
                        fulfill,
                        &[
                            result.into(),
                            payload.into(),
                            drop_payload.as_global_value().as_pointer_value().into(),
                        ],
                        "async.fulfill.value",
                    )
                    .unwrap();
                self.builder
                    .build_return(Some(&self.context.i32_type().const_int(1, false)))
                    .unwrap();
                return;
            }
            _ => "tyrus_drop_async_box",
        };
        let drop_payload = self.declare_libc_fn(drop_symbol, &[pointer.into()], None);
        let fulfill = self.declare_libc_fn(
            "tyrus_promise_fulfill_owned",
            &[pointer.into(), pointer.into(), pointer.into()],
            Some(self.context.i32_type().into()),
        );
        self.builder
            .build_call(
                fulfill,
                &[
                    result.into(),
                    payload.into(),
                    drop_payload.as_global_value().as_pointer_value().into(),
                ],
                "async.fulfill.value",
            )
            .unwrap();
        self.builder
            .build_return(Some(&self.context.i32_type().const_int(1, false)))
            .unwrap();
    }
}
