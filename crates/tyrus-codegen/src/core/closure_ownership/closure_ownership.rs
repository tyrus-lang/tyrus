//! Who releases the environment of a closure.
//!
//! A closure value is a function pointer next to a pointer to what it captured.
//! Every environment on the heap starts with the same header, a counter and a
//! destructor, whatever made it: a synchronous arrow, an `async` one or
//! `Promise.withResolvers`. A copy adds one to the counter and a release takes
//! one away, so a closure follows the same rules as a `string` wherever it is
//! kept. A function without captures has a null environment, which both ignore.
//! The environment of a confined closure lives on the stack without a header:
//! it is never copied and nothing owns it.

use super::*;

/// The fields of an environment before its first capture.
const ENVIRONMENT_HEADER: u32 = 2;

impl<'ctx> Codegen<'ctx> {
    fn closure_environment(&self, value: BasicValueEnum<'ctx>) -> PointerValue<'ctx> {
        self.builder
            .build_extract_value(value.into_struct_value(), 1, "closure.env")
            .unwrap()
            .into_pointer_value()
    }

    pub(crate) fn emit_closure_release(&mut self, value: BasicValueEnum<'ctx>) {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let environment = self.closure_environment(value);
        let release = self.declare_libc_fn("tyrus_closure_release", &[pointer.into()], None);
        self.builder
            .build_call(release, &[environment.into()], "")
            .unwrap();
    }

    pub(crate) fn emit_closure_retain(&mut self, value: BasicValueEnum<'ctx>) {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let environment = self.closure_environment(value);
        let retain = self.declare_libc_fn("tyrus_closure_retain", &[pointer.into()], None);
        self.builder
            .build_call(retain, &[environment.into()], "")
            .unwrap();
    }

    /// Calls the closure `closure`, read from `callee` when it is the value of
    /// an expression and not of a binding.
    pub(crate) fn emit_closure_value_call(
        &mut self,
        closure: BasicValueEnum<'ctx>,
        callee: Option<&Expr>,
        params: &[Type],
        ret: &Type,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let missing = Expr::synthetic(ExprKind::Null);
        let mut values = Vec::with_capacity(params.len());
        for (index, param) in params.iter().enumerate() {
            let argument = args.get(index).unwrap_or(&missing);
            if args.len() > index && self.is_mut_ref_parameter(param) {
                values.push(self.emit_mut_ref_argument(argument, param)?);
                continue;
            }
            let value = self.emit_expr_as(argument, param)?;
            if self.boxes_argument(argument, param) {
                self.record_owned_native_result_with(
                    value,
                    param.clone(),
                    crate::ReleasePlan::Value,
                );
            }
            values.push(value);
        }
        let result = self
            .emit_closure_call(closure, params, ret, &values)?
            .unwrap_or_else(|| self.context.i32_type().const_zero().into());
        if self.leaves_temporaries_unregistered() {
            let returns_promise = promise_payload_type(transparent_codegen_type(ret)).is_some();
            for ((value, param), argument) in values.into_iter().zip(params).zip(args) {
                if returns_promise && !self.is_mut_ref_parameter(param) {
                    self.emit_async_cleanup_source_expression(value, param, argument)?;
                } else {
                    self.release_closure_argument(value, param, argument);
                }
            }
        }
        if let Some(callee) = callee {
            self.release_temporary_closure(closure, callee);
        }
        let ret = self.resolve_type(ret);
        if !self.is_copy_for_async(&ret) {
            self.record_returned_value(result, ret);
        }
        Ok(result)
    }

    /// Whether passing `argument` as `param` puts a plain value in a box that
    /// belongs to this call.
    pub(crate) fn boxes_argument(&self, argument: &Expr, param: &Type) -> bool {
        matches!(transparent_codegen_type(param), Type::Optional(_))
            && !matches!(argument.kind(), ExprKind::Null | ExprKind::None)
            && !self
                .expr_type_hint(argument)
                .map(|hint| self.resolve_type(&hint))
                .is_some_and(|hint| matches!(transparent_codegen_type(&hint), Type::Optional(_)))
    }

    /// Whether storing `value` as `ty` allocated a box that nothing owns yet.
    /// A payload with memory of its own that was registered since
    /// `pending_before` already carries the box with it.
    pub(crate) fn owes_new_box(&self, value: &Expr, ty: &Type, pending_before: usize) -> bool {
        let resolved = self.resolve_type(ty);
        let holds_plain_data = matches!(
            transparent_codegen_type(&resolved),
            Type::Optional(inner) if self.resolve_type(inner).is_plain_data()
        );
        self.boxes_argument(value, &resolved)
            && (holds_plain_data || self.pending_owned_native_results.len() == pending_before)
    }

    /// A statement that awaits does not register its temporaries, because the
    /// sweep at its end would run in another segment.
    pub(crate) fn leaves_temporaries_unregistered(&self) -> bool {
        !self.async_results.is_empty() && self.async_temporaries_tracked == 0
    }

    /// Releases a closure made for an argument where no sweep will.
    pub(crate) fn release_closure_argument(
        &mut self,
        value: BasicValueEnum<'ctx>,
        param: &Type,
        argument: &Expr,
    ) {
        if self.leaves_temporaries_unregistered()
            && matches!(
                transparent_codegen_type(&self.resolve_type(param)),
                Type::Function { .. }
            )
        {
            self.release_temporary_closure(value, argument);
        }
    }

    /// Whether `expression` made the closure `value`, which then has no other
    /// owner. A statement that awaits does not register its temporaries, so
    /// there the shape of the expression decides.
    fn take_temporary_closure(&mut self, value: BasicValueEnum<'ctx>, expression: &Expr) -> bool {
        self.take_owned_native_result(value).is_some()
            || (self.leaves_temporaries_unregistered() && makes_closure(expression))
    }

    /// Gives whoever stores `value` outside the reach of the compiler, such as
    /// the context of a promise callback, a reference of its own.
    pub(crate) fn hand_off_closure(&mut self, value: BasicValueEnum<'ctx>, expression: &Expr) {
        if !self.take_temporary_closure(value, expression) {
            self.emit_closure_retain(value);
        }
    }

    /// Releases a closure that was only made to be called or passed once.
    pub(crate) fn release_temporary_closure(
        &mut self,
        value: BasicValueEnum<'ctx>,
        expression: &Expr,
    ) {
        if self.take_temporary_closure(value, expression) {
            self.emit_closure_release(value);
        }
    }

    pub(crate) fn closure_environment_type(
        &self,
        captures: &[(String, PointerValue<'ctx>, Type)],
    ) -> StructType<'ctx> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let mut fields = vec![self.context.i64_type().into(), pointer.into()];
        fields.extend(captures.iter().map(|(_, _, ty)| self.llvm_type(ty)));
        self.context.struct_type(&fields, false)
    }

    /// The slot of capture number `index` inside `environment`.
    pub(crate) fn closure_capture_slot(
        &self,
        environment_type: StructType<'ctx>,
        environment: PointerValue<'ctx>,
        index: usize,
        name: &str,
    ) -> PointerValue<'ctx> {
        self.builder
            .build_struct_gep(
                environment_type,
                environment,
                index as u32 + ENVIRONMENT_HEADER,
                name,
            )
            .unwrap()
    }

    /// Allocates an environment holding its own copy of each capture.
    pub(crate) fn emit_closure_environment(
        &mut self,
        symbol: &str,
        captures: &[(String, PointerValue<'ctx>, Type)],
    ) -> Result<(StructType<'ctx>, PointerValue<'ctx>), String> {
        let environment_type = self.closure_environment_type(captures);
        let destructor = self.emit_environment_destructor(symbol, environment_type, captures)?;
        let environment = self.emit_environment_block(environment_type, destructor)?;
        for (index, (name, slot, ty)) in captures.iter().enumerate() {
            let field = self.closure_capture_slot(environment_type, environment, index, name);
            let value = self
                .builder
                .build_load(self.llvm_type(ty), *slot, "capture_value")
                .map_err(|error| error.to_string())?;
            if self.escaping_capture_is_owned(ty) {
                self.emit_async_clone_value_into(field, value, ty)?;
            } else {
                self.builder.build_store(field, value).unwrap();
            }
        }
        Ok((environment_type, environment))
    }

    fn emit_environment_block(
        &mut self,
        environment_type: StructType<'ctx>,
        destructor: Option<FunctionValue<'ctx>>,
    ) -> Result<PointerValue<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let environment = self.heap_alloc(environment_type.into(), "closure_environment")?;
        let counter = self
            .builder
            .build_struct_gep(environment_type, environment, 0, "closure_env_refcount")
            .unwrap();
        self.builder
            .build_store(counter, self.context.i64_type().const_int(1, false))
            .unwrap();
        let drop_slot = self
            .builder
            .build_struct_gep(environment_type, environment, 1, "closure_env_drop")
            .unwrap();
        let destructor = destructor.map_or(pointer.const_null(), |destructor| {
            destructor.as_global_value().as_pointer_value()
        });
        self.builder.build_store(drop_slot, destructor).unwrap();
        Ok(environment)
    }

    fn emit_environment_destructor(
        &mut self,
        symbol: &str,
        environment_type: StructType<'ctx>,
        captures: &[(String, PointerValue<'ctx>, Type)],
    ) -> Result<Option<FunctionValue<'ctx>>, String> {
        if !captures
            .iter()
            .any(|(_, _, ty)| self.escaping_capture_is_owned(ty))
        {
            return Ok(None);
        }
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let outer = self.builder.get_insert_block();
        let destructor = self.module.add_function(
            &format!("{symbol}_environment_drop"),
            self.context.void_type().fn_type(&[pointer.into()], false),
            None,
        );
        let entry = self.context.append_basic_block(destructor, "entry");
        self.builder.position_at_end(entry);
        let environment = destructor.get_first_param().unwrap().into_pointer_value();
        for (index, (name, _, ty)) in captures.iter().enumerate() {
            if self.escaping_capture_is_owned(ty) {
                let field = self.closure_capture_slot(environment_type, environment, index, name);
                self.emit_async_drop_value_in_place(destructor, field, ty)?;
            }
        }
        self.emit_pointer_free(environment);
        self.builder.build_return(None).unwrap();
        if let Some(outer) = outer {
            self.builder.position_at_end(outer);
        }
        Ok(Some(destructor))
    }

    /// Predicate shared by the clone into an escaping environment and the drop
    /// that releases it. They must agree exactly: cloning a field the drop does
    /// not release leaks it, and releasing a field the clone did not own frees
    /// borrowed memory, so both read this one function.
    fn escaping_capture_is_owned(&self, ty: &Type) -> bool {
        !ty.is_plain_data() && self.async_owned_value_supported(ty)
    }
}

fn makes_closure(expression: &Expr) -> bool {
    match expression.kind() {
        ExprKind::ArrowFn { .. }
        | ExprKind::FnCall { .. }
        | ExprKind::MethodCall { .. }
        | ExprKind::CallValue { .. } => true,
        ExprKind::TypeAssert { value, .. } => makes_closure(value),
        _ => false,
    }
}
