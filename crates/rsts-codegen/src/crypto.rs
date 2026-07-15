//! Codegen helpers for `rsts:crypto` native namespace method calls.

use super::*;

impl<'ctx> Codegen<'ctx> {
    fn clear_crypto_runtime_error(&self) {
        let clear = self.declare_libc_fn("rsts_crypto_clear_error", &[], None);
        self.builder
            .build_call(clear, &[], "crypto.error.clear")
            .unwrap();
    }

    fn guard_crypto_runtime_error(&mut self) -> Result<(), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let take = self.declare_libc_fn("rsts_crypto_take_error", &[], Some(pointer.into()));
        let message = self
            .builder
            .build_call(take, &[], "crypto.error.take")
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        let failed = self
            .builder
            .build_is_not_null(message, "crypto.error.present")
            .map_err(|error| error.to_string())?;
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or_else(|| "error: crypto call is not inside a function".to_string())?;
        let failure = self.context.append_basic_block(function, "crypto.error");
        let success = self.context.append_basic_block(function, "crypto.ok");
        self.builder
            .build_conditional_branch(failed, failure, success)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(failure);
        let error_type = Type::Named("Error".to_string());
        let error = self
            .builder
            .build_insert_value(
                self.llvm_type(&error_type).into_struct_type().const_zero(),
                message,
                0,
                "crypto.error.value",
            )
            .map_err(|error| error.to_string())?
            .into_struct_value();
        let async_throw = self
            .async_results
            .last()
            .copied()
            .map(|promise| (promise, message.into()));
        self.emit_throw_value_in_async(
            error.into(),
            super::statements::ThrownValue::Other,
            function,
            async_throw,
        )?;

        self.builder.position_at_end(success);
        Ok(())
    }

    fn allocate_crypto_array_output(&self, name: &str) -> PointerValue<'ctx> {
        let array_struct_type = self.llvm_type(&Type::Array(Box::new(Type::U8)));
        let output = self.builder.build_alloca(array_struct_type, name).unwrap();
        self.builder
            .build_store(output, array_struct_type.const_zero())
            .unwrap();
        output
    }

    fn load_crypto_array_output(
        &self,
        output: PointerValue<'ctx>,
    ) -> inkwell::values::BasicValueEnum<'ctx> {
        let array_struct_type = self.llvm_type(&Type::Array(Box::new(Type::U8)));
        self.builder
            .build_load(array_struct_type, output, "crypto.array")
            .unwrap()
    }

    pub(super) fn emit_crypto_runtime_call(
        &mut self,
        target: &str,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        self.clear_crypto_runtime_error();

        let result = match target {
            // timingSafeEqual(a_ptr, a_len, b_ptr, b_len) -> bool
            rsts_core::crypto::TIMING_SAFE_EQUAL_TARGET => {
                if args.len() != 2 {
                    return Err("error: `timingSafeEqual` expects 2 arguments".into());
                }
                let a = self.emit_u8_array_as_ptr_len(&args[0])?;
                let b = self.emit_u8_array_as_ptr_len(&args[1])?;
                let fn_val = self.declare_libc_fn(
                    "rsts_crypto_timing_safe_equal",
                    &[
                        pointer.into(),
                        self.usize_type().into(),
                        pointer.into(),
                        self.usize_type().into(),
                    ],
                    Some(self.context.bool_type().into()),
                );
                let result = self
                    .builder
                    .build_call(
                        fn_val,
                        &[a.0.into(), a.1.into(), b.0.into(), b.1.into()],
                        "crypto.timing_safe",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                Ok(result)
            }
            // encodeUtf8(str_ptr, output) -> void
            rsts_core::crypto::ENCODE_UTF8_TARGET => {
                if args.len() != 1 {
                    return Err("error: `encodeUtf8` expects 1 argument".into());
                }
                let s = self
                    .emit_expr_as(&args[0], &Type::Str)?
                    .into_pointer_value();
                let fn_val = self.declare_libc_fn(
                    "rsts_crypto_encode_utf8",
                    &[pointer.into(), pointer.into()],
                    None,
                );
                let output = self.allocate_crypto_array_output("crypto.encode_utf8.output");
                self.builder
                    .build_call(fn_val, &[s.into(), output.into()], "crypto.encode_utf8")
                    .unwrap();
                Ok(self.load_crypto_array_output(output))
            }
            // decodeUtf8(arr_ptr) -> *mut c_char
            rsts_core::crypto::DECODE_UTF8_TARGET => {
                if args.len() != 1 {
                    return Err("error: `decodeUtf8` expects 1 argument".into());
                }
                let (data, length) = self.emit_bytes_as_ptr_len(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "rsts_crypto_decode_utf8",
                    &[pointer.into(), self.usize_type().into()],
                    Some(pointer.into()),
                );
                let result = self
                    .builder
                    .build_call(fn_val, &[data.into(), length.into()], "crypto.decode_utf8")
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                Ok(result)
            }
            // HMAC: (data_str, key_str) -> *mut RstsArray
            rsts_core::crypto::HMAC_SHA256_TARGET
            | rsts_core::crypto::HMAC_SHA384_TARGET
            | rsts_core::crypto::HMAC_SHA512_TARGET => {
                if args.len() != 2 {
                    return Err(format!("error: `{target}` expects 2 arguments"));
                }
                let data = self.emit_bytes_as_ptr_len(&args[0])?;
                let key = self.emit_bytes_as_ptr_len(&args[1])?;
                let c_fn_name = match target {
                    rsts_core::crypto::HMAC_SHA256_TARGET => "rsts_crypto_hmac_sha256",
                    rsts_core::crypto::HMAC_SHA384_TARGET => "rsts_crypto_hmac_sha384",
                    _ => "rsts_crypto_hmac_sha512",
                };
                let fn_val = self.declare_libc_fn(
                    c_fn_name,
                    &[
                        pointer.into(),
                        self.usize_type().into(),
                        pointer.into(),
                        self.usize_type().into(),
                        pointer.into(),
                    ],
                    None,
                );
                let output = self.allocate_crypto_array_output("crypto.hmac.output");
                self.builder
                    .build_call(
                        fn_val,
                        &[
                            data.0.into(),
                            data.1.into(),
                            key.0.into(),
                            key.1.into(),
                            output.into(),
                        ],
                        "crypto.hmac",
                    )
                    .unwrap();
                Ok(self.load_crypto_array_output(output))
            }
            // Digest one-shot: (data_str) -> *mut RstsArray
            rsts_core::crypto::DIGEST_SHA256_TARGET
            | rsts_core::crypto::DIGEST_SHA384_TARGET
            | rsts_core::crypto::DIGEST_SHA512_TARGET
            | rsts_core::crypto::DIGEST_MD5_TARGET => {
                if args.len() != 1 {
                    return Err(format!("error: `{target}` expects 1 argument"));
                }
                let data = self.emit_bytes_as_ptr_len(&args[0])?;
                let c_fn_name = match target {
                    rsts_core::crypto::DIGEST_SHA256_TARGET => "rsts_crypto_digest_sha256",
                    rsts_core::crypto::DIGEST_SHA384_TARGET => "rsts_crypto_digest_sha384",
                    rsts_core::crypto::DIGEST_SHA512_TARGET => "rsts_crypto_digest_sha512",
                    _ => "rsts_crypto_digest_md5",
                };
                let fn_val = self.declare_libc_fn(
                    c_fn_name,
                    &[pointer.into(), self.usize_type().into(), pointer.into()],
                    None,
                );
                let output = self.allocate_crypto_array_output("crypto.digest.output");
                self.builder
                    .build_call(
                        fn_val,
                        &[data.0.into(), data.1.into(), output.into()],
                        "crypto.digest",
                    )
                    .unwrap();
                Ok(self.load_crypto_array_output(output))
            }
            // Rand: no-arg functions returning *mut c_char
            rsts_core::crypto::RAND_UUIDV7_TARGET
            | rsts_core::crypto::RAND_UUIDV4_TARGET
            | rsts_core::crypto::RAND_ULID_TARGET => {
                let c_fn_name = match target {
                    rsts_core::crypto::RAND_UUIDV7_TARGET => "rsts_crypto_rand_uuidv7",
                    rsts_core::crypto::RAND_UUIDV4_TARGET => "rsts_crypto_rand_uuidv4",
                    _ => "rsts_crypto_rand_ulid",
                };
                let fn_val = self.declare_libc_fn(c_fn_name, &[], Some(pointer.into()));
                let result = self
                    .builder
                    .build_call(fn_val, &[], "crypto.rand")
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                Ok(result)
            }
            // rand.randomBytes(length: u32) -> *mut RstsArray
            rsts_core::crypto::RAND_RANDOM_BYTES_TARGET => {
                if args.len() != 1 {
                    return Err("error: `randomBytes` expects 1 argument".into());
                }
                let len = self.emit_expr_as(&args[0], &Type::U32)?;
                let fn_val = self.declare_libc_fn(
                    "rsts_crypto_rand_random_bytes",
                    &[self.context.i32_type().into(), pointer.into()],
                    None,
                );
                let output = self.allocate_crypto_array_output("crypto.random_bytes.output");
                self.builder
                    .build_call(fn_val, &[len.into(), output.into()], "crypto.random_bytes")
                    .unwrap();
                Ok(self.load_crypto_array_output(output))
            }
            // rand.randomInt(min: i64, max: i64) -> i64
            rsts_core::crypto::RAND_RANDOM_INT_TARGET => {
                if args.len() != 2 {
                    return Err("error: `randomInt` expects 2 arguments".into());
                }
                let min = self.emit_expr_as(&args[0], &Type::I64)?;
                let max = self.emit_expr_as(&args[1], &Type::I64)?;
                let fn_val = self.declare_libc_fn(
                    "rsts_crypto_rand_random_int",
                    &[
                        self.context.i64_type().into(),
                        self.context.i64_type().into(),
                    ],
                    Some(self.context.i64_type().into()),
                );
                let result = self
                    .builder
                    .build_call(fn_val, &[min.into(), max.into()], "crypto.random_int")
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                Ok(result)
            }
            // rand.randomFloat() -> f64
            rsts_core::crypto::RAND_RANDOM_FLOAT_TARGET => {
                let fn_val = self.declare_libc_fn(
                    "rsts_crypto_rand_random_float",
                    &[],
                    Some(self.context.f64_type().into()),
                );
                let result = self
                    .builder
                    .build_call(fn_val, &[], "crypto.random_float")
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                Ok(result)
            }
            // cipher.aes.encrypt(data, key) -> u8[]
            rsts_core::crypto::CIPHER_AES_ENCRYPT_TARGET => {
                if !(2..=3).contains(&args.len()) {
                    return Err("error: AES encrypt expects 2 or 3 arguments".into());
                }
                let data = self.emit_bytes_as_ptr_len(&args[0])?;
                let key = self.emit_bytes_as_ptr_len(&args[1])?;
                let aad = args
                    .get(2)
                    .map(|value| self.emit_bytes_as_ptr_len(value))
                    .transpose()?;
                let aad_ptr = aad
                    .map(|value| value.0)
                    .unwrap_or_else(|| pointer.const_null());
                let aad_len = aad
                    .map(|value| value.1)
                    .unwrap_or_else(|| self.usize_type().const_zero());
                let fn_val = self.declare_libc_fn(
                    "rsts_crypto_cipher_aes_encrypt",
                    &[
                        pointer.into(),
                        self.usize_type().into(),
                        pointer.into(),
                        self.usize_type().into(),
                        pointer.into(),
                        self.usize_type().into(),
                        pointer.into(),
                    ],
                    None,
                );
                let output = self.allocate_crypto_array_output("crypto.cipher.encrypt.output");
                self.builder
                    .build_call(
                        fn_val,
                        &[
                            data.0.into(),
                            data.1.into(),
                            key.0.into(),
                            key.1.into(),
                            aad_ptr.into(),
                            aad_len.into(),
                            output.into(),
                        ],
                        "crypto.cipher.encrypt",
                    )
                    .unwrap();
                Ok(self.load_crypto_array_output(output))
            }
            // cipher.aes.decryptText: (u8[], u8[]) -> string
            rsts_core::crypto::CIPHER_AES_DECRYPT_STR_TARGET => {
                if !(2..=3).contains(&args.len()) {
                    return Err("error: AES decryptText expects 2 or 3 arguments".into());
                }
                let ct = self.emit_bytes_as_ptr_len(&args[0])?;
                let key = self.emit_bytes_as_ptr_len(&args[1])?;
                let aad = args
                    .get(2)
                    .map(|value| self.emit_bytes_as_ptr_len(value))
                    .transpose()?;
                let aad_ptr = aad
                    .map(|value| value.0)
                    .unwrap_or_else(|| pointer.const_null());
                let aad_len = aad
                    .map(|value| value.1)
                    .unwrap_or_else(|| self.usize_type().const_zero());
                let fn_val = self.declare_libc_fn(
                    "rsts_crypto_cipher_aes_decrypt_str",
                    &[
                        pointer.into(),
                        self.usize_type().into(),
                        pointer.into(),
                        self.usize_type().into(),
                        pointer.into(),
                        self.usize_type().into(),
                    ],
                    Some(pointer.into()),
                );
                let result = self
                    .builder
                    .build_call(
                        fn_val,
                        &[
                            ct.0.into(),
                            ct.1.into(),
                            key.0.into(),
                            key.1.into(),
                            aad_ptr.into(),
                            aad_len.into(),
                        ],
                        "crypto.cipher.decrypt_text",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                Ok(result)
            }
            rsts_core::crypto::CIPHER_AES_DECRYPT_BYTES_TARGET => {
                if !(2..=3).contains(&args.len()) {
                    return Err("error: AES decryptBytes expects 2 or 3 arguments".into());
                }
                let ct = self.emit_bytes_as_ptr_len(&args[0])?;
                let key = self.emit_bytes_as_ptr_len(&args[1])?;
                let aad = args
                    .get(2)
                    .map(|value| self.emit_bytes_as_ptr_len(value))
                    .transpose()?;
                let aad_ptr = aad
                    .map(|value| value.0)
                    .unwrap_or_else(|| pointer.const_null());
                let aad_len = aad
                    .map(|value| value.1)
                    .unwrap_or_else(|| self.usize_type().const_zero());
                let fn_val = self.declare_libc_fn(
                    "rsts_crypto_cipher_aes_decrypt_bytes",
                    &[
                        pointer.into(),
                        self.usize_type().into(),
                        pointer.into(),
                        self.usize_type().into(),
                        pointer.into(),
                        self.usize_type().into(),
                        pointer.into(),
                    ],
                    None,
                );
                let output =
                    self.allocate_crypto_array_output("crypto.cipher.decrypt_bytes.output");
                self.builder
                    .build_call(
                        fn_val,
                        &[
                            ct.0.into(),
                            ct.1.into(),
                            key.0.into(),
                            key.1.into(),
                            aad_ptr.into(),
                            aad_len.into(),
                            output.into(),
                        ],
                        "crypto.cipher.decrypt_bytes",
                    )
                    .unwrap();
                Ok(self.load_crypto_array_output(output))
            }
            // argon2.hash(password, options?) -> Promise<string>
            rsts_core::crypto::ARGON2_HASH_TARGET => {
                if !(1..=2).contains(&args.len()) {
                    return Err("error: `argon2.hash` expects 1 or 2 arguments".into());
                }
                let pw = self.emit_bytes_as_ptr_len(&args[0])?;
                let options = if let Some(options) = args.get(1) {
                    let options_type = rsts_core::crypto::argon2_hash_options_type();
                    let value = self.emit_expr_as(options, &options_type)?;
                    let slot = self
                        .builder
                        .build_alloca(self.llvm_type(&options_type), "crypto.argon2.hash.options")
                        .unwrap();
                    self.builder.build_store(slot, value).unwrap();
                    slot
                } else {
                    pointer.const_null()
                };
                let fn_val = self.declare_libc_fn(
                    "rsts_crypto_argon2_hash",
                    &[pointer.into(), self.usize_type().into(), pointer.into()],
                    Some(pointer.into()),
                );
                let result = self
                    .builder
                    .build_call(
                        fn_val,
                        &[pw.0.into(), pw.1.into(), options.into()],
                        "crypto.argon2.hash",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                Ok(result)
            }
            // argon2.verify(hash, password, options?) -> Promise<boolean>
            rsts_core::crypto::ARGON2_VERIFY_TARGET => {
                if !(2..=3).contains(&args.len()) {
                    return Err("error: `argon2.verify` expects 2 or 3 arguments".into());
                }
                let hash = self.emit_string_arg(&args[0])?;
                let pw = self.emit_bytes_as_ptr_len(&args[1])?;
                let options = if let Some(options) = args.get(2) {
                    let options_type = rsts_core::crypto::argon2_verify_options_type();
                    let value = self.emit_expr_as(options, &options_type)?;
                    let slot = self
                        .builder
                        .build_alloca(
                            self.llvm_type(&options_type),
                            "crypto.argon2.verify.options",
                        )
                        .unwrap();
                    self.builder.build_store(slot, value).unwrap();
                    slot
                } else {
                    pointer.const_null()
                };
                let fn_val = self.declare_libc_fn(
                    "rsts_crypto_argon2_verify",
                    &[
                        pointer.into(),
                        pointer.into(),
                        self.usize_type().into(),
                        pointer.into(),
                    ],
                    Some(pointer.into()),
                );
                let result = self
                    .builder
                    .build_call(
                        fn_val,
                        &[hash.into(), pw.0.into(), pw.1.into(), options.into()],
                        "crypto.argon2.verify",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                Ok(result)
            }
            // argon2.needsRehash(hash) -> boolean
            rsts_core::crypto::ARGON2_NEEDS_REHASH_TARGET => {
                if args.len() != 1 {
                    return Err("error: `argon2.needsRehash` expects 1 argument".into());
                }
                let hash = self.emit_string_arg(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "rsts_crypto_argon2_needs_rehash",
                    &[pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                let result = self
                    .builder
                    .build_call(fn_val, &[hash.into()], "crypto.argon2.needs_rehash")
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                Ok(result)
            }
            // jwt.sign(payload, key, options?) -> string
            rsts_core::crypto::JWT_SIGN_TARGET => {
                if !(2..=3).contains(&args.len()) {
                    return Err("error: `jwt.sign` expects 2 or 3 arguments".into());
                }
                let payload = self.emit_string_arg(&args[0])?;
                let key = self.emit_string_arg(&args[1])?;
                let options = self.emit_crypto_options_pointer(
                    args.get(2),
                    &rsts_core::crypto::jwt_sign_options_type(),
                    "crypto.jwt.sign.options",
                )?;
                let fn_val = self.declare_libc_fn(
                    "rsts_crypto_jwt_sign",
                    &[pointer.into(), pointer.into(), pointer.into()],
                    Some(pointer.into()),
                );
                let result = self
                    .builder
                    .build_call(
                        fn_val,
                        &[payload.into(), key.into(), options.into()],
                        "crypto.jwt.sign",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                Ok(result)
            }
            // jwt.verify(token, key, options?) / verifyWithJwks(token, jwks, options?) -> string
            rsts_core::crypto::JWT_VERIFY_TARGET
            | rsts_core::crypto::JWT_VERIFY_WITH_JWKS_TARGET => {
                if !(2..=3).contains(&args.len()) {
                    return Err(format!("error: `{target}` expects 2 or 3 arguments"));
                }
                let token = self.emit_string_arg(&args[0])?;
                let key = self.emit_string_arg(&args[1])?;
                let options = self.emit_crypto_options_pointer(
                    args.get(2),
                    &rsts_core::crypto::jwt_verify_options_type(),
                    "crypto.jwt.verify.options",
                )?;
                let runtime_name = if target == rsts_core::crypto::JWT_VERIFY_TARGET {
                    "rsts_crypto_jwt_verify"
                } else {
                    "rsts_crypto_jwt_verify_with_jwks"
                };
                let fn_val = self.declare_libc_fn(
                    runtime_name,
                    &[pointer.into(), pointer.into(), pointer.into()],
                    Some(pointer.into()),
                );
                let result = self
                    .builder
                    .build_call(
                        fn_val,
                        &[token.into(), key.into(), options.into()],
                        "crypto.jwt.verify",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                Ok(result)
            }
            // jwt.fetchJwks(url) -> Promise<string>
            rsts_core::crypto::JWT_FETCH_JWKS_TARGET => {
                if !(1..=2).contains(&args.len()) {
                    return Err("error: `jwt.fetchJwks` expects 1 or 2 arguments".into());
                }
                let url = self.emit_string_arg(&args[0])?;
                let options = self.emit_crypto_options_pointer(
                    args.get(1),
                    &rsts_core::crypto::jwks_fetch_options_type(),
                    "crypto.jwt.fetch_jwks.options",
                )?;
                let fn_val = self.declare_libc_fn(
                    "rsts_crypto_jwt_fetch_jwks",
                    &[pointer.into(), pointer.into()],
                    Some(pointer.into()),
                );
                let result = self
                    .builder
                    .build_call(
                        fn_val,
                        &[url.into(), options.into()],
                        "crypto.jwt.fetch_jwks",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                Ok(result)
            }
            // jwt.decodeUnverified(token) -> string
            rsts_core::crypto::JWT_DECODE_TARGET => {
                if args.len() != 1 {
                    return Err("error: `jwt.decodeUnverified` expects 1 argument".into());
                }
                let token = self.emit_string_arg(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "rsts_crypto_jwt_decode_unverified",
                    &[pointer.into()],
                    Some(pointer.into()),
                );
                let result = self
                    .builder
                    .build_call(fn_val, &[token.into()], "crypto.jwt.decode")
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                Ok(result)
            }
            // digest.create(algorithm) -> *mut DigestStream
            rsts_core::crypto::DIGEST_CREATE_TARGET => {
                if args.len() != 1 {
                    return Err("error: `digest.create` expects 1 argument".into());
                }
                let alg = self.emit_string_arg(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "rsts_crypto_digest_create",
                    &[pointer.into()],
                    Some(pointer.into()),
                );
                let result = self
                    .builder
                    .build_call(fn_val, &[alg.into()], "crypto.digest.create")
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                Ok(result)
            }
            // digestStream.update(data) -> void
            rsts_core::crypto::DIGEST_STREAM_UPDATE_TARGET => {
                if args.len() != 2 {
                    return Err(
                        "error: `DigestStream.update` expects 2 arguments (self, data)".into(),
                    );
                }
                let stream = self.emit_expr(&args[0])?;
                let data = self.emit_bytes_as_ptr_len(&args[1])?;
                let fn_val = self.declare_libc_fn(
                    "rsts_crypto_digest_stream_update",
                    &[pointer.into(), pointer.into(), self.usize_type().into()],
                    None,
                );
                self.builder
                    .build_call(
                        fn_val,
                        &[stream.into(), data.0.into(), data.1.into()],
                        "crypto.digest.update",
                    )
                    .unwrap();
                // Return an opaque void-like value: use the stream pointer as a passthrough.
                Ok(stream)
            }
            // digestStream.digest() -> *mut RstsArray
            rsts_core::crypto::DIGEST_STREAM_DIGEST_TARGET => {
                if args.len() != 1 {
                    return Err("error: `DigestStream.digest` expects 1 argument (self)".into());
                }
                let stream = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "rsts_crypto_digest_stream_digest",
                    &[pointer.into(), pointer.into()],
                    None,
                );
                let output = self.allocate_crypto_array_output("crypto.digest.stream.output");
                self.builder
                    .build_call(
                        fn_val,
                        &[stream.into(), output.into()],
                        "crypto.digest.digest",
                    )
                    .unwrap();
                Ok(self.load_crypto_array_output(output))
            }
            // digestStream.reset() -> void
            rsts_core::crypto::DIGEST_STREAM_RESET_TARGET => {
                if args.len() != 1 {
                    return Err("error: `DigestStream.reset` expects 1 argument (self)".into());
                }
                let stream = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "rsts_crypto_digest_stream_reset",
                    &[pointer.into()],
                    None,
                );
                self.builder
                    .build_call(fn_val, &[stream.into()], "crypto.digest.reset")
                    .unwrap();
                Ok(stream)
            }
            rsts_core::crypto::DIGEST_STREAM_DISPOSE_TARGET => {
                if args.len() != 1 {
                    return Err("error: `DigestStream.dispose` expects 1 argument (self)".into());
                }
                let stream = self.emit_expr(&args[0])?;
                let fn_val =
                    self.declare_libc_fn("rsts_crypto_digest_stream_free", &[pointer.into()], None);
                self.builder
                    .build_call(fn_val, &[stream.into()], "crypto.digest.dispose")
                    .unwrap();
                if let ExprKind::Ident(name) = args[0].kind() {
                    self.dispose_owned_native_binding(name);
                }
                Ok(stream)
            }
            _ => Err(format!("error: unknown crypto target `{target}`")),
        };
        if let Ok(value) = result {
            self.guard_crypto_runtime_error()?;
            let owned_type = match target {
                rsts_core::crypto::ENCODE_UTF8_TARGET
                | rsts_core::crypto::HMAC_SHA256_TARGET
                | rsts_core::crypto::HMAC_SHA384_TARGET
                | rsts_core::crypto::HMAC_SHA512_TARGET
                | rsts_core::crypto::DIGEST_SHA256_TARGET
                | rsts_core::crypto::DIGEST_SHA384_TARGET
                | rsts_core::crypto::DIGEST_SHA512_TARGET
                | rsts_core::crypto::DIGEST_MD5_TARGET
                | rsts_core::crypto::RAND_RANDOM_BYTES_TARGET
                | rsts_core::crypto::CIPHER_AES_ENCRYPT_TARGET
                | rsts_core::crypto::CIPHER_AES_DECRYPT_BYTES_TARGET
                | rsts_core::crypto::DIGEST_STREAM_DIGEST_TARGET => {
                    Some(Type::Array(Box::new(Type::U8)))
                }
                rsts_core::crypto::DECODE_UTF8_TARGET
                | rsts_core::crypto::RAND_UUIDV7_TARGET
                | rsts_core::crypto::RAND_UUIDV4_TARGET
                | rsts_core::crypto::RAND_ULID_TARGET
                | rsts_core::crypto::CIPHER_AES_DECRYPT_STR_TARGET
                | rsts_core::crypto::JWT_SIGN_TARGET
                | rsts_core::crypto::JWT_VERIFY_TARGET
                | rsts_core::crypto::JWT_VERIFY_WITH_JWKS_TARGET
                | rsts_core::crypto::JWT_DECODE_TARGET => Some(Type::Str),
                rsts_core::crypto::DIGEST_CREATE_TARGET => {
                    Some(Type::Named("DigestStream".to_string()))
                }
                _ => None,
            };
            if let Some(ty) = owned_type {
                self.record_owned_native_result(value, ty);
            }
        }
        result
    }

    /// Emit a string argument, converting from the actual expression type.
    fn emit_string_arg(
        &mut self,
        arg: &Expr,
    ) -> Result<inkwell::values::BasicValueEnum<'ctx>, String> {
        self.emit_expr_as(arg, &Type::Str)
    }

    fn emit_crypto_options_pointer(
        &mut self,
        argument: Option<&Expr>,
        options_type: &Type,
        name: &str,
    ) -> Result<PointerValue<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let Some(argument) = argument else {
            return Ok(pointer.const_null());
        };
        let value = if let (ExprKind::ObjectLit(values), Type::Object(fields)) =
            (argument.kind(), transparent_codegen_type(options_type))
        {
            let struct_type = self.llvm_type(options_type).into_struct_type();
            let mut object = struct_type.get_undef();
            for (index, field) in fields.iter().enumerate() {
                let optional = field_storage_type(field);
                let Type::Optional(inner) = transparent_codegen_type(&optional) else {
                    return Err(format!(
                        "internal: crypto option `{}` must be optional",
                        field.name
                    ));
                };
                let field_pointer = if let Some((_, expression)) = values
                    .iter()
                    .find(|(candidate, _)| candidate == &field.name)
                {
                    let field_value = self.emit_crypto_option_value(expression, inner)?;
                    let field_slot = self
                        .builder
                        .build_alloca(self.llvm_type(inner), &format!("{name}.{}", field.name))
                        .map_err(|error| error.to_string())?;
                    self.builder
                        .build_store(field_slot, field_value)
                        .map_err(|error| error.to_string())?;
                    field_slot
                } else {
                    pointer.const_null()
                };
                object = self
                    .builder
                    .build_insert_value(
                        object,
                        field_pointer,
                        index as u32,
                        &format!("{name}.{}.optional", field.name),
                    )
                    .map_err(|error| error.to_string())?
                    .into_struct_value();
            }
            object.into()
        } else {
            self.emit_expr_as(argument, options_type)?
        };
        let slot = self
            .builder
            .build_alloca(self.llvm_type(options_type), name)
            .unwrap();
        self.builder.build_store(slot, value).unwrap();
        Ok(slot)
    }

    fn emit_crypto_option_value(
        &mut self,
        expression: &Expr,
        expected: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let Type::Array(element) = transparent_codegen_type(expected) else {
            return self.emit_expr_as(expression, expected);
        };
        let ExprKind::ArrayLit(values) = expression.kind() else {
            return self.emit_expr_as(expression, expected);
        };
        let array_type = self.llvm_type(expected).into_struct_type();
        let mut array = array_type.const_zero();
        if values.is_empty() {
            return Ok(array.into());
        }
        let element_type = self.llvm_type(element);
        let storage_type = element_type.array_type(values.len() as u32);
        let storage = self
            .builder
            .build_alloca(storage_type, "crypto.options.array")
            .map_err(|error| error.to_string())?;
        for (index, value) in values.iter().enumerate() {
            let slot = unsafe {
                self.builder
                    .build_gep(
                        storage_type,
                        storage,
                        &[
                            self.context.i32_type().const_zero(),
                            self.context.i32_type().const_int(index as u64, false),
                        ],
                        "crypto.options.array.element",
                    )
                    .map_err(|error| error.to_string())?
            };
            let value = self.emit_expr_as(value, element)?;
            self.builder
                .build_store(slot, value)
                .map_err(|error| error.to_string())?;
        }
        let length = self.usize_type().const_int(values.len() as u64, false);
        array = self
            .builder
            .build_insert_value(array, storage, 0, "crypto.options.array.data")
            .map_err(|error| error.to_string())?
            .into_struct_value();
        array = self
            .builder
            .build_insert_value(array, length, 1, "crypto.options.array.length")
            .map_err(|error| error.to_string())?
            .into_struct_value();
        Ok(self
            .builder
            .build_insert_value(array, length, 2, "crypto.options.array.capacity")
            .map_err(|error| error.to_string())?
            .into_struct_value()
            .into())
    }

    /// Emit a `u8[]` argument and return (data_ptr, length).
    fn emit_u8_array_as_ptr_len(
        &mut self,
        arg: &Expr,
    ) -> Result<
        (
            inkwell::values::BasicValueEnum<'ctx>,
            inkwell::values::BasicValueEnum<'ctx>,
        ),
        String,
    > {
        let arr = self.emit_expr(arg)?.into_struct_value();
        let data_ptr = self
            .builder
            .build_extract_value(arr, 0, "crypto.arr.ptr")
            .unwrap()
            .into_pointer_value();
        let len = self
            .builder
            .build_extract_value(arr, 1, "crypto.arr.len")
            .unwrap()
            .into_int_value();
        Ok((data_ptr.into(), len.into()))
    }

    fn emit_bytes_as_ptr_len(
        &mut self,
        arg: &Expr,
    ) -> Result<(PointerValue<'ctx>, IntValue<'ctx>), String> {
        let ty = self
            .expr_type_hint(arg)
            .or_else(|| match arg.kind() {
                ExprKind::FnCall { callee, .. }
                    if callee == rsts_core::crypto::ENCODE_UTF8_TARGET =>
                {
                    Some(Type::Array(Box::new(Type::U8)))
                }
                _ => None,
            })
            .ok_or_else(|| {
                format!(
                    "error: cannot infer crypto byte input type for `{:?}`",
                    arg.kind()
                )
            })?;
        match transparent_codegen_type(&ty) {
            Type::Str => {
                let value = self.emit_expr_as(arg, &Type::Str)?.into_pointer_value();
                let strlen = self.declare_libc_fn(
                    "strlen",
                    &[self
                        .context
                        .ptr_type(inkwell::AddressSpace::default())
                        .into()],
                    Some(self.usize_type().into()),
                );
                let length = self
                    .builder
                    .build_call(strlen, &[value.into()], "crypto.string.length")
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                Ok((value, length))
            }
            Type::Array(element) if matches!(element.as_ref(), Type::U8) => {
                let (pointer, length) = self.emit_u8_array_as_ptr_len(arg)?;
                Ok((pointer.into_pointer_value(), length.into_int_value()))
            }
            other => Err(format!(
                "error: crypto byte input must be `string` or `u8[]`, found `{other}`"
            )),
        }
    }
}
