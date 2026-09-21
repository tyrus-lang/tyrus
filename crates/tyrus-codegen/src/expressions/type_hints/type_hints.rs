use super::*;

#[path = "fn_call_hints/fn_call_hints.rs"]
mod fn_call_hints;
#[path = "method_call_hints/method_call_hints.rs"]
mod method_call_hints;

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
            ExprKind::FnCall { .. } => self.declared_fn_call_type_hint(expr),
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
            ExprKind::MethodCall { .. } | ExprKind::OptionalMethodCall { .. } => {
                self.declared_method_call_type_hint(expr)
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
