use super::*;

impl<'ctx> Codegen<'ctx> {
    /// The bindings a top-level destructuring declares, with the types
    /// `emit_destructure_stmt` stores them as.
    pub(crate) fn top_level_destructure_bindings(
        &self,
        stmt: &StmtKind,
    ) -> Result<Vec<(String, Type)>, String> {
        let (bindings, value) = match stmt {
            StmtKind::ArrayDestructure {
                bindings, value, ..
            } => (bindings, value),
            StmtKind::ObjectDestructure {
                bindings, value, ..
            } => return self.top_level_object_destructure_bindings(bindings, value),
            _ => return Ok(Vec::new()),
        };
        let array_type = self
            .expr_type_hint(value)
            .ok_or_else(|| "error: cannot infer array type for destructure".to_string())?;
        let element_types: Vec<Type> = match transparent_codegen_type(&array_type) {
            Type::Tuple(elements) => elements.clone(),
            Type::Array(element) => vec![element.as_ref().clone(); bindings.len()],
            _ => {
                return Err(format!(
                    "error: cannot destructure non-array type `{array_type}`"
                ));
            }
        };
        Ok(bindings
            .iter()
            .zip(element_types)
            .filter(|(binding, _)| !binding.discarded)
            .map(|(binding, ty)| (binding.name.clone(), self.resolve_type(&ty)))
            .collect())
    }

    fn top_level_object_destructure_bindings(
        &self,
        bindings: &[DestructureBinding],
        value: &Expr,
    ) -> Result<Vec<(String, Type)>, String> {
        if self.is_process_env(value) {
            return bindings
                .iter()
                .map(|binding| {
                    let ty = self.env_declared_type(&binding.name).ok_or_else(|| {
                        format!(
                            "internal: env variable `{}` missing from the env schema",
                            binding.name
                        )
                    })?;
                    Ok((binding.name.clone(), self.resolve_type(&ty)))
                })
                .collect();
        }
        let object_type = self
            .expr_type_hint(value)
            .ok_or_else(|| "error: cannot infer object type for destructure".to_string())?;
        let Type::Named(name) = transparent_codegen_type(&object_type) else {
            return Err(format!(
                "error: cannot destructure non-object type `{object_type}`"
            ));
        };
        let interface = self
            .interfaces
            .get(name.as_str())
            .cloned()
            .unwrap_or_default();
        bindings
            .iter()
            .map(|binding| {
                let field = interface
                    .iter()
                    .find(|candidate| candidate.name == binding.name)
                    .ok_or_else(|| {
                        format!("error: type `{name}` has no field `{}`", binding.name)
                    })?;
                Ok((
                    binding.name.clone(),
                    self.resolve_type(&field_storage_type(field)),
                ))
            })
            .collect()
    }

    fn top_level_destructure_slot(&self, name: &str) -> Option<PointerValue<'ctx>> {
        if !self.top_level_destructure {
            return None;
        }
        self.module
            .get_global(name)
            .map(|global| global.as_pointer_value())
    }

    pub(super) fn emit_destructure_stmt(
        &mut self,
        stmt: &Stmt,
        fn_val: FunctionValue<'ctx>,
    ) -> Result<(), String> {
        match stmt.kind() {
            StmtKind::ArrayDestructure {
                mutable: _,
                bindings,
                value,
            } => {
                let is_resource_call = matches!(
                    value.kind(),
                    ExprKind::FnCall { callee, .. }
                        if callee == "resource"
                            || callee == tyrus_core::web::RESOURCE_TARGET
                            || tyrus_core::module_loader::original_global_name(callee) == "resource"
                );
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
                            .top_level_destructure_slot(&binding.name)
                            .or_else(|| self.async_frame_slot(&binding.name).map(|(slot, _)| slot))
                            .map_or_else(
                                || {
                                    self.builder
                                        .build_alloca(self.llvm_type(&resolved_ty), &binding.name)
                                        .map_err(|error| error.to_string())
                                },
                                Ok,
                            )?;
                        self.clear_async_frame_local_before_store(
                            fn_val,
                            &binding.name,
                            slot,
                            &resolved_ty,
                        )?;
                        self.builder.build_store(slot, value).unwrap();
                        self.store_var(&binding.name, slot, resolved_ty.clone());
                        if index == 0 && is_resource_call {
                            self.store_resource_var(&binding.name);
                        }
                        if self.async_frame_owns_value(&binding.name) {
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
                let array_value = self.emit_expr(value)?;
                // A temporary array (a literal, a call's result) is released
                // as a whole, its elements included, so a binding cannot keep
                // pointing into it: each one takes a clone it owns instead.
                let array_plan = self.take_owned_native_result(array_value);
                let clones_elements = array_plan.is_some()
                    && self.async_results.is_empty()
                    && !resolved_element.is_copy()
                    && self.async_owned_value_supported(&resolved_element);
                let array = array_value.into_struct_value();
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
                    let alloca = match self.top_level_destructure_slot(&binding.name) {
                        Some(global) => global,
                        None => self
                            .builder
                            .build_alloca(element_llvm, &binding.name)
                            .unwrap(),
                    };
                    if clones_elements {
                        self.emit_async_clone_value_into(alloca, val, &resolved_element)?;
                    } else {
                        self.builder.build_store(alloca, val).unwrap();
                    }
                    self.store_var(&binding.name, alloca, resolved_element.clone());
                    if clones_elements {
                        self.mark_owned_synchronous_value(&binding.name);
                    }
                }
                if let Some(plan) = array_plan {
                    self.emit_owned_native_release(
                        array_value,
                        &self.resolve_type(&array_type),
                        &plan,
                    );
                }
                Ok(())
            }
            StmtKind::ObjectDestructure {
                mutable: _,
                bindings,
                value,
            } => {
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
                        let alloca = match self.top_level_destructure_slot(&binding.name) {
                            Some(global) => global,
                            None => self.builder.build_alloca(llvm_ty, &binding.name).unwrap(),
                        };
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
                // As with an array, a temporary object is released whole, so
                // each binding takes a clone of the field it names.
                let object_plan = self.take_owned_native_result(val);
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
                    let alloca = match self.top_level_destructure_slot(&binding.name) {
                        Some(global) => global,
                        None => self.builder.build_alloca(llvm_ty, &binding.name).unwrap(),
                    };
                    let clones_field = object_plan.is_some()
                        && self.async_results.is_empty()
                        && !resolved_ty.is_copy()
                        && self.async_owned_value_supported(&resolved_ty);
                    if clones_field {
                        self.emit_async_clone_value_into(alloca, field_val, &resolved_ty)?;
                    } else {
                        self.builder.build_store(alloca, field_val).unwrap();
                    }
                    self.store_var(&binding.name, alloca, resolved_ty);
                    if clones_field {
                        self.mark_owned_synchronous_value(&binding.name);
                    }
                }
                if let Some(plan) = object_plan {
                    self.emit_owned_native_release(val, &self.resolve_type(&object_type), &plan);
                }
                Ok(())
            }
            _ => Err("internal: not a destructuring statement".to_string()),
        }
    }
}
