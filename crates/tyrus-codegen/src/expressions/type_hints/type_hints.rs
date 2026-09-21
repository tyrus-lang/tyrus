use super::*;

impl<'ctx> Codegen<'ctx> {
    /// The type of the value an expression will actually produce.
    ///
    /// Not the same as the declared type once a narrowing has unwrapped it:
    /// inside `if (inner.items)` the emitted value is the `string[]`, while the
    /// declaration still says `string[]?`. Reading the declared type there asked
    /// for a member of an optional, so neither `inner.items.length` nor
    /// `inner.tag.toUpperCase()` compiled at all, at any nesting depth.
    ///
    /// Narrowing is applied here, at the single place every consumer goes
    /// through, rather than at each of the twenty-odd sites that ask a receiver
    /// for its type: fixing them one at a time is how half of them stay broken.
    pub(crate) fn expr_type_hint(&self, expr: &Expr) -> Option<Type> {
        let declared = self.declared_expr_type_hint(expr)?;
        let Type::Optional(inner) = transparent_codegen_type(&declared) else {
            return Some(declared);
        };
        let inner = (**inner).clone();
        let narrowed = super::statements::codegen_expression_path(expr)
            .is_some_and(|path| self.path_is_narrowed(&path));
        Some(if narrowed { inner } else { declared })
    }

    pub(crate) fn declared_expr_type_hint(&self, expr: &Expr) -> Option<Type> {
        // `fetch.get(url)` is the same call as `fetch(url)` with the method
        // already chosen, so it answers with the same type, read from the same
        // declaration rather than repeated here. The name matched is the import
        // target: by the time an expression reaches code generation the module
        // loader has rewritten `fetch`, so a program's own local of that name
        // never becomes this.
        if let ExprKind::MethodCall { object, method, .. } = expr.kind() {
            if matches!(object.kind(), ExprKind::Ident(name) if name == "__tyrus_http_fetch")
                && tyrus_core::http_body::fetch_verb_method(method).is_some()
            {
                return tyrus_core::module_loader::native_target_return_type("__tyrus_http_fetch");
            }
            if matches!(object.kind(), ExprKind::Ident(name) if name == "__tyrus_http_fetch")
                && method == "stream"
            {
                return Some(Type::Apply {
                    name: "Promise".to_string(),
                    args: vec![Type::Named("HttpClientStreamResponse".to_string())],
                });
            }
        }
        if let ExprKind::MethodCall { object, method, .. } = expr.kind() {
            if matches!(
                self.declared_expr_type_hint(object),
                Some(Type::Named(ref name)) if name == "HttpClientStreamResponse"
            ) {
                return match method.as_str() {
                    "status" => Some(Type::I32),
                    "ok" => Some(Type::Bool),
                    "header" => Some(Type::Optional(Box::new(Type::Str))),
                    "stream" => Some(Type::Apply {
                        name: "Promise".to_string(),
                        args: vec![Type::Apply {
                            name: "ReadableStream".to_string(),
                            args: vec![Type::Array(Box::new(Type::U8))],
                        }],
                    }),
                    _ => None,
                };
            }
        }
        // What a response answers with. Every consumer asks here: the renderer,
        // which printed `ok()` as `1` without it because an `i1` with no type
        // behind it is just a small integer, and the reader of a `string?`,
        // which took the box `header()` returns and read the pointer itself as
        // the string, printing whatever followed it in memory.
        if let ExprKind::MethodCall {
            object,
            method,
            type_args,
            ..
        } = expr.kind()
        {
            if matches!(
                self.declared_expr_type_hint(object),
                Some(Type::Named(ref name)) if name == "HttpClientResponse"
            ) {
                return match method.as_str() {
                    "status" => Some(Type::I32),
                    "ok" => Some(Type::Bool),
                    "text" => Some(Type::Str),
                    "bytes" => Some(Type::Array(Box::new(Type::U8))),
                    "header" => Some(Type::Optional(Box::new(Type::Str))),
                    "json" => match type_args.as_slice() {
                        [Type::Named(name)] => Some(Type::Result {
                            success: Box::new(Type::Named(name.clone())),
                            error: Box::new(Type::Named("JsonError".to_string())),
                        }),
                        _ => None,
                    },
                    _ => None,
                };
            }
        }
        // Every `styleText` syntax produces a `string`.
        let is_style_text = |name: &str| name == "styleText" && self.load_var(name).is_none();
        if matches!(
            tyrus_core::style_text::as_style_text(expr, &is_style_text),
            Some(tyrus_core::style_text::StyleTextForm::Styled { .. })
        ) {
            return Some(Type::Str);
        }
        // `figlet(text, "font"?)` produces a `string`.
        let is_figlet = |name: &str| name == "figlet" && self.load_var(name).is_none();
        if matches!(
            tyrus_core::figlet::as_figlet(expr, &is_figlet),
            Some(tyrus_core::figlet::FigletForm::Rendered { .. })
        ) {
            return Some(Type::Str);
        }
        if let Expr {
            kind:
                ExprKind::MethodCall {
                    object,
                    method,
                    type_args,
                    args,
                    ..
                },
            ..
        } = expr
        {
            // `Type.fromJson(text)` produces a `Result`. Without this the hint
            // says nothing, and a caller that expects a `Result` wraps the
            // value in a second `Result` layer: the tag then reads as success
            // whatever happened, and the payload is read as the success type
            // while it actually holds the inner union. That is a crash on the
            // first string field, not a wrong value.
            if method == "fromJson" {
                if let ExprKind::Ident(type_name) = object.as_ref().kind() {
                    if self.declared_interfaces.contains_key(type_name.as_str()) {
                        return Some(Type::Result {
                            success: Box::new(Type::Named(type_name.clone())),
                            error: Box::new(Type::Named("JsonError".to_string())),
                        });
                    }
                }
            }
            // Enum variant constructor: `EnumName.Variant(args)` produces the
            // enum itself. This mirrors the dispatch in `emit_expr`, so the
            // hint stays in step with what is actually emitted.
            if let ExprKind::Ident(type_name) = object.as_ref().kind() {
                if let Some(enum_info) = self.enums.get(type_name) {
                    if enum_info.members.iter().any(|(member, _)| member == method) {
                        return Some(Type::Named(type_name.clone()));
                    }
                }
            }
            if matches!(object.as_ref().kind(), ExprKind::Ident(name) if name == "Array")
                && self.load_var("Array").is_none()
            {
                match method.as_str() {
                    "isArray" => return Some(Type::Bool),
                    "of" => {
                        return self
                            .infer_array_literal_type(args)
                            .map(|element| Type::Array(Box::new(element)));
                    }
                    "from" => {
                        return args
                            .first()
                            .and_then(|source| self.expr_type_hint(source))
                            .and_then(|ty| match transparent_codegen_type(&ty) {
                                Type::Array(element) => {
                                    Some(Type::Array(Box::new(element.as_ref().clone())))
                                }
                                _ => None,
                            });
                    }
                    "withCapacity" => {
                        // Element type comes from the annotation context, not here.
                        return None;
                    }
                    _ => {}
                }
            }
            if matches!(object.as_ref().kind(), ExprKind::Ident(name) if name == "Promise")
                && self.load_var("Promise").is_none()
            {
                match method.as_str() {
                    "reject" => {
                        return Some(Type::Apply {
                            name: "Promise".to_string(),
                            args: vec![type_args.first().cloned().unwrap_or(Type::Unknown)],
                        });
                    }
                    "resolve" => {
                        let payload = type_args.first().cloned().unwrap_or_else(|| {
                            args.first()
                                .and_then(|value| self.expr_type_hint(value))
                                .unwrap_or(Type::Void)
                        });
                        return Some(match payload {
                            Type::Apply { ref name, .. } if name == "Promise" => payload,
                            payload => Type::Apply {
                                name: "Promise".to_string(),
                                args: vec![payload],
                            },
                        });
                    }
                    "all" => {
                        let payload = type_args
                            .first()
                            .cloned()
                            .or_else(|| self.promise_combinator_payload(args))
                            .unwrap_or(Type::Unknown);
                        return Some(Type::Apply {
                            name: "Promise".to_string(),
                            args: vec![Type::Array(Box::new(payload))],
                        });
                    }
                    "allSettled" => {
                        let payload = type_args
                            .first()
                            .cloned()
                            .or_else(|| self.promise_combinator_payload(args))
                            .unwrap_or(Type::Unknown);
                        return Some(Type::Apply {
                            name: "Promise".to_string(),
                            args: vec![Type::Array(Box::new(promise_settled_codegen_type(
                                payload,
                            )))],
                        });
                    }
                    "race" | "any" => {
                        return Some(Type::Apply {
                            name: "Promise".to_string(),
                            args: vec![type_args
                                .first()
                                .cloned()
                                .or_else(|| self.promise_combinator_payload(args))
                                .unwrap_or(Type::Unknown)],
                        });
                    }
                    "withResolvers" => {
                        let payload = type_args.first().cloned().unwrap_or(Type::Unknown);
                        return Some(Type::Object(vec![
                            Field {
                                name: "promise".to_string(),
                                ty: Type::Apply {
                                    name: "Promise".to_string(),
                                    args: vec![payload.clone()],
                                },
                                readonly: false,
                                optional: false,
                                decorators: Vec::new(),
                                span: Span::DUMMY,
                            },
                            Field {
                                name: "resolve".to_string(),
                                ty: Type::Function {
                                    params: vec![payload],
                                    ret: Box::new(Type::Void),
                                },
                                readonly: false,
                                optional: false,
                                decorators: Vec::new(),
                                span: Span::DUMMY,
                            },
                            Field {
                                name: "reject".to_string(),
                                ty: Type::Function {
                                    params: vec![Type::Named("Error".to_string())],
                                    ret: Box::new(Type::Void),
                                },
                                readonly: false,
                                optional: false,
                                decorators: Vec::new(),
                                span: Span::DUMMY,
                            },
                        ]));
                    }
                    _ => {}
                }
            }
            // `console.log`/`error`/`warn` return `void`, so a concise arrow
            // body like `() => console.log(x)` has an inferable return type
            // even though the call itself produces no value to type-hint from.
            if matches!(object.as_ref().kind(), ExprKind::Ident(name) if name == "console")
                && self.load_var("console").is_none()
                && matches!(method.as_str(), "log" | "error" | "warn")
            {
                return Some(Type::Void);
            }
            if matches!(object.as_ref().kind(), ExprKind::Ident(name) if name == "process")
                && self.load_var("process").is_none()
            {
                match method.as_str() {
                    "cwd" => return Some(Type::Str),
                    "uptime" => return Some(Type::U64),
                    "memoryUsage" => return Some(Type::Named("MemoryInfo".to_string())),
                    "cpuUsage" => return Some(Type::Named("CpuUsage".to_string())),
                    _ => {}
                }
            }
            // An extension method (`interface R at T { ... }`) lowers to a
            // plain function call, so the call's type is that function's
            // return type. Without this the call had no type at all: printing
            // one directly rendered a `boolean` result as `1`, while assigning
            // it to an annotated binding first printed `true`.
            if let Some(ty) = self.extension_method_return_type(object, method) {
                return Some(ty);
            }
            if let Some((automatic, receiver)) = self.automatic_data_method_for(object, method) {
                return match automatic {
                    tyrus_core::automatic_data_methods::AutomaticDataMethod::Copy => Some(receiver),
                    tyrus_core::automatic_data_methods::AutomaticDataMethod::Eq => Some(Type::Bool),
                    tyrus_core::automatic_data_methods::AutomaticDataMethod::Debug => {
                        Some(Type::Str)
                    }
                    _ => None,
                };
            }
        }
        match expr.kind() {
            ExprKind::ObjectLit(_) => None,
            ExprKind::Try(inner) => self.expr_type_hint(inner).and_then(|ty| match ty {
                Type::Result { success, .. } => Some(*success),
                _ => None,
            }),
            // The result of calling a function value is its return type.
            ExprKind::CallValue { callee, .. } => match self.expr_type_hint(callee) {
                Some(Type::Function { ret, .. }) => Some(*ret),
                _ => None,
            },
            ExprKind::ObjectUpdate { base, .. } => self.expr_type_hint(base),
            ExprKind::ArrayLit(values) => self
                .infer_array_literal_type(values)
                .map(|element| Type::Array(Box::new(element))),
            ExprKind::ArrayRepeat { value, .. } => self
                .expr_type_hint(value)
                .map(|element| Type::Array(Box::new(element))),
            ExprKind::FieldAccess { object, field } => {
                if self.is_process_env(object) {
                    return self.env_declared_type(field);
                }
                if self.is_process_namespace(object) {
                    match field.as_str() {
                        "argv" => return Some(Type::Array(Box::new(Type::Str))),
                        "pid" | "ppid" => return Some(Type::U32),
                        _ => {}
                    }
                }
                if let ExprKind::Ident(type_name) = object.as_ref().kind() {
                    if let Some(ty) = numeric_constant_type(type_name, field) {
                        return Some(ty);
                    }
                    // Enum member lowers to the enum's underlying representation.
                    if let Some(enum_info) = self.enums.get(type_name) {
                        if enum_info.members.iter().any(|(member, _)| member == field) {
                            return Some(enum_info.repr.clone());
                        }
                    }
                }
                let object_type = self.expr_type_hint(object)?;
                self.field_type_on(&object_type, field)
            }
            ExprKind::OptionalFieldAccess { object, field } => {
                // `receiver?.field` yields `T?` where `T` is the field's type on
                // the present receiver.
                let Type::Optional(inner) = self.expr_type_hint(object)? else {
                    return None;
                };
                let field_type = self.field_type_on(&inner, field)?;
                Some(match field_type {
                    already @ Type::Optional(_) => already,
                    field_type => Type::Optional(Box::new(field_type)),
                })
            }
            ExprKind::IndexAccess { object, .. } => {
                let object_type = self.expr_type_hint(object)?;
                match transparent_codegen_type(&object_type) {
                    Type::Array(element) => Some((**element).clone()),
                    Type::Map(_, value) => Some(Type::Optional(value.clone())),
                    Type::Tuple(elements) => {
                        let Expr {
                            kind: ExprKind::IndexAccess { index, .. },
                            ..
                        } = expr
                        else {
                            return None;
                        };
                        let Expr {
                            kind: ExprKind::IntLit(index),
                            ..
                        } = index.as_ref()
                        else {
                            return None;
                        };
                        elements.get(*index as usize).cloned()
                    }
                    _ => None,
                }
            }
            ExprKind::Ident(name) | ExprKind::Borrow { name, .. } => self
                .load_var(name)
                .map(|(_, ty)| {
                    if matches!(
                        transparent_codegen_type(&ty),
                        Type::Union(_) | Type::Optional(_)
                    ) {
                        self.load_concrete_type(name).unwrap_or(ty)
                    } else {
                        ty
                    }
                })
                .or_else(|| self.async_prescan_types.get(name).cloned())
                .or_else(|| {
                    // Crypto namespace identifiers are resolved by name.
                    match name.as_str() {
                        "digest" => Some(Type::Named("DigestNamespace".to_string())),
                        "hmac" => Some(Type::Named("HmacNamespace".to_string())),
                        "cipher" => Some(Type::Named("CipherNamespace".to_string())),
                        "rand" => Some(Type::Named("RandNamespace".to_string())),
                        "argon2" => Some(Type::Named("Argon2Namespace".to_string())),
                        "jwt" => Some(Type::Named("JwtNamespace".to_string())),
                        _ => None,
                    }
                })
                .or_else(|| {
                    // A named function used as a value has its declared type.
                    self.fn_signatures
                        .get(name)
                        .map(|(params, ret)| Type::Function {
                            params: params.clone(),
                            ret: Box::new(ret.clone()),
                        })
                }),
            ExprKind::IntLit(value) => Some(int_literal_type(*value)),
            ExprKind::UIntLit(_) => Some(Type::U128),
            ExprKind::FloatLit(_) => Some(Type::F64),
            ExprKind::DecimalLit(_) => Some(Type::Decimal),
            ExprKind::StrLit(_) | ExprKind::TemplateLit(_) => Some(Type::Str),
            ExprKind::RegexLit { .. } => Some(Type::Regex),
            ExprKind::NewSet { ty, initial } => {
                let element = ty
                    .clone()
                    .or_else(|| self.new_set_element_type(initial.as_deref()))?;
                Some(Type::Set(Box::new(element)))
            }
            ExprKind::NewMap {
                key,
                value,
                initial,
            } => {
                let (key, value) = match (key, value) {
                    (Some(key), Some(value)) => (key.clone(), value.clone()),
                    _ => self.new_map_entry_types(initial.as_deref())?,
                };
                Some(Type::Map(Box::new(key), Box::new(value)))
            }
            ExprKind::BoolLit(_) | ExprKind::Not(_) => Some(Type::Bool),
            ExprKind::Typeof(_) => Some(Type::Str),
            ExprKind::FnCall {
                callee,
                type_args,
                args,
                ..
            } => crate::cli::cli_prompt_return_type(callee)
                .or_else(|| (callee == tyrus_core::task::CANCEL_TARGET).then_some(Type::Bool))
                .or_else(|| (callee == tyrus_core::task::IS_CANCELLED_TARGET).then_some(Type::Bool))
                .or_else(|| (callee == "__tyrus_net_supportsIcmp").then_some(Type::Bool))
                .or_else(|| (callee == tyrus_core::task::SLEEP_TARGET).then_some(Type::Void))
                .or_else(|| {
                    (callee == tyrus_core::task::SLEEP_ASYNC_TARGET).then_some(Type::Apply {
                        name: "Promise".to_string(),
                        args: vec![Type::Void],
                    })
                })
                .or_else(|| {
                    (callee == tyrus_core::task::SPAWN_TARGET)
                        .then(|| args.first())
                        .flatten()
                        .and_then(|task| match task.kind() {
                            ExprKind::ArrowFn {
                                params, ret_type, ..
                            } => Some(self.resolve_type(&Type::Function {
                                params: params.iter().map(|p| p.ty.clone()).collect(),
                                ret: Box::new(ret_type.clone()),
                            })),
                            _ => self
                                .expr_type_hint(task)
                                .map(|task_ty| self.resolve_type(&task_ty)),
                        })
                        .and_then(|task_ty| match task_ty {
                            Type::Function { ret, .. } => {
                                crate::core::promise_payload_type(&ret).cloned()
                            }
                            _ => None,
                        })
                        .map(|payload| Type::Apply {
                            name: "JoinHandle".to_string(),
                            args: vec![payload],
                        })
                })
                .or_else(|| {
                    // `channel<T>` always needs an explicit type argument,
                    // its only parameter (`capacity?: usize`) never mentions
                    // `T`, so there is nothing to infer it from the way
                    // `spawn`'s task argument lets `spawn` infer its own `T`.
                    (callee == tyrus_core::task::CHANNEL_TARGET)
                        .then(|| type_args.first())
                        .flatten()
                        .map(|payload| {
                            Type::Tuple(vec![
                                Type::Apply {
                                    name: "Sender".to_string(),
                                    args: vec![payload.clone()],
                                },
                                Type::Apply {
                                    name: "Receiver".to_string(),
                                    args: vec![payload.clone()],
                                },
                            ])
                        })
                })
                .or_else(|| {
                    (callee == tyrus_core::task::JOIN_ALL_TARGET)
                        .then(|| {
                            type_args.first().cloned().or_else(|| {
                                args.first()
                                    .and_then(|handles| self.expr_type_hint(handles))
                                    .and_then(|iterable| {
                                        match transparent_codegen_type(&iterable) {
                                            Type::Array(element) => {
                                                crate::core::join_handle_payload(element).cloned()
                                            }
                                            _ => None,
                                        }
                                    })
                            })
                        })
                        .flatten()
                        .map(|payload| Type::Apply {
                            name: "Promise".to_string(),
                            args: vec![Type::Array(Box::new(payload))],
                        })
                })
                .or_else(|| {
                    (callee == tyrus_core::task::RACE_TARGET)
                        .then(|| {
                            type_args.first().cloned().or_else(|| {
                                args.first()
                                    .and_then(|handles| self.expr_type_hint(handles))
                                    .and_then(|iterable| {
                                        match transparent_codegen_type(&iterable) {
                                            Type::Array(element) => {
                                                crate::core::join_handle_payload(element).cloned()
                                            }
                                            _ => None,
                                        }
                                    })
                            })
                        })
                        .flatten()
                        .map(|payload| Type::Apply {
                            name: "Promise".to_string(),
                            args: vec![payload],
                        })
                })
                .or_else(|| {
                    (callee == tyrus_core::task::TIMEOUT_TARGET)
                        .then(|| {
                            type_args.first().cloned().or_else(|| {
                                args.get(1)
                                    .and_then(|task| self.expr_type_hint(task))
                                    .and_then(|promise| {
                                        crate::core::promise_payload_type(transparent_codegen_type(
                                            &promise,
                                        ))
                                        .cloned()
                                    })
                            })
                        })
                        .flatten()
                        .map(|payload| Type::Apply {
                            name: "Promise".to_string(),
                            args: vec![payload],
                        })
                })
                .or_else(|| {
                    (callee == tyrus_core::task::MUTEX_TARGET)
                        .then(|| {
                            type_args.first().cloned().or_else(|| {
                                args.first().and_then(|value| self.expr_type_hint(value))
                            })
                        })
                        .flatten()
                        .map(|payload| Type::Apply {
                            name: "Mutex".to_string(),
                            args: vec![payload],
                        })
                })
                .or_else(|| {
                    (callee == tyrus_core::task::RWLOCK_TARGET)
                        .then(|| {
                            type_args.first().cloned().or_else(|| {
                                args.first().and_then(|value| self.expr_type_hint(value))
                            })
                        })
                        .flatten()
                        .map(|payload| Type::Apply {
                            name: "RwLock".to_string(),
                            args: vec![payload],
                        })
                })
                .or_else(|| {
                    // `Semaphore` protects no value of its own, so unlike
                    // `Mutex`/`RwLock` above there is no payload type to
                    // infer from an argument or type argument.
                    (callee == tyrus_core::task::SEMAPHORE_TARGET)
                        .then_some(Type::Named("Semaphore".to_string()))
                })
                .or_else(|| self.algorithm_constructor_type(callee, type_args))
                // Every other `tyrus:algorithm` builtin answers with its
                // declared return type. This matters most where that type is
                // already `T?`: without it the call reads as untyped and the
                // binding boxes an optional a second time.
                .or_else(|| tyrus_core::algorithm::algorithm_target_return_type(callee))
                .or_else(|| {
                    (callee == "__tyrus_net_resolve").then_some(Type::Apply {
                        name: "Promise".to_string(),
                        args: vec![Type::Array(Box::new(Type::Str))],
                    })
                })
                .or_else(|| {
                    (callee == "__tyrus_net_reverseLookup").then_some(Type::Apply {
                        name: "Promise".to_string(),
                        args: vec![Type::Str],
                    })
                })
                .or_else(|| {
                    (callee == "__tyrus_http_connectWebSocket").then_some(Type::Apply {
                        name: "Promise".to_string(),
                        args: vec![Type::Named("WebSocket".to_string())],
                    })
                })
                .or_else(|| {
                    (callee == "__tyrus_net_tcpConnect").then_some(Type::Apply {
                        name: "Promise".to_string(),
                        args: vec![Type::Named("TcpStream".to_string())],
                    })
                })
                .or_else(|| {
                    (callee == "__tyrus_net_tcpListen").then_some(Type::Apply {
                        name: "Promise".to_string(),
                        args: vec![Type::Named("TcpListener".to_string())],
                    })
                })
                .or_else(|| {
                    (callee == "__tyrus_net_udpBind").then_some(Type::Apply {
                        name: "Promise".to_string(),
                        args: vec![Type::Named("UdpSocket".to_string())],
                    })
                })
                .or_else(|| {
                    (callee == "__tyrus_net_ping").then_some(Type::Apply {
                        name: "Promise".to_string(),
                        args: vec![Type::U64],
                    })
                })
                .or_else(|| {
                    (callee == "__tyrus_net_traceroute").then_some(Type::Apply {
                        name: "Promise".to_string(),
                        args: vec![Type::Array(Box::new(Type::Str))],
                    })
                })
                // Every remaining `tyrus:*` export answers with the return
                // type its module declares. The entries above predate this and
                // are the same answer written a second time; what made the
                // difference visible is that an export nobody remembered to
                // add here could not be bound without an annotation.
                .or_else(|| tyrus_core::module_loader::native_target_return_type(callee))
                .or_else(|| self.fn_signatures.get(callee).map(|(_, ret)| ret.clone()))
                .or_else(|| {
                    self.load_var(callee)
                        .map(|(_, ty)| ty)
                        .or_else(|| self.async_prescan_types.get(callee).cloned())
                        .and_then(|ty| match transparent_codegen_type(&ty) {
                            Type::Function { ret, .. } => Some((**ret).clone()),
                            _ => None,
                        })
                })
                .or_else(|| {
                    // Built-in conversions (only when not shadowed by a user fn).
                    if self.fn_signatures.contains_key(callee) || self.load_var(callee).is_some() {
                        return None;
                    }
                    match callee.as_str() {
                        tyrus_core::algorithm::QUICKSELECT_TARGET => {
                            Some(Type::Optional(Box::new(Type::I32)))
                        }
                        tyrus_core::algorithm::BINARY_SEARCH_TARGET
                        | tyrus_core::algorithm::INTERPOLATION_SEARCH_TARGET
                        | tyrus_core::algorithm::EXPONENTIAL_SEARCH_TARGET => {
                            Some(Type::Optional(Box::new(Type::Usize)))
                        }
                        tyrus_core::algorithm::KMP_SEARCH_TARGET
                        | tyrus_core::algorithm::Z_ALGORITHM_TARGET
                        | tyrus_core::algorithm::RABIN_KARP_TARGET
                        | tyrus_core::algorithm::BOYER_MOORE_TARGET => {
                            Some(Type::Array(Box::new(Type::Usize)))
                        }
                        tyrus_core::algorithm::AHO_CORASICK_TARGET => {
                            Some(Type::Array(Box::new(Type::Tuple(vec![
                                Type::Usize,
                                Type::Usize,
                            ]))))
                        }
                        tyrus_core::algorithm::LEVENSHTEIN_TARGET => Some(Type::Usize),
                        "String" => Some(Type::Str),
                        "isNaN" => Some(Type::Bool),
                        "parseInt" => Some(Type::Optional(Box::new(Type::I64))),
                        "parseDecimal" => Some(Type::Optional(Box::new(Type::Decimal))),
                        "parseFloat" | "Number" => Some(Type::Optional(Box::new(Type::F64))),
                        "__tyrus_process_exec" => Some(Type::Named("ChildProcess".to_string())),
                        "__tyrus_fs_readFileSync" => Some(Type::Str),
                        "__tyrus_fs_readdir" => {
                            Some(Type::Array(Box::new(Type::Named("DirEntry".to_string()))))
                        }
                        "__tyrus_fs_mkdir"
                        | "__tyrus_fs_rm"
                        | "__tyrus_fs_cp"
                        | "__tyrus_fs_mv"
                        | "__tyrus_fs_removeAll"
                        | "__tyrus_fs_chmod"
                        | "__tyrus_fs_chown"
                        | "__tyrus_fs_symlink"
                        | "__tyrus_fs_hard_link"
                        | "__tyrus_fs_atomic_write" => Some(Type::Void),
                        "__tyrus_fs_readlink"
                        | "__tyrus_fs_canonicalize"
                        | "__tyrus_fs_temp_file" => Some(Type::Str),
                        "__tyrus_fs_stat" => Some(Type::Named("FileStats".to_string())),
                        "__tyrus_fs_metadata" => Some(Type::Named("Metadata".to_string())),
                        "__tyrus_fs_disk_usage" => Some(Type::Named("DiskUsage".to_string())),
                        "__tyrus_fs_diff" => Some(Type::Named("DiffResult".to_string())),
                        "__tyrus_fs_temp_dir" => Some(Type::Named("TempDir".to_string())),
                        "__tyrus_fs_watch" => Some(Type::Named("FSWatcher".to_string())),
                        "__tyrus_fs_glob" | "__tyrus_fs_search" => {
                            Some(Type::Array(Box::new(Type::Str)))
                        }
                        "__tyrus_fs_mime" => Some(Type::Optional(Box::new(Type::Str))),
                        "__tyrus_os_hostname"
                        | "__tyrus_os_release"
                        | "__tyrus_os_systemName"
                        | "__tyrus_os_locale"
                        | "__tyrus_os_language"
                        | "__tyrus_os_userName"
                        | "__tyrus_os_homeDir"
                        | "__tyrus_os_cacheDir"
                        | "__tyrus_os_configDir"
                        | "__tyrus_os_dataDir"
                        | "__tyrus_os_tempDir"
                        | "__tyrus_os_appDataDir" => Some(Type::Str),
                        "__tyrus_os_desktopDir"
                        | "__tyrus_os_documentsDir"
                        | "__tyrus_os_whoami"
                        | "__tyrus_os_clipboardRead" => Some(Type::Optional(Box::new(Type::Str))),
                        "__tyrus_os_userInfo" => Some(Type::Named("UserInfo".to_string())),
                        "__tyrus_os_cpus" => {
                            Some(Type::Array(Box::new(Type::Named("CpuInfo".to_string()))))
                        }
                        "__tyrus_os_networkInterfaces" => Some(Type::Array(Box::new(Type::Named(
                            "NetworkInterface".to_string(),
                        )))),
                        "__tyrus_os_totalMem" | "__tyrus_os_freeMem" | "__tyrus_os_uptime" => {
                            Some(Type::U64)
                        }
                        "__tyrus_os_loadAvg" => Some(Type::Array(Box::new(Type::F64))),
                        "__tyrus_os_battery" => Some(Type::Optional(Box::new(Type::Named(
                            "BatteryInfo".to_string(),
                        )))),
                        "__tyrus_os_cpuTemp" => Some(Type::Optional(Box::new(Type::F32))),
                        "__tyrus_net_parseIpAddress" => Some(Type::Optional(Box::new(
                            Type::Named("IpAddress".to_string()),
                        ))),
                        "__tyrus_net_parseSocketAddress" => Some(Type::Optional(Box::new(
                            Type::Named("SocketAddress".to_string()),
                        ))),
                        "__tyrus_os_notify"
                        | "__tyrus_os_requestAttention"
                        | "__tyrus_os_revealInFolder"
                        | "__tyrus_os_openUrl"
                        | "__tyrus_os_trash"
                        | "__tyrus_os_clipboardWrite"
                        | "__tyrus_os_preventSleep"
                        | "__tyrus_os_allowSleep" => Some(Type::Void),
                        "__tyrus_os_isDarkMode"
                        | "__tyrus_os_isScreenLocked"
                        | "__tyrus_os_isSessionLocked"
                        | "__tyrus_os_accessibleColorContrast"
                        | "__tyrus_os_hasCapability" => Some(Type::Bool),
                        "__tyrus_os_systemFonts" => {
                            Some(Type::Array(Box::new(Type::Named("FontInfo".to_string()))))
                        }
                        "__tyrus_os_terminalSize" => {
                            Some(Type::Optional(Box::new(Type::Tuple(vec![
                                Type::U16,
                                Type::U16,
                            ]))))
                        }
                        "__tyrus_os_platform" => Some(Type::Named("OsPlatform".to_string())),
                        "__tyrus_os_arch" => Some(Type::Named("OsArch".to_string())),
                        "__tyrus_temporal_timezone_from" => {
                            Some(Type::Named("TimeZone".to_string()))
                        }
                        "__tyrus_temporal_instant_now"
                        | "__tyrus_temporal_instant_fromEpochMilliseconds" => {
                            Some(Type::Named("Instant".to_string()))
                        }
                        "__tyrus_temporal_zonedDateTime_from" => {
                            Some(Type::Named("ZonedDateTime".to_string()))
                        }
                        "__tyrus_temporal_zonedDateTime_toInstant" => {
                            Some(Type::Named("Instant".to_string()))
                        }
                        "__tyrus_temporal_zonedDateTime_toString" => Some(Type::Str),
                        "__tyrus_temporal_instant_toZonedDateTime" => {
                            Some(Type::Named("ZonedDateTime".to_string()))
                        }
                        "__tyrus_temporal_plainDate_fromFields"
                        | "__tyrus_temporal_plainDate_with"
                        | "__tyrus_temporal_plainDate_subtractDuration" => {
                            Some(Type::Named("PlainDate".to_string()))
                        }
                        "__tyrus_temporal_plainTime_fromFields"
                        | "__tyrus_temporal_plainTime_subtractDuration" => {
                            Some(Type::Named("PlainTime".to_string()))
                        }
                        "__tyrus_temporal_plainDate_until"
                        | "__tyrus_temporal_plainDate_since"
                        | "__tyrus_temporal_plainTime_until"
                        | "__tyrus_temporal_plainTime_since"
                        | "__tyrus_temporal_zonedDateTime_until" => {
                            Some(Type::Named("Duration".to_string()))
                        }
                        "__tyrus_temporal_zonedDateTime_equals" => Some(Type::Bool),
                        "__tyrus_temporal_zonedDateTime_addDuration" => {
                            Some(Type::Named("ZonedDateTime".to_string()))
                        }
                        "__tyrus_temporal_zonedDateTime_format" => Some(Type::Str),
                        "__tyrus_temporal_plainDateTime_from"
                        | "__tyrus_temporal_plainDateTime_fromFields"
                        | "__tyrus_temporal_plainDateTime_with"
                        | "__tyrus_temporal_plainDateTime_addDuration"
                        | "__tyrus_temporal_plainDateTime_subtractDuration" => {
                            Some(Type::Named("PlainDateTime".to_string()))
                        }
                        "__tyrus_temporal_plainDateTime_toString" => Some(Type::Str),
                        "__tyrus_temporal_plainDateTime_equals" => Some(Type::Bool),
                        "__tyrus_temporal_plainDateTime_until"
                        | "__tyrus_temporal_plainDateTime_since" => {
                            Some(Type::Named("Duration".to_string()))
                        }
                        "__tyrus_temporal_plainDate_untilWithOptions"
                        | "__tyrus_temporal_plainDate_sinceWithOptions"
                        | "__tyrus_temporal_plainTime_untilWithOptions"
                        | "__tyrus_temporal_plainTime_sinceWithOptions"
                        | "__tyrus_temporal_plainDateTime_untilWithOptions"
                        | "__tyrus_temporal_plainDateTime_sinceWithOptions" => {
                            Some(Type::Named("Duration".to_string()))
                        }
                        "__tyrus_temporal_plainYearMonth_from"
                        | "__tyrus_temporal_plainYearMonth_fromFields"
                        | "__tyrus_temporal_plainYearMonth_add" => {
                            Some(Type::Named("PlainYearMonth".to_string()))
                        }
                        "__tyrus_temporal_plainYearMonth_toString" => Some(Type::Str),
                        "__tyrus_temporal_plainMonthDay_from"
                        | "__tyrus_temporal_plainMonthDay_fromFields" => {
                            Some(Type::Named("PlainMonthDay".to_string()))
                        }
                        "__tyrus_temporal_plainMonthDay_toString" => Some(Type::Str),
                        "__tyrus_temporal_plainMonthDay_toPlainDate" => {
                            Some(Type::Named("PlainDate".to_string()))
                        }
                        "__tyrus_temporal_instant_toEpochMilliseconds" => Some(Type::I64),
                        "__tyrus_temporal_instant_toString" => Some(Type::Str),
                        "__tyrus_temporal_instant_addDuration"
                        | "__tyrus_temporal_instant_subtractDuration" => {
                            Some(Type::Named("Instant".to_string()))
                        }
                        "__tyrus_temporal_plainDate_from" => {
                            Some(Type::Named("PlainDate".to_string()))
                        }
                        "__tyrus_temporal_plainDate_toString" => Some(Type::Str),
                        "__tyrus_temporal_plainDate_equals" => Some(Type::Bool),
                        "__tyrus_temporal_plainDate_addDays" => {
                            Some(Type::Named("PlainDate".to_string()))
                        }
                        "__tyrus_temporal_plainDate_dayOfWeek"
                        | "__tyrus_temporal_plainDate_dayOfYear" => Some(Type::U32),
                        "__tyrus_temporal_plainDate_addMonths"
                        | "__tyrus_temporal_plainDate_addYears" => {
                            Some(Type::Named("PlainDate".to_string()))
                        }
                        "__tyrus_temporal_plainDate_daysUntil" => Some(Type::I64),
                        "__tyrus_temporal_plainTime_from" => {
                            Some(Type::Named("PlainTime".to_string()))
                        }
                        "__tyrus_temporal_plainTime_toString" => Some(Type::Str),
                        "__tyrus_temporal_plainTime_equals" => Some(Type::Bool),
                        "__tyrus_temporal_plainTime_addSeconds" => {
                            Some(Type::Named("PlainTime".to_string()))
                        }
                        "__tyrus_temporal_plainTime_secondsUntil" => Some(Type::I64),
                        "__tyrus_temporal_plainTime_addNanoseconds" => {
                            Some(Type::Named("PlainTime".to_string()))
                        }
                        "__tyrus_temporal_plainTime_nanosecondsUntil" => Some(Type::I64),
                        "__tyrus_temporal_duration_fromFields" => {
                            Some(Type::Named("Duration".to_string()))
                        }
                        "__tyrus_temporal_duration_total" => Some(Type::I64),
                        "__tyrus_temporal_duration_round" => {
                            Some(Type::Named("Duration".to_string()))
                        }
                        "__tyrus_temporal_plainDate_addDuration" => {
                            Some(Type::Named("PlainDate".to_string()))
                        }
                        "__tyrus_temporal_plainTime_addDuration" => {
                            Some(Type::Named("PlainTime".to_string()))
                        }
                        tyrus_core::crypto::TIMING_SAFE_EQUAL_TARGET => Some(Type::Bool),
                        "tyrus_math_is_prime" | "tyrus_math_approx_equal" => Some(Type::Bool),
                        _ => None,
                    }
                }),
            ExprKind::BinOp { op, left, right } => {
                // Comparisons and `in`/`instanceof`-style operators yield a
                // boolean; `??` yields the non-optional inner type.
                match op {
                    BinOp::Gt
                    | BinOp::Lt
                    | BinOp::Gte
                    | BinOp::Lte
                    | BinOp::Eq
                    | BinOp::Neq
                    | BinOp::And
                    | BinOp::Or => Some(Type::Bool),
                    BinOp::NullCoalesce => match self.expr_type_hint(left) {
                        Some(Type::Optional(inner)) => Some(*inner),
                        other => other.or_else(|| self.expr_type_hint(right)),
                    },
                    _ => self
                        .expr_type_hint(left)
                        .or_else(|| self.expr_type_hint(right)),
                }
            }
            ExprKind::Pipeline { left, right } => {
                if tyrus_core::ast::contains_outer_topic(right) {
                    self.expr_type_hint(right)
                } else {
                    let call = tyrus_core::ast::desugar_pipeline(left, right)?;
                    self.expr_type_hint(&call)
                }
            }
            ExprKind::Topic => self.topic_values.last().map(|(_, ty)| ty.clone()),
            ExprKind::Unwrap(inner) => self.expr_type_hint(inner).map(|ty| match ty {
                Type::Optional(inner) => *inner,
                other => other,
            }),
            ExprKind::MethodCall {
                object,
                method,
                args,
                ..
            }
            | ExprKind::OptionalMethodCall {
                object,
                method,
                args,
                ..
            } => {
                // `X.fromArray(...)` static constructors on native `tyrus:algorithm`
                // types are reached with the type name as the receiver, which has
                // no value type of its own to hint from.
                if method == "fromArray" {
                    if let ExprKind::Ident(type_name) = object.kind() {
                        let element = args
                            .first()
                            .and_then(|source| self.expr_type_hint(source))
                            .and_then(|source_ty| match transparent_codegen_type(&source_ty) {
                                Type::Array(element) => Some((**element).clone()),
                                _ => None,
                            })
                            .unwrap_or(Type::Unknown);
                        return Some(match type_name.as_str() {
                            "BitSet" | tyrus_core::algorithm::BIT_SET_NEW_TARGET => Type::BitSet,
                            "LinkedList" | tyrus_core::algorithm::LINKED_LIST_NEW_TARGET => {
                                Type::LinkedList(Box::new(element))
                            }
                            "DoubleLinkedList"
                            | tyrus_core::algorithm::DOUBLE_LINKED_LIST_NEW_TARGET => {
                                Type::DoubleLinkedList(Box::new(element))
                            }
                            _ => return None,
                        });
                    }
                }
                // `x.toString()` on any primitive scalar is a string.
                if method == "toString" && args.is_empty() {
                    if let Some(ty) = self.expr_type_hint(object) {
                        let scalar = transparent_codegen_type(&ty);
                        if matches!(scalar, Type::Str | Type::Bool)
                            || is_integer_type(scalar)
                            || is_float_type(scalar)
                        {
                            return Some(Type::Str);
                        }
                    }
                }
                let object_type = self.expr_type_hint(object)?;
                // `copy()` returns whatever it was called on, and saying so here
                // is what stops the result being boxed a second time: an
                // `Optional` copy is already an optional, and a binding that did
                // not know that wrapped the clone's box in another box. The
                // value then read as absent, silently, and the compiler was
                // telling the reader to write `.copy()` in exactly that place.
                if method == "copy" && args.is_empty() {
                    return Some(object_type);
                }
                let (object_type, optional) = match object_type {
                    Type::Optional(inner) => (*inner, true),
                    other => (other, false),
                };
                if matches!(method.as_str(), "pick" | "omit") {
                    if let (Some(fields), Some(keys)) = (
                        self.declared_fields(&object_type),
                        args.first().and_then(|argument| {
                            crate::methods::static_object_projection_keys(
                                argument,
                                self.expr_type_hint(argument),
                            )
                        }),
                    ) {
                        let fields = fields
                            .into_iter()
                            .filter(|field| {
                                let selected = keys.iter().any(|key| key == &field.name);
                                if method == "pick" {
                                    selected
                                } else {
                                    !selected
                                }
                            })
                            .collect();
                        return Some(Type::Object(fields));
                    }
                }
                if let Type::Apply {
                    name,
                    args: type_args,
                } = &object_type
                {
                    if name == "HttpReply"
                        && matches!(
                            method.as_str(),
                            "setCookie"
                                | "clearCookie"
                                | "setCookies"
                                | "clearCookies"
                                | "header"
                                | "appendHeader"
                                | "removeHeader"
                                | "type"
                        )
                    {
                        return Some(object_type.clone());
                    }
                    if name == "HttpReply" && method == "status" {
                        let status = args.first().and_then(|arg| self.http_status_arg(arg));
                        let schema = status.and_then(|status| {
                            type_args
                                .first()
                                .and_then(|reply| http_reply_schema_for_status(reply, status))
                        });
                        if let (Some(status), Some(schema)) = (status, schema) {
                            return Some(Type::Apply {
                                name: "__HttpReplyStatus".to_string(),
                                args: vec![
                                    Type::Lit(Box::new(Expr::synthetic(ExprKind::IntLit(
                                        status as i128,
                                    )))),
                                    schema,
                                ],
                            });
                        }
                    }
                    if (name == "HttpReply" || name == "__HttpReplyStatus") && method == "send" {
                        return Some(Type::Void);
                    }
                }
                if let Type::Map(key, value) = transparent_codegen_type(&object_type) {
                    let (key, value) = (key.as_ref().clone(), value.as_ref().clone());
                    return match method.as_str() {
                        "get" => Some(Type::Optional(Box::new(value))),
                        "set" => Some(Type::Map(Box::new(key), Box::new(value))),
                        "getOrInsert" => Some(Type::MutRef(Box::new(value))),
                        "has" | "delete" => Some(Type::Bool),
                        "keys" => Some(Type::Array(Box::new(key))),
                        "values" => Some(Type::Array(Box::new(value))),
                        "entries" => Some(Type::Array(Box::new(Type::Tuple(vec![key, value])))),
                        _ => None,
                    };
                }
                if let Type::Set(element) = transparent_codegen_type(&object_type) {
                    let element = element.as_ref().clone();
                    return match method.as_str() {
                        "add" => Some(Type::Set(Box::new(element))),
                        "has" | "delete" => Some(Type::Bool),
                        "values" => Some(Type::Array(Box::new(element))),
                        _ => None,
                    };
                }
                if let Type::BinaryHeap(element) = transparent_codegen_type(&object_type) {
                    let element = element.as_ref().clone();
                    return match method.as_str() {
                        "pop" | "peek" => Some(Type::Optional(Box::new(element))),
                        "len" => Some(Type::Usize),
                        "isEmpty" => Some(Type::Bool),
                        "push" | "clear" => Some(Type::Void),
                        _ => None,
                    };
                }
                if let Type::BinomialHeap(element) = transparent_codegen_type(&object_type) {
                    let element = element.as_ref().clone();
                    return match method.as_str() {
                        "pop" | "peek" => Some(Type::Optional(Box::new(element))),
                        "len" => Some(Type::Usize),
                        "isEmpty" => Some(Type::Bool),
                        "push" | "clear" => Some(Type::Void),
                        _ => None,
                    };
                }
                if let Type::UnionFind(element) = transparent_codegen_type(&object_type) {
                    let element = element.as_ref().clone();
                    return match method.as_str() {
                        "find" | "setCount" => Some(element),
                        "union" | "connected" => Some(Type::Bool),
                        _ => None,
                    };
                }
                if let Type::Counter(element) = transparent_codegen_type(&object_type) {
                    let element = element.as_ref().clone();
                    return match method.as_str() {
                        "count" => Some(Type::I32),
                        "total" => Some(Type::I32),
                        "unique" => Some(Type::Usize),
                        "isEmpty" => Some(Type::Bool),
                        "add" | "remove" | "clear" => Some(Type::Void),
                        "mostCommon" => {
                            Some(Type::Array(Box::new(Type::Tuple(vec![element, Type::I32]))))
                        }
                        _ => None,
                    };
                }
                if let Type::Deque(element) = transparent_codegen_type(&object_type) {
                    let element = element.as_ref().clone();
                    return match method.as_str() {
                        "pushFront" | "pushBack" | "clear" => Some(Type::Void),
                        "popFront" | "popBack" => Some(Type::Optional(Box::new(element))),
                        "peekFront" | "peekBack" => Some(Type::Optional(Box::new(element))),
                        "len" => Some(Type::Usize),
                        "isEmpty" => Some(Type::Bool),
                        _ => None,
                    };
                }
                if let Type::FenwickTree = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "add" => Some(Type::Void),
                        "sum" => Some(Type::I32),
                        "len" => Some(Type::Usize),
                        "isEmpty" => Some(Type::Bool),
                        _ => None,
                    };
                }
                if let Type::BubbleSort = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "step" | "done" | "swapped" => Some(Type::Bool),
                        "run" | "values" => Some(Type::Array(Box::new(Type::I32))),
                        "left" | "right" | "pass" | "comparisons" | "swaps" => Some(Type::Usize),
                        "reset" => Some(Type::Void),
                        _ => None,
                    };
                }
                if let Type::SegmentTree = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "update" => Some(Type::Void),
                        "query" => Some(Type::I32),
                        "len" => Some(Type::Usize),
                        "isEmpty" => Some(Type::Bool),
                        _ => None,
                    };
                }
                if let Type::SegmentTreeLazy = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "updateRange" => Some(Type::Void),
                        "query" => Some(Type::I32),
                        "len" => Some(Type::Usize),
                        "isEmpty" => Some(Type::Bool),
                        _ => None,
                    };
                }
                if let Type::AvlTree(_)
                | Type::RedBlackTree(_)
                | Type::SplayTree(_)
                | Type::Treap(_) = transparent_codegen_type(&object_type)
                {
                    return match method.as_str() {
                        "insert" => Some(Type::Void),
                        "contains" => Some(Type::Bool),
                        "len" => Some(Type::Usize),
                        "isEmpty" => Some(Type::Bool),
                        _ => None,
                    };
                }
                if let Type::SortedSet(element) = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "insert" | "remove" | "contains" => Some(Type::Bool),
                        "min" | "max" => Some(Type::Optional(Box::new((**element).clone()))),
                        "len" => Some(Type::Usize),
                        "isEmpty" => Some(Type::Bool),
                        "clear" => Some(Type::Void),
                        _ => None,
                    };
                }
                if let Type::SkipList(element) = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "insert" | "remove" | "contains" => Some(Type::Bool),
                        "min" | "max" => Some(Type::Optional(Box::new((**element).clone()))),
                        "len" => Some(Type::Usize),
                        "isEmpty" => Some(Type::Bool),
                        "clear" => Some(Type::Void),
                        _ => None,
                    };
                }
                if let Type::SortedMap(key, value) = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "set" => Some(Type::Void),
                        "get" => Some(Type::Optional(Box::new((**value).clone()))),
                        "has" | "delete" => Some(Type::Bool),
                        "min" | "max" => Some(Type::Optional(Box::new((**key).clone()))),
                        "len" => Some(Type::Usize),
                        "isEmpty" => Some(Type::Bool),
                        "clear" => Some(Type::Void),
                        _ => None,
                    };
                }
                if let Type::Graph(node, weight) = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "addEdge" | "addNode" => Some(Type::Void),
                        "removeNode" | "removeEdge" | "hasNode" | "hasEdge" => Some(Type::Bool),
                        "edge" => Some(Type::Optional(Box::new((**weight).clone()))),
                        "neighbors" | "nodes" => Some(Type::Array(Box::new((**node).clone()))),
                        "degree" | "nodeCount" | "edgeCount" => Some(Type::Usize),
                        "isEmpty" => Some(Type::Bool),
                        "edges" => Some(Type::Array(Box::new(Type::Tuple(vec![
                            (**node).clone(),
                            (**node).clone(),
                            (**weight).clone(),
                        ])))),
                        "reverse" => Some(Type::Graph(
                            Box::new((**node).clone()),
                            Box::new((**weight).clone()),
                        )),
                        "mapEdges" => {
                            let new_weight = args
                                .first()
                                .and_then(|callback| {
                                    self.infer_callback_return_type(callback, &[(**weight).clone()])
                                })
                                .unwrap_or_else(|| (**weight).clone());
                            Some(Type::Graph(
                                Box::new((**node).clone()),
                                Box::new(new_weight),
                            ))
                        }
                        "mapNodes" => {
                            let new_node = args
                                .first()
                                .and_then(|callback| {
                                    self.infer_callback_return_type(callback, &[(**node).clone()])
                                })
                                .unwrap_or_else(|| (**node).clone());
                            Some(Type::Graph(
                                Box::new(new_node),
                                Box::new((**weight).clone()),
                            ))
                        }
                        "toDot" | "toString" => Some(Type::Str),
                        _ => None,
                    };
                }
                if let Type::SparseTable = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "query" => Some(Type::I32),
                        "len" => Some(Type::Usize),
                        "isEmpty" => Some(Type::Bool),
                        _ => None,
                    };
                }
                if let Type::BitSet = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "set" | "flip" | "clear" => Some(Type::Void),
                        "get" | "isSubset" | "isSuperset" => Some(Type::Bool),
                        "count" => Some(Type::Usize),
                        "isEmpty" => Some(Type::Bool),
                        "union" | "intersection" | "difference" | "complement" => {
                            Some(Type::BitSet)
                        }
                        _ => None,
                    };
                }
                if let Type::Trie = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "insert" | "clear" => Some(Type::Void),
                        "search" | "startsWith" | "isEmpty" => Some(Type::Bool),
                        "len" => Some(Type::Usize),
                        _ => None,
                    };
                }
                if let Type::Lca = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "query" => Some(Type::Usize),
                        _ => None,
                    };
                }
                if let Type::Hld = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "queryPath" => Some(Type::Array(Box::new(Type::Tuple(vec![
                            Type::Usize,
                            Type::Usize,
                        ])))),
                        "position" | "head" => Some(Type::Usize),
                        _ => None,
                    };
                }
                if let Type::Centroid = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "parentOf" => Some(Type::Optional(Box::new(Type::Usize))),
                        "depth" => Some(Type::Usize),
                        _ => None,
                    };
                }
                if let Type::SuffixTree = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "getSuffixArray" => Some(Type::Array(Box::new(Type::Usize))),
                        _ => None,
                    };
                }
                if let Type::BloomFilter = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "insert" => Some(Type::Void),
                        "contains" => Some(Type::Bool),
                        _ => None,
                    };
                }
                if let Type::LinkedList(element) | Type::DoubleLinkedList(element) =
                    transparent_codegen_type(&object_type)
                {
                    let element = element.as_ref().clone();
                    return match method.as_str() {
                        "pushFront" | "pushBack" | "clear" => Some(Type::Void),
                        "popFront" | "popBack" | "front" | "back" => {
                            Some(Type::Optional(Box::new(element)))
                        }
                        "len" => Some(Type::Usize),
                        "isEmpty" => Some(Type::Bool),
                        _ => None,
                    };
                }
                if let Type::Range(_) = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "contains" => Some(Type::Bool),
                        _ => None,
                    };
                }
                if let Type::Char = transparent_codegen_type(&object_type) {
                    return match method.as_str() {
                        "toUpperCase" | "toLowerCase" => Some(Type::Char),
                        "isDigit" | "isAlphabetic" | "isAlphanumeric" | "isWhitespace" => {
                            Some(Type::Bool)
                        }
                        "toString" => Some(Type::Str),
                        _ => None,
                    };
                }
                if let Type::Str = transparent_codegen_type(&object_type) {
                    let result = match method.as_str() {
                        "charAt" => Some(Type::Str),
                        "chars" => Some(Type::Array(Box::new(Type::Char))),
                        "graphemes" => Some(Type::Array(Box::new(Type::Str))),
                        "charCodeAt" => Some(Type::I32),
                        "indexOf" | "lastIndexOf" => Some(Type::I64),
                        "includes" | "startsWith" | "endsWith" => Some(Type::Bool),
                        "match" => Some(Type::Optional(Box::new(Type::Array(Box::new(Type::Str))))),
                        "search" => Some(Type::I32),
                        "slice" | "substring" => Some(Type::Str),
                        "trim" | "trimStart" | "trimEnd" => Some(Type::Str),
                        "toLowerCase" | "toUpperCase" => Some(Type::Str),
                        "split" => Some(Type::Array(Box::new(Type::Str))),
                        "matchAll" => Some(Type::Array(Box::new(Type::Array(Box::new(Type::Str))))),
                        "concat" => Some(Type::Str),
                        "replace" => Some(Type::Str),
                        "repeat" => Some(Type::Str),
                        "padStart" | "padEnd" => Some(Type::Str),
                        "count" => Some(Type::Usize),
                        _ => None,
                    };
                    return result.map(|ty| {
                        if optional {
                            match ty {
                                Type::Optional(_) => ty,
                                other => Type::Optional(Box::new(other)),
                            }
                        } else {
                            ty
                        }
                    });
                }
                if let Type::Regex = transparent_codegen_type(&object_type) {
                    let result = match method.as_str() {
                        "test" => Some(Type::Bool),
                        "exec" => Some(Type::Optional(Box::new(Type::Array(Box::new(Type::Str))))),
                        "execAll" => Some(Type::Optional(Box::new(Type::Array(Box::new(
                            Type::Array(Box::new(Type::Str)),
                        ))))),
                        "toString" => Some(Type::Str),
                        _ => None,
                    };
                    return result.map(|ty| {
                        if optional {
                            match ty {
                                Type::Optional(_) => ty,
                                other => Type::Optional(Box::new(other)),
                            }
                        } else {
                            ty
                        }
                    });
                }
                if let Type::Apply {
                    name,
                    args: promise_args,
                } = &object_type
                {
                    if name == "Promise" && promise_args.len() == 1 {
                        let payload = promise_args[0].clone();
                        let result = match method.as_str() {
                            "then" => self
                                .infer_callback_return_type(args.first()?, &[payload])
                                .map(|returned| match returned {
                                    Type::Apply { name, args }
                                        if name == "Promise" && args.len() == 1 =>
                                    {
                                        Type::Apply { name, args }
                                    }
                                    returned => Type::Apply {
                                        name: "Promise".to_string(),
                                        args: vec![returned],
                                    },
                                }),
                            "catch" => {
                                let recovered = self.infer_callback_return_type(
                                    args.first()?,
                                    &[Type::Named("Error".to_string())],
                                )?;
                                let recovered = match recovered {
                                    Type::Apply { name, args }
                                        if name == "Promise" && args.len() == 1 =>
                                    {
                                        args[0].clone()
                                    }
                                    recovered => recovered,
                                };
                                Some(Type::Apply {
                                    name: "Promise".to_string(),
                                    args: vec![if recovered == payload {
                                        payload
                                    } else {
                                        Type::Union(vec![payload, recovered])
                                    }],
                                })
                            }
                            "finally" => Some(Type::Apply {
                                name: "Promise".to_string(),
                                args: vec![payload],
                            }),
                            _ => None,
                        };
                        return result;
                    }
                    if name == "JoinHandle" && promise_args.len() == 1 && method == "join" {
                        return Some(Type::Apply {
                            name: "Promise".to_string(),
                            args: vec![promise_args[0].clone()],
                        });
                    }
                    if name == "Sender" && promise_args.len() == 1 {
                        return match method.as_str() {
                            "send" => Some(Type::Apply {
                                name: "Promise".to_string(),
                                args: vec![Type::Void],
                            }),
                            "trySend" => Some(Type::Bool),
                            _ => None,
                        };
                    }
                    if name == "Receiver" && promise_args.len() == 1 {
                        let payload = promise_args[0].clone();
                        return match method.as_str() {
                            "recv" => Some(Type::Apply {
                                name: "Promise".to_string(),
                                args: vec![Type::Optional(Box::new(payload))],
                            }),
                            "tryRecv" => Some(Type::Optional(Box::new(payload))),
                            "close" => Some(Type::Void),
                            _ => None,
                        };
                    }
                    if name == "Mutex" && promise_args.len() == 1 {
                        let guard = Type::Apply {
                            name: "MutexGuard".to_string(),
                            args: vec![promise_args[0].clone()],
                        };
                        return match method.as_str() {
                            "lock" => Some(Type::Apply {
                                name: "Promise".to_string(),
                                args: vec![guard],
                            }),
                            "tryLock" => Some(Type::Optional(Box::new(guard))),
                            _ => None,
                        };
                    }
                    if name == "RwLock" && promise_args.len() == 1 {
                        let read_guard = Type::Apply {
                            name: "RwReadGuard".to_string(),
                            args: vec![promise_args[0].clone()],
                        };
                        let write_guard = Type::Apply {
                            name: "RwWriteGuard".to_string(),
                            args: vec![promise_args[0].clone()],
                        };
                        return match method.as_str() {
                            "read" => Some(Type::Apply {
                                name: "Promise".to_string(),
                                args: vec![read_guard],
                            }),
                            "write" => Some(Type::Apply {
                                name: "Promise".to_string(),
                                args: vec![write_guard],
                            }),
                            "tryRead" => Some(Type::Optional(Box::new(read_guard))),
                            "tryWrite" => Some(Type::Optional(Box::new(write_guard))),
                            _ => None,
                        };
                    }
                }
                if matches!(transparent_codegen_type(&object_type), Type::Named(name) if name == "HttpRouter")
                    && method == "start"
                {
                    return Some(Type::Named("HttpServer".to_string()));
                }
                if matches!(transparent_codegen_type(&object_type), Type::Named(name) if name == "HttpServer")
                {
                    return match method.as_str() {
                        "close" | "closed" => Some(Type::Apply {
                            name: "Promise".to_string(),
                            args: vec![Type::Void],
                        }),
                        "port" => Some(Type::I32),
                        _ => None,
                    };
                }
                if matches!(transparent_codegen_type(&object_type), Type::Named(name) if name == "WebSocket")
                {
                    let promise_of = |payload: Type| Type::Apply {
                        name: "Promise".to_string(),
                        args: vec![payload],
                    };
                    return match method.as_str() {
                        "stream" => Some(promise_of(Type::Apply {
                            name: "DuplexStream".to_string(),
                            args: vec![
                                Type::Array(Box::new(Type::U8)),
                                Type::Array(Box::new(Type::U8)),
                            ],
                        })),
                        "receive" => Some(promise_of(Type::Optional(Box::new(Type::Named(
                            "WebSocketMessage".to_string(),
                        ))))),
                        "sendText" | "sendBytes" | "close" => Some(promise_of(Type::Void)),
                        "protocol" => Some(Type::Str),
                        "closeCode" => Some(Type::Optional(Box::new(Type::I32))),
                        _ => None,
                    };
                }
                if matches!(transparent_codegen_type(&object_type), Type::Named(name) if name == "ChildProcess")
                {
                    return match method.as_str() {
                        "wait" => Some(Type::Apply {
                            name: "Promise".to_string(),
                            args: vec![Type::I32],
                        }),
                        "kill" => Some(Type::Apply {
                            name: "Promise".to_string(),
                            args: vec![Type::Void],
                        }),
                        _ => None,
                    };
                }
                if matches!(transparent_codegen_type(&object_type), Type::Named(name) if name == "TcpStream")
                    && method == "stream"
                {
                    return Some(Type::Apply {
                        name: "Promise".to_string(),
                        args: vec![Type::Apply {
                            name: "DuplexStream".to_string(),
                            args: vec![
                                Type::Array(Box::new(Type::U8)),
                                Type::Array(Box::new(Type::U8)),
                            ],
                        }],
                    });
                }
                // Stream methods answer with the same promises the checker
                // gives them. Without a hint, an array literal of them had no
                // element type: `Promise.all([a.pipeTo(b), c.pipeTo(d)])` failed
                // in codegen as if the array were empty.
                if let Type::Apply { name, args } = transparent_codegen_type(&object_type) {
                    let promise_of = |payload: Type| {
                        Some(Type::Apply {
                            name: "Promise".to_string(),
                            args: vec![payload],
                        })
                    };
                    match (name.as_str(), args.as_slice(), method.as_str()) {
                        ("ReadableStream", [item], "read") => {
                            return promise_of(Type::Optional(Box::new(item.clone())));
                        }
                        ("ReadableStream", [_], "pipeTo" | "close")
                        | ("WritableStream", [_], "write" | "close")
                        | ("DuplexStream" | "TransformStream", [_, _], "close") => {
                            return promise_of(Type::Void);
                        }
                        _ => {}
                    }
                }
                if matches!(transparent_codegen_type(&object_type), Type::Named(name) if name == "Semaphore")
                {
                    let permit = Type::Named("SemaphorePermit".to_string());
                    return match method.as_str() {
                        "acquire" => Some(Type::Apply {
                            name: "Promise".to_string(),
                            args: vec![permit],
                        }),
                        "tryAcquire" => Some(Type::Optional(Box::new(permit))),
                        _ => None,
                    };
                }
                // A native `tyrus:algorithm` type answers its methods through the
                // interface field list, so the codegen never needs a per-method
                // table to infer a method call's return type (which also feeds
                // `console.log` rendering and nullish-coalescing operands).
                if let Type::Named(name) = transparent_codegen_type(&object_type) {
                    let method_return = tyrus_core::algorithm::algorithm_interface_fields()
                        .iter()
                        .find(|(interface, _)| interface == name)
                        .and_then(|(_, fields)| fields.iter().find(|field| field.name == *method))
                        .and_then(|field| match &field.ty {
                            Type::Function { ret, .. } => Some(self.resolve_type(ret)),
                            _ => None,
                        });
                    if let Some(returned) = method_return {
                        return Some(returned);
                    }
                }
                // A tuple reaches the array surface through its unified element,
                // so the method return types below resolve exactly as they do for
                // an array. `transparent_codegen_type` also lets a `readonly`
                // receiver through: it is a rule, not a representation.
                let element: Box<Type> = match transparent_codegen_type(&object_type) {
                    Type::Array(element) => element.clone(),
                    Type::Tuple(elements) => {
                        let resolved = elements
                            .iter()
                            .map(|element| self.resolve_type(element))
                            .collect::<Vec<_>>();
                        Box::new(
                            tyrus_core::type_checker::tuple_sequence(&resolved)
                                .element()?
                                .clone(),
                        )
                    }
                    _ => return None,
                };
                let result = match method.as_str() {
                    "map" => self
                        .infer_callback_return_type(
                            args.first()?,
                            &[
                                (*element).clone(),
                                Type::Usize,
                                Type::Array(element.clone()),
                            ],
                        )
                        .map(|result| Type::Array(Box::new(result))),
                    "flatMap" => self
                        .infer_callback_return_type(
                            args.first()?,
                            &[
                                (*element).clone(),
                                Type::Usize,
                                Type::Array(element.clone()),
                            ],
                        )
                        .and_then(|result| match result {
                            Type::Array(inner) => Some(Type::Array(inner)),
                            _ => None,
                        }),
                    "filter" | "sort" | "toSorted" | "sortedBy" | "unique" | "uniqueBy" => {
                        Some(Type::Array(element))
                    }
                    // These mirror `TypeChecker`'s own return types for the
                    // functional methods (`type_checker/functional_arrays.rs`).
                    // Leaving them out did not fail loudly: the hint fell back to
                    // `Type::Unknown`, and `console.log` of such a call printed
                    // nothing at all, since the printer dispatches on the hint.
                    "partition" => Some(Type::Tuple(vec![
                        Type::Array(element.clone()),
                        Type::Array(element),
                    ])),
                    "windows" => Some(Type::Array(Box::new(Type::Array(element)))),
                    "scan" => self
                        .codegen_expr_type(args.first()?)
                        .map(|accumulator| Type::Array(Box::new(accumulator))),
                    "groupBy" => self
                        .infer_callback_return_type(args.first()?, &[(*element).clone()])
                        .map(|key| Type::Map(Box::new(key), Box::new(Type::Array(element)))),
                    "cartesianProduct" => {
                        match transparent_codegen_type(&self.expr_type_hint(args.first()?)?) {
                            Type::Array(other) => Some(Type::Array(Box::new(Type::Tuple(vec![
                                (*element).clone(),
                                (**other).clone(),
                            ])))),
                            _ => None,
                        }
                    }
                    "zip" => match transparent_codegen_type(&self.expr_type_hint(args.first()?)?) {
                        Type::Array(other) => Some(Type::Array(Box::new(Type::Tuple(vec![
                            (*element).clone(),
                            (**other).clone(),
                        ])))),
                        _ => None,
                    },
                    "transpose" => match transparent_codegen_type(element.as_ref()) {
                        Type::Array(inner) => {
                            Some(Type::Array(Box::new(Type::Array(inner.clone()))))
                        }
                        _ => None,
                    },
                    "some" | "every" => Some(Type::Bool),
                    "find" | "findLast" => Some(Type::Optional(element)),
                    "findIndex" | "findLastIndex" => Some(Type::I64),
                    "forEach" => Some(Type::Void),
                    "reduce" | "reduceRight" => args
                        .get(1)
                        .and_then(|initial| self.codegen_expr_type(initial))
                        .or_else(|| Some((*element).clone())),
                    "flat" => match *element {
                        Type::Array(inner) => Some(Type::Array(inner)),
                        other => Some(Type::Array(Box::new(other))),
                    },
                    "push" | "unshift" => Some(Type::Usize),
                    "pop" | "shift" => Some(Type::Optional(element)),
                    "splice" => Some(Type::Array(element)),
                    "indexOf" | "lastIndexOf" => Some(Type::I64),
                    "includes" | "equals" => Some(Type::Bool),
                    "count" => Some(Type::Usize),
                    "toggle" | "toggleAll" => Some(Type::Array(element)),
                    "reverse" | "slice" | "concat" | "fill" | "copyWithin" | "toReversed"
                    | "shuffle" | "sample" | "with" | "values" => Some(Type::Array(element)),
                    "splitAt" => Some(Type::Tuple(vec![
                        Type::Array(element.clone()),
                        Type::Array(element),
                    ])),
                    "at" => Some(Type::Optional(element)),
                    "keys" => Some(Type::Array(Box::new(Type::Usize))),
                    "entries" => Some(Type::Array(Box::new(Type::Tuple(vec![
                        Type::Usize,
                        *element,
                    ])))),
                    "join" => Some(Type::Str),
                    "first" | "last" => Some(Type::Optional(element)),
                    "random" => Some(*element),
                    "sum" | "product" => Some(*element),
                    "avg" => Some(Type::Optional(Box::new(
                        if matches!(transparent_codegen_type(element.as_ref()), Type::F128) {
                            Type::F128
                        } else {
                            Type::F64
                        },
                    ))),
                    "rotate" => Some(Type::Array(element)),
                    "sumBy" => None,
                    "avgBy" => Some(Type::Optional(Box::new(Type::F64))),
                    _ => None,
                };
                result.map(|ty| {
                    if optional {
                        match ty {
                            Type::Optional(_) => ty,
                            other => Type::Optional(Box::new(other)),
                        }
                    } else {
                        ty
                    }
                })
            }
            ExprKind::Null | ExprKind::None | ExprKind::ArrowFn { .. } | ExprKind::If { .. } => {
                None
            }
            ExprKind::Loop { body } => self.loop_value_type_hint(body),
            ExprKind::Neg(inner) | ExprKind::BitNot(inner) => self.expr_type_hint(inner),
            ExprKind::PrefixIncr(inner)
            | ExprKind::PostfixIncr(inner)
            | ExprKind::PrefixDecr(inner)
            | ExprKind::PostfixDecr(inner) => self.expr_type_hint(inner),
            ExprKind::Ternary { then_expr, .. } => self.expr_type_hint(then_expr),
            ExprKind::TypeAssert { ty, .. } => Some(ty.clone()),
            // `as const` gives the expression a type of its own, literal types,
            // and a fixed-length tuple for an array literal. The hint has to come
            // from the same rule the checker used, or codegen would lay the value
            // out as the untouched inner expression instead.
            ExprKind::ConstAssert(inner) => {
                Some(tyrus_core::type_checker::const_assertion_type(inner))
            }
            ExprKind::Comptime(inner) => self.expr_type_hint(inner),
            ExprKind::Spread(inner) => self.expr_type_hint(inner),
            ExprKind::Await(inner) => {
                let promise = self.expr_type_hint(inner)?;
                match transparent_codegen_type(&promise) {
                    Type::Apply { name, args } if name == "Promise" && args.len() == 1 => {
                        args.first().cloned()
                    }
                    _ => None,
                }
            }
            ExprKind::In { .. } => Some(Type::Bool),
            ExprKind::Is { .. } => Some(Type::Bool),
            ExprKind::Range { start, end, .. } => {
                let element = self
                    .expr_type_hint(start)
                    .or_else(|| self.expr_type_hint(end))?;
                Some(Type::Range(Box::new(element)))
            }
            ExprKind::ChainedComparison { .. } => Some(Type::Bool),
        }
    }

    /// The type a `loop` expression produces: the first `break value`'s type at
    /// the loop's own break level, or `None` when the loop is value-less. The
    /// type checker has already rejected mixed value/value-less breaks, so the
    /// first one found decides. Nested loops, switches and arrow functions own
    /// their breaks, so they are not descended into.
    pub(super) fn loop_value_type_hint(&self, body: &[Stmt]) -> Option<Type> {
        for statement in body {
            match statement.kind() {
                StmtKind::Break(Some(value)) => {
                    let ty = self.expr_type_hint(value);
                    if ty.is_some() {
                        return ty;
                    }
                }
                StmtKind::Break(None) | StmtKind::Continue => return None,
                StmtKind::Expr(expression) => {
                    if let ExprKind::If {
                        cond: _,
                        then_block,
                        else_block,
                    } = expression.kind()
                    {
                        if let Some(ty) = self.loop_value_type_hint(then_block) {
                            return Some(ty);
                        }
                        if let Some(else_block) = else_block {
                            if let Some(ty) = self.loop_value_type_hint(else_block) {
                                return Some(ty);
                            }
                        }
                    }
                }
                StmtKind::TryCatch {
                    try_body,
                    catch_body,
                    finally_body,
                    ..
                } => {
                    if let Some(ty) = self.loop_value_type_hint(try_body) {
                        return Some(ty);
                    }
                    if let Some(ty) = self.loop_value_type_hint(catch_body) {
                        return Some(ty);
                    }
                    if let Some(finally_body) = finally_body {
                        if let Some(ty) = self.loop_value_type_hint(finally_body) {
                            return Some(ty);
                        }
                    }
                }
                _ => {}
            }
        }
        None
    }

    pub(super) fn infer_decl_type(&self, value: &Expr) -> Option<Type> {
        if matches!(value.kind(), ExprKind::UIntLit(_)) {
            return None;
        }
        if let Some(literal) = codegen_const_int(value) {
            if literal < i128::from(i64::MIN) || literal > i128::from(i64::MAX) {
                return Some(Type::I128);
            }
            if literal < i128::from(i32::MIN) || literal > i128::from(i32::MAX) {
                return Some(Type::I64);
            }
        }
        match value.kind() {
            ExprKind::MethodCall { object, method, .. } if method == "toJson" => self
                .expr_type_hint(object)
                .filter(|ty| matches!(transparent_codegen_type(ty), Type::Named(name) if self.declared_interfaces.contains_key(name)))
                .map(|_| Type::Str),
            ExprKind::MethodCall { object, method, .. }
                if method == "fromJson"
                    && matches!(object.kind(), ExprKind::Ident(name) if self.declared_interfaces.contains_key(name)) =>
            {
                let ExprKind::Ident(name) = object.kind() else {
                    unreachable!("the guard requires an interface identifier");
                };
                Some(Type::Result {
                    success: Box::new(Type::Named(name.clone())),
                    error: Box::new(Type::Named("JsonError".to_string())),
                })
            }
            ExprKind::ObjectLit(fields) => {
                let mut inferred = Vec::with_capacity(fields.len());
                for (name, field_value) in fields {
                    inferred.push(Field {
                        name: name.clone(),
                        ty: self.infer_decl_type(field_value)?,
                        readonly: false,
                        optional: false,
                        decorators: Vec::new(),
                        span: Span::DUMMY,
                    });
                }
                self.infer_exact_interface_type(&inferred)
            }
            _ => self.expr_type_hint(value),
        }
    }

    pub(super) fn infer_exact_interface_type(&self, actual_fields: &[Field]) -> Option<Type> {
        let mut matches = self
            .interfaces
            .iter()
            .filter(|(_, fields)| exact_codegen_interface_match(fields, actual_fields))
            .map(|(name, _)| name.clone())
            .collect::<Vec<_>>();
        matches.sort();
        (matches.len() == 1).then(|| Type::Named(matches.remove(0)))
    }
}
