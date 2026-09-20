//! General method dispatch and console output emission.

use super::*;
use tyrus_core::ast::ExprKind;

#[derive(Clone, Copy, Eq, PartialEq)]
enum ConsoleOutput {
    Stdout,
    Stderr,
}

pub(super) fn static_object_projection_keys(
    argument: &Expr,
    type_hint: Option<Type>,
) -> Option<Vec<String>> {
    if let ExprKind::ArrayLit(elements) = argument.kind() {
        return elements
            .iter()
            .map(|element| match element.kind() {
                ExprKind::StrLit(value) => Some(value.clone()),
                _ => None,
            })
            .collect();
    }
    static_object_projection_key_type_names(type_hint.as_ref()?)
}

fn static_object_projection_key_type_names(ty: &Type) -> Option<Vec<String>> {
    match transparent_codegen_type(ty) {
        Type::Array(element) => static_object_projection_string_literal_names(element),
        _ => None,
    }
}

fn static_object_projection_string_literal_names(ty: &Type) -> Option<Vec<String>> {
    match transparent_codegen_type(ty) {
        Type::Never => Some(Vec::new()),
        Type::Lit(expression) => match expression.kind() {
            ExprKind::StrLit(value) => Some(vec![value.clone()]),
            _ => None,
        },
        Type::Union(variants) => variants.iter().try_fold(Vec::new(), |mut names, variant| {
            names.extend(static_object_projection_string_literal_names(variant)?);
            Some(names)
        }),
        _ => None,
    }
}

/// A piece of a print line prepared by `Codegen::collect_print_pieces`:
/// either a folded run of static text, or an already-evaluated argument
/// value still waiting to be printed.
enum PrintPiece<'ctx> {
    Literal {
        text: String,
        name: &'static str,
    },
    Value {
        val: BasicValueEnum<'ctx>,
        type_hint: Type,
        arg_index: usize,
    },
}

impl<'ctx> Codegen<'ctx> {
    pub(super) fn emit_regex_method(
        &mut self,
        object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        match method {
            "test" => {
                let input = self.emit_expr(&args[0])?.into_struct_value();
                let pattern = self.emit_expr(object)?.into_struct_value();
                let i64_type = self.context.i64_type();
                let function = self.declare_libc_fn(
                    "tyrus_string_matches_regex",
                    &[self.string_abi_type(), self.string_abi_type()],
                    Some(i64_type.into()),
                );
                let result = self
                    .builder
                    .build_call(function, &[input.into(), pattern.into()], "regex.test")
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                let is_true = self
                    .builder
                    .build_int_compare(
                        IntPredicate::NE,
                        result,
                        i64_type.const_int(0, false),
                        "regex.test",
                    )
                    .unwrap();
                Ok(is_true.into())
            }

            "exec" => {
                let pattern = self.emit_expr(object)?.into_struct_value();
                let input = self.emit_expr(&args[0])?.into_struct_value();
                let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
                let i64_type = self.context.i64_type();

                let array_type = self.llvm_type(&Type::Array(Box::new(Type::Str)));
                let out_slot = self.entry_alloca(array_type, "regex.exec_out").unwrap();

                let function = self.declare_libc_fn(
                    "tyrus_regex_exec",
                    &[
                        self.string_abi_type(),
                        self.string_abi_type(),
                        ptr_type.into(),
                    ],
                    Some(i64_type.into()),
                );
                let matched = self
                    .builder
                    .build_call(
                        function,
                        &[pattern.into(), input.into(), out_slot.into()],
                        "regex.exec",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();

                // If matched != 0, heap-allocate array and store; else null.
                let fn_val = self
                    .builder
                    .get_insert_block()
                    .and_then(|b| b.get_parent())
                    .ok_or("internal: regex.exec outside function")?;
                let present = self
                    .context
                    .append_basic_block(fn_val, "regex.exec_present");
                let absent = self.context.append_basic_block(fn_val, "regex.exec_absent");
                let merge = self.context.append_basic_block(fn_val, "regex.exec_merge");

                let is_zero = self
                    .builder
                    .build_int_compare(
                        IntPredicate::EQ,
                        matched,
                        i64_type.const_int(0, false),
                        "regex.exec_matched",
                    )
                    .unwrap();
                self.builder
                    .build_conditional_branch(is_zero, absent, present)
                    .unwrap();

                self.builder.position_at_end(absent);
                let null_ptr = ptr_type.const_null();
                self.builder.build_unconditional_branch(merge).unwrap();
                let absent_block = self.builder.get_insert_block().unwrap();

                self.builder.position_at_end(present);
                let array_val = self
                    .builder
                    .build_load(array_type, out_slot, "regex.exec_array")
                    .unwrap();
                let size = array_type
                    .size_of()
                    .ok_or("error: regex exec array has no native size")?;
                let (malloc, size) = self.declare_malloc(size);
                let storage = self
                    .builder
                    .build_call(malloc, &[size.into()], "regex.exec_storage")
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_pointer_value();
                self.builder.build_store(storage, array_val).unwrap();
                self.builder.build_unconditional_branch(merge).unwrap();
                let present_block = self.builder.get_insert_block().unwrap();

                self.builder.position_at_end(merge);
                let phi = self
                    .builder
                    .build_phi(ptr_type, "regex.exec_result")
                    .unwrap();
                phi.add_incoming(&[
                    (&null_ptr, absent_block),
                    (&(storage as PointerValue<'ctx>), present_block),
                ]);
                // A fresh box around a fresh array of freshly-`CString`'d
                // captures, nothing here ever claimed either.
                self.record_owned_native_result_with(
                    phi.as_basic_value(),
                    Type::Optional(Box::new(Type::Array(Box::new(Type::Str)))),
                    crate::ReleasePlan::Box(Box::new(crate::ReleasePlan::Deep)),
                );
                Ok(phi.as_basic_value())
            }

            "execAll" => {
                let pattern = self.emit_expr(object)?.into_struct_value();
                let input = self.emit_expr(&args[0])?.into_struct_value();
                let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
                let i64_type = self.context.i64_type();

                let outer_array_type =
                    self.llvm_type(&Type::Array(Box::new(Type::Array(Box::new(Type::Str)))));
                let out_slot = self
                    .entry_alloca(outer_array_type, "regex.exec_all_out")
                    .unwrap();

                let function = self.declare_libc_fn(
                    "tyrus_regex_exec_all",
                    &[
                        self.string_abi_type(),
                        self.string_abi_type(),
                        ptr_type.into(),
                    ],
                    Some(i64_type.into()),
                );
                let matched = self
                    .builder
                    .build_call(
                        function,
                        &[pattern.into(), input.into(), out_slot.into()],
                        "regex.exec_all",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();

                let fn_val = self
                    .builder
                    .get_insert_block()
                    .and_then(|b| b.get_parent())
                    .ok_or("internal: regex.exec_all outside function")?;
                let present = self
                    .context
                    .append_basic_block(fn_val, "regex.exec_all_present");
                let absent = self
                    .context
                    .append_basic_block(fn_val, "regex.exec_all_absent");
                let merge = self
                    .context
                    .append_basic_block(fn_val, "regex.exec_all_merge");

                let is_zero = self
                    .builder
                    .build_int_compare(
                        IntPredicate::EQ,
                        matched,
                        i64_type.const_int(0, false),
                        "regex.exec_all_matched",
                    )
                    .unwrap();
                self.builder
                    .build_conditional_branch(is_zero, absent, present)
                    .unwrap();

                self.builder.position_at_end(absent);
                let null_ptr = ptr_type.const_null();
                self.builder.build_unconditional_branch(merge).unwrap();
                let absent_block = self.builder.get_insert_block().unwrap();

                self.builder.position_at_end(present);
                let array_val = self
                    .builder
                    .build_load(outer_array_type, out_slot, "regex.exec_all_array")
                    .unwrap();
                let size = outer_array_type
                    .size_of()
                    .ok_or("error: regex exec_all array has no native size")?;
                let (malloc, size) = self.declare_malloc(size);
                let storage = self
                    .builder
                    .build_call(malloc, &[size.into()], "regex.exec_all_storage")
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_pointer_value();
                self.builder.build_store(storage, array_val).unwrap();
                self.builder.build_unconditional_branch(merge).unwrap();
                let present_block = self.builder.get_insert_block().unwrap();

                self.builder.position_at_end(merge);
                let phi = self
                    .builder
                    .build_phi(ptr_type, "regex.exec_all_result")
                    .unwrap();
                phi.add_incoming(&[
                    (&null_ptr, absent_block),
                    (&(storage as PointerValue<'ctx>), present_block),
                ]);
                // A fresh box around a fresh array of fresh arrays of
                // freshly-`CString`'d captures, nothing claimed it either.
                self.record_owned_native_result_with(
                    phi.as_basic_value(),
                    Type::Optional(Box::new(Type::Array(Box::new(Type::Array(Box::new(
                        Type::Str,
                    )))))),
                    crate::ReleasePlan::Box(Box::new(crate::ReleasePlan::Deep)),
                );
                Ok(phi.as_basic_value())
            }

            "toString" => {
                // Compile-time for direct regex literals.
                if let ExprKind::RegexLit { pattern, flags } = object.kind() {
                    let text = format!("/{}/{}", pattern, flags);
                    let global = self
                        .const_string_abi(&text, "regex.to_string")
                        .into_struct_value();
                    return Ok(global.into());
                }
                // Runtime for variables.
                let fn_val = self.declare_libc_fn(
                    "tyrus_regex_to_string",
                    &[self.string_abi_type()],
                    Some(self.string_abi_type()),
                );
                let regex_ptr = self.emit_expr(object)?.into_struct_value();
                let result = self
                    .builder
                    .build_call(fn_val, &[regex_ptr.into()], "regex_to_string")
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                self.record_owned_native_result(result, Type::Str);
                Ok(result)
            }

            _ => Err(format!("error: unknown Regex method `{method}`")),
        }
    }

    /// `receiver?.field`, reads `field` when the receiver is present, and
    /// yields the absent optional otherwise. The present branch reuses the plain
    /// field-access emission through a temporary bound to the unwrapped value,
    /// exactly like `emit_optional_method_call` does for methods.
    pub(super) fn emit_optional_field_access(
        &mut self,
        object: &Expr,
        field: &str,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        // The declared type on purpose: `a?.b` is a question about the optional
        // itself, so a narrowing that unwrapped it would leave nothing to ask.
        let Some(Type::Optional(receiver_type)) = self.declared_expr_type_hint(object) else {
            return Err("error: optional chaining requires an optional receiver".to_string());
        };
        let Some(result_type) = self.field_type_on(&receiver_type, field) else {
            return Err(format!(
                "error: cannot infer the type of optional field `{field}`"
            ));
        };
        if matches!(result_type, Type::Void) {
            return Err("error: optional chaining of void fields is not supported".to_string());
        }

        let receiver = self.emit_expr(object)?.into_pointer_value();
        let is_null = self
            .builder
            .build_is_null(receiver, "optional.field.is_null")
            .unwrap();
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: optional field access outside function")?;
        let absent = self
            .context
            .append_basic_block(function, "optional.field.absent");
        let present = self
            .context
            .append_basic_block(function, "optional.field.present");
        let merge = self
            .context
            .append_basic_block(function, "optional.field.merge");
        self.builder
            .build_conditional_branch(is_null, absent, present)
            .unwrap();

        self.builder.position_at_end(absent);
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let null_result = pointer.const_null();
        self.builder.build_unconditional_branch(merge).unwrap();
        let absent_block = self.builder.get_insert_block().unwrap();

        self.builder.position_at_end(present);
        let receiver_value = self
            .builder
            .build_load(
                self.llvm_type(&receiver_type),
                receiver,
                "optional.field.receiver",
            )
            .unwrap();
        let receiver_slot = self
            .entry_alloca(
                self.llvm_type(&receiver_type),
                "optional.field.receiver.slot",
            )
            .unwrap();
        self.builder
            .build_store(receiver_slot, receiver_value)
            .unwrap();
        let temporary = format!("__tyrus_optional_receiver_{}", self.arrow_fn_count);
        self.arrow_fn_count += 1;
        self.push_scope();
        self.store_var(&temporary, receiver_slot, (*receiver_type).clone());
        let result = self.emit_expr(&Expr::synthetic(ExprKind::FieldAccess {
            object: Box::new(Expr::synthetic(ExprKind::Ident(temporary))),
            field: field.to_string(),
        }))?;
        self.pop_scope();

        // A field whose own declared type is already `Optional<_>` (`nickname?:
        // string`) is represented the same way this whole expression is: a raw,
        // possibly-null pointer. `field_type_on` returns that declared type
        // as-is (matching `expr_type_hint`'s own flattening for `receiver?.field`
        // just above, a `T??` does not exist, so the type-hint never
        // double-wraps either), so `result` here already *is* the correct
        // value for the merge, needing no box of its own: it is an alias into
        // whatever the receiver's own field holds, not a fresh allocation this
        // expression creates. Unconditionally re-boxing it regardless, as if
        // every field were a bare, non-optional value, stored a pointer
        // *inside* a second, freshly malloc'd pointer-sized cell: every read
        // through the flattened `Optional<Str>` type the caller expects saw
        // one level of indirection too many, printing garbage instead of the
        // field's actual string.
        if matches!(transparent_codegen_type(&result_type), Type::Optional(_)) {
            self.builder.build_unconditional_branch(merge).unwrap();
            let present_block = self.builder.get_insert_block().unwrap();

            self.builder.position_at_end(merge);
            let phi = self
                .builder
                .build_phi(pointer, "optional.field.result")
                .unwrap();
            phi.add_incoming(&[
                (&null_result, absent_block),
                (&result.into_pointer_value(), present_block),
            ]);
            return Ok(phi.as_basic_value());
        }

        let size = self
            .llvm_type(&result_type)
            .size_of()
            .ok_or_else(|| format!("error: optional type `{result_type}` has no native size"))?;
        let (malloc, size) = self.declare_malloc(size);
        let storage = self
            .builder
            .build_call(malloc, &[size.into()], "optional.field.storage")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        self.builder.build_store(storage, result).unwrap();
        self.builder.build_unconditional_branch(merge).unwrap();
        let present_block = self.builder.get_insert_block().unwrap();

        self.builder.position_at_end(merge);
        let phi = self
            .builder
            .build_phi(pointer, "optional.field.result")
            .unwrap();
        phi.add_incoming(&[(&null_result, absent_block), (&storage, present_block)]);
        // Unlike `emit_optional_method_call`, this box's own release was never
        // registered at all, found while closing `optional-chain`, as an
        // 8-byte-per-iteration leak neither a bound local nor a `??` ever
        // claimed. `Value`, not `Deep`: the field may hold a static string a
        // struct literal was built with, so only the header may be freed
        // unconditionally, freeing the payload here would risk exactly the
        // segfault that first narrowed the `??` fix to method calls only.
        self.record_owned_native_result_with(
            phi.as_basic_value(),
            Type::Optional(Box::new(result_type)),
            crate::ReleasePlan::Value,
        );
        Ok(phi.as_basic_value())
    }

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
            .expr_type_hint(&Expr::synthetic(ExprKind::OptionalMethodCall {
                object: Box::new(object.clone()),
                method: method.to_string(),
                type_args: Vec::new(),
                args: args.to_vec(),
            }))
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
            .entry_alloca(self.llvm_type(&receiver_type), "optional.receiver.slot")
            .unwrap();
        self.builder
            .build_store(receiver_slot, receiver_value)
            .unwrap();
        let temporary = format!("__tyrus_optional_receiver_{}", self.arrow_fn_count);
        self.arrow_fn_count += 1;
        self.push_scope();
        self.store_var(&temporary, receiver_slot, (*receiver_type).clone());
        self.optional_chain_depth += 1;
        let result = self.emit_method_call(
            &Expr::synthetic(ExprKind::Ident(temporary)),
            method,
            &[],
            args,
        );
        self.optional_chain_depth -= 1;
        let result = result?;
        self.pop_scope();

        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let size = self
            .llvm_type(&result_type)
            .size_of()
            .ok_or_else(|| format!("error: optional type `{result_type}` has no native size"))?;
        let (malloc, size) = self.declare_malloc(size);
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

        // The box is claimed here, on the merged value, and not where it was
        // malloc'd: a release recorded inside `present` does not dominate the
        // scope cleanup that runs after the branches rejoin, which is what made
        // recording it emit invalid IR before.
        //
        // `Deep` rather than a flat plan: every string-returning method reached
        // through `?.` genuinely allocates (the same reasoning
        // `async_owned_string_expression` already relies on elsewhere), so a
        // box this becomes the sole owner of, a `?.` result bound to a name
        // with no further `??`, has to recurse into its payload when released,
        // or that payload leaks forever. `Deep` on a `Type::Optional` already
        // does exactly that: it is what `emit_async_drop_value_in_place`'s own
        // `Type::Optional` arm performs, null-checked, for a plain scope-owned
        // optional local.
        //
        // The one place that is wrong is `??`: it hands the payload out *by
        // value* (cloned, so the merged result is independently owned), and
        // recursing here too would free memory the coalesce result still needs.
        // `emit_null_coalesce` accounts for this itself, it forgets this exact
        // registration and frees only the box's own header, bypassing this plan
        // entirely, once it has safely dealt with the payload on its own terms.
        self.record_owned_native_result_with(
            phi.as_basic_value(),
            Type::Optional(result_type.clone()),
            crate::ReleasePlan::Deep,
        );
        Ok(phi.as_basic_value())
    }

    pub(super) fn emit_method_call(
        &mut self,
        object: &Expr,
        method: &str,
        type_args: &[Type],
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        // Resolve the object name for known namespaces
        if let ExprKind::Ident(obj_name) = object.kind() {
            match (obj_name.as_str(), method) {
                ("console", "log") | ("console", "error") | ("console", "warn") => {
                    return self.emit_console_log(args, obj_name, method);
                }
                ("process", "exit") if self.load_var("process").is_none() => {
                    let code = self.emit_expr_as(&args[0], &Type::I32)?.into_int_value();
                    let exit =
                        self.declare_libc_fn("exit", &[self.context.i32_type().into()], None);
                    self.builder.build_call(exit, &[code.into()], "").unwrap();
                    self.builder.build_unreachable().unwrap();
                    // `process.exit` is `never`; produce a placeholder value so the
                    // surrounding expression path stays well-typed (it is dead).
                    return Ok(self.context.i32_type().const_zero().into());
                }
                ("process", "cwd") if self.load_var("process").is_none() => {
                    return self.emit_process_cwd();
                }
                ("process", "uptime") if self.load_var("process").is_none() => {
                    return self.emit_process_uptime();
                }
                ("process", "memoryUsage") if self.load_var("process").is_none() => {
                    return self.emit_process_memory_usage();
                }
                ("process", "cpuUsage") if self.load_var("process").is_none() => {
                    return self.emit_process_cpu_usage();
                }
                _ => {}
            }
        }

        if let ExprKind::Ident(type_name) = object.kind() {
            if method == "fromJson" && self.declared_interfaces.contains_key(type_name) {
                return self.emit_automatic_json_decode(type_name, &args[0]);
            }
        }

        if let Some(symbol) = self
            .extension_method_for(object, method)
            .map(|extension| extension.symbol.clone())
        {
            let mut call_args = Vec::with_capacity(args.len() + 1);
            call_args.push(object.clone());
            call_args.extend(args.iter().cloned());
            let call = Expr::synthetic(ExprKind::FnCall {
                callee: symbol,
                type_args: type_args.to_vec(),
                args: call_args,
            });
            return self.emit_expr(&call);
        }

        // `copy()` on anything that owns a buffer: array, string, tuple, and the
        // composites built from them. The same deep clone the automatic object
        // `copy()` uses below, so one implementation covers every type instead
        // of a per-type duplicate that could disagree with it.
        //
        // Nothing about the source's declaration comes along. A decoration is a
        // rule on the field a value was read from, not a property of the value,
        // so the result is an ordinary value of its own type.
        if method == "copy" && args.is_empty() {
            // The narrowed type, not the declared one: inside
            // `if (request.query.tag)` the value is already a `string`, and
            // cloning it while believing it is a `string?` read the string's
            // first word as a pointer, crashing the compiler on the very
            // expression the `E3081` `help:` recommends.
            if let Some(receiver) = self.expr_type_hint(object) {
                let resolved = self.resolve_type(&receiver);
                if !resolved.is_copy() && self.async_owned_value_supported(&resolved) {
                    let value = self.emit_expr_as(object, &resolved)?;
                    let slot = self
                        .builder
                        .build_alloca(self.llvm_type(&resolved), "value.copy.result")
                        .map_err(|error| error.to_string())?;
                    self.builder
                        .build_store(slot, self.llvm_type(&resolved).const_zero())
                        .map_err(|error| error.to_string())?;
                    self.emit_async_clone_value_into(slot, value, &resolved)?;
                    let copied = self
                        .builder
                        .build_load(self.llvm_type(&resolved), slot, "value.copy.value")
                        .map_err(|error| error.to_string())?;
                    self.record_owned_native_result(copied, resolved);
                    return Ok(copied);
                }
            }
        }

        if let Some((automatic, receiver)) = self.automatic_data_method_for(object, method) {
            match automatic {
                tyrus_core::automatic_data_methods::AutomaticDataMethod::Copy => {
                    let value = self.emit_expr_as(object, &receiver)?;
                    let slot = self
                        .builder
                        .build_alloca(self.llvm_type(&receiver), "automatic.copy.result")
                        .map_err(|error| error.to_string())?;
                    self.emit_async_clone_value_into(slot, value, &receiver)?;
                    let copied = self
                        .builder
                        .build_load(self.llvm_type(&receiver), slot, "automatic.copy.value")
                        .map_err(|error| error.to_string())?;
                    self.record_owned_native_result(copied, receiver);
                    return Ok(copied);
                }
                tyrus_core::automatic_data_methods::AutomaticDataMethod::Eq => {
                    let left = self.emit_expr_as(object, &receiver)?;
                    let right = self.emit_expr_as(&args[0], &receiver)?;
                    return Ok(self
                        .emit_structural_equality(left, right, &receiver)?
                        .into());
                }
                tyrus_core::automatic_data_methods::AutomaticDataMethod::Debug => {
                    let value = self.emit_expr_as(object, &receiver)?;
                    let result = self.emit_automatic_debug(value, &receiver)?;
                    self.record_owned_native_result(result.into(), Type::Str);
                    return Ok(result.into());
                }
                tyrus_core::automatic_data_methods::AutomaticDataMethod::JsonEncode => {
                    let value = self.emit_expr_as(object, &receiver)?.into_struct_value();
                    let pretty = matches!(args.first().map(|arg| arg.kind()), Some(ExprKind::ObjectLit(fields)) if fields.iter().any(|(name, value)| name == "pretty" && matches!(value.kind(), ExprKind::BoolLit(true))));
                    let result = self.emit_automatic_json_encode(value, &receiver, pretty)?;
                    self.record_owned_native_result(result.into(), Type::Str);
                    return Ok(result.into());
                }
                _ => {}
            }
        }

        if matches!(method, "pick" | "omit") {
            if let Some(result) = self.emit_object_projection_method(object, method, args)? {
                return Ok(result);
            }
        }

        // The `char` methods: case mapping and the Unicode predicates.
        if self
            .expr_type_hint(object)
            .is_some_and(|ty| matches!(transparent_codegen_type(&ty), Type::Char))
        {
            if let Some(result) = self.emit_char_method(object, method) {
                return result;
            }
        }

        // `x.toString()` renders a primitive scalar to a string.
        if method == "toString" && args.is_empty() {
            if let Some(ty) = self.expr_type_hint(object) {
                let scalar = transparent_codegen_type(&ty).clone();
                if matches!(scalar, Type::Str | Type::Bool)
                    || is_integer_type(&scalar)
                    || is_float_type(&scalar)
                {
                    let value = self.emit_expr(object)?;
                    let result = self.emit_template_value_string(value, Some(&ty))?;
                    // A `string`/`boolean` source renders to an alias (its
                    // own pointer, or a static `"true"`/`"false"` constant),
                    // never a fresh allocation, only an integer or a float
                    // actually builds a new buffer here, and nothing ever
                    // claimed it.
                    //
                    // Asked through `numeric_to_string_allocates` rather than
                    // re-tested here, because an `async` frame answers the same
                    // question from the expression's shape and the two must
                    // agree: while they disagreed, this registration was
                    // skipped inside an `async` function and no shape predicate
                    // recognized the call, so the buffer was never freed.
                    if self.numeric_to_string_allocates(object, method, args) {
                        self.record_owned_native_result(result.into(), Type::Str);
                    }
                    return Ok(result.into());
                }
            }
        }

        if matches!(
            method,
            "algebraicAdd" | "algebraicSub" | "algebraicMul" | "algebraicDiv" | "algebraicRem"
        ) && self
            .expr_type_hint(object)
            .is_some_and(|ty| matches!(transparent_codegen_type(&ty), Type::F32 | Type::F64))
        {
            let ty = self.expr_type_hint(object).unwrap();
            let left = self.emit_expr_as(object, &ty)?.into_float_value();
            let right = self.emit_expr_as(&args[0], &ty)?.into_float_value();
            let result = match method {
                "algebraicAdd" => self.builder.build_float_add(left, right, "algebraic.fadd"),
                "algebraicSub" => self.builder.build_float_sub(left, right, "algebraic.fsub"),
                "algebraicMul" => self.builder.build_float_mul(left, right, "algebraic.fmul"),
                "algebraicDiv" => self.builder.build_float_div(left, right, "algebraic.fdiv"),
                "algebraicRem" => self.builder.build_float_rem(left, right, "algebraic.frem"),
                _ => unreachable!(),
            }
            .map_err(|error| error.to_string())?;
            // `reassoc` is the narrow LLVM permission that corresponds to this
            // explicit algebraic operation. Ordinary floating-point operators
            // remain strict IEEE-754 instructions with no fast-math flags.
            unsafe {
                llvm_sys::core::LLVMSetFastMathFlags(
                    result.as_value_ref(),
                    llvm_sys::LLVMFastMathAllowReassoc,
                );
            }
            return Ok(result.into());
        }

        if let Some(result) = self.emit_promise_instance_method(object, method, args) {
            return result;
        }

        if let Some(result) = self.emit_join_handle_instance_method(object, method, args) {
            return result;
        }

        if let Some(result) = self.emit_sender_instance_method(object, method, args) {
            return result;
        }

        if let Some(result) = self.emit_receiver_instance_method(object, method, args) {
            return result;
        }

        if let Some(result) = self.emit_stream_instance_method(object, method, args) {
            return result;
        }

        if let Some(result) = self.emit_mutex_instance_method(object, method, args) {
            return result;
        }

        if let Some(result) = self.emit_rwlock_instance_method(object, method, args) {
            return result;
        }

        if let Some(result) = self.emit_semaphore_instance_method(object, method, args) {
            return result;
        }

        if let Some(Type::Map(key, value)) = self.expr_type_hint(object) {
            let result = self.emit_map_method(object, &key, &value, method, args)?;
            // `get` hands back a freshly `malloc`ed `T?` box, `tyrus_map_get`
            // always allocates one, hit or miss, that nothing else claims:
            // the general owned-container check at a call site only reacts to
            // a `FnCall`, not a `MethodCall`, and `get`'s own type hint is
            // already `Optional`, which is exactly what excludes it from the
            // bare-literal-box registration in `VarDecl`. Nothing in between
            // ever records it, so every `get` leaked its box.
            //
            // `keys`/`values` build their result array through the same
            // allocating path an array method like `.map()` uses, but an
            // array method is claimed right after `emit_array_method` returns
            // (below, gated on `array_method_allocates`), Map dispatches
            // here instead and returned directly, bypassing that check.
            // `entries` shared the same gap for three buffers, not one: its
            // own tuple array, plus the key and value arrays it builds and
            // frees internally now (`emit_map_entries`, buffer-only, since
            // each tuple aliases rather than clones their elements). The
            // tuple array itself is registered with the default `Deep` plan,
            // which now recurses into each tuple's own owned element (a
            // `string` key, say) through the async drop-glue system's new
            // `Type::Tuple` support, rather than only freeing the array's own
            // buffer.
            match method {
                "get" => {
                    self.record_owned_native_result_with(
                        result,
                        Type::Optional(value),
                        crate::ReleasePlan::Deep,
                    );
                }
                "keys" => {
                    self.record_owned_native_result(result, Type::Array(key));
                }
                "values" => {
                    self.record_owned_native_result(result, Type::Array(value));
                }
                "entries" => {
                    self.record_owned_native_result(
                        result,
                        Type::Array(Box::new(Type::Tuple(vec![*key.clone(), *value.clone()]))),
                    );
                }
                _ => {}
            }
            return Ok(result);
        }

        if let Some(Type::Set(element)) = self.expr_type_hint(object) {
            let result = self.emit_set_method(object, &element, method, args)?;
            // Same gap as `Map.keys`/`.values` above.
            if method == "values" {
                self.record_owned_native_result(result, Type::Array(element));
            }
            return Ok(result);
        }

        // `Range<T>` is a Copy stack struct, so `.contains(x)` needs no
        // allocation bookkeeping, the same bounds check `x in a..b` lowers to.
        if method == "contains" {
            if let Some(Type::Range(element)) =
                self.expr_type_hint(object).map(|ty| self.resolve_type(&ty))
            {
                let range_value = self.emit_expr(object)?.into_struct_value();
                let needle = self.emit_expr_as(&args[0], &element)?;
                return self.emit_range_contains(range_value, needle, &element);
            }
        }

        // A tuple reaches the array surface through a borrowed view, so it
        // dispatches here too. `transparent_codegen_type` also lets a `readonly`
        // receiver through: readonly is a rule the checker has already enforced,
        // not a different representation.
        if matches!(
            self.expr_type_hint(object)
                .as_ref()
                .map(transparent_codegen_type),
            Some(Type::Array(_) | Type::Tuple(_))
        ) {
            let result = self.emit_array_method(object, method, args)?;
            // A method that builds a fresh array (or, for `join`, a fresh
            // string; or, for `at`/`pop`/`shift`/`find`/`findLast`, a fresh
            // `T?` box) owns that allocation, the same way an allocating
            // string method owns its characters.
            if tyrus_core::async_types::array_method_allocates(method) {
                // `map` may change the element type, so the result's own type
                // is what describes the allocation, not the receiver's.
                let call = Expr::synthetic(ExprKind::MethodCall {
                    object: Box::new(object.clone()),
                    method: method.to_string(),
                    method_span: tyrus_core::span::Span::DUMMY,
                    type_args: type_args.to_vec(),
                    args: args.to_vec(),
                });
                if let Some(ty) = self.expr_type_hint(&call).map(|ty| self.resolve_type(&ty)) {
                    match transparent_codegen_type(&ty) {
                        Type::Array(_) | Type::Tuple(_) | Type::Str => {
                            // `entries()` copies each element's *value* into
                            // a fresh `[usize, T]` tuple, for a non-`Copy`
                            // `T` that value is a pointer, so the copy is an
                            // alias of the receiver's own element, never a
                            // clone. `Deep` here recurses into that alias and
                            // frees it: for a static-string receiver that
                            // frees a `.rodata` address (confirmed, "Invalid
                            // free()"); for a receiver that already owns its
                            // own elements, the receiver's own cleanup frees
                            // the identical pointer again once this array
                            // goes out of scope (confirmed, a genuine double
                            // free). Neither depends on the receiver's own
                            // plan, `entries()` never clones, so `Buffer`
                            // (claim only the fresh `entries()` array itself)
                            // is the only release that is ever correct for
                            // it, receiver plan notwithstanding.
                            let plan = if method == "entries" {
                                crate::ReleasePlan::Buffer
                            } else {
                                crate::ReleasePlan::Deep
                            };
                            self.record_owned_native_result_with(result, ty, plan);
                        }
                        Type::Optional(_) => {
                            // `at`/`find`/`findLast` never remove the
                            // element, the array still owns it afterward,
                            // so a `string` inside the box is an alias the
                            // array will free later, and `Deep` here would
                            // double free it (confirmed: freed a `.rodata`
                            // address, "Invalid free()", the exact class of
                            // bug `range-slicing-owned-strings` closed for
                            // `.slice()`). Always `Value` for these three:
                            // free the box, never what it points to.
                            //
                            // `pop`/`shift` genuinely remove the element, so
                            // ownership transfers into the box *when the
                            // receiver's own elements are themselves owned*,
                            // a `string[]` literal with no computed element
                            // (`["a", "b"]`) never `strdup`s its elements at
                            // all, so popping one and freeing it the same way
                            // would hit the identical double free. The
                            // receiver's own registered plan already answers
                            // this (`Deep`/`Fields` means its elements were
                            // proven owned at construction; anything else,
                            // including no plan at all for a receiver this
                            // function cannot trace, means `Value` is the
                            // only safe choice).
                            //
                            // A `string[]` tracked by `string_array_ownership`
                            // proves the same thing without a registered plan,
                            // and proves it unconditionally: `emit_array_method`
                            // above has already normalized the receiver to mode
                            // `2` for a removal, precisely so the element leaving
                            // the array is an allocation rather than one of the
                            // literal's `.rodata` pointers. The promotion runs
                            // before this decision, so by here there is no
                            // static-element case left to guard against.
                            //
                            // The async frame keeps that same mode byte in a
                            // registry of its own, because an async local does
                            // not live in the scope stack the synchronous one
                            // walks. Asking only the synchronous registry made
                            // every `pop`/`shift` inside an `async` function fall
                            // to `Value`, which frees the box the element was
                            // moved into and leaves the element's own allocation
                            // behind, one leaked string per call, measured at
                            // 2400 bytes over 200 iterations.
                            let removal_root = matches!(method, "pop" | "shift")
                                .then(|| tyrus_core::ast::place_root_ident(object))
                                .flatten();
                            let removal_transfers_element = match removal_root {
                                Some(name) => {
                                    matches!(
                                        self.owned_native_plan_for(name),
                                        Some(
                                            crate::ReleasePlan::Deep
                                                | crate::ReleasePlan::Fields(_)
                                        )
                                    ) || self.string_array_ownership_slot(name).is_some()
                                        || self.async_frame_string_array_ownership(name).is_some()
                                }
                                None => false,
                            };
                            let plan = if removal_transfers_element {
                                crate::ReleasePlan::Deep
                            } else {
                                crate::ReleasePlan::Value
                            };
                            self.record_owned_native_result_with(result, ty, plan);
                        }
                        _ => {}
                    }
                }
            }
            return Ok(result);
        }

        // A literal union of strings has every method a `string` has; the
        // receiver is materialized from the tag inside `emit_string_method`.
        let receiver_is_string = matches!(self.expr_type_hint(object), Some(Type::Str))
            || self
                .expr_type_hint(object)
                .and_then(|ty| self.payload_free_union_underlying(&ty))
                .is_some_and(|(_, underlying)| matches!(underlying, Type::Str));
        if receiver_is_string {
            let result = self.emit_string_method(object, method, args)?;
            // A method that builds a fresh string hands its allocation to the
            // caller. Recording that here is what lets the value be released
            // when it goes out of scope; without it every such call leaked, and
            // in a loop the leak grew with the iteration count.
            //
            // The list is explicit rather than "everything returning a string",
            // because a method that returns a borrowed or static pointer must
            // never be freed.
            if string_method_allocates(method) {
                self.record_owned_native_result(result, Type::Str);
            }
            // `split` and `graphemes` hand back an array: the buffer and every
            // element string belong to the caller.
            if matches!(method, "split" | "graphemes") {
                self.record_owned_native_result(result, Type::Array(Box::new(Type::Str)));
            }
            // `chars` builds a fresh array of `char` (Copy, but the buffer
            // itself is still a fresh allocation), never optional, unlike
            // `match`/`exec`, which register themselves inline where their
            // `Optional` box is built.
            if method == "chars" {
                self.record_owned_native_result(result, Type::Array(Box::new(Type::Char)));
            }
            // `matchAll` builds a fresh `string[][]` of freshly-`CString`'d
            // captures, sharing `tyrus_regex_exec_all` with `execAll`
            // above, never optional (an empty array stands in for "no
            // matches").
            if method == "matchAll" {
                self.record_owned_native_result(
                    result,
                    Type::Array(Box::new(Type::Array(Box::new(Type::Str)))),
                );
            }
            return Ok(result);
        }

        if matches!(self.expr_type_hint(object), Some(Type::Named(ref name)) if name == "HttpRouter")
        {
            return self.emit_http_router_method(object, method, args);
        }

        if matches!(self.expr_type_hint(object), Some(Type::Named(ref name)) if name == "HttpServer")
        {
            return self.emit_http_server_method(object, method);
        }

        if matches!(self.expr_type_hint(object), Some(Type::Named(ref name)) if name == "WebSocket")
        {
            let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
            let socket = self.emit_expr(object)?.into_pointer_value();
            match method {
                "stream" if args.is_empty() => {
                    let function = self.declare_libc_fn(
                        "tyrus_websocket_stream_duplex",
                        &[pointer.into()],
                        Some(pointer.into()),
                    );
                    return self
                        .builder
                        .build_call(function, &[socket.into()], "websocket.stream")
                        .map_err(|error| error.to_string())?
                        .try_as_basic_value()
                        .basic()
                        .ok_or_else(|| "internal: WebSocket.stream returned nothing".to_string());
                }
                "receive" if args.is_empty() => {
                    let function = self.declare_libc_fn(
                        "tyrus_websocket_receive",
                        &[pointer.into()],
                        Some(pointer.into()),
                    );
                    return self
                        .builder
                        .build_call(function, &[socket.into()], "websocket.receive")
                        .map_err(|error| error.to_string())?
                        .try_as_basic_value()
                        .basic()
                        .ok_or_else(|| {
                            "internal: WebSocket.receive did not return a value".to_string()
                        });
                }
                "close" if args.len() <= 2 => {
                    let i32_type = self.context.i32_type();
                    // `-1` stands for an omitted code and a null string for an
                    // omitted reason; the runtime reads them as `1000` and `""`.
                    let code = match args.first() {
                        Some(code) => self.emit_expr_as(code, &Type::I32)?.into_int_value(),
                        None => i32_type.const_int((-1_i64) as u64, true),
                    };
                    let reason = match args.get(1) {
                        Some(reason) => self.emit_expr_as(reason, &Type::Str)?.into_struct_value(),
                        None => self.llvm_type(&Type::Str).into_struct_type().const_zero(),
                    };
                    let function = self.declare_libc_fn(
                        "tyrus_websocket_close",
                        &[pointer.into(), i32_type.into(), self.string_abi_type()],
                        Some(pointer.into()),
                    );
                    let promise = self
                        .builder
                        .build_call(
                            function,
                            &[socket.into(), code.into(), reason.into()],
                            "websocket.close",
                        )
                        .map_err(|error| error.to_string())?
                        .try_as_basic_value()
                        .basic()
                        .ok_or("internal: WebSocket.close did not return a promise")?;
                    if let Some(argument) = args.get(1) {
                        self.emit_native_string_argument_release(reason, argument)?;
                    }
                    return Ok(promise);
                }
                "sendText" if args.len() == 1 => {
                    let text = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
                    let function = self.declare_libc_fn(
                        "tyrus_websocket_send_text",
                        &[pointer.into(), self.string_abi_type()],
                        Some(pointer.into()),
                    );
                    let promise = self
                        .builder
                        .build_call(
                            function,
                            &[socket.into(), text.into()],
                            "websocket.sendText",
                        )
                        .map_err(|error| error.to_string())?
                        .try_as_basic_value()
                        .basic()
                        .ok_or("internal: WebSocket.sendText did not return a promise")?;
                    // The runtime copied the text before returning.
                    self.emit_native_string_argument_release(text, &args[0])?;
                    return Ok(promise);
                }
                "sendBytes" if args.len() == 1 => {
                    let array_type = Type::Array(Box::new(Type::U8));
                    let slot = self
                        .builder
                        .build_alloca(self.llvm_type(&array_type), "websocket.sendBytes.data")
                        .map_err(|error| error.to_string())?;
                    let data = self.emit_expr_as(&args[0], &array_type)?;
                    self.builder
                        .build_store(slot, data)
                        .map_err(|error| error.to_string())?;
                    let function = self.declare_libc_fn(
                        "tyrus_websocket_send_bytes",
                        &[pointer.into(), pointer.into()],
                        Some(pointer.into()),
                    );
                    let promise = self
                        .builder
                        .build_call(
                            function,
                            &[socket.into(), slot.into()],
                            "websocket.sendBytes",
                        )
                        .map_err(|error| error.to_string())?
                        .try_as_basic_value()
                        .basic()
                        .ok_or("internal: WebSocket.sendBytes did not return a promise")?;
                    // The runtime copied the bytes before returning, so an array
                    // built for this call has no reader left.
                    self.emit_async_cleanup_source_expression(data, &array_type, &args[0])?;
                    return Ok(promise);
                }
                "protocol" if args.is_empty() => {
                    let function = self.declare_libc_fn(
                        "tyrus_websocket_protocol",
                        &[pointer.into()],
                        Some(self.string_abi_type()),
                    );
                    let protocol = self
                        .builder
                        .build_call(function, &[socket.into()], "websocket.protocol")
                        .map_err(|error| error.to_string())?
                        .try_as_basic_value()
                        .basic()
                        .ok_or("internal: WebSocket.protocol did not return a string")?;
                    // The runtime allocates the answer, as it does for a TCP
                    // address, so the caller owns it.
                    self.record_owned_native_result(protocol, Type::Str);
                    return Ok(protocol);
                }
                "closeCode" if args.is_empty() => {
                    let function = self.declare_libc_fn(
                        "tyrus_websocket_close_code",
                        &[pointer.into()],
                        Some(pointer.into()),
                    );
                    let code = self
                        .builder
                        .build_call(function, &[socket.into()], "websocket.closeCode")
                        .map_err(|error| error.to_string())?
                        .try_as_basic_value()
                        .basic()
                        .ok_or("internal: WebSocket.closeCode did not return a value")?;
                    self.record_owned_native_result(code, Type::Optional(Box::new(Type::I32)));
                    return Ok(code);
                }
                _ => return Err(format!("error: unsupported WebSocket method `{method}`")),
            }
        }

        if matches!(self.expr_type_hint(object), Some(Type::Named(ref name)) if name == "ChildProcess")
        {
            if !args.is_empty() {
                return Err(format!("error: ChildProcess.{method} expects 0 arguments"));
            }
            let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
            let child = self.emit_expr(object)?.into_pointer_value();
            let symbol = match method {
                "wait" => "tyrus_child_process_wait",
                "kill" => "tyrus_child_process_kill",
                _ => return Err(format!("error: unsupported ChildProcess method `{method}`")),
            };
            let function = self.declare_libc_fn(symbol, &[pointer.into()], Some(pointer.into()));
            return self
                .builder
                .build_call(function, &[child.into()], &format!("process.{method}"))
                .map_err(|error| error.to_string())?
                .try_as_basic_value()
                .basic()
                .ok_or_else(|| format!("internal: ChildProcess.{method} did not return a value"));
        }

        if matches!(&self.expr_type_hint(object), Some(Type::Named(name)) if name == "FSWatcher")
            && method == "close"
            && args.is_empty()
        {
            let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
            let watcher = self.emit_expr(object)?.into_pointer_value();
            let fn_val = self.declare_libc_fn("tyrus_fs_watcher_close", &[ptr_type.into()], None);
            self.builder
                .build_call(fn_val, &[watcher.into()], "fs_watcher_close")
                .unwrap();
            return Ok(self.context.bool_type().const_zero().into());
        }

        if matches!(self.expr_type_hint(object), Some(Type::Named(ref name)) if name == "TcpStream")
        {
            let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
            let stream = self.emit_expr(object)?.into_pointer_value();
            match method {
                "close" if args.is_empty() => {
                    let close =
                        self.declare_libc_fn("tyrus_net_tcp_stream_close", &[pointer.into()], None);
                    self.builder
                        .build_call(close, &[stream.into()], "net.tcpStream.close")
                        .unwrap();
                    return Ok(self.context.bool_type().const_zero().into());
                }
                "stream" if args.is_empty() => {
                    let duplex = self.declare_libc_fn(
                        "tyrus_net_tcp_stream_duplex",
                        &[pointer.into()],
                        Some(pointer.into()),
                    );
                    return self
                        .builder
                        .build_call(duplex, &[stream.into()], "net.tcpStream.stream")
                        .map_err(|error| error.to_string())?
                        .try_as_basic_value()
                        .basic()
                        .ok_or_else(|| "internal: TcpStream.stream returned nothing".to_string());
                }
                "read" if args.len() == 1 || args.len() == 2 => {
                    let max_bytes = self.emit_expr_as(&args[0], &Type::U32)?;
                    let timeout = if args.len() == 2 {
                        self.emit_expr_as(&args[1], &Type::Optional(Box::new(Type::U64)))?
                    } else {
                        pointer.const_null().into()
                    };
                    let read = self.declare_libc_fn(
                        "tyrus_net_tcp_stream_read",
                        &[
                            pointer.into(),
                            self.context.i32_type().into(),
                            pointer.into(),
                        ],
                        Some(pointer.into()),
                    );
                    let result = self
                        .builder
                        .build_call(
                            read,
                            &[stream.into(), max_bytes.into(), timeout.into()],
                            "net.tcpStream.read",
                        )
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap();
                    if args.len() == 2 {
                        self.release_borrowed_optional_argument(&args[1], timeout);
                    }
                    return Ok(result);
                }
                "write" if args.len() == 1 || args.len() == 2 => {
                    let array_ty = self.llvm_type(&Type::Array(Box::new(Type::U8)));
                    let slot = self
                        .builder
                        .build_alloca(array_ty, "net.tcpStream.write.data")
                        .unwrap();
                    let data = self.emit_expr_as(&args[0], &Type::Array(Box::new(Type::U8)))?;
                    self.builder.build_store(slot, data).unwrap();
                    let timeout = if args.len() == 2 {
                        self.emit_expr_as(&args[1], &Type::Optional(Box::new(Type::U64)))?
                    } else {
                        pointer.const_null().into()
                    };
                    let write = self.declare_libc_fn(
                        "tyrus_net_tcp_stream_write",
                        &[pointer.into(), pointer.into(), pointer.into()],
                        Some(pointer.into()),
                    );
                    let result = self
                        .builder
                        .build_call(
                            write,
                            &[stream.into(), slot.into(), timeout.into()],
                            "net.tcpStream.write",
                        )
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap();
                    if args.len() == 2 {
                        self.release_borrowed_optional_argument(&args[1], timeout);
                    }
                    return Ok(result);
                }
                "shutdown" if args.is_empty() => {
                    let shutdown = self.declare_libc_fn(
                        "tyrus_net_tcp_stream_shutdown",
                        &[pointer.into()],
                        Some(pointer.into()),
                    );
                    return Ok(self
                        .builder
                        .build_call(shutdown, &[stream.into()], "net.tcpStream.shutdown")
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap());
                }
                "localAddress" | "peerAddress" if args.is_empty() => {
                    let symbol = if method == "localAddress" {
                        "tyrus_net_tcp_stream_local_address"
                    } else {
                        "tyrus_net_tcp_stream_peer_address"
                    };
                    // The handle stays a pointer; the address it answers with is
                    // a `string` value.
                    let address = self.declare_libc_fn(
                        symbol,
                        &[pointer.into()],
                        Some(self.string_abi_type()),
                    );
                    let result = self
                        .builder
                        .build_call(address, &[stream.into()], "net.tcpStream.address")
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap();
                    self.record_owned_native_result(result, Type::Str);
                    return Ok(result);
                }
                _ => {}
            }
        }

        // `fetch.get(url)`, `fetch.post(url, options)`. The verb decides the
        // method and everything else is the same request, so this reaches the
        // one entry point rather than a second one beside it.
        if let ExprKind::Ident(name) = object.kind() {
            // The import target, not the source spelling: by the time an
            // expression reaches code generation the module loader has replaced
            // `fetch` with the symbol it resolves to. A local shadowing the
            // name never becomes this one.
            if name == "__tyrus_http_fetch" {
                if method == "stream" {
                    if args.is_empty() || args.len() > 2 {
                        return Err(format!(
                            "error: `fetch.stream` expects 1 to 2 argument(s), found {}",
                            args.len()
                        ));
                    }
                    let url = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
                    let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                    let options = match args.get(1) {
                        Some(options) => self.emit_fetch_options(Some(options), None)?,
                        None => pointer.const_null(),
                    };
                    let fetch = self.declare_libc_fn(
                        "tyrus_http_fetch_stream",
                        &[self.string_abi_type(), pointer.into()],
                        Some(pointer.into()),
                    );
                    let promise = self
                        .builder
                        .build_call(fetch, &[url.into(), options.into()], "http.fetch.stream")
                        .map_err(|error| error.to_string())?
                        .try_as_basic_value()
                        .basic()
                        .ok_or("internal: `fetch.stream` did not return a promise")?;
                    self.emit_native_string_argument_release(url, &args[0])?;
                    return Ok(promise);
                }
                if let Some(verb_method) = tyrus_core::http_body::fetch_verb_method(method) {
                    if args.is_empty() || args.len() > 2 {
                        return Err(format!(
                            "error: `fetch.{method}` expects 1 to 2 argument(s), found {}",
                            args.len()
                        ));
                    }
                    let url = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
                    let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                    let options = self.emit_fetch_options(args.get(1), Some(verb_method))?;
                    let fetch = self.declare_libc_fn(
                        "tyrus_http_fetch",
                        &[self.string_abi_type(), pointer.into()],
                        Some(pointer.into()),
                    );
                    let promise = self
                        .builder
                        .build_call(fetch, &[url.into(), options.into()], "http.fetch.verb")
                        .map_err(|error| error.to_string())?
                        .try_as_basic_value()
                        .basic()
                        .ok_or("internal: `fetch` did not return a promise")?;
                    self.emit_native_string_argument_release(url, &args[0])?;
                    return Ok(promise);
                }
            }
        }

        if matches!(self.expr_type_hint(object), Some(Type::Named(ref name)) if name == "HttpClientResponse")
        {
            let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
            let response = self.emit_expr(object)?.into_pointer_value();
            match method {
                "status" if args.is_empty() => {
                    let status = self.declare_libc_fn(
                        "tyrus_http_client_response_status",
                        &[pointer.into()],
                        Some(self.context.i32_type().into()),
                    );
                    return Ok(self
                        .builder
                        .build_call(status, &[response.into()], "http.response.status")
                        .map_err(|error| error.to_string())?
                        .try_as_basic_value()
                        .basic()
                        .ok_or("internal: response status returned nothing")?);
                }
                "ok" if args.is_empty() => {
                    let ok = self.declare_libc_fn(
                        "tyrus_http_client_response_ok",
                        &[pointer.into()],
                        Some(self.context.bool_type().into()),
                    );
                    return Ok(self
                        .builder
                        .build_call(ok, &[response.into()], "http.response.ok")
                        .map_err(|error| error.to_string())?
                        .try_as_basic_value()
                        .basic()
                        .ok_or("internal: response ok returned nothing")?);
                }
                "text" if args.is_empty() => {
                    let text = self.declare_libc_fn(
                        "tyrus_http_client_response_text",
                        &[pointer.into()],
                        Some(self.string_abi_type()),
                    );
                    let result = self
                        .builder
                        .build_call(text, &[response.into()], "http.response.text")
                        .map_err(|error| error.to_string())?
                        .try_as_basic_value()
                        .basic()
                        .ok_or("internal: response text returned nothing")?;
                    self.record_owned_native_result(result, Type::Str);
                    return Ok(result);
                }
                "header" if args.len() == 1 => {
                    let name = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
                    // The runtime hands back the `string?` already boxed: a
                    // null pointer for a header the response did not carry, and
                    // a box that owns its text otherwise. Building that here
                    // meant branching on a null string and deciding who frees
                    // it, and the two attempts got opposite halves of that
                    // wrong, one reading freed memory and one freeing twice.
                    let header = self.declare_libc_fn(
                        "tyrus_http_client_response_header",
                        &[pointer.into(), self.string_abi_type()],
                        Some(pointer.into()),
                    );
                    let result = self
                        .builder
                        .build_call(
                            header,
                            &[response.into(), name.into()],
                            "http.response.header",
                        )
                        .map_err(|error| error.to_string())?
                        .try_as_basic_value()
                        .basic()
                        .ok_or("internal: response header returned nothing")?;
                    // The box and the text inside it are the caller's now.
                    // Without this each header read leaked both, once per
                    // request, which a server calling one is a program that
                    // grows until it is killed.
                    self.record_owned_native_result(result, Type::Optional(Box::new(Type::Str)));
                    return Ok(result);
                }
                "bytes" if args.is_empty() => {
                    let array_type = self
                        .llvm_type(&Type::Array(Box::new(Type::U8)))
                        .into_struct_type();
                    let output = self.entry_alloca(array_type, "http.response.bytes")?;
                    let bytes = self.declare_libc_fn(
                        "tyrus_http_client_response_bytes",
                        &[pointer.into(), pointer.into()],
                        None,
                    );
                    self.builder
                        .build_call(
                            bytes,
                            &[response.into(), output.into()],
                            "http.response.bytes.copy",
                        )
                        .map_err(|error| error.to_string())?;
                    return self
                        .builder
                        .build_load(array_type, output, "http.response.bytes.value")
                        .map_err(|error| error.to_string());
                }
                "json" => {
                    let [Type::Named(type_name)] = type_args else {
                        return Err(
                            "internal: `json` reaches code generation with its interface named"
                                .to_string(),
                        );
                    };
                    // The body as text, then the same decoder a
                    // `T.fromJson(text)` runs. One reader, so a response and a
                    // string carrying the same document cannot disagree about
                    // what it says, nor about which field is wrong when it is.
                    let text = self.declare_libc_fn(
                        "tyrus_http_client_response_text",
                        &[pointer.into()],
                        Some(self.string_abi_type()),
                    );
                    let body = self
                        .builder
                        .build_call(text, &[response.into()], "http.response.json.text")
                        .map_err(|error| error.to_string())?
                        .try_as_basic_value()
                        .basic()
                        .ok_or("internal: response text returned nothing")?
                        .into_struct_value();
                    let decoded = self.emit_automatic_json_decode_value(type_name, body)?;
                    // The rendered text was built for this call and nothing
                    // else holds it; what the program keeps is the decoded
                    // value. Released as the `string` it is: freeing only the
                    // buffer left the value's own bookkeeping behind, one
                    // allocation per request.
                    self.emit_string_release(body)?;
                    self.record_owned_native_result(
                        decoded,
                        Type::Result {
                            success: Box::new(Type::Named(type_name.clone())),
                            error: Box::new(Type::Named("JsonError".to_string())),
                        },
                    );
                    return Ok(decoded);
                }
                "close" if args.is_empty() => {
                    let free = self.declare_libc_fn(
                        "tyrus_http_client_response_free",
                        &[pointer.into()],
                        None,
                    );
                    self.builder
                        .build_call(free, &[response.into()], "http.response.close")
                        .map_err(|error| error.to_string())?;
                    // Closing gives the response up, so the frame must stop
                    // owning it: the drop glue releases whatever the slot still
                    // holds, and leaving the handle there frees it a second
                    // time. Writing the null back also makes a second `close()`
                    // harmless, which is what a program that closes on more
                    // than one path ends up doing.
                    if let ExprKind::Ident(name) = object.kind() {
                        if let Some((slot, _)) = self.async_frame_slot(name) {
                            self.builder
                                .build_store(slot, pointer.const_null())
                                .map_err(|error| error.to_string())?;
                            self.mark_async_frame_value_initialized(name, false);
                        }
                    }
                    return Ok(self.context.i32_type().const_zero().into());
                }
                _ => {}
            }
        }

        if matches!(self.expr_type_hint(object), Some(Type::Named(ref name)) if name == "HttpClientStreamResponse")
        {
            let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
            let response = self.emit_expr(object)?.into_pointer_value();
            match method {
                "status" if args.is_empty() => {
                    let status = self.declare_libc_fn(
                        "tyrus_http_client_stream_response_status",
                        &[pointer.into()],
                        Some(self.context.i32_type().into()),
                    );
                    return Ok(self
                        .builder
                        .build_call(status, &[response.into()], "http.stream_response.status")
                        .map_err(|error| error.to_string())?
                        .try_as_basic_value()
                        .basic()
                        .ok_or("internal: streamed response status returned nothing")?);
                }
                "ok" if args.is_empty() => {
                    let ok = self.declare_libc_fn(
                        "tyrus_http_client_stream_response_ok",
                        &[pointer.into()],
                        Some(self.context.bool_type().into()),
                    );
                    return Ok(self
                        .builder
                        .build_call(ok, &[response.into()], "http.stream_response.ok")
                        .map_err(|error| error.to_string())?
                        .try_as_basic_value()
                        .basic()
                        .ok_or("internal: streamed response ok returned nothing")?);
                }
                "header" if args.len() == 1 => {
                    let name = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
                    let header = self.declare_libc_fn(
                        "tyrus_http_client_stream_response_header",
                        &[pointer.into(), self.string_abi_type()],
                        Some(pointer.into()),
                    );
                    let result = self
                        .builder
                        .build_call(
                            header,
                            &[response.into(), name.into()],
                            "http.stream_response.header",
                        )
                        .map_err(|error| error.to_string())?
                        .try_as_basic_value()
                        .basic()
                        .ok_or("internal: streamed response header returned nothing")?;
                    self.record_owned_native_result(result, Type::Optional(Box::new(Type::Str)));
                    return Ok(result);
                }
                "stream" if args.is_empty() => {
                    let stream = self.declare_libc_fn(
                        "tyrus_http_client_stream_response_stream",
                        &[pointer.into()],
                        Some(pointer.into()),
                    );
                    return self
                        .builder
                        .build_call(stream, &[response.into()], "http.stream_response.stream")
                        .map_err(|error| error.to_string())?
                        .try_as_basic_value()
                        .basic()
                        .ok_or("internal: streamed response body returned nothing".to_string());
                }
                "close" if args.is_empty() => {
                    let free = self.declare_libc_fn(
                        "tyrus_http_client_stream_response_free",
                        &[pointer.into()],
                        None,
                    );
                    self.builder
                        .build_call(free, &[response.into()], "http.stream_response.close")
                        .map_err(|error| error.to_string())?;
                    if let ExprKind::Ident(name) = object.kind() {
                        if let Some((slot, _)) = self.async_frame_slot(name) {
                            self.builder
                                .build_store(slot, pointer.const_null())
                                .map_err(|error| error.to_string())?;
                            self.mark_async_frame_value_initialized(name, false);
                        }
                    }
                    return Ok(self.context.i32_type().const_zero().into());
                }
                _ => {}
            }
        }

        if matches!(self.expr_type_hint(object), Some(Type::Named(ref name)) if name == "TcpListener")
        {
            let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
            let listener = self.emit_expr(object)?.into_pointer_value();
            match method {
                "accept" if args.is_empty() || args.len() == 1 => {
                    let timeout = if args.len() == 1 {
                        self.emit_expr_as(&args[0], &Type::Optional(Box::new(Type::U64)))?
                    } else {
                        pointer.const_null().into()
                    };
                    let accept = self.declare_libc_fn(
                        "tyrus_net_tcp_listener_accept",
                        &[pointer.into(), pointer.into()],
                        Some(pointer.into()),
                    );
                    let result = self
                        .builder
                        .build_call(
                            accept,
                            &[listener.into(), timeout.into()],
                            "net.tcpListener.accept",
                        )
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap();
                    if args.len() == 1 {
                        self.release_borrowed_optional_argument(&args[0], timeout);
                    }
                    return Ok(result);
                }
                "localAddress" if args.is_empty() => {
                    let address = self.declare_libc_fn(
                        "tyrus_net_tcp_listener_local_address",
                        &[pointer.into()],
                        Some(self.string_abi_type()),
                    );
                    let result = self
                        .builder
                        .build_call(address, &[listener.into()], "net.tcpListener.localAddress")
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap();
                    self.record_owned_native_result(result, Type::Str);
                    return Ok(result);
                }
                "close" if args.is_empty() => {
                    let close = self.declare_libc_fn(
                        "tyrus_net_tcp_listener_close",
                        &[pointer.into()],
                        None,
                    );
                    self.builder
                        .build_call(close, &[listener.into()], "net.tcpListener.close")
                        .unwrap();
                    return Ok(self.context.bool_type().const_zero().into());
                }
                _ => {}
            }
        }

        if matches!(self.expr_type_hint(object), Some(Type::Named(ref name)) if name == "UdpSocket")
        {
            let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
            let socket = self.emit_expr(object)?.into_pointer_value();
            match method {
                "sendTo" if args.len() == 2 || args.len() == 3 => {
                    let array_ty = self.llvm_type(&Type::Array(Box::new(Type::U8)));
                    let slot = self
                        .builder
                        .build_alloca(array_ty, "net.udp.send.data")
                        .unwrap();
                    let data = self.emit_expr_as(&args[0], &Type::Array(Box::new(Type::U8)))?;
                    self.builder.build_store(slot, data).unwrap();
                    let address = self.emit_expr_as(&args[1], &Type::Str)?.into_struct_value();
                    let timeout = if args.len() == 3 {
                        self.emit_expr_as(&args[2], &Type::Optional(Box::new(Type::U64)))?
                    } else {
                        pointer.const_null().into()
                    };
                    let send = self.declare_libc_fn(
                        "tyrus_net_udp_send_to",
                        &[
                            pointer.into(),
                            pointer.into(),
                            self.string_abi_type(),
                            pointer.into(),
                        ],
                        Some(pointer.into()),
                    );
                    let result = self
                        .builder
                        .build_call(
                            send,
                            &[socket.into(), slot.into(), address.into(), timeout.into()],
                            "net.udp.sendTo",
                        )
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap();
                    if args.len() == 3 {
                        self.release_borrowed_optional_argument(&args[2], timeout);
                    }
                    return Ok(result);
                }
                "receiveFrom" if args.len() == 1 || args.len() == 2 => {
                    let max_bytes = self.emit_expr_as(&args[0], &Type::U32)?;
                    let timeout = if args.len() == 2 {
                        self.emit_expr_as(&args[1], &Type::Optional(Box::new(Type::U64)))?
                    } else {
                        pointer.const_null().into()
                    };
                    let receive = self.declare_libc_fn(
                        "tyrus_net_udp_receive_from",
                        &[
                            pointer.into(),
                            self.context.i32_type().into(),
                            pointer.into(),
                        ],
                        Some(pointer.into()),
                    );
                    let result = self
                        .builder
                        .build_call(
                            receive,
                            &[socket.into(), max_bytes.into(), timeout.into()],
                            "net.udp.receiveFrom",
                        )
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap();
                    if args.len() == 2 {
                        self.release_borrowed_optional_argument(&args[1], timeout);
                    }
                    return Ok(result);
                }
                "setBroadcast" if args.len() == 1 => {
                    let enabled = self.emit_expr_as(&args[0], &Type::Bool)?;
                    let set_broadcast = self.declare_libc_fn(
                        "tyrus_net_udp_set_broadcast",
                        &[pointer.into(), self.context.bool_type().into()],
                        Some(pointer.into()),
                    );
                    return Ok(self
                        .builder
                        .build_call(
                            set_broadcast,
                            &[socket.into(), enabled.into()],
                            "net.udp.setBroadcast",
                        )
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap());
                }
                "setTtl" if args.len() == 1 => {
                    let ttl = self.emit_expr_as(&args[0], &Type::U32)?;
                    let set_ttl = self.declare_libc_fn(
                        "tyrus_net_udp_set_ttl",
                        &[pointer.into(), self.context.i32_type().into()],
                        Some(pointer.into()),
                    );
                    return Ok(self
                        .builder
                        .build_call(set_ttl, &[socket.into(), ttl.into()], "net.udp.setTtl")
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap());
                }
                "localAddress" if args.is_empty() => {
                    let address = self.declare_libc_fn(
                        "tyrus_net_udp_local_address",
                        &[pointer.into()],
                        Some(self.string_abi_type()),
                    );
                    let result = self
                        .builder
                        .build_call(address, &[socket.into()], "net.udp.localAddress")
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap();
                    self.record_owned_native_result(result, Type::Str);
                    return Ok(result);
                }
                "close" if args.is_empty() => {
                    let close =
                        self.declare_libc_fn("tyrus_net_udp_close", &[pointer.into()], None);
                    self.builder
                        .build_call(close, &[socket.into()], "net.udp.close")
                        .unwrap();
                    return Ok(self.context.bool_type().const_zero().into());
                }
                _ => {}
            }
        }

        if let Some(result) = self.emit_http_reply_method(object, method, args) {
            return result;
        }

        if matches!(self.expr_type_hint(object), Some(Type::Regex)) {
            return self.emit_regex_method(object, method, args);
        }

        // Crypto namespace method calls (e.g., `digest.sha256(data)`, `cipher.aes.encrypt(...)`).
        if let Some(result) = self.emit_crypto_namespace_method(object, method, type_args, args) {
            return result;
        }

        // A function-typed field is callable directly (`obj.onClick(x)`): load
        // the field's function value and call it indirectly.
        // Algorithm module types, `uf.find(x)`, `bh.push(x)`, etc.
        if let Some(ty) = self.expr_type_hint(object) {
            let is_algorithm = matches!(
                transparent_codegen_type(&ty),
                Type::BinaryHeap(_)
                    | Type::BinomialHeap(_)
                    | Type::UnionFind(_)
                    | Type::Counter(_)
                    | Type::Deque(_)
                    | Type::FenwickTree
                    | Type::BubbleSort
                    | Type::SegmentTree
                    | Type::SparseTable
                    | Type::SegmentTreeLazy
                    | Type::BitSet
                    | Type::Trie
                    | Type::BloomFilter
                    | Type::SuffixTree
                    | Type::Lca
                    | Type::Hld
                    | Type::Centroid
                    | Type::LinkedList(_)
                    | Type::DoubleLinkedList(_)
                    | Type::AvlTree(_)
                    | Type::RedBlackTree(_)
                    | Type::SplayTree(_)
                    | Type::Treap(_)
                    | Type::SortedSet(_)
                    | Type::SkipList(_)
                    | Type::SortedMap(_, _)
                    | Type::Graph(_, _)
            );
            if is_algorithm {
                if let Some(result) = self.emit_algorithm_method_call(object, method, args) {
                    return result;
                }
            }
        }

        if let Some((params, ret)) = self.method_field_signature(object, method) {
            let closure = self.emit_expr(&Expr::synthetic(ExprKind::FieldAccess {
                object: Box::new(object.clone()),
                field: method.to_string(),
            }))?;
            let mut arg_values = Vec::with_capacity(args.len());
            for arg in args {
                arg_values.push(self.emit_expr(arg)?);
            }
            let result = self.emit_closure_call(closure, &params, &ret, &arg_values)?;
            return Ok(result.unwrap_or_else(|| self.context.i32_type().const_zero().into()));
        }

        Err(format!("error: unknown method call `{object:?}.{method}`"))
    }

    /// Lowers a checked `pick()`/`omit()` call to fixed struct offsets. The
    /// keys are compile-time strings, so neither operation needs a runtime
    /// field table or a string comparison.
    fn emit_object_projection_method(
        &mut self,
        object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> Result<Option<BasicValueEnum<'ctx>>, String> {
        let Some(source_type) = self.expr_type_hint(object) else {
            return Ok(None);
        };
        let Some(source_fields) = self.declared_fields(&source_type) else {
            return Ok(None);
        };
        let Some(keys) = args.first().and_then(|argument| {
            static_object_projection_keys(argument, self.expr_type_hint(argument))
        }) else {
            return Err(format!(
                "internal: checked object `{method}` projection has no static keys"
            ));
        };
        let target_fields = source_fields
            .iter()
            .filter(|field| {
                let selected = keys.iter().any(|key| key == &field.name);
                if method == "pick" {
                    selected
                } else {
                    !selected
                }
            })
            .cloned()
            .collect::<Vec<_>>();
        let target_type = Type::Object(target_fields.clone());
        let target_llvm_type = self.llvm_type(&target_type).into_struct_type();
        let target_slot = self.entry_alloca(target_llvm_type, "object.projection")?;
        let source = self.emit_expr(object)?.into_struct_value();

        for target_field in &target_fields {
            let source_index = self
                .struct_field_index(&source_type, &target_field.name)
                .ok_or_else(|| {
                    format!(
                        "internal: object projection source has no field `{}`",
                        target_field.name
                    )
                })?;
            let target_index = self
                .struct_field_index(&target_type, &target_field.name)
                .ok_or_else(|| {
                    format!(
                        "internal: object projection target has no field `{}`",
                        target_field.name
                    )
                })?;
            let field_type = self.resolve_type(&field_storage_type(target_field));
            let field_value = self
                .builder
                .build_extract_value(source, source_index, "object.projection.field")
                .map_err(|error| error.to_string())?;
            let field_slot = self
                .builder
                .build_struct_gep(
                    target_llvm_type,
                    target_slot,
                    target_index,
                    "object.projection.field.slot",
                )
                .map_err(|error| error.to_string())?;
            self.emit_async_clone_value_into(field_slot, field_value, &field_type)?;
        }

        let result = self
            .builder
            .build_load(target_llvm_type, target_slot, "object.projection.result")
            .map_err(|error| error.to_string())?;
        if self.async_owned_value_supported(&target_type) {
            self.record_owned_native_result(result, target_type);
        }
        Ok(Some(result))
    }

    /// The extension method `object.method(...)` dispatches to, resolved
    /// read-only from static types, the same lookup `emit_method_call`
    /// performs before synthesizing its `FnCall`.
    pub(super) fn extension_method_for(
        &self,
        object: &Expr,
        method: &str,
    ) -> Option<&ExtensionMethod> {
        let object_type = self
            .expr_type_hint(object)
            .map(|ty| self.resolve_type(&ty))?;
        self.extension_methods.iter().rev().find(|extension| {
            extension.name == method && self.resolve_type(&extension.target) == object_type
        })
    }

    /// Resolves a Phase 2 automatic method for a user-declared nominal data
    /// interface. Explicit extension methods are selected first by the caller.
    pub(super) fn automatic_data_method_for(
        &self,
        object: &Expr,
        method: &str,
    ) -> Option<(
        tyrus_core::automatic_data_methods::AutomaticDataMethod,
        Type,
    )> {
        let automatic = tyrus_core::automatic_data_methods::AutomaticDataMethod::instance(method)?;
        if !matches!(
            automatic,
            tyrus_core::automatic_data_methods::AutomaticDataMethod::Copy
                | tyrus_core::automatic_data_methods::AutomaticDataMethod::Debug
                | tyrus_core::automatic_data_methods::AutomaticDataMethod::Eq
                | tyrus_core::automatic_data_methods::AutomaticDataMethod::JsonEncode
        ) {
            return None;
        }
        let receiver = self.resolve_type(&self.expr_type_hint(object)?);
        let Type::Named(name) = &receiver else {
            return None;
        };
        self.declared_interfaces
            .contains_key(name)
            .then_some((automatic, receiver))
    }

    fn emit_automatic_debug(
        &mut self,
        value: BasicValueEnum<'ctx>,
        ty: &Type,
    ) -> Result<StructValue<'ctx>, String> {
        let resolved = self.resolve_type(ty);
        let fields = match transparent_codegen_type(&resolved) {
            Type::Named(name) => self.declared_fields_with_index(&resolved).ok_or_else(|| {
                format!("internal: automatic debug cannot find interface `{name}`")
            })?,
            Type::Object(fields) => fields
                .iter()
                .enumerate()
                .map(|(index, field)| (index as u32, field.clone()))
                .collect(),
            _ => {
                return Err(format!(
                    "internal: automatic debug needs an object value, found `{ty}`"
                ));
            }
        };
        let object = value.into_struct_value();
        let mut pieces = vec![self.const_string("{ ")];
        let mut temporary_values = Vec::new();
        for (position, (index, field)) in fields.iter().enumerate() {
            if position > 0 {
                pieces.push(self.const_string(", "));
            }
            pieces.push(self.const_string(&format!("{}: ", field.name)));
            let field_value = self
                .builder
                .build_extract_value(object, *index, "automatic.debug.field")
                .map_err(|error| error.to_string())?;
            let field_ty = self.resolve_type(&field_storage_type(field));
            let (rendered, is_temporary) =
                self.emit_automatic_debug_value(field_value, &field_ty)?;
            pieces.push(rendered);
            if is_temporary {
                temporary_values.push(rendered);
            }
        }
        pieces.push(self.const_string(" }"));
        let result = self.emit_string_join(&pieces, "automatic.debug")?;
        for temporary in temporary_values {
            self.emit_string_release(temporary)?;
        }
        Ok(result)
    }

    pub(super) fn emit_automatic_json_encode(
        &mut self,
        value: StructValue<'ctx>,
        ty: &Type,
        pretty: bool,
    ) -> Result<StructValue<'ctx>, String> {
        // A named interface and a union variant's object type are the same
        // thing here: a list of fields read out of a struct value.
        let fields = self
            .declared_fields_with_index(ty)
            .ok_or_else(|| format!("error: `{ty}` has no fields to encode as a JSON object"))?;
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let create = self.declare_libc_fn("tyrus_json_builder_new", &[], Some(pointer.into()));
        let builder = self
            .builder
            .build_call(create, &[], "automatic.json.builder")
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: automatic JSON builder did not return a handle")?
            .into_pointer_value();
        for (index, field) in fields {
            let field_type = field_storage_type(&field);
            let field_value = self
                .builder
                .build_extract_value(value, index, "automatic.json.field")
                .map_err(|error| error.to_string())?;
            if let Type::Optional(inner) = transparent_codegen_type(&field_type) {
                let optional = field_value.into_pointer_value();
                let function = self
                    .builder
                    .get_insert_block()
                    .and_then(|block| block.get_parent())
                    .ok_or("internal: automatic JSON encoding outside a function")?;
                let present = self
                    .context
                    .append_basic_block(function, "automatic.json.optional.encode");
                let next = self
                    .context
                    .append_basic_block(function, "automatic.json.optional.skip");
                let has_value = self
                    .builder
                    .build_is_not_null(optional, "automatic.json.optional.has_value")
                    .map_err(|error| error.to_string())?;
                self.builder
                    .build_conditional_branch(has_value, present, next)
                    .map_err(|error| error.to_string())?;
                self.builder.position_at_end(present);
                let inner_value = self
                    .builder
                    .build_load(
                        self.llvm_type(inner),
                        optional,
                        "automatic.json.optional.inner",
                    )
                    .map_err(|error| error.to_string())?;
                self.emit_automatic_json_builder_add(builder, &field.name, inner_value, inner)?;
                self.builder
                    .build_unconditional_branch(next)
                    .map_err(|error| error.to_string())?;
                self.builder.position_at_end(next);
                continue;
            }
            self.emit_automatic_json_builder_add(builder, &field.name, field_value, &field_type)?;
        }
        let finish = self.declare_libc_fn(
            if pretty {
                "tyrus_json_builder_finish_pretty"
            } else {
                "tyrus_json_builder_finish"
            },
            &[pointer.into()],
            Some(self.string_abi_type()),
        );
        let text = self
            .builder
            .build_call(finish, &[builder.into()], "automatic.json.finish")
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: automatic JSON builder did not return text")?
            .into_struct_value();
        let free = self.declare_libc_fn("tyrus_json_builder_free", &[pointer.into()], None);
        self.builder
            .build_call(free, &[builder.into()], "automatic.json.builder.free")
            .map_err(|error| error.to_string())?;
        Ok(text)
    }

    pub(super) fn emit_automatic_json_builder_add(
        &mut self,
        builder: PointerValue<'ctx>,
        field: &str,
        value: BasicValueEnum<'ctx>,
        ty: &Type,
    ) -> Result<(), String> {
        // Enums are nominal but travel as their declared scalar value. Handle
        // them before the general named-object arm, or an enum field is
        // mistaken for an interface with fields.
        if let Type::Named(name) = transparent_codegen_type(ty) {
            if let Some(repr) = self.http_schema_enum_repr(name) {
                return self.emit_automatic_json_builder_add(builder, field, value, &repr);
            }
        }
        match transparent_codegen_type(ty) {
            Type::Array(element) => {
                let text =
                    self.emit_automatic_json_array_encode(value.into_struct_value(), element)?;
                let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                let add = self.declare_libc_fn(
                    "tyrus_json_builder_add_raw",
                    &[
                        pointer.into(),
                        self.string_abi_type(),
                        self.string_abi_type(),
                    ],
                    Some(self.context.i32_type().into()),
                );
                let key = self.const_string_abi(field, "automatic.json.array.key");
                self.builder
                    .build_call(
                        add,
                        &[builder.into(), key.into(), text.into()],
                        "automatic.json.add_array",
                    )
                    .map_err(|error| error.to_string())?;
                self.emit_string_release(text)?;
                Ok(())
            }
            // A literal type carries its value in the type, but the struct
            // still stores it, so it renders as whatever primitive it is
            // written as.
            Type::Lit(literal) => {
                let underlying = self.lit_underlying_type(literal);
                return self.emit_automatic_json_builder_add(builder, field, value, &underlying);
            }
            // A discriminated union writes as the object its live variant
            // already is. There is no envelope: the discriminant is a field
            // like any other, and it is what tells a reader which variant the
            // object is.
            Type::Union(variants) => {
                let variants = variants.clone();
                let function = self
                    .builder
                    .get_insert_block()
                    .and_then(|block| block.get_parent())
                    .ok_or("internal: automatic JSON encoding outside a function")?;
                let union_ty = self.union_llvm_type(&variants);
                let slot = self.entry_alloca(union_ty, "automatic.json.union")?;
                self.builder
                    .build_store(slot, value)
                    .map_err(|error| error.to_string())?;
                let tag = self.load_union_tag(&variants, slot)?;
                let blocks = (0..variants.len())
                    .map(|index| {
                        self.context.append_basic_block(
                            function,
                            &format!("automatic.json.union.variant{index}"),
                        )
                    })
                    .collect::<Vec<_>>();
                let done = self
                    .context
                    .append_basic_block(function, "automatic.json.union.done");
                // Tag 0 is the default arm: every tag a union can hold names a
                // variant, so no arm is left for an impossible value.
                let cases = blocks
                    .iter()
                    .enumerate()
                    .skip(1)
                    .map(|(index, block)| {
                        (
                            self.context.i8_type().const_int(index as u64, false),
                            *block,
                        )
                    })
                    .collect::<Vec<_>>();
                self.builder
                    .build_switch(tag, blocks[0], &cases)
                    .map_err(|error| error.to_string())?;
                for (index, variant) in variants.iter().enumerate() {
                    self.builder.position_at_end(blocks[index]);
                    let payload = self.load_union_payload(
                        &variants,
                        slot,
                        variant,
                        "automatic.json.union.value",
                    )?;
                    let text = self.emit_automatic_json_encode(
                        payload.into_struct_value(),
                        variant,
                        false,
                    )?;
                    let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                    let add = self.declare_libc_fn(
                        "tyrus_json_builder_add_raw",
                        &[
                            pointer.into(),
                            self.string_abi_type(),
                            self.string_abi_type(),
                        ],
                        Some(self.context.i32_type().into()),
                    );
                    let key = self.const_string_abi(field, "automatic.json.union.key");
                    self.builder
                        .build_call(
                            add,
                            &[builder.into(), key.into(), text.into()],
                            "automatic.json.add_union",
                        )
                        .map_err(|error| error.to_string())?;
                    self.emit_string_release(text)?;
                    self.builder
                        .build_unconditional_branch(done)
                        .map_err(|error| error.to_string())?;
                }
                self.builder.position_at_end(done);
                return Ok(());
            }
            Type::Named(_) | Type::Object(_) => {
                let text = self.emit_automatic_json_encode(value.into_struct_value(), ty, false)?;
                let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                let add = self.declare_libc_fn(
                    "tyrus_json_builder_add_raw",
                    &[
                        pointer.into(),
                        self.string_abi_type(),
                        self.string_abi_type(),
                    ],
                    Some(self.context.i32_type().into()),
                );
                let key = self.const_string_abi(field, "automatic.json.object.key");
                self.builder
                    .build_call(
                        add,
                        &[builder.into(), key.into(), text.into()],
                        "automatic.json.add_object",
                    )
                    .map_err(|error| error.to_string())?;
                self.emit_string_release(text)?;
                Ok(())
            }
            _ => self.emit_http_json_builder_add(builder, field, value, ty),
        }
    }

    pub(super) fn emit_automatic_json_array_encode(
        &mut self,
        array: StructValue<'ctx>,
        element: &Type,
    ) -> Result<StructValue<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let create =
            self.declare_libc_fn("tyrus_json_array_builder_new", &[], Some(pointer.into()));
        let builder = self
            .builder
            .build_call(create, &[], "automatic.json.array.builder")
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: JSON array builder did not return a handle")?
            .into_pointer_value();
        let data = self
            .builder
            .build_extract_value(array, 0, "automatic.json.array.data")
            .map_err(|error| error.to_string())?
            .into_pointer_value();
        let length = self.truncate_to_usize(
            self.builder
                .build_extract_value(array, 1, "automatic.json.array.length")
                .map_err(|error| error.to_string())?
                .into_int_value(),
        );
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: JSON array encoding outside a function")?;
        let index_slot = self.entry_alloca(self.usize_type(), "automatic.json.array.index")?;
        self.builder
            .build_store(index_slot, self.usize_type().const_zero())
            .map_err(|error| error.to_string())?;
        let condition = self
            .context
            .append_basic_block(function, "automatic.json.array.condition");
        let body = self
            .context
            .append_basic_block(function, "automatic.json.array.body");
        let done = self
            .context
            .append_basic_block(function, "automatic.json.array.done");
        self.builder
            .build_unconditional_branch(condition)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(condition);
        let index = self
            .builder
            .build_load(
                self.usize_type(),
                index_slot,
                "automatic.json.array.index.value",
            )
            .map_err(|error| error.to_string())?
            .into_int_value();
        let more = self
            .builder
            .build_int_compare(
                inkwell::IntPredicate::ULT,
                index,
                length,
                "automatic.json.array.more",
            )
            .map_err(|error| error.to_string())?;
        self.builder
            .build_conditional_branch(more, body, done)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(body);
        let element_value = unsafe {
            self.builder.build_gep(
                self.llvm_type(element),
                data,
                &[index],
                "automatic.json.array.element",
            )
        }
        .map_err(|error| error.to_string())?;
        let element_value = self
            .builder
            .build_load(
                self.llvm_type(element),
                element_value,
                "automatic.json.array.element.value",
            )
            .map_err(|error| error.to_string())?;
        self.emit_automatic_json_array_add(builder, element_value, element)?;
        let next = self
            .builder
            .build_int_add(
                index,
                self.usize_type().const_int(1, false),
                "automatic.json.array.next",
            )
            .map_err(|error| error.to_string())?;
        self.builder
            .build_store(index_slot, next)
            .map_err(|error| error.to_string())?;
        self.builder
            .build_unconditional_branch(condition)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(done);
        let finish = self.declare_libc_fn(
            "tyrus_json_array_builder_finish",
            &[pointer.into()],
            Some(self.string_abi_type()),
        );
        let text = self
            .builder
            .build_call(finish, &[builder.into()], "automatic.json.array.finish")
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: JSON array builder did not return text")?
            .into_struct_value();
        let free = self.declare_libc_fn("tyrus_json_array_builder_free", &[pointer.into()], None);
        self.builder
            .build_call(free, &[builder.into()], "automatic.json.array.builder.free")
            .map_err(|error| error.to_string())?;
        Ok(text)
    }

    fn emit_automatic_json_array_add(
        &mut self,
        builder: PointerValue<'ctx>,
        value: BasicValueEnum<'ctx>,
        ty: &Type,
    ) -> Result<(), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let (runtime, value, value_type): (
            &str,
            BasicMetadataValueEnum<'ctx>,
            BasicTypeEnum<'ctx>,
        ) = match transparent_codegen_type(ty) {
            Type::Str => (
                "tyrus_json_array_builder_add_string",
                value.into_struct_value().into(),
                self.string_abi_type(),
            ),
            Type::Bool => (
                "tyrus_json_array_builder_add_bool",
                value.into_int_value().into(),
                self.context.bool_type().into(),
            ),
            Type::I32 => (
                "tyrus_json_array_builder_add_i64",
                self.builder
                    .build_int_s_extend(
                        value.into_int_value(),
                        self.context.i64_type(),
                        "automatic.json.array.i64",
                    )
                    .map_err(|error| error.to_string())?
                    .into(),
                self.context.i64_type().into(),
            ),
            Type::I64 | Type::Isize => (
                "tyrus_json_array_builder_add_i64",
                value.into_int_value().into(),
                self.context.i64_type().into(),
            ),
            Type::U32 => (
                "tyrus_json_array_builder_add_u64",
                self.builder
                    .build_int_z_extend(
                        value.into_int_value(),
                        self.context.i64_type(),
                        "automatic.json.array.u64",
                    )
                    .map_err(|error| error.to_string())?
                    .into(),
                self.context.i64_type().into(),
            ),
            Type::U64 | Type::Usize => (
                "tyrus_json_array_builder_add_u64",
                value.into_int_value().into(),
                self.context.i64_type().into(),
            ),
            Type::F32 => (
                "tyrus_json_array_builder_add_f64",
                self.builder
                    .build_float_ext(
                        value.into_float_value(),
                        self.context.f64_type(),
                        "automatic.json.array.f64",
                    )
                    .map_err(|error| error.to_string())?
                    .into(),
                self.context.f64_type().into(),
            ),
            Type::F64 => (
                "tyrus_json_array_builder_add_f64",
                value.into_float_value().into(),
                self.context.f64_type().into(),
            ),
            Type::Decimal => {
                let decimal = self
                    .builder
                    .build_alloca(
                        self.llvm_type(&Type::Decimal),
                        "automatic.json.array.decimal",
                    )
                    .map_err(|error| error.to_string())?;
                self.builder
                    .build_store(decimal, value)
                    .map_err(|error| error.to_string())?;
                (
                    "tyrus_json_array_builder_add_decimal",
                    decimal.into(),
                    pointer.into(),
                )
            }
            // A literal type carries its value in the type, but the struct
            // still stores it, so it renders as whatever primitive it is
            // written as.
            Type::Lit(literal) => {
                let underlying = self.lit_underlying_type(literal);
                return self.emit_automatic_json_array_add(builder, value, &underlying);
            }
            // A discriminated union writes as the object its live variant
            // already is. There is no envelope: the discriminant is a field
            // like any other, and it is what tells a reader which variant the
            // object is.
            Type::Union(variants) => {
                let variants = variants.clone();
                let function = self
                    .builder
                    .get_insert_block()
                    .and_then(|block| block.get_parent())
                    .ok_or("internal: automatic JSON encoding outside a function")?;
                let union_ty = self.union_llvm_type(&variants);
                let slot = self.entry_alloca(union_ty, "automatic.json.union")?;
                self.builder
                    .build_store(slot, value)
                    .map_err(|error| error.to_string())?;
                let tag = self.load_union_tag(&variants, slot)?;
                let blocks = (0..variants.len())
                    .map(|index| {
                        self.context.append_basic_block(
                            function,
                            &format!("automatic.json.union.variant{index}"),
                        )
                    })
                    .collect::<Vec<_>>();
                let done = self
                    .context
                    .append_basic_block(function, "automatic.json.union.done");
                // Tag 0 is the default arm: every tag a union can hold names a
                // variant, so no arm is left for an impossible value.
                let cases = blocks
                    .iter()
                    .enumerate()
                    .skip(1)
                    .map(|(index, block)| {
                        (
                            self.context.i8_type().const_int(index as u64, false),
                            *block,
                        )
                    })
                    .collect::<Vec<_>>();
                self.builder
                    .build_switch(tag, blocks[0], &cases)
                    .map_err(|error| error.to_string())?;
                for (index, variant) in variants.iter().enumerate() {
                    self.builder.position_at_end(blocks[index]);
                    let payload = self.load_union_payload(
                        &variants,
                        slot,
                        variant,
                        "automatic.json.union.value",
                    )?;
                    let text = self.emit_automatic_json_encode(
                        payload.into_struct_value(),
                        variant,
                        false,
                    )?;
                    let add = self.declare_libc_fn(
                        "tyrus_json_array_builder_add_raw",
                        &[pointer.into(), self.string_abi_type()],
                        Some(self.context.i32_type().into()),
                    );
                    self.builder
                        .build_call(
                            add,
                            &[builder.into(), text.into()],
                            "automatic.json.array.add_union",
                        )
                        .map_err(|error| error.to_string())?;
                    self.emit_string_release(text)?;
                    self.builder
                        .build_unconditional_branch(done)
                        .map_err(|error| error.to_string())?;
                }
                self.builder.position_at_end(done);
                return Ok(());
            }
            Type::Named(_) | Type::Object(_) => {
                let text = self.emit_automatic_json_encode(value.into_struct_value(), ty, false)?;
                let add = self.declare_libc_fn(
                    "tyrus_json_array_builder_add_raw",
                    &[pointer.into(), self.string_abi_type()],
                    Some(self.context.i32_type().into()),
                );
                self.builder
                    .build_call(
                        add,
                        &[builder.into(), text.into()],
                        "automatic.json.array.add_object",
                    )
                    .map_err(|error| error.to_string())?;
                self.emit_string_release(text)?;
                return Ok(());
            }
            Type::Array(inner) => {
                let text =
                    self.emit_automatic_json_array_encode(value.into_struct_value(), inner)?;
                let add = self.declare_libc_fn(
                    "tyrus_json_array_builder_add_raw",
                    &[pointer.into(), self.string_abi_type()],
                    Some(self.context.i32_type().into()),
                );
                self.builder
                    .build_call(
                        add,
                        &[builder.into(), text.into()],
                        "automatic.json.array.add_nested",
                    )
                    .map_err(|error| error.to_string())?;
                self.emit_string_release(text)?;
                return Ok(());
            }
            other => {
                return Err(format!(
                    "internal: unsupported automatic JSON array element `{other}`"
                ));
            }
        };
        let add = self.declare_libc_fn(
            runtime,
            &[pointer.into(), value_type],
            Some(self.context.i32_type().into()),
        );
        self.builder
            .build_call(add, &[builder.into(), value], "automatic.json.array.add")
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    fn emit_automatic_json_decode(
        &mut self,
        type_name: &str,
        text: &Expr,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let input = self.emit_expr_as(text, &Type::Str)?.into_struct_value();
        let result = self.emit_automatic_json_decode_value(type_name, input)?;
        self.record_owned_native_result(
            result,
            Type::Result {
                success: Box::new(Type::Named(type_name.to_string())),
                error: Box::new(Type::Named("JsonError".to_string())),
            },
        );
        Ok(result)
    }

    fn emit_automatic_json_decode_value(
        &mut self,
        type_name: &str,
        input: StructValue<'ctx>,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        self.emit_automatic_json_decode_type(&Type::Named(type_name.to_string()), input)
    }

    /// The same decoding, for a shape that has no name of its own.
    ///
    /// A union variant is an object type written inline, and reading one back
    /// is reading its fields: the only thing the named path adds is the name in
    /// the diagnostics.
    fn emit_automatic_json_decode_type(
        &mut self,
        value_type: &Type,
        input: StructValue<'ctx>,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let value_type = value_type.clone();
        let type_name = value_type.to_string();
        let type_name = type_name.as_str();
        let variants = vec![value_type.clone(), Type::Named("JsonError".to_string())];
        let union_type = self.union_llvm_type(&variants);
        let result_slot = self.entry_alloca(union_type, "automatic.json.result")?;
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let status_slot = self.entry_alloca(self.context.i32_type(), "automatic.json.status")?;
        let parse = self.declare_libc_fn(
            "tyrus_json_document_parse",
            &[self.string_abi_type(), pointer.into()],
            Some(pointer.into()),
        );
        let document = self
            .builder
            .build_call(
                parse,
                &[input.into(), status_slot.into()],
                "automatic.json.document",
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: JSON document parser did not return a handle")?
            .into_pointer_value();
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: automatic JSON decoding outside a function")?;
        let invalid = self
            .context
            .append_basic_block(function, "automatic.json.invalid");
        let fields = self
            .context
            .append_basic_block(function, "automatic.json.fields");
        let done = self
            .context
            .append_basic_block(function, "automatic.json.done");
        let parsed = self
            .builder
            .build_is_not_null(document, "automatic.json.parsed")
            .map_err(|error| error.to_string())?;
        self.builder
            .build_conditional_branch(parsed, fields, invalid)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(invalid);
        self.emit_automatic_json_error(
            result_slot,
            &variants,
            "ERR_JSON_INVALID_SYNTAX",
            "JSON input is not a valid object",
            "",
        )?;
        self.builder
            .build_unconditional_branch(done)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(fields);
        let declared = self
            .declared_fields_with_index(&value_type)
            .ok_or_else(|| format!("error: unknown interface `{type_name}`"))?;
        let known_fields = declared
            .iter()
            .map(|(_, field)| field.name.as_str())
            .collect::<Vec<_>>()
            .join(",");
        let unknown_field = self.const_string_abi(&known_fields, "automatic.json.known_fields");
        let unknown = self.declare_libc_fn(
            "tyrus_json_document_unknown_field",
            &[pointer.into(), self.string_abi_type()],
            Some(self.string_abi_type()),
        );
        let unexpected = self
            .builder
            .build_call(
                unknown,
                &[document.into(), unknown_field.into()],
                "automatic.json.unexpected_field",
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: JSON unknown-field checker did not return a string")?
            .into_struct_value();
        let unexpected_data = self
            .builder
            .build_extract_value(unexpected, 0, "automatic.json.unexpected_field.data")
            .map_err(|error| error.to_string())?
            .into_pointer_value();
        let has_unexpected = self
            .builder
            .build_is_not_null(unexpected_data, "automatic.json.has_unexpected_field")
            .map_err(|error| error.to_string())?;
        let unknown_error = self
            .context
            .append_basic_block(function, "automatic.json.unknown_field");
        let known = self
            .context
            .append_basic_block(function, "automatic.json.known_fields");
        self.builder
            .build_conditional_branch(has_unexpected, unknown_error, known)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(unknown_error);
        self.emit_automatic_json_error_with_path(
            result_slot,
            &variants,
            "ERR_JSON_UNKNOWN_FIELD",
            "JSON contains a field that is not declared by this interface",
            unexpected,
        )?;
        let free = self.declare_libc_fn("tyrus_json_document_free", &[pointer.into()], None);
        self.builder
            .build_call(
                free,
                &[document.into()],
                "automatic.json.document.free.unknown",
            )
            .map_err(|error| error.to_string())?;
        self.builder
            .build_unconditional_branch(done)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(known);
        // Zeroed rather than undefined, because a failure part way through the
        // fields now releases what the earlier ones decoded, and that release
        // reads every field: an undefined one would be freed as whatever
        // happened to be in the register. Zero is the value a `string` release
        // treats as owning nothing, so the fields not reached cost nothing.
        let mut decoded = self.llvm_type(&value_type).into_struct_type().const_zero();
        // One slot for every failure exit below to release through. A field
        // that fails leaves the fields before it decoded and owned by nobody,
        // since the object is never returned and nothing downstream can release
        // it: every malformed document leaked whatever it got through first,
        // which is a leak an untrusted caller chooses the size of.
        let partial_slot =
            self.entry_alloca(self.llvm_type(&value_type), "automatic.json.partial")?;
        for (index, field) in declared {
            let field_type = field_storage_type(&field);
            if let Type::Optional(inner) = transparent_codegen_type(&field_type) {
                let (out, status) = self.emit_automatic_json_field(document, &field.name, inner)?;
                let field_ok = self
                    .builder
                    .build_int_compare(
                        inkwell::IntPredicate::EQ,
                        status,
                        self.context.i32_type().const_zero(),
                        "automatic.json.optional_field.ok",
                    )
                    .map_err(|error| error.to_string())?;
                let present = self
                    .context
                    .append_basic_block(function, "automatic.json.optional.present");
                let absent_or_error = self
                    .context
                    .append_basic_block(function, "automatic.json.optional.absent_or_error");
                let next = self
                    .context
                    .append_basic_block(function, "automatic.json.optional.next");
                self.builder
                    .build_conditional_branch(field_ok, present, absent_or_error)
                    .map_err(|error| error.to_string())?;

                self.builder.position_at_end(present);
                let present_value = self
                    .builder
                    .build_load(self.llvm_type(inner), out, "automatic.json.optional.value")
                    .map_err(|error| error.to_string())?;
                let present_box = self.emit_optional_box(present_value, inner)?;
                let present_end = self
                    .builder
                    .get_insert_block()
                    .ok_or("internal: JSON optional present block disappeared")?;
                self.builder
                    .build_unconditional_branch(next)
                    .map_err(|error| error.to_string())?;

                self.builder.position_at_end(absent_or_error);
                let is_missing = self
                    .builder
                    .build_int_compare(
                        inkwell::IntPredicate::EQ,
                        status,
                        self.context.i32_type().const_int(1, false),
                        "automatic.json.optional.missing",
                    )
                    .map_err(|error| error.to_string())?;
                let absent = self
                    .context
                    .append_basic_block(function, "automatic.json.optional.absent");
                let invalid = self
                    .context
                    .append_basic_block(function, "automatic.json.optional.invalid");
                self.builder
                    .build_conditional_branch(is_missing, absent, invalid)
                    .map_err(|error| error.to_string())?;

                self.builder.position_at_end(absent);
                let absent_end = self
                    .builder
                    .get_insert_block()
                    .ok_or("internal: JSON optional absent block disappeared")?;
                self.builder
                    .build_unconditional_branch(next)
                    .map_err(|error| error.to_string())?;

                self.builder.position_at_end(invalid);
                self.emit_automatic_json_error(
                    result_slot,
                    &variants,
                    "ERR_JSON_TYPE_MISMATCH",
                    "JSON field does not match the declared type",
                    &field.name,
                )?;
                let free =
                    self.declare_libc_fn("tyrus_json_document_free", &[pointer.into()], None);
                self.builder
                    .build_call(
                        free,
                        &[document.into()],
                        "automatic.json.document.free.optional_error",
                    )
                    .map_err(|error| error.to_string())?;
                self.builder
                    .build_store(partial_slot, decoded)
                    .map_err(|error| error.to_string())?;
                self.emit_async_drop_value_in_place(function, partial_slot, &value_type)?;
                self.builder
                    .build_unconditional_branch(done)
                    .map_err(|error| error.to_string())?;

                self.builder.position_at_end(next);
                let optional = self
                    .builder
                    .build_phi(pointer, "automatic.json.optional.field")
                    .map_err(|error| error.to_string())?;
                optional.add_incoming(&[
                    (&present_box, present_end),
                    (&pointer.const_null(), absent_end),
                ]);
                decoded = self
                    .builder
                    .build_insert_value(
                        decoded,
                        optional.as_basic_value(),
                        index,
                        "automatic.json.optional.insert",
                    )
                    .map_err(|error| error.to_string())?
                    .into_struct_value();
                continue;
            }
            let (out, status) =
                self.emit_automatic_json_field(document, &field.name, &field_type)?;
            let field_ok = self
                .builder
                .build_int_compare(
                    inkwell::IntPredicate::EQ,
                    status,
                    self.context.i32_type().const_zero(),
                    "automatic.json.field.ok",
                )
                .map_err(|error| error.to_string())?;
            let next = self
                .context
                .append_basic_block(function, "automatic.json.next_field");
            let missing = self
                .context
                .append_basic_block(function, "automatic.json.missing_field");
            self.builder
                .build_conditional_branch(field_ok, next, missing)
                .map_err(|error| error.to_string())?;

            self.builder.position_at_end(missing);
            let is_missing = self
                .builder
                .build_int_compare(
                    inkwell::IntPredicate::EQ,
                    status,
                    self.context.i32_type().const_int(1, false),
                    "automatic.json.field.missing",
                )
                .map_err(|error| error.to_string())?;
            let missing_error = self
                .context
                .append_basic_block(function, "automatic.json.missing_error");
            let type_error = self
                .context
                .append_basic_block(function, "automatic.json.type_error");
            self.builder
                .build_conditional_branch(is_missing, missing_error, type_error)
                .map_err(|error| error.to_string())?;

            self.builder.position_at_end(missing_error);
            self.emit_automatic_json_error(
                result_slot,
                &variants,
                "ERR_JSON_MISSING_FIELD",
                "JSON is missing a required field",
                &field.name,
            )?;
            let free = self.declare_libc_fn("tyrus_json_document_free", &[pointer.into()], None);
            self.builder
                .build_call(
                    free,
                    &[document.into()],
                    "automatic.json.document.free.missing",
                )
                .map_err(|error| error.to_string())?;
            self.builder
                .build_store(partial_slot, decoded)
                .map_err(|error| error.to_string())?;
            self.emit_async_drop_value_in_place(function, partial_slot, &value_type)?;
            self.builder
                .build_unconditional_branch(done)
                .map_err(|error| error.to_string())?;

            self.builder.position_at_end(type_error);
            // A discriminant naming no declared variant is its own answer, not
            // a type mismatch: the field is an object of the right general
            // shape, and what it says it is names nothing this union declares.
            let unknown_variant = self
                .builder
                .build_int_compare(
                    inkwell::IntPredicate::EQ,
                    status,
                    self.context.i32_type().const_int(3, false),
                    "automatic.json.field.unknown_variant",
                )
                .map_err(|error| error.to_string())?;
            let unknown_variant_error = self
                .context
                .append_basic_block(function, "automatic.json.unknown_variant");
            let other_type_error = self
                .context
                .append_basic_block(function, "automatic.json.other_type_error");
            self.builder
                .build_conditional_branch(unknown_variant, unknown_variant_error, other_type_error)
                .map_err(|error| error.to_string())?;

            self.builder.position_at_end(unknown_variant_error);
            self.emit_automatic_json_error(
                result_slot,
                &variants,
                "ERR_JSON_UNKNOWN_VARIANT",
                "JSON names a variant this union does not declare",
                &field.name,
            )?;
            let free = self.declare_libc_fn("tyrus_json_document_free", &[pointer.into()], None);
            self.builder
                .build_call(
                    free,
                    &[document.into()],
                    "automatic.json.document.free.unknown_variant",
                )
                .map_err(|error| error.to_string())?;
            self.builder
                .build_store(partial_slot, decoded)
                .map_err(|error| error.to_string())?;
            self.emit_async_drop_value_in_place(function, partial_slot, &value_type)?;
            self.builder
                .build_unconditional_branch(done)
                .map_err(|error| error.to_string())?;

            self.builder.position_at_end(other_type_error);
            let is_out_of_range = self
                .builder
                .build_int_compare(
                    inkwell::IntPredicate::EQ,
                    status,
                    self.context.i32_type().const_int(4, false),
                    "automatic.json.field.out_of_range",
                )
                .map_err(|error| error.to_string())?;
            let range_error = self
                .context
                .append_basic_block(function, "automatic.json.range_error");
            let incompatible_type = self
                .context
                .append_basic_block(function, "automatic.json.incompatible_type");
            self.builder
                .build_conditional_branch(is_out_of_range, range_error, incompatible_type)
                .map_err(|error| error.to_string())?;

            self.builder.position_at_end(range_error);
            self.emit_automatic_json_error(
                result_slot,
                &variants,
                "ERR_JSON_NUMBER_OUT_OF_RANGE",
                "JSON number is outside the declared numeric range",
                &field.name,
            )?;
            let free = self.declare_libc_fn("tyrus_json_document_free", &[pointer.into()], None);
            self.builder
                .build_call(
                    free,
                    &[document.into()],
                    "automatic.json.document.free.range",
                )
                .map_err(|error| error.to_string())?;
            self.builder
                .build_store(partial_slot, decoded)
                .map_err(|error| error.to_string())?;
            self.emit_async_drop_value_in_place(function, partial_slot, &value_type)?;
            self.builder
                .build_unconditional_branch(done)
                .map_err(|error| error.to_string())?;

            self.builder.position_at_end(incompatible_type);
            self.emit_automatic_json_error(
                result_slot,
                &variants,
                "ERR_JSON_TYPE_MISMATCH",
                "JSON field does not match the declared type",
                &field.name,
            )?;
            let free = self.declare_libc_fn("tyrus_json_document_free", &[pointer.into()], None);
            self.builder
                .build_call(
                    free,
                    &[document.into()],
                    "automatic.json.document.free.error",
                )
                .map_err(|error| error.to_string())?;
            self.builder
                .build_store(partial_slot, decoded)
                .map_err(|error| error.to_string())?;
            self.emit_async_drop_value_in_place(function, partial_slot, &value_type)?;
            self.builder
                .build_unconditional_branch(done)
                .map_err(|error| error.to_string())?;

            self.builder.position_at_end(next);
            let field_value = self
                .builder
                .build_load(
                    self.llvm_type(&field_type),
                    out,
                    "automatic.json.field.loaded",
                )
                .map_err(|error| error.to_string())?;
            decoded = self
                .builder
                .build_insert_value(decoded, field_value, index, "automatic.json.field.value")
                .map_err(|error| error.to_string())?
                .into_struct_value();
        }
        self.store_union_variant(&variants, result_slot, 0, decoded.into())?;
        let free = self.declare_libc_fn("tyrus_json_document_free", &[pointer.into()], None);
        self.builder
            .build_call(free, &[document.into()], "automatic.json.document.free")
            .map_err(|error| error.to_string())?;
        self.builder
            .build_unconditional_branch(done)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(done);
        let result = self
            .builder
            .build_load(union_type, result_slot, "automatic.json.result.value")
            .map_err(|error| error.to_string())?;
        Ok(result)
    }

    fn emit_automatic_json_field(
        &mut self,
        document: PointerValue<'ctx>,
        field: &str,
        ty: &Type,
    ) -> Result<(PointerValue<'ctx>, inkwell::values::IntValue<'ctx>), String> {
        let out = self.entry_alloca(self.llvm_type(ty), "automatic.json.field.out")?;
        let key = self.const_string_abi(field, "automatic.json.field.key");
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let runtime = match transparent_codegen_type(ty) {
            Type::Str => "tyrus_json_document_get_string",
            Type::Bool => "tyrus_json_document_get_bool",
            Type::I32 => "tyrus_json_document_get_i32",
            Type::I64 => "tyrus_json_document_get_i64",
            Type::U32 => "tyrus_json_document_get_u32",
            Type::U64 => "tyrus_json_document_get_u64",
            Type::F32 => "tyrus_json_document_get_f32",
            Type::F64 => "tyrus_json_document_get_f64",
            Type::Decimal => "tyrus_json_document_get_decimal",
            Type::Array(element) => {
                return self.emit_automatic_json_array_field(document, field, element);
            }
            Type::Named(name) => {
                return self.emit_automatic_json_nested_field(document, field, name);
            }
            Type::Union(variants) => {
                let variants = variants.clone();
                return self.emit_automatic_json_union_field(document, field, &variants);
            }
            // A literal-typed field stores its underlying value, and reads back
            // as one. That the value is the declared literal was settled before
            // this point, by the discriminant comparison that chose the variant.
            Type::Lit(literal) => {
                let underlying = self.lit_underlying_type(literal);
                return self.emit_automatic_json_field(document, field, &underlying);
            }
            other => {
                return Err(format!(
                    "internal: unsupported automatic JSON field type `{other}`"
                ));
            }
        };
        let get = self.declare_libc_fn(
            runtime,
            &[pointer.into(), self.string_abi_type(), pointer.into()],
            Some(self.context.i32_type().into()),
        );
        let status = self
            .builder
            .build_call(
                get,
                &[document.into(), key.into(), out.into()],
                "automatic.json.field.status",
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: automatic JSON field decoder did not return a status")?
            .into_int_value();
        Ok((out, status))
    }

    pub(super) fn emit_automatic_json_nested_field(
        &mut self,
        document: PointerValue<'ctx>,
        field: &str,
        name: &str,
    ) -> Result<(PointerValue<'ctx>, inkwell::values::IntValue<'ctx>), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let i32_type = self.context.i32_type();
        let nested_type = Type::Named(name.to_string());
        let out = self.entry_alloca(self.llvm_type(&nested_type), "automatic.json.nested.out")?;
        let key = self.const_string_abi(field, "automatic.json.nested.key");
        let raw_get = self.declare_libc_fn(
            "tyrus_json_document_get_raw",
            &[pointer.into(), self.string_abi_type()],
            Some(self.string_abi_type()),
        );
        let raw = self
            .builder
            .build_call(
                raw_get,
                &[document.into(), key.into()],
                "automatic.json.nested.raw",
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: JSON nested getter did not return text")?
            .into_struct_value();
        let raw_data = self
            .builder
            .build_extract_value(raw, 0, "automatic.json.nested.raw.data")
            .map_err(|error| error.to_string())?
            .into_pointer_value();
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: nested JSON decoding outside a function")?;
        let present = self
            .context
            .append_basic_block(function, "automatic.json.nested.present");
        let missing = self
            .context
            .append_basic_block(function, "automatic.json.nested.missing");
        let success = self
            .context
            .append_basic_block(function, "automatic.json.nested.success");
        let failed = self
            .context
            .append_basic_block(function, "automatic.json.nested.failed");
        let done = self
            .context
            .append_basic_block(function, "automatic.json.nested.done");
        let exists = self
            .builder
            .build_is_not_null(raw_data, "automatic.json.nested.exists")
            .map_err(|error| error.to_string())?;
        self.builder
            .build_conditional_branch(exists, present, missing)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(missing);
        self.builder
            .build_unconditional_branch(done)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(present);
        let result = self.emit_automatic_json_decode_value(name, raw)?;
        self.emit_string_release(raw)?;
        let variants = vec![nested_type.clone(), Type::Named("JsonError".to_string())];
        let result_slot = self.entry_alloca(
            self.union_llvm_type(&variants),
            "automatic.json.nested.result",
        )?;
        self.builder
            .build_store(result_slot, result)
            .map_err(|error| error.to_string())?;
        let tag = self.load_union_tag(&variants, result_slot)?;
        let decoded = self
            .builder
            .build_int_compare(
                inkwell::IntPredicate::EQ,
                tag,
                self.context.i8_type().const_zero(),
                "automatic.json.nested.decoded",
            )
            .map_err(|error| error.to_string())?;
        self.builder
            .build_conditional_branch(decoded, success, failed)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(success);
        let value = self.load_union_payload(
            &variants,
            result_slot,
            &nested_type,
            "automatic.json.nested.value",
        )?;
        self.builder
            .build_store(out, value)
            .map_err(|error| error.to_string())?;
        self.builder
            .build_unconditional_branch(done)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(failed);
        self.builder
            .build_unconditional_branch(done)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(done);
        let status = self
            .builder
            .build_phi(i32_type, "automatic.json.nested.status")
            .map_err(|error| error.to_string())?;
        let success_end = success;
        status.add_incoming(&[
            (&i32_type.const_int(1, false), missing),
            (&i32_type.const_zero(), success_end),
            (&i32_type.const_int(2, false), failed),
        ]);
        Ok((out, status.as_basic_value().into_int_value()))
    }

    /// Reads a discriminated union field back out of a JSON object.
    ///
    /// The discriminant is what says which variant arrived, so it is read
    /// first, as text: `"done"`, `2` and `true` all compare the same way
    /// against the literal each variant declares. A value matching no variant
    /// is refused rather than guessed at, which is the whole point of writing
    /// the discriminant on the wire.
    ///
    /// Reports through the same `(slot, status)` contract as the other field
    /// readers: 0 decoded, 1 missing, 2 present but unusable.
    pub(super) fn emit_automatic_json_union_field(
        &mut self,
        document: PointerValue<'ctx>,
        field: &str,
        variants: &[Type],
    ) -> Result<(PointerValue<'ctx>, inkwell::values::IntValue<'ctx>), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let i32_type = self.context.i32_type();
        let union_type = Type::Union(variants.to_vec());
        let discriminant = tyrus_core::automatic_data_methods::union_discriminant_field(variants)
            .ok_or_else(|| {
            format!("error: `{field}` is not a discriminated union, so it has no variant to read")
        })?;
        let out = self.entry_alloca(self.llvm_type(&union_type), "automatic.json.union.out")?;
        let status_slot = self.entry_alloca(i32_type, "automatic.json.union.status")?;
        self.builder
            .build_store(status_slot, i32_type.const_int(2, false))
            .map_err(|error| error.to_string())?;
        let key = self.const_string_abi(field, "automatic.json.union.key");
        let raw_get = self.declare_libc_fn(
            "tyrus_json_document_get_raw",
            &[pointer.into(), self.string_abi_type()],
            Some(self.string_abi_type()),
        );
        let raw = self
            .builder
            .build_call(
                raw_get,
                &[document.into(), key.into()],
                "automatic.json.union.raw",
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: JSON raw getter did not return text")?
            .into_struct_value();
        let raw_data = self
            .builder
            .build_extract_value(raw, 0, "automatic.json.union.raw.data")
            .map_err(|error| error.to_string())?
            .into_pointer_value();
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: union JSON decoding outside a function")?;
        let present = self
            .context
            .append_basic_block(function, "automatic.json.union.present");
        let missing = self
            .context
            .append_basic_block(function, "automatic.json.union.missing");
        let done = self
            .context
            .append_basic_block(function, "automatic.json.union.done");
        // The tag is read on one path and released on the path everything
        // converges to, and those are not the same block: `missing` reaches
        // `done` without ever having a tag. Parked in a slot for that reason,
        // and emptied here, before the branch, because this is the last point
        // that dominates both. Releasing a value that owns nothing costs
        // nothing, so the path with no tag pays for none of it.
        let tag_slot =
            self.entry_alloca(self.string_abi_type(), "automatic.json.union.tag.slot")?;
        self.builder
            .build_store(tag_slot, self.null_string())
            .map_err(|error| error.to_string())?;
        let exists = self
            .builder
            .build_is_not_null(raw_data, "automatic.json.union.exists")
            .map_err(|error| error.to_string())?;
        self.builder
            .build_conditional_branch(exists, present, missing)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(missing);
        self.builder
            .build_store(status_slot, i32_type.const_int(1, false))
            .map_err(|error| error.to_string())?;
        self.builder
            .build_unconditional_branch(done)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(present);
        let discriminant_key =
            self.const_string_abi(&discriminant, "automatic.json.union.discriminant.key");
        let tag_reader = self.declare_libc_fn(
            "tyrus_json_variant_tag",
            &[self.string_abi_type(), self.string_abi_type()],
            Some(self.string_abi_type()),
        );
        let tag_text = self
            .builder
            .build_call(
                tag_reader,
                &[raw.into(), discriminant_key.into()],
                "automatic.json.union.tag",
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: JSON variant tag reader did not return text")?
            .into_struct_value();
        // `tyrus_json_variant_tag` renders the discriminant into a fresh string
        // and hands it over. Nothing released it, so every union decoded from
        // JSON leaked its tag: a handful of bytes per document, and a service
        // decoding one per request grows until it is killed.
        self.builder
            .build_store(tag_slot, tag_text)
            .map_err(|error| error.to_string())?;
        // No discriminant to read means the field is not a variant object at
        // all: a number, an array, an object without the field. That is a type
        // mismatch, and keeping it apart from "the discriminant names nothing"
        // is what makes the second answer worth having.
        let tag_data = self
            .builder
            .build_extract_value(tag_text, 0, "automatic.json.union.tag.data")
            .map_err(|error| error.to_string())?
            .into_pointer_value();
        let has_tag = self
            .builder
            .build_is_not_null(tag_data, "automatic.json.union.has_tag")
            .map_err(|error| error.to_string())?;
        let compare = self
            .context
            .append_basic_block(function, "automatic.json.union.compare");
        let shapeless = self
            .context
            .append_basic_block(function, "automatic.json.union.shapeless");
        self.builder
            .build_conditional_branch(has_tag, compare, shapeless)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(shapeless);
        self.builder
            .build_unconditional_branch(done)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(compare);
        // Each variant in turn: compare the discriminant, and on a match decode
        // that variant's object shape from the same text.
        let mut next_test = self
            .context
            .append_basic_block(function, "automatic.json.union.variant0");
        self.builder
            .build_unconditional_branch(next_test)
            .map_err(|error| error.to_string())?;
        for (index, variant) in variants.iter().enumerate() {
            self.builder.position_at_end(next_test);
            let literal = tyrus_core::automatic_data_methods::union_variant_discriminant_text(
                variant,
                &discriminant,
            )
            .ok_or_else(|| {
                format!("error: variant {index} of `{field}` has no discriminant to compare")
            })?;
            let expected = self.const_string_abi(&literal, "automatic.json.union.literal");
            let matches = self.emit_string_equals(
                tag_text,
                expected.into_struct_value(),
                "automatic.json.union.matches",
            )?;
            let decode = self
                .context
                .append_basic_block(function, "automatic.json.union.decode");
            let following = if index + 1 < variants.len() {
                self.context
                    .append_basic_block(function, "automatic.json.union.variant_next")
            } else {
                self.context
                    .append_basic_block(function, "automatic.json.union.unknown")
            };
            self.builder
                .build_conditional_branch(matches, decode, following)
                .map_err(|error| error.to_string())?;

            self.builder.position_at_end(decode);
            let result = self.emit_automatic_json_decode_type(variant, raw)?;
            let result_variants = vec![variant.clone(), Type::Named("JsonError".to_string())];
            let result_slot = self.entry_alloca(
                self.union_llvm_type(&result_variants),
                "automatic.json.union.variant.result",
            )?;
            self.builder
                .build_store(result_slot, result)
                .map_err(|error| error.to_string())?;
            let result_tag = self.load_union_tag(&result_variants, result_slot)?;
            let decoded = self
                .builder
                .build_int_compare(
                    inkwell::IntPredicate::EQ,
                    result_tag,
                    self.context.i8_type().const_zero(),
                    "automatic.json.union.variant.decoded",
                )
                .map_err(|error| error.to_string())?;
            let stored = self
                .context
                .append_basic_block(function, "automatic.json.union.variant.stored");
            let rejected = self
                .context
                .append_basic_block(function, "automatic.json.union.variant.rejected");
            self.builder
                .build_conditional_branch(decoded, stored, rejected)
                .map_err(|error| error.to_string())?;

            self.builder.position_at_end(stored);
            let payload = self.load_union_payload(
                &result_variants,
                result_slot,
                variant,
                "automatic.json.union.variant.value",
            )?;
            self.store_union_variant(variants, out, index as u8, payload)?;
            self.builder
                .build_store(status_slot, i32_type.const_zero())
                .map_err(|error| error.to_string())?;
            self.builder
                .build_unconditional_branch(done)
                .map_err(|error| error.to_string())?;

            self.builder.position_at_end(rejected);
            self.builder
                .build_unconditional_branch(done)
                .map_err(|error| error.to_string())?;

            next_test = following;
        }
        // No variant claimed the discriminant.
        self.builder.position_at_end(next_test);
        self.builder
            .build_store(status_slot, i32_type.const_int(3, false))
            .map_err(|error| error.to_string())?;
        self.builder
            .build_unconditional_branch(done)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(done);
        self.emit_string_release(raw)?;
        let tag = self
            .builder
            .build_load(
                self.string_abi_type(),
                tag_slot,
                "automatic.json.union.tag.owned",
            )
            .map_err(|error| error.to_string())?
            .into_struct_value();
        self.emit_string_release(tag)?;
        let status = self
            .builder
            .build_load(i32_type, status_slot, "automatic.json.union.status.value")
            .map_err(|error| error.to_string())?
            .into_int_value();
        Ok((out, status))
    }

    pub(super) fn emit_automatic_json_array_field(
        &mut self,
        document: PointerValue<'ctx>,
        field: &str,
        element: &Type,
    ) -> Result<(PointerValue<'ctx>, inkwell::values::IntValue<'ctx>), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let i32_type = self.context.i32_type();
        let usize_type = self.usize_type();
        let array_type = Type::Array(Box::new(element.clone()));
        let out = self.entry_alloca(self.llvm_type(&array_type), "automatic.json.array.out")?;
        let status_slot = self.entry_alloca(i32_type, "automatic.json.array.status")?;
        let key = self.const_string_abi(field, "automatic.json.array.key");
        let get = self.declare_libc_fn(
            "tyrus_json_document_get_array",
            &[pointer.into(), self.string_abi_type(), pointer.into()],
            Some(pointer.into()),
        );
        let handle = self
            .builder
            .build_call(
                get,
                &[document.into(), key.into(), status_slot.into()],
                "automatic.json.array.handle",
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: JSON array getter did not return a handle")?
            .into_pointer_value();
        let initial_status = self
            .builder
            .build_load(i32_type, status_slot, "automatic.json.array.initial_status")
            .map_err(|error| error.to_string())?
            .into_int_value();
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: JSON array decoding outside a function")?;
        let build = self
            .context
            .append_basic_block(function, "automatic.json.array.build");
        let failed = self
            .context
            .append_basic_block(function, "automatic.json.array.failed");
        let done = self
            .context
            .append_basic_block(function, "automatic.json.array.done");
        let is_ok = self
            .builder
            .build_int_compare(
                inkwell::IntPredicate::EQ,
                initial_status,
                i32_type.const_zero(),
                "automatic.json.array.available",
            )
            .map_err(|error| error.to_string())?;
        self.builder
            .build_conditional_branch(is_ok, build, failed)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(failed);
        self.builder
            .build_unconditional_branch(done)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(build);
        let len_fn = self.declare_libc_fn(
            "tyrus_json_array_len",
            &[pointer.into()],
            Some(usize_type.into()),
        );
        let length = self
            .builder
            .build_call(len_fn, &[handle.into()], "automatic.json.array.length")
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: JSON array length did not return a value")?
            .into_int_value();
        let element_type = self.llvm_type(element);
        let element_size = element_type.size_of().ok_or_else(|| {
            format!("internal: JSON array element `{element}` has no native size")
        })?;
        let data = self.emit_array_buffer(element_size, length)?;
        let index_slot = self.entry_alloca(usize_type, "automatic.json.array.index")?;
        self.builder
            .build_store(index_slot, usize_type.const_zero())
            .map_err(|error| error.to_string())?;
        self.builder
            .build_store(status_slot, i32_type.const_zero())
            .map_err(|error| error.to_string())?;
        let condition = self
            .context
            .append_basic_block(function, "automatic.json.array.condition");
        let body = self
            .context
            .append_basic_block(function, "automatic.json.array.body");
        let finish = self
            .context
            .append_basic_block(function, "automatic.json.array.finish");
        self.builder
            .build_unconditional_branch(condition)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(condition);
        let index = self
            .builder
            .build_load(usize_type, index_slot, "automatic.json.array.index.value")
            .map_err(|error| error.to_string())?
            .into_int_value();
        let status = self
            .builder
            .build_load(i32_type, status_slot, "automatic.json.array.status.value")
            .map_err(|error| error.to_string())?
            .into_int_value();
        let has_next = self
            .builder
            .build_int_compare(
                inkwell::IntPredicate::ULT,
                index,
                length,
                "automatic.json.array.has_next",
            )
            .map_err(|error| error.to_string())?;
        let no_error = self
            .builder
            .build_int_compare(
                inkwell::IntPredicate::EQ,
                status,
                i32_type.const_zero(),
                "automatic.json.array.no_error",
            )
            .map_err(|error| error.to_string())?;
        let continue_loop = self
            .builder
            .build_and(has_next, no_error, "automatic.json.array.continue")
            .map_err(|error| error.to_string())?;
        self.builder
            .build_conditional_branch(continue_loop, body, finish)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(body);
        let slot = unsafe {
            self.builder
                .build_gep(element_type, data, &[index], "automatic.json.array.element")
        }
        .map_err(|error| error.to_string())?;
        if let Type::Named(name) = transparent_codegen_type(element) {
            let raw_get = self.declare_libc_fn(
                "tyrus_json_array_get_raw",
                &[pointer.into(), usize_type.into()],
                Some(self.string_abi_type()),
            );
            let raw = self
                .builder
                .build_call(
                    raw_get,
                    &[handle.into(), index.into()],
                    "automatic.json.array.nested.raw",
                )
                .map_err(|error| error.to_string())?
                .try_as_basic_value()
                .basic()
                .ok_or("internal: JSON array nested getter did not return text")?
                .into_struct_value();
            let raw_data = self
                .builder
                .build_extract_value(raw, 0, "automatic.json.array.nested.raw.data")
                .map_err(|error| error.to_string())?
                .into_pointer_value();
            let raw_present = self
                .context
                .append_basic_block(function, "automatic.json.array.nested.present");
            let raw_missing = self
                .context
                .append_basic_block(function, "automatic.json.array.nested.missing");
            let nested_success = self
                .context
                .append_basic_block(function, "automatic.json.array.nested.success");
            let nested_failed = self
                .context
                .append_basic_block(function, "automatic.json.array.nested.failed");
            let advance = self
                .context
                .append_basic_block(function, "automatic.json.array.nested.advance");
            let raw_exists = self
                .builder
                .build_is_not_null(raw_data, "automatic.json.array.nested.exists")
                .map_err(|error| error.to_string())?;
            self.builder
                .build_conditional_branch(raw_exists, raw_present, raw_missing)
                .map_err(|error| error.to_string())?;

            self.builder.position_at_end(raw_missing);
            self.builder
                .build_store(status_slot, i32_type.const_int(2, false))
                .map_err(|error| error.to_string())?;
            self.builder
                .build_unconditional_branch(advance)
                .map_err(|error| error.to_string())?;

            self.builder.position_at_end(raw_present);
            let result = self.emit_automatic_json_decode_value(name, raw)?;
            self.emit_string_release(raw)?;
            let nested_type = Type::Named(name.to_string());
            let variants = vec![nested_type.clone(), Type::Named("JsonError".to_string())];
            let result_slot = self.entry_alloca(
                self.union_llvm_type(&variants),
                "automatic.json.array.nested.result",
            )?;
            self.builder
                .build_store(result_slot, result)
                .map_err(|error| error.to_string())?;
            let tag = self.load_union_tag(&variants, result_slot)?;
            let decoded = self
                .builder
                .build_int_compare(
                    inkwell::IntPredicate::EQ,
                    tag,
                    self.context.i8_type().const_zero(),
                    "automatic.json.array.nested.decoded",
                )
                .map_err(|error| error.to_string())?;
            self.builder
                .build_conditional_branch(decoded, nested_success, nested_failed)
                .map_err(|error| error.to_string())?;

            self.builder.position_at_end(nested_success);
            let value = self.load_union_payload(
                &variants,
                result_slot,
                &nested_type,
                "automatic.json.array.nested.value",
            )?;
            self.builder
                .build_store(slot, value)
                .map_err(|error| error.to_string())?;
            self.builder
                .build_store(status_slot, i32_type.const_zero())
                .map_err(|error| error.to_string())?;
            self.builder
                .build_unconditional_branch(advance)
                .map_err(|error| error.to_string())?;

            self.builder.position_at_end(nested_failed);
            self.builder
                .build_store(status_slot, i32_type.const_int(2, false))
                .map_err(|error| error.to_string())?;
            self.builder
                .build_unconditional_branch(advance)
                .map_err(|error| error.to_string())?;

            self.builder.position_at_end(advance);
            let next = self
                .builder
                .build_int_add(
                    index,
                    usize_type.const_int(1, false),
                    "automatic.json.array.next",
                )
                .map_err(|error| error.to_string())?;
            self.builder
                .build_store(index_slot, next)
                .map_err(|error| error.to_string())?;
            self.builder
                .build_unconditional_branch(condition)
                .map_err(|error| error.to_string())?;
        } else {
            let runtime = match transparent_codegen_type(element) {
                Type::Str => "tyrus_json_array_get_string",
                Type::Bool => "tyrus_json_array_get_bool",
                Type::I32 => "tyrus_json_array_get_i32",
                Type::I64 | Type::Isize => "tyrus_json_array_get_i64",
                Type::U32 => "tyrus_json_array_get_u32",
                Type::U64 | Type::Usize => "tyrus_json_array_get_u64",
                Type::F32 => "tyrus_json_array_get_f32",
                Type::F64 => "tyrus_json_array_get_f64",
                Type::Decimal => "tyrus_json_array_get_decimal",
                other => {
                    return Err(format!(
                        "internal: unsupported automatic JSON array element `{other}`"
                    ));
                }
            };
            let get_element = self.declare_libc_fn(
                runtime,
                &[pointer.into(), usize_type.into(), pointer.into()],
                Some(i32_type.into()),
            );
            let element_status = self
                .builder
                .build_call(
                    get_element,
                    &[handle.into(), index.into(), slot.into()],
                    "automatic.json.array.element.status",
                )
                .map_err(|error| error.to_string())?
                .try_as_basic_value()
                .basic()
                .ok_or("internal: JSON array element getter did not return a status")?
                .into_int_value();
            self.builder
                .build_store(status_slot, element_status)
                .map_err(|error| error.to_string())?;
            let next = self
                .builder
                .build_int_add(
                    index,
                    usize_type.const_int(1, false),
                    "automatic.json.array.next",
                )
                .map_err(|error| error.to_string())?;
            self.builder
                .build_store(index_slot, next)
                .map_err(|error| error.to_string())?;
            self.builder
                .build_unconditional_branch(condition)
                .map_err(|error| error.to_string())?;
        }
        self.builder.position_at_end(finish);
        let mut array = self.llvm_type(&array_type).into_struct_type().get_undef();
        array = self
            .builder
            .build_insert_value(array, data, 0, "automatic.json.array.data")
            .map_err(|error| error.to_string())?
            .into_struct_value();
        array = self
            .builder
            .build_insert_value(array, length, 1, "automatic.json.array.length")
            .map_err(|error| error.to_string())?
            .into_struct_value();
        array = self
            .builder
            .build_insert_value(array, length, 2, "automatic.json.array.capacity")
            .map_err(|error| error.to_string())?
            .into_struct_value();
        self.builder
            .build_store(out, array)
            .map_err(|error| error.to_string())?;
        let free = self.declare_libc_fn("tyrus_json_array_free", &[pointer.into()], None);
        self.builder
            .build_call(free, &[handle.into()], "automatic.json.array.free")
            .map_err(|error| error.to_string())?;
        let final_status = self
            .builder
            .build_load(i32_type, status_slot, "automatic.json.array.final_status")
            .map_err(|error| error.to_string())?
            .into_int_value();
        let finish_end = self
            .builder
            .get_insert_block()
            .ok_or("internal: JSON array finish block disappeared")?;
        self.builder
            .build_unconditional_branch(done)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(done);
        let status = self
            .builder
            .build_phi(i32_type, "automatic.json.array.result_status")
            .map_err(|error| error.to_string())?;
        status.add_incoming(&[(&initial_status, failed), (&final_status, finish_end)]);
        Ok((out, status.as_basic_value().into_int_value()))
    }

    fn emit_automatic_json_error(
        &self,
        result_slot: PointerValue<'ctx>,
        variants: &[Type],
        code: &str,
        message: &str,
        path: &str,
    ) -> Result<(), String> {
        self.emit_automatic_json_error_with_path(
            result_slot,
            variants,
            code,
            message,
            self.const_string_abi(path, "automatic.json.error.path")
                .into_struct_value(),
        )
    }

    fn emit_automatic_json_error_with_path(
        &self,
        result_slot: PointerValue<'ctx>,
        variants: &[Type],
        code: &str,
        message: &str,
        path: StructValue<'ctx>,
    ) -> Result<(), String> {
        let mut error = self
            .llvm_type(&Type::Named("JsonError".to_string()))
            .into_struct_type()
            .get_undef();
        for (index, value) in [
            self.const_string_abi(code, "automatic.json.error.code"),
            self.const_string_abi(message, "automatic.json.error.message"),
            path.into(),
        ]
        .into_iter()
        .enumerate()
        {
            error = self
                .builder
                .build_insert_value(error, value, index as u32, "automatic.json.error.field")
                .map_err(|error| error.to_string())?
                .into_struct_value();
        }
        self.store_union_variant(variants, result_slot, 1, error.into())
    }

    fn emit_automatic_debug_value(
        &mut self,
        value: BasicValueEnum<'ctx>,
        ty: &Type,
    ) -> Result<(StructValue<'ctx>, bool), String> {
        if matches!(transparent_codegen_type(ty), Type::Str) {
            return self.emit_automatic_debug_string(value.into_struct_value());
        }
        if matches!(transparent_codegen_type(ty), Type::Decimal) {
            let value = value.into_struct_value();
            let coefficient = self
                .builder
                .build_extract_value(value, 0, "automatic.debug.decimal.coefficient")
                .map_err(|error| error.to_string())?;
            let exponent = self
                .builder
                .build_extract_value(value, 1, "automatic.debug.decimal.exponent")
                .map_err(|error| error.to_string())?;
            let format = self.declare_libc_fn(
                "tyrus_decimal_to_string",
                &[
                    self.context.i128_type().into(),
                    self.context.i32_type().into(),
                ],
                Some(self.string_abi_type()),
            );
            let rendered = self
                .builder
                .build_call(
                    format,
                    &[coefficient.into(), exponent.into()],
                    "automatic.debug.decimal",
                )
                .map_err(|error| error.to_string())?
                .try_as_basic_value()
                .basic()
                .ok_or("internal: decimal formatter did not return a string")?
                .into_struct_value();
            return Ok((rendered, true));
        }
        if let Type::Optional(inner) = transparent_codegen_type(ty) {
            return self.emit_automatic_optional_debug(value, inner);
        }
        if let Type::Array(element) = transparent_codegen_type(ty) {
            return self
                .emit_automatic_array_debug(value, element)
                .map(|text| (text, true));
        }
        if let Type::Union(variants) = transparent_codegen_type(ty) {
            return self
                .emit_automatic_union_debug(value, variants)
                .map(|text| (text, true));
        }
        if let Type::Tuple(elements) = transparent_codegen_type(ty) {
            return self
                .emit_automatic_tuple_debug(value, elements)
                .map(|text| (text, true));
        }
        if matches!(
            transparent_codegen_type(ty),
            Type::Named(_) | Type::Object(_)
        ) {
            return self
                .emit_automatic_debug(value, ty)
                .map(|text| (text, true));
        }
        let rendered = self.emit_template_value_string(value, Some(ty))?;
        Ok((rendered, !matches!(transparent_codegen_type(ty), Type::Str)))
    }

    fn emit_automatic_debug_string(
        &mut self,
        value: StructValue<'ctx>,
    ) -> Result<(StructValue<'ctx>, bool), String> {
        let escape = self.declare_libc_fn(
            "tyrus_string_escape_debug",
            &[self.string_abi_type()],
            Some(self.string_abi_type()),
        );
        let escaped = self
            .builder
            .build_call(escape, &[value.into()], "automatic.debug.string.escape")
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: automatic debug string escape returned no value")?
            .into_struct_value();
        let result = self.emit_string_join(
            &[self.const_string("\""), escaped, self.const_string("\"")],
            "automatic.debug.string",
        )?;
        self.emit_string_release(escaped)?;
        Ok((result, true))
    }

    fn emit_automatic_optional_debug(
        &mut self,
        value: BasicValueEnum<'ctx>,
        inner: &Type,
    ) -> Result<(StructValue<'ctx>, bool), String> {
        let pointer = value.into_pointer_value();
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: automatic optional debug outside a function")?;
        let present = self
            .context
            .append_basic_block(function, "automatic.debug.optional.present");
        let absent = self
            .context
            .append_basic_block(function, "automatic.debug.optional.absent");
        let merge = self
            .context
            .append_basic_block(function, "automatic.debug.optional.merge");
        let is_present = self
            .builder
            .build_is_not_null(pointer, "automatic.debug.optional.is_present")
            .map_err(|error| error.to_string())?;
        self.builder
            .build_conditional_branch(is_present, present, absent)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(present);
        let present_value = self
            .builder
            .build_load(
                self.llvm_type(inner),
                pointer,
                "automatic.debug.optional.value",
            )
            .map_err(|error| error.to_string())?;
        let (rendered, temporary) = self.emit_automatic_debug_value(present_value, inner)?;
        let present_text =
            self.emit_string_clone(rendered, "automatic.debug.optional.present.clone")?;
        if temporary {
            self.emit_string_release(rendered)?;
        }
        let present_block = self.builder.get_insert_block().unwrap();
        self.builder
            .build_unconditional_branch(merge)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(absent);
        let absent_text = self.emit_string_clone(
            self.const_string("None"),
            "automatic.debug.optional.absent.clone",
        )?;
        let absent_block = self.builder.get_insert_block().unwrap();
        self.builder
            .build_unconditional_branch(merge)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(merge);
        let result = self
            .builder
            .build_phi(self.string_type(), "automatic.debug.optional.result")
            .map_err(|error| error.to_string())?;
        result.add_incoming(&[(&present_text, present_block), (&absent_text, absent_block)]);
        Ok((result.as_basic_value().into_struct_value(), true))
    }

    fn emit_automatic_array_debug(
        &mut self,
        value: BasicValueEnum<'ctx>,
        element: &Type,
    ) -> Result<StructValue<'ctx>, String> {
        let array = value.into_struct_value();
        let data = self
            .builder
            .build_extract_value(array, 0, "automatic.debug.array.data")
            .map_err(|error| error.to_string())?
            .into_pointer_value();
        let length = self
            .builder
            .build_extract_value(array, 1, "automatic.debug.array.length")
            .map_err(|error| error.to_string())?
            .into_int_value();
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: automatic array debug outside a function")?;
        let index = self
            .builder
            .build_alloca(self.context.i64_type(), "automatic.debug.array.index")
            .map_err(|error| error.to_string())?;
        let text = self
            .builder
            .build_alloca(self.string_type(), "automatic.debug.array.text")
            .map_err(|error| error.to_string())?;
        self.builder
            .build_store(index, self.context.i64_type().const_zero())
            .map_err(|error| error.to_string())?;
        self.builder
            .build_store(text, self.const_string("["))
            .map_err(|error| error.to_string())?;

        let condition = self
            .context
            .append_basic_block(function, "automatic.debug.array.condition");
        let body = self
            .context
            .append_basic_block(function, "automatic.debug.array.body");
        let done = self
            .context
            .append_basic_block(function, "automatic.debug.array.done");
        self.builder
            .build_unconditional_branch(condition)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(condition);
        let current_index = self
            .builder
            .build_load(
                self.context.i64_type(),
                index,
                "automatic.debug.array.index.current",
            )
            .map_err(|error| error.to_string())?
            .into_int_value();
        let has_element = self
            .builder
            .build_int_compare(
                IntPredicate::ULT,
                current_index,
                length,
                "automatic.debug.array.has_element",
            )
            .map_err(|error| error.to_string())?;
        self.builder
            .build_conditional_branch(has_element, body, done)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(body);
        let current_text = self
            .builder
            .build_load(
                self.string_type(),
                text,
                "automatic.debug.array.text.current",
            )
            .map_err(|error| error.to_string())?
            .into_struct_value();
        let element_slot = unsafe {
            self.builder
                .build_gep(
                    self.llvm_type(element),
                    data,
                    &[current_index],
                    "automatic.debug.array.element",
                )
                .map_err(|error| error.to_string())?
        };
        let element_value = self
            .builder
            .build_load(
                self.llvm_type(element),
                element_slot,
                "automatic.debug.array.element.value",
            )
            .map_err(|error| error.to_string())?;
        let (rendered, temporary) = self.emit_automatic_debug_value(element_value, element)?;
        let is_first = self
            .builder
            .build_int_compare(
                IntPredicate::EQ,
                current_index,
                self.context.i64_type().const_zero(),
                "automatic.debug.array.is_first",
            )
            .map_err(|error| error.to_string())?;
        let separator = self
            .builder
            .build_select(
                is_first,
                self.const_string(""),
                self.const_string(", "),
                "automatic.debug.array.separator",
            )
            .map_err(|error| error.to_string())?
            .into_struct_value();
        let next_text = self.emit_string_join(
            &[current_text, separator, rendered],
            "automatic.debug.array.join",
        )?;
        self.emit_string_release(current_text)?;
        if temporary {
            self.emit_string_release(rendered)?;
        }
        self.builder
            .build_store(text, next_text)
            .map_err(|error| error.to_string())?;
        let next_index = self
            .builder
            .build_int_add(
                current_index,
                self.context.i64_type().const_int(1, false),
                "automatic.debug.array.index.next",
            )
            .map_err(|error| error.to_string())?;
        self.builder
            .build_store(index, next_index)
            .map_err(|error| error.to_string())?;
        self.builder
            .build_unconditional_branch(condition)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(done);
        let current_text = self
            .builder
            .build_load(self.string_type(), text, "automatic.debug.array.text.done")
            .map_err(|error| error.to_string())?
            .into_struct_value();
        let result = self.emit_string_join(
            &[current_text, self.const_string("]")],
            "automatic.debug.array.end",
        )?;
        self.emit_string_release(current_text)?;
        Ok(result)
    }

    fn emit_automatic_union_debug(
        &mut self,
        value: BasicValueEnum<'ctx>,
        variants: &[Type],
    ) -> Result<StructValue<'ctx>, String> {
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: automatic union debug outside a function")?;
        let slot = self
            .builder
            .build_alloca(self.union_llvm_type(variants), "automatic.debug.union")
            .map_err(|error| error.to_string())?;
        self.builder
            .build_store(slot, value)
            .map_err(|error| error.to_string())?;
        let tag = self.load_union_tag(variants, slot)?;
        let merge = self
            .context
            .append_basic_block(function, "automatic.debug.union.merge");
        let mut arms = Vec::with_capacity(variants.len() + 1);
        let mut next_test = self
            .context
            .append_basic_block(function, "automatic.debug.union.test.0");
        self.builder
            .build_unconditional_branch(next_test)
            .map_err(|error| error.to_string())?;

        for (index, variant) in variants.iter().enumerate() {
            let render = self
                .context
                .append_basic_block(function, &format!("automatic.debug.union.render.{index}"));
            let miss = if index + 1 == variants.len() {
                self.context
                    .append_basic_block(function, "automatic.debug.union.unreachable")
            } else {
                self.context.append_basic_block(
                    function,
                    &format!("automatic.debug.union.test.{}", index + 1),
                )
            };
            self.builder.position_at_end(next_test);
            let matches = self
                .builder
                .build_int_compare(
                    IntPredicate::EQ,
                    tag,
                    self.context.i8_type().const_int(index as u64, false),
                    &format!("automatic.debug.union.is.{index}"),
                )
                .map_err(|error| error.to_string())?;
            self.builder
                .build_conditional_branch(matches, render, miss)
                .map_err(|error| error.to_string())?;

            self.builder.position_at_end(render);
            let payload = self.load_union_payload(
                variants,
                slot,
                variant,
                &format!("automatic.debug.union.value.{index}"),
            )?;
            let (rendered, temporary) = self.emit_automatic_debug_value(payload, variant)?;
            let text = self.emit_string_clone(rendered, "automatic.debug.union.clone")?;
            if temporary {
                self.emit_string_release(rendered)?;
            }
            let incoming = self.builder.get_insert_block().unwrap();
            self.builder
                .build_unconditional_branch(merge)
                .map_err(|error| error.to_string())?;
            arms.push((text, incoming));
            next_test = miss;
        }

        self.builder.position_at_end(next_test);
        let fallback = self.const_string("None");
        self.builder
            .build_unconditional_branch(merge)
            .map_err(|error| error.to_string())?;
        arms.push((fallback.into(), next_test));

        self.builder.position_at_end(merge);
        let result = self
            .builder
            .build_phi(self.string_type(), "automatic.debug.union.result")
            .map_err(|error| error.to_string())?;
        for (text, block) in &arms {
            result.add_incoming(&[(text as &dyn inkwell::values::BasicValue, *block)]);
        }
        Ok(result.as_basic_value().into_struct_value())
    }

    fn emit_automatic_tuple_debug(
        &mut self,
        value: BasicValueEnum<'ctx>,
        elements: &[Type],
    ) -> Result<StructValue<'ctx>, String> {
        let tuple = value.into_struct_value();
        let mut pieces = vec![self.const_string("[")];
        let mut temporary_values = Vec::new();
        for (index, element) in elements.iter().enumerate() {
            if index > 0 {
                pieces.push(self.const_string(", "));
            }
            let element_value = self
                .builder
                .build_extract_value(tuple, index as u32, "automatic.debug.tuple.element")
                .map_err(|error| error.to_string())?;
            let (rendered, temporary) = self.emit_automatic_debug_value(element_value, element)?;
            pieces.push(rendered);
            if temporary {
                temporary_values.push(rendered);
            }
        }
        pieces.push(self.const_string("]"));
        let result = self.emit_string_join(&pieces, "automatic.debug.tuple")?;
        for temporary in temporary_values {
            self.emit_string_release(temporary)?;
        }
        Ok(result)
    }

    /// The result type of an extension method call. Dispatch lowers the call to
    /// a plain function, so the type is that function's return type, looked up
    /// exactly like `expr_type_hint`'s `FnCall` arm does, covering both a
    /// method with an inline body (a `fn_signatures` entry) and a shorthand
    /// binding to a `const` arrow (a closure-typed variable).
    pub(super) fn extension_method_return_type(&self, object: &Expr, method: &str) -> Option<Type> {
        let symbol = self.extension_method_for(object, method)?.symbol.clone();
        self.fn_signatures
            .get(&symbol)
            .map(|(_, ret)| ret.clone())
            .or_else(|| {
                self.load_var(&symbol).map(|(_, ty)| ty).and_then(|ty| {
                    match transparent_codegen_type(&ty) {
                        Type::Function { ret, .. } => Some((**ret).clone()),
                        _ => None,
                    }
                })
            })
    }

    /// The signature of an interface/object field named `method` whose type is a
    /// function, so `obj.method(args)` can be lowered to an indirect call.
    fn method_field_signature(&self, object: &Expr, method: &str) -> Option<(Vec<Type>, Type)> {
        let object_ty = self.resolve_type(&self.expr_type_hint(object)?);
        let fields = match object_ty {
            Type::Named(name) => self.interfaces.get(&name)?.clone(),
            Type::Object(fields) => fields,
            _ => return None,
        };
        match &fields.iter().find(|field| field.name == method)?.ty {
            Type::Function { params, ret } => Some((params.clone(), (**ret).clone())),
            _ => None,
        }
    }

    /// Handle crypto namespace method calls (e.g., `digest.sha256(data)`).
    /// Returns `Some(result)` if the object is a crypto namespace type.
    fn emit_crypto_namespace_method(
        &mut self,
        object: &Expr,
        method: &str,
        type_args: &[Type],
        args: &[Expr],
    ) -> Option<Result<BasicValueEnum<'ctx>, String>> {
        // Case 1: Direct namespace call, `digest.sha256(data)`
        // The object is an Ident whose type is a crypto namespace.
        if let ExprKind::Ident(namespace) = object.kind() {
            if matches!(
                namespace.as_str(),
                "utf8" | "utf16" | "hex" | "base64" | "base64Url" | "base32" | "radix"
            ) {
                if let Some(target) =
                    tyrus_core::encoding::encoding_method_target(namespace, method)
                {
                    return Some(self.emit_encoding_runtime_call(target, args));
                }
            }
        }
        let obj_ty = self.expr_type_hint(object)?;
        let ty_name = match &obj_ty {
            Type::Named(name) => name.clone(),
            _ => return None,
        };

        if tyrus_core::crypto::is_crypto_namespace(&ty_name) {
            let import_name =
                tyrus_core::crypto::crypto_type_to_import_name(&ty_name).unwrap_or(&ty_name);
            if let Some(target) = tyrus_core::crypto::crypto_method_target(import_name, method) {
                return Some(self.emit_crypto_runtime_call_typed(target, type_args, args));
            }
        }

        if matches!(
            ty_name.as_str(),
            "Utf8Namespace"
                | "Utf16Namespace"
                | "HexNamespace"
                | "Base64Namespace"
                | "Base64UrlNamespace"
                | "Base32Namespace"
                | "RadixNamespace"
        ) {
            let namespace = match ty_name.as_str() {
                "Utf8Namespace" => "utf8",
                "Utf16Namespace" => "utf16",
                "HexNamespace" => "hex",
                "Base64Namespace" => "base64",
                "Base64UrlNamespace" => "base64Url",
                "Base32Namespace" => "base32",
                _ => "radix",
            };
            if let Some(target) = tyrus_core::encoding::encoding_method_target(namespace, method) {
                return Some(self.emit_encoding_runtime_call(target, args));
            }
        }

        // Case 1b: DigestStream instance method, `stream.update(data)`, `stream.digest()`, `stream.reset()`
        if ty_name == "DigestStream" {
            if let Some(target) = tyrus_core::crypto::digest_stream_method_target(method) {
                // Prepend the object (self) to the args for the runtime call.
                let mut full_args = vec![object.clone()];
                full_args.extend(args.iter().cloned());
                return Some(self.emit_crypto_runtime_call_typed(target, type_args, &full_args));
            }
        }

        // Case 2: Nested namespace, `cipher.aes.encrypt(data, key)`
        // The object is a FieldAccess { object: "cipher", field: "aes" }.
        // Resolve the inner type (e.g., "CipherAesNamespace") and look up the method.
        if let ExprKind::FieldAccess {
            object: inner_obj,
            field: inner_field,
        } = object.kind()
        {
            let inner_ty_name = self.expr_type_hint(inner_obj).and_then(|ty| match ty {
                Type::Named(name) => Some(name),
                _ => None,
            })?;
            if tyrus_core::crypto::is_crypto_namespace(&inner_ty_name) {
                // Resolve inner namespace type name (e.g., CipherNamespace + "aes" → CipherAesNamespace)
                if let Some(inner_ns_name) =
                    tyrus_core::crypto::nested_crypto_inner_type_name(&inner_ty_name, inner_field)
                {
                    if let Some(target) =
                        tyrus_core::crypto::nested_crypto_method_target(inner_ns_name, method)
                    {
                        return Some(self.emit_crypto_runtime_call_typed(target, type_args, args));
                    }
                }
            }
        }

        // Algorithm module types, `uf.find(x)`, `uf.union(x, y)`, etc.
        if let Some(result) = self.emit_algorithm_method_call(object, method, args) {
            return Some(result);
        }

        None
    }

    pub(super) fn emit_console_log(
        &mut self,
        args: &[Expr],
        _obj: &str,
        method: &str,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let output = if matches!(method, "error" | "warn") {
            ConsoleOutput::Stderr
        } else {
            ConsoleOutput::Stdout
        };
        // Only `warn`/`error` colorize; `log` (and `print`/`printRaw`, via
        // `emit_print_builtin`) never do, so a plain log line is never
        // mistaken for a warning/error signal.
        match method {
            "error" => self.emit_colored_console_line(args, output, "red")?,
            "warn" => self.emit_colored_console_line(args, output, "yellow")?,
            _ => self.emit_print_line(args, output, true)?,
        }
        Ok(self.context.i32_type().const_int(0, false).into())
    }

    /// `console.error`/`console.warn`: same emission as `emit_print_line`,
    /// wrapped in an ANSI color that spans the *whole* line -- opened before
    /// the first argument and reset after the last, never per-argument, so
    /// inter-argument spaces stay colored too. Whether to colorize at all is
    /// resolved once at runtime (`tyrus_console_stderr_color_enabled`,
    /// respecting `NO_COLOR`/`FORCE_COLOR`/TTY detection on stderr itself);
    /// the ANSI sequences themselves are compile-time literals, so this adds
    /// no allocation, only a boolean read and two conditional branches.
    ///
    /// When the single-lock fast path applies (see `emit_print_line`), the
    /// open sequence, the content, the reset sequence, and the trailing `\n`
    /// all sit *inside* the same lock/unlock pair -- releasing the lock
    /// between the content and the reset sequence would let another
    /// thread's line interleave right there, uncolored text included, which
    /// would defeat the color entirely.
    fn emit_colored_console_line(
        &mut self,
        args: &[Expr],
        output: ConsoleOutput,
        color: &str,
    ) -> Result<(), String> {
        let open = tyrus_core::style_text::ansi_open(&[color.to_string()])
            .map_err(|name| format!("internal: unknown text style `{name}`"))?;
        self.builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or_else(|| "internal: colored console line outside a function".to_string())?;
        let color_check_fn = self.declare_libc_fn(
            "tyrus_console_stderr_color_enabled",
            &[],
            Some(self.context.bool_type().into()),
        );
        let enabled = self
            .builder
            .build_call(color_check_fn, &[], "console.color.enabled")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();

        if self.print_line_has_union_arg(args) {
            // The union runtime dispatch (`emit_console_log_union`) was never
            // adapted to run under the single-line lock -- see
            // `emit_print_line` for why that is an acceptable, deliberately
            // narrow exception rather than something to force through.
            self.emit_color_branch(enabled, &open, "console.color.open.seq", output);
            self.emit_print_line_unlocked(args, output, false)?;
            self.emit_color_branch(
                enabled,
                tyrus_core::style_text::ANSI_RESET,
                "console.color.reset.seq",
                output,
            );
            self.emit_literal_to("\n", "console.newline", output);
            return Ok(());
        }

        // Pass 1 (unlocked, may call user code that can `throw`): compute
        // every argument's value before the lock is ever taken.
        let pieces = self.collect_print_pieces(args)?;
        // Pass 2 (locked, never calls user code, so it can never `throw`):
        // write the color open sequence, the already-computed values, the
        // color reset sequence, and the newline as one atomic line.
        self.emit_lock_begin(output);
        self.emit_color_branch(enabled, &open, "console.color.open.seq", output);
        self.emit_print_pieces(&pieces, args, output)?;
        self.emit_color_branch(
            enabled,
            tyrus_core::style_text::ANSI_RESET,
            "console.color.reset.seq",
            output,
        );
        self.emit_literal_to("\n", "console.newline", output);
        self.emit_lock_end(output);
        Ok(())
    }

    /// Emits `if enabled { write(text) }` as two basic blocks that merge back
    /// into the caller's insertion point, used for the ANSI open/reset
    /// sequences around a colored console line.
    fn emit_color_branch(
        &mut self,
        enabled: IntValue<'ctx>,
        text: &str,
        name: &str,
        output: ConsoleOutput,
    ) {
        let Some(function) = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
        else {
            return;
        };
        let then_bb = self.context.append_basic_block(function, name);
        let after_bb = self
            .context
            .append_basic_block(function, &format!("{name}.after"));
        self.builder
            .build_conditional_branch(enabled, then_bb, after_bb)
            .unwrap();
        self.builder.position_at_end(then_bb);
        self.emit_literal_to(text, name, output);
        self.builder.build_unconditional_branch(after_bb).unwrap();
        self.builder.position_at_end(after_bb);
    }

    /// `print(...)`, `printRaw(...)`, `printCR(...)`, `printError(...)` and
    /// `printWarn(...)`: ambient global aliases sharing the exact emission
    /// path as `console.log`/`warn`/`error`, just parameterized on the output
    /// stream and whether a trailing `\n` is appended. Returns `Ok(None)` for
    /// any other callee so normal call handling proceeds.
    pub(super) fn emit_print_builtin(
        &mut self,
        callee: &str,
        args: &[Expr],
    ) -> Result<Option<BasicValueEnum<'ctx>>, String> {
        match callee {
            "print" => {
                self.emit_print_line(args, ConsoleOutput::Stdout, true)?;
            }
            "printError" => {
                self.emit_colored_console_line(args, ConsoleOutput::Stderr, "red")?;
            }
            "printWarn" => {
                self.emit_colored_console_line(args, ConsoleOutput::Stderr, "yellow")?;
            }
            "printRaw" => {
                self.emit_print_line(args, ConsoleOutput::Stdout, false)?;
                // Neither `print` nor `console.log` need this: they always
                // end in `\n`, which the OS already flushes on its own (line
                // buffering). `printRaw` doesn't, so without an explicit
                // flush its text can sit in the stdio buffer, invisible,
                // until something else happens to flush it later.
                self.emit_stdout_flush();
            }
            "printCR" => {
                self.emit_print_cr(args)?;
            }
            _ => return Ok(None),
        }
        Ok(Some(self.context.i32_type().const_int(0, false).into()))
    }

    /// `printCR(...)`: `printRaw(...)` that first erases whatever the
    /// previous `printCR` call left on the current line -- `\r` (return to
    /// column 0) followed by the ANSI "clear to end of line" escape
    /// (`\x1B[K`), stateless (no runtime bookkeeping of the previous line's
    /// length, unlike the alternative of re-writing it over with spaces).
    /// Skipped entirely when stdout is not a real terminal
    /// (`tyrus_stdout_is_terminal`, decided once per process): in a pipe or
    /// CI log, `\r\x1B[K` would not clear a line, it would just corrupt the
    /// log with raw escape bytes, so a non-TTY `printCR` degrades to writing
    /// its text plainly, like `printRaw`.
    fn emit_print_cr(&mut self, args: &[Expr]) -> Result<(), String> {
        let is_terminal_fn = self.declare_libc_fn(
            "tyrus_stdout_is_terminal",
            &[],
            Some(self.context.bool_type().into()),
        );
        let is_terminal = self
            .builder
            .build_call(is_terminal_fn, &[], "printcr.is_terminal")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();
        self.emit_color_branch(
            is_terminal,
            "\r\x1B[K",
            "printcr.clear.seq",
            ConsoleOutput::Stdout,
        );
        self.emit_print_line(args, ConsoleOutput::Stdout, false)?;
        self.emit_stdout_flush();
        Ok(())
    }

    /// Declares (if needed) and calls `fflush(NULL)`, which flushes every
    /// open output stream the process has -- simpler and just as effective
    /// as looking up the `stdout` `FILE*` global specifically, since
    /// `printRaw`/`printCR` only ever write to stdout in the first place.
    fn emit_stdout_flush(&mut self) {
        let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
        let f = self.declare_libc_fn(
            "fflush",
            &[ptr_ty.into()],
            Some(self.context.i32_type().into()),
        );
        let null = ptr_ty.const_null();
        self.builder.build_call(f, &[null.into()], "").unwrap();
    }

    /// Shared emission path for `print`, `printRaw`, `console.log`,
    /// `console.warn` and `console.error`. Two passes, in this order:
    ///
    /// 1. **Evaluate** (`collect_print_pieces`, unlocked): compute every
    ///    argument's value, folding consecutive string literals into single
    ///    static runs along the way. This may call arbitrary user code
    ///    (`emit_expr`), which in tyrus can `throw` -- and `throw` unwinds
    ///    via `longjmp` (see `crates/tyrus-core/src/parser.rs`'s
    ///    `catch_ctx_type` docs), which can jump clean out of this function.
    /// 2. **Write** (`emit_print_pieces`, locked via
    ///    `tyrus_stdout_lock_begin`/`tyrus_stderr_lock_begin`): print the
    ///    already-computed values. Nothing in this phase calls into user
    ///    code -- only `printf`/`dprintf` and internal formatting/cleanup
    ///    helpers -- so it can never `throw` and the matching `*_lock_end`
    ///    is always reached.
    ///
    /// Because the lock is never acquired until every argument is already
    /// evaluated, a `throw` triggered by evaluating an argument (e.g.
    /// `print("a", risky(), "b")`) always happens *before* the lock is
    /// taken, so a `longjmp` escaping this function never leaves a lock
    /// behind for another thread to deadlock on.
    ///
    /// A union-typed argument (`emit_console_log_union`'s runtime dispatch)
    /// is the one deliberate exception: its own branchy control flow was
    /// never adapted to run under this lock, so a print line containing one
    /// falls back to the older, unlocked `emit_print_line_unlocked` in full
    /// -- correct and safe (identical to the pre-Fase-3 behavior), simply
    /// without the single-lock-per-line optimization for that line.
    fn emit_print_line(
        &mut self,
        args: &[Expr],
        output: ConsoleOutput,
        newline: bool,
    ) -> Result<(), String> {
        if self.print_line_has_union_arg(args) {
            return self.emit_print_line_unlocked(args, output, newline);
        }
        let pieces = self.collect_print_pieces(args)?;
        self.emit_lock_begin(output);
        self.emit_print_pieces(&pieces, args, output)?;
        if newline {
            self.emit_literal_to("\n", "print.newline", output);
        }
        self.emit_lock_end(output);
        Ok(())
    }

    /// Whether any argument of a `print`/`console.log`-family call would hit
    /// the union runtime-dispatch path -- checked ahead of time, with no
    /// codegen emitted, so the caller can pick the unlocked fallback before
    /// committing to the locked fast path. A pure query (`&self`): both
    /// `expr_type_hint`/`resolve_type` and `load_var` only read already
    /// computed metadata, so calling this ahead of the real emission changes
    /// nothing about it.
    fn print_line_has_union_arg(&self, args: &[Expr]) -> bool {
        args.iter().any(|arg| {
            if matches!(arg.kind(), ExprKind::StrLit(_)) {
                return false;
            }
            let type_hint = self
                .expr_type_hint(arg)
                .map(|hint| self.resolve_type(&hint));
            matches!(
                type_hint.as_ref().map(transparent_codegen_type).cloned(),
                Some(Type::Union(_))
            )
        })
    }

    /// The pre-Fase-3 emission path, kept verbatim as the fallback for a
    /// print line containing a union-typed argument (see
    /// `print_line_has_union_arg`). Still does the Fase-2 literal folding;
    /// just never takes the single-line lock.
    fn emit_print_line_unlocked(
        &mut self,
        args: &[Expr],
        output: ConsoleOutput,
        newline: bool,
    ) -> Result<(), String> {
        let mut literal_run = String::new();
        for (index, arg) in args.iter().enumerate() {
            match arg.kind() {
                ExprKind::StrLit(s) => {
                    if index > 0 {
                        literal_run.push(' ');
                    }
                    literal_run.push_str(s);
                }
                _ => {
                    if !literal_run.is_empty() {
                        self.emit_literal_to(&literal_run, "print.str", output);
                        literal_run.clear();
                    }
                    if index > 0 {
                        self.emit_literal_to(" ", "print.arg.space", output);
                    }
                    // Resolve enum/alias hints to their underlying representation
                    // so an enum-typed value prints by its repr (e.g. bool enums
                    // print `true`/`false`, not `1`/`0`).
                    let type_hint = self
                        .expr_type_hint(arg)
                        .map(|hint| self.resolve_type(&hint));
                    // A union is dispatched on its tag by
                    // `emit_print_value_inline_to`, like every other type. It
                    // used to be special-cased here, reachable only for a bare
                    // variable, and it `return`ed instead of continuing the
                    // loop, which silently dropped every later argument and
                    // the trailing newline.
                    let val = self.emit_expr(arg)?;
                    self.emit_print_value_inline_to(
                        val,
                        type_hint.as_ref().unwrap_or(&Type::Unknown),
                        false,
                        output,
                    )?;
                    if !self.async_results.is_empty() {
                        if let Some(ty) = type_hint
                            .as_ref()
                            .filter(|ty| self.async_owned_value_supported(ty))
                        {
                            self.emit_async_cleanup_source_expression(val, ty, arg)?;
                        }
                    }
                }
            }
        }
        if !literal_run.is_empty() {
            self.emit_literal_to(&literal_run, "print.str", output);
        }
        if newline {
            self.emit_literal_to("\n", "print.newline", output);
        }
        Ok(())
    }

    /// Pass 1 of the locked fast path: evaluates every argument (may call
    /// user code, may `throw`) and folds consecutive string literals into
    /// single runs, same as `emit_print_line_unlocked`, but *without*
    /// writing anything yet -- writing is `emit_print_pieces`'s job, run
    /// only after the caller has taken the print lock.
    fn collect_print_pieces(&mut self, args: &[Expr]) -> Result<Vec<PrintPiece<'ctx>>, String> {
        let mut pieces = Vec::new();
        let mut literal_run = String::new();
        for (index, arg) in args.iter().enumerate() {
            match arg.kind() {
                ExprKind::StrLit(s) => {
                    if index > 0 {
                        literal_run.push(' ');
                    }
                    literal_run.push_str(s);
                }
                _ => {
                    if !literal_run.is_empty() {
                        pieces.push(PrintPiece::Literal {
                            text: std::mem::take(&mut literal_run),
                            name: "print.str",
                        });
                    }
                    if index > 0 {
                        pieces.push(PrintPiece::Literal {
                            text: " ".to_string(),
                            name: "print.arg.space",
                        });
                    }
                    let type_hint = self
                        .expr_type_hint(arg)
                        .map(|hint| self.resolve_type(&hint))
                        .unwrap_or(Type::Unknown);
                    let val = self.emit_expr(arg)?;
                    pieces.push(PrintPiece::Value {
                        val,
                        type_hint,
                        arg_index: index,
                    });
                }
            }
        }
        if !literal_run.is_empty() {
            pieces.push(PrintPiece::Literal {
                text: literal_run,
                name: "print.str",
            });
        }
        Ok(pieces)
    }

    /// Pass 2 of the locked fast path: writes pieces already computed by
    /// `collect_print_pieces`. Never calls user code -- only
    /// `emit_literal_to` (`printf`/`dprintf`) and internal formatting/
    /// cleanup helpers -- so it can never `throw`, which is exactly what
    /// lets the caller safely wrap this in a lock.
    fn emit_print_pieces(
        &mut self,
        pieces: &[PrintPiece<'ctx>],
        args: &[Expr],
        output: ConsoleOutput,
    ) -> Result<(), String> {
        for piece in pieces {
            match piece {
                PrintPiece::Literal { text, name } => self.emit_literal_to(text, name, output),
                PrintPiece::Value {
                    val,
                    type_hint,
                    arg_index,
                } => {
                    self.emit_print_value_inline_to(*val, type_hint, false, output)?;
                    // Printing borrows an existing binding. The generic async
                    // source-cleanup routine also implements ownership
                    // transfer for move-only native handles, so invoking it on
                    // an identifier would mark that frame local uninitialized
                    // and suppress its eventual drop. Fresh expressions still
                    // need their ordinary temporary cleanup after printing.
                    if !matches!(args[*arg_index].kind(), ExprKind::Ident(_))
                        && !self.async_results.is_empty()
                        && self.async_owned_value_supported(type_hint)
                    {
                        self.emit_async_cleanup_source_expression(
                            *val,
                            type_hint,
                            &args[*arg_index],
                        )?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Declares (if needed) and calls `tyrus_stdout_lock_begin`/
    /// `tyrus_stderr_lock_begin` (`crates/tyrus-runtime/src/print_lock.rs`).
    fn emit_lock_begin(&mut self, output: ConsoleOutput) {
        let name = match output {
            ConsoleOutput::Stdout => "tyrus_stdout_lock_begin",
            ConsoleOutput::Stderr => "tyrus_stderr_lock_begin",
        };
        let f = self.declare_libc_fn(name, &[], None);
        self.builder.build_call(f, &[], "").unwrap();
    }

    /// Declares (if needed) and calls `tyrus_stdout_lock_end`/
    /// `tyrus_stderr_lock_end` (`crates/tyrus-runtime/src/print_lock.rs`).
    fn emit_lock_end(&mut self, output: ConsoleOutput) {
        let name = match output {
            ConsoleOutput::Stdout => "tyrus_stdout_lock_end",
            ConsoleOutput::Stderr => "tyrus_stderr_lock_end",
        };
        let f = self.declare_libc_fn(name, &[], None);
        self.builder.build_call(f, &[], "").unwrap();
    }

    /// Emit a runtime dispatch over union variants for `console.log`.
    fn emit_console_log_union(
        &mut self,
        union_ptr: PointerValue<'ctx>,
        variants: &[Type],
        output: ConsoleOutput,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let tag = self.load_union_tag(variants, union_ptr)?;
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
            let payload = self.load_union_payload(
                variants,
                union_ptr,
                &variants[i],
                &format!("log.val.{i}"),
            )?;
            self.emit_print_value_inline_to(payload, &variants[i], false, output)?;
            self.builder.build_unconditional_branch(merge_bb).unwrap();

            prev_cmp_bb = miss_bb;
        }

        self.builder.position_at_end(merge_bb);
        Ok(self.context.i32_type().const_int(0, false).into())
    }

    fn emit_print_value_inline_to(
        &mut self,
        val: BasicValueEnum<'ctx>,
        hint: &Type,
        quote_strings: bool,
        output: ConsoleOutput,
    ) -> Result<(), String> {
        // Decided by the value's own shape, before any hint is consulted: a
        // string carries its lengths in the value itself, so it prints
        // correctly even where the static hint is absent or too general to
        // name it.
        // A regex prints as the string it carries, so it takes the same path as
        // a value that is already a string.
        if val.is_struct_value() && val.into_struct_value().get_type() == self.string_type()
            || matches!(hint, Type::Regex)
        {
            if quote_strings {
                self.emit_print_string_quoted_to(val.into_struct_value(), output);
            } else {
                self.emit_print_string_to(val.into_struct_value(), output);
            }
        } else if matches!(hint, Type::Bool) {
            let true_value = self
                .const_string_abi("true", "bool.true")
                .into_struct_value();
            let false_value = self
                .const_string_abi("false", "bool.false")
                .into_struct_value();
            let text = self
                .builder
                .build_select(val.into_int_value(), true_value, false_value, "bool.text")
                .unwrap();
            self.emit_print_string_to(text.into_struct_value(), output);
        } else if matches!(transparent_codegen_type(hint), Type::Char) && val.is_int_value() {
            // A `char` prints as its character, not as its code point.
            let text = self.emit_format_char(val.into_int_value());
            self.emit_print_string_to(text, output);
            self.emit_string_release(text)
                .expect("releasing a rendered string is always emittable");
        } else if val.is_int_value() {
            let is_unsigned = is_unsigned_int_type(hint);
            let int_val = self.promote_int_for_printf(val.into_int_value(), is_unsigned);
            let bits = int_val.get_type().get_bit_width();
            let (fmt_str, display_val): (&str, BasicValueEnum<'ctx>) = match (bits, is_unsigned) {
                (32, true) => ("%u", int_val.into()),
                (64, true) => ("%llu", int_val.into()),
                (128, true) => {
                    let print = self.declare_print_u128(output);
                    self.builder
                        .build_call(print, &[int_val.into()], "")
                        .unwrap();
                    return Ok(());
                }
                (32, false) => ("%d", int_val.into()),
                (64, false) => ("%lld", int_val.into()),
                (128, false) => {
                    let print = self.declare_print_i128(output);
                    self.builder
                        .build_call(print, &[int_val.into()], "")
                        .unwrap();
                    return Ok(());
                }
                _ => ("%d", int_val.into()),
            };
            self.emit_printf_to(fmt_str, &[display_val.into()], "fmt", output);
        } else if val.is_float_value() {
            let float = val.into_float_value();
            if matches!(transparent_codegen_type(hint), Type::F128) {
                let print = self.declare_print_f128(output);
                self.builder.build_call(print, &[float.into()], "").unwrap();
                return Ok(());
            }
            let text = self.emit_format_f64(float);
            self.emit_print_string_to(text, output);
            // `emit_format_f64` hands back a fresh `malloc`'d buffer every
            // call and never registers or frees it itself, deliberately,
            // since its other callers (a template literal's interpolation)
            // already track and free it on their own terms. This one never
            // did: every `console.log` of a plain float, or a float nested
            // in a tuple/array/object, leaked its rendered buffer.
            self.emit_string_release(text)
                .expect("releasing a rendered string is always emittable");
        } else if val.is_struct_value() {
            match transparent_codegen_type(hint).clone() {
                Type::Decimal => {
                    // Decimal rendering writes directly to the destination file
                    // descriptor so it can print the full finite range without
                    // allocating a language string. Flush preceding `printf`
                    // output first, otherwise a decimal can overtake earlier
                    // arguments still held in libc's stdout/stderr buffer.
                    self.emit_stdout_flush();
                    let value = val.into_struct_value();
                    let coefficient = self
                        .builder
                        .build_extract_value(value, 0, "print.decimal.coefficient")
                        .unwrap();
                    let exponent = self
                        .builder
                        .build_extract_value(value, 1, "print.decimal.exponent")
                        .unwrap();
                    let fd = match output {
                        ConsoleOutput::Stdout => 1,
                        ConsoleOutput::Stderr => 2,
                    };
                    let print = self.declare_libc_fn(
                        "tyrus_decimal_print",
                        &[
                            self.context.i128_type().into(),
                            self.context.i32_type().into(),
                            self.context.i32_type().into(),
                        ],
                        None,
                    );
                    self.builder
                        .build_call(
                            print,
                            &[
                                coefficient.into(),
                                exponent.into(),
                                self.context.i32_type().const_int(fd, false).into(),
                            ],
                            "",
                        )
                        .unwrap();
                }
                Type::Named(name) if self.interfaces.contains_key(name.as_str()) => {
                    self.emit_print_struct_to(val.into_struct_value(), &name, false, output);
                }
                Type::Object(fields) => {
                    self.emit_print_object_fields_to(
                        val.into_struct_value(),
                        &fields,
                        false,
                        output,
                    );
                }
                Type::Tuple(elements) => {
                    self.emit_print_tuple_to(val.into_struct_value(), &elements, false, output);
                }
                Type::Array(element) => {
                    self.emit_print_array_to(val.into_struct_value(), &element, false, output);
                }
                // A union carries its variant in a tag, so which renderer to
                // use is a runtime question. The value has to be back in
                // memory for that: the tag and the payload are read by
                // `getelementptr`, and a value that arrived by `extractvalue`
                // (an interface field, a call result, an element) has no
                // address of its own.
                Type::Union(variants) => {
                    let slot = self
                        .builder
                        .build_alloca(self.union_llvm_type(&variants), "print.union")
                        .map_err(|error| error.to_string())?;
                    self.builder
                        .build_store(slot, val)
                        .map_err(|error| error.to_string())?;
                    self.emit_console_log_union(slot, &variants, output)?;
                }
                other => {
                    // Not "internal": nothing is inconsistent here, printing
                    // simply has no rendering for this type. Saying "internal"
                    // told the reader their compiler was broken, and the type
                    // was printed with the module prefix code generation adds,
                    // so the name in the message was not the name they wrote.
                    let name = match &other {
                        Type::Named(name) => {
                            tyrus_core::module_loader::original_global_name(name).to_string()
                        }
                        other => other.to_string(),
                    };
                    return Err(format!(
                        "error: `console.log` cannot render a value of type `{name}` yet; format the parts you want to see, or add a `toString()` to the type"
                    ));
                }
            }
        } else if val.is_pointer_value() {
            if quote_strings {
                self.emit_printf_to("\"%s\"", &[val.into()], "print.ptr.quoted", output);
            } else {
                self.emit_printf_to("%s", &[val.into()], "print.ptr", output);
            }
        }
        Ok(())
    }

    /// Print a tuple value as `[e0, e1, ...]`. `newline` appends a trailing
    /// newline (top-level `console.log`); nested tuples pass `false`.
    fn emit_print_tuple_to(
        &self,
        tuple_val: StructValue<'ctx>,
        elements: &[Type],
        newline: bool,
        output: ConsoleOutput,
    ) {
        let emit_literal = |text: &str, name: &str| {
            self.emit_literal_to(text, name, output);
        };
        emit_literal("[", "tuple.open");
        for (index, element) in elements.iter().enumerate() {
            if index > 0 {
                emit_literal(", ", "tuple.sep");
            }
            let value = self
                .builder
                .build_extract_value(tuple_val, index as u32, "tuple_element")
                .unwrap();
            self.emit_print_scalar_inline_to(value, element, output);
        }
        emit_literal(if newline { "]\n" } else { "]" }, "tuple.close");
    }

    /// Print an array as `[e0, e1, …]`. `newline` appends a trailing newline
    /// (top-level `console.log`); nested arrays pass `false`. The length is only
    /// known at runtime, so this emits a loop. The array is laid out as
    /// `{ data: ptr, length: i64, capacity: i64 }` (see `emit_array_literal`).
    fn emit_print_array_to(
        &self,
        array_val: StructValue<'ctx>,
        element: &Type,
        newline: bool,
        output: ConsoleOutput,
    ) {
        let emit_literal = |text: &str, name: &str| {
            self.emit_literal_to(text, name, output);
        };

        let Some(function) = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
        else {
            return;
        };

        let data = self
            .builder
            .build_extract_value(array_val, 0, "array.print.data")
            .unwrap()
            .into_pointer_value();
        let length = self
            .builder
            .build_extract_value(array_val, 1, "array.print.len")
            .unwrap()
            .into_int_value();

        let idx_type = self.usize_type();
        let length = self.truncate_to_usize(length);
        let element_llvm = self.llvm_type(element);
        let index_slot = self
            .entry_alloca(idx_type, "array.print.idx")
            .expect("an entry-block slot inside a function is always emittable");
        self.builder
            .build_store(index_slot, idx_type.const_zero())
            .unwrap();

        emit_literal("[", "array.print.open");

        let cond_bb = self
            .context
            .append_basic_block(function, "array.print.cond");
        let body_bb = self
            .context
            .append_basic_block(function, "array.print.body");
        let end_bb = self.context.append_basic_block(function, "array.print.end");
        self.builder.build_unconditional_branch(cond_bb).unwrap();

        // cond: index < length ?
        self.builder.position_at_end(cond_bb);
        let index = self
            .builder
            .build_load(idx_type, index_slot, "array.print.i")
            .unwrap()
            .into_int_value();
        let in_bounds = self
            .builder
            .build_int_compare(IntPredicate::SLT, index, length, "array.print.cmp")
            .unwrap();
        self.builder
            .build_conditional_branch(in_bounds, body_bb, end_bb)
            .unwrap();

        // body: print ", " before every element but the first, then the element.
        self.builder.position_at_end(body_bb);
        let is_first = self
            .builder
            .build_int_compare(
                IntPredicate::EQ,
                index,
                idx_type.const_zero(),
                "array.print.first",
            )
            .unwrap();
        let sep_bb = self.context.append_basic_block(function, "array.print.sep");
        let elem_bb = self
            .context
            .append_basic_block(function, "array.print.elem");
        self.builder
            .build_conditional_branch(is_first, elem_bb, sep_bb)
            .unwrap();

        self.builder.position_at_end(sep_bb);
        emit_literal(", ", "array.print.sep.text");
        self.builder.build_unconditional_branch(elem_bb).unwrap();

        self.builder.position_at_end(elem_bb);
        let slot = unsafe {
            self.builder
                .build_gep(element_llvm, data, &[index], "array.print.slot")
                .unwrap()
        };
        let element_value = self
            .builder
            .build_load(element_llvm, slot, "array.print.value")
            .unwrap();
        self.emit_print_scalar_inline_to(element_value, element, output);
        let next = self
            .builder
            .build_int_add(index, idx_type.const_int(1, false), "array.print.next")
            .unwrap();
        self.builder.build_store(index_slot, next).unwrap();
        self.builder.build_unconditional_branch(cond_bb).unwrap();

        self.builder.position_at_end(end_bb);
        emit_literal(if newline { "]\n" } else { "]" }, "array.print.close");

        // The loop's `sep`/`elem` blocks (and any nested array's blocks) were
        // appended after `end_bb`. Keep `end_bb` as the function's last block so
        // `finish_main`, which appends the implicit `return` to main's final
        // block, targets the array's actual exit rather than a loop-body block.
        if let Some(last) = function.get_last_basic_block() {
            if last != end_bb {
                let _ = end_bb.move_after(last);
            }
        }
    }

    /// Format a float as a C string using the runtime's display rules
    /// (shortest round-trip, keeping a trailing `.0` for integral values).
    pub(super) fn emit_format_f64(&self, float: FloatValue<'ctx>) -> StructValue<'ctx> {
        let f64_type = self.context.f64_type();
        // An `f32` is formatted at its own width. Widening it to `f64` first
        // would print the widening artifact instead of the value the program
        // holds: `0.1f32` came out as `0.10000000149011612`, the shortest text
        // that round-trips the widened `f64` rather than the `f32`.
        if float.get_type() == self.context.f32_type() {
            let format_f32 = self.declare_libc_fn(
                "tyrus_format_f32",
                &[self.context.f32_type().into()],
                Some(self.string_abi_type()),
            );
            return self
                .builder
                .build_call(format_f32, &[float.into()], "float_fmt")
                .unwrap()
                .try_as_basic_value()
                .basic()
                .unwrap()
                .into_struct_value();
        }
        let f64_val = if float.get_type() == f64_type {
            float
        } else if float.get_type().get_bit_width() < f64_type.get_bit_width() {
            self.builder
                .build_float_ext(float, f64_type, "float_fmt_ext")
                .unwrap()
        } else {
            self.builder
                .build_float_trunc(float, f64_type, "float_fmt_trunc")
                .unwrap()
        };
        let format_fn = self.declare_libc_fn(
            "tyrus_format_f64",
            &[f64_type.into()],
            Some(self.string_abi_type()),
        );
        self.builder
            .build_call(format_fn, &[f64_val.into()], "float_fmt")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_struct_value()
    }

    /// Format a float with an exact decimal-place count, the template
    /// literal `${x:.Nf}` specifier, instead of the shortest round-trip
    /// rendering `emit_format_f64` produces.
    pub(super) fn emit_format_f64_precision(
        &self,
        float: FloatValue<'ctx>,
        precision: u32,
    ) -> StructValue<'ctx> {
        let f64_type = self.context.f64_type();
        let f64_val = if float.get_type() == f64_type {
            float
        } else if float.get_type().get_bit_width() < f64_type.get_bit_width() {
            self.builder
                .build_float_ext(float, f64_type, "float_fmt_precision_ext")
                .unwrap()
        } else {
            self.builder
                .build_float_trunc(float, f64_type, "float_fmt_precision_trunc")
                .unwrap()
        };
        let i32_type = self.context.i32_type();
        let format_fn = self.declare_libc_fn(
            "tyrus_format_f64_precision",
            &[f64_type.into(), i32_type.into()],
            Some(self.string_abi_type()),
        );
        self.builder
            .build_call(
                format_fn,
                &[
                    f64_val.into(),
                    i32_type.const_int(precision as u64, false).into(),
                ],
                "float_fmt_precision",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_struct_value()
    }

    /// Format an integer zero-padded to a total width, the template literal
    /// `${x:0Nd}` specifier, widening to 128 bits first exactly like the
    /// plain (unformatted) integer path does, so a narrow or unsigned type
    /// renders correctly through the same varargs call.
    pub(super) fn emit_format_int_padded(
        &self,
        integer: IntValue<'ctx>,
        hint: Option<&Type>,
        width: u32,
    ) -> StructValue<'ctx> {
        let i32_type = self.context.i32_type();
        let i128_type = self.context.i128_type();
        let unsigned = hint.is_some_and(is_unsigned_int_type);
        let (widened, formatter) = if unsigned {
            (
                self.builder
                    .build_int_z_extend(integer, i128_type, "format_padded.u128")
                    .unwrap(),
                "tyrus_format_u128_padded",
            )
        } else {
            (
                self.builder
                    .build_int_s_extend(integer, i128_type, "format_padded.i128")
                    .unwrap(),
                "tyrus_format_i128_padded",
            )
        };
        let format_fn = self.declare_libc_fn(
            formatter,
            &[i128_type.into(), i32_type.into()],
            Some(self.string_abi_type()),
        );
        self.builder
            .build_call(
                format_fn,
                &[
                    widened.into(),
                    i32_type.const_int(width as u64, false).into(),
                ],
                "format_padded",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_struct_value()
    }

    /// Render a `char` (a code point in a 32-bit integer) as its UTF-8 text.
    pub(super) fn emit_format_char(&self, code_point: IntValue<'ctx>) -> StructValue<'ctx> {
        let i32_type = self.context.i32_type();
        let format_fn = self.declare_libc_fn(
            "tyrus_format_char",
            &[i32_type.into()],
            Some(self.string_abi_type()),
        );
        self.builder
            .build_call(format_fn, &[code_point.into()], "char_fmt")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_struct_value()
    }

    /// The `char` methods. Case mapping answers with another `char`; the
    /// predicates answer with a `boolean`; `toString` renders the character. Each
    /// one is a call into the runtime, which owns the Unicode tables.
    fn emit_char_method(
        &mut self,
        object: &Expr,
        method: &str,
    ) -> Option<Result<BasicValueEnum<'ctx>, String>> {
        let runtime = match method {
            "toUpperCase" => "tyrus_char_to_upper",
            "toLowerCase" => "tyrus_char_to_lower",
            "isDigit" => "tyrus_char_is_digit",
            "isAlphabetic" => "tyrus_char_is_alphabetic",
            "isAlphanumeric" => "tyrus_char_is_alphanumeric",
            "isWhitespace" => "tyrus_char_is_whitespace",
            "toString" => {
                let value = match self.emit_expr(object) {
                    Ok(value) => value,
                    Err(error) => return Some(Err(error)),
                };
                let text = self.emit_format_char(value.into_int_value());
                self.record_owned_native_result(text.into(), Type::Str);
                return Some(Ok(text.into()));
            }
            _ => return None,
        };
        let value = match self.emit_expr(object) {
            Ok(value) => value,
            Err(error) => return Some(Err(error)),
        };
        let i32_type = self.context.i32_type();
        let returns_bool = method.starts_with("is");
        let return_type: BasicTypeEnum<'ctx> = if returns_bool {
            self.context.bool_type().into()
        } else {
            i32_type.into()
        };
        let function = self.declare_libc_fn(runtime, &[i32_type.into()], Some(return_type));
        let result = self
            .builder
            .build_call(function, &[value.into()], "char.method")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap();
        Some(Ok(result))
    }

    fn emit_literal_to(&self, text: &str, name: &str, output: ConsoleOutput) {
        self.emit_printf_to(text, &[], name, output);
    }

    /// Print a string by its recorded byte length rather than through
    /// `printf("%s")`.
    ///
    /// `%s` reads until the first NUL byte, so it printed a prefix of any
    /// string that held one, the truncation this representation exists to
    /// remove. `tyrus_print_str` writes exactly `byte_len` bytes, through the
    /// same libc stream `printf` writes to, so a line assembled from several
    /// calls still comes out in order.
    fn emit_print_string_to(&self, value: StructValue<'ctx>, output: ConsoleOutput) {
        let i32_type = self.context.i32_type();
        let print = self.declare_libc_fn(
            "tyrus_print_str",
            &[self.string_abi_type(), i32_type.into()],
            None,
        );
        let fd = match output {
            ConsoleOutput::Stdout => 1,
            ConsoleOutput::Stderr => 2,
        };
        self.builder
            .build_call(
                print,
                &[value.into(), i32_type.const_int(fd, false).into()],
                "",
            )
            .unwrap();
    }

    /// Print a string wrapped in double quotes, how a string reads when it is
    /// nested inside an array, tuple or object rather than logged on its own.
    fn emit_print_string_quoted_to(&self, value: StructValue<'ctx>, output: ConsoleOutput) {
        self.emit_literal_to("\"", "print.str.open", output);
        self.emit_print_string_to(value, output);
        self.emit_literal_to("\"", "print.str.close", output);
    }

    fn emit_printf_to(
        &self,
        fmt: &str,
        args: &[BasicMetadataValueEnum<'ctx>],
        name: &str,
        output: ConsoleOutput,
    ) {
        let fmt_ptr = self.builder.build_global_string_ptr(fmt, name).unwrap();
        let mut call_args = Vec::with_capacity(args.len() + 2);
        match output {
            ConsoleOutput::Stdout => {
                call_args.push(fmt_ptr.as_pointer_value().into());
                call_args.extend_from_slice(args);
                self.builder
                    .build_call(self.declare_printf(), &call_args, "")
                    .unwrap();
            }
            ConsoleOutput::Stderr => {
                call_args.push(self.context.i32_type().const_int(2, false).into());
                call_args.push(fmt_ptr.as_pointer_value().into());
                call_args.extend_from_slice(args);
                self.builder
                    .build_call(self.declare_dprintf(), &call_args, "")
                    .unwrap();
            }
        }
    }

    /// Print an interface/struct value as `{ field: value, ... }`. An optional
    /// field that is absent (`null`) is omitted entirely, matching how an unset
    /// optional property reads in TypeScript, so separators are decided at
    /// runtime via a `printed` flag.
    fn emit_print_struct_to(
        &self,
        struct_val: StructValue<'ctx>,
        type_name: &str,
        newline: bool,
        output: ConsoleOutput,
    ) {
        // Rendered in the order the source declared the fields, which is not
        // the order they are stored in: a reader recognizes the interface they
        // wrote, not the layout the compiler chose.
        let Some(fields) = self.declared_fields_with_index(&Type::Named(type_name.to_string()))
        else {
            return;
        };
        self.emit_print_fields_to(struct_val, &fields, newline, output);
    }

    /// A structural object is stored exactly as its type lists it, so each
    /// field's declared position is its storage position.
    fn emit_print_object_fields_to(
        &self,
        struct_val: StructValue<'ctx>,
        fields: &[Field],
        newline: bool,
        output: ConsoleOutput,
    ) {
        let fields: Vec<(u32, Field)> = fields
            .iter()
            .enumerate()
            .map(|(index, field)| (index as u32, field.clone()))
            .collect();
        self.emit_print_fields_to(struct_val, &fields, newline, output);
    }

    /// Print each field, taking its label from the name and its value from the
    /// position it is stored at.
    fn emit_print_fields_to(
        &self,
        struct_val: StructValue<'ctx>,
        fields: &[(u32, Field)],
        newline: bool,
        output: ConsoleOutput,
    ) {
        let Some(function) = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
        else {
            return;
        };
        let bool_ty = self.context.bool_type();
        let printed = self.entry_alloca(bool_ty, "obj.printed").unwrap();
        self.builder
            .build_store(printed, bool_ty.const_zero())
            .unwrap();

        self.emit_literal_to("{", "obj.open", output);
        for (index, field) in fields {
            let storage = field_storage_type(field);
            let field_val = self
                .builder
                .build_extract_value(struct_val, *index, &field.name)
                .unwrap();
            if let Type::Optional(inner) = &storage {
                // Absent (`null`) optionals are skipped; only present ones print.
                let ptr = field_val.into_pointer_value();
                let is_null = self.builder.build_is_null(ptr, "obj.opt.null").unwrap();
                let print_bb = self.context.append_basic_block(function, "obj.field.print");
                let cont_bb = self.context.append_basic_block(function, "obj.field.cont");
                self.builder
                    .build_conditional_branch(is_null, cont_bb, print_bb)
                    .unwrap();
                self.builder.position_at_end(print_bb);
                self.emit_obj_separator_to(function, printed, output);
                self.emit_literal_to(&format!("{}: ", field.name), "obj.label", output);
                let inner_ty = self.llvm_type(inner);
                let loaded = self
                    .builder
                    .build_load(inner_ty, ptr, "obj.opt.load")
                    .unwrap();
                self.emit_print_scalar_inline_to(loaded, inner, output);
                self.builder
                    .build_store(printed, bool_ty.const_int(1, false))
                    .unwrap();
                self.builder.build_unconditional_branch(cont_bb).unwrap();
                self.builder.position_at_end(cont_bb);
            } else {
                self.emit_obj_separator_to(function, printed, output);
                self.emit_literal_to(&format!("{}: ", field.name), "obj.label", output);
                self.emit_print_scalar_inline_to(field_val, &storage, output);
                self.builder
                    .build_store(printed, bool_ty.const_int(1, false))
                    .unwrap();
            }
        }

        // Close with a leading space only when at least one field was printed,
        // so an all-absent object reads as `{}` rather than `{  }`.
        let printed_val = self
            .builder
            .build_load(bool_ty, printed, "obj.printed.final")
            .unwrap()
            .into_int_value();
        let with_space = self.context.append_basic_block(function, "obj.close.space");
        let no_space = self.context.append_basic_block(function, "obj.close.empty");
        let done = self.context.append_basic_block(function, "obj.close.done");
        self.builder
            .build_conditional_branch(printed_val, with_space, no_space)
            .unwrap();
        self.builder.position_at_end(with_space);
        self.emit_literal_to(
            if newline { " }\n" } else { " }" },
            "obj.close.space.text",
            output,
        );
        self.builder.build_unconditional_branch(done).unwrap();
        self.builder.position_at_end(no_space);
        self.emit_literal_to(
            if newline { "}\n" } else { "}" },
            "obj.close.empty.text",
            output,
        );
        self.builder.build_unconditional_branch(done).unwrap();
        self.builder.position_at_end(done);
    }

    /// Emit the separator before an object field: `", "` when a field was already
    /// printed, otherwise `" "` (the opening space after `{`).
    fn emit_obj_separator_to(
        &self,
        function: FunctionValue<'ctx>,
        printed: PointerValue<'ctx>,
        output: ConsoleOutput,
    ) {
        let bool_ty = self.context.bool_type();
        let printed_val = self
            .builder
            .build_load(bool_ty, printed, "obj.sep.printed")
            .unwrap()
            .into_int_value();
        let comma_bb = self.context.append_basic_block(function, "obj.sep.comma");
        let space_bb = self.context.append_basic_block(function, "obj.sep.space");
        let after_bb = self.context.append_basic_block(function, "obj.sep.after");
        self.builder
            .build_conditional_branch(printed_val, comma_bb, space_bb)
            .unwrap();
        let emit = |text: &str, name: &str| {
            self.emit_literal_to(text, name, output);
        };
        self.builder.position_at_end(comma_bb);
        emit(", ", "obj.sep.comma.text");
        self.builder.build_unconditional_branch(after_bb).unwrap();
        self.builder.position_at_end(space_bb);
        emit(" ", "obj.sep.space.text");
        self.builder.build_unconditional_branch(after_bb).unwrap();
        self.builder.position_at_end(after_bb);
    }

    /// Print a single value without a trailing newline; strings are quoted and
    /// optionals render as `undefined` when absent. Used for object fields.
    fn emit_print_scalar_inline_to(
        &self,
        val: BasicValueEnum<'ctx>,
        hint: &Type,
        output: ConsoleOutput,
    ) {
        let printf_str = |fmt: &str, arg: BasicMetadataValueEnum<'ctx>, name: &str| {
            self.emit_printf_to(fmt, &[arg], name, output);
        };
        // As in `emit_print_value_inline_to`, a string is recognized by its own
        // shape before the hint is consulted, and printed by length.
        if val.is_struct_value() && val.into_struct_value().get_type() == self.string_type() {
            self.emit_print_string_quoted_to(val.into_struct_value(), output);
            return;
        }
        match transparent_codegen_type(hint) {
            Type::Bool => {
                let truthy = self
                    .const_string_abi("true", "obj.bool.true")
                    .into_struct_value();
                let falsy = self
                    .const_string_abi("false", "obj.bool.false")
                    .into_struct_value();
                let text = self
                    .builder
                    .build_select(val.into_int_value(), truthy, falsy, "obj.bool.text")
                    .unwrap();
                self.emit_print_string_to(text.into_struct_value(), output);
            }
            Type::Optional(inner) => {
                let ptr = val.into_pointer_value();
                let is_null = self.builder.build_is_null(ptr, "obj.opt.null").unwrap();
                let func = self
                    .builder
                    .get_insert_block()
                    .and_then(|block| block.get_parent());
                let Some(func) = func else { return };
                let null_bb = self.context.append_basic_block(func, "obj.opt.none");
                let some_bb = self.context.append_basic_block(func, "obj.opt.some");
                let cont_bb = self.context.append_basic_block(func, "obj.opt.cont");
                self.builder
                    .build_conditional_branch(is_null, null_bb, some_bb)
                    .unwrap();
                self.builder.position_at_end(null_bb);
                let undefined = self
                    .const_string_abi("undefined", "obj.opt.undef")
                    .into_struct_value();
                self.emit_print_string_to(undefined, output);
                self.builder.build_unconditional_branch(cont_bb).unwrap();
                self.builder.position_at_end(some_bb);
                // Optionals box their payload behind a pointer (see emit_expr_as):
                // load the stored value before printing it.
                let inner_ty = self.llvm_type(inner);
                let loaded = self
                    .builder
                    .build_load(inner_ty, ptr, "obj.opt.load")
                    .unwrap();
                self.emit_print_scalar_inline_to(loaded, inner, output);
                self.builder.build_unconditional_branch(cont_bb).unwrap();
                self.builder.position_at_end(cont_bb);
            }
            Type::Named(name) if self.interfaces.contains_key(name.as_str()) => {
                self.emit_print_struct_to(val.into_struct_value(), name, false, output);
            }
            Type::Object(fields) => {
                self.emit_print_object_fields_to(val.into_struct_value(), fields, false, output);
            }
            Type::Tuple(elements) => {
                self.emit_print_tuple_to(val.into_struct_value(), elements, false, output);
            }
            Type::Array(element) => {
                self.emit_print_array_to(val.into_struct_value(), element, false, output);
            }
            Type::Char if val.is_int_value() => {
                let text = self.emit_format_char(val.into_int_value());
                self.emit_print_string_to(text, output);
                self.emit_string_release(text)
                    .expect("releasing a rendered string is always emittable");
            }
            hint if val.is_int_value() => {
                let unsigned = is_unsigned_int_type(hint);
                let int_val = self.promote_int_for_printf(val.into_int_value(), unsigned);
                let bits = int_val.get_type().get_bit_width();
                let fmt = match (bits, unsigned) {
                    (128, true) => {
                        let print = self.declare_print_u128(output);
                        self.builder
                            .build_call(print, &[int_val.into()], "")
                            .unwrap();
                        return;
                    }
                    (128, false) => {
                        let print = self.declare_print_i128(output);
                        self.builder
                            .build_call(print, &[int_val.into()], "")
                            .unwrap();
                        return;
                    }
                    (64, true) => "%llu",
                    (64, false) => "%lld",
                    (_, true) => "%u",
                    (_, false) => "%d",
                };
                printf_str(fmt, int_val.into(), "obj.fmt.int");
            }
            _ if val.is_float_value() => {
                let text = self.emit_format_f64(val.into_float_value());
                self.emit_print_string_to(text, output);
                self.emit_string_release(text)
                    .expect("releasing a rendered string is always emittable");
            }
            _ => {}
        }
    }

    /// C varargs promote anything narrower than `int` to `int`, so an `i8`/`i16`
    /// value must be widened before it reaches `printf`, extended with its sign
    /// when the source type is signed, with zeroes when it is unsigned.
    fn promote_int_for_printf(&self, value: IntValue<'ctx>, unsigned: bool) -> IntValue<'ctx> {
        let i32_type = self.context.i32_type();
        if value.get_type().get_bit_width() >= i32_type.get_bit_width() {
            return value;
        }
        if unsigned || value.get_type().get_bit_width() == 1 {
            self.builder
                .build_int_z_extend(value, i32_type, "print.zext")
                .unwrap()
        } else {
            self.builder
                .build_int_s_extend(value, i32_type, "print.sext")
                .unwrap()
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

    fn emit_putchar_to(&self, character: IntValue<'ctx>, output: ConsoleOutput) {
        match output {
            ConsoleOutput::Stdout => {
                self.builder
                    .build_call(self.declare_putchar(), &[character.into()], "")
                    .unwrap();
            }
            ConsoleOutput::Stderr => {
                self.emit_printf_to("%c", &[character.into()], "print.char.stderr", output);
            }
        }
    }

    fn declare_print_i128(&self, output: ConsoleOutput) -> FunctionValue<'ctx> {
        let name = match output {
            ConsoleOutput::Stdout => "__tyrus_print_i128",
            ConsoleOutput::Stderr => "__tyrus_print_i128_stderr",
        };
        if let Some(function) = self.module.get_function(name) {
            return function;
        }
        let i128_type = self.context.i128_type();
        let function = self.module.add_function(
            name,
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
        self.emit_putchar_to(self.context.i32_type().const_int('-' as u64, false), output);
        let abs = self
            .builder
            .build_int_sub(i128_type.const_zero(), value, "abs_i128")
            .unwrap();
        self.builder.build_unconditional_branch(print).unwrap();

        self.builder.position_at_end(print);
        let magnitude = self.builder.build_phi(i128_type, "magnitude").unwrap();
        magnitude.add_incoming(&[(&value, entry), (&abs, negative)]);
        self.emit_print_u128_body(
            function,
            magnitude.as_basic_value().into_int_value(),
            output,
        );

        if let Some(block) = outer {
            self.builder.position_at_end(block);
        }
        function
    }

    fn declare_print_u128(&self, output: ConsoleOutput) -> FunctionValue<'ctx> {
        let name = match output {
            ConsoleOutput::Stdout => "__tyrus_print_u128",
            ConsoleOutput::Stderr => "__tyrus_print_u128_stderr",
        };
        if let Some(function) = self.module.get_function(name) {
            return function;
        }
        let i128_type = self.context.i128_type();
        let function = self.module.add_function(
            name,
            self.context.void_type().fn_type(&[i128_type.into()], false),
            None,
        );
        let entry = self.context.append_basic_block(function, "entry");
        let outer = self.builder.get_insert_block();
        self.builder.position_at_end(entry);
        let value = function.get_first_param().unwrap().into_int_value();
        self.emit_print_u128_body(function, value, output);
        if let Some(block) = outer {
            self.builder.position_at_end(block);
        }
        function
    }

    /// Print an `f128`.
    ///
    /// The value is handed to the runtime as its raw halves rather than
    /// formatted here: this used to be ~470 lines of IR that peeled digits by
    /// repeatedly multiplying the remainder by ten in `f128` arithmetic, and
    /// every one of those multiplies rounded. `0.000025` printed as
    /// `2.499999999999999999e-5` even though the stored value was correct.
    /// `tyrus_format_f128` does the conversion in exact integer arithmetic and
    /// returns the shortest text that round-trips.
    fn declare_print_f128(&self, output: ConsoleOutput) -> FunctionValue<'ctx> {
        let name = match output {
            ConsoleOutput::Stdout => "__tyrus_print_f128",
            ConsoleOutput::Stderr => "__tyrus_print_f128_stderr",
        };
        if let Some(function) = self.module.get_function(name) {
            return function;
        }
        let f128_type = self.context.f128_type();
        let i64_type = self.context.i64_type();
        let i128_type = self.context.i128_type();
        let function = self.module.add_function(
            name,
            self.context.void_type().fn_type(&[f128_type.into()], false),
            None,
        );
        let outer = self.builder.get_insert_block();
        let entry = self.context.append_basic_block(function, "entry");
        self.builder.position_at_end(entry);

        let value = function.get_first_param().unwrap().into_float_value();
        let bits = self
            .builder
            .build_bit_cast(value, i128_type, "f128.bits")
            .unwrap()
            .into_int_value();
        let low = self
            .builder
            .build_int_truncate(bits, i64_type, "f128.bits.low")
            .unwrap();
        let shifted = self
            .builder
            .build_right_shift(
                bits,
                i128_type.const_int(64, false),
                false,
                "f128.bits.shift",
            )
            .unwrap();
        let high = self
            .builder
            .build_int_truncate(shifted, i64_type, "f128.bits.high")
            .unwrap();
        let format_fn = self.declare_libc_fn(
            "tyrus_format_f128",
            &[i64_type.into(), i64_type.into()],
            Some(self.string_abi_type()),
        );
        let text = self
            .builder
            .build_call(format_fn, &[low.into(), high.into()], "f128.text")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_struct_value();
        // `%.*s` writes exactly the recorded byte count. `%s` would run past
        // the end: the buffer carries no terminator, so it printed whatever
        // followed it in the heap.
        let data = self
            .string_data_ptr(text)
            .expect("a string value always exposes its buffer");
        let length = self
            .string_byte_len(text)
            .expect("a string value always exposes its length");
        let precision = self
            .builder
            .build_int_truncate(length, self.context.i32_type(), "print.f128.precision")
            .unwrap();
        self.emit_printf_to(
            "%.*s",
            &[precision.into(), data.into()],
            "print.f128",
            output,
        );
        // The runtime hands back a fresh allocation on every call and nothing
        // else takes ownership of it.
        self.emit_string_release(text)
            .expect("releasing a rendered string is always emittable");
        self.builder.build_return(None).unwrap();

        if let Some(block) = outer {
            self.builder.position_at_end(block);
        }
        function
    }

    fn emit_print_u128_body(
        &self,
        function: FunctionValue<'ctx>,
        value: IntValue<'ctx>,
        output: ConsoleOutput,
    ) {
        let i8_type = self.context.i8_type();
        let i32_type = self.context.i32_type();
        let i128_type = self.context.i128_type();
        let zero = i128_type.const_zero();
        let ten = i128_type.const_int(10, false);
        let buffer_type = i8_type.array_type(39);
        let buffer = self.entry_alloca(buffer_type, "u128_digits").unwrap();
        let index = self.entry_alloca(i32_type, "u128_index").unwrap();
        let current = self.entry_alloca(i128_type, "u128_current").unwrap();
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
        self.emit_putchar_to(i32_type.const_int('0' as u64, false), output);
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
        let output_index = self.entry_alloca(i32_type, "u128_output_index").unwrap();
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
        self.emit_putchar_to(character, output);
        let next = self
            .builder
            .build_int_add(cursor, i32_type.const_int(1, false), "u128_output_next")
            .unwrap();
        self.builder.build_store(output_index, next).unwrap();
        self.builder
            .build_unconditional_branch(output_loop)
            .unwrap();

        self.builder.position_at_end(done);
        self.builder.build_return(None).unwrap();
    }
}

/// Whether a `string` method returns a newly allocated string the caller owns.
///
/// Anything not listed here either returns a scalar (`length`, `indexOf`) or a
/// pointer the callee still owns, and freeing those would be a double free.
fn string_method_allocates(method: &str) -> bool {
    matches!(
        method,
        "charAt"
            | "concat"
            | "toUpperCase"
            | "toLowerCase"
            | "trim"
            | "trimStart"
            | "trimEnd"
            | "slice"
            | "substring"
            | "replace"
            | "repeat"
            | "padStart"
            | "padEnd"
            | "toSlugCase"
            | "toDashCase"
            | "toKebabCase"
            | "toPascalCase"
            | "toCamelCase"
            | "toSnakeCase"
            | "truncate"
            | "truncateEllipsis"
            | "stripHtml"
            | "escapeHtml"
            | "urlEncode"
            | "urlDecode"
    )
}

/// Whether an `tyrus:algorithm` method hands back a freshly allocated value
/// that the caller owns, the `getSuffixArray` and `queryPath` result
/// buffers, for now.
pub(super) fn algorithm_method_allocates(method: &str) -> bool {
    matches!(method, "getSuffixArray" | "queryPath")
}
