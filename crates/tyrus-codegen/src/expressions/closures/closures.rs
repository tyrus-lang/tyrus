use super::*;

impl<'ctx> Codegen<'ctx> {
    pub(super) fn emit_arrow_fn(
        &mut self,
        params: &[Param],
        ret_type: &Type,
        body: &[Stmt],
        is_escaping: bool,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if params
            .iter()
            .any(|parameter| matches!(parameter.ty, Type::Infer))
            || matches!(ret_type, Type::Infer)
        {
            return Err(
                "error: arrow function requires a contextual type for inferred parameters or return type"
                    .to_string(),
            );
        }
        let symbol = format!("__tyrus_arrow_{}", self.arrow_fn_count);
        self.arrow_fn_count += 1;

        let param_types: Vec<_> = params
            .iter()
            .map(|param| {
                if param.optional && param.default_value.is_none() && !param.rest {
                    Type::Optional(Box::new(param.ty.clone()))
                } else {
                    param.ty.clone()
                }
            })
            .collect();
        let capture_names = closure_captures(params, body);
        let mut captures = capture_names
            .into_iter()
            .filter_map(|name| self.load_var(&name).map(|(slot, ty)| (name, slot, ty)))
            .collect::<Vec<_>>();
        // `closure_captures` returns a `HashSet`, whose order changes between
        // runs of the compiler, and this order is the field order of the
        // environment struct. Without the sort the same closure was laid out
        // differently from one compilation to the next. The async path below
        // already sorted; this one had been missed.
        captures.sort_by(|left, right| left.0.cmp(&right.0));

        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());

        // Build the closure environment. Two strategies depending on escape status:
        //
        // Escaping (stored in a variable, returned, etc.):
        //   - Heap-allocated struct whose fields hold copies of each captured value.
        //   - Caller is responsible for freeing the environment when the closure is
        //     dropped.  Non-Copy captures are moved; the outer binding is invalidated
        //     by the borrow checker.
        //
        // Non-escaping (direct argument to a synchronous array method):
        //   - Stack-allocated struct whose fields hold *pointers* to the outer slots.
        //   - No malloc/free; the environment is automatically reclaimed with the
        //     stack frame.  Captures are borrowed by reference and the outer binding
        //     remains valid after the call returns.
        // Destructor for the escaping environment, published to the binding that
        // owns the closure. Set inside the escaping branch, where the layout it
        // must match is known.
        let mut env_drop: Option<FunctionValue<'ctx>> = None;
        // Cleared rather than trusted: a stale `true` from an earlier closure
        // would suppress an ownership claim this one needs.
        self.closure_env_on_stack = false;
        let (environment_type, environment) = if captures.is_empty() {
            (self.context.struct_type(&[], false), pointer.const_null())
        } else if is_escaping {
            // Escaping heap layout: `{ i64 refcount, drop_fn, capture0, ... }`.
            // The count at slot 0 and the destructor at slot 1 are the header
            // the runtime's retain/release reads, so a closure aliased into
            // several owners shares one environment freed once. Captures start
            // at index 2; the three loops that walk them, this store, the
            // body's load, and the destructor, all add that offset.
            let i64_type = self.context.i64_type();
            let mut field_types = vec![i64_type.into(), pointer.into()];
            field_types.extend(captures.iter().map(|(_, _, ty)| self.llvm_type(ty)));
            let env_ty = self.context.struct_type(&field_types, false);

            // Built before the environment is filled so its pointer can be
            // stored into the header. `None` when no capture owns a clone: the
            // slot stays null and release just frees the struct.
            env_drop = self.emit_escaping_env_drop(&symbol, env_ty, &captures)?;

            let size = env_ty.size_of().unwrap();
            let (malloc, size) = self.declare_malloc(size);
            let env = self
                .builder
                .build_call(malloc, &[size.into()], "closure_environment")
                .unwrap()
                .try_as_basic_value()
                .basic()
                .unwrap()
                .into_pointer_value();

            // The creating binding is the first owner, so the count starts at 1.
            let count_slot = self
                .builder
                .build_struct_gep(env_ty, env, 0, "closure_env_refcount")
                .unwrap();
            self.builder
                .build_store(count_slot, i64_type.const_int(1, false))
                .unwrap();
            let drop_slot = self
                .builder
                .build_struct_gep(env_ty, env, 1, "closure_env_drop")
                .unwrap();
            let drop_ptr = match env_drop {
                Some(drop) => drop.as_global_value().as_pointer_value(),
                None => pointer.const_null(),
            };
            self.builder.build_store(drop_slot, drop_ptr).unwrap();

            for (index, (_, slot, ty)) in captures.iter().enumerate() {
                let field = self
                    .builder
                    .build_struct_gep(env_ty, env, index as u32 + 2, "capture")
                    .unwrap();
                let value = self
                    .builder
                    .build_load(self.llvm_type(ty), *slot, "capture_value")
                    .unwrap();
                // A non-Copy capture is stored by *value*, which for a `string`
                // is the buffer pointer. Copying the pointer let the environment
                // outlive the buffer: the outer scope freed its own binding on
                // exit and the escaped closure was left reading freed memory.
                // Cloning gives the environment its own copy, released by the
                // destructor, so the two ownerships never overlap.
                if self.escaping_capture_is_owned(ty) {
                    self.emit_async_clone_value_into(field, value, ty)?;
                } else if self.capture_is_closure(ty) {
                    // A captured closure is stored by value, both share one
                    // environment, so the capture adds a reference the
                    // destructor releases. Without it, the captured closure was
                    // freed when the outer scope exited while this one still
                    // held it.
                    self.builder.build_store(field, value).unwrap();
                    self.emit_closure_retain(value);
                } else {
                    self.builder.build_store(field, value).unwrap();
                }
            }
            (env_ty, env)
        } else {
            // Non-escaping: one opaque pointer field per capture, pointing at the
            // outer alloca slot.  All fields have the same LLVM type (ptr) so the
            // struct layout is uniform regardless of the captured value types.
            let ptr_fields: Vec<inkwell::types::BasicTypeEnum<'ctx>> =
                captures.iter().map(|_| pointer.into()).collect();
            let env_ty = self.context.struct_type(&ptr_fields, false);
            let env = self
                .builder
                .build_alloca(env_ty, "closure_env_stack")
                .unwrap();
            self.closure_env_on_stack = true;
            for (index, (_, slot, _)) in captures.iter().enumerate() {
                let field = self
                    .builder
                    .build_struct_gep(env_ty, env, index as u32, "capture_ptr")
                    .unwrap();
                self.builder.build_store(field, *slot).unwrap();
            }
            (env_ty, env)
        };

        let fn_type = self.llvm_closure_fn_type(&param_types, ret_type);
        let fn_val = self.module.add_function(&symbol, fn_type, None);
        let entry = self.context.append_basic_block(fn_val, "entry");

        let outer_block = self.builder.get_insert_block();
        let outer_vars = std::mem::replace(&mut self.vars, vec![HashMap::new()]);
        let outer_owned_closures =
            std::mem::replace(&mut self.owned_closure_vars, vec![HashSet::new()]);
        let outer_owned_closure_drops =
            std::mem::replace(&mut self.owned_closure_drop_fns, vec![HashMap::new()]);
        let outer_owned_native =
            std::mem::replace(&mut self.owned_native_vars, vec![HashMap::new()]);
        let outer_native_results = std::mem::take(&mut self.pending_owned_native_results);
        // A `for...of` in the *caller* must not be released from inside this
        // body: its array is a value in another LLVM function, and emitting
        // that release here is a cross-function reference, invalid IR, the
        // same reason every stack above is swapped.
        let outer_for_of_iterables = std::mem::take(&mut self.for_of_iterable_cleanups);
        // A closure's own body needs its own conditionally-owned bookkeeping
        // exactly like every other scope-shaped field above it, without
        // this, a `.reduce()` callback compiled while the *outer* scope
        // already held a conditionally-owned binding (from an earlier
        // `.reduce()` call, say) pushed its own transient scope onto the
        // shared stack and never popped it back off before this function
        // returned, since nothing here ever restores it the way `vars` is
        // restored below. Two such calls in the same scope left
        // `conditionally_owned_vars` permanently one scope deeper than
        // `vars`, and the next scope-exit cleanup indexed into `vars` with
        // that stale, too-large scope index, caught as an index-out-of-
        // bounds panic before it could touch memory it does not own.
        let outer_conditionally_owned_vars =
            std::mem::replace(&mut self.conditionally_owned_vars, vec![HashMap::new()]);
        let outer_conditionally_owned_results =
            std::mem::take(&mut self.pending_conditionally_owned_results);
        // Same gap, same fix, for a `let`-declared `string` reassigned from
        // inside this closure's own body: its ownership bit lives in a scope
        // stack this function never resets either.
        let outer_mutable_string_ownership =
            std::mem::replace(&mut self.mutable_string_ownership, vec![HashMap::new()]);
        // And again for a `string[]` local's ownership mode. The closure body
        // resets `vars` to a stack of its own, so leaving the enclosing
        // function's mode stack in place left the two indexed by the same scope
        // number while describing different scopes, the cleanup then read
        // `vars[3]` out of a one-deep stack and panicked outright.
        let outer_string_array_ownership =
            std::mem::replace(&mut self.string_array_ownership, vec![HashMap::new()]);
        let outer_async_results = std::mem::take(&mut self.async_results);
        // A closure is a function of its own, so its `defer` registrations
        // belong to its own body and must not reach the enclosing one. Every
        // other per-function stack above is swapped for exactly this reason;
        // this one was missed, and the miss was invisible for as long as the
        // finalizers of an implicit exit were never emitted at all, the
        // registration landed in the caller's scope and then nobody ran it.
        // With that exit fixed, the caller started running the closure's
        // finalizers at the caller's own exit, which is how it surfaced.
        let outer_deferred_scopes = std::mem::replace(&mut self.deferred_scopes, vec![Vec::new()]);
        self.return_types.push(ret_type.clone());
        // A throw inside the closure is not caught by a `try` around it.
        self.push_throw_frame(Vec::new());
        self.builder.position_at_end(entry);

        let result: Result<(), String> = (|| {
            let env_param = fn_val.get_nth_param(0).unwrap().into_pointer_value();
            if is_escaping {
                // Escaping path: load each captured value from the env struct, copy
                // it into a fresh alloca so the closure body can mutate it locally
                // without aliasing the (already-freed, from the outer perspective)
                // original slot. Captures start at index 2, after the refcount
                // and destructor header.
                for (index, (name, _, ty)) in captures.iter().enumerate() {
                    let field = self
                        .builder
                        .build_struct_gep(environment_type, env_param, index as u32 + 2, name)
                        .unwrap();
                    let slot = self.builder.build_alloca(self.llvm_type(ty), name).unwrap();
                    let value = self
                        .builder
                        .build_load(self.llvm_type(ty), field, name)
                        .unwrap();
                    self.builder.build_store(slot, value).unwrap();
                    self.store_var(name, slot, ty.clone());
                }
            } else {
                // Non-escaping path: each env field is a pointer to the outer alloca.
                // Load the pointer and use it directly as the variable slot, reads
                // and writes go straight to the outer stack frame.
                for (index, (name, _, ty)) in captures.iter().enumerate() {
                    let field = self
                        .builder
                        .build_struct_gep(environment_type, env_param, index as u32, name)
                        .unwrap();
                    let outer_slot = self
                        .builder
                        .build_load(pointer, field, name)
                        .unwrap()
                        .into_pointer_value();
                    self.store_var(name, outer_slot, ty.clone());
                }
            }
            for (index, param) in params.iter().enumerate() {
                let storage_type = if param.optional && param.default_value.is_none() && !param.rest
                {
                    Type::Optional(Box::new(param.ty.clone()))
                } else {
                    param.ty.clone()
                };
                let param_idx = index as u32 + 1;
                match &param.pattern {
                    ParamPattern::Name(name) => {
                        let llvm_ty = self.llvm_type(&storage_type);
                        let alloca = self.builder.build_alloca(llvm_ty, name).unwrap();
                        let value = fn_val.get_nth_param(param_idx).unwrap();
                        self.builder.build_store(alloca, value).unwrap();
                        self.store_var(name, alloca, storage_type);
                    }
                    ParamPattern::Array(names) => {
                        let llvm_ty = self.llvm_type(&storage_type);
                        let alloca = self
                            .builder
                            .build_alloca(llvm_ty, "arrow_param_array")
                            .unwrap();
                        let value = fn_val.get_nth_param(param_idx).unwrap();
                        self.builder.build_store(alloca, value).unwrap();

                        let array_val = self
                            .builder
                            .build_load(llvm_ty, alloca, "arrow_param_array_loaded")
                            .map_err(|e| e.to_string())?
                            .into_struct_value();

                        let data = self
                            .builder
                            .build_extract_value(array_val, 0, "arrow_param_data")
                            .unwrap()
                            .into_pointer_value();
                        let length = self
                            .builder
                            .build_extract_value(array_val, 1, "arrow_param_len")
                            .unwrap()
                            .into_int_value();

                        let Type::Array(element) = &storage_type else {
                            return Err(
                                "error: arrow fn array destructure param must have array type"
                                    .to_string(),
                            );
                        };
                        let resolved_element = self.resolve_type(element);
                        let element_llvm = self.llvm_type(&resolved_element);
                        let i64_type = self.context.i64_type();
                        for (j, binding_name) in names.iter().enumerate() {
                            let idx = i64_type.const_int(j as u64, false);
                            self.emit_array_bounds_check(idx, length)?;
                            let slot = unsafe {
                                self.builder
                                    .build_gep(element_llvm, data, &[idx], binding_name)
                                    .unwrap()
                            };
                            let val = self
                                .builder
                                .build_load(element_llvm, slot, binding_name)
                                .map_err(|e| e.to_string())?;
                            let binding_alloca = self
                                .builder
                                .build_alloca(element_llvm, binding_name)
                                .unwrap();
                            self.builder.build_store(binding_alloca, val).unwrap();
                            self.store_var(binding_name, binding_alloca, resolved_element.clone());
                        }
                    }
                    ParamPattern::Object(names) => {
                        let llvm_ty = self.llvm_type(&storage_type);
                        let alloca = self
                            .builder
                            .build_alloca(llvm_ty, "arrow_param_obj")
                            .unwrap();
                        let value = fn_val.get_nth_param(param_idx).unwrap();
                        self.builder.build_store(alloca, value).unwrap();

                        let struct_val = self
                            .builder
                            .build_load(llvm_ty, alloca, "arrow_param_obj_loaded")
                            .map_err(|e| e.to_string())?
                            .into_struct_value();

                        let (interface, type_name) = match &storage_type {
                            Type::Named(name) => (
                                self.interfaces
                                    .get(name.as_str())
                                    .cloned()
                                    .unwrap_or_default(),
                                name.clone(),
                            ),
                            Type::Object(fields) => (fields.clone(), "{ ... }".to_string()),
                            _ => {
                                return Err(
                                    "error: arrow fn object destructure param must have a named or inline object type"
                                        .to_string(),
                                );
                            }
                        };
                        for binding_name in names {
                            let index = interface
                                .iter()
                                .position(|c| c.name == *binding_name)
                                .ok_or_else(|| {
                                    format!(
                                        "error: type `{type_name}` has no field `{binding_name}`"
                                    )
                                })?;
                            let field_val = self
                                .builder
                                .build_extract_value(struct_val, index as u32, binding_name)
                                .map_err(|e| e.to_string())?;
                            let field_ty = field_storage_type(&interface[index]);
                            let resolved_ty = self.resolve_type(&field_ty);
                            let llvm_field = self.llvm_type(&resolved_ty);
                            let binding_alloca =
                                self.builder.build_alloca(llvm_field, binding_name).unwrap();
                            self.builder.build_store(binding_alloca, field_val).unwrap();
                            self.store_var(binding_name, binding_alloca, resolved_ty);
                        }
                    }
                }
            }

            // The body gets a scope of its own, above the one holding the
            // captures and parameters, for the same reason a named function
            // pushes one before its body: every cleanup walk stops at scope 1
            // when the function being emitted is not `main`, since scope 0 is
            // where the module globals live and only `main` may release those.
            // A closure left its locals in scope 0 and so released none of
            // them: `const held: string = "ab".toUpperCase();` inside an arrow
            // leaked its buffer on every call, while the same line in a named
            // function did not. The captures stay behind in scope 0, which is
            // right: the environment's destructor owns those, and releasing
            // them here as well would free them twice.
            self.push_scope();

            for stmt in body {
                if self.current_block_terminated() {
                    break;
                }
                self.emit_stmt(stmt, fn_val)?;
            }

            if !self.current_block_terminated() {
                // Falling off the end of a closure is a normal scope exit and
                // runs its finalizers, the same as in a named function.
                self.emit_deferred_finalizers_in_current_scope(ScopeExitReason::Normal)?;
                self.emit_owned_closure_cleanups(None)?;
                if matches!(ret_type, Type::Void) {
                    self.builder.build_return(None).unwrap();
                } else {
                    self.builder.build_unreachable().unwrap();
                }
            }
            Ok(())
        })();

        self.deferred_scopes = outer_deferred_scopes;
        self.vars = outer_vars;
        self.owned_closure_vars = outer_owned_closures;
        self.owned_closure_drop_fns = outer_owned_closure_drops;
        self.owned_native_vars = outer_owned_native;
        self.pending_owned_native_results = outer_native_results;
        self.for_of_iterable_cleanups = outer_for_of_iterables;
        self.conditionally_owned_vars = outer_conditionally_owned_vars;
        self.pending_conditionally_owned_results = outer_conditionally_owned_results;
        self.mutable_string_ownership = outer_mutable_string_ownership;
        self.string_array_ownership = outer_string_array_ownership;
        self.async_results = outer_async_results;
        self.return_types.pop();
        self.pop_throw_frame();
        if let Some(block) = outer_block {
            self.builder.position_at_end(block);
        }
        result?;

        let closure_type = self
            .llvm_type(&Type::Function {
                params: param_types,
                ret: Box::new(ret_type.clone()),
            })
            .into_struct_type();
        let mut closure = closure_type.get_undef();
        closure = self
            .builder
            .build_insert_value(
                closure,
                fn_val.as_global_value().as_pointer_value(),
                0,
                "closure_function",
            )
            .unwrap()
            .into_struct_value();
        closure = self
            .builder
            .build_insert_value(closure, environment, 1, "closure.env")
            .unwrap()
            .into_struct_value();
        // A synchronous closure carries its destructor in the environment
        // header and is released by reference count, so, unlike the async path,
        // it does not publish a pending drop. `env_drop` is already stored in
        // the header; binding it must not also route it through the direct-drop
        // path, which would free it once per owner.
        let _ = env_drop;
        Ok(closure.into())
    }

    /// Predicate shared by the clone into an escaping environment and the drop
    /// that releases it. They must agree exactly: cloning a field the drop does
    /// not release leaks it, and releasing a field the clone did not own frees
    /// borrowed memory, so both read this one function.
    pub(super) fn escaping_capture_is_owned(&self, ty: &Type) -> bool {
        !ty.is_copy() && self.async_owned_value_supported(ty)
    }

    /// Whether a capture is itself a closure, stored by value so that both this
    /// environment and the outer scope reference one environment.
    pub(super) fn capture_is_closure(&self, ty: &Type) -> bool {
        matches!(
            transparent_codegen_type(&self.resolve_type(ty)),
            Type::Function { .. }
        )
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "the arguments mirror contextual arrow metadata and borrowed slices avoid cloning"
    )]
    pub(crate) fn emit_contextual_arrow_fn(
        &mut self,
        params: &[Param],
        declared_return: &Type,
        body: &[Stmt],
        expected_params: &[Type],
        expected_return: &Type,
        is_async: bool,
        is_escaping: bool,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let params = params
            .iter()
            .enumerate()
            .map(|(index, parameter)| {
                let mut parameter = parameter.clone();
                let param_name = parameter
                    .pattern
                    .binding_names()
                    .first()
                    .copied()
                    .unwrap_or("param")
                    .to_string();
                if matches!(parameter.ty, Type::Infer) {
                    parameter.ty = expected_params.get(index).cloned().ok_or_else(|| {
                        format!("error: cannot infer type of callback parameter `{param_name}`",)
                    })?;
                }
                Ok(parameter)
            })
            .collect::<Result<Vec<_>, String>>()?;
        let return_type = if matches!(declared_return, Type::Infer) {
            expected_return.clone()
        } else {
            declared_return.clone()
        };
        if matches!(return_type, Type::Infer) {
            return Err(
                "error: cannot infer callback return type during code generation".to_string(),
            );
        }
        if is_async {
            self.emit_async_arrow_fn(&params, &return_type, body)
        } else {
            self.emit_arrow_fn(&params, &return_type, body, is_escaping)
        }
    }

    pub(crate) fn emit_closure_call(
        &mut self,
        closure: BasicValueEnum<'ctx>,
        params: &[Type],
        ret: &Type,
        args: &[BasicValueEnum<'ctx>],
    ) -> Result<Option<BasicValueEnum<'ctx>>, String> {
        let closure = closure.into_struct_value();
        let function = self
            .builder
            .build_extract_value(closure, 0, "callback_function")
            .unwrap()
            .into_pointer_value();
        let environment = self
            .builder
            .build_extract_value(closure, 1, "callback_environment")
            .unwrap();
        let mut call_args = vec![environment.into()];
        call_args.extend(args.iter().copied().map(BasicMetadataValueEnum::from));
        let call = self
            .builder
            .build_indirect_call(
                self.llvm_closure_fn_type(params, ret),
                function,
                &call_args,
                "callback_call",
            )
            .unwrap();
        Ok(call.try_as_basic_value().basic())
    }

    pub(crate) fn release_synchronous_closure(
        &self,
        closure: BasicValueEnum<'ctx>,
        owned: bool,
    ) -> Result<(), String> {
        if !owned {
            return Ok(());
        }
        let environment = self
            .builder
            .build_extract_value(
                closure.into_struct_value(),
                1,
                "callback_environment_release",
            )
            .unwrap()
            .into_pointer_value();
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let free = self.declare_libc_fn("free", &[pointer.into()], None);
        self.builder
            .build_call(free, &[environment.into()], "")
            .unwrap();
        Ok(())
    }
}
