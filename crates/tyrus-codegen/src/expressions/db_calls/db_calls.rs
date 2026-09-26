use super::*;
use tyrus_core::ast::ExprKind;

impl<'ctx> Codegen<'ctx> {
    fn emit_db_optional_parameter(
        &mut self,
        builder: inkwell::values::PointerValue<'ctx>,
        optional: inkwell::values::PointerValue<'ctx>,
        inner: &Type,
    ) -> Result<(), String> {
        let function = self
            .builder
            .get_insert_block()
            .and_then(inkwell::basic_block::BasicBlock::get_parent)
            .ok_or("internal: SQL parameter outside a function")?;
        let present = self
            .context
            .append_basic_block(function, "db.param.present");
        let absent = self.context.append_basic_block(function, "db.param.absent");
        let done = self.context.append_basic_block(function, "db.param.done");
        let has_value = self
            .builder
            .build_is_not_null(optional, "db.param.has_value")
            .map_err(|error| error.to_string())?;
        self.builder
            .build_conditional_branch(has_value, present, absent)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(present);
        let value = self
            .builder
            .build_load(self.llvm_type(inner), optional, "db.param.value")
            .map_err(|error| error.to_string())?;
        self.emit_automatic_json_array_add(builder, value, inner)?;
        self.builder
            .build_unconditional_branch(done)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(absent);
        let add = self.declare_libc_fn(
            "tyrus_json_array_builder_add_raw",
            &[
                self.context
                    .ptr_type(inkwell::AddressSpace::default())
                    .into(),
                self.string_abi_type(),
            ],
            Some(self.context.i32_type().into()),
        );
        let null = self.const_string_abi("null", "db.param.null");
        self.builder
            .build_call(add, &[builder.into(), null.into()], "db.param.add_null")
            .map_err(|error| error.to_string())?;
        self.builder
            .build_unconditional_branch(done)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(done);
        Ok(())
    }
    pub(super) fn emit_db_call(
        &mut self,
        callee: &str,
        args: &[Expr],
    ) -> Result<Option<BasicValueEnum<'ctx>>, String> {
        if callee != tyrus_core::db::EXEC_TARGET {
            return Ok(None);
        }
        if args.len() != 2 {
            return Err("internal: checked `db.exec` call has wrong arity".to_string());
        }
        let path = self
            .database_path
            .as_ref()
            .ok_or("database.path must be configured before calling `db.exec`")?
            .clone();
        let ExprKind::ArrayLit(parameters) = args[1].kind() else {
            return Err(
                "internal: checked `db.exec` parameters are not an array literal".to_string(),
            );
        };
        let parameters = parameters.clone();
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let builder_new =
            self.declare_libc_fn("tyrus_json_array_builder_new", &[], Some(pointer.into()));
        let builder = self
            .builder
            .build_call(builder_new, &[], "db.params.builder")
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: db parameter builder returned no handle")?
            .into_pointer_value();
        for parameter in &parameters {
            let ty = self
                .expr_type_hint(parameter)
                .ok_or("internal: missing type for SQL parameter")?;
            let value = self.emit_expr(parameter)?;
            if let Type::Optional(inner) = &ty {
                self.emit_db_optional_parameter(builder, value.into_pointer_value(), inner)?;
            } else {
                self.emit_automatic_json_array_add(builder, value, &ty)?;
            }
        }
        let finish = self.declare_libc_fn(
            "tyrus_json_array_builder_finish",
            &[pointer.into()],
            Some(self.string_abi_type()),
        );
        let encoded = self
            .builder
            .build_call(finish, &[builder.into()], "db.params.encoded")
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: db parameter builder returned no text")?
            .into_struct_value();
        let builder_free =
            self.declare_libc_fn("tyrus_json_array_builder_free", &[pointer.into()], None);
        self.builder
            .build_call(builder_free, &[builder.into()], "db.params.builder.free")
            .map_err(|error| error.to_string())?;

        let success_ty = Type::Named("ExecResult".to_string());
        let error_ty = Type::Named("DbError".to_string());
        let variants = vec![success_ty.clone(), error_ty.clone()];
        let success_slot = self.entry_alloca(self.llvm_type(&success_ty), "db.exec.output")?;
        let error_slot = self.entry_alloca(self.llvm_type(&error_ty), "db.exec.error")?;
        let result_slot = self.entry_alloca(self.union_llvm_type(&variants), "db.exec.result")?;
        let execute = self.declare_libc_fn(
            "tyrus_db_exec",
            &[
                self.string_abi_type(),
                self.string_abi_type(),
                self.string_abi_type(),
                pointer.into(),
                pointer.into(),
            ],
            Some(self.context.i32_type().into()),
        );
        let sql = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
        let path = self.const_string_abi(&path, "db.path").into_struct_value();
        let status = self
            .builder
            .build_call(
                execute,
                &[
                    path.into(),
                    sql.into(),
                    encoded.into(),
                    success_slot.into(),
                    error_slot.into(),
                ],
                "db.exec.status",
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: db exec returned no status")?
            .into_int_value();
        self.emit_string_release(encoded)?;
        let function = self
            .builder
            .get_insert_block()
            .and_then(inkwell::basic_block::BasicBlock::get_parent)
            .ok_or("internal: db exec outside a function")?;
        let success = self.context.append_basic_block(function, "db.exec.ok");
        let failure = self.context.append_basic_block(function, "db.exec.err");
        let merge = self.context.append_basic_block(function, "db.exec.merge");
        let succeeded = self
            .builder
            .build_int_compare(
                inkwell::IntPredicate::EQ,
                status,
                self.context.i32_type().const_int(1, false),
                "db.exec.succeeded",
            )
            .map_err(|error| error.to_string())?;
        self.builder
            .build_conditional_branch(succeeded, success, failure)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(success);
        let value = self
            .builder
            .build_load(self.llvm_type(&success_ty), success_slot, "db.exec.value")
            .map_err(|error| error.to_string())?;
        self.store_union_variant(&variants, result_slot, 0, value)?;
        self.builder
            .build_unconditional_branch(merge)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(failure);
        let value = self
            .builder
            .build_load(self.llvm_type(&error_ty), error_slot, "db.exec.error.value")
            .map_err(|error| error.to_string())?;
        self.store_union_variant(&variants, result_slot, 1, value)?;
        self.builder
            .build_unconditional_branch(merge)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(merge);
        let result = self
            .builder
            .build_load(
                self.union_llvm_type(&variants),
                result_slot,
                "db.exec.result.value",
            )
            .map_err(|error| error.to_string())?;
        self.record_owned_native_result(result, Type::Union(variants));
        Ok(Some(result))
    }
}
