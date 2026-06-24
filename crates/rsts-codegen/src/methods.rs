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
                    // Handle union types with runtime dispatch
                    if let Some(Type::Union(ref variants)) =
                        type_hint.as_ref().map(transparent_codegen_type).cloned()
                    {
                        if let Expr::Ident(name) = other {
                            if let Some((ptr, _)) = self.load_var(name) {
                                return self.emit_console_log_union(ptr, variants);
                            }
                        }
                        // Fall through — either concrete type is known or can't identify
                    }
                    let val = self.emit_expr(other)?;
                    self.emit_print_value(val, type_hint.as_ref().unwrap_or(&Type::Unknown));
                }
            }
        }

        Ok(self.context.i32_type().const_int(0, false).into())
    }

    /// Emit a runtime dispatch over union variants for `console.log`.
    fn emit_console_log_union(
        &mut self,
        union_ptr: PointerValue<'ctx>,
        variants: &[Type],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let tag = self.load_union_tag(union_ptr)?;
        let i8_ty = self.context.i8_type();

        let fn_val = self
            .builder
            .get_insert_block()
            .and_then(|b| b.get_parent())
            .ok_or("internal: console.log union outside function")?;

        let merge_bb = self.context.append_basic_block(fn_val, "log.merge");

        // Start chain: first cmp block
        let first_cmp = self.context.append_basic_block(fn_val, "log.cmp.0");
        self.builder.build_unconditional_branch(first_cmp).unwrap();

        let mut prev_cmp_bb = first_cmp;

        for i in 0..variants.len() {
            let print_bb = self
                .context
                .append_basic_block(fn_val, &format!("log.print.{}", i));
            let miss_bb = if i < variants.len() - 1 {
                self.context
                    .append_basic_block(fn_val, &format!("log.cmp.{}", i + 1))
            } else {
                merge_bb // last variant miss → skip
            };

            // Compare tag == i
            self.builder.position_at_end(prev_cmp_bb);
            let cmp = self
                .builder
                .build_int_compare(
                    IntPredicate::EQ,
                    tag,
                    i8_ty.const_int(i as u64, false),
                    &format!("log.eq.{}", i),
                )
                .unwrap();
            self.builder
                .build_conditional_branch(cmp, print_bb, miss_bb)
                .unwrap();

            // Print this variant
            self.builder.position_at_end(print_bb);
            self.emit_print_value(
                self.load_union_payload(union_ptr, &variants[i], &format!("log.val.{}", i))?,
                &variants[i],
            );
            self.builder.build_unconditional_branch(merge_bb).unwrap();

            prev_cmp_bb = miss_bb;
        }

        self.builder.position_at_end(merge_bb);
        Ok(self.context.i32_type().const_int(0, false).into())
    }

    /// Print a single value to stdout (inline helper).
    fn emit_print_value(&self, val: BasicValueEnum<'ctx>, hint: &Type) {
        let puts = self.declare_puts();
        let printf = self.declare_printf();
        if matches!(hint, Type::Bool) {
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
            let int_val = val.into_int_value();
            let bits = int_val.get_type().get_bit_width();
            let is_unsigned = matches!(
                transparent_codegen_type(hint),
                Type::U32 | Type::U64 | Type::U128
            );
            let (fmt_str, display_val): (&str, BasicValueEnum<'ctx>) = match (bits, is_unsigned) {
                (32, true) => ("%u\n", int_val.into()),
                (64, true) => ("%llu\n", int_val.into()),
                (128, true) => {
                    let print = self.declare_print_u128();
                    self.builder
                        .build_call(print, &[int_val.into()], "")
                        .unwrap();
                    return;
                }
                (32, false) => ("%d\n", int_val.into()),
                (64, false) => ("%lld\n", int_val.into()),
                (128, false) => {
                    let print = self.declare_print_i128();
                    self.builder
                        .build_call(print, &[int_val.into()], "")
                        .unwrap();
                    return;
                }
                _ => ("%d\n", int_val.into()),
            };
            let fmt = self
                .builder
                .build_global_string_ptr(fmt_str, "fmt")
                .unwrap();
            self.builder
                .build_call(
                    printf,
                    &[fmt.as_pointer_value().into(), display_val.into()],
                    "",
                )
                .unwrap();
        } else if val.is_float_value() {
            let fmt = self.builder.build_global_string_ptr("%f\n", "fmt").unwrap();
            let float = val.into_float_value();
            let f64_val = if float.get_type() == self.context.f64_type() {
                float
            } else if float.get_type().get_bit_width() < self.context.f64_type().get_bit_width() {
                self.builder
                    .build_float_ext(float, self.context.f64_type(), "float_print_ext")
                    .unwrap()
            } else {
                self.builder
                    .build_float_trunc(float, self.context.f64_type(), "float_print_trunc")
                    .unwrap()
            };
            self.builder
                .build_call(printf, &[fmt.as_pointer_value().into(), f64_val.into()], "")
                .unwrap();
        } else if val.is_pointer_value() {
            self.builder.build_call(puts, &[val.into()], "").unwrap();
        }
    }

    fn declare_putchar(&self) -> FunctionValue<'ctx> {
        if let Some(function) = self.module.get_function("putchar") {
            return function;
        }
        let i32_type = self.context.i32_type();
        self.module
            .add_function("putchar", i32_type.fn_type(&[i32_type.into()], false), None)
    }

    fn declare_print_i128(&self) -> FunctionValue<'ctx> {
        if let Some(function) = self.module.get_function("__rsts_print_i128") {
            return function;
        }
        let i128_type = self.context.i128_type();
        let function = self.module.add_function(
            "__rsts_print_i128",
            self.context.void_type().fn_type(&[i128_type.into()], false),
            None,
        );
        let entry = self.context.append_basic_block(function, "entry");
        let negative = self.context.append_basic_block(function, "negative");
        let print = self.context.append_basic_block(function, "print");
        let outer = self.builder.get_insert_block();
        self.builder.position_at_end(entry);

        let value = function.get_first_param().unwrap().into_int_value();
        let is_negative = self
            .builder
            .build_int_compare(
                IntPredicate::SLT,
                value,
                i128_type.const_zero(),
                "is_negative",
            )
            .unwrap();
        self.builder
            .build_conditional_branch(is_negative, negative, print)
            .unwrap();

        self.builder.position_at_end(negative);
        let putchar = self.declare_putchar();
        self.builder
            .build_call(
                putchar,
                &[self.context.i32_type().const_int('-' as u64, false).into()],
                "",
            )
            .unwrap();
        let abs = self
            .builder
            .build_int_sub(i128_type.const_zero(), value, "abs_i128")
            .unwrap();
        self.builder.build_unconditional_branch(print).unwrap();

        self.builder.position_at_end(print);
        let magnitude = self.builder.build_phi(i128_type, "magnitude").unwrap();
        magnitude.add_incoming(&[(&value, entry), (&abs, negative)]);
        self.emit_print_u128_body(function, magnitude.as_basic_value().into_int_value());

        if let Some(block) = outer {
            self.builder.position_at_end(block);
        }
        function
    }

    fn declare_print_u128(&self) -> FunctionValue<'ctx> {
        if let Some(function) = self.module.get_function("__rsts_print_u128") {
            return function;
        }
        let i128_type = self.context.i128_type();
        let function = self.module.add_function(
            "__rsts_print_u128",
            self.context.void_type().fn_type(&[i128_type.into()], false),
            None,
        );
        let entry = self.context.append_basic_block(function, "entry");
        let outer = self.builder.get_insert_block();
        self.builder.position_at_end(entry);
        let value = function.get_first_param().unwrap().into_int_value();
        self.emit_print_u128_body(function, value);
        if let Some(block) = outer {
            self.builder.position_at_end(block);
        }
        function
    }

    fn emit_print_u128_body(&self, function: FunctionValue<'ctx>, value: IntValue<'ctx>) {
        let i8_type = self.context.i8_type();
        let i32_type = self.context.i32_type();
        let i128_type = self.context.i128_type();
        let putchar = self.declare_putchar();
        let zero = i128_type.const_zero();
        let ten = i128_type.const_int(10, false);
        let buffer_type = i8_type.array_type(39);
        let buffer = self
            .builder
            .build_alloca(buffer_type, "u128_digits")
            .unwrap();
        let index = self.builder.build_alloca(i32_type, "u128_index").unwrap();
        let current = self
            .builder
            .build_alloca(i128_type, "u128_current")
            .unwrap();
        self.builder
            .build_store(index, i32_type.const_int(38, false))
            .unwrap();
        self.builder.build_store(current, value).unwrap();

        let zero_block = self.context.append_basic_block(function, "u128.zero");
        let loop_block = self.context.append_basic_block(function, "u128.loop");
        let write_block = self.context.append_basic_block(function, "u128.write");
        let output_block = self.context.append_basic_block(function, "u128.output");
        let done = self.context.append_basic_block(function, "u128.done");

        let is_zero = self
            .builder
            .build_int_compare(IntPredicate::EQ, value, zero, "u128_is_zero")
            .unwrap();
        self.builder
            .build_conditional_branch(is_zero, zero_block, loop_block)
            .unwrap();

        self.builder.position_at_end(zero_block);
        self.builder
            .build_call(putchar, &[i32_type.const_int('0' as u64, false).into()], "")
            .unwrap();
        self.builder
            .build_call(
                putchar,
                &[i32_type.const_int('\n' as u64, false).into()],
                "",
            )
            .unwrap();
        self.builder.build_return(None).unwrap();

        self.builder.position_at_end(loop_block);
        let current_value = self
            .builder
            .build_load(i128_type, current, "u128_current_value")
            .unwrap()
            .into_int_value();
        let has_digits = self
            .builder
            .build_int_compare(IntPredicate::NE, current_value, zero, "u128_has_digits")
            .unwrap();
        self.builder
            .build_conditional_branch(has_digits, write_block, output_block)
            .unwrap();

        self.builder.position_at_end(write_block);
        let digit = self
            .builder
            .build_int_unsigned_rem(current_value, ten, "u128_digit")
            .unwrap();
        let digit_i8 = self
            .builder
            .build_int_truncate(digit, i8_type, "u128_digit_i8")
            .unwrap();
        let ascii = self
            .builder
            .build_int_add(digit_i8, i8_type.const_int('0' as u64, false), "u128_ascii")
            .unwrap();
        let index_value = self
            .builder
            .build_load(i32_type, index, "u128_index_value")
            .unwrap()
            .into_int_value();
        let slot = unsafe {
            self.builder
                .build_gep(
                    buffer_type,
                    buffer,
                    &[i32_type.const_zero(), index_value],
                    "u128_digit_slot",
                )
                .unwrap()
        };
        self.builder.build_store(slot, ascii).unwrap();
        let next_current = self
            .builder
            .build_int_unsigned_div(current_value, ten, "u128_next")
            .unwrap();
        self.builder.build_store(current, next_current).unwrap();
        let next_index = self
            .builder
            .build_int_sub(index_value, i32_type.const_int(1, false), "u128_next_index")
            .unwrap();
        self.builder.build_store(index, next_index).unwrap();
        self.builder.build_unconditional_branch(loop_block).unwrap();

        self.builder.position_at_end(output_block);
        let first_index = self
            .builder
            .build_load(i32_type, index, "u128_first_index")
            .unwrap()
            .into_int_value();
        let output_index = self
            .builder
            .build_alloca(i32_type, "u128_output_index")
            .unwrap();
        let start_index = self
            .builder
            .build_int_add(
                first_index,
                i32_type.const_int(1, false),
                "u128_start_index",
            )
            .unwrap();
        self.builder.build_store(output_index, start_index).unwrap();
        let output_loop = self
            .context
            .append_basic_block(function, "u128.output.loop");
        let output_write = self
            .context
            .append_basic_block(function, "u128.output.write");
        self.builder
            .build_unconditional_branch(output_loop)
            .unwrap();

        self.builder.position_at_end(output_loop);
        let cursor = self
            .builder
            .build_load(i32_type, output_index, "u128_output_cursor")
            .unwrap()
            .into_int_value();
        let in_range = self
            .builder
            .build_int_compare(
                IntPredicate::ULT,
                cursor,
                i32_type.const_int(39, false),
                "u128_output_has_more",
            )
            .unwrap();
        self.builder
            .build_conditional_branch(in_range, output_write, done)
            .unwrap();

        self.builder.position_at_end(output_write);
        let slot = unsafe {
            self.builder
                .build_gep(
                    buffer_type,
                    buffer,
                    &[i32_type.const_zero(), cursor],
                    "u128_output_slot",
                )
                .unwrap()
        };
        let character = self
            .builder
            .build_load(i8_type, slot, "u128_output_char")
            .unwrap()
            .into_int_value();
        let character = self
            .builder
            .build_int_z_extend(character, i32_type, "u128_output_char_i32")
            .unwrap();
        self.builder
            .build_call(putchar, &[character.into()], "")
            .unwrap();
        let next = self
            .builder
            .build_int_add(cursor, i32_type.const_int(1, false), "u128_output_next")
            .unwrap();
        self.builder.build_store(output_index, next).unwrap();
        self.builder
            .build_unconditional_branch(output_loop)
            .unwrap();

        self.builder.position_at_end(done);
        self.builder
            .build_call(
                putchar,
                &[i32_type.const_int('\n' as u64, false).into()],
                "",
            )
            .unwrap();
        self.builder.build_return(None).unwrap();
    }
}
