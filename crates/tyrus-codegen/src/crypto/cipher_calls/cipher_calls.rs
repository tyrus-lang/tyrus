use super::*;

impl<'ctx> Codegen<'ctx> {
    /// The `cipher.aes` targets: encrypting, and decrypting to text or to bytes.
    pub(super) fn emit_crypto_cipher_call(
        &mut self,
        target: &str,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        match target {
            // cipher.aes.encrypt(data, key) -> u8[]
            tyrus_core::crypto::CIPHER_AES_ENCRYPT_TARGET => {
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
                    "tyrus_crypto_cipher_aes_encrypt",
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
            tyrus_core::crypto::CIPHER_AES_DECRYPT_STR_TARGET => {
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
                    "tyrus_crypto_cipher_aes_decrypt_str",
                    &[
                        pointer.into(),
                        self.usize_type().into(),
                        pointer.into(),
                        self.usize_type().into(),
                        pointer.into(),
                        self.usize_type().into(),
                    ],
                    Some(self.string_abi_type()),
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
            tyrus_core::crypto::CIPHER_AES_DECRYPT_BYTES_TARGET => {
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
                    "tyrus_crypto_cipher_aes_decrypt_bytes",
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
            _ => Err(format!(
                "internal: `{target}` is not handled by `emit_crypto_cipher_call`"
            )),
        }
    }
}
