use super::*;

impl<'ctx> Codegen<'ctx> {
    /// The `argon2` and `jwt` targets: hashing a password and signing, verifying or decoding a token.
    pub(super) fn emit_crypto_token_call(
        &mut self,
        target: &str,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        match target {
            // argon2.hash(password, options?) -> Promise<string>
            tyrus_core::crypto::ARGON2_HASH_TARGET => {
                if !(1..=2).contains(&args.len()) {
                    return Err("error: `argon2.hash` expects 1 or 2 arguments".into());
                }
                let pw = self.emit_bytes_as_ptr_len(&args[0])?;
                let options = self.emit_crypto_options_pointer(
                    args.get(1),
                    &tyrus_core::crypto::argon2_hash_options_type(),
                    "crypto.argon2.hash.options",
                )?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_crypto_argon2_hash",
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
            tyrus_core::crypto::ARGON2_VERIFY_TARGET => {
                if !(2..=3).contains(&args.len()) {
                    return Err("error: `argon2.verify` expects 2 or 3 arguments".into());
                }
                let hash = self.emit_string_arg(&args[0])?;
                let pw = self.emit_bytes_as_ptr_len(&args[1])?;
                let options = self.emit_crypto_options_pointer(
                    args.get(2),
                    &tyrus_core::crypto::argon2_verify_options_type(),
                    "crypto.argon2.verify.options",
                )?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_crypto_argon2_verify",
                    &[
                        self.string_abi_type(),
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
            tyrus_core::crypto::ARGON2_NEEDS_REHASH_TARGET => {
                if args.len() != 1 {
                    return Err("error: `argon2.needsRehash` expects 1 argument".into());
                }
                let hash = self.emit_string_arg(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_crypto_argon2_needs_rehash",
                    &[self.string_abi_type()],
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
            tyrus_core::crypto::JWT_SIGN_TARGET => {
                if !(2..=3).contains(&args.len()) {
                    return Err("error: `jwt.sign` expects 2 or 3 arguments".into());
                }
                let payload = self.emit_string_arg(&args[0])?;
                let key = self.emit_string_arg(&args[1])?;
                let options = self.emit_crypto_options_pointer(
                    args.get(2),
                    &tyrus_core::crypto::jwt_sign_options_type(),
                    "crypto.jwt.sign.options",
                )?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_crypto_jwt_sign",
                    &[
                        self.string_abi_type(),
                        self.string_abi_type(),
                        pointer.into(),
                    ],
                    Some(self.string_abi_type()),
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
            tyrus_core::crypto::JWT_VERIFY_TARGET
            | tyrus_core::crypto::JWT_VERIFY_WITH_JWKS_TARGET => {
                if !(2..=3).contains(&args.len()) {
                    return Err(format!("error: `{target}` expects 2 or 3 arguments"));
                }
                let token = self.emit_string_arg(&args[0])?;
                let key = self.emit_string_arg(&args[1])?;
                let options = self.emit_crypto_options_pointer(
                    args.get(2),
                    &tyrus_core::crypto::jwt_verify_options_type(),
                    "crypto.jwt.verify.options",
                )?;
                let runtime_name = if target == tyrus_core::crypto::JWT_VERIFY_TARGET {
                    "tyrus_crypto_jwt_verify"
                } else {
                    "tyrus_crypto_jwt_verify_with_jwks"
                };
                let fn_val = self.declare_libc_fn(
                    runtime_name,
                    &[
                        self.string_abi_type(),
                        self.string_abi_type(),
                        pointer.into(),
                    ],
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
            tyrus_core::crypto::JWT_FETCH_JWKS_TARGET => {
                if !(1..=2).contains(&args.len()) {
                    return Err("error: `jwt.fetchJwks` expects 1 or 2 arguments".into());
                }
                let url = self.emit_string_arg(&args[0])?;
                let options = self.emit_crypto_options_pointer(
                    args.get(1),
                    &tyrus_core::crypto::jwks_fetch_options_type(),
                    "crypto.jwt.fetch_jwks.options",
                )?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_crypto_jwt_fetch_jwks",
                    &[self.string_abi_type(), pointer.into()],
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
            tyrus_core::crypto::JWT_DECODE_TARGET => {
                if args.len() != 1 {
                    return Err("error: `jwt.decodeUnverified` expects 1 argument".into());
                }
                let token = self.emit_string_arg(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_crypto_jwt_decode_unverified",
                    &[self.string_abi_type()],
                    Some(self.string_abi_type()),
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
            _ => Err(format!(
                "internal: `{target}` is not handled by `emit_crypto_token_call`"
            )),
        }
    }
}
