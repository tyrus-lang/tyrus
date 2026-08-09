//! String method code generation.
//!
//! Each method is emitted either inline via libc or as a call to a native
//! runtime function in `tyrus-runtime`.

use super::*;

impl<'ctx> Codegen<'ctx> {
    pub(super) fn emit_string_method(
        &mut self,
        object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let i64_type = self.context.i64_type();
        let i32_type = self.context.i32_type();

        let s = self.emit_expr(object)?.into_pointer_value();

        match method {
            "charAt" => {
                let index = self.emit_expr(&args[0])?.into_int_value();
                let index = if index.get_type() == i32_type {
                    self.builder
                        .build_int_s_extend(index, i64_type, "char_at_index")
                        .unwrap()
                } else {
                    index
                };
                let function = self.declare_libc_fn(
                    "tyrus_string_char_at",
                    &[ptr_type.into(), i64_type.into()],
                    Some(ptr_type.into()),
                );
                let result = self
                    .builder
                    .build_call(function, &[s.into(), index.into()], "char_at")
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_pointer_value();
                Ok(result.into())
            }

            "charCodeAt" => {
                let index = self.emit_expr(&args[0])?.into_int_value();
                let index = if index.get_type() == i32_type {
                    self.builder
                        .build_int_s_extend(index, i64_type, "char_code_at_index")
                        .unwrap()
                } else {
                    index
                };
                let function = self.declare_libc_fn(
                    "tyrus_string_char_code_at",
                    &[ptr_type.into(), i64_type.into()],
                    Some(i32_type.into()),
                );
                let result = self
                    .builder
                    .build_call(function, &[s.into(), index.into()], "char_code_at")
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                Ok(result.into())
            }

            "count" => {
                if let Some(sub) = args.first() {
                    let sub = self.emit_expr(sub)?.into_pointer_value();
                    let function = self.declare_libc_fn(
                        "tyrus_string_count_occurrences",
                        &[ptr_type.into(), ptr_type.into()],
                        Some(i64_type.into()),
                    );
                    let result = self
                        .builder
                        .build_call(function, &[s.into(), sub.into()], "string_count")
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap();
                    Ok(result)
                } else {
                    // Argument-less `count()` is the string's length, so it
                    // counts code points like `length` does, not UTF-8 bytes.
                    let string_len = self.declare_libc_fn(
                        "tyrus_string_len",
                        &[ptr_type.into()],
                        Some(i64_type.into()),
                    );
                    let result = self
                        .builder
                        .build_call(string_len, &[s.into()], "string_count_length")
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap();
                    Ok(result)
                }
            }

            "includes" | "startsWith" | "endsWith" => {
                let search = self.emit_expr(&args[0])?.into_pointer_value();
                let runtime_name = match method {
                    "includes" => "tyrus_string_includes",
                    "startsWith" => "tyrus_string_starts_with",
                    "endsWith" => "tyrus_string_ends_with",
                    _ => unreachable!(),
                };
                let function = self.declare_libc_fn(
                    runtime_name,
                    &[ptr_type.into(), ptr_type.into()],
                    Some(i64_type.into()),
                );
                let result = self
                    .builder
                    .build_call(function, &[s.into(), search.into()], method)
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
                        method,
                    )
                    .unwrap();
                Ok(is_true.into())
            }

            "indexOf" => {
                let search = self.emit_expr(&args[0])?.into_pointer_value();
                let from_index = if args.len() > 1 {
                    let idx = self.emit_expr(&args[1])?.into_int_value();
                    if idx.get_type() == i32_type {
                        self.builder
                            .build_int_s_extend(idx, i64_type, "from_index")
                            .unwrap()
                    } else {
                        idx
                    }
                } else {
                    i64_type.const_int(0, false)
                };
                let function = self.declare_libc_fn(
                    "tyrus_string_index_of",
                    &[ptr_type.into(), ptr_type.into(), i64_type.into()],
                    Some(i64_type.into()),
                );
                let result = self
                    .builder
                    .build_call(
                        function,
                        &[s.into(), search.into(), from_index.into()],
                        "index_of",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                Ok(result.into())
            }

            "lastIndexOf" => {
                let search = self.emit_expr(&args[0])?.into_pointer_value();
                let from_index = if args.len() > 1 {
                    let idx = self.emit_expr(&args[1])?.into_int_value();
                    if idx.get_type() == i32_type {
                        self.builder
                            .build_int_s_extend(idx, i64_type, "from_index")
                            .unwrap()
                    } else {
                        idx
                    }
                } else {
                    i64_type.const_int(i64::MAX as u64, false)
                };
                let function = self.declare_libc_fn(
                    "tyrus_string_last_index_of",
                    &[ptr_type.into(), ptr_type.into(), i64_type.into()],
                    Some(i64_type.into()),
                );
                let result = self
                    .builder
                    .build_call(
                        function,
                        &[s.into(), search.into(), from_index.into()],
                        "last_index_of",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                Ok(result.into())
            }

            "slice" | "substring" => {
                let start = self.emit_expr(&args[0])?.into_int_value();
                let start = if start.get_type() == i32_type {
                    self.builder
                        .build_int_s_extend(start, i64_type, "slice_start")
                        .unwrap()
                } else {
                    start
                };
                let end = if args.len() > 1 {
                    let e = self.emit_expr(&args[1])?.into_int_value();
                    if e.get_type() == i32_type {
                        self.builder
                            .build_int_s_extend(e, i64_type, "slice_end")
                            .unwrap()
                    } else {
                        e
                    }
                } else {
                    i64_type.const_int(i64::MAX as u64, false)
                };
                let runtime_name = if method == "slice" {
                    "tyrus_string_slice"
                } else {
                    "tyrus_string_substring"
                };
                let function = self.declare_libc_fn(
                    runtime_name,
                    &[ptr_type.into(), i64_type.into(), i64_type.into()],
                    Some(ptr_type.into()),
                );
                let result = self
                    .builder
                    .build_call(function, &[s.into(), start.into(), end.into()], method)
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_pointer_value();
                Ok(result.into())
            }

            "trim" | "trimStart" | "trimEnd" => {
                let runtime_name = match method {
                    "trim" => "tyrus_string_trim",
                    "trimStart" => "tyrus_string_trim_start",
                    "trimEnd" => "tyrus_string_trim_end",
                    _ => unreachable!(),
                };
                let function =
                    self.declare_libc_fn(runtime_name, &[ptr_type.into()], Some(ptr_type.into()));
                let result = self
                    .builder
                    .build_call(function, &[s.into()], method)
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_pointer_value();
                Ok(result.into())
            }

            "toLowerCase" | "toUpperCase" => {
                let runtime_name = if method == "toLowerCase" {
                    "tyrus_string_to_lower"
                } else {
                    "tyrus_string_to_upper"
                };
                let function =
                    self.declare_libc_fn(runtime_name, &[ptr_type.into()], Some(ptr_type.into()));
                let result = self
                    .builder
                    .build_call(function, &[s.into()], method)
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_pointer_value();
                Ok(result.into())
            }

            "match" => {
                let pattern = self.emit_expr(&args[0])?.into_pointer_value();
                let array_type = self.llvm_type(&Type::Array(Box::new(Type::Str)));
                let out_slot = self
                    .builder
                    .build_alloca(array_type, "regex_match_out")
                    .unwrap();
                let function = self.declare_libc_fn(
                    "tyrus_regex_exec",
                    &[ptr_type.into(), ptr_type.into(), ptr_type.into()],
                    Some(i64_type.into()),
                );
                let matched = self
                    .builder
                    .build_call(
                        function,
                        &[pattern.into(), s.into(), out_slot.into()],
                        "regex_match",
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
                    .ok_or("internal: regex.match outside function")?;
                let present = self
                    .context
                    .append_basic_block(fn_val, "regex_match_present");
                let absent = self
                    .context
                    .append_basic_block(fn_val, "regex_match_absent");
                let merge = self.context.append_basic_block(fn_val, "regex_match_merge");
                let is_zero = self
                    .builder
                    .build_int_compare(
                        IntPredicate::EQ,
                        matched,
                        i64_type.const_int(0, false),
                        "regex_match_matched",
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
                    .build_load(array_type, out_slot, "regex_match_array")
                    .unwrap();
                let size = array_type
                    .size_of()
                    .ok_or("error: regex match array has no native size")?;
                let malloc = self.declare_libc_fn(
                    "malloc",
                    &[self.context.i64_type().into()],
                    Some(ptr_type.into()),
                );
                let storage = self
                    .builder
                    .build_call(malloc, &[size.into()], "regex_match_storage")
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
                    .build_phi(ptr_type, "regex_match_result")
                    .unwrap();
                phi.add_incoming(&[
                    (&null_ptr, absent_block),
                    (&(storage as PointerValue<'ctx>), present_block),
                ]);
                // A fresh box around a fresh array of freshly-`CString`'d
                // captures, exactly like `RegExp.prototype.exec` — nothing
                // claimed it here either.
                self.record_owned_native_result_with(
                    phi.as_basic_value(),
                    Type::Optional(Box::new(Type::Array(Box::new(Type::Str)))),
                    crate::ReleasePlan::Box(Box::new(crate::ReleasePlan::Deep)),
                );
                Ok(phi.as_basic_value())
            }

            "search" => {
                let pattern = self.emit_expr(&args[0])?.into_pointer_value();
                let function = self.declare_libc_fn(
                    "tyrus_string_search_regex",
                    &[ptr_type.into(), ptr_type.into()],
                    Some(i32_type.into()),
                );
                let result = self
                    .builder
                    .build_call(function, &[s.into(), pattern.into()], "search")
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                Ok(result.into())
            }

            "replace" => {
                let is_regex = matches!(self.expr_type_hint(&args[0]), Some(Type::Regex));
                if is_regex {
                    let pattern = self.emit_expr(&args[0])?.into_pointer_value();
                    let replacement = self.emit_expr(&args[1])?.into_pointer_value();
                    let function = self.declare_libc_fn(
                        "tyrus_regex_replace",
                        &[ptr_type.into(), ptr_type.into(), ptr_type.into()],
                        Some(ptr_type.into()),
                    );
                    let result = self
                        .builder
                        .build_call(
                            function,
                            &[pattern.into(), s.into(), replacement.into()],
                            "regex_replace",
                        )
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap()
                        .into_pointer_value();
                    Ok(result.into())
                } else {
                    let search = self.emit_expr(&args[0])?.into_pointer_value();
                    let replacement = self.emit_expr(&args[1])?.into_pointer_value();
                    let function = self.declare_libc_fn(
                        "tyrus_string_replace",
                        &[ptr_type.into(), ptr_type.into(), ptr_type.into()],
                        Some(ptr_type.into()),
                    );
                    let result = self
                        .builder
                        .build_call(
                            function,
                            &[s.into(), search.into(), replacement.into()],
                            "replace",
                        )
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap()
                        .into_pointer_value();
                    Ok(result.into())
                }
            }

            "repeat" => {
                let count = self.emit_expr(&args[0])?.into_int_value();
                let count = if count.get_type() == i32_type {
                    self.builder
                        .build_int_s_extend(count, i64_type, "repeat_count")
                        .unwrap()
                } else {
                    count
                };
                let function = self.declare_libc_fn(
                    "tyrus_string_repeat",
                    &[ptr_type.into(), i64_type.into()],
                    Some(ptr_type.into()),
                );
                let result = self
                    .builder
                    .build_call(function, &[s.into(), count.into()], "repeat")
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_pointer_value();
                Ok(result.into())
            }

            "padStart" | "padEnd" => {
                let target_length = self.emit_expr(&args[0])?.into_int_value();
                let target_length = if target_length.get_type() == i32_type {
                    self.builder
                        .build_int_s_extend(target_length, i64_type, "pad_target_length")
                        .unwrap()
                } else {
                    target_length
                };
                let pad_string = if args.len() > 1 {
                    self.emit_expr(&args[1])?.into_pointer_value()
                } else {
                    // Default pad string is " "
                    self.builder
                        .build_global_string_ptr(" ", "pad_default")
                        .unwrap()
                        .as_pointer_value()
                };
                let runtime_name = if method == "padStart" {
                    "tyrus_string_pad_start"
                } else {
                    "tyrus_string_pad_end"
                };
                let function = self.declare_libc_fn(
                    runtime_name,
                    &[ptr_type.into(), i64_type.into(), ptr_type.into()],
                    Some(ptr_type.into()),
                );
                let result = self
                    .builder
                    .build_call(
                        function,
                        &[s.into(), target_length.into(), pad_string.into()],
                        method,
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_pointer_value();
                Ok(result.into())
            }

            "concat" => {
                let mut result = s;
                // `result` starts as the receiver, which this call never owns
                // (freeing it would double-free whatever the receiver binding
                // itself frees later); every call after the first replaces it
                // with a fresh allocation this loop alone is responsible for.
                // With 2+ arguments, each intermediate concatenation was
                // superseded by the next without ever being freed — only the
                // final result was claimed by the caller.
                let mut owns_result = false;
                for arg in args {
                    let other = self.emit_expr(arg)?.into_pointer_value();
                    let function = self.declare_libc_fn(
                        "tyrus_string_concat",
                        &[ptr_type.into(), ptr_type.into()],
                        Some(ptr_type.into()),
                    );
                    let call_result = self
                        .builder
                        .build_call(function, &[result.into(), other.into()], "concat")
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap()
                        .into_pointer_value();
                    if owns_result {
                        let free = self.declare_libc_fn("free", &[ptr_type.into()], None);
                        self.builder.build_call(free, &[result.into()], "").unwrap();
                    }
                    result = call_result;
                    owns_result = true;
                }
                Ok(result.into())
            }

            "matchAll" => {
                let pattern = self.emit_expr(&args[0])?.into_pointer_value();
                let outer_array_type =
                    self.llvm_type(&Type::Array(Box::new(Type::Array(Box::new(Type::Str)))));
                let out_slot = self
                    .builder
                    .build_alloca(outer_array_type, "match_all_out")
                    .unwrap();
                let function = self.declare_libc_fn(
                    "tyrus_regex_exec_all",
                    &[ptr_type.into(), ptr_type.into(), ptr_type.into()],
                    Some(i64_type.into()),
                );
                self.builder
                    .build_call(
                        function,
                        &[pattern.into(), s.into(), out_slot.into()],
                        "match_all",
                    )
                    .unwrap();
                let result = self
                    .builder
                    .build_load(outer_array_type, out_slot, "match_all_result")
                    .unwrap();
                Ok(result)
            }

            "chars" => {
                let array_type = self.llvm_type(&Type::Array(Box::new(Type::Char)));
                let out_slot = self.builder.build_alloca(array_type, "chars_out").unwrap();
                let function = self.declare_libc_fn(
                    "tyrus_string_chars",
                    &[ptr_type.into(), ptr_type.into()],
                    None,
                );
                self.builder
                    .build_call(function, &[s.into(), out_slot.into()], "chars")
                    .unwrap();
                let result = self
                    .builder
                    .build_load(array_type, out_slot, "chars_result")
                    .unwrap();
                Ok(result)
            }

            "split" => {
                let array_type = self.llvm_type(&Type::Array(Box::new(Type::Str)));
                let out_slot = self.builder.build_alloca(array_type, "split_out").unwrap();
                let is_regex = matches!(self.expr_type_hint(&args[0]), Some(Type::Regex));
                if is_regex {
                    let pattern = self.emit_expr(&args[0])?.into_pointer_value();
                    let function = self.declare_libc_fn(
                        "tyrus_regex_split",
                        &[ptr_type.into(), ptr_type.into(), ptr_type.into()],
                        None,
                    );
                    self.builder
                        .build_call(
                            function,
                            &[pattern.into(), s.into(), out_slot.into()],
                            "regex_split",
                        )
                        .unwrap();
                } else {
                    let separator = self.emit_expr(&args[0])?.into_pointer_value();
                    let function = self.declare_libc_fn(
                        "tyrus_string_split",
                        &[ptr_type.into(), ptr_type.into(), ptr_type.into()],
                        None,
                    );
                    self.builder
                        .build_call(
                            function,
                            &[s.into(), separator.into(), out_slot.into()],
                            "split",
                        )
                        .unwrap();
                }
                let result = self
                    .builder
                    .build_load(array_type, out_slot, "split_result")
                    .unwrap();
                Ok(result)
            }

            other => Err(format!("error: unknown string method `{other}`")),
        }
    }
}
