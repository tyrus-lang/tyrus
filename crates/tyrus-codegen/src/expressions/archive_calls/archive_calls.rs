use super::*;

impl<'ctx> Codegen<'ctx> {
    /// `pack`, `list` and `unpack` all take their paths first and an optional
    /// options interface last, and all return a `Promise` the runtime fulfils
    /// from its blocking pool with a `Result<T, ArchiveError>`. Failures are
    /// `Err` values, so nothing here guards a synchronous error slot.
    pub(super) fn emit_archive_fn_call(
        &mut self,
        callee: &str,
        args: &[Expr],
    ) -> Result<Option<BasicValueEnum<'ctx>>, String> {
        let (symbol, name, paths, options_type) = match callee {
            tyrus_core::archive::PACK_TARGET => ("tyrus_archive_pack", "pack", 2, "PackOptions"),
            tyrus_core::archive::LIST_TARGET => ("tyrus_archive_list", "list", 1, "UnpackOptions"),
            tyrus_core::archive::UNPACK_TARGET => {
                ("tyrus_archive_unpack", "unpack", 2, "UnpackOptions")
            }
            _ => return Ok(None),
        };
        if args.len() < paths || args.len() > paths + 1 {
            return Err(format!(
                "error: `{name}` expects {paths} or {} argument(s), found {}",
                paths + 1,
                args.len()
            ));
        }
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let mut strings = Vec::with_capacity(paths);
        for argument in &args[..paths] {
            strings.push(self.emit_expr_as(argument, &Type::Str)?.into_struct_value());
        }
        let options_type = Type::Named(options_type.to_string());
        let options = match args.get(paths) {
            Some(argument) => {
                let value = self.emit_expr_as(argument, &options_type)?;
                let slot = self
                    .builder
                    .build_alloca(self.llvm_type(&options_type), "archive.options")
                    .map_err(|error| error.to_string())?;
                self.builder
                    .build_store(slot, value)
                    .map_err(|error| error.to_string())?;
                Some((slot, value, argument))
            }
            None => None,
        };
        let mut parameters: Vec<inkwell::types::BasicTypeEnum<'ctx>> =
            vec![self.string_abi_type(); paths];
        parameters.push(pointer.into());
        let function = self.declare_libc_fn(symbol, &parameters, Some(pointer.into()));
        let mut call_args: Vec<inkwell::values::BasicMetadataValueEnum<'ctx>> =
            strings.iter().map(|value| (*value).into()).collect();
        call_args.push(
            options
                .as_ref()
                .map_or_else(|| pointer.const_null(), |(slot, _, _)| *slot)
                .into(),
        );
        let promise = self
            .builder
            .build_call(function, &call_args, &format!("archive.{name}"))
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or_else(|| format!("internal: `{name}` did not return a promise"))?;
        for (value, argument) in strings.into_iter().zip(&args[..paths]) {
            self.emit_native_string_argument_release(value, argument)?;
        }
        if let Some((_, value, argument)) = options {
            self.emit_async_cleanup_source_expression(value, &options_type, argument)?;
        }
        Ok(Some(promise))
    }
}
