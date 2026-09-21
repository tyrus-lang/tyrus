use super::*;

impl<'ctx> Codegen<'ctx> {
    /// The streaming digest targets: create, update, digest, reset, and dispose.
    pub(super) fn emit_crypto_digest_stream_call(
        &mut self,
        target: &str,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        match target {
            // digest.create(algorithm) -> *mut DigestStream
            tyrus_core::crypto::DIGEST_CREATE_TARGET => {
                if args.len() != 1 {
                    return Err("error: `digest.create` expects 1 argument".into());
                }
                let alg = self.emit_string_arg(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_crypto_digest_create",
                    &[self.string_abi_type()],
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
            tyrus_core::crypto::DIGEST_STREAM_UPDATE_TARGET => {
                if args.len() != 2 {
                    return Err(
                        "error: `DigestStream.update` expects 2 arguments (self, data)".into(),
                    );
                }
                let stream = self.emit_expr(&args[0])?;
                let data = self.emit_bytes_as_ptr_len(&args[1])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_crypto_digest_stream_update",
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
            // digestStream.digest() -> *mut TyrusArray
            tyrus_core::crypto::DIGEST_STREAM_DIGEST_TARGET => {
                if args.len() != 1 {
                    return Err("error: `DigestStream.digest` expects 1 argument (self)".into());
                }
                let stream = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_crypto_digest_stream_digest",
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
            tyrus_core::crypto::DIGEST_STREAM_RESET_TARGET => {
                if args.len() != 1 {
                    return Err("error: `DigestStream.reset` expects 1 argument (self)".into());
                }
                let stream = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_crypto_digest_stream_reset",
                    &[pointer.into()],
                    None,
                );
                self.builder
                    .build_call(fn_val, &[stream.into()], "crypto.digest.reset")
                    .unwrap();
                Ok(stream)
            }
            tyrus_core::crypto::DIGEST_STREAM_DISPOSE_TARGET => {
                if args.len() != 1 {
                    return Err("error: `DigestStream.dispose` expects 1 argument (self)".into());
                }
                let stream = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_crypto_digest_stream_free",
                    &[pointer.into()],
                    None,
                );
                self.builder
                    .build_call(fn_val, &[stream.into()], "crypto.digest.dispose")
                    .unwrap();
                if let ExprKind::Ident(name) = args[0].kind() {
                    self.dispose_owned_native_binding(name);
                }
                Ok(stream)
            }
            _ => Err(format!(
                "internal: `{target}` is not handled by `emit_crypto_digest_stream_call`"
            )),
        }
    }
}
