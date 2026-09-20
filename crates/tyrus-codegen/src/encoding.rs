//! Code generation for `tyrus:encoding`.

use super::*;

impl<'ctx> Codegen<'ctx> {
    pub(super) fn emit_encoding_runtime_call(
        &mut self,
        target: &str,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        // Only a target that can reject its input reads the error slot; the
        // others never write it, so clearing and checking would be dead code.
        let throws = tyrus_core::encoding::encoding_target_throws(target);
        if throws {
            self.clear_encoding_runtime_error();
        }
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        match target {
            tyrus_core::encoding::UTF8_ENCODE_TARGET
            | tyrus_core::encoding::UTF16_ENCODE_TARGET
            | tyrus_core::encoding::UTF16_ENCODE_LE_TARGET
            | tyrus_core::encoding::UTF16_ENCODE_BE_TARGET
            | tyrus_core::encoding::HEX_DECODE_TARGET
            | tyrus_core::encoding::BASE64_DECODE_TARGET
            | tyrus_core::encoding::BASE64URL_DECODE_TARGET
            | tyrus_core::encoding::BASE32_DECODE_TARGET => {
                if args.len() != 1 {
                    return Err(format!("error: `{target}` expects 1 argument"));
                }
                let output_ty = match target {
                    tyrus_core::encoding::UTF16_ENCODE_TARGET => Type::Array(Box::new(Type::U16)),
                    _ => Type::Array(Box::new(Type::U8)),
                };
                let value = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
                let output =
                    self.allocate_encoding_array_output(&output_ty, "encoding.encode.output");
                let function = self.declare_libc_fn(
                    match target {
                        tyrus_core::encoding::UTF8_ENCODE_TARGET => "tyrus_encoding_utf8_encode",
                        tyrus_core::encoding::UTF16_ENCODE_TARGET => "tyrus_encoding_utf16_encode",
                        tyrus_core::encoding::UTF16_ENCODE_LE_TARGET => {
                            "tyrus_encoding_utf16_encode_le"
                        }
                        tyrus_core::encoding::UTF16_ENCODE_BE_TARGET => {
                            "tyrus_encoding_utf16_encode_be"
                        }
                        tyrus_core::encoding::HEX_DECODE_TARGET => "tyrus_encoding_hex_decode",
                        tyrus_core::encoding::BASE64_DECODE_TARGET => {
                            "tyrus_encoding_base64_decode"
                        }
                        tyrus_core::encoding::BASE64URL_DECODE_TARGET => {
                            "tyrus_encoding_base64url_decode"
                        }
                        tyrus_core::encoding::BASE32_DECODE_TARGET => {
                            "tyrus_encoding_base32_decode"
                        }
                        _ => unreachable!(),
                    },
                    &[self.string_abi_type(), pointer.into()],
                    None,
                );
                self.builder
                    .build_call(function, &[value.into(), output.into()], "encoding.encode")
                    .map_err(|error| error.to_string())?;
                if throws {
                    self.guard_encoding_runtime_error()?;
                }
                let result = self.load_encoding_array_output(&output_ty, output);
                self.record_owned_native_result(result, output_ty);
                Ok(result)
            }
            tyrus_core::encoding::UTF8_DECODE_TARGET
            | tyrus_core::encoding::UTF8_DECODE_LOSSY_TARGET
            | tyrus_core::encoding::UTF16_DECODE_TARGET
            | tyrus_core::encoding::UTF16_DECODE_LOSSY_TARGET
            | tyrus_core::encoding::UTF16_DECODE_LE_TARGET
            | tyrus_core::encoding::UTF16_DECODE_LE_LOSSY_TARGET
            | tyrus_core::encoding::UTF16_DECODE_BE_TARGET
            | tyrus_core::encoding::UTF16_DECODE_BE_LOSSY_TARGET
            | tyrus_core::encoding::HEX_ENCODE_TARGET
            | tyrus_core::encoding::BASE64_ENCODE_TARGET
            | tyrus_core::encoding::BASE64URL_ENCODE_TARGET
            | tyrus_core::encoding::BASE32_ENCODE_TARGET => {
                if args.len() != 1 {
                    return Err(format!("error: `{target}` expects 1 argument"));
                }
                let element_ty = match target {
                    tyrus_core::encoding::UTF16_DECODE_TARGET
                    | tyrus_core::encoding::UTF16_DECODE_LOSSY_TARGET => Type::U16,
                    _ => Type::U8,
                };
                let (data, length) = self.emit_encoding_array_ptr_len(&args[0], element_ty)?;
                let function = self.declare_libc_fn(
                    match target {
                        tyrus_core::encoding::UTF8_DECODE_TARGET => "tyrus_encoding_utf8_decode",
                        tyrus_core::encoding::UTF8_DECODE_LOSSY_TARGET => {
                            "tyrus_encoding_utf8_decode_lossy"
                        }
                        tyrus_core::encoding::UTF16_DECODE_TARGET => "tyrus_encoding_utf16_decode",
                        tyrus_core::encoding::UTF16_DECODE_LOSSY_TARGET => {
                            "tyrus_encoding_utf16_decode_lossy"
                        }
                        tyrus_core::encoding::UTF16_DECODE_LE_TARGET => {
                            "tyrus_encoding_utf16_decode_le"
                        }
                        tyrus_core::encoding::UTF16_DECODE_LE_LOSSY_TARGET => {
                            "tyrus_encoding_utf16_decode_le_lossy"
                        }
                        tyrus_core::encoding::UTF16_DECODE_BE_TARGET => {
                            "tyrus_encoding_utf16_decode_be"
                        }
                        tyrus_core::encoding::UTF16_DECODE_BE_LOSSY_TARGET => {
                            "tyrus_encoding_utf16_decode_be_lossy"
                        }
                        tyrus_core::encoding::HEX_ENCODE_TARGET => "tyrus_encoding_hex_encode",
                        tyrus_core::encoding::BASE64_ENCODE_TARGET => {
                            "tyrus_encoding_base64_encode"
                        }
                        tyrus_core::encoding::BASE64URL_ENCODE_TARGET => {
                            "tyrus_encoding_base64url_encode"
                        }
                        tyrus_core::encoding::BASE32_ENCODE_TARGET => {
                            "tyrus_encoding_base32_encode"
                        }
                        _ => return Err(format!("error: unsupported encoding target `{target}`")),
                    },
                    &[pointer.into(), self.usize_type().into()],
                    Some(self.string_abi_type()),
                );
                let result = self
                    .builder
                    .build_call(function, &[data.into(), length.into()], "encoding.decode")
                    .map_err(|error| error.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                if throws {
                    self.guard_encoding_runtime_error()?;
                }
                self.record_owned_native_result(result, Type::Str);
                Ok(result)
            }
            tyrus_core::encoding::RADIX_FORMAT_TARGET => {
                if args.len() != 2 {
                    return Err(format!("error: `{target}` expects 2 arguments"));
                }
                let value = self.emit_expr_as(&args[0], &Type::I64)?.into_int_value();
                let base = self.emit_expr_as(&args[1], &Type::I32)?.into_int_value();
                let function = self.declare_libc_fn(
                    "tyrus_encoding_radix_format",
                    &[
                        self.context.i64_type().into(),
                        self.context.i32_type().into(),
                    ],
                    Some(self.string_abi_type()),
                );
                let result = self
                    .builder
                    .build_call(
                        function,
                        &[value.into(), base.into()],
                        "encoding.radix.format",
                    )
                    .map_err(|error| error.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                if throws {
                    self.guard_encoding_runtime_error()?;
                }
                self.record_owned_native_result(result, Type::Str);
                Ok(result)
            }
            tyrus_core::encoding::RADIX_PARSE_I64_TARGET
            | tyrus_core::encoding::RADIX_PARSE_U64_TARGET => {
                if args.len() != 2 {
                    return Err(format!("error: `{target}` expects 2 arguments"));
                }
                let value = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
                let base = self.emit_expr_as(&args[1], &Type::I32)?.into_int_value();
                let function = self.declare_libc_fn(
                    match target {
                        tyrus_core::encoding::RADIX_PARSE_I64_TARGET => {
                            "tyrus_encoding_radix_parse_i64"
                        }
                        _ => "tyrus_encoding_radix_parse_u64",
                    },
                    &[self.string_abi_type(), self.context.i32_type().into()],
                    Some(self.context.i64_type().into()),
                );
                let result = self
                    .builder
                    .build_call(
                        function,
                        &[value.into(), base.into()],
                        "encoding.radix.parse",
                    )
                    .map_err(|error| error.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                if throws {
                    self.guard_encoding_runtime_error()?;
                }
                Ok(result)
            }
            _ => Err(format!("error: unsupported encoding target `{target}`")),
        }
    }

    fn allocate_encoding_array_output(&self, ty: &Type, name: &str) -> PointerValue<'ctx> {
        let array_ty = self.llvm_type(ty);
        let output = self.builder.build_alloca(array_ty, name).unwrap();
        self.builder
            .build_store(output, array_ty.const_zero())
            .unwrap();
        output
    }

    fn load_encoding_array_output(
        &self,
        ty: &Type,
        output: PointerValue<'ctx>,
    ) -> BasicValueEnum<'ctx> {
        self.builder
            .build_load(self.llvm_type(ty), output, "encoding.array")
            .unwrap()
    }

    fn emit_encoding_array_ptr_len(
        &mut self,
        arg: &Expr,
        element: Type,
    ) -> Result<(PointerValue<'ctx>, IntValue<'ctx>), String> {
        let array = self
            .emit_expr_as(arg, &Type::Array(Box::new(element)))?
            .into_struct_value();
        let data = self
            .builder
            .build_extract_value(array, 0, "encoding.array.data")
            .unwrap()
            .into_pointer_value();
        let length = self
            .builder
            .build_extract_value(array, 1, "encoding.array.length")
            .unwrap()
            .into_int_value();
        Ok((data, length))
    }

    fn clear_encoding_runtime_error(&self) {
        let clear = self.declare_libc_fn("tyrus_encoding_clear_error", &[], None);
        self.builder
            .build_call(clear, &[], "encoding.error.clear")
            .unwrap();
    }

    fn guard_encoding_runtime_error(&mut self) -> Result<(), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let taken_ty = self
            .context
            .struct_type(&[self.string_abi_type(), self.string_abi_type()], false);
        let slot = self
            .builder
            .build_alloca(taken_ty, "encoding.error.taken")
            .unwrap();
        self.builder
            .build_store(slot, taken_ty.const_zero())
            .unwrap();
        let take = self.declare_libc_fn("tyrus_encoding_take_error", &[pointer.into()], None);
        self.builder
            .build_call(take, &[slot.into()], "encoding.error.take")
            .unwrap();
        let code_ptr = self
            .builder
            .build_struct_gep(taken_ty, slot, 0, "encoding.error.code.field")
            .unwrap();
        let code = self
            .builder
            .build_load(self.string_abi_type(), code_ptr, "encoding.error.code")
            .unwrap()
            .into_struct_value();
        let failed = self
            .builder
            .build_not(self.string_is_null(code)?, "encoding.error.present")
            .map_err(|error| error.to_string())?;
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or_else(|| "error: encoding call is not inside a function".to_string())?;
        let failure = self.context.append_basic_block(function, "encoding.error");
        let success = self.context.append_basic_block(function, "encoding.ok");
        self.builder
            .build_conditional_branch(failed, failure, success)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(failure);
        let message_ptr = self
            .builder
            .build_struct_gep(taken_ty, slot, 1, "encoding.error.message.field")
            .unwrap();
        let message = self
            .builder
            .build_load(
                self.string_abi_type(),
                message_ptr,
                "encoding.error.message",
            )
            .unwrap();
        let error_ty = Type::Named("EncodingError".to_string());
        let error = self
            .builder
            .build_insert_value(
                self.llvm_type(&error_ty).into_struct_type().const_zero(),
                code,
                0,
                "encoding.error.value.code",
            )
            .map_err(|error| error.to_string())?;
        let error = self
            .builder
            .build_insert_value(error, message, 1, "encoding.error.value.message")
            .map_err(|error| error.to_string())?
            .into_struct_value();
        let async_throw = self.async_results.last().copied().map(|promise| {
            (
                promise,
                crate::AsyncRejection::Structured {
                    code_index: 0,
                    message_index: 1,
                },
            )
        });
        self.emit_recoverable_runtime_error_cleanups()?;
        self.emit_throw_value_in_async(
            error.into(),
            super::statements::ThrownValue::Coded("EncodingError"),
            function,
            async_throw,
            self.context.bool_type().const_zero(),
            &error_ty,
        )?;
        self.builder.position_at_end(success);
        Ok(())
    }
}
