//! Codegen helpers for `rsts:crypto` native namespace method calls.

use super::*;

impl<'ctx> Codegen<'ctx> {
    fn allocate_crypto_array_output(&self, name: &str) -> PointerValue<'ctx> {
        let array_struct_type = self.llvm_type(&Type::Array(Box::new(Type::U8)));
        self.builder.build_alloca(array_struct_type, name).unwrap()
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
            // argon2.hash(password) -> Promise<string>
            rsts_core::crypto::ARGON2_HASH_TARGET => {
                if args.len() != 1 {
                    return Err("error: `argon2.hash` expects 1 argument".into());
                }
                let pw = self.emit_bytes_as_ptr_len(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "rsts_crypto_argon2_hash",
                    &[pointer.into(), self.usize_type().into()],
                    Some(pointer.into()),
                );
                let result = self
                    .builder
                    .build_call(fn_val, &[pw.0.into(), pw.1.into()], "crypto.argon2.hash")
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                Ok(result)
            }
            // argon2.verify(hash, password) -> Promise<boolean>
            rsts_core::crypto::ARGON2_VERIFY_TARGET => {
                if args.len() != 2 {
                    return Err("error: `argon2.verify` expects 2 arguments".into());
                }
                let hash = self.emit_string_arg(&args[0])?;
                let pw = self.emit_bytes_as_ptr_len(&args[1])?;
                let fn_val = self.declare_libc_fn(
                    "rsts_crypto_argon2_verify",
                    &[pointer.into(), pointer.into(), self.usize_type().into()],
                    Some(pointer.into()),
                );
                let result = self
                    .builder
                    .build_call(
                        fn_val,
                        &[hash.into(), pw.0.into(), pw.1.into()],
                        "crypto.argon2.verify",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                Ok(result)
            }
            rsts_core::crypto::ARGON2_HASH_WITH_PEPPER_TARGET => {
                if args.len() != 2 {
                    return Err("error: `argon2.hashWithPepper` expects 2 arguments".into());
                }
                let password = self.emit_bytes_as_ptr_len(&args[0])?;
                let pepper = self.emit_bytes_as_ptr_len(&args[1])?;
                let fn_val = self.declare_libc_fn(
                    "rsts_crypto_argon2_hash_with_pepper",
                    &[
                        pointer.into(),
                        self.usize_type().into(),
                        pointer.into(),
                        self.usize_type().into(),
                    ],
                    Some(pointer.into()),
                );
                Ok(self
                    .builder
                    .build_call(
                        fn_val,
                        &[
                            password.0.into(),
                            password.1.into(),
                            pepper.0.into(),
                            pepper.1.into(),
                        ],
                        "crypto.argon2.hash.pepper",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap())
            }
            rsts_core::crypto::ARGON2_VERIFY_WITH_PEPPER_TARGET => {
                if args.len() != 3 {
                    return Err("error: `argon2.verifyWithPepper` expects 3 arguments".into());
                }
                let hash = self.emit_string_arg(&args[0])?;
                let password = self.emit_bytes_as_ptr_len(&args[1])?;
                let pepper = self.emit_bytes_as_ptr_len(&args[2])?;
                let fn_val = self.declare_libc_fn(
                    "rsts_crypto_argon2_verify_with_pepper",
                    &[
                        pointer.into(),
                        pointer.into(),
                        self.usize_type().into(),
                        pointer.into(),
                        self.usize_type().into(),
                    ],
                    Some(pointer.into()),
                );
                Ok(self
                    .builder
                    .build_call(
                        fn_val,
                        &[
                            hash.into(),
                            password.0.into(),
                            password.1.into(),
                            pepper.0.into(),
                            pepper.1.into(),
                        ],
                        "crypto.argon2.verify.pepper",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap())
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
            // jwt.sign(payload, secret) -> string
            rsts_core::crypto::JWT_SIGN_TARGET => {
                if args.len() != 2 {
                    return Err("error: `jwt.sign` expects 2 arguments".into());
                }
                let payload = self.emit_string_arg(&args[0])?;
                let secret = self.emit_string_arg(&args[1])?;
                let fn_val = self.declare_libc_fn(
                    "rsts_crypto_jwt_sign",
                    &[pointer.into(), pointer.into()],
                    Some(pointer.into()),
                );
                let result = self
                    .builder
                    .build_call(fn_val, &[payload.into(), secret.into()], "crypto.jwt.sign")
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                Ok(result)
            }
            // jwt.verify(token, secret) -> string
            rsts_core::crypto::JWT_VERIFY_TARGET => {
                if args.len() != 2 {
                    return Err("error: `jwt.verify` expects 2 arguments".into());
                }
                let token = self.emit_string_arg(&args[0])?;
                let secret = self.emit_string_arg(&args[1])?;
                let fn_val = self.declare_libc_fn(
                    "rsts_crypto_jwt_verify",
                    &[pointer.into(), pointer.into()],
                    Some(pointer.into()),
                );
                let result = self
                    .builder
                    .build_call(fn_val, &[token.into(), secret.into()], "crypto.jwt.verify")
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
