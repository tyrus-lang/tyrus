//! Native HTTP router and server emission.

use super::*;
use crate::core::promise_payload_type;
use tyrus_core::ast::ExprKind;
use tyrus_core::span::Span;

/// How one numeric `listen` option is written in the source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HttpServerOptionKind {
    /// A duration in words, such as `"30s"`.
    Duration,
    /// A byte size in words, such as `"32kib"`.
    ByteSize,
    /// A plain integer.
    Count,
    /// `true` or `false`.
    Flag,
}

/// One numeric field of the `HttpServerOptions` struct the runtime reads.
#[derive(Debug, Clone, Copy)]
struct HttpServerNumericOption {
    /// The field name as the program writes it in `listen` options.
    name: &'static str,
    kind: HttpServerOptionKind,
    /// A well-formed value, quoted back at the program when the literal has the
    /// wrong shape. Only used for the string-shaped kinds.
    example: &'static str,
}

/// The numeric options, in the order the runtime struct declares them.
///
/// This order is the ABI: field `n + 1` of the struct is entry `n` here, and
/// the runtime reads them positionally. `rateLimit` occupies two entries
/// because one source object lowers to two numbers.
const HTTP_SERVER_NUMERIC_OPTIONS: &[HttpServerNumericOption] = &[
    HttpServerNumericOption {
        name: "requestTimeout",
        kind: HttpServerOptionKind::Duration,
        example: "30s",
    },
    HttpServerNumericOption {
        name: "maxConcurrentRequests",
        kind: HttpServerOptionKind::Count,
        example: "1024",
    },
    HttpServerNumericOption {
        name: "shutdownTimeout",
        kind: HttpServerOptionKind::Duration,
        example: "10s",
    },
    HttpServerNumericOption {
        name: "headerTimeout",
        kind: HttpServerOptionKind::Duration,
        example: "10s",
    },
    HttpServerNumericOption {
        name: "maxHeaderSize",
        kind: HttpServerOptionKind::ByteSize,
        example: "32kb",
    },
    HttpServerNumericOption {
        name: "maxConnections",
        kind: HttpServerOptionKind::Count,
        example: "512",
    },
    HttpServerNumericOption {
        name: "keepAlive",
        kind: HttpServerOptionKind::Flag,
        example: "true",
    },
    HttpServerNumericOption {
        name: "logger",
        kind: HttpServerOptionKind::Flag,
        example: "true",
    },
];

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
                    // The same rule the checker used to give the handler its
                    // parameter type. These two agree field for field or the
                    // handler reads a channel through the wrong one.
                    ty: tyrus_core::http_body::request_channel_type(&schema.part, &schema.schema),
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
    global_max: Option<&'a Expr>,
    ban: Option<&'a Expr>,
    window_millis: i64,
    ban_window_millis: i64,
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
    let global_max = rate_limit
        .iter()
        .find(|(field, _)| field == "globalMax")
        .map(|(_, value)| value);
    let ban = rate_limit
        .iter()
        .find(|(field, _)| field == "ban")
        .map(|(_, value)| value);
    let ban_window_millis = rate_limit
        .iter()
        .find(|(field, _)| field == "banWindow")
        .and_then(|(_, value)| match value.kind() {
            ExprKind::StrLit(window) => tyrus_core::http_config::parse_time_window(window)
                .ok()?
                .as_millis()
                .try_into()
                .ok(),
            _ => None,
        })
        .unwrap_or(window_millis);
    Some(HttpRouteRateLimit {
        max,
        global_max,
        ban,
        window_millis,
        ban_window_millis,
    })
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
            "setCookies" if is_reply => self.emit_http_reply_set_cookies(object, args),
            "clearCookies" if is_reply => self.emit_http_reply_clear_cookies(object, args),
            "header" if is_reply => self.emit_http_reply_header(object, args, false),
            "appendHeader" if is_reply => self.emit_http_reply_header(object, args, true),
            "removeHeader" if is_reply => self.emit_http_reply_remove_header(object, args),
            "type" if is_reply => self.emit_http_reply_type(object, args),
            "status" => self.emit_http_reply_status(object, args),
            "stream" => self.emit_http_reply_writable_stream(object, args),
            "send" => self.emit_http_reply_send(object, args),
            _ => Err(format!("error: unsupported HttpReply method `{method}`")),
        })
    }

    /// Builds the resolved server options the runtime reads.
    ///
    /// `requestTimeout` is written as `"30s"` and crosses as milliseconds: the
    /// format is parsed here, beside `bodyLimit` and `rateLimit.timeWindow`, so
    /// there is one parser rather than one on each side that could disagree.
    /// `-1` marks a field the program left out.
    /// Emits `close()`, `closed()` and `port()` on a running server handle.
    ///
    /// The handle itself is never freed, exactly as the router it came from is
    /// never freed: both are process-lifetime objects, and `start` is not
    /// something a program calls in a loop.
    pub(super) fn emit_http_server_method(
        &mut self,
        object: &Expr,
        method: &str,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let server = self.emit_expr(object)?.into_pointer_value();
        let symbol = match method {
            "close" => "tyrus_http_server_close",
            "closed" => "tyrus_http_server_closed",
            "port" => "tyrus_http_server_port",
            _ => return Err(format!("error: unsupported HttpServer method `{method}`")),
        };
        let returns = if method == "port" {
            self.context.i32_type().into()
        } else {
            pointer.into()
        };
        let function = self.declare_libc_fn(symbol, &[pointer.into()], Some(returns));
        self.builder
            .build_call(function, &[server.into()], &format!("http_server_{method}"))
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or_else(|| format!("internal: `{method}` did not return a value"))
    }

    /// Lowers `listen` options into the `HttpServerOptions` the runtime reads.
    ///
    /// Every duration and byte size is parsed here, while the literal is still
    /// visible, so a malformed one is a compiler error instead of a server that
    /// starts without the limit the program asked for. The runtime never
    /// carries a second parser that could disagree with this one.
    ///
    /// The numeric fields are built from one table rather than a chain of
    /// `insert_value` calls per option. Both the "no options at all" case and
    /// the literal case walk the same table, so a field added to one cannot be
    /// forgotten in the other: that divergence is silent, and it shows up as a
    /// limit the runtime reads as garbage.
    fn emit_http_server_options(
        &mut self,
        options: Option<&Expr>,
    ) -> Result<PointerValue<'ctx>, String> {
        let i64_type = self.context.i64_type();
        let string_type = self.string_abi_type();
        let mut field_types: Vec<inkwell::types::BasicTypeEnum<'ctx>> = vec![string_type];
        let numeric: inkwell::types::BasicTypeEnum<'ctx> = i64_type.into();
        field_types.extend(std::iter::repeat_n(
            numeric,
            HTTP_SERVER_NUMERIC_OPTIONS.len(),
        ));
        field_types.push(string_type);
        field_types.push(string_type);
        let options_type = self.context.struct_type(&field_types, false);
        // Allocated in the current block, like the CORS options beside it: an
        // entry-block alloca here reorders around the handler wrappers this
        // call site has already emitted.
        let slot = self
            .builder
            .build_alloca(options_type, "http.server.options")
            .map_err(|error| error.to_string())?;
        self.builder
            .build_store(slot, options_type.const_zero())
            .map_err(|error| error.to_string())?;
        let fields = match options {
            Some(options) => {
                let ExprKind::ObjectLit(fields) = options.kind() else {
                    return Err(
                        "error: `listen` options must be an object literal so their formats can be validated"
                            .to_string(),
                    );
                };
                fields.as_slice()
            }
            // No options at all: every numeric field absent, which each one
            // reads as its own default.
            None => &[],
        };
        // `-1` is the absent marker for every numeric field. It is out of range
        // for all of them, which is what lets "not written" stay distinct from
        // any value a program could write, including zero.
        let mut numbers = vec![-1i64; HTTP_SERVER_NUMERIC_OPTIONS.len()];
        for (index, option) in HTTP_SERVER_NUMERIC_OPTIONS.iter().enumerate() {
            if let Some((_, value)) = fields.iter().find(|(name, _)| name == option.name) {
                numbers[index] = self.http_server_numeric_option(option, value)?;
            }
        }
        let host = match fields.iter().find(|(name, _)| name == "host") {
            Some((_, value)) => self.emit_expr_as(value, &Type::Str)?.into_struct_value(),
            None => self
                .const_string_abi("", "http.server.host")
                .into_struct_value(),
        };
        // An absent certificate is an empty path, not a null pointer: the
        // runtime tells "no TLS" from "TLS asked for" by the path being empty,
        // and an empty `TyrusString` is a value it can read without a branch on
        // the pointer.
        let (cert, key) = match fields.iter().find(|(name, _)| name == "tls") {
            Some((_, value)) => {
                let ExprKind::ObjectLit(tls) = value.kind() else {
                    return Err(
                        "error: `tls` must be an object literal like `{ cert: \"server.crt\", key: \"server.key\" }`"
                            .to_string(),
                    );
                };
                let mut path = |field: &str| -> Result<StructValue<'ctx>, String> {
                    let Some((_, value)) = tls.iter().find(|(name, _)| name == field) else {
                        return Err(format!("error: `tls.{field}` is required"));
                    };
                    Ok(self.emit_expr_as(value, &Type::Str)?.into_struct_value())
                };
                (path("cert")?, path("key")?)
            }
            None => (
                self.const_string_abi("", "http.server.tls.cert")
                    .into_struct_value(),
                self.const_string_abi("", "http.server.tls.key")
                    .into_struct_value(),
            ),
        };
        let mut value = self
            .builder
            .build_insert_value(
                options_type.const_zero(),
                host,
                0,
                "http.server.options.host",
            )
            .map_err(|error| error.to_string())?;
        for (index, number) in numbers.iter().enumerate() {
            value = self
                .builder
                .build_insert_value(
                    value,
                    i64_type.const_int(*number as u64, true),
                    (index + 1) as u32,
                    &format!(
                        "http.server.options.{}",
                        HTTP_SERVER_NUMERIC_OPTIONS[index].name
                    ),
                )
                .map_err(|error| error.to_string())?;
        }
        let cert_index = (HTTP_SERVER_NUMERIC_OPTIONS.len() + 1) as u32;
        let value = self
            .builder
            .build_insert_value(value, cert, cert_index, "http.server.options.tls_cert")
            .map_err(|error| error.to_string())?;
        let value = self
            .builder
            .build_insert_value(value, key, cert_index + 1, "http.server.options.tls_key")
            .map_err(|error| error.to_string())?;
        self.builder
            .build_store(slot, value.into_struct_value())
            .map_err(|error| error.to_string())?;
        Ok(slot)
    }

    /// Reads one numeric `listen` option from the literal that wrote it.
    fn http_server_numeric_option(
        &mut self,
        option: &HttpServerNumericOption,
        value: &Expr,
    ) -> Result<i64, String> {
        match option.kind {
            HttpServerOptionKind::Duration => {
                let ExprKind::StrLit(window) = value.kind() else {
                    return Err(format!(
                        "error: `{}` must be a string literal like `\"{}\"`",
                        option.name, option.example
                    ));
                };
                Ok(tyrus_core::http_config::parse_time_window(window)
                    .map_err(|reason| format!("error: {reason}"))?
                    .as_millis()
                    .try_into()
                    .unwrap_or(i64::MAX))
            }
            HttpServerOptionKind::ByteSize => {
                let ExprKind::StrLit(size) = value.kind() else {
                    return Err(format!(
                        "error: `{}` must be a string literal like `\"{}\"`",
                        option.name, option.example
                    ));
                };
                match tyrus_core::http_config::parse_body_limit(size)
                    .map_err(|reason| format!("error: {reason}"))?
                {
                    tyrus_core::http_config::BodyLimit::Bytes(bytes) => {
                        Ok(i64::try_from(bytes).unwrap_or(i64::MAX))
                    }
                    // The checker refuses `"off"` here; this is the same refusal
                    // for a path that reached codegen without it.
                    tyrus_core::http_config::BodyLimit::Off => Err(format!(
                        "error: `{}` cannot be `\"off\"`; an unbounded header block is what a slowloris client sends",
                        option.name
                    )),
                }
            }
            HttpServerOptionKind::Count => match value.kind() {
                ExprKind::IntLit(limit) => Ok(*limit as i64),
                _ => Err(format!(
                    "error: `{}` must be an integer literal",
                    option.name
                )),
            },
            HttpServerOptionKind::Flag => match value.kind() {
                ExprKind::BoolLit(flag) => Ok(i64::from(*flag)),
                _ => Err(format!(
                    "error: `{}` must be `true` or `false`",
                    option.name
                )),
            },
        }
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

    fn emit_http_reply_set_cookies(
        &mut self,
        object: &Expr,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let reply = self.emit_http_reply_receiver(object)?;
        self.emit_http_reply_set_cookies_on(reply, args)?;
        Ok(reply.into())
    }

    /// The list is borrowed by the runtime for the call: it reads every entry
    /// before writing any, and the array stays owned by the caller.
    fn emit_http_reply_set_cookies_on(
        &mut self,
        reply: PointerValue<'ctx>,
        args: &[Expr],
    ) -> Result<(), String> {
        let [cookies] = args else {
            return Err(format!(
                "error: `reply.setCookies` expects 1 argument(s), found {}",
                args.len()
            ));
        };
        let cookies_type = Type::Array(Box::new(Type::Named("HttpCookie".to_string())));
        let cookies = self.emit_expr_as(cookies, &cookies_type)?;
        let cookies_slot = self
            .builder
            .build_alloca(self.llvm_type(&cookies_type), "http.cookies")
            .map_err(|error| error.to_string())?;
        self.builder.build_store(cookies_slot, cookies).unwrap();
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let function = self.declare_libc_fn(
            "tyrus_http_reply_set_cookies",
            &[pointer.into(), pointer.into()],
            Some(self.context.i32_type().into()),
        );
        self.builder
            .build_call(
                function,
                &[reply.into(), cookies_slot.into()],
                "http.reply.set_cookies",
            )
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    fn emit_http_reply_clear_cookies(
        &mut self,
        object: &Expr,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let reply = self.emit_http_reply_receiver(object)?;
        self.emit_http_reply_clear_cookies_on(reply, args)?;
        Ok(reply.into())
    }

    fn emit_http_reply_clear_cookies_on(
        &mut self,
        reply: PointerValue<'ctx>,
        args: &[Expr],
    ) -> Result<(), String> {
        if !args.is_empty() {
            return Err(format!(
                "error: `reply.clearCookies` expects 0 argument(s), found {}",
                args.len()
            ));
        }
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let function = self.declare_libc_fn(
            "tyrus_http_reply_clear_cookies",
            &[pointer.into()],
            Some(self.context.i32_type().into()),
        );
        self.builder
            .build_call(function, &[reply.into()], "http.reply.clear_cookies")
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
            // A text body is the string, with no schema to serialize against
            // and nothing to validate: there are no fields to have rules.
            if schema == "TextBody" {
                let text = self.emit_expr_as(value, &Type::Str)?.into_struct_value();
                // The response outlives the handler and releases this body
                // itself, so it needs a reference of its own. Without one, a
                // body the handler owns is freed twice: once by the handler's
                // own cleanup on the way out, and again by `finalize_response`,
                // which read it in between. That read is a use-after-free, and
                // AddressSanitizer stopped the process in the middle of
                // answering the request, which is why the symptom was a route
                // that never replied rather than a crash anyone could place.
                //
                // Cheap enough to do unconditionally: a `string` shares its
                // buffer by counting, so this is an increment for an allocated
                // body and nothing at all for one over `.rodata`. The JSON path
                // below deliberately does not do this: the string it stores is
                // built for the response and has no other owner.
                let shared = self
                    .emit_string_clone(text, "http.reply.text.body")?
                    .into_struct_value();
                self.emit_http_reply_body(reply, shared, "text/plain; charset=utf-8")?;
                return Ok(self.context.i32_type().const_zero().into());
            }
            // Same for bytes: there is no schema to serialize against, and the
            // body is the array as it stands.
            if schema == "BytesBody" {
                let bytes = self
                    .emit_expr_as(value, &Type::Array(Box::new(Type::U8)))?
                    .into_struct_value();
                self.emit_http_reply_bytes_body(reply, bytes)?;
                return Ok(self.context.i32_type().const_zero().into());
            }
            if schema == "StreamBody" {
                let stream = self
                    .emit_expr_as(
                        value,
                        &Type::Apply {
                            name: "ReadableStream".to_string(),
                            args: vec![Type::Array(Box::new(Type::U8))],
                        },
                    )?
                    .into_pointer_value();
                self.emit_http_reply_stream_body(reply, stream)?;
                return Ok(self.context.i32_type().const_zero().into());
            }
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
            self.emit_http_response_error_if_invalid(
                valid,
                reply,
                500,
                "the response body does not satisfy the declared schema",
            );
            self.emit_http_schema_response_json(&schema, response)?
        } else {
            self.const_string_abi("", "http.reply.empty.body")
                .into_struct_value()
        };
        self.emit_http_reply_body(reply, body, "application/json; charset=utf-8")?;
        Ok(self.context.i32_type().const_zero().into())
    }

    /// Stores the body and the content type the route's declared response
    /// implies.
    ///
    /// Shared by the JSON and text paths so the two cannot drift into storing a
    /// body one way and a content type the other.
    fn emit_http_reply_body(
        &mut self,
        reply: PointerValue<'ctx>,
        body: StructValue<'ctx>,
        content_type: &str,
    ) -> Result<(), String> {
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
        self.emit_http_reply_content_type(reply, content_type)
    }

    /// Stores a binary body by handing the bytes to the runtime, which copies
    /// them into memory the response owns.
    ///
    /// The text and JSON paths store the value itself because a `string` says
    /// whether it owns its buffer, so the response can release one and leave
    /// the other alone. A `u8[]` says nothing of the sort, and the array a
    /// handler sends may be a local it still uses; the copy is what settles who
    /// frees what.
    fn emit_http_reply_bytes_body(
        &mut self,
        reply: PointerValue<'ctx>,
        bytes: StructValue<'ctx>,
    ) -> Result<(), String> {
        let array_type = self
            .llvm_type(&Type::Array(Box::new(Type::U8)))
            .into_struct_type();
        let slot = self.entry_alloca(array_type, "http.reply.bytes")?;
        self.builder.build_store(slot, bytes).unwrap();
        let data_ptr = self
            .builder
            .build_struct_gep(array_type, slot, 0, "http.reply.bytes.data.ptr")
            .map_err(|error| error.to_string())?;
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let data = self
            .builder
            .build_load(pointer, data_ptr, "http.reply.bytes.data")
            .map_err(|error| error.to_string())?;
        let length_ptr = self
            .builder
            .build_struct_gep(array_type, slot, 1, "http.reply.bytes.length.ptr")
            .map_err(|error| error.to_string())?;
        let length = self
            .builder
            .build_load(self.usize_type(), length_ptr, "http.reply.bytes.length")
            .map_err(|error| error.to_string())?;
        let function = self.declare_libc_fn(
            "tyrus_http_reply_bytes",
            &[pointer.into(), pointer.into(), self.usize_type().into()],
            Some(self.context.i32_type().into()),
        );
        self.builder
            .build_call(
                function,
                &[reply.into(), data.into(), length.into()],
                "http.reply.bytes.store",
            )
            .map_err(|error| error.to_string())?;
        self.emit_http_reply_content_type(reply, "application/octet-stream")
    }

    /// Transfers a retained readable stream to the HTTP runtime. The runtime
    /// drains it while the socket accepts bytes, so stream backpressure reaches
    /// the producer instead of accumulating the entire response in memory.
    fn emit_http_reply_stream_body(
        &mut self,
        reply: PointerValue<'ctx>,
        stream: PointerValue<'ctx>,
    ) -> Result<(), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let function = self.declare_libc_fn(
            "tyrus_http_reply_stream",
            &[pointer.into(), pointer.into()],
            Some(self.context.i32_type().into()),
        );
        self.builder
            .build_call(
                function,
                &[reply.into(), stream.into()],
                "http.reply.stream.store",
            )
            .map_err(|error| error.to_string())?;
        self.emit_http_reply_content_type(reply, "application/octet-stream")
    }

    /// Opens the response body before an async handler starts writing. The
    /// runtime gives Hyper the paired readable side immediately, so each write
    /// observes the socket's bounded demand instead of accumulating chunks in
    /// the handler frame.
    fn emit_http_reply_writable_stream(
        &mut self,
        object: &Expr,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if !args.is_empty() {
            return Err(format!(
                "error: `reply.stream` expects 0 argument(s), found {}",
                args.len()
            ));
        }
        let reply = self.emit_http_reply_receiver(object)?;
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let out = self.entry_alloca(pointer, "http.reply.writable_stream")?;
        self.builder
            .build_store(out, pointer.const_null())
            .map_err(|error| error.to_string())?;
        let function = self.declare_libc_fn(
            "tyrus_http_reply_writable_stream",
            &[pointer.into(), pointer.into()],
            Some(self.context.i32_type().into()),
        );
        self.builder
            .build_call(
                function,
                &[reply.into(), out.into()],
                "http.reply.writable_stream.open",
            )
            .map_err(|error| error.to_string())?;
        self.emit_http_reply_content_type(reply, "application/octet-stream")?;
        self.builder
            .build_load(pointer, out, "http.reply.writable_stream.value")
            .map_err(|error| error.to_string())
    }

    fn emit_http_reply_content_type(
        &mut self,
        reply: PointerValue<'ctx>,
        content_type: &str,
    ) -> Result<(), String> {
        let response_type = self
            .llvm_type(&Type::Named("HttpResponse".to_string()))
            .into_struct_type();
        let content_type = self.emit_optional_box(
            self.const_string_abi(content_type, "http.reply.content_type"),
            &Type::Str,
        )?;
        let content_type_ptr = self
            .builder
            .build_struct_gep(response_type, reply, 2, "http.reply.content_type.ptr")
            .map_err(|error| error.to_string())?;
        self.builder
            .build_store(content_type_ptr, content_type)
            .map_err(|error| error.to_string())?;
        Ok(())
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
                    | "setCookies"
                    | "clearCookies"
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
                "setCookies" => self.emit_http_reply_set_cookies_on(reply, args)?,
                "clearCookies" => self.emit_http_reply_clear_cookies_on(reply, args)?,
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
        let router = self
            .builder
            .build_call(function, &[], "http_router")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap();
        // Synchronous code only. An async frame owns its router through the
        // frame's own drop glue, and a pending registration there would be
        // swept at the end of the statement that made it, freeing a router the
        // frame still holds. `record_owned_native_result` already declines
        // inside an async function, but it declines by reading a counter that
        // means something else; saying so here keeps the two answers from
        // drifting apart.
        if self.async_results.is_empty() {
            self.record_owned_native_result(router, Type::Named("HttpRouter".to_string()));
        }
        Ok(router)
    }

    /// Lowers the `fetch` options into the struct the runtime reads.
    ///
    /// Built field by field rather than emitted as a value, because two of them
    /// are not values by the time the runtime sees them: `timeout` and
    /// `maxBodySize` are written as text and read here, during compilation,
    /// which is what keeps a second parser out of the runtime. That is also why
    /// the options are a literal at the call.
    pub(super) fn emit_fetch_options(
        &mut self,
        options: Option<&Expr>,
        verb_method: Option<&str>,
    ) -> Result<PointerValue<'ctx>, String> {
        // `fetch.post(url)` has no options object and still has a method, so
        // the object is optional here and the method arrives beside it.
        let empty: Vec<(String, Expr)> = Vec::new();
        let fields: &[(String, Expr)] = match options {
            None => &empty,
            Some(options) => {
                let ExprKind::ObjectLit(fields) = options.kind() else {
                    return Err(
                        "error: `fetch` options must be written out at the call, as in `{ method: \"POST\", timeout: \"10s\" }`"
                            .to_string(),
                    );
                };
                fields
            }
        };
        let options_type = Type::Named("FetchOptions".to_string());
        let struct_type = self.llvm_type(&options_type).into_struct_type();
        let mut value = struct_type.const_zero();
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());

        let boxed = |this: &mut Self, name: &str, ty: Type| -> Result<_, String> {
            match fields.iter().find(|(field, _)| field == name) {
                Some((_, expr)) => {
                    let inner = this.emit_expr_as(expr, &ty)?;
                    this.emit_optional_box(inner, &ty)
                }
                None => Ok(pointer.const_null()),
            }
        };
        if let Some(verb_method) = verb_method {
            let literal = self.const_string_abi(verb_method, "http.fetch.method");
            let boxed = self.emit_optional_box(literal, &Type::Str)?;
            value = self
                .builder
                .build_insert_value(value, boxed, 0, "http.fetch.method")
                .map_err(|error| error.to_string())?
                .into_struct_value();
        }
        for (index, (name, ty)) in [
            ("method", Type::Str),
            (
                "headers",
                Type::Array(Box::new(Type::Named("HttpHeader".to_string()))),
            ),
            ("body", Type::Str),
        ]
        .into_iter()
        .enumerate()
        {
            if index == 0 && verb_method.is_some() {
                continue;
            }
            let field = boxed(self, name, ty)?;
            value = self
                .builder
                .build_insert_value(value, field, index as u32, &format!("http.fetch.{name}"))
                .map_err(|error| error.to_string())?
                .into_struct_value();
        }

        let i64_type = self.context.i64_type();
        // `-1` is the option the program did not write, which is how the
        // runtime tells "no timeout asked for" from "a timeout of zero".
        let numbers: [(&str, i64); 3] = [
            (
                "timeout",
                match fields.iter().find(|(field, _)| field == "timeout") {
                    Some((_, value)) => {
                        let ExprKind::StrLit(text) = value.kind() else {
                            return Err(
                                "error: `fetch` option `timeout` must be a string literal like `\"10s\"`"
                                    .to_string(),
                            );
                        };
                        i64::try_from(
                            tyrus_core::http_config::parse_time_window(text)
                                .map_err(|reason| format!("error: {reason}"))?
                                .as_millis(),
                        )
                        .unwrap_or(i64::MAX)
                    }
                    None => -1,
                },
            ),
            (
                "maxBodySize",
                match fields.iter().find(|(field, _)| field == "maxBodySize") {
                    Some((_, value)) => {
                        let ExprKind::StrLit(text) = value.kind() else {
                            return Err(
                                "error: `fetch` option `maxBodySize` must be a string literal like `\"2mb\"`"
                                    .to_string(),
                            );
                        };
                        match tyrus_core::http_config::parse_body_limit(text)
                            .map_err(|reason| format!("error: {reason}"))?
                        {
                            tyrus_core::http_config::BodyLimit::Bytes(bytes) => {
                                i64::try_from(bytes).unwrap_or(i64::MAX)
                            }
                            tyrus_core::http_config::BodyLimit::Off => i64::MAX,
                        }
                    }
                    None => -1,
                },
            ),
            (
                "redirects",
                match fields.iter().find(|(field, _)| field == "redirects") {
                    Some((_, value)) => match value.kind() {
                        ExprKind::IntLit(number) => i64::try_from(*number).unwrap_or(i64::MAX),
                        ExprKind::UIntLit(number) => i64::try_from(*number).unwrap_or(i64::MAX),
                        _ => {
                            return Err(
                                "error: `fetch` option `redirects` must be an integer literal"
                                    .to_string(),
                            );
                        }
                    },
                    None => -1,
                },
            ),
        ];
        for (offset, (name, number)) in numbers.iter().enumerate() {
            value = self
                .builder
                .build_insert_value(
                    value,
                    i64_type.const_int(*number as u64, true),
                    (offset + 3) as u32,
                    &format!("http.fetch.{name}"),
                )
                .map_err(|error| error.to_string())?
                .into_struct_value();
        }
        // A streamed upload has its own field instead of overloading `body`:
        // text bodies remain the ordinary small-request path, while a handle
        // makes the progressive contract visible at the call site. Retain one
        // reference for the runtime before the local source can leave scope;
        // the runtime consumes that reference when it begins the request.
        let body_stream = match fields.iter().find(|(field, _)| field == "bodyStream") {
            Some((_, source)) => {
                let source = self
                    .emit_expr_as(
                        source,
                        &Type::Apply {
                            name: "ReadableStream".to_string(),
                            args: vec![Type::Array(Box::new(Type::U8))],
                        },
                    )?
                    .into_pointer_value();
                let retain = self.declare_libc_fn(
                    "tyrus_readable_stream_retain",
                    &[pointer.into()],
                    Some(pointer.into()),
                );
                self.builder
                    .build_call(retain, &[source.into()], "http.fetch.body_stream.retain")
                    .map_err(|error| error.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("internal: retaining fetch body stream returned nothing")?
                    .into_pointer_value()
            }
            None => pointer.const_null(),
        };
        value = self
            .builder
            .build_insert_value(value, body_stream, 6, "http.fetch.body_stream")
            .map_err(|error| error.to_string())?
            .into_struct_value();
        let slot = self.entry_alloca(struct_type, "http.fetch.options")?;
        self.builder
            .build_store(slot, value)
            .map_err(|error| error.to_string())?;
        Ok(slot)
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
        if method == "ws" {
            return self.emit_http_websocket_route(router, args);
        }
        if method == "docs" {
            return self.emit_http_docs(router, args);
        }
        if method == "onResponse" {
            let ExprKind::Ident(handler_name) = args[0].kind() else {
                return Err("error: HTTP response hooks must be named functions".to_string());
            };
            let callback = self.emit_http_response_hook_wrapper(handler_name)?;
            let function = self.declare_libc_fn(
                "tyrus_http_router_on_response",
                &[pointer.into(), pointer.into()],
                Some(i32_type.into()),
            );
            let status = self
                .builder
                .build_call(
                    function,
                    &[
                        router.into(),
                        callback.as_global_value().as_pointer_value().into(),
                    ],
                    "http_on_response",
                )
                .map_err(|error| error.to_string())?
                .try_as_basic_value()
                .basic()
                .ok_or("internal: onResponse did not return a status")?
                .into_int_value();
            self.emit_http_exit_if_negative(status, "http.on_response")?;
            return Ok(status.into());
        }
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
        if method == "csrf" {
            let options_type = Type::Named("CsrfOptions".to_string());
            let options = self.emit_expr_as(&args[0], &options_type)?;
            let options_slot = self
                .builder
                .build_alloca(self.llvm_type(&options_type), "csrf_options")
                .map_err(|error| error.to_string())?;
            self.builder
                .build_store(options_slot, options)
                .map_err(|error| error.to_string())?;
            let function = self.declare_libc_fn(
                "tyrus_http_router_csrf",
                &[pointer.into(), pointer.into()],
                Some(i32_type.into()),
            );
            let status = self
                .builder
                .build_call(function, &[router.into(), options_slot.into()], "http_csrf")
                .map_err(|error| error.to_string())?
                .try_as_basic_value()
                .basic()
                .ok_or("internal: csrf did not return a status")?
                .into_int_value();
            self.emit_http_exit_if_negative(status, "http.csrf")?;
            return Ok(status.into());
        }
        if method == "fetchPolicy" {
            let options_type = Type::Named("FetchPolicyOptions".to_string());
            let options = self.emit_expr_as(&args[0], &options_type)?;
            let options_slot = self
                .builder
                .build_alloca(self.llvm_type(&options_type), "fetch_policy_options")
                .map_err(|error| error.to_string())?;
            self.builder
                .build_store(options_slot, options)
                .map_err(|error| error.to_string())?;
            let function = self.declare_libc_fn(
                "tyrus_http_router_fetch_policy",
                &[pointer.into(), pointer.into()],
                Some(i32_type.into()),
            );
            let status = self
                .builder
                .build_call(
                    function,
                    &[router.into(), options_slot.into()],
                    "http_fetch_policy",
                )
                .map_err(|error| error.to_string())?
                .try_as_basic_value()
                .basic()
                .ok_or("internal: fetchPolicy did not return a status")?
                .into_int_value();
            // A rejected policy would leave every outgoing request unrestricted,
            // which is the outcome the setting exists to prevent.
            self.emit_http_exit_if_negative(status, "http.fetch_policy")?;
            return Ok(status.into());
        }
        if method == "rateLimit" {
            // Both halves are read at compile time, like a route's own limit
            // and like `bodyLimit`: the format is validated by the checker, so
            // the runtime never carries a second parser that could disagree
            // with it.
            let ExprKind::ObjectLit(fields) = args[0].kind() else {
                return Err(
                    "error: `rateLimit` must be an object literal like `{ max: 100, timeWindow: \"1 minute\" }`"
                        .to_string(),
                );
            };
            let Some((_, ExprKind::IntLit(max))) = fields
                .iter()
                .find(|(name, _)| name == "max")
                .map(|(name, value)| (name, value.kind()))
            else {
                return Err("error: `rateLimit.max` must be an integer literal".to_string());
            };
            let Some((_, ExprKind::StrLit(window))) = fields
                .iter()
                .find(|(name, _)| name == "timeWindow")
                .map(|(name, value)| (name, value.kind()))
            else {
                return Err(
                    "error: `rateLimit.timeWindow` must be a string literal like `\"1 minute\"`"
                        .to_string(),
                );
            };
            let global_max = match fields
                .iter()
                .find(|(name, _)| name == "globalMax")
                .map(|(_, value)| value.kind())
            {
                Some(ExprKind::IntLit(global_max)) => *global_max,
                Some(_) => {
                    return Err(
                        "error: `rateLimit.globalMax` must be an integer literal".to_string()
                    );
                }
                None => -1,
            };
            let window_millis = tyrus_core::http_config::parse_time_window(window)
                .map_err(|reason| format!("error: {reason}"))?
                .as_millis();
            let ban = match fields
                .iter()
                .find(|(name, _)| name == "ban")
                .map(|(_, value)| value.kind())
            {
                Some(ExprKind::IntLit(ban)) => *ban,
                Some(_) => {
                    return Err("error: `rateLimit.ban` must be an integer literal".to_string());
                }
                None => -1,
            };
            let ban_window_millis = match fields
                .iter()
                .find(|(name, _)| name == "banWindow")
                .map(|(_, value)| value.kind())
            {
                Some(ExprKind::StrLit(window)) => {
                    tyrus_core::http_config::parse_time_window(window)
                        .map_err(|reason| format!("error: {reason}"))?
                        .as_millis()
                }
                Some(_) => {
                    return Err("error: `rateLimit.banWindow` must be a string literal".to_string());
                }
                None => window_millis,
            };
            let i64_type = self.context.i64_type();
            let function = self.declare_libc_fn(
                "tyrus_http_router_rate_limit",
                &[
                    pointer.into(),
                    i64_type.into(),
                    i64_type.into(),
                    i64_type.into(),
                    i64_type.into(),
                    i64_type.into(),
                ],
                Some(i32_type.into()),
            );
            let status = self
                .builder
                .build_call(
                    function,
                    &[
                        router.into(),
                        i64_type
                            .const_int(i64::try_from(*max).unwrap_or(i64::MAX) as u64, true)
                            .into(),
                        i64_type
                            .const_int(
                                i64::try_from(window_millis).unwrap_or(i64::MAX) as u64,
                                true,
                            )
                            .into(),
                        i64_type
                            .const_int(i64::try_from(global_max).unwrap_or(i64::MAX) as u64, true)
                            .into(),
                        i64_type
                            .const_int(i64::try_from(ban).unwrap_or(i64::MAX) as u64, true)
                            .into(),
                        i64_type
                            .const_int(
                                i64::try_from(ban_window_millis).unwrap_or(i64::MAX) as u64,
                                true,
                            )
                            .into(),
                    ],
                    "http_rate_limit",
                )
                .map_err(|error| error.to_string())?
                .try_as_basic_value()
                .basic()
                .ok_or("internal: rateLimit did not return a status")?
                .into_int_value();
            // A rejected limit would leave the server with no limit at all,
            // which is the outcome the setting exists to prevent.
            self.emit_http_exit_if_negative(status, "http.rate_limit")?;
            return Ok(status.into());
        }
        if method == "trustedProxies" {
            let proxies_type = Type::Array(Box::new(Type::Str));
            let proxies = self.emit_expr_as(&args[0], &proxies_type)?;
            let proxies_slot = self
                .builder
                .build_alloca(self.llvm_type(&proxies_type), "http.trusted_proxies")
                .map_err(|error| error.to_string())?;
            self.builder.build_store(proxies_slot, proxies).unwrap();
            let identity_header = args
                .get(1)
                .map(|header| {
                    self.emit_expr_as(header, &Type::Str)
                        .map(|value| value.into_struct_value())
                })
                .transpose()?;
            let identity_header_slot = identity_header
                .map(|header| {
                    let slot = self
                        .builder
                        .build_alloca(
                            self.llvm_type(&Type::Str),
                            "http.trusted_proxy_identity_header",
                        )
                        .map_err(|error| error.to_string())?;
                    self.builder.build_store(slot, header).unwrap();
                    Ok::<_, String>(slot)
                })
                .transpose()?;
            let function = self.declare_libc_fn(
                "tyrus_http_router_trusted_proxies",
                &[pointer.into(), pointer.into(), pointer.into()],
                Some(i32_type.into()),
            );
            let status = self
                .builder
                .build_call(
                    function,
                    &[
                        router.into(),
                        proxies_slot.into(),
                        identity_header_slot
                            .map(|slot| slot.into())
                            .unwrap_or_else(|| pointer.const_null().into()),
                    ],
                    "http_trusted_proxies",
                )
                .map_err(|error| error.to_string())?
                .try_as_basic_value()
                .basic()
                .ok_or("internal: trustedProxies did not return a status")?
                .into_int_value();
            // A rejected list would leave every client behind the proxy sharing
            // one rate limit bucket, which is the failure this setting exists
            // to prevent, so it is not something to continue past.
            self.emit_http_exit_if_negative(status, "http.trusted_proxies")?;
            return Ok(status.into());
        }
        if method == "start" {
            let port = self.emit_expr_as(&args[0], &Type::I32)?.into_int_value();
            let options_slot = self.emit_http_server_options(args.get(1))?;
            let function = self.declare_libc_fn(
                "tyrus_http_router_start",
                &[pointer.into(), i32_type.into(), pointer.into()],
                Some(pointer.into()),
            );
            let handle = self
                .builder
                .build_call(
                    function,
                    &[router.into(), port.into(), options_slot.into()],
                    "http_start",
                )
                .map_err(|error| error.to_string())?
                .try_as_basic_value()
                .basic()
                .ok_or("internal: start did not return a server handle")?;
            // The bind failed exactly when the handle is null, and the reason
            // is already in the runtime's pending slot.
            self.guard_http_runtime_error()?;
            return Ok(handle);
        }
        if method == "listen" {
            let port = self.emit_expr_as(&args[0], &Type::I32)?.into_int_value();
            let options_slot = self.emit_http_server_options(args.get(1))?;
            let function = self.declare_libc_fn(
                "tyrus_http_router_listen",
                &[pointer.into(), i32_type.into(), pointer.into()],
                Some(i32_type.into()),
            );
            let status = self
                .builder
                .build_call(
                    function,
                    &[router.into(), port.into(), options_slot.into()],
                    "http_listen",
                )
                .unwrap()
                .try_as_basic_value()
                .basic()
                .unwrap()
                .into_int_value();
            // A server that could not bind has not done what the program
            // asked, and the reasons are ones a program can act on: the port
            // is taken, or it is privileged. The runtime leaves the reason in
            // its pending-error slot and this raises it as `HttpError`, so the
            // caller chooses between another port and giving up.
            self.guard_http_runtime_error()?;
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
        let (
            rate_limit_max,
            rate_limit_window_millis,
            rate_limit_global_max,
            rate_limit_ban,
            rate_limit_ban_window_millis,
        ) = match &route.rate_limit {
            Some(rate_limit) => (
                self.emit_expr_as(rate_limit.max, &Type::I64)?
                    .into_int_value(),
                i64_type.const_int(rate_limit.window_millis as u64, false),
                match rate_limit.global_max {
                    Some(global_max) => self.emit_expr_as(global_max, &Type::I64)?.into_int_value(),
                    None => i64_type.const_int((-1_i64) as u64, true),
                },
                match rate_limit.ban {
                    Some(ban) => self.emit_expr_as(ban, &Type::I64)?.into_int_value(),
                    None => i64_type.const_int((-1_i64) as u64, true),
                },
                if rate_limit.ban.is_some() {
                    i64_type.const_int(rate_limit.ban_window_millis as u64, false)
                } else {
                    i64_type.const_int((-1_i64) as u64, true)
                },
            ),
            None => (
                i64_type.const_int((-1_i64) as u64, true),
                i64_type.const_int((-1_i64) as u64, true),
                i64_type.const_int((-1_i64) as u64, true),
                i64_type.const_int((-1_i64) as u64, true),
                i64_type.const_int((-1_i64) as u64, true),
            ),
        };
        let (pre_handlers_ptr, pre_handlers_len) = self.emit_http_pre_handlers(&route)?;
        let params = if path.is_some() {
            // (router, path, callback, body_limit, rate_limit_max,
            //  rate_limit_window_millis, rate_limit_global_max, rate_limit_ban,
            //  rate_limit_ban_window_millis, route_flags,
            //  pre_handlers, pre_handlers_len)
            vec![
                pointer.into(),
                self.string_abi_type(),
                pointer.into(),
                i64_type.into(),
                i64_type.into(),
                i64_type.into(),
                i64_type.into(),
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
            values.push(rate_limit_global_max.into());
            values.push(rate_limit_ban.into());
            values.push(rate_limit_ban_window_millis.into());
            let body_schema = route
                .contract
                .request_schemas
                .iter()
                .find(|schema| schema.part == "body")
                .map(|schema| schema.schema.as_str());
            // Bit 0 says the route reads a JSON body and bit 1 a multipart one,
            // which is what lets the runtime answer `415` to content in another
            // format instead of handing it to a parser that can only report it
            // as bad data. A route reading raw text or raw bytes sets neither:
            // it has no format to disagree with the sender about, so refusing a
            // content type would refuse exactly the requests it exists to
            // accept. Multipart is the opposite case, and needs the header even
            // to find the boundary.
            let route_flags = match body_schema {
                Some(tyrus_core::http_body::MULTIPART_BODY) => 2i64,
                Some(tyrus_core::http_body::STREAM_BODY) => 4i64,
                Some(schema) if !tyrus_core::http_body::is_shapeless_body(schema) => 1i64,
                _ => 0i64,
            };
            values.push(i64_type.const_int(route_flags as u64, true).into());
            values.push(pre_handlers_ptr.into());
            values.push(usize_type.const_int(pre_handlers_len as u64, false).into());
        } else {
            values.push(pre_handlers_ptr.into());
            values.push(usize_type.const_int(pre_handlers_len as u64, false).into());
        }
        let status = self
            .builder
            .build_call(function, &values, "http_route")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap();
        if let (Some(ExprKind::StrLit(route_path)), Some(_)) =
            (args.first().map(|path| path.kind()), path)
        {
            self.emit_http_route_description(router, method, route_path, &route.contract)?;
        }
        Ok(status)
    }

    /// Hands the runtime this route's OpenAPI description, built from the same
    /// contract the checker validated. The router keeps it for `app.docs()`,
    /// whether that call comes before the route or after it.
    fn emit_http_route_description(
        &mut self,
        router: PointerValue<'ctx>,
        method: &str,
        route_path: &str,
        contract: &HttpRouteContract,
    ) -> Result<(), String> {
        let fragment = {
            let tables = tyrus_core::openapi::SchemaTables {
                interfaces: &self.interfaces,
                enums: &self.enums,
            };
            let description = tyrus_core::openapi::RouteDescription {
                method,
                path: route_path,
                request: contract
                    .request_schemas
                    .iter()
                    .map(|schema| (schema.part.as_str(), schema.schema.as_str()))
                    .collect(),
                responses: contract.responses.clone(),
            };
            tyrus_core::openapi::route_fragment(&description, &tables)
        };
        let fragment = self
            .emit_expr_as(&Expr::synthetic(ExprKind::StrLit(fragment)), &Type::Str)?
            .into_struct_value();
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let function = self.declare_libc_fn(
            "tyrus_http_router_describe",
            &[pointer.into(), self.string_abi_type()],
            Some(self.context.i32_type().into()),
        );
        self.builder
            .build_call(function, &[router.into(), fragment.into()], "http_describe")
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    /// `app.docs({ path?, title?, version?, description?, auth?, css?, preHandler? })`.
    fn emit_http_docs(
        &mut self,
        router: PointerValue<'ctx>,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let fields: &[(String, Expr)] = match args.first().map(|options| options.kind()) {
            Some(ExprKind::ObjectLit(fields)) => fields,
            Some(_) => return Err("error: `docs` options must be an object literal".to_string()),
            None => &[],
        };
        let field = |name: &str| {
            fields
                .iter()
                .find(|(field, _)| field == name)
                .map(|(_, value)| value)
        };
        // A null string is an omitted option; the runtime fills in its default.
        let mut strings = Vec::with_capacity(6);
        for name in ["path", "title", "version", "description", "css"] {
            let value = match field(name) {
                Some(value) => (
                    self.emit_expr_as(value, &Type::Str)?.into_struct_value(),
                    Some(value),
                ),
                None => (
                    self.llvm_type(&Type::Str).into_struct_type().const_zero(),
                    None,
                ),
            };
            strings.push(value);
        }
        let pre_handler_names: Vec<&str> = match field("preHandler").map(|value| value.kind()) {
            Some(ExprKind::ArrayLit(handlers)) => handlers
                .iter()
                .filter_map(|handler| match handler.kind() {
                    ExprKind::Ident(name) => Some(name.as_str()),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        };
        let (pre_handlers, pre_handlers_len) =
            self.emit_http_pre_handler_table(&pre_handler_names)?;
        // The checker accepted `auth` only as a literal, so its description is
        // known now and travels as static text.
        let auth = match field("auth").and_then(tyrus_core::openapi::docs_auth_description) {
            Some(description) => self
                .emit_expr_as(&Expr::synthetic(ExprKind::StrLit(description)), &Type::Str)?
                .into_struct_value(),
            None => self.llvm_type(&Type::Str).into_struct_type().const_zero(),
        };
        // Every text option travels behind one pointer, laid out as the
        // runtime's `DocsOptions`. By value, the fourth string started with a
        // single argument register left, and the runtime read the ones after
        // it from other stack slots than this call wrote them to.
        let string_type = self.string_abi_type();
        let options_type = self.context.struct_type(&[string_type; 6], false);
        let options = self
            .builder
            .build_alloca(options_type, "http.docs.options")
            .map_err(|error| error.to_string())?;
        let values = [
            strings[0].0,
            strings[1].0,
            strings[2].0,
            strings[3].0,
            auth,
            strings[4].0,
        ];
        for (index, value) in values.into_iter().enumerate() {
            let slot = self
                .builder
                .build_struct_gep(options_type, options, index as u32, "http.docs.option")
                .map_err(|error| error.to_string())?;
            self.builder
                .build_store(slot, value)
                .map_err(|error| error.to_string())?;
        }
        let usize_type = self.usize_type();
        let i32_type = self.context.i32_type();
        let function = self.declare_libc_fn(
            "tyrus_http_router_docs",
            &[
                pointer.into(),
                pointer.into(),
                pointer.into(),
                usize_type.into(),
            ],
            Some(i32_type.into()),
        );
        let status = self
            .builder
            .build_call(
                function,
                &[
                    router.into(),
                    options.into(),
                    pre_handlers.into(),
                    usize_type.const_int(pre_handlers_len as u64, false).into(),
                ],
                "http_docs",
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: docs did not return a status")?
            .into_int_value();
        self.emit_http_exit_if_negative(status, "http.docs")?;
        // The runtime copied every option into the route.
        for (value, expression) in strings {
            if let Some(expression) = expression {
                self.emit_native_string_argument_release(value, expression)?;
            }
        }
        Ok(status.into())
    }

    /// Emits the per-route `preHandler` array and returns a pointer to it plus its
    /// length. Routes without a `preHandler` field get a null pointer / zero length.
    fn emit_http_pre_handlers(
        &mut self,
        route: &HttpRouteOptions,
    ) -> Result<(PointerValue<'ctx>, usize), String> {
        let names = route.pre_handlers.clone();
        self.emit_http_pre_handler_table(&names)
    }

    /// The native table of `preHandler` callbacks, and its length. Routes
    /// without any get a null pointer and zero.
    fn emit_http_pre_handler_table(
        &mut self,
        names: &[&str],
    ) -> Result<(PointerValue<'ctx>, usize), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        if names.is_empty() {
            return Ok((pointer.const_null(), 0));
        }
        let mut callbacks = Vec::with_capacity(names.len());
        for handler_name in names {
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

    /// Adapts a named `HttpAccessLog => void` function to the native response
    /// hook ABI. The access event exists only for this call, so the wrapper
    /// passes it by value and cannot let a borrowed runtime record escape.
    /// `app.ws(path, { handler, origins?, subprotocols?, maxMessageBytes? })`.
    fn emit_http_websocket_route(
        &mut self,
        router: PointerValue<'ctx>,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let i32_type = self.context.i32_type();
        let i64_type = self.context.i64_type();
        let [path, options] = args else {
            return Err(format!(
                "error: `ws` expects 2 argument(s), found {}",
                args.len()
            ));
        };
        let ExprKind::ObjectLit(fields) = options.kind() else {
            return Err("error: `ws` route options must be an object literal".to_string());
        };
        let field = |name: &str| {
            fields
                .iter()
                .find(|(field, _)| field == name)
                .map(|(_, value)| value)
        };
        let handler =
            field("handler").ok_or("error: `ws` route options must include a `handler` field")?;
        let handler = match handler.kind() {
            ExprKind::Ident(handler_name) => self.http_websocket_named_handler(handler_name)?,
            ExprKind::ArrowFn {
                is_async,
                params,
                ret_type,
                body,
                ..
            } => self.emit_http_websocket_inline_handler(*is_async, params, ret_type, body)?,
            _ => {
                return Err(
                    "error: a WebSocket route handler must be a function identifier or inline arrow function"
                        .to_string(),
                )
            }
        };
        let callback = self.emit_http_websocket_callback(handler)?;
        let path = self.emit_expr_as(path, &Type::Str)?.into_struct_value();
        let string_array = Type::Array(Box::new(Type::Str));
        type ListArgument<'ctx> = (PointerValue<'ctx>, Option<BasicValueEnum<'ctx>>);
        let list_slot = |this: &mut Self, name: &str| -> Result<ListArgument<'ctx>, String> {
            let Some(value) = field(name) else {
                return Ok((pointer.const_null(), None));
            };
            let value = this.emit_expr_as(value, &string_array)?;
            let slot = this
                .builder
                .build_alloca(this.llvm_type(&string_array), &format!("http.ws.{name}"))
                .map_err(|error| error.to_string())?;
            this.builder
                .build_store(slot, value)
                .map_err(|error| error.to_string())?;
            Ok((slot, Some(value)))
        };
        let (origins, origins_value) = list_slot(self, "origins")?;
        let (protocols, protocols_value) = list_slot(self, "subprotocols")?;
        let pre_handler_names: Vec<&str> = match field("preHandler").map(|value| value.kind()) {
            Some(ExprKind::ArrayLit(handlers)) => handlers
                .iter()
                .filter_map(|handler| match handler.kind() {
                    ExprKind::Ident(name) => Some(name.as_str()),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        };
        let (pre_handlers, pre_handlers_len) =
            self.emit_http_pre_handler_table(&pre_handler_names)?;
        let usize_type = self.usize_type();
        // A route's own limit replaces the server-wide one, as it does for an
        // HTTP route; `-1` is an omitted limit.
        let (
            rate_limit_max,
            rate_limit_window_millis,
            rate_limit_global_max,
            rate_limit_ban,
            rate_limit_ban_window_millis,
        ) = match http_route_rate_limit(fields) {
            Some(rate_limit) => (
                self.emit_expr_as(rate_limit.max, &Type::I64)?
                    .into_int_value(),
                i64_type.const_int(rate_limit.window_millis as u64, false),
                match rate_limit.global_max {
                    Some(global_max) => self.emit_expr_as(global_max, &Type::I64)?.into_int_value(),
                    None => i64_type.const_int((-1_i64) as u64, true),
                },
                match rate_limit.ban {
                    Some(ban) => self.emit_expr_as(ban, &Type::I64)?.into_int_value(),
                    None => i64_type.const_int((-1_i64) as u64, true),
                },
                if rate_limit.ban.is_some() {
                    i64_type.const_int(rate_limit.ban_window_millis as u64, false)
                } else {
                    i64_type.const_int((-1_i64) as u64, true)
                },
            ),
            None => (
                i64_type.const_int((-1_i64) as u64, true),
                i64_type.const_int((-1_i64) as u64, true),
                i64_type.const_int((-1_i64) as u64, true),
                i64_type.const_int((-1_i64) as u64, true),
                i64_type.const_int((-1_i64) as u64, true),
            ),
        };
        let max_message_bytes = match field("maxMessageBytes") {
            Some(value) => self.emit_expr_as(value, &Type::I64)?.into_int_value(),
            None => i64_type.const_int((-1_i64) as u64, true),
        };
        let function = self.declare_libc_fn(
            "tyrus_http_router_ws",
            &[
                pointer.into(),
                self.string_abi_type(),
                pointer.into(),
                pointer.into(),
                pointer.into(),
                i64_type.into(),
                pointer.into(),
                usize_type.into(),
                i64_type.into(),
                i64_type.into(),
                i64_type.into(),
                i64_type.into(),
                i64_type.into(),
            ],
            Some(i32_type.into()),
        );
        let status = self
            .builder
            .build_call(
                function,
                &[
                    router.into(),
                    path.into(),
                    callback.as_global_value().as_pointer_value().into(),
                    origins.into(),
                    protocols.into(),
                    max_message_bytes.into(),
                    pre_handlers.into(),
                    usize_type.const_int(pre_handlers_len as u64, false).into(),
                    rate_limit_max.into(),
                    rate_limit_window_millis.into(),
                    rate_limit_global_max.into(),
                    rate_limit_ban.into(),
                    rate_limit_ban_window_millis.into(),
                ],
                "http_ws",
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: ws did not return a status")?
            .into_int_value();
        self.emit_http_exit_if_negative(status, "http.ws")?;
        // The runtime copied both lists into the route, so a list written at
        // the call has no reader left once the route is registered.
        for (name, value) in [
            ("origins", origins_value),
            ("subprotocols", protocols_value),
        ] {
            if let (Some(value), Some(expression)) = (value, field(name)) {
                self.emit_async_cleanup_source_expression(value, &string_array, expression)?;
            }
        }
        // The upgrade appears in `app.docs()` like any other route.
        if let Some(ExprKind::StrLit(route_path)) = args.first().map(|path| path.kind()) {
            let fragment = tyrus_core::openapi::websocket_fragment(route_path);
            let fragment = self
                .emit_expr_as(&Expr::synthetic(ExprKind::StrLit(fragment)), &Type::Str)?
                .into_struct_value();
            let describe = self.declare_libc_fn(
                "tyrus_http_router_describe",
                &[pointer.into(), self.string_abi_type()],
                Some(i32_type.into()),
            );
            self.builder
                .build_call(
                    describe,
                    &[router.into(), fragment.into()],
                    "http_ws_describe",
                )
                .map_err(|error| error.to_string())?;
        }
        Ok(status.into())
    }

    fn http_websocket_named_handler(
        &self,
        handler_name: &str,
    ) -> Result<FunctionValue<'ctx>, String> {
        let handler =
            self.fns.get(handler_name).copied().ok_or_else(|| {
                format!("error: WebSocket handler `{handler_name}` was not found")
            })?;
        let (params, ret) = self
            .fn_signatures
            .get(handler_name)
            .cloned()
            .ok_or_else(|| format!("error: WebSocket handler `{handler_name}` was not found"))?;
        let takes_socket = matches!(
            params.as_slice(),
            [parameter] if matches!(transparent_codegen_type(parameter), Type::Named(name) if name == "WebSocket")
        );
        let returns_void_promise = promise_payload_type(&ret)
            .is_some_and(|payload| matches!(transparent_codegen_type(payload), Type::Void));
        if !takes_socket || !returns_void_promise || !self.async_functions.contains(handler_name) {
            return Err(format!(
                "error: WebSocket handler `{handler_name}` must be `async` and accept `(socket: WebSocket)`, returning `Promise<void>`"
            ));
        }
        Ok(handler)
    }

    /// Lifts an inline `async (socket: WebSocket): Promise<void> => { ... }` into
    /// a function of its own, exactly as an inline HTTP handler is lifted.
    fn emit_http_websocket_inline_handler(
        &mut self,
        is_async: bool,
        params: &[Param],
        ret_type: &Type,
        body: &[Stmt],
    ) -> Result<FunctionValue<'ctx>, String> {
        if !is_async || params.len() != 1 {
            return Err(
                "error: an inline WebSocket handler must be `async (socket: WebSocket): Promise<void> => { ... }`"
                    .to_string(),
            );
        }
        let symbol = format!("__tyrus_http_websocket_handler_{}", self.arrow_fn_count);
        self.arrow_fn_count += 1;
        let response_ty = if matches!(ret_type, Type::Infer) {
            Type::Apply {
                name: "Promise".to_string(),
                args: vec![Type::Void],
            }
        } else {
            self.resolve_type(ret_type)
        };
        let mut resolved_params = params.to_vec();
        resolved_params[0].ty = Type::Named("WebSocket".to_string());
        self.forward_declare_fn(&symbol, &resolved_params, &response_ty);
        self.async_functions.insert(symbol.clone());
        // The same stacks an inline HTTP handler swaps, for the same reason: the
        // route is registered from inside another function, whose blocks and
        // owned values must not leak into this body.
        let previous_block = self.builder.get_insert_block();
        let previous_owned_native =
            std::mem::replace(&mut self.owned_native_vars, vec![HashMap::new()]);
        let previous_native_results = std::mem::take(&mut self.pending_owned_native_results);
        let previous_for_of_iterables = std::mem::take(&mut self.for_of_iterable_cleanups);
        let emitted = self.emit_async_function(&symbol, &resolved_params, &response_ty, body);
        self.owned_native_vars = previous_owned_native;
        self.pending_owned_native_results = previous_native_results;
        self.for_of_iterable_cleanups = previous_for_of_iterables;
        if let Some(block) = previous_block {
            self.builder.position_at_end(block);
        }
        emitted?;
        self.fns
            .get(&symbol)
            .copied()
            .ok_or_else(|| "internal: inline WebSocket handler was not emitted".to_string())
    }

    /// The C callback the runtime calls with a borrowed socket. The handler's
    /// async frame retains the socket it stores, so the runtime's reference can
    /// be released once the returned Promise settles.
    fn emit_http_websocket_callback(
        &mut self,
        handler: FunctionValue<'ctx>,
    ) -> Result<FunctionValue<'ctx>, String> {
        let handler_name = handler.get_name().to_string_lossy().into_owned();
        let wrapper_name = format!("__tyrus_http_websocket_callback_{handler_name}");
        if let Some(wrapper) = self.module.get_function(&wrapper_name) {
            return Ok(wrapper);
        }
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let wrapper = self.module.add_function(
            &wrapper_name,
            pointer.fn_type(&[pointer.into()], false),
            None,
        );
        let previous_block = self.builder.get_insert_block();
        let result = (|| -> Result<(), String> {
            let entry = self.context.append_basic_block(wrapper, "entry");
            self.builder.position_at_end(entry);
            let socket = wrapper
                .get_nth_param(0)
                .ok_or("internal: WebSocket callback has no socket")?;
            let promise = self
                .builder
                .build_call(handler, &[socket.into()], "websocket_handler")
                .map_err(|error| error.to_string())?
                .try_as_basic_value()
                .basic()
                .ok_or("internal: WebSocket handler did not return a Promise")?;
            self.builder
                .build_return(Some(&promise))
                .map_err(|error| error.to_string())?;
            Ok(())
        })();
        if let Some(block) = previous_block {
            self.builder.position_at_end(block);
        }
        result?;
        Ok(wrapper)
    }

    fn emit_http_response_hook_wrapper(
        &mut self,
        handler_name: &str,
    ) -> Result<FunctionValue<'ctx>, String> {
        let wrapper_name = format!("__tyrus_http_response_hook_{handler_name}");
        if let Some(wrapper) = self.module.get_function(&wrapper_name) {
            return Ok(wrapper);
        }
        let handler =
            self.fns.get(handler_name).copied().ok_or_else(|| {
                format!("error: HTTP response hook `{handler_name}` was not found")
            })?;
        let (params, ret) = self
            .fn_signatures
            .get(handler_name)
            .cloned()
            .ok_or_else(|| format!("error: HTTP response hook `{handler_name}` was not found"))?;
        if params != vec![Type::Named("HttpAccessLog".to_string())] || ret != Type::Void {
            return Err(format!(
                "error: HTTP response hook `{handler_name}` must accept `HttpAccessLog` and return `void`"
            ));
        }
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let function_type = self.context.void_type().fn_type(&[pointer.into()], false);
        let wrapper = self.module.add_function(&wrapper_name, function_type, None);
        let previous_block = self.builder.get_insert_block();
        let result = (|| -> Result<(), String> {
            let entry = self.context.append_basic_block(wrapper, "entry");
            self.builder.position_at_end(entry);
            let access_pointer = wrapper.get_nth_param(0).unwrap().into_pointer_value();
            let access_type = self.llvm_type(&Type::Named("HttpAccessLog".to_string()));
            let access = self
                .builder
                .build_load(access_type, access_pointer, "access")
                .map_err(|error| error.to_string())?;
            self.builder
                .build_call(handler, &[access.into()], "response_hook")
                .map_err(|error| error.to_string())?;
            self.builder
                .build_return(None)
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
        // Exactly two, never one. A handler that took only a request returned
        // its response instead of sending it, and that shape has been refused
        // by the type checker (`E3108`) since the reply became the only way to
        // answer. What remained here was the machinery to compile it, which
        // nothing could reach: a second way to lower a route, kept alive by
        // nobody, quietly diverging from the one that runs.
        if params.len() != 2 {
            return Err(
                "internal: an inline HTTP handler reaching code generation takes `(request, reply)`"
                    .to_string(),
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
        let ParamPattern::Name(reply_name) = &params[1].pattern else {
            return Err(
                "error: inline HTTP handler reply parameter must be a simple name".to_string(),
            );
        };
        let reply_name = reply_name.clone();
        let reply_ty = if matches!(params[1].ty, Type::Infer) {
            contract.reply_type()
        } else {
            self.resolve_type(&params[1].ty)
        };
        // A handler answers through the reply, so it returns nothing. The route
        // still says what each status carries; that is read from `response`, not
        // from the handler's return type.
        let response_ty = if matches!(ret_type, Type::Infer) {
            Type::Void
        } else {
            self.resolve_type(ret_type)
        };
        let param_types = vec![request_ty.clone(), reply_ty.clone()];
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
            // Emitting a function leaves the builder inside it. The synchronous
            // path below restores the caller's block for that reason, and this
            // one has to as well: the route is registered from inside another
            // function, so everything after this call, the `router.get` call,
            // `listen`, the caller's own return, was being appended to the
            // handler instead, which is invalid IR that names values from a
            // different function.
            let previous_block = self.builder.get_insert_block();
            // The ownership stacks are swapped for the same reason the block is
            // restored, and the synchronous path below already does it: a value
            // the *caller* owns lives in another LLVM function, so a release
            // emitted from inside this body names a value from somewhere else.
            // The synchronous path has had this since inline handlers existed;
            // this one never got it, and the moment anything the caller owned
            // was live across a route registration the handler came out with
            // `Referring to an instruction in another function` in it.
            let previous_owned_native =
                std::mem::replace(&mut self.owned_native_vars, vec![HashMap::new()]);
            let previous_native_results = std::mem::take(&mut self.pending_owned_native_results);
            let previous_for_of_iterables = std::mem::take(&mut self.for_of_iterable_cleanups);
            let emitted = self.emit_async_function(&symbol, &resolved_params, &response_ty, body);
            self.owned_native_vars = previous_owned_native;
            self.pending_owned_native_results = previous_native_results;
            self.for_of_iterable_cleanups = previous_for_of_iterables;
            if let Some(block) = previous_block {
                self.builder.position_at_end(block);
            }
            emitted?;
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
        // that release here is a cross-function reference, invalid IR, the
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
        // This body is a plain function even when the code registering the
        // route is an `async` one, so it must not see the enclosing frame's
        // promise. Left visible, a `return` here settled the *caller's* result:
        // `tyrus_promise_fulfill` on an argument belonging to another function,
        // which LLVM rejects outright. The shape that hit it was a route with a
        // JSON response schema registered from an `async` function, and it
        // failed to compile at all.
        let previous_async_results = std::mem::take(&mut self.async_results);

        let result = (|| -> Result<(), String> {
            let entry = self.context.append_basic_block(function, "entry");
            self.builder.position_at_end(entry);
            self.push_scope();
            self.return_types.push(response_ty.clone());
            self.push_throw_frame(Vec::new());
            let alloca = self
                .builder
                .build_alloca(self.llvm_type(&request_ty), param_name)
                .unwrap();
            let value = function.get_nth_param(0).unwrap();
            self.builder.build_store(alloca, value).unwrap();
            self.store_var(param_name, alloca, request_ty.clone());
            let alloca = self
                .builder
                .build_alloca(self.llvm_type(&reply_ty), &reply_name)
                .unwrap();
            let value = function.get_nth_param(1).unwrap();
            self.builder.build_store(alloca, value).unwrap();
            self.store_var(&reply_name, alloca, reply_ty.clone());
            for stmt in body {
                self.emit_stmt(stmt, function)?;
            }
            if self
                .builder
                .get_insert_block()
                .and_then(|block| block.get_terminator())
                .is_none()
            {
                // The same duty a named function performs before falling off
                // its own end, and the one this path skipped: a handler that
                // ends without writing `return` still leaves its scope, and
                // what that scope owns has to go with it. Without this every
                // `.copy()` in an inline handler leaked, once per request, for
                // the life of the server. An explicit `return` was never
                // affected, because that goes through the statement that
                // already cleans up.
                self.emit_owned_closure_cleanups(None)?;
                if matches!(response_ty, Type::Void) {
                    self.builder.build_return(None).unwrap();
                } else {
                    return Err(
                        "error: inline HTTP handler must return a response value".to_string()
                    );
                }
            }
            self.return_types.pop();
            self.pop_throw_frame();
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
        self.async_results = previous_async_results;
        if let Some(block) = previous_block {
            self.builder.position_at_end(block);
        }
        result?;
        Ok((symbol, function, param_types, response_ty))
    }

    /// The request type the wrapper builds.
    ///
    /// The handler's own first parameter when it has one, because that is the
    /// struct the call has to match. The route's contract otherwise, which is
    /// what an inline handler with no annotation infers anyway.
    fn http_wrapper_request_type(&self, params: &[Type], contract: &HttpRouteContract) -> Type {
        match params.first() {
            // Kept as written, not resolved: a name the program declared may
            // carry a storage order of its own, and resolving it to the
            // structural object underneath discards exactly that.
            Some(declared) if self.declared_fields(declared).is_some() => declared.clone(),
            _ => contract.request_type(),
        }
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
        // The wrapper is a plain function even when the route is registered from
        // an `async` one, so it must not see the caller's promise. Left visible,
        // a request that failed validation answered its `400` by settling the
        // caller's result from inside the wrapper, which LLVM refuses as a
        // reference to another function's argument. Any route declaring a
        // schema that can be refused, registered inside an `async` function,
        // failed to compile this way.
        let previous_async_results = std::mem::take(&mut self.async_results);
        let entry = self.context.append_basic_block(wrapper, "entry");
        self.builder.position_at_end(entry);
        let request_pointer = wrapper.get_nth_param(0).unwrap().into_pointer_value();
        let response_pointer = wrapper.get_nth_param(1).unwrap().into_pointer_value();
        let raw_request_type = self.llvm_type(&Type::Named("HttpRequest".to_string()));
        let raw_request = self
            .builder
            .build_load(raw_request_type, request_pointer, "request")
            .unwrap();
        // Build the request in the shape the handler declares, not the order the
        // route happens to list its channels in. A handler that annotates its
        // own request type resolves that annotation to a storage order chosen
        // for compactness, and passing a struct built in route order would hand
        // it every channel through the wrong field.
        let request_ty = self.http_wrapper_request_type(params, contract);
        let request_value = self.emit_http_declarative_request(
            &request_ty,
            raw_request.into_struct_value(),
            response_pointer,
        )?;
        // Everything in this value was built here and belongs to nobody else:
        // the decoded schema structs, the copied body bytes, the copied parts.
        // What the runtime lent is the raw request above, which this one only
        // read from. So this is where it is released, and the slot exists to
        // give the drop a place to walk.
        //
        // Nothing the handler did can have taken any of it away: reading a
        // non-Copy field out of a borrowed value is refused without `.copy()`,
        // and a copy is a value of its own.
        let request_slot = self.entry_alloca(
            self.llvm_type(&request_ty).into_struct_type(),
            "http.request.owned",
        )?;
        self.builder
            .build_store(request_slot, request_value)
            .map_err(|error| error.to_string())?;
        let result = self
            .builder
            .build_call(
                handler,
                &[request_value.into(), response_pointer.into()],
                "response",
            )
            .unwrap();
        self.emit_async_drop_value_in_place(wrapper, request_slot, &request_ty)?;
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
        self.async_results = previous_async_results;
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

    /// A response the server could not produce as declared.
    ///
    /// Routed to a different runtime entry point than a rejected request: the
    /// client gets a generic `500` with no internal detail, and the operator
    /// gets the failing fields on stderr. See `tyrus_http_set_response_error`.
    fn emit_http_response_error_if_invalid(
        &mut self,
        valid: IntValue<'ctx>,
        response_pointer: PointerValue<'ctx>,
        status: i32,
        message: &str,
    ) {
        self.emit_http_failure_if_invalid(
            valid,
            response_pointer,
            status,
            message,
            "tyrus_http_set_response_error",
        );
    }

    fn emit_http_validation_response_if_invalid(
        &mut self,
        valid: IntValue<'ctx>,
        response_pointer: PointerValue<'ctx>,
        status: i32,
        message: &str,
    ) {
        self.emit_http_failure_if_invalid(
            valid,
            response_pointer,
            status,
            message,
            "tyrus_http_set_validation_error",
        );
    }

    fn emit_http_failure_if_invalid(
        &mut self,
        valid: IntValue<'ctx>,
        response_pointer: PointerValue<'ctx>,
        status: i32,
        message: &str,
        symbol: &str,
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
            symbol,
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
        if !matches!(source, "body" | "params" | "query" | "headers" | "cookies") {
            return Err(format!("error: unsupported HTTP request source `{source}`"));
        }
        let index = http_request_abi_index(source)?;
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
        // Fields are placed by the index the struct actually stores them at,
        // which is not their declaration order for a type whose fields were
        // reordered for compactness. Building in declaration order handed the
        // handler every channel through the wrong field.
        let fields = self
            .declared_fields_with_index(request_ty)
            .ok_or_else(|| "error: declarative HTTP request must be an object type".to_string())?;
        let mut result = self.llvm_type(request_ty).into_struct_type().get_undef();
        for (index, field) in fields.iter() {
            // A shapeless body is not read against a schema: there are no
            // fields to parse and none to validate, so it goes straight to the
            // handler as the text or the bytes that arrived.
            let Type::Named(schema) = &field.ty else {
                let value = self.emit_http_shapeless_body(&field.ty, raw_request)?;
                result = self
                    .builder
                    .build_insert_value(result, value, *index, &field.name)
                    .map_err(|error| error.to_string())?
                    .into_struct_value();
                continue;
            };
            let source = self.http_raw_request_source(raw_request, &field.name)?;
            let value = self.emit_http_schema_request_from_json(
                schema,
                source,
                response_pointer,
                &field.name,
            )?;
            // Start a fresh issue list per channel: a rejection reports what
            // this channel failed, not what an earlier one recorded.
            self.emit_validation_issues_begin();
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
                .build_insert_value(result, value, *index, &field.name)
                .map_err(|error| error.to_string())?
                .into_struct_value();
        }
        Ok(result)
    }

    /// Builds the value a `TextBody` or `BytesBody` request channel carries.
    ///
    /// The text is the `body` field the runtime already lends. The bytes are
    /// the buffer as it arrived, copied so the handler owns a value it can keep
    /// past the call that borrowed it.
    fn emit_http_shapeless_body(
        &mut self,
        ty: &Type,
        raw_request: StructValue<'ctx>,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if matches!(ty, Type::Str) {
            return Ok(self.http_raw_request_source(raw_request, "body")?.into());
        }
        if matches!(ty, Type::Apply { name, args } if name == "ReadableStream" && args.as_slice() == [Type::Array(Box::new(Type::U8))])
        {
            let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
            let stream = self
                .builder
                .build_extract_value(
                    raw_request,
                    http_request_abi_index("bodyStream")?,
                    "http.request.body.stream.source",
                )
                .map_err(|error| error.to_string())?
                .into_pointer_value();
            let retain = self.declare_libc_fn(
                "tyrus_readable_stream_retain",
                &[pointer.into()],
                Some(pointer.into()),
            );
            return self
                .builder
                .build_call(retain, &[stream.into()], "http.request.body.stream.retain")
                .map_err(|error| error.to_string())?
                .try_as_basic_value()
                .basic()
                .ok_or_else(|| {
                    "internal: readable stream retain did not return a handle".to_string()
                });
        }
        // Bytes and parts differ only in which borrowed pair of fields the
        // runtime filled and which copier turns it into a value the handler
        // owns. Both are a copy for the same reason: what the request holds
        // lives only for this call.
        let (data_index, length_index, element, copier, label) = match ty {
            Type::Array(element) if matches!(**element, Type::U8) => (
                http_request_abi_index("rawBody")?,
                http_request_abi_index("rawBodyLength")?,
                Type::U8,
                "tyrus_http_request_body_bytes",
                "http.request.body.bytes",
            ),
            Type::Array(element) if matches!(&**element, Type::Named(name) if name == "MultipartPart") => {
                (
                    http_request_abi_index("parts")?,
                    http_request_abi_index("partsLength")?,
                    Type::Named("MultipartPart".to_string()),
                    "tyrus_http_request_multipart_parts",
                    "http.request.body.parts",
                )
            }
            _ => {
                return Err(format!(
                    "internal: HTTP request body has no shapeless form for `{ty}`"
                ));
            }
        };
        let data = self
            .builder
            .build_extract_value(raw_request, data_index, &format!("{label}.source"))
            .map_err(|error| error.to_string())?;
        let length = self
            .builder
            .build_extract_value(raw_request, length_index, &format!("{label}.length"))
            .map_err(|error| error.to_string())?;
        let array_type = self
            .llvm_type(&Type::Array(Box::new(element)))
            .into_struct_type();
        let output = self.entry_alloca(array_type, label)?;
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let function = self.declare_libc_fn(
            copier,
            &[pointer.into(), self.usize_type().into(), pointer.into()],
            None,
        );
        self.builder
            .build_call(
                function,
                &[data.into(), length.into(), output.into()],
                &format!("{label}.copy"),
            )
            .map_err(|error| error.to_string())?;
        self.builder
            .build_load(array_type, output, &format!("{label}.value"))
            .map_err(|error| error.to_string())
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
        // Read in declared order, the order a rejected request's fields are
        // reported in, and written to wherever each field is stored.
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
        // Only the body is checked for fields the schema does not declare.
        //
        // The body is written by the sender for this route, so an unexpected
        // field there is worth refusing. The other channels are not: every
        // request carries `host`, `user-agent` and `accept` whether the schema
        // mentions them or not, and a browser adds cookies of its own. Applying
        // the same rule to them rejected every request a real client sends, so
        // a `headers` schema could not be used at all.
        if channel == "body" {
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
        }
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

    // The JSON field emitters take the document, the response and the
    // description of one field; the shape is the refactor's business, not
    // this phase's.
    #[allow(clippy::too_many_arguments)]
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
        if let Type::Optional(inner) = transparent_codegen_type(ty).clone() {
            return self.emit_http_json_optional_field(
                document,
                response_pointer,
                result_slot,
                schema_type,
                field,
                &inner,
                invalid_message,
            );
        }
        if optional {
            return Err(format!(
                "internal: HTTP request schema field `{field}` is optional but its storage type is not"
            ));
        }

        let llvm_type = self.llvm_type(ty);
        let out = self
            .builder
            .build_alloca(llvm_type, "http.json.out")
            .unwrap();
        // Zeroed before the read, because a read that fails is not required to
        // have written anything. The rejection path releases the value it was
        // handed, and releasing an unwritten slot frees whatever the stack
        // happened to hold there. That was a remotely reachable crash: a body
        // with one field of the wrong type could take the server down, and
        // whether it did depended on what was left on the stack.
        self.builder
            .build_store(out, llvm_type.const_zero())
            .map_err(|error| error.to_string())?;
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
            Type::Named(name) if self.http_schema_enum_repr(name).is_some() => {
                let repr = self
                    .http_schema_enum_repr(name)
                    .expect("the guard above proved the repr exists");
                let value = self.emit_http_json_enum_field(
                    document,
                    response_pointer,
                    result_slot,
                    schema_type,
                    field,
                    name,
                    &repr,
                    invalid_message,
                )?;
                return Ok(value);
            }
            // A discriminated union is read the same way here as it is by
            // `fromJson`: one reader, so a body and a `Type.fromJson` of the
            // same interface cannot disagree about what the wire may say.
            Type::Union(variants) => {
                let variants = variants.clone();
                let (out, status) =
                    self.emit_automatic_json_union_field(document, field, &variants)?;
                let value = self
                    .builder
                    .build_load(llvm_type, out, "http.json.union.value")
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
            other => match http_json_scalar_getter(other) {
                Some(runtime) => runtime,
                None => {
                    return Err(format!(
                        "error: HTTP JSON schema field `{field}` uses unsupported type `{other}`"
                    ));
                }
            },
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

    /// The scalar an enum travels as, when it can travel at all.
    ///
    /// Mirrors the type checker's rule of the same name; the checker is what
    /// refuses an unsupported enum with a diagnostic, and this is what lowers
    /// the ones it accepted.
    pub(super) fn http_schema_enum_repr(&self, name: &str) -> Option<Type> {
        let info = self.enums.get(name)?;
        if info.is_algebraic {
            return None;
        }
        matches!(
            info.repr,
            Type::Str
                | Type::Bool
                | Type::F32
                | Type::F64
                | Type::Decimal
                | Type::I32
                | Type::I64
                | Type::Isize
                | Type::U32
                | Type::U64
                | Type::Usize
        )
        .then(|| info.repr.clone())
    }

    /// Reads an enum field and refuses a value that is not a declared member.
    ///
    /// The membership check is the whole point. Without it the wire could hand
    /// the program a `Role` holding `99`, which is not any member the program
    /// declared: every `switch` over it would fall through, and the invariant
    /// the enum exists to state would have been broken by a stranger. A value
    /// outside the set is refused exactly like a value of the wrong type,
    /// answering `400` and naming the field.
    #[allow(clippy::too_many_arguments)]
    fn emit_http_json_enum_field(
        &mut self,
        document: PointerValue<'ctx>,
        response_pointer: PointerValue<'ctx>,
        result_slot: PointerValue<'ctx>,
        schema_type: &Type,
        field: &str,
        enum_name: &str,
        repr: &Type,
        invalid_message: &str,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let Some(runtime) = http_json_scalar_getter(repr) else {
            return Err(format!(
                "internal: enum `{enum_name}` has no JSON reader for its `{repr}` representation"
            ));
        };
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let i32_type = self.context.i32_type();
        let llvm_type = self.llvm_type(repr);
        let out = self
            .builder
            .build_alloca(llvm_type, "http.json.enum.out")
            .map_err(|error| error.to_string())?;
        // Zeroed for the same reason as every other field slot, and for one
        // more: the membership comparison below reads this value whether or not
        // the read succeeded, and comparing a string means dereferencing it.
        self.builder
            .build_store(out, llvm_type.const_zero())
            .map_err(|error| error.to_string())?;
        let key = self
            .const_string_abi(field, "http.json.key")
            .into_struct_value();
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
                "http.json.enum.status",
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();
        let value = self
            .builder
            .build_load(llvm_type, out, "http.json.enum.value")
            .map_err(|error| error.to_string())?;
        let members = self
            .enums
            .get(enum_name)
            .map(|info| info.members.clone())
            .unwrap_or_default();
        // Starts at "not a member" and turns true on the first match, so an
        // enum with no members at all refuses everything rather than accepting
        // everything. That is the safe direction for an empty set.
        let mut is_member = self.context.bool_type().const_zero();
        for (member, literal) in &members {
            let declared = self.emit_expr_as(literal, repr).map_err(|error| {
                format!("internal: enum `{enum_name}` member `{member}`: {error}")
            })?;
            let matches = if matches!(repr, Type::Str) {
                self.emit_string_equals(
                    value.into_struct_value(),
                    declared.into_struct_value(),
                    "http.json.enum.member",
                )?
            } else if matches!(repr, Type::F32 | Type::F64) {
                self.builder
                    .build_float_compare(
                        inkwell::FloatPredicate::OEQ,
                        value.into_float_value(),
                        declared.into_float_value(),
                        "http.json.enum.member",
                    )
                    .map_err(|error| error.to_string())?
            } else {
                self.builder
                    .build_int_compare(
                        IntPredicate::EQ,
                        value.into_int_value(),
                        declared.into_int_value(),
                        "http.json.enum.member",
                    )
                    .map_err(|error| error.to_string())?
            };
            is_member = self
                .builder
                .build_or(is_member, matches, "http.json.enum.any")
                .map_err(|error| error.to_string())?;
        }
        // A read that already failed keeps its own status: "the field is not a
        // string" and "the string is not a member" are different mistakes, and
        // the first one is the more accurate of the two to report.
        let membership_status = self
            .builder
            .build_select(
                is_member,
                i32_type.const_zero(),
                i32_type.const_int(1, false),
                "http.json.enum.membership",
            )
            .map_err(|error| error.to_string())?
            .into_int_value();
        let read_failed = self
            .builder
            .build_int_compare(
                IntPredicate::NE,
                status,
                i32_type.const_zero(),
                "http.json.enum.read_failed",
            )
            .map_err(|error| error.to_string())?;
        let combined = self
            .builder
            .build_select(
                read_failed,
                status,
                membership_status,
                "http.json.enum.check",
            )
            .map_err(|error| error.to_string())?
            .into_int_value();
        self.emit_http_json_status_check(
            combined,
            response_pointer,
            document,
            result_slot,
            schema_type,
            Some((value, repr)),
            invalid_message,
        )?;
        Ok(value)
    }

    /// Reads a field the schema marks optional.
    ///
    /// Three outcomes rather than two: present, absent, and wrong. Absent is
    /// the one the required path has no room for, and conflating it with wrong
    /// is what made an optional field impossible to express, a schema could
    /// only demand a value or not mention it at all.
    #[allow(clippy::too_many_arguments)]
    fn emit_http_json_optional_field(
        &mut self,
        document: PointerValue<'ctx>,
        response_pointer: PointerValue<'ctx>,
        result_slot: PointerValue<'ctx>,
        schema_type: &Type,
        field: &str,
        inner: &Type,
        invalid_message: &str,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let Some(runtime) = http_json_scalar_getter(transparent_codegen_type(inner)) else {
            return Err(format!(
                "error: optional HTTP request schema field `{field}` uses unsupported type `{inner}`"
            ));
        };
        let current_function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: HTTP optional field emitted outside function")?;
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let i32_type = self.context.i32_type();
        let inner_llvm = self.llvm_type(inner);
        let out = self
            .builder
            .build_alloca(inner_llvm, "http.json.optional.out")
            .map_err(|error| error.to_string())?;
        // Zeroed like every other field slot: an absent or malformed field
        // leaves nothing written here, and what follows must not read it as a
        // value it owns.
        self.builder
            .build_store(out, inner_llvm.const_zero())
            .map_err(|error| error.to_string())?;
        let key = self
            .const_string_abi(field, "http.json.optional.key")
            .into_struct_value();
        let getter = self.declare_libc_fn(
            runtime,
            &[pointer.into(), self.string_abi_type(), pointer.into()],
            Some(i32_type.into()),
        );
        let status = self
            .builder
            .build_call(
                getter,
                &[document.into(), key.into(), out.into()],
                "http.json.optional.status",
            )
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: HTTP JSON getter did not return a status")?
            .into_int_value();

        let present_bb = self
            .context
            .append_basic_block(current_function, "http.json.optional.present");
        let missing_check_bb = self
            .context
            .append_basic_block(current_function, "http.json.optional.check_missing");
        let absent_bb = self
            .context
            .append_basic_block(current_function, "http.json.optional.absent");
        let invalid_bb = self
            .context
            .append_basic_block(current_function, "http.json.optional.invalid");
        let join_bb = self
            .context
            .append_basic_block(current_function, "http.json.optional.done");

        let is_present = self
            .builder
            .build_int_compare(
                IntPredicate::EQ,
                status,
                i32_type.const_zero(),
                "http.json.optional.is_present",
            )
            .map_err(|error| error.to_string())?;
        self.builder
            .build_conditional_branch(is_present, present_bb, missing_check_bb)
            .map_err(|error| error.to_string())?;

        // Status 1 is the runtime's "no such field", which for an optional
        // field is an answer rather than a failure.
        self.builder.position_at_end(missing_check_bb);
        let is_absent = self
            .builder
            .build_int_compare(
                IntPredicate::EQ,
                status,
                i32_type.const_int(1, false),
                "http.json.optional.is_absent",
            )
            .map_err(|error| error.to_string())?;
        self.builder
            .build_conditional_branch(is_absent, absent_bb, invalid_bb)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(invalid_bb);
        self.emit_http_json_rejection(
            document,
            response_pointer,
            result_slot,
            schema_type,
            None,
            invalid_message,
        )?;

        self.builder.position_at_end(present_bb);
        let value = self
            .builder
            .build_load(inner_llvm, out, "http.json.optional.value")
            .map_err(|error| error.to_string())?;
        let boxed = self.emit_optional_box(value, inner)?;
        self.builder
            .build_unconditional_branch(join_bb)
            .map_err(|error| error.to_string())?;
        let present_end = self.builder.get_insert_block().unwrap();

        self.builder.position_at_end(absent_bb);
        self.builder
            .build_unconditional_branch(join_bb)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(join_bb);
        let phi = self
            .builder
            .build_phi(pointer, "http.json.optional.result")
            .map_err(|error| error.to_string())?;
        phi.add_incoming(&[(&boxed, present_end), (&pointer.const_null(), absent_bb)]);
        Ok(phi.as_basic_value())
    }

    #[allow(clippy::too_many_arguments)]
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
        self.emit_http_json_rejection(
            document,
            response_pointer,
            result_slot,
            schema_type,
            current_value,
            invalid_message,
        )?;
        // The rejection returns, so what follows belongs to the accepted path.
        self.builder.position_at_end(ok_bb);
        Ok(())
    }

    /// Answers the request as a rejected one, from whichever block the caller
    /// is positioned in, and returns out of the wrapper.
    ///
    /// Everything the channel has built so far is released here, because this
    /// path leaves the wrapper and nothing downstream will.
    fn emit_http_json_rejection(
        &mut self,
        document: PointerValue<'ctx>,
        response_pointer: PointerValue<'ctx>,
        result_slot: PointerValue<'ctx>,
        schema_type: &Type,
        current_value: Option<(BasicValueEnum<'ctx>, &Type)>,
        invalid_message: &str,
    ) -> Result<(), String> {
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
        // HTTP responses and `toJson()` must answer the same serialization
        // question. Keeping the object walk here used to duplicate optional
        // handling, field ordering, nested values, arrays, enums and unions.
        // The automatic encoder is now the single writer for both surfaces.
        let body = self.emit_automatic_json_encode(value, &Type::Named(name.to_string()), false)?;
        // A serialization failure comes back as the null string, so the check
        // reads the value's own pointer.
        let valid_body = self
            .builder
            .build_not(self.string_is_null(body)?, "http.json.body.valid")
            .map_err(|error| error.to_string())?;
        self.emit_http_response_error_if_invalid(
            valid_body,
            self.builder
                .get_insert_block()
                .and_then(|block| block.get_parent())
                .and_then(|function| function.get_nth_param(1))
                .unwrap()
                .into_pointer_value(),
            500,
            "the response body could not be serialized as JSON",
        );
        Ok(body)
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
        // An enum travels as the value it is: a member declared `"admin"` is the
        // JSON string `"admin"`, one declared `0` is the number `0`. Handled
        // before the object branch below, which would otherwise try to encode
        // an enum as if it had fields.
        if let Type::Named(name) = transparent_codegen_type(ty) {
            if let Some(repr) = self.http_schema_enum_repr(name) {
                return self.emit_http_json_builder_add(builder, field, value, &repr);
            }
        }
        // A discriminated union, an inline object and a literal field are all
        // shapes the automatic JSON encoder already writes. Routing them there
        // keeps one encoder for both `toJson()` and an HTTP response, which is
        // the whole point of the shared builder.
        if matches!(
            transparent_codegen_type(ty),
            Type::Union(_) | Type::Object(_) | Type::Lit(_)
        ) {
            return self.emit_automatic_json_builder_add(builder, field, value, ty);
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

/// The runtime getter that reads a scalar of `ty` out of a JSON document.
///
/// Shared by the required and optional paths so the two cannot drift into
/// reading the same declared type through different getters.
fn http_json_scalar_getter(ty: &Type) -> Option<&'static str> {
    Some(match ty {
        Type::Str => "tyrus_json_document_get_string",
        Type::Bool => "tyrus_json_document_get_bool",
        Type::F32 => "tyrus_json_document_get_f32",
        Type::F64 => "tyrus_json_document_get_f64",
        Type::Decimal => "tyrus_json_document_get_decimal",
        Type::I32 => "tyrus_json_document_get_i32",
        Type::I64 | Type::Isize => "tyrus_json_document_get_i64",
        Type::U32 => "tyrus_json_document_get_u32",
        Type::U64 | Type::Usize => "tyrus_json_document_get_u64",
        _ => return None,
    })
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

/// Where a field of the raw request the runtime lends sits in its struct.
///
/// The runtime's `HttpRequest` is `#[repr(C)]` in the order of
/// `http_request_abi_fields`, so the position is read from that list rather
/// than written as a number. Numbers written by hand drifted once already:
/// `id` was added as the first field and every channel, the byte body, the
/// multipart parts and the body stream were read one field too early.
fn http_request_abi_index(name: &str) -> Result<u32, String> {
    tyrus_core::builtin_interfaces::http_request_abi_fields()
        .iter()
        .position(|field| field.name == name)
        .map(|index| index as u32)
        .ok_or_else(|| format!("internal: the HTTP request ABI has no field `{name}`"))
}

#[cfg(test)]
mod http_request_abi_tests {
    use super::http_request_abi_index;

    /// Every field code generation reads from the raw request resolves, in the
    /// runtime's order: `id` first, then the channels, then the borrowed body
    /// forms and the stream.
    #[test]
    fn every_raw_request_field_codegen_reads_has_its_runtime_position() {
        let expected = [
            ("id", 0),
            ("body", 3),
            ("params", 4),
            ("query", 5),
            ("headers", 6),
            ("cookies", 7),
            ("rawBody", 8),
            ("rawBodyLength", 9),
            ("parts", 10),
            ("partsLength", 11),
            ("bodyStream", 12),
        ];
        for (name, index) in expected {
            assert_eq!(http_request_abi_index(name), Ok(index), "field `{name}`");
        }
    }
}
