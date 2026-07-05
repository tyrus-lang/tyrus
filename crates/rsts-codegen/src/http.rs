//! Native HTTP router and server emission.

use super::*;

#[derive(Debug, Clone)]
struct HttpSchemaHandler {
    request: String,
    response: String,
}

impl<'ctx> Codegen<'ctx> {
    pub(super) fn emit_http_router_new(
        &mut self,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if !args.is_empty() {
            return Err("error: `createRouter` does not accept arguments".to_string());
        }
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let function = self.declare_libc_fn("rsts_http_router_new", &[], Some(pointer.into()));
        Ok(self
            .builder
            .build_call(function, &[], "http_router")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap())
    }

    pub(super) fn emit_http_router_method(
        &mut self,
        object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let i32_type = self.context.i32_type();
        let router = self.emit_expr(object)?.into_pointer_value();
        if method == "cors" {
            let options_type = Type::Named("CorsOptions".to_string());
            let options = self.emit_expr_as(&args[0], &options_type)?;
            let options_slot = self
                .builder
                .build_alloca(self.llvm_type(&options_type), "cors_options")
                .unwrap();
            self.builder.build_store(options_slot, options).unwrap();
            let function = self.declare_libc_fn(
                "rsts_http_router_cors",
                &[pointer.into(), pointer.into()],
                Some(i32_type.into()),
            );
            return Ok(self
                .builder
                .build_call(function, &[router.into(), options_slot.into()], "http_cors")
                .unwrap()
                .try_as_basic_value()
                .basic()
                .unwrap());
        }
        if method == "listen" {
            let port = self.emit_expr_as(&args[0], &Type::I32)?.into_int_value();
            let function = self.declare_libc_fn(
                "rsts_http_router_listen",
                &[pointer.into(), i32_type.into()],
                Some(i32_type.into()),
            );
            return Ok(self
                .builder
                .build_call(function, &[router.into(), port.into()], "http_listen")
                .unwrap()
                .try_as_basic_value()
                .basic()
                .unwrap());
        }

        let (path, handler_index, symbol) = match method {
            "get" | "post" | "put" | "patch" | "delete" | "head" | "options" | "connect"
            | "trace" | "all" => (
                Some(self.emit_expr(&args[0])?.into_pointer_value()),
                1,
                format!("rsts_http_router_{method}"),
            ),
            "fallback" => (None, 0, "rsts_http_router_fallback".to_string()),
            _ => return Err(format!("error: unsupported HttpRouter method `{method}`")),
        };
        let handler_name = self.http_route_handler_name(method, &args[handler_index])?;
        let callback = self.emit_http_callback_wrapper(handler_name)?;
        let params = if path.is_some() {
            vec![pointer.into(), pointer.into(), pointer.into()]
        } else {
            vec![pointer.into(), pointer.into()]
        };
        let function = self.declare_libc_fn(&symbol, &params, Some(i32_type.into()));
        let mut values: Vec<BasicMetadataValueEnum<'ctx>> = vec![router.into()];
        if let Some(path) = path {
            values.push(path.into());
        }
        values.push(callback.as_global_value().as_pointer_value().into());
        Ok(self
            .builder
            .build_call(function, &values, "http_route")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap())
    }

    fn http_route_handler_name<'a>(
        &self,
        method: &str,
        options: &'a Expr,
    ) -> Result<&'a str, String> {
        let Expr::ObjectLit(fields) = options else {
            return Err(format!(
                "error: `{method}` route options must be an object literal"
            ));
        };
        let Some((_, handler)) = fields.iter().find(|(field, _)| field == "handler") else {
            return Err(format!(
                "error: `{method}` route options must include a `handler` field"
            ));
        };
        let Expr::Ident(handler_name) = handler else {
            return Err(format!(
                "error: `{method}` route handler must be a function identifier"
            ));
        };
        Ok(handler_name)
    }

    pub(super) fn emit_http_callback_wrapper(
        &mut self,
        handler_name: &str,
    ) -> Result<FunctionValue<'ctx>, String> {
        let wrapper_name = format!("__rsts_http_callback_{handler_name}");
        if let Some(wrapper) = self.module.get_function(&wrapper_name) {
            return Ok(wrapper);
        }
        let handler = self
            .fns
            .get(handler_name)
            .copied()
            .ok_or_else(|| format!("error: HTTP handler `{handler_name}` was not found"))?;
        let schema = self.http_schema_handler(handler_name)?;
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let function_type = self
            .context
            .void_type()
            .fn_type(&[pointer.into(), pointer.into()], false);
        let wrapper = self.module.add_function(&wrapper_name, function_type, None);
        let previous_block = self.builder.get_insert_block();
        let entry = self.context.append_basic_block(wrapper, "entry");
        self.builder.position_at_end(entry);
        let request_pointer = wrapper.get_nth_param(0).unwrap().into_pointer_value();
        let response_pointer = wrapper.get_nth_param(1).unwrap().into_pointer_value();
        let raw_request_type = self.llvm_type(&Type::Named("HttpRequest".to_string()));
        let raw_request = self
            .builder
            .build_load(raw_request_type, request_pointer, "request")
            .unwrap();
        let request = if schema.request == "HttpRequest" {
            raw_request
        } else {
            let raw_request = raw_request.into_struct_value();
            let body = self
                .builder
                .build_extract_value(raw_request, 2, "http.request.body")
                .map_err(|error| error.to_string())?
                .into_pointer_value();
            let request =
                self.emit_http_schema_request_from_json(&schema.request, body, response_pointer)?;
            let validator =
                self.ensure_named_object_validation_predicate_function(&schema.request)?;
            let valid = self
                .builder
                .build_call(validator, &[request.into()], "http.request.valid")
                .map_err(|error| error.to_string())?
                .try_as_basic_value()
                .basic()
                .ok_or_else(|| {
                    "internal: HTTP request validator did not return a value".to_string()
                })?
                .into_int_value();
            self.emit_http_validation_response_if_invalid(
                valid,
                response_pointer,
                400,
                "Invalid request body",
            );
            request.into()
        };
        let response = self
            .builder
            .build_call(handler, &[request.into()], "response")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .ok_or_else(|| "error: HTTP handler must return HttpResponse".to_string())?;
        let response = if schema.response == "HttpResponse" {
            response
        } else {
            let response = response.into_struct_value();
            let validator =
                self.ensure_named_object_validation_predicate_function(&schema.response)?;
            let valid = self
                .builder
                .build_call(validator, &[response.into()], "http.response.valid")
                .map_err(|error| error.to_string())?
                .try_as_basic_value()
                .basic()
                .ok_or_else(|| {
                    "internal: HTTP response validator did not return a value".to_string()
                })?
                .into_int_value();
            self.emit_http_validation_response_if_invalid(
                valid,
                response_pointer,
                500,
                "Invalid response body",
            );
            let body = self.emit_http_schema_response_json(&schema.response, response)?;
            let http_response_type = self
                .llvm_type(&Type::Named("HttpResponse".to_string()))
                .into_struct_type();
            let mut http_response = http_response_type.get_undef();
            http_response = self
                .builder
                .build_insert_value(
                    http_response,
                    self.context.i32_type().const_int(200, false),
                    0,
                    "http.response.status",
                )
                .map_err(|error| error.to_string())?
                .into_struct_value();
            self.builder
                .build_insert_value(http_response, body, 1, "http.response.body")
                .map_err(|error| error.to_string())?
                .into_struct_value()
                .into()
        };
        self.builder
            .build_store(response_pointer, response)
            .unwrap();
        self.builder.build_return(None).unwrap();
        if let Some(block) = previous_block {
            self.builder.position_at_end(block);
        }
        Ok(wrapper)
    }

    fn http_schema_handler(&self, handler_name: &str) -> Result<HttpSchemaHandler, String> {
        let (params, ret) = self
            .fn_signatures
            .get(handler_name)
            .ok_or_else(|| format!("error: HTTP handler `{handler_name}` was not found"))?;
        let [Type::Ref(request)] = params.as_slice() else {
            return Err(
                "error: HTTP handler must accept exactly one borrowed request parameter"
                    .to_string(),
            );
        };
        let Type::Named(request) = transparent_codegen_type(request.as_ref()) else {
            return Err("error: HTTP handler request schema must be a named interface".to_string());
        };
        let Type::Named(response) = transparent_codegen_type(ret) else {
            return Err(
                "error: HTTP handler response schema must be a named interface".to_string(),
            );
        };
        Ok(HttpSchemaHandler {
            request: request.to_string(),
            response: response.to_string(),
        })
    }

    fn emit_http_validation_response_if_invalid(
        &self,
        valid: IntValue<'ctx>,
        response_pointer: PointerValue<'ctx>,
        status: i32,
        message: &str,
    ) {
        let current_function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .expect("HTTP validation response emitted outside function");
        let invalid_bb = self
            .context
            .append_basic_block(current_function, "http.validation.invalid");
        let ok_bb = self
            .context
            .append_basic_block(current_function, "http.validation.ok");
        self.builder
            .build_conditional_branch(valid, ok_bb, invalid_bb)
            .unwrap();
        self.builder.position_at_end(invalid_bb);
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let function = self.declare_libc_fn(
            "rsts_http_set_validation_error",
            &[
                pointer.into(),
                self.context.i32_type().into(),
                pointer.into(),
            ],
            None,
        );
        let message = self
            .builder
            .build_global_string_ptr(message, "http.validation.message")
            .unwrap();
        self.builder
            .build_call(
                function,
                &[
                    response_pointer.into(),
                    self.context
                        .i32_type()
                        .const_int(status as u64, false)
                        .into(),
                    message.as_pointer_value().into(),
                ],
                "http.validation.error",
            )
            .unwrap();
        self.builder.build_return(None).unwrap();
        self.builder.position_at_end(ok_bb);
    }

    fn emit_http_schema_request_from_json(
        &mut self,
        name: &str,
        body: PointerValue<'ctx>,
        response_pointer: PointerValue<'ctx>,
    ) -> Result<StructValue<'ctx>, String> {
        let fields = self
            .interfaces
            .get(name)
            .cloned()
            .ok_or_else(|| format!("error: unknown HTTP request schema `{name}`"))?;
        let schema_type = Type::Named(name.to_string());
        let mut result = self.llvm_type(&schema_type).into_struct_type().get_undef();
        for (index, field) in fields.iter().enumerate() {
            let storage_type = field_storage_type(field);
            let value = self.emit_http_json_field(
                body,
                response_pointer,
                &field.name,
                &storage_type,
                field.optional,
            )?;
            result = self
                .builder
                .build_insert_value(result, value, index as u32, &field.name)
                .map_err(|error| error.to_string())?
                .into_struct_value();
        }
        Ok(result)
    }

    fn emit_http_json_field(
        &mut self,
        body: PointerValue<'ctx>,
        response_pointer: PointerValue<'ctx>,
        field: &str,
        ty: &Type,
        optional: bool,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if matches!(transparent_codegen_type(ty), Type::Optional(_)) || optional {
            return Err(format!(
                "error: HTTP request schema field `{field}` cannot be optional yet"
            ));
        }

        let llvm_type = self.llvm_type(ty);
        let out = self
            .builder
            .build_alloca(llvm_type, "http.json.out")
            .unwrap();
        let key = self
            .builder
            .build_global_string_ptr(field, "http.json.key")
            .unwrap()
            .as_pointer_value();
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let i32_type = self.context.i32_type();
        let runtime = match transparent_codegen_type(ty) {
            Type::Str => "rsts_json_get_string",
            Type::Bool => "rsts_json_get_bool",
            Type::F32 | Type::F64 => "rsts_json_get_f64",
            Type::I32 | Type::I64 | Type::Isize => "rsts_json_get_i64",
            Type::U32 | Type::U64 | Type::Usize => "rsts_json_get_u64",
            other => {
                return Err(format!(
                    "error: HTTP JSON schema field `{field}` uses unsupported type `{other}`"
                ));
            }
        };
        let uses_direct_out = matches!(
            transparent_codegen_type(ty),
            Type::Str | Type::Bool | Type::F64 | Type::I64 | Type::U64
        );
        let raw_out = if uses_direct_out {
            out
        } else {
            let raw_ty: BasicTypeEnum<'ctx> = match transparent_codegen_type(ty) {
                Type::F32 => self.context.f64_type().into(),
                Type::I32 | Type::Isize => self.context.i64_type().into(),
                Type::U32 | Type::Usize => self.context.i64_type().into(),
                _ => llvm_type,
            };
            self.builder.build_alloca(raw_ty, "http.json.raw").unwrap()
        };
        let function = self.declare_libc_fn(
            runtime,
            &[pointer.into(), pointer.into(), pointer.into()],
            Some(i32_type.into()),
        );
        let status = self
            .builder
            .build_call(
                function,
                &[body.into(), key.into(), raw_out.into()],
                "http.json.status",
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();
        self.emit_http_json_status_check(status, response_pointer);
        if !uses_direct_out {
            let raw_value = self
                .builder
                .build_load(
                    match transparent_codegen_type(ty) {
                        Type::F32 => self.context.f64_type().into(),
                        Type::I32 | Type::Isize | Type::U32 | Type::Usize => {
                            self.context.i64_type().into()
                        }
                        _ => llvm_type,
                    },
                    raw_out,
                    "http.json.raw.value",
                )
                .map_err(|error| error.to_string())?;
            match transparent_codegen_type(ty) {
                Type::I32 => {
                    let raw = raw_value.into_int_value();
                    let min = self.context.i64_type().const_int(i32::MIN as u64, true);
                    let max = self.context.i64_type().const_int(i32::MAX as u64, true);
                    let below = self
                        .builder
                        .build_int_compare(IntPredicate::SLT, raw, min, "http.json.i32.min")
                        .unwrap();
                    let above = self
                        .builder
                        .build_int_compare(IntPredicate::SGT, raw, max, "http.json.i32.max")
                        .unwrap();
                    let invalid = self
                        .builder
                        .build_or(below, above, "http.json.i32.range")
                        .unwrap();
                    let valid = self
                        .builder
                        .build_not(invalid, "http.json.i32.valid")
                        .unwrap();
                    self.emit_http_validation_response_if_invalid(
                        valid,
                        response_pointer,
                        400,
                        "Invalid request body",
                    );
                }
                Type::U32 => {
                    let raw = raw_value.into_int_value();
                    let max = self.context.i64_type().const_int(u32::MAX as u64, false);
                    let invalid = self
                        .builder
                        .build_int_compare(IntPredicate::UGT, raw, max, "http.json.u32.range")
                        .unwrap();
                    let valid = self
                        .builder
                        .build_not(invalid, "http.json.u32.valid")
                        .unwrap();
                    self.emit_http_validation_response_if_invalid(
                        valid,
                        response_pointer,
                        400,
                        "Invalid request body",
                    );
                }
                _ => {}
            }
            let converted = match transparent_codegen_type(ty) {
                Type::F32 => self
                    .builder
                    .build_float_cast(
                        raw_value.into_float_value(),
                        self.context.f32_type(),
                        "http.json.f32",
                    )
                    .map_err(|error| error.to_string())?
                    .into(),
                Type::I32 | Type::U32 => self
                    .builder
                    .build_int_truncate(
                        raw_value.into_int_value(),
                        self.context.i32_type(),
                        "http.json.i32",
                    )
                    .map_err(|error| error.to_string())?
                    .into(),
                Type::Isize | Type::Usize => raw_value,
                _ => raw_value,
            };
            self.builder
                .build_store(out, converted)
                .map_err(|error| error.to_string())?;
        }
        self.builder
            .build_load(llvm_type, out, "http.json.value")
            .map_err(|error| error.to_string())
    }

    fn emit_http_json_status_check(
        &self,
        status: IntValue<'ctx>,
        response_pointer: PointerValue<'ctx>,
    ) {
        let current_function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .expect("HTTP JSON status check emitted outside function");
        let ok_bb = self
            .context
            .append_basic_block(current_function, "http.json.ok");
        let invalid_bb = self
            .context
            .append_basic_block(current_function, "http.json.invalid");
        let i32_type = self.context.i32_type();
        let ok = self
            .builder
            .build_int_compare(
                IntPredicate::EQ,
                status,
                i32_type.const_zero(),
                "http.json.is_ok",
            )
            .unwrap();
        self.builder
            .build_conditional_branch(ok, ok_bb, invalid_bb)
            .unwrap();
        self.builder.position_at_end(invalid_bb);
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let function = self.declare_libc_fn(
            "rsts_http_set_validation_error",
            &[
                pointer.into(),
                self.context.i32_type().into(),
                pointer.into(),
            ],
            None,
        );
        let message = self
            .builder
            .build_global_string_ptr("Invalid request body", "http.json.invalid.message")
            .unwrap();
        self.builder
            .build_call(
                function,
                &[
                    response_pointer.into(),
                    self.context.i32_type().const_int(400, false).into(),
                    message.as_pointer_value().into(),
                ],
                "http.json.invalid.response",
            )
            .unwrap();
        self.builder.build_return(None).unwrap();
        self.builder.position_at_end(ok_bb);
    }

    fn emit_http_schema_response_json(
        &mut self,
        name: &str,
        value: StructValue<'ctx>,
    ) -> Result<PointerValue<'ctx>, String> {
        let fields = self
            .interfaces
            .get(name)
            .cloned()
            .ok_or_else(|| format!("error: unknown HTTP response schema `{name}`"))?;
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let i32_type = self.context.i32_type();
        let builder_new = self.declare_libc_fn("rsts_json_builder_new", &[], Some(pointer.into()));
        let builder = self
            .builder
            .build_call(builder_new, &[], "http.json.builder")
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        for (index, field) in fields.iter().enumerate() {
            let storage_type = field_storage_type(field);
            if matches!(transparent_codegen_type(&storage_type), Type::Optional(_)) {
                return Err(format!(
                    "error: HTTP response schema field `{}` cannot be optional yet",
                    field.name
                ));
            }
            let field_value = self
                .builder
                .build_extract_value(value, index as u32, &field.name)
                .map_err(|error| error.to_string())?;
            self.emit_http_json_builder_add(builder, &field.name, field_value, &storage_type)?;
        }
        let finish = self.declare_libc_fn(
            "rsts_json_builder_finish",
            &[pointer.into()],
            Some(pointer.into()),
        );
        let body = self
            .builder
            .build_call(finish, &[builder.into()], "http.json.body")
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        let free = self.declare_libc_fn("rsts_json_builder_free", &[pointer.into()], None);
        self.builder
            .build_call(free, &[builder.into()], "http.json.builder.free")
            .map_err(|error| error.to_string())?;
        let null = pointer.const_null();
        let valid_body = self
            .builder
            .build_int_compare(IntPredicate::NE, body, null, "http.json.body.valid")
            .unwrap();
        self.emit_http_validation_response_if_invalid(
            valid_body,
            self.builder
                .get_insert_block()
                .and_then(|block| block.get_parent())
                .and_then(|function| function.get_nth_param(1))
                .unwrap()
                .into_pointer_value(),
            500,
            "Invalid response body",
        );
        let _ = i32_type;
        Ok(body)
    }

    fn emit_http_json_builder_add(
        &self,
        builder: PointerValue<'ctx>,
        field: &str,
        value: BasicValueEnum<'ctx>,
        ty: &Type,
    ) -> Result<(), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let key = self
            .builder
            .build_global_string_ptr(field, "http.json.key")
            .unwrap()
            .as_pointer_value();
        let (runtime, value): (&str, BasicMetadataValueEnum<'ctx>) =
            match transparent_codegen_type(ty) {
                Type::Str => (
                    "rsts_json_builder_add_string",
                    value.into_pointer_value().into(),
                ),
                Type::Bool => ("rsts_json_builder_add_bool", value.into_int_value().into()),
                Type::F32 => {
                    let widened = self
                        .builder
                        .build_float_ext(
                            value.into_float_value(),
                            self.context.f64_type(),
                            "http.json.f64",
                        )
                        .map_err(|error| error.to_string())?;
                    ("rsts_json_builder_add_f64", widened.into())
                }
                Type::F64 => ("rsts_json_builder_add_f64", value.into_float_value().into()),
                Type::I32 | Type::Isize => {
                    let widened = self
                        .builder
                        .build_int_s_extend(
                            value.into_int_value(),
                            self.context.i64_type(),
                            "http.json.i64",
                        )
                        .map_err(|error| error.to_string())?;
                    ("rsts_json_builder_add_i64", widened.into())
                }
                Type::I64 => ("rsts_json_builder_add_i64", value.into_int_value().into()),
                Type::U32 | Type::Usize => {
                    let widened = self
                        .builder
                        .build_int_z_extend(
                            value.into_int_value(),
                            self.context.i64_type(),
                            "http.json.u64",
                        )
                        .map_err(|error| error.to_string())?;
                    ("rsts_json_builder_add_u64", widened.into())
                }
                Type::U64 => ("rsts_json_builder_add_u64", value.into_int_value().into()),
                other => {
                    return Err(format!(
                    "error: HTTP response schema field `{field}` uses unsupported type `{other}`"
                ));
                }
            };
        let i32_type = self.context.i32_type();
        let value_type = match transparent_codegen_type(ty) {
            Type::Str => pointer.into(),
            Type::Bool => self.context.bool_type().into(),
            Type::F32 | Type::F64 => self.context.f64_type().into(),
            Type::I32 | Type::I64 | Type::Isize | Type::U32 | Type::U64 | Type::Usize => {
                self.context.i64_type().into()
            }
            _ => unreachable!(),
        };
        let function = self.declare_libc_fn(
            runtime,
            &[pointer.into(), pointer.into(), value_type],
            Some(i32_type.into()),
        );
        self.builder
            .build_call(
                function,
                &[builder.into(), key.into(), value],
                "http.json.add",
            )
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    pub(super) fn emit_http_serve(
        &mut self,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 2 {
            return Err(format!(
                "error: `http.serve` expects 2 arguments (port, handler), found {}",
                args.len()
            ));
        }
        let Expr::Ident(handler_name) = &args[1] else {
            return Err("error: `http.serve` handler must be a function identifier".to_string());
        };
        let current_function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: HTTP server outside function")?;
        let i8_type = self.context.i8_type();
        let i16_type = self.context.i16_type();
        let i32_type = self.context.i32_type();
        let i64_type = self.context.i64_type();
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());

        let socket_fn = self.declare_libc_fn(
            "socket",
            &[i32_type.into(), i32_type.into(), i32_type.into()],
            Some(i32_type.into()),
        );
        let socket_fd = self
            .builder
            .build_call(
                socket_fn,
                &[
                    i32_type.const_int(2, false).into(),
                    i32_type.const_int(1, false).into(),
                    i32_type.const_zero().into(),
                ],
                "server_socket",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();
        self.emit_abort_if_negative(socket_fd, "socket", "http.socket")?;

        let reuse = self
            .builder
            .build_alloca(i32_type, "reuse_address")
            .unwrap();
        self.builder
            .build_store(reuse, i32_type.const_int(1, false))
            .unwrap();
        let setsockopt = self.declare_libc_fn(
            "setsockopt",
            &[
                i32_type.into(),
                i32_type.into(),
                i32_type.into(),
                ptr_type.into(),
                i32_type.into(),
            ],
            Some(i32_type.into()),
        );
        self.builder
            .build_call(
                setsockopt,
                &[
                    socket_fd.into(),
                    i32_type.const_int(1, false).into(),
                    i32_type.const_int(2, false).into(),
                    reuse.into(),
                    i32_type.const_int(4, false).into(),
                ],
                "",
            )
            .unwrap();

        let address_type = self.context.struct_type(
            &[
                i16_type.into(),
                i16_type.into(),
                i32_type.into(),
                i8_type.array_type(8).into(),
            ],
            false,
        );
        let address = self.builder.build_alloca(address_type, "address").unwrap();
        let family = self
            .builder
            .build_struct_gep(address_type, address, 0, "address.family")
            .unwrap();
        self.builder
            .build_store(family, i16_type.const_int(2, false))
            .unwrap();
        let port_value = self.emit_expr_as(&args[0], &Type::I32)?.into_int_value();
        let port_i16 = self
            .builder
            .build_int_truncate(port_value, i16_type, "port.i16")
            .unwrap();
        let htons = self.declare_libc_fn("htons", &[i16_type.into()], Some(i16_type.into()));
        let network_port = self
            .builder
            .build_call(htons, &[port_i16.into()], "network_port")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap();
        let port = self
            .builder
            .build_struct_gep(address_type, address, 1, "address.port")
            .unwrap();
        self.builder.build_store(port, network_port).unwrap();
        let host = self
            .builder
            .build_struct_gep(address_type, address, 2, "address.host")
            .unwrap();
        self.builder
            .build_store(host, i32_type.const_zero())
            .unwrap();
        let padding = self
            .builder
            .build_struct_gep(address_type, address, 3, "address.padding")
            .unwrap();
        self.builder
            .build_store(padding, i8_type.array_type(8).const_zero())
            .unwrap();

        let bind = self.declare_libc_fn(
            "bind",
            &[i32_type.into(), ptr_type.into(), i32_type.into()],
            Some(i32_type.into()),
        );
        let bind_result = self
            .builder
            .build_call(
                bind,
                &[
                    socket_fd.into(),
                    address.into(),
                    i32_type.const_int(16, false).into(),
                ],
                "bind_result",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();
        self.emit_http_bind_abort_if_negative(bind_result, port_value)?;

        let listen = self.declare_libc_fn(
            "listen",
            &[i32_type.into(), i32_type.into()],
            Some(i32_type.into()),
        );
        let listen_result = self
            .builder
            .build_call(
                listen,
                &[socket_fd.into(), i32_type.const_int(128, false).into()],
                "listen_result",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();
        self.emit_abort_if_negative(listen_result, "listen", "http.listen")?;

        let started_format = self
            .builder
            .build_global_string_ptr(
                "Server started at http://localhost:%d\n",
                "http_started_format",
            )
            .unwrap();
        let dprintf = self.declare_dprintf();
        self.builder
            .build_call(
                dprintf,
                &[
                    i32_type.const_int(2, false).into(),
                    started_format.as_pointer_value().into(),
                    port_value.into(),
                ],
                "",
            )
            .unwrap();
        let fflush = self.declare_libc_fn("fflush", &[ptr_type.into()], Some(i32_type.into()));
        self.builder
            .build_call(fflush, &[ptr_type.const_null().into()], "")
            .unwrap();

        let request_buffer = self
            .builder
            .build_alloca(i8_type.array_type(4096), "request_buffer")
            .unwrap();
        let accept_loop = self
            .context
            .append_basic_block(current_function, "http.accept");
        let accepted = self
            .context
            .append_basic_block(current_function, "http.accepted");
        let retry = self
            .context
            .append_basic_block(current_function, "http.retry");
        let after_server = self
            .context
            .append_basic_block(current_function, "http.after");
        self.builder
            .build_unconditional_branch(accept_loop)
            .unwrap();

        self.builder.position_at_end(accept_loop);
        let accept = self.declare_libc_fn(
            "accept",
            &[i32_type.into(), ptr_type.into(), ptr_type.into()],
            Some(i32_type.into()),
        );
        let client_fd = self
            .builder
            .build_call(
                accept,
                &[
                    socket_fd.into(),
                    ptr_type.const_null().into(),
                    ptr_type.const_null().into(),
                ],
                "client_socket",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();
        let accept_failed = self
            .builder
            .build_int_compare(
                IntPredicate::SLT,
                client_fd,
                i32_type.const_zero(),
                "accept_failed",
            )
            .unwrap();
        self.builder
            .build_conditional_branch(accept_failed, retry, accepted)
            .unwrap();

        self.builder.position_at_end(retry);
        self.builder
            .build_unconditional_branch(accept_loop)
            .unwrap();

        self.builder.position_at_end(accepted);
        let read = self.declare_libc_fn(
            "read",
            &[i32_type.into(), ptr_type.into(), i64_type.into()],
            Some(i64_type.into()),
        );
        let request_size = self
            .builder
            .build_call(
                read,
                &[
                    client_fd.into(),
                    request_buffer.into(),
                    i64_type.const_int(4095, false).into(),
                ],
                "request_size",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();
        let terminator = unsafe {
            self.builder
                .build_gep(
                    i8_type,
                    request_buffer,
                    &[request_size],
                    "request_terminator",
                )
                .unwrap()
        };
        self.builder
            .build_store(terminator, i8_type.const_zero())
            .unwrap();

        let header_separator = self
            .builder
            .build_global_string_ptr("\r\n\r\n", "header_separator")
            .unwrap();
        let strstr = self.declare_libc_fn(
            "strstr",
            &[ptr_type.into(), ptr_type.into()],
            Some(ptr_type.into()),
        );
        let header_end = self
            .builder
            .build_call(
                strstr,
                &[
                    request_buffer.into(),
                    header_separator.as_pointer_value().into(),
                ],
                "header_end",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        let empty_body = self
            .builder
            .build_global_string_ptr("", "empty_body")
            .unwrap();
        let body_start = unsafe {
            self.builder
                .build_gep(
                    i8_type,
                    header_end,
                    &[i64_type.const_int(4, false)],
                    "body_start",
                )
                .unwrap()
        };
        let has_body = self
            .builder
            .build_is_not_null(header_end, "has_header_end")
            .unwrap();
        let request_body = self
            .builder
            .build_select(
                has_body,
                body_start,
                empty_body.as_pointer_value(),
                "request_body",
            )
            .unwrap()
            .into_pointer_value();

        let strchr = self.declare_libc_fn(
            "strchr",
            &[ptr_type.into(), i32_type.into()],
            Some(ptr_type.into()),
        );
        let method = request_buffer;
        let method_end = self
            .builder
            .build_call(
                strchr,
                &[method.into(), i32_type.const_int(32, false).into()],
                "method_end",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        self.builder
            .build_store(method_end, i8_type.const_zero())
            .unwrap();
        let path = unsafe {
            self.builder
                .build_gep(
                    i8_type,
                    method_end,
                    &[i64_type.const_int(1, false)],
                    "request_path",
                )
                .unwrap()
        };
        let path_end = self
            .builder
            .build_call(
                strchr,
                &[path.into(), i32_type.const_int(32, false).into()],
                "path_end",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        self.builder
            .build_store(path_end, i8_type.const_zero())
            .unwrap();

        let request_type = Type::Named("HttpRequest".to_string());
        let request_struct_type = self.llvm_type(&request_type).into_struct_type();
        let mut request = request_struct_type.get_undef();
        for (index, value) in [method, path, request_body].into_iter().enumerate() {
            request = self
                .builder
                .build_insert_value(request, value, index as u32, "request_field")
                .unwrap()
                .into_struct_value();
        }

        let response = self.emit_http_handler_call(handler_name, request.into())?;
        let status = self
            .builder
            .build_extract_value(response, 0, "response_status")
            .unwrap()
            .into_int_value();
        let body = self
            .builder
            .build_extract_value(response, 1, "response_body")
            .unwrap()
            .into_pointer_value();
        let strlen = self.declare_libc_fn("strlen", &[ptr_type.into()], Some(i64_type.into()));
        let body_length = self
            .builder
            .build_call(strlen, &[body.into()], "body_length")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap();
        let response_format = self
            .builder
            .build_global_string_ptr(
                "HTTP/1.1 %d\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: %zu\r\nConnection: close\r\n\r\n%s",
                "http_response_format",
            )
            .unwrap();
        let dprintf = self.declare_dprintf();
        self.builder
            .build_call(
                dprintf,
                &[
                    client_fd.into(),
                    response_format.as_pointer_value().into(),
                    status.into(),
                    body_length.into(),
                    body.into(),
                ],
                "",
            )
            .unwrap();
        let close = self.declare_libc_fn("close", &[i32_type.into()], Some(i32_type.into()));
        self.builder
            .build_call(close, &[client_fd.into()], "")
            .unwrap();
        self.builder
            .build_unconditional_branch(accept_loop)
            .unwrap();

        self.builder.position_at_end(after_server);
        Ok(i32_type.const_zero().into())
    }

    pub(super) fn emit_http_handler_call(
        &self,
        handler_name: &str,
        request: BasicValueEnum<'ctx>,
    ) -> Result<inkwell::values::StructValue<'ctx>, String> {
        let call = if let Some(handler) = self.fns.get(handler_name).copied() {
            self.builder
                .build_call(handler, &[request.into()], "http_response")
                .unwrap()
        } else {
            let (slot, ty) = self
                .load_var(handler_name)
                .ok_or_else(|| format!("error: HTTP handler `{handler_name}` was not found"))?;
            let Type::Function { params, ret } = &ty else {
                return Err(format!(
                    "error: HTTP handler `{handler_name}` is not callable"
                ));
            };
            let pointer = self
                .builder
                .build_load(self.llvm_type(&ty), slot, handler_name)
                .unwrap()
                .into_pointer_value();
            self.builder
                .build_indirect_call(
                    self.llvm_fn_type(params, ret),
                    pointer,
                    &[request.into()],
                    "http_response",
                )
                .unwrap()
        };
        call.try_as_basic_value()
            .basic()
            .ok_or_else(|| "error: HTTP handler must return `HttpResponse`".to_string())
            .map(BasicValueEnum::into_struct_value)
    }

    pub(super) fn emit_abort_if_negative(
        &self,
        value: IntValue<'ctx>,
        operation: &str,
        block_name: &str,
    ) -> Result<(), String> {
        let current_function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: native operation outside function")?;
        let error_block = self
            .context
            .append_basic_block(current_function, &format!("{block_name}.error"));
        let continue_block = self
            .context
            .append_basic_block(current_function, &format!("{block_name}.ok"));
        let failed = self
            .builder
            .build_int_compare(
                IntPredicate::SLT,
                value,
                value.get_type().const_zero(),
                "native_failed",
            )
            .unwrap();
        self.builder
            .build_conditional_branch(failed, error_block, continue_block)
            .unwrap();

        self.builder.position_at_end(error_block);
        let label = self
            .builder
            .build_global_string_ptr(operation, "native_operation")
            .unwrap();
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let perror = self.declare_libc_fn("perror", &[ptr_type.into()], None);
        self.builder
            .build_call(perror, &[label.as_pointer_value().into()], "")
            .unwrap();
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

    pub(super) fn emit_http_bind_abort_if_negative(
        &self,
        bind_result: IntValue<'ctx>,
        port: IntValue<'ctx>,
    ) -> Result<(), String> {
        let current_function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: HTTP bind outside function")?;
        let error_block = self
            .context
            .append_basic_block(current_function, "http.bind.error");
        let address_in_use_block = self
            .context
            .append_basic_block(current_function, "http.bind.address_in_use");
        let other_error_block = self
            .context
            .append_basic_block(current_function, "http.bind.other_error");
        let continue_block = self
            .context
            .append_basic_block(current_function, "http.bind.ok");
        let i32_type = self.context.i32_type();
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let failed = self
            .builder
            .build_int_compare(
                IntPredicate::SLT,
                bind_result,
                i32_type.const_zero(),
                "bind_failed",
            )
            .unwrap();
        self.builder
            .build_conditional_branch(failed, error_block, continue_block)
            .unwrap();

        self.builder.position_at_end(error_block);
        let errno_location = self.declare_libc_fn("__errno_location", &[], Some(ptr_type.into()));
        let errno_pointer = self
            .builder
            .build_call(errno_location, &[], "errno_pointer")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        let errno = self
            .builder
            .build_load(i32_type, errno_pointer, "errno")
            .unwrap()
            .into_int_value();
        let address_in_use = self
            .builder
            .build_int_compare(
                IntPredicate::EQ,
                errno,
                i32_type.const_int(98, false),
                "address_in_use",
            )
            .unwrap();
        self.builder
            .build_conditional_branch(address_in_use, address_in_use_block, other_error_block)
            .unwrap();

        self.builder.position_at_end(address_in_use_block);
        let message = self
            .builder
            .build_global_string_ptr(
                "error: http://localhost:%d is already in use\n",
                "http_address_in_use",
            )
            .unwrap();
        let dprintf = self.declare_dprintf();
        self.builder
            .build_call(
                dprintf,
                &[
                    i32_type.const_int(2, false).into(),
                    message.as_pointer_value().into(),
                    port.into(),
                ],
                "",
            )
            .unwrap();
        self.emit_exit_failure();

        self.builder.position_at_end(other_error_block);
        let operation = self
            .builder
            .build_global_string_ptr("bind", "http_bind_operation")
            .unwrap();
        let perror = self.declare_libc_fn("perror", &[ptr_type.into()], None);
        self.builder
            .build_call(perror, &[operation.as_pointer_value().into()], "")
            .unwrap();
        self.emit_exit_failure();

        self.builder.position_at_end(continue_block);
        Ok(())
    }

    pub(super) fn emit_exit_failure(&self) {
        let i32_type = self.context.i32_type();
        let exit = self.declare_libc_fn("exit", &[i32_type.into()], None);
        self.builder
            .build_call(exit, &[i32_type.const_int(1, false).into()], "")
            .unwrap();
        self.builder.build_unreachable().unwrap();
    }
}
