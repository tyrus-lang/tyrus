//! Emits one function per set of type arguments a generic function is called
//! with.
//!
//! A call only declares the function it needs and queues the body, which is
//! emitted once every other function is done. The call may sit inside a `try`,
//! a loop or an `async` frame, and all of that belongs to the caller: a body
//! emitted at the call returned through the caller's landing pads and settled
//! the caller's promise.

use super::*;

pub(crate) struct PendingSpecialization<'ctx> {
    name: String,
    symbol: String,
    definition: GenericFunctionDefinition,
    substitutions: HashMap<String, Type>,
    params: Vec<Type>,
    ret_type: Type,
    function: FunctionValue<'ctx>,
}

impl<'ctx> Codegen<'ctx> {
    pub(crate) fn specialize_generic_function(
        &mut self,
        name: &str,
        type_args: &[Type],
        args: &[Expr],
    ) -> Result<(FunctionValue<'ctx>, Vec<Type>, Type), String> {
        let definition = self
            .generic_fns
            .get(name)
            .cloned()
            .ok_or_else(|| format!("internal: generic function `{name}` was not registered"))?;
        if !type_args.is_empty() && type_args.len() != definition.type_params.len() {
            return Err(format!(
                "error: generic function `{name}` expects {} type argument(s), found {}",
                definition.type_params.len(),
                type_args.len()
            ));
        }

        let mut substitutions = HashMap::default();
        for (parameter, concrete) in definition.type_params.iter().zip(type_args) {
            substitutions.insert(parameter.name.clone(), self.resolve_type(concrete));
        }
        let inferred_from = if type_args.is_empty() { args } else { &[] };
        for (parameter, argument) in definition.params.iter().zip(inferred_from) {
            if let Some(actual) = self.codegen_expr_type(argument) {
                infer_codegen_generics(&parameter.ty, &actual, &mut substitutions)?;
            }
        }
        for parameter in &definition.type_params {
            if !substitutions.contains_key(&parameter.name) {
                return Err(format!(
                    "error: cannot infer type parameter `{}` for `{name}`",
                    parameter.name
                ));
            }
        }

        let params = definition
            .params
            .iter()
            .map(|parameter| tyrus_core::type_resolve::substitute(&parameter.ty, &substitutions))
            .collect::<Vec<_>>();
        let ret_type = tyrus_core::type_resolve::substitute(&definition.ret_type, &substitutions);
        let symbol = format!(
            "{name}.__tyrus_generic.{}",
            definition
                .type_params
                .iter()
                .map(|parameter| mangle_type(&substitutions[&parameter.name]))
                .collect::<Vec<_>>()
                .join(".")
        );
        if let Some(function) = self.generic_specializations.get(&symbol).copied() {
            return Ok((function, params, ret_type));
        }

        let function =
            self.module
                .add_function(&symbol, self.llvm_fn_type(&params, &ret_type), None);
        self.generic_specializations
            .insert(symbol.clone(), function);
        self.pending_specializations
            .push_back(PendingSpecialization {
                name: name.to_string(),
                symbol,
                definition,
                substitutions,
                params: params.clone(),
                ret_type: ret_type.clone(),
                function,
            });
        Ok((function, params, ret_type))
    }

    /// Emits the bodies the calls asked for. A body may call other generic
    /// functions, so the list grows while it is emptied.
    pub(super) fn emit_pending_specializations(&mut self) -> Result<(), String> {
        while let Some(pending) = self.pending_specializations.pop_front() {
            self.emit_specialization(pending)?;
        }
        Ok(())
    }

    fn emit_specialization(&mut self, pending: PendingSpecialization<'ctx>) -> Result<(), String> {
        let PendingSpecialization {
            name,
            symbol,
            definition,
            substitutions,
            params,
            ret_type,
            function,
        } = pending;
        let global_scope = self.vars.first().cloned().unwrap_or_default();
        let previous_vars = std::mem::replace(&mut self.vars, vec![global_scope]);
        let previous_owned_closures =
            std::mem::replace(&mut self.owned_closure_vars, vec![HashSet::default()]);
        let previous_owned_closure_drops =
            std::mem::replace(&mut self.owned_closure_drop_fns, vec![HashMap::default()]);
        let previous_owned_native =
            std::mem::replace(&mut self.owned_native_vars, vec![HashMap::default()]);
        let previous_native_results = std::mem::take(&mut self.pending_owned_native_results);
        let previous_for_of_iterables = std::mem::take(&mut self.for_of_iterable_cleanups);
        let previous_non_zero_vars =
            std::mem::replace(&mut self.non_zero_vars, vec![HashSet::default()]);
        self.type_substitutions.push(substitutions);
        self.return_types.push(ret_type.clone());
        self.push_throw_frame(self.fn_throws.get(&name).cloned().unwrap_or_default());
        self.push_scope();

        let result = (|| -> Result<(), String> {
            let entry = self.context.append_basic_block(function, "entry");
            self.builder.position_at_end(entry);
            let collects_parameter_issues = definition
                .params
                .iter()
                .any(|parameter| !parameter.decorators.is_empty());
            if collects_parameter_issues {
                self.emit_validation_issues_begin();
            }
            for (index, (parameter, concrete_type)) in
                definition.params.iter().zip(&params).enumerate()
            {
                match &parameter.pattern {
                    ParamPattern::Name(name) => {
                        let incoming = function.get_nth_param(index as u32).unwrap();
                        let value = self.bind_named_parameter(name, incoming, concrete_type);
                        if super::validators::validators_imply_non_zero(&parameter.decorators) {
                            self.store_non_zero_var(name);
                        }
                        let validator_type =
                            super::validators::validator_parameter_type(parameter, concrete_type);
                        self.emit_parameter_validator_call(
                            &symbol,
                            name,
                            value,
                            &validator_type,
                            &parameter.decorators,
                        )?;
                    }
                    ParamPattern::Array(names) => {
                        let llvm_ty = self.llvm_type(concrete_type);
                        let alloca = self
                            .builder
                            .build_alloca(llvm_ty, "generic_param_array")
                            .unwrap();
                        let value = function.get_nth_param(index as u32).unwrap();
                        self.builder.build_store(alloca, value).unwrap();
                        let array_val = self
                            .builder
                            .build_load(llvm_ty, alloca, "generic_param_array_loaded")
                            .map_err(|e| e.to_string())?
                            .into_struct_value();
                        let data = self
                            .builder
                            .build_extract_value(array_val, 0, "generic_param_data")
                            .unwrap()
                            .into_pointer_value();
                        let length = self
                            .builder
                            .build_extract_value(array_val, 1, "generic_param_len")
                            .unwrap()
                            .into_int_value();
                        let Type::Array(element) = &concrete_type else {
                            return Err(
                                "error: generic array destructure param must have array type"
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
                        let llvm_ty = self.llvm_type(concrete_type);
                        let alloca = self
                            .builder
                            .build_alloca(llvm_ty, "generic_param_obj")
                            .unwrap();
                        let value = function.get_nth_param(index as u32).unwrap();
                        self.builder.build_store(alloca, value).unwrap();
                        let struct_val = self
                            .builder
                            .build_load(llvm_ty, alloca, "generic_param_obj_loaded")
                            .map_err(|e| e.to_string())?
                            .into_struct_value();
                        let Type::Named(name) = &concrete_type else {
                            return Err(
                                "error: generic object destructure param must have a named type"
                                    .to_string(),
                            );
                        };
                        let interface = self
                            .interfaces
                            .get(name.as_str())
                            .cloned()
                            .unwrap_or_default();
                        for binding_name in names {
                            let index = interface
                                .iter()
                                .position(|c| c.name == *binding_name)
                                .ok_or_else(|| {
                                    format!("error: type `{name}` has no field `{binding_name}`")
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
            if collects_parameter_issues {
                self.emit_validation_issues_finish();
            }
            for statement in &definition.body {
                self.emit_stmt(statement, function)?;
            }
            if !self.current_block_terminated() {
                self.emit_deferred_finalizers_in_current_scope(ScopeExitReason::Normal)?;
                if matches!(ret_type, Type::Void) {
                    self.builder.build_return(None).unwrap();
                } else {
                    self.builder.build_unreachable().unwrap();
                }
            }
            Ok(())
        })();

        self.pop_scope();
        self.return_types.pop();
        self.pop_throw_frame();
        self.type_substitutions.pop();
        self.vars = previous_vars;
        self.owned_closure_vars = previous_owned_closures;
        self.owned_closure_drop_fns = previous_owned_closure_drops;
        self.owned_native_vars = previous_owned_native;
        self.pending_owned_native_results = previous_native_results;
        self.for_of_iterable_cleanups = previous_for_of_iterables;
        self.non_zero_vars = previous_non_zero_vars;
        result
    }
}
