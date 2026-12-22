use super::*;

impl<'ctx> Codegen<'ctx> {
    pub(in crate::core) fn emit_async_error_binding(
        &mut self,
        dependency: PointerValue<'ctx>,
        binding: &str,
        binding_type: &Type,
        destination: Option<PointerValue<'ctx>>,
    ) -> Result<AsyncErrorCleanup<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let resolved = self.resolve_type(binding_type);
        if matches!(&resolved, Type::Named(name) if name == "AggregateError") {
            let clone = self.declare_libc_fn(
                "tyrus_promise_clone_aggregate_error",
                &[pointer.into()],
                Some(pointer.into()),
            );
            let aggregate = self
                .builder
                .build_call(clone, &[dependency.into()], "async.aggregate.error.clone")
                .unwrap()
                .try_as_basic_value()
                .basic()
                .unwrap()
                .into_pointer_value();
            let value = self
                .builder
                .build_load(
                    self.llvm_type(&resolved),
                    aggregate,
                    "async.aggregate.error",
                )
                .unwrap();
            let slot = destination.unwrap_or_else(|| {
                self.builder
                    .build_alloca(self.llvm_type(&resolved), binding)
                    .unwrap()
            });
            self.builder.build_store(slot, value).unwrap();
            if destination.is_some() {
                self.mark_async_frame_slot_initialized(slot, true);
            }
            self.store_var(binding, slot, resolved);
            return Ok(AsyncErrorCleanup::Aggregate(aggregate));
        }
        if self.catch_binding_reads_thrown_cell(&resolved) {
            return self.emit_async_error_binding_from_cell(
                dependency,
                binding,
                &resolved,
                destination,
            );
        }
        let error_message = self.declare_libc_fn(
            "tyrus_promise_error_message",
            &[pointer.into()],
            Some(self.string_abi_type()),
        );
        let message = self
            .builder
            .build_call(error_message, &[dependency.into()], "async.error.message")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_struct_value();
        let owned_message = self.emit_string_clone(message, "async.error.message.clone")?;
        let structured = self.is_structured_error_binding(&resolved);
        let binds_error = matches!(&resolved, Type::Named(name) if name == "Error");
        let net_code = if structured || binds_error {
            let error_code = self.declare_libc_fn(
                "tyrus_promise_error_code",
                &[pointer.into()],
                Some(self.string_abi_type()),
            );
            let code = self
                .builder
                .build_call(error_code, &[dependency.into()], "async.error.code")
                .unwrap()
                .try_as_basic_value()
                .basic()
                .unwrap()
                .into_struct_value();
            let code = if binds_error {
                let absent = self.string_is_null(code)?;
                self.builder
                    .build_select(
                        absent,
                        self.const_string_abi("ERR_RUNTIME", "async.error.code.default")
                            .into_struct_value(),
                        code,
                        "async.error.code.or.default",
                    )
                    .map_err(|error| error.to_string())?
                    .into_struct_value()
            } else {
                code
            };
            Some(
                self.emit_string_clone(code, "async.error.code.clone")?
                    .into_struct_value(),
            )
        } else {
            None
        };
        let value: BasicValueEnum<'ctx> = match &resolved {
            Type::Named(name) if name == "Error" => {
                let error = self
                    .builder
                    .build_insert_value(
                        self.llvm_type(&resolved).into_struct_type().const_zero(),
                        owned_message,
                        0,
                        "async.error",
                    )
                    .map_err(|error| {
                        format!("error: failed to construct async `Error` binding: {error}")
                    })?;
                let code =
                    net_code.ok_or_else(|| "error: missing async `Error` code".to_string())?;
                self.builder
                    .build_insert_value(error, code, 1, "async.error.code")
                    .map_err(|error| error.to_string())?
                    .into_struct_value()
                    .into()
            }
            Type::Str => owned_message,
            Type::Named(_) if structured => {
                let code =
                    net_code.ok_or_else(|| "error: missing structured error code".to_string())?;
                let error_type = self.llvm_type(&resolved).into_struct_type();
                let error = self
                    .builder
                    .build_insert_value(error_type.const_zero(), code, 0, "async.error.code")
                    .map_err(|error| error.to_string())?;
                self.builder
                    .build_insert_value(error, owned_message, 1, "async.error.message")
                    .map_err(|error| error.to_string())?
                    .into_struct_value()
                    .into()
            }
            _ => {
                return Err(format!(
                    "error: async catch binding `{binding}` must use `Error` until aggregate materialization is available"
                ));
            }
        };
        let slot = destination.unwrap_or_else(|| {
            self.builder
                .build_alloca(self.llvm_type(&resolved), binding)
                .unwrap()
        });
        self.builder.build_store(slot, value).unwrap();
        if destination.is_some() {
            self.mark_async_frame_slot_initialized(slot, true);
        }
        self.store_var(binding, slot, resolved.clone());
        if binds_error
            && let Some(storage) = destination
                .and_then(|slot| self.async_frame_slot_name(slot))
                .and_then(|storage_name| self.frame_error_subtype_storage(&storage_name, binding))
        {
            self.emit_async_keep_error_subtype(dependency, slot, &storage)?;
            self.catch_error_subtypes.push(storage);
        }
        if binds_error
            && destination.is_none()
            && let Some(mut storage) = self.error_subtype_storage(binding, &resolved)?
        {
            storage.scope_depth = self.vars.len();
            self.emit_async_keep_error_subtype(dependency, slot, &storage)?;
            self.catch_error_subtypes.push(storage.clone());
            return Ok(AsyncErrorCleanup::KeptError { slot, storage });
        }
        let owned_message = owned_message.into_struct_value();
        Ok(match net_code {
            Some(code) => AsyncErrorCleanup::NetError {
                code,
                message: owned_message,
            },
            None => AsyncErrorCleanup::Message(owned_message),
        })
    }

    pub(in crate::core) fn emit_async_keep_error_subtype(
        &mut self,
        dependency: PointerValue<'ctx>,
        error_slot: PointerValue<'ctx>,
        storage: &ErrorSubtypeStorage<'ctx>,
    ) -> Result<(), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let i64_type = self.context.i64_type();
        let function = self
            .builder
            .get_insert_block()
            .and_then(inkwell::basic_block::BasicBlock::get_parent)
            .ok_or("internal: async catch outside a function")?;
        let thrown_tag = self.declare_libc_fn(
            "tyrus_promise_error_thrown_tag",
            &[pointer.into()],
            Some(i64_type.into()),
        );
        let tag = self
            .builder
            .build_call(thrown_tag, &[dependency.into()], "async.catch.kept.tag")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();
        let thrown_data = self.declare_libc_fn(
            "tyrus_promise_error_thrown_data",
            &[pointer.into()],
            Some(pointer.into()),
        );
        let data = self
            .builder
            .build_call(thrown_data, &[dependency.into()], "async.catch.kept.data")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        self.builder
            .build_store(storage.tag_slot, i64_type.const_zero())
            .unwrap();
        for (name, slot) in storage.slots.clone() {
            if let Some(local) = self.async_frame_slot_name(slot) {
                self.clear_async_frame_local_before_store(
                    function,
                    &local,
                    slot,
                    &Type::Named(name),
                )?;
                self.mark_async_frame_value_initialized(&local, false);
            }
        }
        let untyped = self
            .builder
            .build_int_compare(
                inkwell::IntPredicate::EQ,
                tag,
                i64_type.const_zero(),
                "async.catch.kept.untyped",
            )
            .unwrap();
        let error_type = Type::Named("Error".to_string());
        let error_struct = self.llvm_type(&error_type).into_struct_type();
        let done = self
            .context
            .append_basic_block(function, "async.catch.kept.done");
        for (name, slot) in storage.slots.clone() {
            let subtype = Type::Named(name.clone());
            let subtype_tag = self.thrown_type_tag(&subtype);
            let thrown = self
                .context
                .append_basic_block(function, "async.catch.kept.thrown");
            let next = self
                .context
                .append_basic_block(function, "async.catch.kept.next");
            let is_subtype = self
                .builder
                .build_int_compare(
                    inkwell::IntPredicate::EQ,
                    tag,
                    i64_type.const_int(subtype_tag, false),
                    "async.catch.kept.is",
                )
                .unwrap();
            self.builder
                .build_conditional_branch(is_subtype, thrown, next)
                .unwrap();
            self.builder.position_at_end(thrown);
            self.builder.build_store(storage.tag_slot, tag).unwrap();
            let value = self
                .builder
                .build_load(self.llvm_type(&subtype), data, "async.catch.kept.value")
                .unwrap();
            self.emit_async_clone_value_into(slot, value, &subtype)?;
            self.mark_async_frame_slot_initialized(slot, true);
            if let Some(code_index) = self.struct_field_index(&subtype, "code") {
                let kept = self
                    .builder
                    .build_load(self.llvm_type(&subtype), slot, "async.catch.kept.whole")
                    .unwrap()
                    .into_struct_value();
                let code = self
                    .builder
                    .build_extract_value(kept, code_index, "async.catch.kept.code")
                    .unwrap()
                    .into_struct_value();
                let code = self
                    .emit_string_clone(code, "async.catch.kept.code.clone")?
                    .into_struct_value();
                let binding_code = self
                    .builder
                    .build_struct_gep(error_struct, error_slot, 1, "async.catch.binding.code")
                    .unwrap();
                let previous = self
                    .builder
                    .build_load(
                        self.string_abi_type(),
                        binding_code,
                        "async.catch.binding.code.old",
                    )
                    .unwrap()
                    .into_struct_value();
                self.emit_string_release(previous)?;
                self.builder.build_store(binding_code, code).unwrap();
            }
            self.builder.build_unconditional_branch(done).unwrap();
            self.builder.position_at_end(next);
            let (Some(prefix), Some(code_index), Some(message_index)) = (
                Self::native_error_code_prefix(&name),
                self.struct_field_index(&subtype, "code"),
                self.struct_field_index(&subtype, "message"),
            ) else {
                continue;
            };
            if !self.is_structured_error_binding(&subtype) {
                continue;
            }
            let binding = self
                .builder
                .build_load(error_struct, error_slot, "async.catch.kept.binding")
                .unwrap()
                .into_struct_value();
            let message = self
                .builder
                .build_extract_value(binding, 0, "async.catch.kept.binding.message")
                .unwrap()
                .into_struct_value();
            let code = self
                .builder
                .build_extract_value(binding, 1, "async.catch.kept.binding.code")
                .unwrap()
                .into_struct_value();
            let has_prefix = self.emit_code_has_prefix(code, &prefix);
            let names_module = self
                .builder
                .build_and(untyped, has_prefix, "async.catch.kept.names_module")
                .unwrap();
            let shaped = self
                .context
                .append_basic_block(function, "async.catch.kept.native");
            let after = self
                .context
                .append_basic_block(function, "async.catch.kept.native.next");
            self.builder
                .build_conditional_branch(names_module, shaped, after)
                .unwrap();
            self.builder.position_at_end(shaped);
            self.builder
                .build_store(storage.tag_slot, i64_type.const_int(subtype_tag, false))
                .unwrap();
            let code = self
                .emit_string_clone(code, "async.catch.kept.native.code")?
                .into_struct_value();
            let message = self
                .emit_string_clone(message, "async.catch.kept.native.message")?
                .into_struct_value();
            let value = self
                .builder
                .build_insert_value(
                    self.llvm_type(&subtype).into_struct_type().const_zero(),
                    code,
                    code_index,
                    "async.catch.kept.native.with_code",
                )
                .map_err(|error| error.to_string())?;
            let value = self
                .builder
                .build_insert_value(
                    value,
                    message,
                    message_index,
                    "async.catch.kept.native.with_message",
                )
                .map_err(|error| error.to_string())?
                .into_struct_value();
            self.builder.build_store(slot, value).unwrap();
            self.mark_async_frame_slot_initialized(slot, true);
            self.builder.build_unconditional_branch(done).unwrap();
            self.builder.position_at_end(after);
        }
        self.builder.build_unconditional_branch(done).unwrap();
        self.builder.position_at_end(done);
        Ok(())
    }

    pub(in crate::core) fn emit_async_error_binding_from_cell(
        &mut self,
        dependency: PointerValue<'ctx>,
        binding: &str,
        resolved: &Type,
        destination: Option<PointerValue<'ctx>>,
    ) -> Result<AsyncErrorCleanup<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let i64_type = self.context.i64_type();
        let function = self
            .builder
            .get_insert_block()
            .and_then(inkwell::basic_block::BasicBlock::get_parent)
            .ok_or("internal: async catch outside a function")?;
        let slot = destination.unwrap_or_else(|| {
            self.builder
                .build_alloca(self.llvm_type(resolved), binding)
                .unwrap()
        });
        let thrown_tag = self.declare_libc_fn(
            "tyrus_promise_error_thrown_tag",
            &[pointer.into()],
            Some(i64_type.into()),
        );
        let tag = self
            .builder
            .build_call(thrown_tag, &[dependency.into()], "async.catch.tag")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();
        let thrown_data = self.declare_libc_fn(
            "tyrus_promise_error_thrown_data",
            &[pointer.into()],
            Some(pointer.into()),
        );
        let data = self
            .builder
            .build_call(thrown_data, &[dependency.into()], "async.catch.data")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        let variants = match resolved {
            Type::Union(variants) => Some(variants.clone()),
            _ => None,
        };
        let candidates = variants.clone().unwrap_or_else(|| vec![resolved.clone()]);
        let done = self
            .context
            .append_basic_block(function, "async.catch.bound");
        for (index, candidate) in candidates.iter().enumerate() {
            let matched = self
                .context
                .append_basic_block(function, "async.catch.thrown");
            let next = self
                .context
                .append_basic_block(function, "async.catch.thrown.next");
            let is_candidate = self
                .builder
                .build_int_compare(
                    inkwell::IntPredicate::EQ,
                    tag,
                    i64_type.const_int(self.thrown_type_tag(candidate), false),
                    "async.catch.is_thrown",
                )
                .unwrap();
            self.builder
                .build_conditional_branch(is_candidate, matched, next)
                .unwrap();
            self.builder.position_at_end(matched);
            let value = self
                .builder
                .build_load(self.llvm_type(candidate), data, "async.catch.thrown.value")
                .unwrap();
            match &variants {
                Some(variants) => {
                    let copy = self
                        .builder
                        .build_alloca(self.llvm_type(candidate), "async.catch.thrown.copy")
                        .unwrap();
                    self.emit_async_clone_value_into(copy, value, candidate)?;
                    let copied = self
                        .builder
                        .build_load(self.llvm_type(candidate), copy, "async.catch.thrown.copied")
                        .unwrap();
                    self.store_union_variant(variants, slot, index as u8, copied)?;
                }
                None => self.emit_async_clone_value_into(slot, value, candidate)?,
            }
            self.builder.build_unconditional_branch(done).unwrap();
            self.builder.position_at_end(next);
        }
        let structured = candidates
            .iter()
            .enumerate()
            .filter(|(_, candidate)| self.is_structured_error_binding(candidate))
            .map(|(index, candidate)| (index, candidate.clone()))
            .collect::<Vec<_>>();
        match structured.first().cloned() {
            Some((default_index, default_candidate)) => {
                let error_message = self.declare_libc_fn(
                    "tyrus_promise_error_message",
                    &[pointer.into()],
                    Some(self.string_abi_type()),
                );
                let message = self
                    .builder
                    .build_call(error_message, &[dependency.into()], "async.catch.message")
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_struct_value();
                let message = self
                    .emit_string_clone(message, "async.catch.message.clone")?
                    .into_struct_value();
                let error_code = self.declare_libc_fn(
                    "tyrus_promise_error_code",
                    &[pointer.into()],
                    Some(self.string_abi_type()),
                );
                let code = self
                    .builder
                    .build_call(error_code, &[dependency.into()], "async.catch.code")
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_struct_value();
                let absent = self.string_is_null(code)?;
                let code = self
                    .builder
                    .build_select(
                        absent,
                        self.const_string_abi("ERR_RUNTIME", "async.catch.code.default")
                            .into_struct_value(),
                        code,
                        "async.catch.code.or.default",
                    )
                    .map_err(|error| error.to_string())?
                    .into_struct_value();
                let code = self
                    .emit_string_clone(code, "async.catch.code.clone")?
                    .into_struct_value();
                let mut choices = Vec::new();
                if structured.len() > 1 {
                    for (index, candidate) in &structured {
                        let Type::Named(name) = candidate else {
                            continue;
                        };
                        if let Some(prefix) = Self::native_error_code_prefix(name) {
                            let has_prefix = self.emit_code_has_prefix(code, &prefix);
                            let chosen = self
                                .context
                                .append_basic_block(function, "async.catch.shaped.named");
                            let next = self
                                .context
                                .append_basic_block(function, "async.catch.shaped.next");
                            self.builder
                                .build_conditional_branch(has_prefix, chosen, next)
                                .unwrap();
                            choices.push((chosen, *index, candidate.clone()));
                            self.builder.position_at_end(next);
                        }
                    }
                }
                let fallback = self
                    .builder
                    .get_insert_block()
                    .ok_or("internal: async catch has no insertion block")?;
                choices.push((fallback, default_index, default_candidate));
                for (block, index, candidate) in choices {
                    self.builder.position_at_end(block);
                    let shaped = self
                        .builder
                        .build_insert_value(
                            self.llvm_type(&candidate).into_struct_type().const_zero(),
                            code,
                            0,
                            "async.catch.shaped.code",
                        )
                        .map_err(|error| error.to_string())?;
                    let shaped = self
                        .builder
                        .build_insert_value(shaped, message, 1, "async.catch.shaped.message")
                        .map_err(|error| error.to_string())?
                        .into_struct_value();
                    match &variants {
                        Some(variants) => {
                            self.store_union_variant(variants, slot, index as u8, shaped.into())?;
                        }
                        None => {
                            self.builder.build_store(slot, shaped).unwrap();
                        }
                    }
                    self.builder.build_unconditional_branch(done).unwrap();
                }
            }
            None => {
                self.emit_runtime_panic(
                    "tyrus runtime error: a rejected value reached a `catch` that does not handle its type",
                );
                if !self.current_block_terminated() {
                    self.builder.build_unreachable().unwrap();
                }
            }
        }
        self.builder.position_at_end(done);
        if destination.is_some() {
            self.mark_async_frame_slot_initialized(slot, true);
        }
        self.store_var(binding, slot, resolved.clone());
        Ok(AsyncErrorCleanup::Value {
            slot,
            ty: resolved.clone(),
        })
    }
}
