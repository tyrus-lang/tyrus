//! Native filesystem operation emission.

use super::*;
use tyrus_core::ast::ExprKind;

impl<'ctx> Codegen<'ctx> {
    /// Normalizes `path` (separators, `.`/`..` against the cwd) through
    /// `tyrus_fs_resolve_path` before it reaches a syscall — see
    /// `tyrus-runtime/src/path.rs` for why this is a lexical resolution and
    /// not `std::fs::canonicalize`. The caller owns the returned pointer and
    /// must free it once done (right after the `fopen` call that consumes
    /// it: it never becomes a tyrus-level value, so it does not go through
    /// the owned-native-result tracker).
    fn emit_resolve_path(
        &mut self,
        path: PointerValue<'ctx>,
    ) -> Result<PointerValue<'ctx>, String> {
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let resolve_path = self.declare_libc_fn(
            "tyrus_fs_resolve_path",
            &[ptr_type.into()],
            Some(ptr_type.into()),
        );
        let resolved = self
            .builder
            .build_call(resolve_path, &[path.into()], "resolved_path")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        self.emit_abort_if_null(resolved, path, "path.resolve")?;
        Ok(resolved)
    }

    fn emit_free_path(&self, resolved_path: PointerValue<'ctx>) {
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let free = self.declare_libc_fn("free", &[ptr_type.into()], None);
        self.builder
            .build_call(free, &[resolved_path.into()], "")
            .unwrap();
    }

    pub(super) fn emit_read_file_sync(
        &mut self,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 2 {
            return Err(format!(
                "error: `fs.readFileSync` expects 2 arguments (path, encoding), found {}",
                args.len()
            ));
        }
        match &args[1].kind() {
            ExprKind::StrLit(encoding) if encoding == "utf8" || encoding == "utf-8" => {}
            ExprKind::StrLit(encoding) => {
                return Err(format!(
                    "error: unsupported encoding `{encoding}`; use `utf8` or `utf-8`"
                ));
            }
            _ => return Err("error: file encoding must be a string literal".to_string()),
        }

        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let i32_type = self.context.i32_type();
        let i64_type = self.context.i64_type();
        let path_value = self.emit_expr(&args[0])?;
        if !path_value.is_pointer_value() {
            return Err("error: `fs.readFileSync` path must be a string".to_string());
        }
        let path = path_value.into_pointer_value();
        let resolved_path = self.emit_resolve_path(path)?;
        let mode = self
            .builder
            .build_global_string_ptr("rb", "file_mode")
            .unwrap();
        let fopen = self.declare_libc_fn(
            "fopen",
            &[ptr_type.into(), ptr_type.into()],
            Some(ptr_type.into()),
        );
        let file = self
            .builder
            .build_call(
                fopen,
                &[resolved_path.into(), mode.as_pointer_value().into()],
                "file",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        self.emit_abort_if_null(file, resolved_path, "file.open")?;
        self.emit_free_path(resolved_path);

        let fseek = self.declare_libc_fn(
            "fseek",
            &[ptr_type.into(), i64_type.into(), i32_type.into()],
            Some(i32_type.into()),
        );
        self.builder
            .build_call(
                fseek,
                &[
                    file.into(),
                    i64_type.const_zero().into(),
                    i32_type.const_int(2, false).into(),
                ],
                "",
            )
            .unwrap();

        let ftell = self.declare_libc_fn("ftell", &[ptr_type.into()], Some(i64_type.into()));
        let size = self
            .builder
            .build_call(ftell, &[file.into()], "file_size")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();

        let rewind = self.declare_libc_fn("rewind", &[ptr_type.into()], None);
        self.builder.build_call(rewind, &[file.into()], "").unwrap();

        let calloc = self.declare_libc_fn(
            "calloc",
            &[i64_type.into(), i64_type.into()],
            Some(ptr_type.into()),
        );
        let allocation_size = self
            .builder
            .build_int_add(size, i64_type.const_int(1, false), "allocation_size")
            .unwrap();
        let buffer = self
            .builder
            .build_call(
                calloc,
                &[allocation_size.into(), i64_type.const_int(1, false).into()],
                "file_content",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        self.emit_abort_if_null(buffer, path, "file.allocate")?;

        let fread = self.declare_libc_fn(
            "fread",
            &[
                ptr_type.into(),
                i64_type.into(),
                i64_type.into(),
                ptr_type.into(),
            ],
            Some(i64_type.into()),
        );
        self.builder
            .build_call(
                fread,
                &[
                    buffer.into(),
                    i64_type.const_int(1, false).into(),
                    size.into(),
                    file.into(),
                ],
                "",
            )
            .unwrap();
        self.emit_close_file(file);

        Ok(buffer.into())
    }

    pub(super) fn emit_write_file_sync(
        &mut self,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if !(2..=3).contains(&args.len()) {
            return Err(format!(
                "error: `fs.writeFileSync` expects 2 or 3 arguments (path, data, encoding), found {}",
                args.len()
            ));
        }
        if let Some(encoding) = args.get(2) {
            match encoding.kind() {
                ExprKind::StrLit(encoding) if encoding == "utf8" || encoding == "utf-8" => {}
                ExprKind::StrLit(encoding) => {
                    return Err(format!(
                        "error: unsupported encoding `{encoding}`; use `utf8` or `utf-8`"
                    ));
                }
                _ => return Err("error: file encoding must be a string literal".to_string()),
            }
        }

        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let i64_type = self.context.i64_type();
        let path_value = self.emit_expr(&args[0])?;
        if !path_value.is_pointer_value() {
            return Err("error: `fs.writeFileSync` path must be a string".to_string());
        }
        let path = path_value.into_pointer_value();
        let resolved_path = self.emit_resolve_path(path)?;
        let data_value = self.emit_expr(&args[1])?;
        if !data_value.is_pointer_value() {
            return Err("error: `fs.writeFileSync` data must be a string".to_string());
        }
        let data = data_value.into_pointer_value();
        let mode = self
            .builder
            .build_global_string_ptr("wb", "file_mode")
            .unwrap();
        let fopen = self.declare_libc_fn(
            "fopen",
            &[ptr_type.into(), ptr_type.into()],
            Some(ptr_type.into()),
        );
        let file = self
            .builder
            .build_call(
                fopen,
                &[resolved_path.into(), mode.as_pointer_value().into()],
                "file",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        self.emit_abort_if_null(file, resolved_path, "file.open")?;
        self.emit_free_path(resolved_path);

        let strlen = self.declare_libc_fn("strlen", &[ptr_type.into()], Some(i64_type.into()));
        let size = self
            .builder
            .build_call(strlen, &[data.into()], "data_size")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap();
        let fwrite = self.declare_libc_fn(
            "fwrite",
            &[
                ptr_type.into(),
                i64_type.into(),
                i64_type.into(),
                ptr_type.into(),
            ],
            Some(i64_type.into()),
        );
        self.builder
            .build_call(
                fwrite,
                &[
                    data.into(),
                    i64_type.const_int(1, false).into(),
                    size.into(),
                    file.into(),
                ],
                "",
            )
            .unwrap();
        self.emit_close_file(file);

        Ok(self.context.i32_type().const_zero().into())
    }

    pub(super) fn emit_close_file(&self, file: PointerValue<'ctx>) {
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let fclose = self.declare_libc_fn(
            "fclose",
            &[ptr_type.into()],
            Some(self.context.i32_type().into()),
        );
        self.builder.build_call(fclose, &[file.into()], "").unwrap();
    }

    pub(super) fn emit_abort_if_null(
        &self,
        pointer: PointerValue<'ctx>,
        path: PointerValue<'ctx>,
        block_name: &str,
    ) -> Result<(), String> {
        let current_function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: file operation outside function")?;
        let error_block = self
            .context
            .append_basic_block(current_function, &format!("{block_name}.error"));
        let continue_block = self
            .context
            .append_basic_block(current_function, &format!("{block_name}.ok"));
        let is_null = self.builder.build_is_null(pointer, "is_null").unwrap();
        self.builder
            .build_conditional_branch(is_null, error_block, continue_block)
            .unwrap();

        self.builder.position_at_end(error_block);
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let perror = self.declare_libc_fn("perror", &[ptr_type.into()], None);
        self.builder.build_call(perror, &[path.into()], "").unwrap();
        let exit = self.declare_libc_fn("exit", &[self.context.i32_type().into()], None);
        self.builder
            .build_call(
                exit,
                &[self.context.i32_type().const_int(1, false).into()],
                "",
            )
            .unwrap();
        self.builder.build_unreachable().unwrap();

        self.builder.position_at_end(continue_block);
        Ok(())
    }
}
