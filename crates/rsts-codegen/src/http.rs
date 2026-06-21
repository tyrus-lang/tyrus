//! Native HTTP router and server emission.

use super::*;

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
        let Expr::Ident(handler_name) = &args[handler_index] else {
            return Err(format!(
                "error: `{method}` handler must be a function identifier"
            ));
        };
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
        let request_type = self.llvm_type(&Type::Named("HttpRequest".to_string()));
        let request = self
            .builder
            .build_load(request_type, request_pointer, "request")
            .unwrap();
        let response = self
            .builder
            .build_call(handler, &[request.into()], "response")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .ok_or_else(|| "error: HTTP handler must return HttpResponse".to_string())?;
        self.builder
            .build_store(response_pointer, response)
            .unwrap();
        self.builder.build_return(None).unwrap();
        if let Some(block) = previous_block {
            self.builder.position_at_end(block);
        }
        Ok(wrapper)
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
        let printf = self.declare_printf();
        self.builder
            .build_call(
                printf,
                &[started_format.as_pointer_value().into(), port_value.into()],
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
