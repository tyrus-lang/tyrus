//! General method dispatch and console output emission.

use super::*;

impl<'ctx> Codegen<'ctx> {
    pub(super) fn emit_optional_method_call(
        &mut self,
        object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let Type::Optional(receiver_type) = self
            .expr_type_hint(object)
            .ok_or("error: cannot infer optional receiver type")?
        else {
            return Err("error: optional chaining requires an optional receiver".to_string());
        };
        let Type::Optional(result_type) = self
            .expr_type_hint(&Expr::OptionalMethodCall {
                object: Box::new(object.clone()),
                method: method.to_string(),
                args: args.to_vec(),
            })
            .ok_or_else(|| format!("error: cannot infer optional method `{method}` result"))?
        else {
            return Err(format!(
                "error: optional method `{method}` must return an optional value"
            ));
        };
        if matches!(result_type.as_ref(), Type::Void) {
            return Err(
                "error: optional chaining of void methods is not supported yet".to_string(),
            );
        }

        let receiver = self.emit_expr(object)?.into_pointer_value();
        let is_null = self
            .builder
            .build_is_null(receiver, "optional.is_null")
            .unwrap();
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: optional method call outside function")?;
        let absent = self.context.append_basic_block(function, "optional.absent");
        let present = self
            .context
            .append_basic_block(function, "optional.present");
        let merge = self.context.append_basic_block(function, "optional.merge");
        self.builder
            .build_conditional_branch(is_null, absent, present)
            .unwrap();

        self.builder.position_at_end(absent);
        let null_result = self
            .context
            .ptr_type(inkwell::AddressSpace::default())
            .const_null();
        self.builder.build_unconditional_branch(merge).unwrap();
        let absent_block = self.builder.get_insert_block().unwrap();

        self.builder.position_at_end(present);
        let receiver_value = self
            .builder
            .build_load(
                self.llvm_type(&receiver_type),
                receiver,
                "optional.receiver",
            )
            .unwrap();
        let receiver_slot = self
            .builder
            .build_alloca(self.llvm_type(&receiver_type), "optional.receiver.slot")
            .unwrap();
        self.builder
            .build_store(receiver_slot, receiver_value)
            .unwrap();
        let temporary = format!("__rsts_optional_receiver_{}", self.arrow_fn_count);
        self.arrow_fn_count += 1;
        self.push_scope();
        self.store_var(&temporary, receiver_slot, (*receiver_type).clone());
        let result = self.emit_method_call(&Expr::Ident(temporary), method, args)?;
        self.pop_scope();

        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let size = self
            .llvm_type(&result_type)
            .size_of()
            .ok_or_else(|| format!("error: optional type `{result_type}` has no native size"))?;
        let malloc = self.declare_libc_fn(
            "malloc",
            &[self.context.i64_type().into()],
            Some(pointer.into()),
        );
        let storage = self
            .builder
            .build_call(malloc, &[size.into()], "optional.result.storage")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        self.builder.build_store(storage, result).unwrap();
        self.builder.build_unconditional_branch(merge).unwrap();
        let present_block = self.builder.get_insert_block().unwrap();

        self.builder.position_at_end(merge);
        let phi = self.builder.build_phi(pointer, "optional.result").unwrap();
        phi.add_incoming(&[(&null_result, absent_block), (&storage, present_block)]);
        Ok(phi.as_basic_value())
    }

    pub(super) fn emit_method_call(
        &mut self,
        object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        // Resolve the object name for known namespaces
        if let Expr::Ident(obj_name) = object {
            match (obj_name.as_str(), method) {
                ("console", "log") | ("console", "error") | ("console", "warn") => {
                    return self.emit_console_log(args, obj_name, method);
                }
                _ => {}
            }
        }

        if matches!(self.expr_type_hint(object), Some(Type::Array(_))) {
            return self.emit_array_method(object, method, args);
        }

        if matches!(self.expr_type_hint(object), Some(Type::Str)) {
            return self.emit_string_method(object, method, args);
        }

        if matches!(self.expr_type_hint(object), Some(Type::Named(ref name)) if name == "HttpRouter")
        {
            return self.emit_http_router_method(object, method, args);
        }

        Err(format!("error: unknown method call `{object:?}.{method}`"))
    }

    pub(super) fn emit_console_log(
        &mut self,
        args: &[Expr],
        _obj: &str,
        _method: &str,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let puts = self.declare_puts();
        let printf = self.declare_printf();

        for arg in args {
            match arg {
                Expr::StrLit(s) => {
                    let ptr = self.builder.build_global_string_ptr(s, "str").unwrap();
                    self.builder
                        .build_call(puts, &[ptr.as_pointer_value().into()], "")
                        .unwrap();
                }
                other => {
                    let type_hint = self.expr_type_hint(other);
                    let val = self.emit_expr(other)?;
                    if matches!(type_hint, Some(Type::Bool)) {
                        let true_value = self
                            .builder
                            .build_global_string_ptr("true", "bool.true")
                            .unwrap();
                        let false_value = self
                            .builder
                            .build_global_string_ptr("false", "bool.false")
                            .unwrap();
                        let text = self
                            .builder
                            .build_select(
                                val.into_int_value(),
                                true_value.as_pointer_value(),
                                false_value.as_pointer_value(),
                                "bool.text",
                            )
                            .unwrap();
                        self.builder.build_call(puts, &[text.into()], "").unwrap();
                    } else if val.is_int_value() {
                        let fmt = self.builder.build_global_string_ptr("%d\n", "fmt").unwrap();
                        self.builder
                            .build_call(printf, &[fmt.as_pointer_value().into(), val.into()], "")
                            .unwrap();
                    } else if val.is_float_value() {
                        let fmt = self.builder.build_global_string_ptr("%f\n", "fmt").unwrap();
                        // printf requires f64 for %f
                        let f64_val = self
                            .builder
                            .build_float_ext(val.into_float_value(), self.context.f64_type(), "ext")
                            .unwrap();
                        self.builder
                            .build_call(
                                printf,
                                &[fmt.as_pointer_value().into(), f64_val.into()],
                                "",
                            )
                            .unwrap();
                    } else if val.is_pointer_value() {
                        // Treat as string pointer
                        self.builder.build_call(puts, &[val.into()], "").unwrap();
                    }
                }
            }
        }

        Ok(self.context.i32_type().const_int(0, false).into())
    }
}
