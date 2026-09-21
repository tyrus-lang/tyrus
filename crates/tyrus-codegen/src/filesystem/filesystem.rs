//! Native filesystem operation emission.

use super::*;

impl<'ctx> Codegen<'ctx> {
    pub(super) fn emit_read_file_sync(
        &mut self,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 1 {
            return Err(format!(
                "error: `fs.readFileSync` expects 1 argument (path), found {}",
                args.len()
            ));
        }
        let path_value = self.emit_expr(&args[0])?;
        if !path_value.is_struct_value() {
            return Err("error: `fs.readFileSync` path must be a string".to_string());
        }
        let path = path_value.into_struct_value();
        let fn_val = self.declare_libc_fn(
            "tyrus_fs_read_file_sync",
            &[self.string_abi_type()],
            Some(self.string_abi_type()),
        );
        let result = self
            .builder
            .build_call(fn_val, &[path.into()], "fs.readFileSync.result")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_struct_value();
        self.guard_fs_runtime_error()?;
        Ok(result.into())
    }

    pub(super) fn emit_write_file_sync(
        &mut self,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 2 {
            return Err(format!(
                "error: `fs.writeFileSync` expects 2 arguments (path, data), found {}",
                args.len()
            ));
        }
        let path_value = self.emit_expr(&args[0])?;
        if !path_value.is_struct_value() {
            return Err("error: `fs.writeFileSync` path must be a string".to_string());
        }
        let path = path_value.into_struct_value();
        let data_value = self.emit_expr(&args[1])?;
        if !data_value.is_struct_value() {
            return Err("error: `fs.writeFileSync` data must be a string".to_string());
        }
        let data = data_value.into_struct_value();
        let fn_val = self.declare_libc_fn(
            "tyrus_fs_write_file_sync",
            &[self.string_abi_type(), self.string_abi_type()],
            Some(self.context.i32_type().into()),
        );
        self.builder
            .build_call(fn_val, &[path.into(), data.into()], "")
            .unwrap();
        self.guard_fs_runtime_error()?;
        Ok(self.context.i32_type().const_zero().into())
    }

    pub(super) fn emit_fs_exists(&mut self, args: &[Expr]) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 1 {
            return Err(format!(
                "error: `fs.exists` expects 1 argument (path), found {}",
                args.len()
            ));
        }
        let path_value = self.emit_expr(&args[0])?;
        if !path_value.is_struct_value() {
            return Err("error: `fs.exists` path must be a string".to_string());
        }
        let path = path_value.into_struct_value();
        let fn_val = self.declare_libc_fn(
            "tyrus_fs_exists",
            &[self.string_abi_type()],
            Some(self.context.bool_type().into()),
        );
        Ok(self
            .builder
            .build_call(fn_val, &[path.into()], "fs.exists.result")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap())
    }

    pub(super) fn emit_fs_read_file(
        &mut self,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 1 {
            return Err(format!(
                "error: `fs.readFile` expects 1 argument (path), found {}",
                args.len()
            ));
        }
        let path_value = self.emit_expr(&args[0])?;
        if !path_value.is_struct_value() {
            return Err("error: `fs.readFile` path must be a string".to_string());
        }
        let path = path_value.into_struct_value();
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let fn_val = self.declare_libc_fn(
            "tyrus_fs_read_file",
            &[self.string_abi_type()],
            Some(ptr_type.into()),
        );
        let promise = self
            .builder
            .build_call(fn_val, &[path.into()], "fs.readFile.promise")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        self.record_owned_native_result(
            promise.into(),
            Type::Apply {
                name: "Promise".to_string(),
                args: vec![Type::Str],
            },
        );
        Ok(promise.into())
    }

    pub(super) fn emit_fs_write_file(
        &mut self,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 2 {
            return Err(format!(
                "error: `fs.writeFile` expects 2 arguments (path, data), found {}",
                args.len()
            ));
        }
        let path_value = self.emit_expr(&args[0])?;
        if !path_value.is_struct_value() {
            return Err("error: `fs.writeFile` path must be a string".to_string());
        }
        let path = path_value.into_struct_value();
        let data_value = self.emit_expr(&args[1])?;
        if !data_value.is_struct_value() {
            return Err("error: `fs.writeFile` data must be a string".to_string());
        }
        let data = data_value.into_struct_value();
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let fn_val = self.declare_libc_fn(
            "tyrus_fs_write_file",
            &[self.string_abi_type(), self.string_abi_type()],
            Some(ptr_type.into()),
        );
        let promise = self
            .builder
            .build_call(fn_val, &[path.into(), data.into()], "fs.writeFile.promise")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        self.record_owned_native_result(
            promise.into(),
            Type::Apply {
                name: "Promise".to_string(),
                args: vec![Type::Void],
            },
        );
        Ok(promise.into())
    }

    pub(super) fn emit_fs_file_stream(
        &mut self,
        args: &[Expr],
        readable: bool,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let function = if readable {
            "readFileStream"
        } else {
            "writeFileStream"
        };
        if args.len() != 1 {
            return Err(format!(
                "error: `fs.{function}` expects 1 argument (path), found {}",
                args.len()
            ));
        }
        let path_value = self.emit_expr(&args[0])?;
        if !path_value.is_struct_value() {
            return Err(format!("error: `fs.{function}` path must be a string"));
        }
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let symbol = if readable {
            "tyrus_fs_read_file_stream"
        } else {
            "tyrus_fs_write_file_stream"
        };
        let constructor =
            self.declare_libc_fn(symbol, &[self.string_abi_type()], Some(pointer.into()));
        let stream = self
            .builder
            .build_call(
                constructor,
                &[path_value.into_struct_value().into()],
                "fs.file_stream",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap();
        self.guard_fs_runtime_error()?;
        self.record_owned_native_result(
            stream,
            Type::Apply {
                name: if readable {
                    "ReadableStream".to_string()
                } else {
                    "WritableStream".to_string()
                },
                args: vec![Type::Array(Box::new(Type::U8))],
            },
        );
        Ok(stream)
    }

    pub(super) fn emit_fs_append_file(
        &mut self,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 2 {
            return Err(format!(
                "error: `fs.appendFile` expects 2 arguments (path, data), found {}",
                args.len()
            ));
        }
        let path_value = self.emit_expr(&args[0])?;
        if !path_value.is_struct_value() {
            return Err("error: `fs.appendFile` path must be a string".to_string());
        }
        let path = path_value.into_struct_value();
        let data_value = self.emit_expr(&args[1])?;
        if !data_value.is_struct_value() {
            return Err("error: `fs.appendFile` data must be a string".to_string());
        }
        let data = data_value.into_struct_value();
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let fn_val = self.declare_libc_fn(
            "tyrus_fs_append_file",
            &[self.string_abi_type(), self.string_abi_type()],
            Some(ptr_type.into()),
        );
        let promise = self
            .builder
            .build_call(fn_val, &[path.into(), data.into()], "fs.appendFile.promise")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        self.record_owned_native_result(
            promise.into(),
            Type::Apply {
                name: "Promise".to_string(),
                args: vec![Type::Void],
            },
        );
        Ok(promise.into())
    }

    pub(super) fn emit_fs_readdir(
        &mut self,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if args.is_empty() || args.len() > 2 {
            return Err(format!(
                "error: `fs.readdir` expects 1 or 2 arguments (path, options?), found {}",
                args.len()
            ));
        }
        let path_value = self.emit_expr(&args[0])?;
        if !path_value.is_struct_value() {
            return Err("error: `fs.readdir` path must be a string".to_string());
        }
        let path = path_value.into_struct_value();
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());

        // Handle the optional options parameter: pass it as a pointer (null if omitted)
        let options_ptr = if args.len() == 2 {
            let options_type = Type::Named("ReaddirOptions".to_string());
            let options = self.emit_expr_as(&args[1], &options_type)?;
            let options_slot = self
                .builder
                .build_alloca(self.llvm_type(&options_type), "fs.readdir.options")
                .unwrap();
            self.builder.build_store(options_slot, options).unwrap();
            Some(options_slot)
        } else {
            None
        };

        let array_ty = self.llvm_type(&Type::Array(Box::new(Type::Named("DirEntry".to_string()))));
        let out_slot = self
            .builder
            .build_alloca(array_ty, "fs.readdir.out")
            .unwrap();
        let fn_val = self.declare_libc_fn(
            "tyrus_fs_readdir",
            &[self.string_abi_type(), ptr_type.into(), ptr_type.into()],
            None,
        );
        let options_arg = match &options_ptr {
            Some(slot) => (*slot).into(),
            None => self
                .context
                .ptr_type(inkwell::AddressSpace::default())
                .const_null()
                .into(),
        };
        self.builder
            .build_call(fn_val, &[path.into(), options_arg, out_slot.into()], "")
            .unwrap();
        self.guard_fs_runtime_error()?;
        let result = self
            .builder
            .build_load(array_ty, out_slot, "fs.readdir.result")
            .unwrap();
        self.record_owned_native_result(
            result,
            Type::Array(Box::new(Type::Named("DirEntry".to_string()))),
        );
        Ok(result)
    }

    pub(super) fn emit_fs_mkdir(&mut self, args: &[Expr]) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 1 {
            return Err(format!(
                "error: `fs.mkdir` expects 1 argument (path), found {}",
                args.len()
            ));
        }
        let path_value = self.emit_expr(&args[0])?;
        if !path_value.is_struct_value() {
            return Err("error: `fs.mkdir` path must be a string".to_string());
        }
        let path = path_value.into_struct_value();
        let fn_val = self.declare_libc_fn("tyrus_fs_mkdir", &[self.string_abi_type()], None);
        self.builder.build_call(fn_val, &[path.into()], "").unwrap();
        self.guard_fs_runtime_error()?;
        Ok(self.context.bool_type().const_zero().into())
    }

    pub(super) fn emit_fs_rm(&mut self, args: &[Expr]) -> Result<BasicValueEnum<'ctx>, String> {
        if args.is_empty() || args.len() > 2 {
            return Err(format!(
                "error: `fs.rm` expects 1 or 2 arguments (path, options?), found {}",
                args.len()
            ));
        }
        let path_value = self.emit_expr(&args[0])?;
        if !path_value.is_struct_value() {
            return Err("error: `fs.rm` path must be a string".to_string());
        }
        let path = path_value.into_struct_value();
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());

        let options_ptr = if args.len() == 2 {
            let options_type = Type::Named("RmOptions".to_string());
            let options = self.emit_expr_as(&args[1], &options_type)?;
            let options_slot = self
                .builder
                .build_alloca(self.llvm_type(&options_type), "fs.rm.options")
                .unwrap();
            self.builder.build_store(options_slot, options).unwrap();
            Some(options_slot)
        } else {
            None
        };

        let options_arg = match &options_ptr {
            Some(slot) => (*slot).into(),
            None => ptr_type.const_null().into(),
        };
        let fn_val = self.declare_libc_fn(
            "tyrus_fs_rm",
            &[self.string_abi_type(), ptr_type.into()],
            None,
        );
        self.builder
            .build_call(fn_val, &[path.into(), options_arg], "")
            .unwrap();
        self.guard_fs_runtime_error()?;
        Ok(self.context.bool_type().const_zero().into())
    }

    pub(super) fn emit_fs_cp(&mut self, args: &[Expr]) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() < 2 || args.len() > 3 {
            return Err(format!(
                "error: `fs.cp` expects 2 or 3 arguments (src, dest, options?), found {}",
                args.len()
            ));
        }
        let src_value = self.emit_expr(&args[0])?;
        if !src_value.is_struct_value() {
            return Err("error: `fs.cp` src must be a string".to_string());
        }
        let src = src_value.into_struct_value();
        let dest_value = self.emit_expr(&args[1])?;
        if !dest_value.is_struct_value() {
            return Err("error: `fs.cp` dest must be a string".to_string());
        }
        let dest = dest_value.into_struct_value();
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());

        let options_ptr = if args.len() == 3 {
            let options_type = Type::Named("CpOptions".to_string());
            let options = self.emit_expr_as(&args[2], &options_type)?;
            let options_slot = self
                .builder
                .build_alloca(self.llvm_type(&options_type), "fs.cp.options")
                .unwrap();
            self.builder.build_store(options_slot, options).unwrap();
            Some(options_slot)
        } else {
            None
        };

        let options_arg = match &options_ptr {
            Some(slot) => (*slot).into(),
            None => ptr_type.const_null().into(),
        };
        let fn_val = self.declare_libc_fn(
            "tyrus_fs_cp",
            &[
                self.string_abi_type(),
                self.string_abi_type(),
                ptr_type.into(),
            ],
            None,
        );
        self.builder
            .build_call(fn_val, &[src.into(), dest.into(), options_arg], "")
            .unwrap();
        self.guard_fs_runtime_error()?;
        Ok(self.context.bool_type().const_zero().into())
    }

    pub(super) fn emit_fs_mv(&mut self, args: &[Expr]) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 2 {
            return Err(format!(
                "error: `fs.mv` expects 2 arguments (src, dest), found {}",
                args.len()
            ));
        }
        let src_value = self.emit_expr(&args[0])?;
        if !src_value.is_struct_value() {
            return Err("error: `fs.mv` src must be a string".to_string());
        }
        let src = src_value.into_struct_value();
        let dest_value = self.emit_expr(&args[1])?;
        if !dest_value.is_struct_value() {
            return Err("error: `fs.mv` dest must be a string".to_string());
        }
        let dest = dest_value.into_struct_value();
        let fn_val = self.declare_libc_fn(
            "tyrus_fs_mv",
            &[self.string_abi_type(), self.string_abi_type()],
            None,
        );
        self.builder
            .build_call(fn_val, &[src.into(), dest.into()], "")
            .unwrap();
        self.guard_fs_runtime_error()?;
        Ok(self.context.bool_type().const_zero().into())
    }

    pub(super) fn emit_fs_remove_all(
        &mut self,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 1 {
            return Err(format!(
                "error: `fs.removeAll` expects 1 argument (path), found {}",
                args.len()
            ));
        }
        let path_value = self.emit_expr(&args[0])?;
        if !path_value.is_struct_value() {
            return Err("error: `fs.removeAll` path must be a string".to_string());
        }
        let path = path_value.into_struct_value();
        let fn_val = self.declare_libc_fn("tyrus_fs_remove_all", &[self.string_abi_type()], None);
        self.builder.build_call(fn_val, &[path.into()], "").unwrap();
        self.guard_fs_runtime_error()?;
        Ok(self.context.bool_type().const_zero().into())
    }

    pub(super) fn emit_fs_stat(&mut self, args: &[Expr]) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 1 {
            return Err(format!(
                "error: `fs.stat` expects 1 argument (path), found {}",
                args.len()
            ));
        }
        let path_value = self.emit_expr(&args[0])?;
        if !path_value.is_struct_value() {
            return Err("error: `fs.stat` path must be a string".to_string());
        }
        let path = path_value.into_struct_value();
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let stats_ty = self.llvm_type(&Type::Named("FileStats".to_string()));
        let out_slot = self.builder.build_alloca(stats_ty, "fs.stat.out").unwrap();
        let fn_val = self.declare_libc_fn(
            "tyrus_fs_stat",
            &[self.string_abi_type(), ptr_type.into()],
            None,
        );
        self.builder
            .build_call(fn_val, &[path.into(), out_slot.into()], "")
            .unwrap();
        let result = self
            .builder
            .build_load(stats_ty, out_slot, "fs.stat.result")
            .unwrap();
        Ok(result)
    }

    pub(super) fn emit_fs_metadata(
        &mut self,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 1 {
            return Err(format!(
                "error: `fs.metadata` expects 1 argument (path), found {}",
                args.len()
            ));
        }
        let path_value = self.emit_expr(&args[0])?;
        if !path_value.is_struct_value() {
            return Err("error: `fs.metadata` path must be a string".to_string());
        }
        let path = path_value.into_struct_value();
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let metadata_ty = self.llvm_type(&Type::Named("Metadata".to_string()));
        let out_slot = self
            .builder
            .build_alloca(metadata_ty, "fs.metadata.out")
            .unwrap();
        let fn_val = self.declare_libc_fn(
            "tyrus_fs_metadata",
            &[self.string_abi_type(), ptr_type.into()],
            None,
        );
        self.builder
            .build_call(fn_val, &[path.into(), out_slot.into()], "")
            .unwrap();
        self.guard_fs_runtime_error()?;
        let result = self
            .builder
            .build_load(metadata_ty, out_slot, "fs.metadata.result")
            .unwrap();
        self.record_owned_native_result(result, Type::Named("Metadata".to_string()));
        Ok(result)
    }

    pub(super) fn emit_fs_disk_usage(
        &mut self,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 1 {
            return Err(format!(
                "error: `fs.diskUsage` expects 1 argument (path), found {}",
                args.len()
            ));
        }
        let path_value = self.emit_expr(&args[0])?;
        if !path_value.is_struct_value() {
            return Err("error: `fs.diskUsage` path must be a string".to_string());
        }
        let path = path_value.into_struct_value();
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let usage_ty = self.llvm_type(&Type::Named("DiskUsage".to_string()));
        let out_slot = self
            .builder
            .build_alloca(usage_ty, "fs.diskUsage.out")
            .unwrap();
        let fn_val = self.declare_libc_fn(
            "tyrus_fs_disk_usage",
            &[self.string_abi_type(), ptr_type.into()],
            None,
        );
        self.builder
            .build_call(fn_val, &[path.into(), out_slot.into()], "")
            .unwrap();
        self.guard_fs_runtime_error()?;
        let result = self
            .builder
            .build_load(usage_ty, out_slot, "fs.diskUsage.result")
            .unwrap();
        self.record_owned_native_result(result, Type::Named("DiskUsage".to_string()));
        Ok(result)
    }

    pub(super) fn emit_fs_mime(&mut self, args: &[Expr]) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 1 {
            return Err(format!(
                "error: `fs.mime` expects 1 argument (path), found {}",
                args.len()
            ));
        }
        let path_value = self.emit_expr(&args[0])?;
        if !path_value.is_struct_value() {
            return Err("error: `fs.mime` path must be a string".to_string());
        }
        let path = path_value.into_struct_value();
        let fn_val = self.declare_libc_fn(
            "tyrus_fs_mime",
            &[self.string_abi_type()],
            // A `string?`, so a pointer to a boxed string rather than a string.
            Some(
                self.context
                    .ptr_type(inkwell::AddressSpace::default())
                    .into(),
            ),
        );
        let result = self
            .builder
            .build_call(fn_val, &[path.into()], "fs.mime.result")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap();
        // Already boxed on the runtime side (`box_optional_pointer` in `fs.rs`):
        // see the matching comment at the `os.desktopDir`/`clipboardRead` call
        // site in `expressions.rs` for why this must never be the raw payload
        // pointer standing in for the box.
        self.record_owned_native_result(result, Type::Optional(Box::new(Type::Str)));
        Ok(result)
    }

    pub(super) fn emit_fs_chmod(&mut self, args: &[Expr]) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 2 {
            return Err(format!(
                "error: `fs.chmod` expects 2 arguments (path, mode), found {}",
                args.len()
            ));
        }
        let path_value = self.emit_expr(&args[0])?;
        if !path_value.is_struct_value() {
            return Err("error: `fs.chmod` path must be a string".to_string());
        }
        let path = path_value.into_struct_value();
        let mode_value = self.emit_expr_as(&args[1], &Type::Named("FileMode".to_string()))?;
        let mode = mode_value.into_int_value();
        let fn_val = self.declare_libc_fn(
            "tyrus_fs_chmod",
            &[self.string_abi_type(), self.context.i32_type().into()],
            None,
        );
        self.builder
            .build_call(fn_val, &[path.into(), mode.into()], "")
            .unwrap();
        self.guard_fs_runtime_error()?;
        Ok(self.context.bool_type().const_zero().into())
    }

    pub(super) fn emit_fs_chown(&mut self, args: &[Expr]) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 3 {
            return Err(format!(
                "error: `fs.chown` expects 3 arguments (path, uid, gid), found {}",
                args.len()
            ));
        }
        let path_value = self.emit_expr(&args[0])?;
        if !path_value.is_struct_value() {
            return Err("error: `fs.chown` path must be a string".to_string());
        }
        let path = path_value.into_struct_value();
        let uid_value = self.emit_expr_as(&args[1], &Type::U32)?;
        let uid = uid_value.into_int_value();
        let gid_value = self.emit_expr_as(&args[2], &Type::U32)?;
        let gid = gid_value.into_int_value();
        let fn_val = self.declare_libc_fn(
            "tyrus_fs_chown",
            &[
                self.string_abi_type(),
                self.context.i32_type().into(),
                self.context.i32_type().into(),
            ],
            None,
        );
        self.builder
            .build_call(fn_val, &[path.into(), uid.into(), gid.into()], "")
            .unwrap();
        self.guard_fs_runtime_error()?;
        Ok(self.context.bool_type().const_zero().into())
    }

    pub(super) fn emit_fs_readlink(
        &mut self,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 1 {
            return Err(format!(
                "error: `fs.readlink` expects 1 argument (path), found {}",
                args.len()
            ));
        }
        let path_value = self.emit_expr(&args[0])?;
        if !path_value.is_struct_value() {
            return Err("error: `fs.readlink` path must be a string".to_string());
        }
        let path = path_value.into_struct_value();
        let fn_val = self.declare_libc_fn(
            "tyrus_fs_readlink",
            &[self.string_abi_type()],
            Some(self.string_abi_type()),
        );
        let result = self
            .builder
            .build_call(fn_val, &[path.into()], "fs.readlink.result")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_struct_value();
        self.record_owned_native_result(result.into(), Type::Str);
        Ok(result.into())
    }

    pub(super) fn emit_fs_symlink(
        &mut self,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 2 {
            return Err(format!(
                "error: `fs.symlink` expects 2 arguments (original, link), found {}",
                args.len()
            ));
        }
        let original = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
        let link = self.emit_expr_as(&args[1], &Type::Str)?.into_struct_value();
        let fn_val = self.declare_libc_fn(
            "tyrus_fs_symlink",
            &[self.string_abi_type(), self.string_abi_type()],
            None,
        );
        self.builder
            .build_call(fn_val, &[original.into(), link.into()], "")
            .unwrap();
        self.guard_fs_runtime_error()?;
        Ok(self.context.bool_type().const_zero().into())
    }

    pub(super) fn emit_fs_hard_link(
        &mut self,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 2 {
            return Err(format!(
                "error: `fs.hardLink` expects 2 arguments (original, link), found {}",
                args.len()
            ));
        }
        let original = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
        let link = self.emit_expr_as(&args[1], &Type::Str)?.into_struct_value();
        let fn_val = self.declare_libc_fn(
            "tyrus_fs_hard_link",
            &[self.string_abi_type(), self.string_abi_type()],
            None,
        );
        self.builder
            .build_call(fn_val, &[original.into(), link.into()], "")
            .unwrap();
        self.guard_fs_runtime_error()?;
        Ok(self.context.bool_type().const_zero().into())
    }

    pub(super) fn emit_fs_canonicalize(
        &mut self,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 1 {
            return Err(format!(
                "error: `fs.canonicalize` expects 1 argument (path), found {}",
                args.len()
            ));
        }
        let path_value = self.emit_expr(&args[0])?;
        if !path_value.is_struct_value() {
            return Err("error: `fs.canonicalize` path must be a string".to_string());
        }
        let path = path_value.into_struct_value();
        let fn_val = self.declare_libc_fn(
            "tyrus_fs_canonicalize",
            &[self.string_abi_type()],
            Some(self.string_abi_type()),
        );
        let result = self
            .builder
            .build_call(fn_val, &[path.into()], "fs.canonicalize.result")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_struct_value();
        self.guard_fs_runtime_error()?;
        self.record_owned_native_result(result.into(), Type::Str);
        Ok(result.into())
    }

    pub(super) fn emit_fs_glob(&mut self, args: &[Expr]) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 1 {
            return Err(format!(
                "error: `fs.glob` expects 1 argument (pattern), found {}",
                args.len()
            ));
        }
        let pattern_value = self.emit_expr(&args[0])?;
        if !pattern_value.is_struct_value() {
            return Err("error: `fs.glob` pattern must be a string".to_string());
        }
        let pattern = pattern_value.into_struct_value();
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let array_ty = self.context.struct_type(
            &[
                ptr_type.into(),
                self.usize_type().into(),
                self.usize_type().into(),
            ],
            false,
        );
        let out_slot = self.builder.build_alloca(array_ty, "fs.glob.out").unwrap();
        let fn_val = self.declare_libc_fn(
            "tyrus_fs_glob",
            &[self.string_abi_type(), ptr_type.into()],
            None,
        );
        self.builder
            .build_call(fn_val, &[pattern.into(), out_slot.into()], "")
            .unwrap();
        let result = self
            .builder
            .build_load(array_ty, out_slot, "fs.glob.result")
            .unwrap();
        self.record_owned_native_result(result, Type::Array(Box::new(Type::Str)));
        Ok(result)
    }

    pub(super) fn emit_fs_search(&mut self, args: &[Expr]) -> Result<BasicValueEnum<'ctx>, String> {
        if args.is_empty() || args.len() > 2 {
            return Err(format!(
                "error: `fs.search` expects 1 or 2 arguments (pattern, options?), found {}",
                args.len()
            ));
        }
        let pattern_value = self.emit_expr(&args[0])?;
        if !pattern_value.is_struct_value() {
            return Err("error: `fs.search` pattern must be a string".to_string());
        }
        let pattern = pattern_value.into_struct_value();
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());

        let options_ptr = if args.len() == 2 {
            let options_type = Type::Named("SearchOptions".to_string());
            let options = self.emit_expr_as(&args[1], &options_type)?;
            let options_slot = self
                .builder
                .build_alloca(self.llvm_type(&options_type), "fs.search.options")
                .unwrap();
            self.builder.build_store(options_slot, options).unwrap();
            Some(options_slot)
        } else {
            None
        };

        let array_ty = self.context.struct_type(
            &[
                ptr_type.into(),
                self.usize_type().into(),
                self.usize_type().into(),
            ],
            false,
        );
        let out_slot = self
            .builder
            .build_alloca(array_ty, "fs.search.out")
            .unwrap();
        let options_arg = match &options_ptr {
            Some(slot) => (*slot).into(),
            None => ptr_type.const_null().into(),
        };
        let fn_val = self.declare_libc_fn(
            "tyrus_fs_search",
            &[self.string_abi_type(), ptr_type.into(), ptr_type.into()],
            None,
        );
        self.builder
            .build_call(fn_val, &[pattern.into(), options_arg, out_slot.into()], "")
            .unwrap();
        self.guard_fs_runtime_error()?;
        let result = self
            .builder
            .build_load(array_ty, out_slot, "fs.search.result")
            .unwrap();
        self.record_owned_native_result(result, Type::Array(Box::new(Type::Str)));
        Ok(result)
    }

    pub(super) fn emit_fs_diff(&mut self, args: &[Expr]) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 2 {
            return Err(format!(
                "error: `fs.diff` expects 2 arguments (path1, path2), found {}",
                args.len()
            ));
        }
        let path1_value = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
        let path2_value = self.emit_expr_as(&args[1], &Type::Str)?.into_struct_value();
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let diff_ty = self.llvm_type(&Type::Named("DiffResult".to_string()));
        let out_slot = self.builder.build_alloca(diff_ty, "fs.diff.out").unwrap();
        let fn_val = self.declare_libc_fn(
            "tyrus_fs_diff",
            &[
                self.string_abi_type(),
                self.string_abi_type(),
                ptr_type.into(),
            ],
            None,
        );
        self.builder
            .build_call(
                fn_val,
                &[path1_value.into(), path2_value.into(), out_slot.into()],
                "",
            )
            .unwrap();
        self.guard_fs_runtime_error()?;
        let result = self
            .builder
            .build_load(diff_ty, out_slot, "fs.diff.result")
            .unwrap();
        self.record_owned_native_result(result, Type::Named("DiffResult".to_string()));
        Ok(result)
    }

    pub(super) fn emit_fs_atomic_write(
        &mut self,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 2 {
            return Err(format!(
                "error: `fs.atomicWrite` expects 2 arguments (path, data), found {}",
                args.len()
            ));
        }
        let path_value = self.emit_expr(&args[0])?;
        if !path_value.is_struct_value() {
            return Err("error: `fs.atomicWrite` path must be a string".to_string());
        }
        let path = path_value.into_struct_value();
        let data_value = self.emit_expr(&args[1])?;
        if !data_value.is_struct_value() {
            return Err("error: `fs.atomicWrite` data must be a string".to_string());
        }
        let data = data_value.into_struct_value();
        let fn_val = self.declare_libc_fn(
            "tyrus_fs_atomic_write",
            &[self.string_abi_type(), self.string_abi_type()],
            None,
        );
        self.builder
            .build_call(fn_val, &[path.into(), data.into()], "")
            .unwrap();
        self.guard_fs_runtime_error()?;
        Ok(self.context.bool_type().const_zero().into())
    }

    pub(super) fn emit_fs_temp_dir(
        &mut self,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if !args.is_empty() {
            return Err(format!(
                "error: `fs.tempDir` expects 0 arguments, found {}",
                args.len()
            ));
        }
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let temp_dir_ty = self.llvm_type(&Type::Named("TempDir".to_string()));
        let out_slot = self
            .builder
            .build_alloca(temp_dir_ty, "fs.tempDir.out")
            .unwrap();
        let fn_val = self.declare_libc_fn("tyrus_fs_temp_dir", &[ptr_type.into()], None);
        self.builder
            .build_call(fn_val, &[out_slot.into()], "")
            .unwrap();
        let result = self
            .builder
            .build_load(temp_dir_ty, out_slot, "fs.tempDir.result")
            .unwrap();
        self.record_owned_native_result(result, Type::Named("TempDir".to_string()));
        Ok(result)
    }

    pub(super) fn emit_fs_temp_file(
        &mut self,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if !args.is_empty() {
            return Err(format!(
                "error: `fs.tempFile` expects 0 arguments, found {}",
                args.len()
            ));
        }
        let fn_val = self.declare_libc_fn("tyrus_fs_temp_file", &[], Some(self.string_abi_type()));
        let result = self
            .builder
            .build_call(fn_val, &[], "fs.tempFile.result")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_struct_value();
        self.guard_fs_runtime_error()?;
        self.record_owned_native_result(result.into(), Type::Str);
        Ok(result.into())
    }

    pub(super) fn emit_fs_watch(&mut self, args: &[Expr]) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 1 {
            return Err(format!(
                "error: `fs.watch` expects 1 argument (path), found {}",
                args.len()
            ));
        }
        let path_value = self.emit_expr(&args[0])?;
        if !path_value.is_struct_value() {
            return Err("error: `fs.watch` path must be a string".to_string());
        }
        let path = path_value.into_struct_value();
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let fn_val = self.declare_libc_fn(
            "tyrus_fs_watch",
            &[self.string_abi_type(), ptr_type.into()],
            Some(ptr_type.into()),
        );
        let result = self
            .builder
            .build_call(
                fn_val,
                &[path.into(), ptr_type.const_null().into()],
                "fs.watch.result",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        self.guard_fs_runtime_error()?;
        Ok(result.into())
    }

    fn guard_fs_runtime_error(&mut self) -> Result<(), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let taken_ty = self
            .context
            .struct_type(&[self.string_abi_type(), self.string_abi_type()], false);
        let taken_slot = self
            .builder
            .build_alloca(taken_ty, "fs.error.taken")
            .unwrap();
        self.builder
            .build_store(taken_slot, taken_ty.const_zero())
            .unwrap();
        let take = self.declare_libc_fn("tyrus_fs_take_error", &[pointer.into()], None);
        self.builder
            .build_call(take, &[taken_slot.into()], "")
            .unwrap();
        let code_field = self
            .builder
            .build_struct_gep(taken_ty, taken_slot, 0, "fs.error.code_field")
            .unwrap();
        let code = self
            .builder
            .build_load(self.string_abi_type(), code_field, "fs.error.code")
            .unwrap()
            .into_struct_value();
        // An absent error leaves the slot zeroed, so the null string is what
        // says "no error", read from the value's own pointer.
        let failed = self
            .builder
            .build_not(self.string_is_null(code)?, "fs.error.present")
            .map_err(|error| error.to_string())?;

        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or_else(|| "error: fs call is not inside a function".to_string())?;
        let failure = self.context.append_basic_block(function, "fs.error");
        let success = self.context.append_basic_block(function, "fs.ok");
        self.builder
            .build_conditional_branch(failed, failure, success)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(failure);
        let message_field = self
            .builder
            .build_struct_gep(taken_ty, taken_slot, 1, "fs.error.message_field")
            .unwrap();
        let message = self
            .builder
            .build_load(self.string_abi_type(), message_field, "fs.error.message")
            .unwrap();
        let error_type = Type::Named("FsError".to_string());
        let error = self
            .builder
            .build_insert_value(
                self.llvm_type(&error_type).into_struct_type().const_zero(),
                code,
                0,
                "fs.error.value.code",
            )
            .map_err(|error| error.to_string())?;
        let error = self
            .builder
            .build_insert_value(error, message, 1, "fs.error.value.message")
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
        // The error path jumps straight to the active catch context, so it
        // never reaches the statement's ordinary end-of-expression cleanup.
        // Emit cleanup for this branch without consuming the bookkeeping that
        // the success branch still needs for its ordinary statement cleanup.
        self.emit_recoverable_runtime_error_cleanups()?;
        self.emit_throw_value_in_async(
            error.into(),
            super::statements::ThrownValue::Coded("FsError"),
            function,
            async_throw,
            self.context.bool_type().const_zero(),
            &error_type,
        )?;

        self.builder.position_at_end(success);
        Ok(())
    }
}
