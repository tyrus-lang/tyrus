//! Native HTTP router and server emission.

use super::*;
use crate::core::promise_payload_type;
use tyrus_core::ast::ExprKind;
use tyrus_core::span::Span;

#[derive(Debug, Clone)]
struct HttpRouteSchema {
    part: String,
    schema: String,
}

#[derive(Debug, Clone)]
struct HttpRouteContract {
    request_schemas: Vec<HttpRouteSchema>,
    responses: Vec<(u16, Type)>,
}

impl HttpRouteContract {
    fn request_type(&self) -> Type {
        Type::Object(
            self.request_schemas
                .iter()
                .map(|schema| Field {
                    name: schema.part.clone(),
                    ty: Type::Named(schema.schema.clone()),
                    readonly: true,
                    optional: false,
                    decorators: Vec::new(),
                    span: Span::DUMMY,
                })
                .collect(),
        )
    }

    fn reply_type(&self) -> Type {
        Type::Apply {
            name: "HttpReply".to_string(),
            args: vec![Type::Object(
                self.responses
                    .iter()
                    .map(|(status, schema)| Field {
                        name: status.to_string(),
                        ty: schema.clone(),
                        readonly: true,
                        optional: false,
                        decorators: Vec::new(),
                        span: Span::DUMMY,
                    })
                    .collect(),
            )],
        }
    }
}

enum HttpRouteHandler<'a> {
    Named(&'a str),
    Inline {
        is_async: bool,
        params: &'a [Param],
        ret_type: &'a Type,
        body: &'a [Stmt],
    },
}

struct HttpRouteOptions<'a> {
    contract: HttpRouteContract,
    handler: HttpRouteHandler<'a>,
    pre_handlers: Vec<&'a str>,
    /// Per-route body limit encoding passed to the runtime: `-1` = server
    /// default, `0` = disabled (`bodyLimit: "off"`), `> 0` = explicit byte limit.
    body_limit: i64,
    rate_limit: Option<HttpRouteRateLimit<'a>>,
}

struct HttpRouteRateLimit<'a> {
    max: &'a Expr,
    window_millis: i64,
}

/// Lowers `config.bodyLimit` (already validated by the type checker) to the i64
/// encoding the runtime expects: `-1` when absent, `0` for `"off"`, else the byte
/// count. Any unexpected shape falls back to the server default (`-1`).
fn http_route_body_limit(fields: &[(String, Expr)]) -> i64 {
    let Some((
        _,
        Expr {
            kind: ExprKind::ObjectLit(config),
            ..
        },
    )) = fields.iter().find(|(field, _)| field == "config")
    else {
        return -1;
    };
    let Some((
        _,
        Expr {
            kind: ExprKind::StrLit(text),
            ..
        },
    )) = config.iter().find(|(field, _)| field == "bodyLimit")
    else {
        return -1;
    };
    match tyrus_core::http_config::parse_body_limit(text) {
        Ok(tyrus_core::http_config::BodyLimit::Off) => 0,
        Ok(tyrus_core::http_config::BodyLimit::Bytes(bytes)) => {
            i64::try_from(bytes).unwrap_or(i64::MAX)
        }
        Err(_) => -1,
    }
}

/// Lowers the validated `config.rateLimit` object into the expression and
/// duration consumed by the runtime. The request count stays as an expression
/// so route registration accepts integer constants and computed integer values.
fn http_route_rate_limit<'a>(fields: &'a [(String, Expr)]) -> Option<HttpRouteRateLimit<'a>> {
    let (
        _,
        Expr {
            kind: ExprKind::ObjectLit(config),
            ..
        },
    ) = fields.iter().find(|(field, _)| field == "config")?
    else {
        return None;
    };
    let (
        _,
        Expr {
            kind: ExprKind::ObjectLit(rate_limit),
            ..
        },
    ) = config.iter().find(|(field, _)| field == "rateLimit")?
    else {
        return None;
    };
    let (_, max) = rate_limit.iter().find(|(field, _)| field == "max")?;
    let (
        _,
        Expr {
            kind: ExprKind::StrLit(window),
            ..
        },
    ) = rate_limit.iter().find(|(field, _)| field == "timeWindow")?
    else {
        return None;
    };
    let window_millis = tyrus_core::http_config::parse_time_window(window)
        .ok()?
        .as_millis()
        .try_into()
        .unwrap_or(i64::MAX);
    Some(HttpRouteRateLimit { max, window_millis })
}

impl<'ctx> Codegen<'ctx> {
    pub(super) fn emit_http_reply_method(
        &mut self,
        object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> Option<Result<BasicValueEnum<'ctx>, String>> {
        let object_ty = self.expr_type_hint(object)?;
        let is_reply = matches!(
            transparent_codegen_type(&object_ty),
            Type::Apply { name, .. } if name == "HttpReply"
        );
        let is_reply_status = matches!(
            transparent_codegen_type(&object_ty),
            Type::Apply { name, .. } if name == "__HttpReplyStatus"
        );
        if !is_reply && !is_reply_status {
            return None;
        }
        Some(match method {
            "setCookie" if is_reply => self.emit_http_reply_set_cookie(object, args),
            "clearCookie" if is_reply => self.emit_http_reply_clear_cookie(object, args),
            "header" if is_reply => self.emit_http_reply_header(object, args, false),
            "appendHeader" if is_reply => self.emit_http_reply_header(object, args, true),
            "removeHeader" if is_reply => self.emit_http_reply_remove_header(object, args),
            "type" if is_reply => self.emit_http_reply_type(object, args),
            "status" => self.emit_http_reply_status(object, args),
            "send" => self.emit_http_reply_send(object, args),
            _ => Err(format!("error: unsupported HttpReply method `{method}`")),
        })
    }

    fn emit_http_reply_set_cookie(
        &mut self,
        object: &Expr,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let reply = self.emit_http_reply_receiver(object)?;
        self.emit_http_reply_set_cookie_on(reply, args)?;
        Ok(reply.into())
    }

    fn emit_http_reply_set_cookie_on(
        &mut self,
        reply: PointerValue<'ctx>,
        args: &[Expr],
    ) -> Result<(), String> {
        let ([name, value] | [name, value, _]) = args else {
            return Err(format!(
                "error: `reply.setCookie` expects 2 to 3 argument(s), found {}",
                args.len()
            ));
        };
        let name = self.emit_expr_as(name, &Type::Str)?.into_struct_value();
        let value = self.emit_expr_as(value, &Type::Str)?.into_struct_value();
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let i32_type = self.context.i32_type();
        if let Some(options) = args.get(2) {
            let options_type = Type::Named("CookieOptions".to_string());
            let options = self.emit_expr_as(options, &options_type)?;
            let options_slot = self
                .builder
                .build_alloca(self.llvm_type(&options_type), "http.cookie.options")
                .map_err(|error| error.to_string())?;
            self.builder.build_store(options_slot, options).unwrap();
            let function = self.declare_libc_fn(
                "tyrus_http_reply_set_cookie_with_options",
                &[
                    pointer.into(),
                    self.string_abi_type(),
                    self.string_abi_type(),
                    pointer.into(),
                ],
                Some(i32_type.into()),
            );
            self.builder
                .build_call(
                    function,
                    &[reply.into(), name.into(), value.into(), options_slot.into()],
                    "http.reply.set_cookie_with_options",
                )
                .map_err(|error| error.to_string())?;
            return Ok(());
        }
        let function = self.declare_libc_fn(
            "tyrus_http_reply_set_cookie",
            &[
                pointer.into(),
                self.string_abi_type(),
                self.string_abi_type(),
            ],
            Some(i32_type.into()),
        );
        self.builder
            .build_call(
                function,
                &[reply.into(), name.into(), value.into()],
                "http.reply.set_cookie",
            )
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    fn emit_http_reply_clear_cookie(
        &mut self,
        object: &Expr,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let reply = self.emit_http_reply_receiver(object)?;
        self.emit_http_reply_clear_cookie_on(reply, args)?;
        Ok(reply.into())
    }

    fn emit_http_reply_clear_cookie_on(
        &mut self,
        reply: PointerValue<'ctx>,
        args: &[Expr],
    ) -> Result<(), String> {
        let [name] = args else {
            return Err(format!(
                "error: `reply.clearCookie` expects 1 argument(s), found {}",
                args.len()
            ));
        };
        let name = self.emit_expr_as(name, &Type::Str)?.into_struct_value();
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let i32_type = self.context.i32_type();
        let function = self.declare_libc_fn(
            "tyrus_http_reply_clear_cookie",
            &[pointer.into(), self.string_abi_type()],
            Some(i32_type.into()),
        );
        self.builder
            .build_call(
                function,
                &[reply.into(), name.into()],
                "http.reply.clear_cookie",
            )
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    fn emit_http_reply_header(
        &mut self,
        object: &Expr,
        args: &[Expr],
        append: bool,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let reply = self.emit_http_reply_receiver(object)?;
        self.emit_http_reply_header_on(reply, args, append)?;
        Ok(reply.into())
    }

    fn emit_http_reply_header_on(
        &mut self,
        reply: PointerValue<'ctx>,
        args: &[Expr],
        append: bool,
    ) -> Result<(), String> {
        let [name, value] = args else {
            let method = if append { "appendHeader" } else { "header" };
            return Err(format!(
                "error: `reply.{method}` expects 2 argument(s), found {}",
                args.len()
            ));
        };
        let name = self.emit_expr_as(name, &Type::Str)?.into_struct_value();
        let value = self.emit_expr_as(value, &Type::Str)?.into_struct_value();
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let i32_type = self.context.i32_type();
        let function = self.declare_libc_fn(
            if append {
                "tyrus_http_reply_append_header"
            } else {
                "tyrus_http_reply_header"
            },
            &[
                pointer.into(),
                self.string_abi_type(),
                self.string_abi_type(),
            ],
            Some(i32_type.into()),
        );
        self.builder
            .build_call(
                function,
                &[reply.into(), name.into(), value.into()],
                "http.reply.header",
            )
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    fn emit_http_reply_remove_header(
        &mut self,
        object: &Expr,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let reply = self.emit_http_reply_receiver(object)?;
        self.emit_http_reply_remove_header_on(reply, args)?;
        Ok(reply.into())
    }

    fn emit_http_reply_remove_header_on(
        &mut self,
        reply: PointerValue<'ctx>,
        args: &[Expr],
    ) -> Result<(), String> {
        let [name] = args else {
            return Err(format!(
                "error: `reply.removeHeader` expects 1 argument(s), found {}",
                args.len()
            ));
        };
        let name = self.emit_expr_as(name, &Type::Str)?.into_struct_value();
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let i32_type = self.context.i32_type();
        let function = self.declare_libc_fn(
            "tyrus_http_reply_remove_header",
            &[pointer.into(), self.string_abi_type()],
            Some(i32_type.into()),
        );
        self.builder
            .build_call(
                function,
                &[reply.into(), name.into()],
                "http.reply.remove_header",
            )
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    fn emit_http_reply_type(
        &mut self,
        object: &Expr,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let reply = self.emit_http_reply_receiver(object)?;
        self.emit_http_reply_type_on(reply, args)?;
        Ok(reply.into())
    }

    fn emit_http_reply_type_on(
        &mut self,
        reply: PointerValue<'ctx>,
        args: &[Expr],
    ) -> Result<(), String> {
        let [value] = args else {
            return Err(format!(
                "error: `reply.type` expects 1 argument(s), found {}",
                args.len()
            ));
        };
        let value = self.emit_expr_as(value, &Type::Str)?.into_struct_value();
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let i32_type = self.context.i32_type();
        let function = self.declare_libc_fn(
            "tyrus_http_reply_type",
            &[pointer.into(), self.string_abi_type()],
            Some(i32_type.into()),
        );
        self.builder
            .build_call(function, &[reply.into(), value.into()], "http.reply.type")
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    fn emit_http_reply_status(
        &mut self,
        object: &Expr,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let reply = self.emit_http_reply_receiver(object)?;
        self.emit_http_reply_status_on(reply, args)?;
        Ok(reply.into())
    }

    fn emit_http_reply_status_on(
        &mut self,
        reply: PointerValue<'ctx>,
        args: &[Expr],
    ) -> Result<(), String> {
        let [status] = args else {
            return Err(format!(
                "error: `reply.status` expects 1 argument, found {}",
                args.len()
            ));
        };
        let status = self.emit_expr_as(status, &Type::I32)?.into_int_value();
        let response_type = self
            .llvm_type(&Type::Named("HttpResponse".to_string()))
            .into_struct_type();
        let status_ptr = self
            .builder
            .build_struct_gep(response_type, reply, 0, "http.reply.status.ptr")
            .map_err(|error| error.to_string())?;
        self.builder.build_store(status_ptr, status).unwrap();
        Ok(())
    }

    fn emit_http_reply_send(
        &mut self,
        object: &Expr,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let reply = self.emit_http_reply_receiver(object)?;
        let body_forbidden = self
            .http_reply_send_status(object)
            .is_some_and(|status| matches!(status, 100..=199 | 204 | 205 | 304));
        let (body_argument, options) = match args {
            [] => (None, None),
            [options] if body_forbidden => (None, Some(options)),
            [body] => (Some(body), None),
            [body, options] => (Some(body), Some(options)),
            _ => {
                return Err(format!(
                    "error: `reply.send` expects 0 to 2 argument(s), found {}",
                    args.len()
                ));
            }
        };
        if let Some(options) = options {
            self.emit_http_reply_send_options(reply, options)?;
        }
        let body = if let Some(value) = body_argument {
            let (_status, schema) = self
                .http_reply_send_contract(object)
                .ok_or_else(|| "error: cannot infer HttpReply response schema".to_string())?;
            let response = self
                .emit_expr_as(value, &Type::Named(schema.clone()))?
                .into_struct_value();
            let validator = self.ensure_named_object_validation_predicate_function(&schema)?;
            let valid = self
                .builder
                .build_call(validator, &[response.into()], "http.reply.response.valid")
                .map_err(|error| error.to_string())?
                .try_as_basic_value()
                .basic()
                .ok_or_else(|| {
                    "internal: HTTP response validator did not return a value".to_string()
                })?
                .into_int_value();
            self.emit_http_validation_response_if_invalid(
                valid,
                reply,
                500,
                "Invalid response body",
            );
            self.emit_http_schema_response_json(&schema, response)?
        } else {
            self.const_string_abi("", "http.reply.empty.body")
                .into_struct_value()
        };
        let response_type = self
            .llvm_type(&Type::Named("HttpResponse".to_string()))
            .into_struct_type();
        let body_variants = vec![Type::Str, Type::Array(Box::new(Type::U8))];
        let body_slot =
            self.entry_alloca(self.union_llvm_type(&body_variants), "http.reply.body")?;
        self.store_union_variant(&body_variants, body_slot, 0, body.into())?;
        let body = self
            .builder
            .build_load(
                self.union_llvm_type(&body_variants),
                body_slot,
                "http.reply.body.value",
            )
            .map_err(|error| error.to_string())?;
        let body_ptr = self
            .builder
            .build_struct_gep(response_type, reply, 1, "http.reply.body.ptr")
            .map_err(|error| error.to_string())?;
        self.builder.build_store(body_ptr, body).unwrap();
        let content_type = self.emit_optional_box(
            self.const_string_abi("application/json; charset=utf-8", "http.reply.content_type")
                .into(),
            &Type::Str,
        )?;
        let content_type_ptr = self
            .builder
            .build_struct_gep(response_type, reply, 2, "http.reply.content_type.ptr")
            .map_err(|error| error.to_string())?;
        self.builder
            .build_store(content_type_ptr, content_type)
            .map_err(|error| error.to_string())?;
        Ok(self.context.i32_type().const_zero().into())
    }

    fn emit_http_reply_send_options(
        &mut self,
        reply: PointerValue<'ctx>,
        options: &Expr,
    ) -> Result<(), String> {
        let options_type = Type::Named("HttpReplyOptions".to_string());
        let options = self.emit_expr_as(options, &options_type)?;
        let options_slot = self
            .builder
            .build_alloca(self.llvm_type(&options_type), "http.reply.options")
            .map_err(|error| error.to_string())?;
        self.builder.build_store(options_slot, options).unwrap();
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let function = self.declare_libc_fn(
            "tyrus_http_reply_apply_options",
            &[pointer.into(), pointer.into()],
            Some(self.context.i32_type().into()),
        );
        self.builder
            .build_call(
                function,
                &[reply.into(), options_slot.into()],
                "http.reply.apply_options",
            )
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    /// Lowers a fluent reply chain iteratively. Calling `emit_expr` for every
    /// receiver made one full `emit_expr` frame nest per method; ASan's red
    /// zones turned the otherwise valid four-method HTTP chain into a test
    /// thread stack overflow. The chain is lexical and side-effect ordered, so
    /// collecting it and replaying it from the base reply preserves evaluation
    /// order without recursion or extra runtime state.
    fn emit_http_reply_receiver(&mut self, object: &Expr) -> Result<PointerValue<'ctx>, String> {
        let mut receiver = object;
        let mut chain: Vec<(&str, &[Expr])> = Vec::new();
        while let ExprKind::MethodCall {
            object,
            method,
            args,
            ..
        } = receiver.kind()
        {
            if !matches!(
                method.as_str(),
                "setCookie"
                    | "clearCookie"
                    | "header"
                    | "appendHeader"
                    | "removeHeader"
                    | "type"
                    | "status"
            ) {
                break;
            }
            chain.push((method.as_str(), args.as_slice()));
            receiver = object;
        }

        let reply = self.emit_expr(receiver)?.into_pointer_value();
        for (method, args) in chain.into_iter().rev() {
            match method {
                "setCookie" => self.emit_http_reply_set_cookie_on(reply, args)?,
                "clearCookie" => self.emit_http_reply_clear_cookie_on(reply, args)?,
                "header" => self.emit_http_reply_header_on(reply, args, false)?,
                "appendHeader" => self.emit_http_reply_header_on(reply, args, true)?,
                "removeHeader" => self.emit_http_reply_remove_header_on(reply, args)?,
                "type" => self.emit_http_reply_type_on(reply, args)?,
                "status" => self.emit_http_reply_status_on(reply, args)?,
                _ => unreachable!("reply chain methods are filtered above"),
            }
        }
        Ok(reply)
    }

    fn http_reply_send_contract(&self, object: &Expr) -> Option<(u16, String)> {
        match self.expr_type_hint(object)? {
            Type::Apply { name, args } if name == "__HttpReplyStatus" && args.len() == 2 => {
                let Type::Lit(status) = args.first()? else {
                    return None;
                };
                let ExprKind::IntLit(status) = status.kind() else {
                    return None;
                };
                let status = u16::try_from(*status).ok()?;
                http_response_schema_name(args.get(1)?, status).map(|schema| (status, schema))
            }
            Type::Apply { name, args } if name == "HttpReply" && args.len() == 1 => {
                match args.first()? {
                    schema @ (Type::Named(_) | Type::Union(_)) => {
                        http_response_schema_name(schema, 200).map(|schema| (200, schema))
                    }
                    Type::Object(fields) if fields.len() == 1 => {
                        let status = fields[0].name.parse().ok()?;
                        http_response_schema_name(&fields[0].ty, status)
                            .map(|schema| (status, schema))
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn http_reply_send_status(&self, object: &Expr) -> Option<u16> {
        match self.expr_type_hint(object)? {
            Type::Apply { name, args } if name == "__HttpReplyStatus" && args.len() == 2 => {
                let Type::Lit(status) = args.first()? else {
                    return None;
                };
                let ExprKind::IntLit(status) = status.kind() else {
                    return None;
                };
                u16::try_from(*status).ok()
            }
            Type::Apply { name, .. } if name == "HttpReply" => Some(200),
            _ => None,
        }
    }

    pub(super) fn emit_http_router_new(
        &mut self,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if !args.is_empty() {
            return Err("error: `createRouter` does not accept arguments".to_string());
        }
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let function = self.declare_libc_fn("tyrus_http_router_new", &[], Some(pointer.into()));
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
                "tyrus_http_router_cors",
                &[pointer.into(), pointer.into()],
                Some(i32_type.into()),
            );
            let status = self
                .builder
                .build_call(function, &[router.into(), options_slot.into()], "http_cors")
                .unwrap()
                .try_as_basic_value()
                .basic()
                .unwrap()
                .into_int_value();
            // A rejected CORS configuration used to leave the server running
            // with no CORS layer at all: the program asked for a restriction
            // and got none, which is the one outcome a security setting must
            // never fail into. The runtime already explained the rejection.
            self.emit_http_exit_if_negative(status, "http.cors")?;
            return Ok(status.into());
        }
        if method == "listen" {
            let port = self.emit_expr_as(&args[0], &Type::I32)?.into_int_value();
            let function = self.declare_libc_fn(
                "tyrus_http_router_listen",
                &[pointer.into(), i32_type.into()],
                Some(i32_type.into()),
            );
            let status = self
                .builder
                .build_call(function, &[router.into(), port.into()], "http_listen")
                .unwrap()
                .try_as_basic_value()
                .basic()
                .unwrap()
                .into_int_value();
            // A server that could not bind, or that stopped on an error, has
            // not done what the program asked. Exiting zero there tells every
            // supervisor the run succeeded, so the process reports the failure
            // it had. The runtime already wrote the reason to stderr.
            self.emit_http_exit_if_negative(status, "http.listen")?;
            return Ok(status.into());
        }

        let (path, handler_index, symbol) = match method {
            "get" | "post" | "put" | "patch" | "delete" | "head" | "options" | "connect"
            | "query" | "trace" => (
                Some(self.emit_expr(&args[0])?.into_struct_value()),
                1,
                format!("tyrus_http_router_{method}"),
            ),
            "fallback" => (None, 0, "tyrus_http_router_fallback".to_string()),
            _ => return Err(format!("error: unsupported HttpRouter method `{method}`")),
        };
        let route = self.http_route_options(method, &args[handler_index])?;
        let callback = match route.handler {
            HttpRouteHandler::Named(handler_name) => {
                self.emit_http_callback_wrapper(handler_name, &route.contract)?
            }
            HttpRouteHandler::Inline {
                is_async,
                params,
                ret_type,
                body,
            } => {
                let (handler_name, handler, param_types, ret_type) = self
                    .emit_http_inline_handler(is_async, params, ret_type, body, &route.contract)?;
                self.emit_http_callback_wrapper_for_function(
                    &handler_name,
                    handler,
                    &param_types,
                    &ret_type,
                    &route.contract,
                )?
            }
        };
        let i64_type = self.context.i64_type();
        let usize_type = self.usize_type();
        let (rate_limit_max, rate_limit_window_millis) = match &route.rate_limit {
            Some(rate_limit) => (
                self.emit_expr_as(rate_limit.max, &Type::I64)?
                    .into_int_value(),
                i64_type.const_int(rate_limit.window_millis as u64, false),
            ),
            None => (
                i64_type.const_int((-1_i64) as u64, true),
                i64_type.const_int((-1_i64) as u64, true),
            ),
        };
        let (pre_handlers_ptr, pre_handlers_len) = self.emit_http_pre_handlers(&route)?;
        let params = if path.is_some() {
            // (router, path, callback, body_limit, rate_limit_max,
            //  rate_limit_window_millis, pre_handlers, pre_handlers_len)
            vec![
                pointer.into(),
                self.string_abi_type(),
                pointer.into(),
                i64_type.into(),
                i64_type.into(),
                i64_type.into(),
                pointer.into(),
                usize_type.into(),
            ]
        } else {
            // fallback: (router, callback, pre_handlers, pre_handlers_len).
            vec![
                pointer.into(),
                pointer.into(),
                pointer.into(),
                usize_type.into(),
            ]
        };
        let function = self.declare_libc_fn(&symbol, &params, Some(i32_type.into()));
        let mut values: Vec<BasicMetadataValueEnum<'ctx>> = vec![router.into()];
        if let Some(path) = path {
            values.push(path.into());
        }
        values.push(callback.as_global_value().as_pointer_value().into());
        if path.is_some() {
            values.push(i64_type.const_int(route.body_limit as u64, true).into());
            values.push(rate_limit_max.into());
            values.push(rate_limit_window_millis.into());
            values.push(pre_handlers_ptr.into());
            values.push(usize_type.const_int(pre_handlers_len as u64, false).into());
        } else {
            values.push(pre_handlers_ptr.into());
            values.push(usize_type.const_int(pre_handlers_len as u64, false).into());
        }
        Ok(self
            .builder
            .build_call(function, &values, "http_route")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap())
    }

    /// Emits the per-route `preHandler` array and returns a pointer to it plus its
    /// length. Routes without a `preHandler` field get a null pointer / zero length.
    fn emit_http_pre_handlers(
        &mut self,
        route: &HttpRouteOptions,
    ) -> Result<(PointerValue<'ctx>, usize), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        if route.pre_handlers.is_empty() {
            return Ok((pointer.const_null(), 0));
        }
        let mut callbacks = Vec::with_capacity(route.pre_handlers.len());
        for handler_name in &route.pre_handlers {
            let callback = self.emit_http_pre_handler_wrapper(handler_name)?;
            callbacks.push(callback.as_global_value().as_pointer_value());
        }
        let table = pointer.const_array(&callbacks);
        let global = self.module.add_global(
            table.get_type(),
            None,
            &format!("__tyrus_http_pre_handlers_{}", self.arrow_fn_count),
        );
        self.arrow_fn_count += 1;
        global.set_initializer(&table);
        global.set_constant(true);
        global.set_linkage(inkwell::module::Linkage::Private);
        global.set_unnamed_addr(true);
        Ok((global.as_pointer_value(), callbacks.len()))
    }

    fn http_route_options<'a>(
        &self,
        method: &str,
        options: &'a Expr,
    ) -> Result<HttpRouteOptions<'a>, String> {
        let Expr {
            kind: ExprKind::ObjectLit(fields),
            ..
        } = options
        else {
            return Err(format!(
                "error: `{method}` route options must be an object literal"
            ));
        };
        let Some((_, handler)) = fields.iter().find(|(field, _)| field == "handler") else {
            return Err(format!(
                "error: `{method}` route options must include a `handler` field"
            ));
        };
        let handler = match handler.kind() {
            ExprKind::Ident(handler_name) => HttpRouteHandler::Named(handler_name),
            ExprKind::ArrowFn {
                is_async,
                params,
                ret_type,
                body,
                ..
            } => HttpRouteHandler::Inline {
                is_async: *is_async,
                params,
                ret_type,
                body,
            },
            _ => {
                return Err(format!(
                    "error: `{method}` route handler must be a function identifier or inline arrow function"
                ));
            }
        };
        let pre_handlers = fields
            .iter()
            .find(|(field, _)| field == "preHandler")
            .map(|(_, value)| match value.kind() {
                ExprKind::ArrayLit(handlers) => handlers
                    .iter()
                    .filter_map(|handler| match handler.kind() {
                        ExprKind::Ident(name) => Some(name.as_str()),
                        _ => None,
                    })
                    .collect(),
                _ => Vec::new(),
            })
            .unwrap_or_default();
        Ok(HttpRouteOptions {
            contract: self.http_route_contract(fields)?,
            handler,
            pre_handlers,
            body_limit: http_route_body_limit(fields),
            rate_limit: http_route_rate_limit(fields),
        })
    }

    /// Adapts a Tyrus `HttpResponse | true` pre-handler to the compact native
    /// ABI. A nonzero return means that a response was written and the runtime
    /// must stop the chain; `true` returns zero and lets the route continue.
    fn emit_http_pre_handler_wrapper(
        &mut self,
        handler_name: &str,
    ) -> Result<FunctionValue<'ctx>, String> {
        let wrapper_name = format!("__tyrus_http_pre_handler_{handler_name}");
        if let Some(wrapper) = self.module.get_function(&wrapper_name) {
            return Ok(wrapper);
        }
        let handler = self
            .fns
            .get(handler_name)
            .copied()
            .ok_or_else(|| format!("error: HTTP preHandler `{handler_name}` was not found"))?;
        let (params, ret) = self
            .fn_signatures
            .get(handler_name)
            .cloned()
            .ok_or_else(|| format!("error: HTTP preHandler `{handler_name}` was not found"))?;
        let Type::Union(variants) = self.resolve_type(&ret) else {
            return Err(format!(
                "error: HTTP preHandler `{handler_name}` must return `HttpResponse | true`"
            ));
        };
        let response_type = Type::Named("HttpResponse".to_string());
        let response_tag = variants
            .iter()
            .position(|variant| *variant == response_type)
            .ok_or_else(|| {
                format!("error: HTTP preHandler `{handler_name}` must return `HttpResponse | true`")
            })?;
        if params != vec![Type::Named("HttpRequest".to_string())] {
            return Err(format!(
                "error: HTTP preHandler `{handler_name}` must accept `HttpRequest`"
            ));
        }
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let function_type = self
            .context
            .i32_type()
            .fn_type(&[pointer.into(), pointer.into()], false);
        let wrapper = self.module.add_function(&wrapper_name, function_type, None);
        let previous_block = self.builder.get_insert_block();
        let result = (|| -> Result<(), String> {
            let entry = self.context.append_basic_block(wrapper, "entry");
            let passed = self.context.append_basic_block(wrapper, "passed");
            let blocked = self.context.append_basic_block(wrapper, "blocked");
            self.builder.position_at_end(entry);
            let request_pointer = wrapper.get_nth_param(0).unwrap().into_pointer_value();
            let response_pointer = wrapper.get_nth_param(1).unwrap().into_pointer_value();
            let raw_request_type = self.llvm_type(&Type::Named("HttpRequest".to_string()));
            let request = self
                .builder
                .build_load(raw_request_type, request_pointer, "request")
                .unwrap();
            let result = self
                .builder
                .build_call(handler, &[request.into()], "pre_handler.result")
                .map_err(|error| error.to_string())?
                .try_as_basic_value()
                .basic()
                .ok_or_else(|| "internal: HTTP preHandler did not return a value".to_string())?;
            let result_slot = self
                .builder
                .build_alloca(self.union_llvm_type(&variants), "pre_handler.result.slot")
                .map_err(|error| error.to_string())?;
            self.builder
                .build_store(result_slot, result)
                .map_err(|error| error.to_string())?;
            let tag = self.load_union_tag(&variants, result_slot)?;
            let is_response = self
                .builder
                .build_int_compare(
                    IntPredicate::EQ,
                    tag,
                    self.context.i8_type().const_int(response_tag as u64, false),
                    "pre_handler.has_response",
                )
                .map_err(|error| error.to_string())?;
            self.builder
                .build_conditional_branch(is_response, blocked, passed)
                .map_err(|error| error.to_string())?;
            self.builder.position_at_end(blocked);
            let response = self.load_union_payload(
                &variants,
                result_slot,
                &response_type,
                "pre_handler.response",
            )?;
            self.builder
                .build_store(response_pointer, response)
                .map_err(|error| error.to_string())?;
            self.builder
                .build_return(Some(&self.context.i32_type().const_int(1, false)))
                .map_err(|error| error.to_string())?;
            self.builder.position_at_end(passed);
            self.builder
                .build_return(Some(&self.context.i32_type().const_zero()))
                .map_err(|error| error.to_string())?;
            Ok(())
        })();
        if let Some(block) = previous_block {
            self.builder.position_at_end(block);
        }
        result?;
        Ok(wrapper)
    }

    fn http_route_contract(&self, fields: &[(String, Expr)]) -> Result<HttpRouteContract, String> {
        let mut request_schemas = Vec::new();
        let mut responses = Vec::new();
        for (field, value) in fields {
            match field.as_str() {
                "body" | "params" | "query" | "headers" | "cookies" => {
                    let Expr {
                        kind: ExprKind::Ident(schema),
                        ..
                    } = value
                    else {
                        return Err(format!(
                            "error: HTTP route `{field}` schema must be a named interface"
                        ));
                    };
                    request_schemas.push(HttpRouteSchema {
                        part: field.clone(),
                        schema: schema.clone(),
                    });
                }
                "response" => match value {
                    Expr {
                        kind: ExprKind::Ident(schema),
                        ..
                    } if schema == "void" => responses.push((200, Type::Void)),
                    Expr {
                        kind: ExprKind::Ident(schema),
                        ..
                    } => responses.push((200, Type::Named(schema.clone()))),
                    Expr {
                        kind: ExprKind::ObjectLit(entries),
                        ..
                    } => {
                        for (status, schema) in entries {
                            let status = status.parse::<u16>().map_err(|_| {
                                format!("error: HTTP response key `{status}` must be numeric")
                            })?;
                            let ty = match schema.kind() {
                                ExprKind::Ident(schema) if schema == "void" => Type::Void,
                                ExprKind::Ident(schema) => Type::Named(schema.clone()),
                                _ => {
                                    return Err(
                                        "error: HTTP response schema must be a named interface or `void`"
                                            .to_string(),
                                    );
                                }
                            };
                            responses.push((status, ty));
                        }
                    }
                    _ => {
                        return Err(
                            "error: HTTP response must be a schema or status map".to_string()
                        );
                    }
                },
                "handler" => {}
                _ => {}
            }
        }
        Ok(HttpRouteContract {
            request_schemas,
            responses,
        })
    }

    fn emit_http_inline_handler(
        &mut self,
        is_async: bool,
        params: &[Param],
        ret_type: &Type,
        body: &[Stmt],
        contract: &HttpRouteContract,
    ) -> Result<(String, FunctionValue<'ctx>, Vec<Type>, Type), String> {
        if params.len() != 1 && params.len() != 2 {
            return Err(
                "error: inline HTTP handler must accept a request parameter and optional reply parameter".to_string(),
            );
        }
        let ParamPattern::Name(param_name) = &params[0].pattern else {
            return Err(
                "error: inline HTTP handler request parameter must be a simple name".to_string(),
            );
        };
        let request_ty = if matches!(params[0].ty, Type::Infer) {
            contract.request_type()
        } else {
            self.resolve_type(&params[0].ty)
        };
        let reply_param = params
            .get(1)
            .map(|param| {
                let ParamPattern::Name(name) = &param.pattern else {
                    return Err(
                        "error: inline HTTP handler reply parameter must be a simple name"
                            .to_string(),
                    );
                };
                let ty = if matches!(param.ty, Type::Infer) {
                    contract.reply_type()
                } else {
                    self.resolve_type(&param.ty)
                };
                Ok((name.clone(), ty))
            })
            .transpose()?;
        let response_ty = if matches!(ret_type, Type::Infer) {
            if reply_param.is_some() {
                Type::Void
            } else {
                contract
                    .responses
                    .first()
                    .map(|(_, schema)| schema.clone())
                    .ok_or_else(|| "error: HTTP route response schema is required".to_string())?
            }
        } else {
            self.resolve_type(ret_type)
        };
        let mut param_types = vec![request_ty.clone()];
        if let Some((_, reply_ty)) = &reply_param {
            param_types.push(reply_ty.clone());
        }
        let symbol = format!("__tyrus_http_inline_handler_{}", self.arrow_fn_count);
        self.arrow_fn_count += 1;
        if is_async {
            let response_ty = if matches!(ret_type, Type::Infer) {
                Type::Apply {
                    name: "Promise".to_string(),
                    args: vec![Type::Void],
                }
            } else {
                self.resolve_type(ret_type)
            };
            let mut resolved_params = params.to_vec();
            for (parameter, resolved) in resolved_params.iter_mut().zip(&param_types) {
                parameter.ty = resolved.clone();
            }
            self.forward_declare_fn(&symbol, &resolved_params, &response_ty);
            self.async_functions.insert(symbol.clone());
            self.emit_async_function(&symbol, &resolved_params, &response_ty, body)?;
            let function =
                self.fns.get(&symbol).copied().ok_or_else(|| {
                    "internal: inline async HTTP handler was not emitted".to_string()
                })?;
            return Ok((symbol, function, param_types, response_ty));
        }
        let function =
            self.module
                .add_function(&symbol, self.llvm_fn_type(&param_types, &response_ty), None);

        let previous_block = self.builder.get_insert_block();
        let global_scope = self.vars.first().cloned().unwrap_or_default();
        let previous_vars = std::mem::replace(&mut self.vars, vec![global_scope]);
        let previous_owned_closures =
            std::mem::replace(&mut self.owned_closure_vars, vec![HashSet::new()]);
        let previous_owned_closure_drops =
            std::mem::replace(&mut self.owned_closure_drop_fns, vec![HashMap::new()]);
        let previous_owned_native =
            std::mem::replace(&mut self.owned_native_vars, vec![HashMap::new()]);
        let previous_native_results = std::mem::take(&mut self.pending_owned_native_results);
        // A `for...of` in the *caller* must not be released from inside this
        // body: its array is a value in another LLVM function, and emitting
        // that release here is a cross-function reference — invalid IR, the
        // same reason every stack above is swapped.
        let previous_for_of_iterables = std::mem::take(&mut self.for_of_iterable_cleanups);
        // The handler body gets a `vars` stack of its own, and a `string[]`
        // local's ownership mode is indexed by scope number against that stack:
        // leaving the enclosing stack in place would have the two disagree
        // about which scope each index names.
        let previous_string_array_ownership =
            std::mem::replace(&mut self.string_array_ownership, vec![HashMap::new()]);
        let previous_concrete =
            std::mem::replace(&mut self.var_concrete_types, vec![HashMap::new()]);
        let previous_non_zero = std::mem::replace(&mut self.non_zero_vars, vec![HashSet::new()]);

        let result = (|| -> Result<(), String> {
            let entry = self.context.append_basic_block(function, "entry");
            self.builder.position_at_end(entry);
            self.push_scope();
            self.return_types.push(response_ty.clone());
            let alloca = self
                .builder
                .build_alloca(self.llvm_type(&request_ty), param_name)
                .unwrap();
            let value = function.get_nth_param(0).unwrap();
            self.builder.build_store(alloca, value).unwrap();
            self.store_var(param_name, alloca, request_ty.clone());
            if let Some((reply_name, reply_ty)) = &reply_param {
                let alloca = self
                    .builder
                    .build_alloca(self.llvm_type(reply_ty), reply_name)
                    .unwrap();
                let value = function.get_nth_param(1).unwrap();
                self.builder.build_store(alloca, value).unwrap();
                self.store_var(reply_name, alloca, reply_ty.clone());
            }
            for stmt in body {
                self.emit_stmt(stmt, function)?;
            }
            if self
                .builder
                .get_insert_block()
                .and_then(|block| block.get_terminator())
                .is_none()
            {
                if matches!(response_ty, Type::Void) {
                    self.builder.build_return(None).unwrap();
                } else {
                    return Err(
                        "error: inline HTTP handler must return a response value".to_string()
                    );
                }
            }
            self.return_types.pop();
            self.pop_scope();
            Ok(())
        })();

        self.vars = previous_vars;
        self.owned_closure_vars = previous_owned_closures;
        self.owned_closure_drop_fns = previous_owned_closure_drops;
        self.owned_native_vars = previous_owned_native;
        self.pending_owned_native_results = previous_native_results;
        self.for_of_iterable_cleanups = previous_for_of_iterables;
        self.string_array_ownership = previous_string_array_ownership;
        self.var_concrete_types = previous_concrete;
        self.non_zero_vars = previous_non_zero;
        if let Some(block) = previous_block {
            self.builder.position_at_end(block);
        }
        result?;
        Ok((symbol, function, param_types, response_ty))
    }

    fn emit_http_callback_wrapper(
        &mut self,
        handler_name: &str,
        contract: &HttpRouteContract,
    ) -> Result<FunctionValue<'ctx>, String> {
        let handler = self
            .fns
            .get(handler_name)
            .copied()
            .ok_or_else(|| format!("error: HTTP handler `{handler_name}` was not found"))?;
        let (params, ret) = self
            .fn_signatures
            .get(handler_name)
            .cloned()
            .ok_or_else(|| format!("error: HTTP handler `{handler_name}` was not found"))?;
        self.emit_http_callback_wrapper_for_function(handler_name, handler, &params, &ret, contract)
    }

    fn emit_http_callback_wrapper_for_function(
        &mut self,
        handler_name: &str,
        handler: FunctionValue<'ctx>,
        params: &[Type],
        ret: &Type,
        contract: &HttpRouteContract,
    ) -> Result<FunctionValue<'ctx>, String> {
        let wrapper_name = format!("__tyrus_http_callback_{handler_name}");
        if let Some(wrapper) = self.module.get_function(&wrapper_name) {
            return Ok(wrapper);
        }
        let is_async = self.http_reply_handler_is_async(params, ret)?;
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let function_type = pointer.fn_type(&[pointer.into(), pointer.into()], false);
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
        let request = self
            .emit_http_declarative_request(
                &contract.request_type(),
                raw_request.into_struct_value(),
                response_pointer,
            )?
            .into();
        let result = self
            .builder
            .build_call(handler, &[request, response_pointer.into()], "response")
            .unwrap();
        let promise = if is_async {
            result
                .try_as_basic_value()
                .basic()
                .ok_or_else(|| "internal: async HTTP handler did not return a Promise".to_string())?
                .into_pointer_value()
        } else {
            pointer.const_null()
        };
        self.builder.build_return(Some(&promise)).unwrap();
        if let Some(block) = previous_block {
            self.builder.position_at_end(block);
        }
        Ok(wrapper)
    }

    fn http_reply_handler_is_async(&self, params: &[Type], ret: &Type) -> Result<bool, String> {
        if params.len() == 2 && matches!(transparent_codegen_type(ret), Type::Void) {
            return Ok(false);
        }
        if params.len() == 2
            && promise_payload_type(ret)
                .is_some_and(|payload| matches!(transparent_codegen_type(payload), Type::Void))
        {
            return Ok(true);
        }
        Err("error: HTTP route handler must accept `(request, reply)` and return `void` or `Promise<void>`".to_string())
    }

    fn emit_http_validation_response_if_invalid(
        &mut self,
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
            "tyrus_http_set_validation_error",
            &[
                pointer.into(),
                self.context.i32_type().into(),
                self.string_abi_type(),
            ],
            None,
        );
        let message = self
            .const_string_abi(message, "http.validation.message")
            .into_struct_value();
        self.builder
            .build_call(
                function,
                &[
                    response_pointer.into(),
                    self.context
                        .i32_type()
                        .const_int(status as u64, false)
                        .into(),
                    message.into(),
                ],
                "http.validation.error",
            )
            .unwrap();
        if let Some(result) = self.async_results.last().copied() {
            self.emit_async_void_ready(result);
        } else {
            match current_function.get_type().get_return_type() {
                None => {
                    self.builder.build_return(None).unwrap();
                }
                Some(BasicTypeEnum::PointerType(pointer)) => {
                    self.builder
                        .build_return(Some(&pointer.const_null()))
                        .unwrap();
                }
                Some(BasicTypeEnum::IntType(integer)) => {
                    self.builder
                        .build_return(Some(&integer.const_zero()))
                        .unwrap();
                }
                Some(return_type) => {
                    self.builder
                        .build_return(Some(&return_type.const_zero()))
                        .unwrap();
                }
            }
        }
        self.builder.position_at_end(ok_bb);
    }

    fn http_raw_request_source(
        &self,
        raw_request: StructValue<'ctx>,
        source: &str,
    ) -> Result<StructValue<'ctx>, String> {
        let index = match source {
            "body" => 2,
            "params" => 3,
            "query" => 4,
            "headers" => 5,
            "cookies" => 6,
            _ => return Err(format!("error: unsupported HTTP request source `{source}`")),
        };
        self.builder
            .build_extract_value(raw_request, index, &format!("http.request.{source}"))
            .map_err(|error| error.to_string())
            .map(|value| value.into_struct_value())
    }

    fn emit_http_declarative_request(
        &mut self,
        request_ty: &Type,
        raw_request: StructValue<'ctx>,
        response_pointer: PointerValue<'ctx>,
    ) -> Result<StructValue<'ctx>, String> {
        let Type::Object(fields) = request_ty else {
            return Err("error: declarative HTTP request must be an object type".to_string());
        };
        let mut result = self.llvm_type(request_ty).into_struct_type().get_undef();
        for (index, field) in fields.iter().enumerate() {
            let Type::Named(schema) = &field.ty else {
                return Err(format!(
                    "error: HTTP request part `{}` must reference a named schema",
                    field.name
                ));
            };
            let source = self.http_raw_request_source(raw_request, &field.name)?;
            let value = self.emit_http_schema_request_from_json(
                schema,
                source,
                response_pointer,
                &field.name,
            )?;
            let validator = self.ensure_named_object_validation_predicate_function(schema)?;
            let valid = self
                .builder
                .build_call(validator, &[value.into()], "http.request.part.valid")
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
                &format!("Invalid request {}", field.name),
            );
            result = self
                .builder
                .build_insert_value(result, value, index as u32, &field.name)
                .map_err(|error| error.to_string())?
                .into_struct_value();
        }
        Ok(result)
    }

    /// Reads one request channel into its declared schema.
    ///
    /// `channel` is the route field the values came from (`body`, `params`,
    /// `query`, `headers` or `cookies`). It decides two things: which parser
    /// reads the document, because only `body` is JSON written by the sender
    /// while the rest is text the runtime collected, and which channel a
    /// rejection names, so `?limit=x` no longer reports an invalid body.
    fn emit_http_schema_request_from_json(
        &mut self,
        name: &str,
        body: StructValue<'ctx>,
        response_pointer: PointerValue<'ctx>,
        channel: &str,
    ) -> Result<StructValue<'ctx>, String> {
        let schema_type = Type::Named(name.to_string());
        let invalid_message = http_invalid_channel_message(channel);
        // Read in declared order — the order a rejected request's fields are
        // reported in — and written to wherever each field is stored.
        let fields = self
            .declared_fields_with_index(&schema_type)
            .ok_or_else(|| format!("error: unknown HTTP request schema `{name}`"))?;
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let status_slot = self.entry_alloca(self.context.i32_type(), "http.json.status")?;
        let parse = self.declare_libc_fn(
            if channel == "body" {
                "tyrus_json_document_parse"
            } else {
                "tyrus_json_document_parse_text"
            },
            &[self.string_abi_type(), pointer.into()],
            Some(pointer.into()),
        );
        let document = self
            .builder
            .build_call(
                parse,
                &[body.into(), status_slot.into()],
                "http.json.document",
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: HTTP JSON document parser did not return a handle")?
            .into_pointer_value();
        let parsed = self
            .builder
            .build_is_not_null(document, "http.json.parsed")
            .map_err(|error| error.to_string())?;
        self.emit_http_validation_response_if_invalid(
            parsed,
            response_pointer,
            400,
            &invalid_message,
        );
        let known_fields = fields
            .iter()
            .map(|(_, field)| field.name.as_str())
            .collect::<Vec<_>>()
            .join(",");
        let known_fields = self.const_string_abi(&known_fields, "http.json.known_fields");
        let only_known_fields = self.declare_libc_fn(
            "tyrus_json_document_has_only_fields",
            &[pointer.into(), self.string_abi_type()],
            Some(self.context.bool_type().into()),
        );
        let known = self
            .builder
            .build_call(
                only_known_fields,
                &[document.into(), known_fields.into()],
                "http.json.known_fields.valid",
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: HTTP JSON known-fields checker did not return a value")?
            .into_int_value();
        self.emit_http_json_document_validation_response_if_invalid(
            known,
            response_pointer,
            document,
            &invalid_message,
        );
        let result_slot = self.entry_alloca(self.llvm_type(&schema_type), "http.json.result")?;
        self.builder
            .build_store(result_slot, self.llvm_type(&schema_type).const_zero())
            .map_err(|error| error.to_string())?;
        let mut result = self.llvm_type(&schema_type).into_struct_type().const_zero();
        for (index, field) in &fields {
            let storage_type = field_storage_type(field);
            let value = self.emit_http_json_field(
                document,
                response_pointer,
                result_slot,
                &schema_type,
                &field.name,
                &storage_type,
                field.optional,
                &invalid_message,
            )?;
            result = self
                .builder
                .build_insert_value(result, value, *index, &field.name)
                .map_err(|error| error.to_string())?
                .into_struct_value();
            self.builder
                .build_store(result_slot, result)
                .map_err(|error| error.to_string())?;
        }
        let free = self.declare_libc_fn("tyrus_json_document_free", &[pointer.into()], None);
        self.builder
            .build_call(free, &[document.into()], "http.json.document.free")
            .map_err(|error| error.to_string())?;
        self.builder
            .build_load(self.llvm_type(&schema_type), result_slot, "http.json.value")
            .map_err(|error| error.to_string())
            .map(|value| value.into_struct_value())
    }

    fn emit_http_json_field(
        &mut self,
        document: PointerValue<'ctx>,
        response_pointer: PointerValue<'ctx>,
        result_slot: PointerValue<'ctx>,
        schema_type: &Type,
        field: &str,
        ty: &Type,
        optional: bool,
        invalid_message: &str,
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
            .const_string_abi(field, "http.json.key")
            .into_struct_value();
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let i32_type = self.context.i32_type();
        let runtime = match transparent_codegen_type(ty) {
            Type::Array(element) => {
                let (out, status) =
                    self.emit_automatic_json_array_field(document, field, element)?;
                let value = self
                    .builder
                    .build_load(llvm_type, out, "http.json.array.value")
                    .map_err(|error| error.to_string())?;
                self.emit_http_json_status_check(
                    status,
                    response_pointer,
                    document,
                    result_slot,
                    schema_type,
                    Some((value, ty)),
                    invalid_message,
                )?;
                return Ok(value);
            }
            Type::Named(name) => {
                let (out, status) = self.emit_automatic_json_nested_field(document, field, name)?;
                let value = self
                    .builder
                    .build_load(llvm_type, out, "http.json.object.value")
                    .map_err(|error| error.to_string())?;
                self.emit_http_json_status_check(
                    status,
                    response_pointer,
                    document,
                    result_slot,
                    schema_type,
                    Some((value, ty)),
                    invalid_message,
                )?;
                return Ok(value);
            }
            Type::Str => "tyrus_json_document_get_string",
            Type::Bool => "tyrus_json_document_get_bool",
            Type::F32 => "tyrus_json_document_get_f32",
            Type::F64 => "tyrus_json_document_get_f64",
            Type::Decimal => "tyrus_json_document_get_decimal",
            Type::I32 => "tyrus_json_document_get_i32",
            Type::I64 | Type::Isize => "tyrus_json_document_get_i64",
            Type::U32 => "tyrus_json_document_get_u32",
            Type::U64 | Type::Usize => "tyrus_json_document_get_u64",
            other => {
                return Err(format!(
                    "error: HTTP JSON schema field `{field}` uses unsupported type `{other}`"
                ));
            }
        };
        let function = self.declare_libc_fn(
            runtime,
            &[pointer.into(), self.string_abi_type(), pointer.into()],
            Some(i32_type.into()),
        );
        let status = self
            .builder
            .build_call(
                function,
                &[document.into(), key.into(), out.into()],
                "http.json.status",
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();
        let value = self
            .builder
            .build_load(llvm_type, out, "http.json.value")
            .map_err(|error| error.to_string())?;
        self.emit_http_json_status_check(
            status,
            response_pointer,
            document,
            result_slot,
            schema_type,
            Some((value, ty)),
            invalid_message,
        )?;
        Ok(value)
    }

    fn emit_http_json_status_check(
        &mut self,
        status: IntValue<'ctx>,
        response_pointer: PointerValue<'ctx>,
        document: PointerValue<'ctx>,
        result_slot: PointerValue<'ctx>,
        schema_type: &Type,
        current_value: Option<(BasicValueEnum<'ctx>, &Type)>,
        invalid_message: &str,
    ) -> Result<(), String> {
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
        let result = self
            .builder
            .build_load(
                self.llvm_type(schema_type),
                result_slot,
                "http.json.failed.value",
            )
            .map_err(|error| error.to_string())?;
        self.emit_owned_native_release(result, schema_type, &ReleasePlan::Deep);
        if let Some((value, ty)) = current_value {
            self.emit_owned_native_release(value, ty, &ReleasePlan::Deep);
        }
        let free = self.declare_libc_fn("tyrus_json_document_free", &[pointer.into()], None);
        self.builder
            .build_call(free, &[document.into()], "http.json.document.free.invalid")
            .map_err(|error| error.to_string())?;
        let function = self.declare_libc_fn(
            "tyrus_http_set_validation_error",
            &[
                pointer.into(),
                self.context.i32_type().into(),
                self.string_abi_type(),
            ],
            None,
        );
        let message = self
            .const_string_abi(invalid_message, "http.json.invalid.message")
            .into_struct_value();
        self.builder
            .build_call(
                function,
                &[
                    response_pointer.into(),
                    self.context.i32_type().const_int(400, false).into(),
                    message.into(),
                ],
                "http.json.invalid.response",
            )
            .unwrap();
        self.builder
            .build_return(Some(&pointer.const_null()))
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(ok_bb);
        Ok(())
    }

    fn emit_http_json_document_validation_response_if_invalid(
        &mut self,
        valid: IntValue<'ctx>,
        response_pointer: PointerValue<'ctx>,
        document: PointerValue<'ctx>,
        invalid_message: &str,
    ) {
        let current_function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .expect("HTTP JSON validation response emitted outside function");
        let invalid_bb = self
            .context
            .append_basic_block(current_function, "http.json.document.invalid");
        let ok_bb = self
            .context
            .append_basic_block(current_function, "http.json.document.ok");
        self.builder
            .build_conditional_branch(valid, ok_bb, invalid_bb)
            .unwrap();
        self.builder.position_at_end(invalid_bb);
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let free = self.declare_libc_fn("tyrus_json_document_free", &[pointer.into()], None);
        self.builder
            .build_call(free, &[document.into()], "http.json.document.free.unknown")
            .unwrap();
        let function = self.declare_libc_fn(
            "tyrus_http_set_validation_error",
            &[
                pointer.into(),
                self.context.i32_type().into(),
                self.string_abi_type(),
            ],
            None,
        );
        let message = self
            .const_string_abi(invalid_message, "http.json.invalid.message")
            .into_struct_value();
        self.builder
            .build_call(
                function,
                &[
                    response_pointer.into(),
                    self.context.i32_type().const_int(400, false).into(),
                    message.into(),
                ],
                "http.json.invalid.response",
            )
            .unwrap();
        self.builder
            .build_return(Some(&pointer.const_null()))
            .unwrap();
        self.builder.position_at_end(ok_bb);
    }

    fn emit_http_schema_response_json(
        &mut self,
        name: &str,
        value: StructValue<'ctx>,
    ) -> Result<StructValue<'ctx>, String> {
        // Declared order, so the body is written in the order the schema was
        // written, whatever order the struct stores its fields in.
        let fields = self
            .declared_fields_with_index(&Type::Named(name.to_string()))
            .ok_or_else(|| format!("error: unknown HTTP response schema `{name}`"))?;
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let i32_type = self.context.i32_type();
        let builder_new = self.declare_libc_fn("tyrus_json_builder_new", &[], Some(pointer.into()));
        let builder = self
            .builder
            .build_call(builder_new, &[], "http.json.builder")
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        for (index, field) in &fields {
            let storage_type = field_storage_type(field);
            let field_value = self
                .builder
                .build_extract_value(value, *index, &field.name)
                .map_err(|error| error.to_string())?;
            if let Type::Optional(inner) = transparent_codegen_type(&storage_type) {
                self.emit_http_optional_json_builder_add(builder, &field.name, field_value, inner)?;
            } else {
                self.emit_http_json_builder_add(builder, &field.name, field_value, &storage_type)?;
            }
        }
        let finish = self.declare_libc_fn(
            "tyrus_json_builder_finish",
            &[pointer.into()],
            Some(self.string_abi_type()),
        );
        let body = self
            .builder
            .build_call(finish, &[builder.into()], "http.json.body")
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_struct_value();
        let free = self.declare_libc_fn("tyrus_json_builder_free", &[pointer.into()], None);
        self.builder
            .build_call(free, &[builder.into()], "http.json.builder.free")
            .map_err(|error| error.to_string())?;
        // A serialization failure comes back as the null string, so the check
        // reads the value's own pointer.
        let valid_body = self
            .builder
            .build_not(self.string_is_null(body)?, "http.json.body.valid")
            .map_err(|error| error.to_string())?;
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

    fn emit_http_optional_json_builder_add(
        &mut self,
        builder: PointerValue<'ctx>,
        field: &str,
        value: BasicValueEnum<'ctx>,
        inner: &Type,
    ) -> Result<(), String> {
        let current_function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: HTTP optional response field emitted outside function")?;
        let present = self
            .context
            .append_basic_block(current_function, "http.json.optional.present");
        let absent = self
            .context
            .append_basic_block(current_function, "http.json.optional.absent");
        let next = self
            .context
            .append_basic_block(current_function, "http.json.optional.next");
        let pointer = value.into_pointer_value();
        let is_present = self
            .builder
            .build_is_not_null(pointer, "http.json.optional.is_present")
            .map_err(|error| error.to_string())?;
        self.builder
            .build_conditional_branch(is_present, present, absent)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(present);
        let present_value = self
            .builder
            .build_load(self.llvm_type(inner), pointer, "http.json.optional.value")
            .map_err(|error| error.to_string())?;
        self.emit_http_json_builder_add(builder, field, present_value, inner)?;
        self.builder
            .build_unconditional_branch(next)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(absent);
        self.builder
            .build_unconditional_branch(next)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(next);
        Ok(())
    }

    pub(super) fn emit_http_json_builder_add(
        &mut self,
        builder: PointerValue<'ctx>,
        field: &str,
        value: BasicValueEnum<'ctx>,
        ty: &Type,
    ) -> Result<(), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let key = self
            .const_string_abi(field, "http.json.key")
            .into_struct_value();
        if let Type::Array(element) = transparent_codegen_type(ty) {
            let text = self.emit_automatic_json_array_encode(value.into_struct_value(), element)?;
            let add = self.declare_libc_fn(
                "tyrus_json_builder_add_raw",
                &[
                    pointer.into(),
                    self.string_abi_type(),
                    self.string_abi_type(),
                ],
                Some(self.context.i32_type().into()),
            );
            self.builder
                .build_call(
                    add,
                    &[builder.into(), key.into(), text.into()],
                    "http.json.add.array",
                )
                .map_err(|error| error.to_string())?;
            self.emit_string_release(text)?;
            return Ok(());
        }
        if matches!(transparent_codegen_type(ty), Type::Named(_)) {
            let text = self.emit_automatic_json_encode(value.into_struct_value(), ty, false)?;
            let add = self.declare_libc_fn(
                "tyrus_json_builder_add_raw",
                &[
                    pointer.into(),
                    self.string_abi_type(),
                    self.string_abi_type(),
                ],
                Some(self.context.i32_type().into()),
            );
            self.builder
                .build_call(
                    add,
                    &[builder.into(), key.into(), text.into()],
                    "http.json.add.object",
                )
                .map_err(|error| error.to_string())?;
            self.emit_string_release(text)?;
            return Ok(());
        }
        let (runtime, value): (&str, BasicMetadataValueEnum<'ctx>) =
            match transparent_codegen_type(ty) {
                Type::Str => (
                    "tyrus_json_builder_add_string",
                    value.into_struct_value().into(),
                ),
                Type::Bool => ("tyrus_json_builder_add_bool", value.into_int_value().into()),
                Type::F32 => {
                    let widened = self
                        .builder
                        .build_float_ext(
                            value.into_float_value(),
                            self.context.f64_type(),
                            "http.json.f64",
                        )
                        .map_err(|error| error.to_string())?;
                    ("tyrus_json_builder_add_f64", widened.into())
                }
                Type::F64 => (
                    "tyrus_json_builder_add_f64",
                    value.into_float_value().into(),
                ),
                Type::Decimal => {
                    let decimal = self
                        .builder
                        .build_alloca(self.llvm_type(&Type::Decimal), "http.json.decimal")
                        .map_err(|error| error.to_string())?;
                    self.builder
                        .build_store(decimal, value)
                        .map_err(|error| error.to_string())?;
                    ("tyrus_json_builder_add_decimal", decimal.into())
                }
                Type::I32 | Type::Isize => {
                    let widened = self
                        .builder
                        .build_int_s_extend(
                            value.into_int_value(),
                            self.context.i64_type(),
                            "http.json.i64",
                        )
                        .map_err(|error| error.to_string())?;
                    ("tyrus_json_builder_add_i64", widened.into())
                }
                Type::I64 => ("tyrus_json_builder_add_i64", value.into_int_value().into()),
                Type::U32 | Type::Usize => {
                    let widened = self
                        .builder
                        .build_int_z_extend(
                            value.into_int_value(),
                            self.context.i64_type(),
                            "http.json.u64",
                        )
                        .map_err(|error| error.to_string())?;
                    ("tyrus_json_builder_add_u64", widened.into())
                }
                Type::U64 => ("tyrus_json_builder_add_u64", value.into_int_value().into()),
                other => {
                    return Err(format!(
                    "error: HTTP response schema field `{field}` uses unsupported type `{other}`"
                ));
                }
            };
        let i32_type = self.context.i32_type();
        let value_type = match transparent_codegen_type(ty) {
            Type::Str => self.string_abi_type(),
            Type::Bool => self.context.bool_type().into(),
            Type::F32 | Type::F64 => self.context.f64_type().into(),
            Type::Decimal => pointer.into(),
            Type::I32 | Type::I64 | Type::Isize | Type::U32 | Type::U64 | Type::Usize => {
                self.context.i64_type().into()
            }
            _ => unreachable!(),
        };
        let function = self.declare_libc_fn(
            runtime,
            &[pointer.into(), self.string_abi_type(), value_type],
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
        let Expr {
            kind: ExprKind::Ident(handler_name),
            ..
        } = &args[1]
        else {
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
            .into_struct_value();
        // The body's size is a field of the value, so there is nothing to
        // measure — and `Content-Length` now counts the bytes the body really
        // has rather than the bytes before its first NUL.
        let body_length = self.string_byte_len(body)?;
        let body_data = self.string_data_ptr(body)?;
        // `%.*s` writes exactly that many bytes, where `%s` would have stopped
        // at a terminator and disagreed with the `Content-Length` above.
        let body_precision = self
            .builder
            .build_int_truncate(body_length, i32_type, "body_length_precision")
            .map_err(|error| error.to_string())?;
        let response_format = self
            .builder
            .build_global_string_ptr(
                "HTTP/1.1 %d\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: %zu\r\nConnection: close\r\n\r\n%.*s",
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
                    body_precision.into(),
                    body_data.into(),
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

    /// Ends the process with a failure status when a native HTTP call reports
    /// one. The runtime writes the reason to stderr before returning, so this
    /// adds the exit code and nothing else: no `perror`, whose errno would
    /// describe an unrelated syscall.
    fn emit_http_exit_if_negative(
        &self,
        status: IntValue<'ctx>,
        label: &str,
    ) -> Result<(), String> {
        let current_function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: HTTP status check outside function")?;
        let failed_block = self
            .context
            .append_basic_block(current_function, &format!("{label}.failed"));
        let continue_block = self
            .context
            .append_basic_block(current_function, &format!("{label}.ok"));
        let failed = self
            .builder
            .build_int_compare(
                IntPredicate::SLT,
                status,
                self.context.i32_type().const_zero(),
                &format!("{label}.is_failure"),
            )
            .map_err(|error| error.to_string())?;
        self.builder
            .build_conditional_branch(failed, failed_block, continue_block)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(failed_block);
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

/// The message a rejected request channel reports. Naming the channel is what
/// separates "the body is not valid JSON" from "the query does not fit its
/// schema"; both used to say `Invalid request body`.
fn http_invalid_channel_message(channel: &str) -> String {
    format!("Invalid request {channel}")
}

fn http_response_schema_name(schema: &Type, status: u16) -> Option<String> {
    match transparent_codegen_type(schema) {
        Type::Named(name) => Some(name.clone()),
        Type::Union(members) => {
            let mut names =
                members
                    .iter()
                    .filter_map(|member| match transparent_codegen_type(member) {
                        Type::Named(name) => Some(name),
                        _ => None,
                    });
            let _ = status;
            names.next().cloned()
        }
        _ => None,
    }
}
