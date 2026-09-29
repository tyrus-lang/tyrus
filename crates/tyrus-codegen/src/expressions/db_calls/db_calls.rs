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
    fn emit_db_error_value(
        &mut self,
        error_type: &Type,
        code: &str,
        message: &str,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let fields = self
            .declared_fields_with_index(error_type)
            .ok_or("internal: DbError interface is unavailable")?;
        let mut value = self.llvm_type(error_type).into_struct_type().const_zero();
        for (index, field) in fields {
            let text = match field.name.as_str() {
                "code" => code,
                "message" => message,
                _ => continue,
            };
            let string = self.const_string_abi(text, "db.decode.error");
            value = self
                .builder
                .build_insert_value(value, string, index, "db.decode.error.field")
                .map_err(|error| error.to_string())?
                .into_struct_value();
        }
        Ok(value.into())
    }

    fn emit_db_read_sql(
        &mut self,
        expression: &Expr,
        result_type: &Type,
        name: &str,
    ) -> Result<inkwell::values::StructValue<'ctx>, String> {
        let ExprKind::StrLit(sql) = expression.kind() else {
            return Ok(self
                .emit_expr_as(expression, &Type::Str)?
                .into_struct_value());
        };
        let query = tyrus_core::db::parse_select_sql(sql).map_err(|error| {
            format!(
                "internal: validated database SELECT became invalid: {}",
                error.message
            )
        })?;
        if !query.select_all {
            return Ok(self
                .emit_expr_as(expression, &Type::Str)?
                .into_struct_value());
        }
        let fields = self
            .declared_fields(result_type)
            .ok_or("internal: SELECT result interface fields are unavailable")?;
        if fields.is_empty() {
            return Ok(self
                .emit_expr_as(expression, &Type::Str)?
                .into_struct_value());
        }
        let tokens = tyrus_core::db::tokenize_sql(sql).map_err(|error| {
            format!(
                "internal: validated database SELECT became invalid: {}",
                error.message
            )
        })?;
        let star = tokens
            .windows(2)
            .find(|pair| {
                pair[0].text.eq_ignore_ascii_case("SELECT")
                    && pair[1].kind == tyrus_core::db::SqlTokenKind::Star
            })
            .map(|pair| pair[1].span.clone())
            .ok_or("internal: SELECT * token is missing after successful validation")?;
        let model = match result_type {
            Type::Named(type_name) => self
                .db_models
                .get(type_name)
                .filter(|model| model.table == query.table && query.joins.is_empty()),
            _ => None,
        };
        let projection = fields
            .iter()
            .map(|field| {
                let column = model
                    .and_then(|model| {
                        model
                            .fields
                            .iter()
                            .find(|mapped| mapped.field == field.name)
                    })
                    .map_or(field.name.as_str(), |mapped| mapped.column.as_str());
                let quoted_column = format!("\"{}\"", column.replace('"', "\"\""));
                if column == field.name {
                    quoted_column
                } else {
                    format!("{quoted_column} AS \"{}\"", field.name.replace('"', "\"\""))
                }
            })
            .collect::<Vec<_>>()
            .join(", ");
        let rewritten = format!("{}{}{}", &sql[..star.start], projection, &sql[star.end..]);
        Ok(self.const_string_abi(&rewritten, name).into_struct_value())
    }

    fn emit_db_result_array(
        &mut self,
        array_type: &Type,
        data: inkwell::values::PointerValue<'ctx>,
        length: inkwell::values::IntValue<'ctx>,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let mut array = self.llvm_type(array_type).into_struct_type().const_zero();
        let fields: [(u32, BasicValueEnum<'ctx>); 3] =
            [(0, data.into()), (1, length.into()), (2, length.into())];
        for (index, field) in fields {
            array = self
                .builder
                .build_insert_value(array, field, index, "db.many.array.field")
                .map_err(|error| error.to_string())?
                .into_struct_value();
        }
        Ok(array.into())
    }

    fn emit_db_get_many_decode_rows(
        &mut self,
        row_type: &Type,
        type_name: &str,
        rows: inkwell::values::PointerValue<'ctx>,
        result_slot: inkwell::values::PointerValue<'ctx>,
        variants: &[Type],
        merge: inkwell::basic_block::BasicBlock<'ctx>,
    ) -> Result<(), String> {
        let error_type = Type::Named("DbError".to_string());
        let array_type = Type::Array(Box::new(row_type.clone()));
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let usize_type = self.usize_type();
        let function = self
            .builder
            .get_insert_block()
            .and_then(inkwell::basic_block::BasicBlock::get_parent)
            .ok_or("internal: db.getMany decoder outside a function")?;
        let rows_valid = self
            .builder
            .build_is_not_null(rows, "db.many.rows.valid")
            .map_err(|error| error.to_string())?;
        let decode_rows = self
            .context
            .append_basic_block(function, "db.many.decode.rows");
        let malformed_rows = self
            .context
            .append_basic_block(function, "db.many.malformed.rows");
        self.builder
            .build_conditional_branch(rows_valid, decode_rows, malformed_rows)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(malformed_rows);
        let error = self.emit_db_error_value(
            &error_type,
            "ERR_DB_DECODE_FAILED",
            "database rows could not be decoded",
        )?;
        self.store_union_variant(&variants, result_slot, 1, error)?;
        self.builder
            .build_unconditional_branch(merge)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(decode_rows);
        let length = self
            .builder
            .build_call(
                self.declare_libc_fn(
                    "tyrus_json_array_len",
                    &[pointer.into()],
                    Some(usize_type.into()),
                ),
                &[rows.into()],
                "db.many.length",
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: JSON array length returned no value")?
            .into_int_value();
        let element_size = self
            .llvm_type(&row_type)
            .size_of()
            .ok_or("internal: result interface has no size")?;
        let data = self.emit_array_buffer(element_size, length)?;
        let index_slot = self.entry_alloca(usize_type, "db.many.index")?;
        self.builder
            .build_store(index_slot, usize_type.const_zero())
            .map_err(|error| error.to_string())?;
        let condition = self
            .context
            .append_basic_block(function, "db.many.condition");
        let body = self.context.append_basic_block(function, "db.many.body");
        let cleanup = self.context.append_basic_block(function, "db.many.cleanup");
        let complete = self
            .context
            .append_basic_block(function, "db.many.complete");
        self.builder
            .build_unconditional_branch(condition)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(condition);
        let index = self
            .builder
            .build_load(usize_type, index_slot, "db.many.index.value")
            .map_err(|error| error.to_string())?
            .into_int_value();
        let has_next = self
            .builder
            .build_int_compare(
                inkwell::IntPredicate::ULT,
                index,
                length,
                "db.many.has_next",
            )
            .map_err(|error| error.to_string())?;
        self.builder
            .build_conditional_branch(has_next, body, complete)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(body);
        let raw = self
            .builder
            .build_call(
                self.declare_libc_fn(
                    "tyrus_json_array_get_raw",
                    &[pointer.into(), usize_type.into()],
                    Some(self.string_abi_type()),
                ),
                &[rows.into(), index.into()],
                "db.many.row.json",
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: JSON row getter returned no text")?
            .into_struct_value();
        let decoded = self.emit_automatic_json_decode_value(type_name, raw)?;
        self.emit_string_release(raw)?;
        let decode_variants = vec![row_type.clone(), Type::Named("JsonError".to_string())];
        let decoded_slot =
            self.entry_alloca(self.union_llvm_type(&decode_variants), "db.many.decoded")?;
        self.builder
            .build_store(decoded_slot, decoded)
            .map_err(|error| error.to_string())?;
        let tag = self.load_union_tag(&decode_variants, decoded_slot)?;
        let decoded_ok = self
            .builder
            .build_int_compare(
                inkwell::IntPredicate::EQ,
                tag,
                self.context.i8_type().const_zero(),
                "db.many.decoded.ok",
            )
            .map_err(|error| error.to_string())?;
        let store_row = self
            .context
            .append_basic_block(function, "db.many.store.row");
        let row_error = self
            .context
            .append_basic_block(function, "db.many.row.error");
        self.builder
            .build_conditional_branch(decoded_ok, store_row, row_error)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(row_error);
        let json_error = self.load_union_payload(
            &decode_variants,
            decoded_slot,
            &Type::Named("JsonError".to_string()),
            "db.many.json.error",
        )?;
        self.emit_owned_native_value_free(json_error, &Type::Named("JsonError".to_string()));
        self.builder
            .build_unconditional_branch(cleanup)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(store_row);
        let value = self.load_union_payload(
            &decode_variants,
            decoded_slot,
            &row_type,
            "db.many.row.value",
        )?;
        let element_ptr = unsafe {
            self.builder.build_gep(
                self.llvm_type(&row_type),
                data,
                &[index],
                "db.many.row.slot",
            )
        }
        .map_err(|error| error.to_string())?;
        self.builder
            .build_store(element_ptr, value)
            .map_err(|error| error.to_string())?;
        let next_index = self
            .builder
            .build_int_add(index, usize_type.const_int(1, false), "db.many.next.index")
            .map_err(|error| error.to_string())?;
        self.builder
            .build_store(index_slot, next_index)
            .map_err(|error| error.to_string())?;
        self.builder
            .build_unconditional_branch(condition)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(cleanup);
        let cleanup_index = self.entry_alloca(usize_type, "db.many.cleanup.index")?;
        self.builder
            .build_store(cleanup_index, usize_type.const_zero())
            .map_err(|error| error.to_string())?;
        let cleanup_condition = self
            .context
            .append_basic_block(function, "db.many.cleanup.condition");
        let cleanup_body = self
            .context
            .append_basic_block(function, "db.many.cleanup.body");
        let cleanup_done = self
            .context
            .append_basic_block(function, "db.many.cleanup.done");
        self.builder
            .build_unconditional_branch(cleanup_condition)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(cleanup_condition);
        let cleanup_at = self
            .builder
            .build_load(usize_type, cleanup_index, "db.many.cleanup.at")
            .map_err(|error| error.to_string())?
            .into_int_value();
        let cleanup_until = self
            .builder
            .build_load(usize_type, index_slot, "db.many.cleanup.until")
            .map_err(|error| error.to_string())?
            .into_int_value();
        let needs_cleanup = self
            .builder
            .build_int_compare(
                inkwell::IntPredicate::ULT,
                cleanup_at,
                cleanup_until,
                "db.many.cleanup.more",
            )
            .map_err(|error| error.to_string())?;
        self.builder
            .build_conditional_branch(needs_cleanup, cleanup_body, cleanup_done)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(cleanup_body);
        let cleanup_ptr = unsafe {
            self.builder.build_gep(
                self.llvm_type(&row_type),
                data,
                &[cleanup_at],
                "db.many.cleanup.row",
            )
        }
        .map_err(|error| error.to_string())?;
        let cleanup_value = self
            .builder
            .build_load(
                self.llvm_type(&row_type),
                cleanup_ptr,
                "db.many.cleanup.value",
            )
            .map_err(|error| error.to_string())?;
        self.emit_owned_native_value_free(cleanup_value, &row_type);
        let cleanup_next = self
            .builder
            .build_int_add(
                cleanup_at,
                usize_type.const_int(1, false),
                "db.many.cleanup.next",
            )
            .map_err(|error| error.to_string())?;
        self.builder
            .build_store(cleanup_index, cleanup_next)
            .map_err(|error| error.to_string())?;
        self.builder
            .build_unconditional_branch(cleanup_condition)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(cleanup_done);
        self.builder
            .build_call(
                self.declare_libc_fn("tyrus_json_array_free", &[pointer.into()], None),
                &[rows.into()],
                "db.many.rows.free.error",
            )
            .map_err(|error| error.to_string())?;
        let free = self.declare_libc_fn("free", &[pointer.into()], None);
        self.builder
            .build_call(free, &[data.into()], "db.many.data.free.error")
            .map_err(|error| error.to_string())?;
        let error = self.emit_db_error_value(
            &error_type,
            "ERR_DB_DECODE_FAILED",
            "database row does not match the requested result interface",
        )?;
        self.store_union_variant(&variants, result_slot, 1, error)?;
        self.builder
            .build_unconditional_branch(merge)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(complete);
        self.builder
            .build_call(
                self.declare_libc_fn("tyrus_json_array_free", &[pointer.into()], None),
                &[rows.into()],
                "db.many.rows.free",
            )
            .map_err(|error| error.to_string())?;
        let array = self.emit_db_result_array(&array_type, data, length)?;
        self.store_union_variant(&variants, result_slot, 0, array)?;
        self.builder
            .build_unconditional_branch(merge)
            .map_err(|error| error.to_string())?;

        Ok(())
    }

    fn emit_db_get_many(
        &mut self,
        type_args: &[Type],
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 2 || type_args.len() != 1 {
            return Err("internal: checked `db.getMany` call has invalid arguments".to_string());
        }
        let row_type = type_args[0].clone();
        let Type::Named(type_name) = &row_type else {
            return Err(
                "internal: checked `db.getMany` result type is not an interface".to_string(),
            );
        };
        let path = self
            .database_path
            .as_ref()
            .ok_or("database.path must be configured before calling `db.getMany`")?
            .clone();
        let ExprKind::ArrayLit(parameters) = args[1].kind() else {
            return Err(
                "internal: checked `db.getMany` parameters are not an array literal".to_string(),
            );
        };
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let i32_type = self.context.i32_type();
        let params_builder = self
            .builder
            .build_call(
                self.declare_libc_fn("tyrus_json_array_builder_new", &[], Some(pointer.into())),
                &[],
                "db.many.params.builder",
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: db parameter builder returned no handle")?
            .into_pointer_value();
        for parameter in parameters {
            let ty = self
                .expr_type_hint(parameter)
                .ok_or("internal: missing type for SQL parameter")?;
            let value = self.emit_expr(parameter)?;
            if let Type::Optional(inner) = &ty {
                self.emit_db_optional_parameter(params_builder, value.into_pointer_value(), inner)?;
            } else {
                self.emit_automatic_json_array_add(params_builder, value, &ty)?;
            }
        }
        let encoded = self
            .builder
            .build_call(
                self.declare_libc_fn(
                    "tyrus_json_array_builder_finish",
                    &[pointer.into()],
                    Some(self.string_abi_type()),
                ),
                &[params_builder.into()],
                "db.many.params.encoded",
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: parameter encoder returned no text")?
            .into_struct_value();
        self.builder
            .build_call(
                self.declare_libc_fn("tyrus_json_array_builder_free", &[pointer.into()], None),
                &[params_builder.into()],
                "db.many.params.builder.free",
            )
            .map_err(|error| error.to_string())?;

        let error_type = Type::Named("DbError".to_string());
        let array_type = Type::Array(Box::new(row_type.clone()));
        let variants = vec![array_type.clone(), error_type.clone()];
        let result_slot = self.entry_alloca(self.union_llvm_type(&variants), "db.many.result")?;
        let output_slot = self.entry_alloca(self.string_abi_type(), "db.many.output")?;
        let error_slot = self.entry_alloca(self.llvm_type(&error_type), "db.many.error")?;
        let query = self.declare_libc_fn(
            "tyrus_db_get_many",
            &[
                self.string_abi_type(),
                self.string_abi_type(),
                self.string_abi_type(),
                pointer.into(),
                pointer.into(),
            ],
            Some(i32_type.into()),
        );
        let sql = self.emit_db_read_sql(&args[0], &row_type, "db.many.sql")?;
        let db_path = self.const_string_abi(&path, "db.path").into_struct_value();
        let status = self
            .builder
            .build_call(
                query,
                &[
                    db_path.into(),
                    sql.into(),
                    encoded.into(),
                    output_slot.into(),
                    error_slot.into(),
                ],
                "db.many.status",
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: db.getMany returned no status")?
            .into_int_value();
        self.emit_string_release(encoded)?;

        let function = self
            .builder
            .get_insert_block()
            .and_then(inkwell::basic_block::BasicBlock::get_parent)
            .ok_or("internal: db.getMany outside a function")?;
        let query_ok = self
            .context
            .append_basic_block(function, "db.many.query.ok");
        let query_err = self
            .context
            .append_basic_block(function, "db.many.query.err");
        let merge = self.context.append_basic_block(function, "db.many.merge");
        let success_status = self
            .builder
            .build_int_compare(
                inkwell::IntPredicate::EQ,
                status,
                i32_type.const_int(1, false),
                "db.many.query.succeeded",
            )
            .map_err(|error| error.to_string())?;
        self.builder
            .build_conditional_branch(success_status, query_ok, query_err)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(query_err);
        let error = self
            .builder
            .build_load(
                self.llvm_type(&error_type),
                error_slot,
                "db.many.query.error",
            )
            .map_err(|error| error.to_string())?;
        self.store_union_variant(&variants, result_slot, 1, error)?;
        self.builder
            .build_unconditional_branch(merge)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(query_ok);
        let output = self
            .builder
            .build_load(self.string_abi_type(), output_slot, "db.many.json")
            .map_err(|error| error.to_string())?
            .into_struct_value();
        let json_status = self.entry_alloca(i32_type, "db.many.json.status")?;
        let rows = self
            .builder
            .build_call(
                self.declare_libc_fn(
                    "tyrus_json_array_parse",
                    &[self.string_abi_type(), pointer.into()],
                    Some(pointer.into()),
                ),
                &[output.into(), json_status.into()],
                "db.many.rows",
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: JSON array parser returned no handle")?
            .into_pointer_value();
        self.emit_string_release(output)?;
        self.emit_db_get_many_decode_rows(
            &row_type,
            type_name,
            rows,
            result_slot,
            &variants,
            merge,
        )?;

        self.builder.position_at_end(merge);
        let result = self
            .builder
            .build_load(
                self.union_llvm_type(&variants),
                result_slot,
                "db.many.result.value",
            )
            .map_err(|error| error.to_string())?;
        self.record_owned_native_result(
            result,
            Type::Result {
                success: Box::new(array_type),
                error: Box::new(error_type),
            },
        );
        Ok(result)
    }

    fn emit_db_get_one(
        &mut self,
        type_args: &[Type],
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 2 || type_args.len() != 1 {
            return Err("internal: checked model `findOne` call has invalid arguments".to_string());
        }
        let row_type = type_args[0].clone();
        let Type::Named(type_name) = &row_type else {
            return Err("internal: checked model `findOne` result is not an interface".to_string());
        };
        let path = self
            .database_path
            .as_ref()
            .ok_or("database.path must be configured before calling `Model.findOne`")?
            .clone();
        let ExprKind::ArrayLit(parameters) = args[1].kind() else {
            return Err(
                "internal: checked model `findOne` parameters are not an array".to_string(),
            );
        };
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let i32_type = self.context.i32_type();
        let builder = self
            .builder
            .build_call(
                self.declare_libc_fn("tyrus_json_array_builder_new", &[], Some(pointer.into())),
                &[],
                "db.one.params.builder",
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: db parameter builder returned no handle")?
            .into_pointer_value();
        for parameter in parameters {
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
        let encoded = self
            .builder
            .build_call(
                self.declare_libc_fn(
                    "tyrus_json_array_builder_finish",
                    &[pointer.into()],
                    Some(self.string_abi_type()),
                ),
                &[builder.into()],
                "db.one.params.encoded",
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: parameter encoder returned no text")?
            .into_struct_value();
        self.builder
            .build_call(
                self.declare_libc_fn("tyrus_json_array_builder_free", &[pointer.into()], None),
                &[builder.into()],
                "db.one.params.builder.free",
            )
            .map_err(|error| error.to_string())?;

        let error_type = Type::Named("DbError".to_string());
        let optional_type = Type::Optional(Box::new(row_type.clone()));
        let result_type = Type::Result {
            success: Box::new(optional_type.clone()),
            error: Box::new(error_type.clone()),
        };
        let variants = vec![optional_type, error_type.clone()];
        let result_slot = self.entry_alloca(self.union_llvm_type(&variants), "db.one.result")?;
        let output_slot = self.entry_alloca(self.string_abi_type(), "db.one.output")?;
        let error_slot = self.entry_alloca(self.llvm_type(&error_type), "db.one.error")?;
        let query = self.declare_libc_fn(
            "tyrus_db_get_one",
            &[
                self.string_abi_type(),
                self.string_abi_type(),
                self.string_abi_type(),
                pointer.into(),
                pointer.into(),
            ],
            Some(i32_type.into()),
        );
        let sql = self.emit_db_read_sql(&args[0], &row_type, "db.one.sql")?;
        let db_path = self.const_string_abi(&path, "db.path").into_struct_value();
        let status = self
            .builder
            .build_call(
                query,
                &[
                    db_path.into(),
                    sql.into(),
                    encoded.into(),
                    output_slot.into(),
                    error_slot.into(),
                ],
                "db.one.status",
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: db.getOne returned no status")?
            .into_int_value();
        self.emit_string_release(encoded)?;

        let function = self
            .builder
            .get_insert_block()
            .and_then(inkwell::basic_block::BasicBlock::get_parent)
            .ok_or("internal: db.getOne outside a function")?;
        let query_ok = self.context.append_basic_block(function, "db.one.query.ok");
        let query_err = self
            .context
            .append_basic_block(function, "db.one.query.err");
        let merge = self.context.append_basic_block(function, "db.one.merge");
        let success_status = self
            .builder
            .build_int_compare(
                inkwell::IntPredicate::EQ,
                status,
                i32_type.const_int(1, false),
                "db.one.query.succeeded",
            )
            .map_err(|error| error.to_string())?;
        self.builder
            .build_conditional_branch(success_status, query_ok, query_err)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(query_err);
        let error = self
            .builder
            .build_load(
                self.llvm_type(&error_type),
                error_slot,
                "db.one.query.error",
            )
            .map_err(|error| error.to_string())?;
        self.store_union_variant(&variants, result_slot, 1, error)?;
        self.builder
            .build_unconditional_branch(merge)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(query_ok);
        let output = self
            .builder
            .build_load(self.string_abi_type(), output_slot, "db.one.json")
            .map_err(|error| error.to_string())?
            .into_struct_value();
        let is_null = self
            .builder
            .build_call(
                self.declare_libc_fn(
                    "tyrus_json_is_null_literal",
                    &[self.string_abi_type()],
                    Some(i32_type.into()),
                ),
                &[output.into()],
                "db.one.absent",
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: JSON null check returned no value")?
            .into_int_value();
        let absent = self.context.append_basic_block(function, "db.one.absent");
        let present = self.context.append_basic_block(function, "db.one.present");
        let absent_result = self
            .context
            .append_basic_block(function, "db.one.absent.result");
        self.builder
            .build_conditional_branch(
                self.builder
                    .build_int_compare(
                        inkwell::IntPredicate::NE,
                        is_null,
                        i32_type.const_zero(),
                        "db.one.is_absent",
                    )
                    .map_err(|error| error.to_string())?,
                absent,
                present,
            )
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(absent);
        self.emit_string_release(output)?;
        self.store_union_variant(&variants, result_slot, 0, pointer.const_null().into())?;
        self.builder
            .build_unconditional_branch(absent_result)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(absent_result);
        self.builder
            .build_unconditional_branch(merge)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(present);
        let decoded = self.emit_automatic_json_decode_value(type_name, output)?;
        self.emit_string_release(output)?;
        let decode_variants = vec![row_type.clone(), Type::Named("JsonError".to_string())];
        let decoded_slot =
            self.entry_alloca(self.union_llvm_type(&decode_variants), "db.one.decoded")?;
        self.builder
            .build_store(decoded_slot, decoded)
            .map_err(|error| error.to_string())?;
        let tag = self.load_union_tag(&decode_variants, decoded_slot)?;
        let decoded_ok = self
            .builder
            .build_int_compare(
                inkwell::IntPredicate::EQ,
                tag,
                self.context.i8_type().const_zero(),
                "db.one.decoded.ok",
            )
            .map_err(|error| error.to_string())?;
        let decode_success = self
            .context
            .append_basic_block(function, "db.one.decode.ok");
        let decode_error = self
            .context
            .append_basic_block(function, "db.one.decode.error");
        self.builder
            .build_conditional_branch(decoded_ok, decode_success, decode_error)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(decode_error);
        let json_error = self.load_union_payload(
            &decode_variants,
            decoded_slot,
            &Type::Named("JsonError".to_string()),
            "db.one.json.error",
        )?;
        self.emit_owned_native_value_free(json_error, &Type::Named("JsonError".to_string()));
        let error = self.emit_db_error_value(
            &error_type,
            "ERR_DB_DECODE_FAILED",
            "database row does not match the requested model interface",
        )?;
        self.store_union_variant(&variants, result_slot, 1, error)?;
        self.builder
            .build_unconditional_branch(merge)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(decode_success);
        let row =
            self.load_union_payload(&decode_variants, decoded_slot, &row_type, "db.one.row")?;
        let size = self
            .llvm_type(&row_type)
            .size_of()
            .ok_or("internal: model interface has no size")?;
        let row_slot = self
            .builder
            .build_call(
                self.declare_libc_fn("malloc", &[self.usize_type().into()], Some(pointer.into())),
                &[size.into()],
                "db.one.row.allocate",
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: model row allocation returned no pointer")?
            .into_pointer_value();
        self.builder
            .build_store(row_slot, row)
            .map_err(|error| error.to_string())?;
        self.store_union_variant(&variants, result_slot, 0, row_slot.into())?;
        self.builder
            .build_unconditional_branch(merge)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(merge);
        let result = self
            .builder
            .build_load(
                self.union_llvm_type(&variants),
                result_slot,
                "db.one.result.value",
            )
            .map_err(|error| error.to_string())?;
        self.record_owned_native_result(result, result_type);
        Ok(result)
    }

    fn emit_db_count(&mut self, args: &[Expr]) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 2 {
            return Err("internal: checked model `count` call has invalid arguments".to_string());
        }
        let path = self
            .database_path
            .as_ref()
            .ok_or("database.path must be configured before calling `Model.count`")?
            .clone();
        let ExprKind::ArrayLit(parameters) = args[1].kind() else {
            return Err("internal: checked model `count` parameters are not an array".to_string());
        };
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let i32_type = self.context.i32_type();
        let builder = self
            .builder
            .build_call(
                self.declare_libc_fn("tyrus_json_array_builder_new", &[], Some(pointer.into())),
                &[],
                "db.count.params.builder",
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: db count parameter builder returned no handle")?
            .into_pointer_value();
        for parameter in parameters {
            let ty = self
                .expr_type_hint(parameter)
                .ok_or("internal: missing count filter parameter type")?;
            let value = self.emit_expr(parameter)?;
            if let Type::Optional(inner) = &ty {
                self.emit_db_optional_parameter(builder, value.into_pointer_value(), inner)?;
            } else {
                self.emit_automatic_json_array_add(builder, value, &ty)?;
            }
        }
        let encoded = self
            .builder
            .build_call(
                self.declare_libc_fn(
                    "tyrus_json_array_builder_finish",
                    &[pointer.into()],
                    Some(self.string_abi_type()),
                ),
                &[builder.into()],
                "db.count.params.encoded",
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: count parameter encoder returned no text")?
            .into_struct_value();
        self.builder
            .build_call(
                self.declare_libc_fn("tyrus_json_array_builder_free", &[pointer.into()], None),
                &[builder.into()],
                "db.count.params.builder.free",
            )
            .map_err(|error| error.to_string())?;

        let error_type = Type::Named("DbError".to_string());
        let result_type = Type::Result {
            success: Box::new(Type::U64),
            error: Box::new(error_type.clone()),
        };
        let variants = vec![Type::U64, error_type.clone()];
        let result_slot = self.entry_alloca(self.union_llvm_type(&variants), "db.count.result")?;
        let output_slot = self.entry_alloca(self.context.i64_type(), "db.count.output")?;
        let error_slot = self.entry_alloca(self.llvm_type(&error_type), "db.count.error")?;
        let query = self.declare_libc_fn(
            "tyrus_db_count",
            &[
                self.string_abi_type(),
                self.string_abi_type(),
                self.string_abi_type(),
                pointer.into(),
                pointer.into(),
            ],
            Some(i32_type.into()),
        );
        let sql = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
        let db_path = self.const_string_abi(&path, "db.path").into_struct_value();
        let status = self
            .builder
            .build_call(
                query,
                &[
                    db_path.into(),
                    sql.into(),
                    encoded.into(),
                    output_slot.into(),
                    error_slot.into(),
                ],
                "db.count.status",
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: db count returned no status")?
            .into_int_value();
        self.emit_string_release(encoded)?;
        let function = self
            .builder
            .get_insert_block()
            .and_then(inkwell::basic_block::BasicBlock::get_parent)
            .ok_or("internal: db count outside a function")?;
        let success = self
            .context
            .append_basic_block(function, "db.count.success");
        let failure = self
            .context
            .append_basic_block(function, "db.count.failure");
        let merge = self.context.append_basic_block(function, "db.count.merge");
        let succeeded = self
            .builder
            .build_int_compare(
                inkwell::IntPredicate::EQ,
                status,
                i32_type.const_int(1, false),
                "db.count.succeeded",
            )
            .map_err(|error| error.to_string())?;
        self.builder
            .build_conditional_branch(succeeded, success, failure)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(success);
        let value = self
            .builder
            .build_load(self.context.i64_type(), output_slot, "db.count.value")
            .map_err(|error| error.to_string())?;
        self.store_union_variant(&variants, result_slot, 0, value)?;
        self.builder
            .build_unconditional_branch(merge)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(failure);
        let error = self
            .builder
            .build_load(self.llvm_type(&error_type), error_slot, "db.count.db_error")
            .map_err(|error| error.to_string())?;
        self.store_union_variant(&variants, result_slot, 1, error)?;
        self.builder
            .build_unconditional_branch(merge)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(merge);
        let value = self
            .builder
            .build_load(
                self.union_llvm_type(&variants),
                result_slot,
                "db.count.result.value",
            )
            .map_err(|error| error.to_string())?;
        self.record_owned_native_result(value, result_type);
        Ok(value)
    }

    pub(crate) fn emit_db_call(
        &mut self,
        callee: &str,
        type_args: &[Type],
        args: &[Expr],
    ) -> Result<Option<BasicValueEnum<'ctx>>, String> {
        if callee == tyrus_core::db::COUNT_TARGET {
            if type_args.len() != 1 {
                return Err(
                    "internal: checked model `count` call has invalid type arguments".to_string(),
                );
            }
            let Type::Named(model_name) = &type_args[0] else {
                return Err("internal: checked model `count` type is invalid".to_string());
            };
            let model = self
                .db_models
                .get(model_name)
                .ok_or("internal: checked model `count` metadata is unavailable")?;
            let query = tyrus_core::db::count_query(model, &args[0])
                .map_err(|_| "internal: checked model `count` filter is invalid")?;
            let sql = Expr::synthetic(ExprKind::StrLit(query.sql));
            let parameters = Expr::synthetic(ExprKind::ArrayLit(query.parameters));
            return self.emit_db_count(&[sql, parameters]).map(Some);
        }
        if callee == tyrus_core::db::FIND_ONE_TARGET {
            if args.len() != 1 || type_args.len() != 1 {
                return Err(
                    "internal: checked model `findOne` call has invalid arguments".to_string(),
                );
            }
            let Type::Named(model_name) = &type_args[0] else {
                return Err("internal: checked model `findOne` type is invalid".to_string());
            };
            let model = self
                .db_models
                .get(model_name)
                .ok_or("internal: checked model `findOne` metadata is unavailable")?;
            let query = tyrus_core::db::find_one_query(model, &args[0])
                .map_err(|_| "internal: checked model `findOne` filter is invalid")?;
            let sql = Expr::synthetic(ExprKind::StrLit(query.sql));
            let parameters = Expr::synthetic(ExprKind::ArrayLit(query.parameters));
            return self
                .emit_db_get_one(type_args, &[sql, parameters])
                .map(Some);
        }
        if let Some(operation) = tyrus_core::db::model_method_name(callee) {
            if type_args.len() != 1 {
                return Err(format!(
                    "internal: checked model `{operation}` call has invalid type arguments"
                ));
            }
            let Type::Named(model_name) = &type_args[0] else {
                return Err(format!(
                    "internal: checked model `{operation}` type is invalid"
                ));
            };
            let model = self
                .db_models
                .get(model_name)
                .ok_or("internal: checked model mutation metadata is unavailable")?;
            let query = tyrus_core::db::mutation_query(operation, model, args)
                .map_err(|_| "internal: checked model mutation arguments are invalid")?;
            let synthetic_args = [
                Expr::synthetic(ExprKind::StrLit(query.sql)),
                Expr::synthetic(ExprKind::ArrayLit(query.parameters)),
            ];
            return self.emit_db_call(tyrus_core::db::QUERY_TARGET, &[], &synthetic_args);
        }
        if callee == tyrus_core::db::FIND_MANY_TARGET {
            if args.len() != 1 || type_args.len() != 1 {
                return Err(
                    "internal: checked model `findMany` call has invalid arguments".to_string(),
                );
            }
            let Type::Named(type_name) = &type_args[0] else {
                return Err(
                    "internal: checked model `findMany` type is not a model interface".to_string(),
                );
            };
            let model = self
                .db_models
                .get(type_name)
                .ok_or("internal: checked model `findMany` metadata is unavailable")?;
            let query = tyrus_core::db::find_many_query(model, &args[0])
                .map_err(|_| "internal: checked model `findMany` filter is invalid")?;
            let sql = Expr::synthetic(ExprKind::StrLit(query.sql));
            let parameters = Expr::synthetic(ExprKind::ArrayLit(query.parameters));
            return self
                .emit_db_get_many(type_args, &[sql, parameters])
                .map(Some);
        }
        if callee == tyrus_core::db::QUERY_TARGET
            && matches!(args.first().map(Expr::kind), Some(ExprKind::StrLit(sql)) if tyrus_core::db::tokenize_sql(sql).ok().and_then(|tokens| tokens.first().map(|token| token.text.eq_ignore_ascii_case("SELECT"))).unwrap_or(false))
        {
            return self.emit_db_get_many(type_args, args).map(Some);
        }
        if callee != tyrus_core::db::QUERY_TARGET {
            return Ok(None);
        }
        if args.len() != 2 {
            return Err("internal: checked `db.query` call has wrong arity".to_string());
        }
        let path = self
            .database_path
            .as_ref()
            .ok_or("database.path must be configured before calling `db.query`")?
            .clone();
        let ExprKind::ArrayLit(parameters) = args[1].kind() else {
            return Err(
                "internal: checked `db.query` parameters are not an array literal".to_string(),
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
        let rows_affected_slot =
            self.entry_alloca(self.context.i64_type(), "db.query.rows_affected")?;
        let last_insert_rowid_slot =
            self.entry_alloca(self.context.i64_type(), "db.query.last_insert_rowid")?;
        let error_slot = self.entry_alloca(self.llvm_type(&error_ty), "db.exec.error")?;
        let result_slot = self.entry_alloca(self.union_llvm_type(&variants), "db.exec.result")?;
        let sql = self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value();
        let path = self.const_string_abi(&path, "db.path").into_struct_value();
        let path_slot = self.entry_alloca(self.string_abi_type(), "db.query.path")?;
        let sql_slot = self.entry_alloca(self.string_abi_type(), "db.query.sql")?;
        let parameters_slot = self.entry_alloca(self.string_abi_type(), "db.query.parameters")?;
        self.builder
            .build_store(path_slot, path)
            .and_then(|_| self.builder.build_store(sql_slot, sql))
            .and_then(|_| self.builder.build_store(parameters_slot, encoded))
            .map_err(|error| error.to_string())?;
        let execute = self.declare_libc_fn(
            "tyrus_db_query_exec",
            &[
                pointer.into(),
                pointer.into(),
                pointer.into(),
                pointer.into(),
                pointer.into(),
                pointer.into(),
            ],
            Some(self.context.i32_type().into()),
        );
        let status = self
            .builder
            .build_call(
                execute,
                &[
                    path_slot.into(),
                    sql_slot.into(),
                    parameters_slot.into(),
                    rows_affected_slot.into(),
                    last_insert_rowid_slot.into(),
                    error_slot.into(),
                ],
                "db.exec.status",
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: db exec returned no status")?
            .into_int_value();
        let rows_affected = self
            .builder
            .build_load(
                self.context.i64_type(),
                rows_affected_slot,
                "db.query.rows_affected.value",
            )
            .map_err(|error| error.to_string())?;
        let last_insert_rowid = self
            .builder
            .build_load(
                self.context.i64_type(),
                last_insert_rowid_slot,
                "db.query.last_insert_rowid.value",
            )
            .map_err(|error| error.to_string())?;
        let error_value = self
            .builder
            .build_load(self.llvm_type(&error_ty), error_slot, "db.exec.error.value")
            .map_err(|error| error.to_string())?;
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
        let rows_affected_index = self
            .struct_field_index(&success_ty, "rowsAffected")
            .ok_or("internal: `ExecResult` has no `rowsAffected` field")?;
        let last_insert_rowid_index = self
            .struct_field_index(&success_ty, "lastInsertRowId")
            .ok_or("internal: `ExecResult` has no `lastInsertRowId` field")?;
        let value = self
            .builder
            .build_insert_value(
                self.llvm_type(&success_ty).into_struct_type().const_zero(),
                rows_affected,
                rows_affected_index,
                "db.query.result.rows_affected",
            )
            .map_err(|error| error.to_string())?
            .into_struct_value();
        let value = self
            .builder
            .build_insert_value(
                value,
                last_insert_rowid,
                last_insert_rowid_index,
                "db.query.result.last_insert_rowid",
            )
            .map_err(|error| error.to_string())?;
        self.store_union_variant(&variants, result_slot, 0, value.into_struct_value().into())?;
        self.builder
            .build_unconditional_branch(merge)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(failure);
        self.store_union_variant(&variants, result_slot, 1, error_value)?;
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
        Ok(Some(result))
    }
}
