//! String method code generation.
//!
//! Each method is emitted either inline via libc or as a call to a native
//! runtime function in `tyrus-runtime`.

use super::*;

impl<'ctx> Codegen<'ctx> {
    /// Widen a string-method index argument to the `i64` the runtime takes.
    ///
    /// A signed argument has to be *sign*-extended. Zero-extending turned `-2`
    /// into `4294967294`, so every negative index — the form that counts back
    /// from the end of the string — became an enormous positive one and the
    /// method returned nothing. An unsigned argument is zero-extended, since
    /// its high bit is a value bit and not a sign.
    fn widen_string_index(
        &mut self,
        value: IntValue<'ctx>,
        argument: &Expr,
        name: &str,
    ) -> IntValue<'ctx> {
        let i64_type = self.context.i64_type();
        if value.get_type() == i64_type {
            return value;
        }
        let unsigned = self
            .expr_type_hint(argument)
            .map(|ty| self.resolve_type(&ty))
            .is_some_and(|ty| is_unsigned_int_type(&ty));
        let widened = if unsigned {
            self.builder.build_int_z_extend(value, i64_type, name)
        } else {
            self.builder.build_int_s_extend(value, i64_type, name)
        };
        widened.unwrap()
    }

    pub(super) fn emit_string_method(
        &mut self,
        object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        // How a `string` is spelled in a native signature. Still a bare pointer
        // today — see `string_abi_type` — so marking a site changes nothing yet
        // and mistaking an out-parameter for a string shows up as a failing test
        // now rather than as a corrupt argument after the flip.
        let str_ty = self.string_abi_type();
        let i64_type = self.context.i64_type();
        let i32_type = self.context.i32_type();

        // The receiver may be a literal union rather than a `string`: every
        // variant of one is a string, and which one is decided by the tag.
        let s = match self
            .expr_type_hint(object)
            .and_then(|ty| self.payload_free_union_underlying(&ty))
        {
            Some((variants, _)) => {
                let union_value = self.emit_expr(object)?;
                self.emit_union_underlying_value(union_value, &variants, "union.text")?
                    .into_struct_value()
            }
            None => self.emit_expr(object)?.into_struct_value(),
        };

        match method {
            "charAt" => {
                let index = self.emit_expr(&args[0])?.into_int_value();
                let index = self.widen_string_index(index, &args[0], "char_at_index");
                let function = self.declare_libc_fn(
                    "tyrus_string_char_at",
                    &[str_ty, i64_type.into()],
                    Some(str_ty),
                );
                let result = self
                    .builder
                    .build_call(function, &[s.into(), index.into()], "char_at")
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_struct_value();
                Ok(result.into())
            }

            "charCodeAt" => {
                let index = self.emit_expr(&args[0])?.into_int_value();
                let index = self.widen_string_index(index, &args[0], "char_code_at_index");
                let function = self.declare_libc_fn(
                    "tyrus_string_char_code_at",
                    &[str_ty, i64_type.into()],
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
                    let sub = self.emit_expr(sub)?.into_struct_value();
                    let function = self.declare_libc_fn(
                        "tyrus_string_count_occurrences",
                        &[str_ty, str_ty],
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
                    // counts code points like `length` does, not UTF-8 bytes —
                    // and reads it from the same field `length` does.
                    Ok(self.string_char_len(s)?.into())
                }
            }

            "includes" | "startsWith" | "endsWith" => {
                let search = self.emit_expr(&args[0])?.into_struct_value();
                let runtime_name = match method {
                    "includes" => "tyrus_string_includes",
                    "startsWith" => "tyrus_string_starts_with",
                    "endsWith" => "tyrus_string_ends_with",
                    _ => unreachable!(),
                };
                let function =
                    self.declare_libc_fn(runtime_name, &[str_ty, str_ty], Some(i64_type.into()));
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
                let search = self.emit_expr(&args[0])?.into_struct_value();
                let from_index = if args.len() > 1 {
                    let idx = self.emit_expr(&args[1])?.into_int_value();
                    self.widen_string_index(idx, &args[1], "from_index")
                } else {
                    i64_type.const_int(0, false)
                };
                let function = self.declare_libc_fn(
                    "tyrus_string_index_of",
                    &[str_ty, str_ty, i64_type.into()],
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
                let search = self.emit_expr(&args[0])?.into_struct_value();
                let from_index = if args.len() > 1 {
                    let idx = self.emit_expr(&args[1])?.into_int_value();
                    self.widen_string_index(idx, &args[1], "from_index")
                } else {
                    i64_type.const_int(i64::MAX as u64, false)
                };
                let function = self.declare_libc_fn(
                    "tyrus_string_last_index_of",
                    &[str_ty, str_ty, i64_type.into()],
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
                let start = self.widen_string_index(start, &args[0], "slice_start");
                let end = if args.len() > 1 {
                    let e = self.emit_expr(&args[1])?.into_int_value();
                    self.widen_string_index(e, &args[1], "slice_end")
                } else {
                    // "to the end of the string". `u64::MAX` was all-ones, which
                    // the runtime read back as `-1` — a negative bound counting
                    // one character back from the end, so `slice(1)` quietly
                    // dropped the last character. `i64::MAX` clamps to the end
                    // instead.
                    i64_type.const_int(i64::MAX as u64, false)
                };
                let runtime_name = if method == "slice" {
                    "tyrus_string_slice"
                } else {
                    "tyrus_string_substring"
                };
                let function = self.declare_libc_fn(
                    runtime_name,
                    &[str_ty, i64_type.into(), i64_type.into()],
                    Some(str_ty),
                );
                let result = self
                    .builder
                    .build_call(function, &[s.into(), start.into(), end.into()], method)
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_struct_value();
                Ok(result.into())
            }

            "trim" | "trimStart" | "trimEnd" => {
                let runtime_name = match method {
                    "trim" => "tyrus_string_trim",
                    "trimStart" => "tyrus_string_trim_start",
                    "trimEnd" => "tyrus_string_trim_end",
                    _ => unreachable!(),
                };
                let function = self.declare_libc_fn(runtime_name, &[str_ty], Some(str_ty));
                let result = self
                    .builder
                    .build_call(function, &[s.into()], method)
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_struct_value();
                Ok(result.into())
            }

            "toLowerCase" | "toUpperCase" => {
                let runtime_name = if method == "toLowerCase" {
                    "tyrus_string_to_lower"
                } else {
                    "tyrus_string_to_upper"
                };
                let function = self.declare_libc_fn(runtime_name, &[str_ty], Some(str_ty));
                let result = self
                    .builder
                    .build_call(function, &[s.into()], method)
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_struct_value();
                Ok(result.into())
            }

            "match" => {
                let pattern = self.emit_expr(&args[0])?.into_struct_value();
                let array_type = self.llvm_type(&Type::Array(Box::new(Type::Str)));
                let out_slot = self
                    .entry_alloca(array_type, "regex_match_out")
                    .expect("a stack slot needs an enclosing function");
                let function = self.declare_libc_fn(
                    "tyrus_regex_exec",
                    &[str_ty, str_ty, ptr_type.into()],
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
                let (malloc, size) = self.declare_malloc(size);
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
                // captures, exactly like `Regex.exec` — nothing
                // claimed it here either.
                self.record_owned_native_result_with(
                    phi.as_basic_value(),
                    Type::Optional(Box::new(Type::Array(Box::new(Type::Str)))),
                    crate::ReleasePlan::Box(Box::new(crate::ReleasePlan::Deep)),
                );
                Ok(phi.as_basic_value())
            }

            "search" => {
                let pattern = self.emit_expr(&args[0])?.into_struct_value();
                let function = self.declare_libc_fn(
                    "tyrus_string_search_regex",
                    &[str_ty, str_ty],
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
                    let pattern = self.emit_expr(&args[0])?.into_struct_value();
                    let replacement = self.emit_expr(&args[1])?.into_struct_value();
                    let function = self.declare_libc_fn(
                        "tyrus_regex_replace",
                        &[str_ty, str_ty, str_ty],
                        Some(str_ty),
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
                        .into_struct_value();
                    Ok(result.into())
                } else {
                    let search = self.emit_expr(&args[0])?.into_struct_value();
                    let replacement = self.emit_expr(&args[1])?.into_struct_value();
                    let function = self.declare_libc_fn(
                        "tyrus_string_replace",
                        &[str_ty, str_ty, str_ty],
                        Some(str_ty),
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
                        .into_struct_value();
                    Ok(result.into())
                }
            }

            "repeat" => {
                let count = self.emit_expr(&args[0])?.into_int_value();
                let count = self.widen_string_index(count, &args[0], "repeat_count");
                let function = self.declare_libc_fn(
                    "tyrus_string_repeat",
                    &[str_ty, i64_type.into()],
                    Some(str_ty),
                );
                let result = self
                    .builder
                    .build_call(function, &[s.into(), count.into()], "repeat")
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_struct_value();
                Ok(result.into())
            }

            "padStart" | "padEnd" => {
                let target_length = self.emit_expr(&args[0])?.into_int_value();
                let target_length =
                    self.widen_string_index(target_length, &args[0], "pad_target_length");
                let pad_string = if args.len() > 1 {
                    self.emit_expr(&args[1])?.into_struct_value()
                } else {
                    // Default pad string is " "
                    self.const_string_abi(" ", "pad_default")
                        .into_struct_value()
                };
                let runtime_name = if method == "padStart" {
                    "tyrus_string_pad_start"
                } else {
                    "tyrus_string_pad_end"
                };
                let function = self.declare_libc_fn(
                    runtime_name,
                    &[str_ty, i64_type.into(), str_ty],
                    Some(str_ty),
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
                    .into_struct_value();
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
                    let other = self.emit_expr(arg)?.into_struct_value();
                    let function = self.declare_libc_fn(
                        "tyrus_string_concat",
                        &[str_ty, str_ty],
                        Some(str_ty),
                    );
                    let call_result = self
                        .builder
                        .build_call(function, &[result.into(), other.into()], "concat")
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap()
                        .into_struct_value();
                    if owns_result {
                        self.emit_string_release(result)?;
                    }
                    result = call_result;
                    owns_result = true;
                }
                Ok(result.into())
            }

            "matchAll" => {
                let pattern = self.emit_expr(&args[0])?.into_struct_value();
                let outer_array_type =
                    self.llvm_type(&Type::Array(Box::new(Type::Array(Box::new(Type::Str)))));
                let out_slot = self
                    .entry_alloca(outer_array_type, "match_all_out")
                    .expect("a stack slot needs an enclosing function");
                let function = self.declare_libc_fn(
                    "tyrus_regex_exec_all",
                    &[str_ty, str_ty, ptr_type.into()],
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
                let out_slot = self
                    .entry_alloca(array_type, "chars_out")
                    .expect("a stack slot needs an enclosing function");
                let function =
                    self.declare_libc_fn("tyrus_string_chars", &[str_ty, ptr_type.into()], None);
                self.builder
                    .build_call(function, &[s.into(), out_slot.into()], "chars")
                    .unwrap();
                let result = self
                    .builder
                    .build_load(array_type, out_slot, "chars_result")
                    .unwrap();
                Ok(result)
            }

            "graphemes" => {
                let array_type = self.llvm_type(&Type::Array(Box::new(Type::Str)));
                let out_slot = self
                    .entry_alloca(array_type, "graphemes_out")
                    .expect("a stack slot needs an enclosing function");
                let function = self.declare_libc_fn(
                    "tyrus_string_graphemes",
                    &[str_ty, ptr_type.into()],
                    None,
                );
                self.builder
                    .build_call(function, &[s.into(), out_slot.into()], "graphemes")
                    .unwrap();
                let result = self
                    .builder
                    .build_load(array_type, out_slot, "graphemes_result")
                    .unwrap();
                Ok(result)
            }

            "split" => {
                let array_type = self.llvm_type(&Type::Array(Box::new(Type::Str)));
                let out_slot = self
                    .entry_alloca(array_type, "split_out")
                    .expect("a stack slot needs an enclosing function");
                let is_regex = matches!(self.expr_type_hint(&args[0]), Some(Type::Regex));
                if is_regex {
                    let pattern = self.emit_expr(&args[0])?.into_struct_value();
                    let function = self.declare_libc_fn(
                        "tyrus_regex_split",
                        &[str_ty, str_ty, ptr_type.into()],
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
                    let separator = self.emit_expr(&args[0])?.into_struct_value();
                    let function = self.declare_libc_fn(
                        "tyrus_string_split",
                        &[str_ty, str_ty, ptr_type.into()],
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

            // Advanced string utilities: no-argument case/encoding/HTML methods.
            "toSlugCase" | "toDashCase" | "toKebabCase" | "toPascalCase" | "toCamelCase"
            | "toSnakeCase" | "stripHtml" | "escapeHtml" | "urlEncode" | "urlDecode" => {
                let runtime_name = match method {
                    "toSlugCase" => "tyrus_string_to_slug_case",
                    "toDashCase" | "toKebabCase" => "tyrus_string_to_dash_case",
                    "toPascalCase" => "tyrus_string_to_pascal_case",
                    "toCamelCase" => "tyrus_string_to_camel_case",
                    "toSnakeCase" => "tyrus_string_to_snake_case",
                    "stripHtml" => "tyrus_string_strip_html",
                    "escapeHtml" => "tyrus_string_escape_html",
                    "urlEncode" => "tyrus_string_url_encode",
                    "urlDecode" => "tyrus_string_url_decode",
                    _ => unreachable!(),
                };
                let function = self.declare_libc_fn(runtime_name, &[str_ty], Some(str_ty));
                let result = self
                    .builder
                    .build_call(function, &[s.into()], method)
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_struct_value();
                Ok(result.into())
            }

            "truncate" | "truncateEllipsis" => {
                let max_length = self.emit_expr(&args[0])?.into_int_value();
                let max_length =
                    self.widen_string_index(max_length, &args[0], "truncate_max_length");
                let runtime_name = if method == "truncate" {
                    "tyrus_string_truncate"
                } else {
                    "tyrus_string_truncate_ellipsis"
                };
                let function =
                    self.declare_libc_fn(runtime_name, &[str_ty, i64_type.into()], Some(str_ty));
                let result = self
                    .builder
                    .build_call(function, &[s.into(), max_length.into()], method)
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_struct_value();
                Ok(result.into())
            }

            other => Err(format!("error: unknown string method `{other}`")),
        }
    }
}
