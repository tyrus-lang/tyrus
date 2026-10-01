use super::*;

#[path = "container_receivers/container_receivers.rs"]
mod container_receivers;
#[path = "native_receivers/native_receivers.rs"]
mod native_receivers;
#[path = "text_receivers/text_receivers.rs"]
mod text_receivers;
pub(super) struct MethodReceiver<'a> {
    pub(super) ty: &'a ValueType,
    pub(super) optional: bool,
}

#[path = "algorithm_constructors/algorithm_constructors.rs"]
mod algorithm_constructors;
impl TypeChecker {
    pub(super) fn callee_has_native_signature(&self, callee: &str) -> bool {
        self.lookup(callee)
            .is_some_and(|symbol| matches!(symbol.kind, SymbolKind::Import))
            && !self
                .import_targets
                .get(callee)
                .is_some_and(|target| target.starts_with("__tyrus_module_"))
    }

    pub(super) fn require_unknown_representable_argument(
        &mut self,
        expected: &Type,
        actual: &ValueType,
        arg: &Expr,
        label: &str,
    ) {
        let Some(found) = self.unknown_unrepresentable_value(expected, actual) else {
            return;
        };
        self.error_on_expr(
            "E0794",
            format!("cannot store a value of type `{found}` in `unknown`"),
            arg,
        );
        if let Some(last) = self.diagnostics.last_mut() {
            last.help = vec![
                format!(
                    "`unknown` holds only `string`, `boolean`, `char`, numeric and `decimal` values, and `{found}` is none of them"
                ),
                format!(
                    "pass a scalar value as {label}, or give that parameter a type that describes the value"
                ),
            ];
        }
    }

    #[allow(clippy::too_many_lines)]
    pub(super) fn check_call(
        &mut self,
        callee: &str,
        type_args: &[Type],
        args: &[Expr],
        span: Span,
    ) -> ValueType {
        let callee_short = crate::module_loader::namespace_member_display(callee)
            .and_then(|display| {
                display
                    .rsplit_once('.')
                    .map(|(_, member)| member.to_owned())
            })
            .unwrap_or_else(|| callee.to_owned());
        self.check_call_effects(callee, args, span);
        self.check_file_encoding_argument(callee, args);
        if type_args.is_empty() && !self.has_symbol(callee) {
            if let Some(result) = self.check_conversion_builtin(callee, args) {
                return result;
            }
            if let Some(result) = self.check_float_predicate_builtin(callee, args) {
                return result;
            }
            if let Some(result) = self.check_assert_builtin(callee, args) {
                return result;
            }
            if let Some(result) = self.check_print_builtin(callee, args) {
                return result;
            }
        }
        let callee_ty = match self.read_symbol(callee) {
            ValueType::Known(Type::Throws { function, .. }) => ValueType::Known(*function),
            other => other,
        };
        if let ValueType::Known(Type::GenericFunction {
            type_params,
            params,
            ret,
        }) = callee_ty.clone()
        {
            if !type_args.is_empty() && type_args.len() != type_params.len() {
                self.error(
                    "E0107",
                    format!(
                        "function `{callee}` expects {} type argument(s), but {} were provided",
                        type_params.len(),
                        type_args.len()
                    ),
                    Some(callee),
                );
            }
            if matches!(
                self.import_targets.get(callee).map(String::as_str),
                Some(crate::memory::SIZE_OF_TARGET | crate::memory::ALIGN_OF_TARGET)
            ) {
                if let Some(ty) = type_args.first() {
                    if !crate::memory::has_stable_layout(ty) {
                        self.error(
                            "E3244",
                            format!(
                                "`{callee_short}` requires a primitive type with stable layout, found `{ty}`"
                            ),
                            Some(callee),
                        );
                    }
                }
            }
            if is_spawn_shaped(&type_params, &params, &ret) {
                if let Some(task) = args.first() {
                    if let ExprKind::ArrowFn {
                        is_async: false, ..
                    } = task.kind()
                    {
                        // Checked without the raw generic parameter type: it
                        // still contains the unsubstituted `Type::Generic("T")`
                        // placeholder at this point (substitution happens
                        // further down, after this early return), and letting
                        // that leak into `check_expr_with_expected` produces
                        // confusing cascading errors ("cannot find type `T`")
                        // instead of just this one clear diagnostic.
                        self.check_expr_with_expected(task, None);
                        self.error_at_with_help(
                            "E3030",
                            "the task passed to `spawn` must be an `async` function".to_string(),
                            task.span,
                            vec![
                                "mark the function `async`, e.g. `async () => { ... }`".to_string(),
                            ],
                        );
                        return ValueType::Error;
                    }
                }
            }
            let actuals = args
                .iter()
                .enumerate()
                .map(|(index, arg)| {
                    if matches!(arg.kind(), ExprKind::ArrowFn { .. }) {
                        self.check_expr_with_expected(arg, params.get(index))
                    } else {
                        self.check_expr(arg)
                    }
                })
                .collect::<Vec<_>>();
            let is_simd_call = matches!(
                self.import_targets.get(callee).map(String::as_str),
                Some(
                    crate::simd::ADD_TARGET
                        | crate::simd::SUB_TARGET
                        | crate::simd::MUL_TARGET
                        | crate::simd::DIV_TARGET
                )
            );
            let mut substitutions = HashMap::default();
            for (parameter, explicit) in type_params.iter().zip(type_args) {
                substitutions.insert(parameter.name.clone(), explicit.clone());
            }
            for (expected, actual) in params.iter().zip(&actuals) {
                infer_generic_types(expected, actual, &mut substitutions);
            }
            let is_db_query = self
                .import_targets
                .get(callee)
                .is_some_and(|target| target == crate::db::QUERY_TARGET);
            if is_db_query {
                substitutions
                    .entry("T".to_string())
                    .or_insert_with(|| Type::Named("ExecResult".to_string()));
            }
            for parameter in &type_params {
                if !substitutions.contains_key(&parameter.name) {
                    self.error(
                        "E0282",
                        format!(
                            "cannot infer type parameter `{}` for `{callee}`",
                            parameter.name
                        ),
                        Some(callee),
                    );
                }
                if let (Some(constraint), Some(actual)) =
                    (&parameter.constraint, substitutions.get(&parameter.name))
                {
                    if !self.is_assignable(constraint, &ValueType::Known(actual.clone())) {
                        self.error(
                            "E0277",
                            format!("type `{actual}` does not satisfy constraint `{constraint}`"),
                            Some(callee),
                        );
                    }
                }
            }
            if is_simd_call && actuals.len() >= 2 {
                let fixed_lengths = actuals
                    .iter()
                    .take(2)
                    .map(|actual| match actual {
                        ValueType::Known(ty) => match transparent_type(ty) {
                            Type::Tuple(elements) => Some(elements.len()),
                            _ => None,
                        },
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                if let ([Some(left_length), Some(right_length)], Some(argument)) =
                    (fixed_lengths.as_slice(), args.get(1))
                {
                    if left_length != right_length {
                        self.error_at_with_help(
                            "E0308",
                            format!(
                                "argument 2 of `{callee}` has fixed length {right_length}, but argument 1 has fixed length {left_length}"
                            ),
                            argument.span,
                            vec![
                                "use fixed-size arrays with equal lengths, or use dynamic arrays when lengths are only known at runtime".to_string(),
                            ],
                        );
                    }
                }
            }
            for (index, (expected, actual)) in params.iter().zip(&actuals).enumerate() {
                let expected = substitute_generics(expected, &substitutions);
                if !self.is_assignable(&expected, actual) {
                    self.error("E0308", format!("type mismatch for argument {} of `{callee}`: expected `{expected}`, found `{}`", index + 1, actual.display()), Some(callee));
                }
            }
            if let (Some(target), Some(argument), Some(actual)) = (
                self.import_targets.get(callee).cloned(),
                args.first(),
                actuals.first(),
            ) {
                let accepted = match target.as_str() {
                    crate::memory::DROP_TARGET => {
                        matches!(actual, ValueType::Known(ty) if crate::memory::supports_drop(transparent_type(ty)))
                            || matches!(actual, ValueType::Unknown | ValueType::Error)
                    }
                    crate::memory::ZEROIZE_TARGET => {
                        matches!(actual, ValueType::Known(Type::Str))
                            || matches!(
                                actual,
                                ValueType::Known(Type::Array(element))
                                    if matches!(transparent_type(element), Type::U8)
                            )
                            || matches!(actual, ValueType::Unknown | ValueType::Error)
                    }
                    _ => true,
                };
                if !accepted {
                    let expected = if target == crate::memory::DROP_TARGET {
                        "an owned string, array, collection, or native handle"
                    } else {
                        "`string` or `u8[]`"
                    };
                    self.error_at_with_help(
                        "E3243",
                        format!(
                            "`{callee_short}` does not support {}; expected {expected}",
                            actual.display()
                        ),
                        argument.span,
                        vec![format!("pass {expected} to `{callee_short}`")],
                    );
                }
                if matches!(
                    target.as_str(),
                    crate::memory::SWAP_TARGET | crate::memory::REPLACE_TARGET
                ) {
                    if target == crate::memory::SWAP_TARGET
                        && matches!(
                            args,
                            [left, right]
                                if matches!((left.kind(), right.kind()), (ExprKind::Ident(left), ExprKind::Ident(right)) if left == right)
                        )
                    {
                        self.error_at_with_help(
                            "E3247",
                            format!("`{callee_short}` requires two distinct mutable bindings"),
                            args[1].span,
                            vec![format!("pass a different mutable binding as the second argument to `{callee_short}`")],
                        );
                    }
                    let binding_arguments = if target == crate::memory::SWAP_TARGET {
                        args
                    } else {
                        &args[..1]
                    };
                    for binding in binding_arguments {
                        let ExprKind::Ident(name) = binding.kind() else {
                            self.error_at_with_help(
                                "E3245",
                                format!("`{callee_short}` requires a mutable local binding"),
                                binding.span,
                                vec![format!("pass a mutable `let` binding to `{callee_short}`")],
                            );
                            continue;
                        };
                        let supported = self.lookup(name).is_some_and(|symbol| {
                            symbol.kind == SymbolKind::Variable
                                && symbol.mutable
                                && matches!(
                                    &symbol.ty,
                                    ValueType::Known(ty)
                                        if ty.is_copy()
                                            || matches!(transparent_type(ty), Type::Str)
                                )
                        });
                        if !supported {
                            let expected = "a mutable binding of a `Copy` type or `string`";
                            self.error_at_with_help(
                                "E3245",
                                format!("`{callee_short}` requires `{name}` to be {expected}"),
                                binding.span,
                                vec![format!("declare `{name}` with `let` and {expected}")],
                            );
                        }
                    }
                    if target == crate::memory::REPLACE_TARGET
                        && matches!(
                            actuals.first(),
                            Some(ValueType::Known(ty)) if matches!(transparent_type(ty), Type::Str)
                        )
                    {
                        let source = args.get(1);
                        let supported_source = source.is_some_and(|source| match source.kind() {
                            ExprKind::Ident(name) => self.lookup(name).is_some_and(|symbol| {
                                symbol.kind == SymbolKind::Variable
                                    && symbol.mutable
                                    && matches!(&symbol.ty, ValueType::Known(ty) if matches!(transparent_type(ty), Type::Str))
                            }),
                            _ => false,
                        });
                        if !supported_source {
                            let span = source.map(|source| source.span).unwrap_or(span);
                            self.error_at_with_help(
                                "E3246",
                                format!("`{callee_short}` requires its `string` source to be a mutable local binding"),
                                span,
                                vec![format!("pass a mutable `string` binding as the source to `{callee_short}`")],
                            );
                        }
                    }
                }
            }
            self.validate_decorated_call_arguments(callee, args);
            if is_channel_shaped(&type_params, &params, &ret) {
                if let Some(payload) = substitutions.get(&type_params[0].name) {
                    if !is_supported_channel_payload(payload) {
                        self.error(
                            "E3036",
                            format!(
                                "`channel<{payload}>` is not supported yet: channel payloads are limited to `string`, `Copy` scalars, and arrays of `Copy` elements"
                            ),
                            Some(callee),
                        );
                    }
                }
                self.check_positive_capacity(
                    args.first(),
                    "channel",
                    "a capacity of at least 1",
                    "a channel with no room holds nothing: every `send` would wait for a `recv` that has nowhere to take the value from",
                    "pass a capacity of at least 1, or omit the argument to use the default",
                );
            }
            if is_mutex_shaped(&type_params, &params, &ret) {
                if let Some(payload) = substitutions.get(&type_params[0].name) {
                    if !is_supported_mutex_payload(payload) {
                        self.error(
                            "E3037",
                            format!(
                                "`Mutex<{payload}>` is not supported yet: mutex payloads are limited to `string`, `Copy` scalars, and arrays of `Copy` elements"
                            ),
                            Some(callee),
                        );
                    }
                }
            }
            if is_rwlock_shaped(&type_params, &params, &ret) {
                if let Some(payload) = substitutions.get(&type_params[0].name) {
                    if !is_supported_rwlock_payload(payload) {
                        self.error(
                            "E3038",
                            format!(
                                "`RwLock<{payload}>` is not supported yet: RwLock payloads are limited to `string`, `Copy` scalars, and arrays of `Copy` elements"
                            ),
                            Some(callee),
                        );
                    }
                }
            }
            if is_join_handle_array_consuming_shaped(&type_params, &params) {
                if let Some(ExprKind::ArrayLit(elements)) = args.first().map(Expr::kind) {
                    for element in elements {
                        let ExprKind::Ident(name) = element.kind() else {
                            continue;
                        };
                        if self.is_join_handle_consumed(name, element.span) {
                            self.error_at(
                                "E3033",
                                format!(
                                    "`{name}` was already consumed by an earlier `.join()`, `joinAll`, or `race`; a `JoinHandle<T>` can only be consumed once"
                                ),
                                element.span,
                            );
                        } else {
                            self.mark_join_handle_consumed(name, element.span);
                        }
                    }
                }
            }
            if is_db_query {
                return ValueType::Known(self.check_db_query_call(type_args, args, span));
            }
            let return_type = substitute_generics(&ret, &substitutions);
            return ValueType::Known(self.resolve_type_annotation(&return_type));
        }

        let ValueType::Known(Type::Function {
            params: sig_params,
            ret,
        }) = callee_ty
        else {
            for arg in args {
                self.check_expr(arg);
            }
            if !matches!(callee_ty, ValueType::Unknown | ValueType::Error) {
                self.error("E0618", format!("`{callee}` is not callable"), Some(callee));
            }
            return if matches!(callee_ty, ValueType::Unknown) {
                ValueType::Unknown
            } else {
                ValueType::Error
            };
        };

        if matches!(sig_params.as_slice(), [Type::Usize])
            && matches!(ret.as_ref(), Type::Named(name) if name == "Semaphore")
        {
            self.check_positive_capacity(
                args.first(),
                callee,
                "at least 1 permit",
                "a semaphore with no permits can never be acquired, so every `acquire` would wait forever",
                "pass a permit count of at least 1",
            );
        }

        let has_rest = self
            .fn_param_metadata
            .get(callee)
            .and_then(|p| p.last())
            .is_some_and(|p| p.rest);
        let mandatory_count = self
            .fn_param_metadata
            .get(callee)
            .map(|meta| {
                meta.iter()
                    .filter(|p| !p.optional && p.default_value.is_none() && !p.rest)
                    .count()
            })
            .unwrap_or_else(|| {
                sig_params.len().saturating_sub(
                    native_optional_trailing_param_count(callee).max(
                        sig_params
                            .iter()
                            .rev()
                            .take_while(|parameter| matches!(parameter, Type::Optional(_)))
                            .count(),
                    ),
                )
            });

        let max_args = if has_rest {
            usize::MAX
        } else {
            sig_params.len()
        };
        if args.len() < mandatory_count {
            self.error(
                "E0061",
                format!(
                    "function `{callee}` expects at least {mandatory_count} argument(s), but {} were provided",
                    args.len()
                ),
                Some(callee),
            );
        } else if args.len() > max_args {
            self.error(
                "E0061",
                format!(
                    "function `{callee}` expects at most {max_args} argument(s), but {} were provided",
                    args.len()
                ),
                Some(callee),
            );
        }
        let fixed_count = if has_rest {
            sig_params.len().saturating_sub(1)
        } else {
            sig_params.len()
        };
        for (index, arg) in args.iter().enumerate().take(fixed_count) {
            let expected = sig_params.get(index);
            let before = self.diagnostics.len();
            let actual = expected
                .map(|expected| self.check_expr_as(arg, expected))
                .unwrap_or_else(|| self.check_expr(arg));
            let reported_specifically = self.diagnostics.len() > before;
            if let Some(expected) = expected {
                let label = format!("argument {} of `{callee}`", index + 1);
                if !reported_specifically && !self.is_assignable(expected, &actual) {
                    self.error(
                        "E0308",
                        format!(
                            "type mismatch for `{label}`: expected `{expected}`, found `{}`",
                            actual.display()
                        ),
                        expression_subject(arg).or(Some(callee)),
                    );
                }
                let expected = expected.clone();
                self.require_integer_literal_fits(&expected, arg);
                if !self.callee_has_native_signature(callee) {
                    self.require_unknown_representable_argument(&expected, &actual, arg, &label);
                }
            }
        }
        self.validate_decorated_call_arguments(callee, args);
        if has_rest {
            let rest_array_type = sig_params.last().cloned();
            let rest_element = rest_array_type.as_ref().and_then(|ty| match ty {
                Type::Array(element) => Some(element.as_ref().clone()),
                _ => None,
            });
            for (index, arg) in args.iter().enumerate().skip(fixed_count) {
                let label = format!("argument {} of `{callee}`", index + 1);
                if let ExprKind::Spread(inner) = arg.kind() {
                    let actual = self.check_expr(inner);
                    if let Some(expected) = &rest_array_type {
                        if !self.is_assignable(expected, &actual) {
                            self.error(
                                "E0308",
                                format!(
                                    "type mismatch for spread `{label}`: expected `{expected}`, found `{}`",
                                    actual.display()
                                ),
                                expression_subject(inner).or(Some(callee)),
                            );
                        }
                    }
                } else if let Some(rest_element) = &rest_element {
                    let actual = self.check_expr_as(arg, rest_element);
                    if !self.callee_has_native_signature(callee) {
                        self.require_unknown_representable_argument(
                            rest_element,
                            &actual,
                            arg,
                            &label,
                        );
                    }
                    if !self.is_assignable(rest_element, &actual) {
                        self.error(
                            "E0308",
                            format!(
                                "type mismatch for `{label}`: expected `{rest_element}`, found `{}`",
                                actual.display()
                            ),
                            expression_subject(arg).or(Some(callee)),
                        );
                    }
                }
            }
        }
        if let Some(result) =
            self.check_algorithm_constructor_call(callee, &callee_short, type_args, args)
        {
            return result;
        }
        let return_type = self.resolve_type_annotation(&ret);
        ValueType::Known(return_type)
    }

    fn check_db_query_call(&mut self, type_args: &[Type], args: &[Expr], span: Span) -> Type {
        let error = Box::new(Type::Named("DbError".to_string()));
        if self.db_backend == Some(crate::db::DatabaseBackend::Mongodb) {
            self.error_at_with_help(
                "E3306",
                "`db.query` SQL is not supported when `database.backend` is `mongodb`".to_string(),
                args.first().map_or(span, |argument| argument.span),
                vec![
                    "use a relational backend such as `sqlite`, `postgresql`, or `mysql` for `db.query`".to_string(),
                    "use supported MongoDB Model methods such as `findMany`, `insertOne`, or `updateMany`".to_string(),
                ],
            );
            return db_promise(Type::Result {
                success: Box::new(Type::Named("ExecResult".to_string())),
                error,
            });
        }
        let Some(source) = self.source_text.as_deref() else {
            return db_promise(Type::Result {
                success: Box::new(Type::Named("ExecResult".to_string())),
                error,
            });
        };
        let captured = match crate::db::CapturedSqlCall::capture_arguments(
            source,
            &args[..args.len().min(2)],
            span.to_range(),
        ) {
            Ok(captured) => captured,
            Err(capture_error) => {
                self.error_at_with_help(
                    "E3300",
                    capture_error.message,
                    Span::new(capture_error.span.start, capture_error.span.end),
                    vec![
                        "write SQL as a string literal and parameters as an array literal"
                            .to_string(),
                    ],
                );
                return db_promise(Type::Result {
                    success: Box::new(Type::Named("ExecResult".to_string())),
                    error,
                });
            }
        };
        if captured.parameters.len() > crate::db::MAX_BOUND_PARAMETERS {
            let parameter_span = captured
                .parameter_spans
                .get(crate::db::MAX_BOUND_PARAMETERS)
                .cloned()
                .unwrap_or_else(|| span.to_range());
            self.error_at_with_help(
                "E3305",
                format!(
                    "`db.query` accepts at most {} bound parameters",
                    crate::db::MAX_BOUND_PARAMETERS
                ),
                Span::new(parameter_span.start, parameter_span.end),
                vec![
                    "reduce the parameter array to at most 999 values or split the database work into separate calls".to_string(),
                ],
            );
        }
        let parameter_types = captured
            .parameters
            .iter()
            .map(|parameter| {
                self.expression_types_by_span
                    .get(&parameter.span)
                    .cloned()
                    .unwrap_or(Type::Unknown)
            })
            .collect::<Vec<_>>();
        let first_keyword = crate::db::tokenize_sql(&captured.sql)
            .ok()
            .and_then(|tokens| tokens.first().map(|token| token.text.to_ascii_uppercase()));
        if first_keyword.as_deref() == Some("SELECT") {
            if self.validate_db_schema {
                self.check_db_select_call("db.query", type_args, &args[..args.len().min(2)], span);
            }
            let row_type = type_args.first().cloned().unwrap_or(Type::Unknown);
            return db_promise(Type::Result {
                success: Box::new(Type::Array(Box::new(row_type))),
                error,
            });
        }
        if !type_args.is_empty() {
            self.error_at_with_help(
                "E3303",
                "`db.query` mutation statements do not take a result interface type".to_string(),
                Span::new(span.start, span.end),
                vec![
                    "omit the type argument for `INSERT`, `UPDATE`, and `DELETE` statements"
                        .to_string(),
                ],
            );
        }
        if !self.validate_db_schema {
            return db_promise(Type::Result {
                success: Box::new(Type::Named("ExecResult".to_string())),
                error,
            });
        }
        if let Some(schema) = self.db_schema.as_ref() {
            let captured = captured.clone();
            if let Err(validation_error) =
                captured.validate_exec_at_source(schema, &parameter_types)
            {
                self.error_at_with_help(
                    "E3302",
                    validation_error.message,
                    Span::new(validation_error.span.start, validation_error.span.end),
                    vec![
                        "correct the SQL or regenerate the snapshot with `tyrus db introspect`"
                            .to_string(),
                    ],
                );
            }
        } else {
            let detail = self
                .db_schema_error
                .as_deref()
                .unwrap_or("database schema snapshot is unavailable");
            self.error_at_with_help(
                "E3301",
                format!("cannot validate `db.query`: {detail}"),
                args.first()
                    .map_or(Span::new(span.start, span.start), |arg| arg.span),
                vec![
                    "configure `database` in tyrus.json and run `tyrus db introspect`".to_string(),
                ],
            );
        }
        db_promise(Type::Result {
            success: Box::new(Type::Named("ExecResult".to_string())),
            error,
        })
    }

    fn check_db_find_many_call(&mut self, type_args: &[Type], args: &[Expr], span: Span) -> Type {
        self.check_db_model_find_call(type_args, args, span, false, false)
    }

    fn check_db_find_one_call(&mut self, type_args: &[Type], args: &[Expr], span: Span) -> Type {
        self.check_db_model_find_call(type_args, args, span, true, false)
    }

    fn check_db_count_call(&mut self, type_args: &[Type], args: &[Expr], span: Span) -> Type {
        self.check_db_model_find_call(type_args, args, span, false, true)
    }

    fn check_db_model_find_call(
        &mut self,
        type_args: &[Type],
        args: &[Expr],
        span: Span,
        single: bool,
        count: bool,
    ) -> Type {
        let error_type = Type::Named("DbError".to_string());
        let row_type = type_args.first().cloned().unwrap_or(Type::Unknown);
        let pagination = !single && !count && self.check_db_find_many_pagination(args);
        let mut result = db_promise(Type::Result {
            success: Box::new(if count {
                Type::U64
            } else if single {
                Type::Optional(Box::new(row_type.clone()))
            } else if pagination {
                db_page_type(&row_type)
            } else {
                Type::Array(Box::new(row_type.clone()))
            }),
            error: Box::new(error_type.clone()),
        });
        let method_name = if count {
            "count"
        } else if single {
            "findOne"
        } else {
            "findMany"
        };
        let Some(Type::Named(model_name)) = type_args.first() else {
            self.error_at_with_help(
                "E3304",
                format!("`Model.{method_name}` requires an imported model interface"),
                Span::new(span.start, span.start),
                vec![format!(
                    "import the model and call `User.{method_name}(filter)`"
                )],
            );
            return result;
        };
        let valid_arity = (1..=2).contains(&args.len());
        if !valid_arity {
            self.error_at_with_help(
                "E3304",
                format!(
                    "`Model.{method_name}` received an invalid number of arguments: {}",
                    args.len()
                ),
                Span::new(span.start, span.end),
                vec![if method_name == "findMany" {
                    "pass a filter and optional pagination options".to_string()
                } else {
                    "pass one object literal containing the model filter".to_string()
                }],
            );
            return result;
        }
        if method_name == "findMany"
            && let Some((_, options)) = args.get(1).and_then(|options| match options.kind() {
                ExprKind::ObjectLit(properties) => {
                    properties.iter().find(|(name, _)| name == "transaction")
                }
                _ => None,
            })
        {
            self.check_db_transaction_handle(options);
            if self.db_backend == Some(crate::db::DatabaseBackend::Mongodb) {
                self.error_at_with_help(
                    "E3304",
                    "MongoDB Model operations do not support transaction handles yet".to_string(),
                    options.span,
                    vec!["remove the `transaction` option when using MongoDB".to_string()],
                );
            }
        }
        if pagination && args.get(1).is_some_and(object_has_transaction_option) {
            let options = &args[1];
            self.error_at_with_help(
                "E3304",
                "paginated `findMany` manages its own consistent read transaction".to_string(),
                options.span,
                vec!["omit `transaction` when using pagination".to_string()],
            );
        }
        let Some(model) = self.db_models.get(model_name).cloned() else {
            self.error_at_with_help(
                "E3304",
                format!("type `{model_name}` is not a database model"),
                args[0].span,
                vec!["declare the interface with `@model(\"table_name\")`".to_string()],
            );
            return result;
        };
        if method_name != "findMany"
            && let Some(options) = args.get(1)
        {
            self.check_db_transaction_options(options);
            if self.db_backend == Some(crate::db::DatabaseBackend::Mongodb)
                && object_has_transaction_option(options)
            {
                self.error_at_with_help(
                    "E3304",
                    "MongoDB Model operations do not support transaction handles yet".to_string(),
                    options.span,
                    vec!["remove the `transaction` option when using MongoDB".to_string()],
                );
            }
        }
        if !self.check_mongo_model_capabilities(model_name, &model) {
            return result;
        }
        let Some(fields) = self.interfaces.get(model_name).cloned() else {
            return result;
        };
        let mut includes = Vec::new();
        let mut includes_collection_relation = false;
        if !single && !count && args.len() == 2 {
            if let ExprKind::ObjectLit(options) = args[1].kind() {
                if let Some((_, value)) = options.iter().find(|(name, _)| name == "include") {
                    if let ExprKind::ArrayLit(items) = value.kind() {
                        let mut included_names = std::collections::HashSet::new();
                        for item in items {
                            let parsed = match item.kind() {
                                ExprKind::StrLit(name) => Some((name.clone(), None)),
                                ExprKind::ObjectLit(properties) if properties.len() == 1 => {
                                    let (name, projection) = &properties[0];
                                    match projection.kind() {
                                        ExprKind::ArrayLit(selected) if !selected.is_empty() => {
                                            let mut names = Vec::new();
                                            let mut valid = true;
                                            for field in selected {
                                                if let ExprKind::StrLit(field_name) = field.kind() {
                                                    names.push(field_name.clone());
                                                } else {
                                                    valid = false;
                                                    self.error_at_with_help(
                                                        "E3304",
                                                        "relationship projection fields must be string literals".to_string(),
                                                        field.span,
                                                        vec!["use an array such as `{ team: [\"id\", \"name\"] }`".to_string()],
                                                    );
                                                }
                                            }
                                            valid.then_some((name.clone(), Some(names)))
                                        }
                                        ExprKind::ArrayLit(_) => {
                                            self.error_at_with_help(
                                                "E3304",
                                                "relationship projections must select at least one field".to_string(),
                                                projection.span,
                                                vec!["select one or more scalar fields from the related Model".to_string()],
                                            );
                                            None
                                        }
                                        _ => {
                                            self.error_at_with_help(
                                                "E3304",
                                                "relationship projection must be an array of field names".to_string(),
                                                projection.span,
                                                vec!["use `{ team: [\"id\", \"name\"] }` inside `include`".to_string()],
                                            );
                                            None
                                        }
                                    }
                                }
                                _ => None,
                            };
                            let Some((name, projection)) = parsed else {
                                self.error_at_with_help(
                                    "E3304",
                                    "each `findMany` include must be a relationship name or a single-field projection object".to_string(),
                                    item.span,
                                    vec!["use `\"team\"` or `{ team: [\"id\", \"name\"] }` in `include`".to_string()],
                                );
                                continue;
                            };
                            if !included_names.insert(name.clone()) {
                                self.error_at_with_help(
                                    "E3304",
                                    format!("relationship `{name}` is included more than once"),
                                    item.span,
                                    vec!["include each relationship only once".to_string()],
                                );
                                continue;
                            }
                            if let Some(relation) = model
                                .relations
                                .iter()
                                .find(|relation| relation.field == name)
                            {
                                if self.db_backend.as_ref().is_some_and(|backend| {
                                    *backend != crate::db::DatabaseBackend::Sqlite
                                }) {
                                    self.error_at_with_help(
                                        "E3307",
                                        format!("relation include `{name}` is not supported by the configured database backend"),
                                        item.span,
                                        vec![
                                            "remove this relation from `include` or configure SQLite, which supports relation includes".to_string(),
                                            "use explicitly supported scalar Model queries until this backend gains relation include support".to_string(),
                                        ],
                                    );
                                }
                                includes_collection_relation |= matches!(
                                    relation.kind,
                                    crate::ast::DbModelRelationKind::HasMany
                                        | crate::ast::DbModelRelationKind::ManyToMany
                                );
                                if let Some(selected) = &projection {
                                    let target_fields = self
                                        .interfaces
                                        .get(&relation.target_model)
                                        .map(|fields| {
                                            fields
                                                .iter()
                                                .map(|field| field.name.clone())
                                                .collect::<std::collections::HashSet<_>>()
                                        })
                                        .unwrap_or_default();
                                    let target_relations = self
                                        .db_models
                                        .get(&relation.target_model)
                                        .map(|target| {
                                            target
                                                .relations
                                                .iter()
                                                .map(|nested| nested.field.clone())
                                                .collect::<std::collections::HashSet<_>>()
                                        })
                                        .unwrap_or_default();
                                    let mut seen_fields = std::collections::HashSet::new();
                                    for selected_name in selected {
                                        if !seen_fields.insert(selected_name) {
                                            self.error_at_with_help(
                                                "E3304",
                                                format!("field `{selected_name}` is projected more than once"),
                                                item.span,
                                                vec!["list each projected related field once".to_string()],
                                            );
                                            continue;
                                        }
                                        if target_relations.contains(selected_name) {
                                            self.error_at_with_help(
                                                "E3304",
                                                format!("nested relationship `{selected_name}` cannot be projected at this depth"),
                                                item.span,
                                                vec!["include relationships only one level deep and select scalar fields".to_string()],
                                            );
                                        } else if !target_fields.contains(selected_name) {
                                            self.error_at_with_help(
                                                "E3304",
                                                format!("field `{selected_name}` does not exist on related Model `{}`", relation.target_model),
                                                item.span,
                                                vec!["select declared scalar fields from the related Model".to_string()],
                                            );
                                        }
                                    }
                                }
                                includes.push(crate::db::DbRelationInclude {
                                    field: name.clone(),
                                    projection,
                                });
                            } else {
                                self.error_at_with_help(
                                    "E3304",
                                    format!("`{name}` is not a relationship field on Model `{model_name}`"),
                                    item.span,
                                    vec!["declare the relationship on the model or remove it from `include`".to_string()],
                                );
                            }
                        }
                    } else {
                        self.error_at_with_help(
                            "E3304",
                            "`findMany` `include` must be an array of relationship names or projections"
                                .to_string(),
                            value.span,
                            vec!["pass an array such as `{ include: [\"team\"] }` or `{ include: [{ team: [\"id\"] }] }`".to_string()],
                        );
                    }
                }
                let relation_limit = options.iter().find(|(name, _)| name == "relationLimit");
                if let Some((_, value)) = relation_limit {
                    let limit = match value.kind() {
                        ExprKind::UIntLit(limit) => u64::try_from(*limit).ok(),
                        ExprKind::IntLit(limit) => u64::try_from(*limit).ok(),
                        _ => None,
                    };
                    if !limit
                        .is_some_and(|limit| (1..=crate::db::MAX_RELATION_ROWS).contains(&limit))
                    {
                        self.error_at_with_help(
                            "E3304",
                            format!(
                                "`relationLimit` must be a literal integer between 1 and {}",
                                crate::db::MAX_RELATION_ROWS
                            ),
                            value.span,
                            vec![format!(
                                "set `relationLimit` to a literal from 1 through {}",
                                crate::db::MAX_RELATION_ROWS
                            )],
                        );
                    }
                    if !includes_collection_relation {
                        self.error_at_with_help(
                            "E3304",
                            "`relationLimit` requires an included `hasMany` or `manyToMany` relationship".to_string(),
                            value.span,
                            vec!["include a to-many relation or remove `relationLimit`".to_string()],
                        );
                    }
                } else if includes_collection_relation {
                    self.error_at_with_help(
                        "E3304",
                        "including a `hasMany` or `manyToMany` relationship requires `relationLimit`".to_string(),
                        options.iter().find(|(name, _)| name == "include").map_or(args[1].span, |(_, value)| value.span),
                        vec![format!("pass `{{relationLimit: 100}}` with a literal limit from 1 through {}", crate::db::MAX_RELATION_ROWS)],
                    );
                }
            }
        }
        let row_type = if includes.iter().any(|include| include.projection.is_some()) {
            match crate::db::project_model_result_type(
                model_name,
                &self.db_models,
                &self.interfaces,
                &includes,
            ) {
                Ok(projected) => projected,
                Err(message) => {
                    self.error_at_with_help(
                        "E3304",
                        message,
                        args.get(1).map_or(args[0].span, |options| options.span),
                        vec!["check the related Model projection fields".to_string()],
                    );
                    Type::Named(model_name.clone())
                }
            }
        } else if self
            .db_backend
            .as_ref()
            .is_some_and(|backend| *backend == crate::db::DatabaseBackend::Mongodb)
        {
            crate::db::mongo_model_result_type(&fields)
        } else {
            Type::Named(model_name.clone())
        };
        result = db_promise(Type::Result {
            success: Box::new(if count {
                Type::U64
            } else if single {
                Type::Optional(Box::new(row_type.clone()))
            } else if pagination {
                db_page_type(&row_type)
            } else {
                Type::Array(Box::new(row_type))
            }),
            error: Box::new(error_type.clone()),
        });
        let mongo_backend = self.db_backend == Some(crate::db::DatabaseBackend::Mongodb);
        let mongo_parameter_fields = if mongo_backend {
            crate::db::mongo_model_read(
                &model,
                &args[0],
                if count {
                    crate::db::MongoReadKind::Count
                } else if single {
                    crate::db::MongoReadKind::FindOne
                } else {
                    crate::db::MongoReadKind::FindMany
                },
                &self.interfaces,
            )
            .map(|query| query.parameter_fields)
            .unwrap_or_default()
        } else {
            Vec::new()
        };
        let query = match if mongo_backend {
            crate::db::mongo_model_read(
                &model,
                &args[0],
                if count {
                    crate::db::MongoReadKind::Count
                } else if single {
                    crate::db::MongoReadKind::FindOne
                } else {
                    crate::db::MongoReadKind::FindMany
                },
                &self.interfaces,
            )
            .map(|query| crate::db::OrmSelect {
                sql: String::new(),
                parameters: query.parameters,
            })
        } else if count {
            crate::db::find_many_query(&model, &args[0])
        } else if single {
            crate::db::find_one_query(&model, &args[0])
        } else if pagination {
            crate::db::find_many_page_query(&model, &args[0])
        } else {
            crate::db::find_many_query(&model, &args[0])
        } {
            Ok(query) => query,
            Err(message) => {
                self.error_at_with_help(
                    "E3304",
                    message,
                    args[0].span,
                    vec!["use model field names and supported comparison operators".to_string()],
                );
                return result;
            }
        };
        let mut parameter_types = Vec::with_capacity(query.parameters.len());
        for parameter in &query.parameters {
            let known = self.expression_types_by_span.get(&parameter.span).cloned();
            let parameter_type = match known {
                Some(ty) if ty != Type::Unknown => ty,
                _ => {
                    let inferred = self.check_expr(parameter);
                    value_type_to_type(&inferred).unwrap_or(Type::Unknown)
                }
            };
            parameter_types.push(parameter_type);
        }
        if mongo_backend {
            for (parameter, field_name) in query.parameters.iter().zip(&mongo_parameter_fields) {
                let expected = if field_name == "_id" {
                    Some(Type::Str)
                } else {
                    fields
                        .iter()
                        .find(|field| field.name == *field_name)
                        .map(|field| field.ty.clone())
                };
                let Some(expected) = expected else {
                    continue;
                };
                let actual = self
                    .expression_types_by_span
                    .get(&parameter.span)
                    .cloned()
                    .filter(|ty| *ty != Type::Unknown)
                    .unwrap_or_else(|| {
                        value_type_to_type(&self.check_expr(parameter)).unwrap_or(Type::Unknown)
                    });
                if actual != Type::Unknown
                    && !self.is_assignable(&expected, &ValueType::Known(actual.clone()))
                {
                    self.error_at_with_help(
                        "E3304",
                        format!("MongoDB filter for `{field_name}` expects `{expected}`, found `{actual}`"),
                        parameter.span,
                        vec![format!("pass a value compatible with `{expected}` for `{field_name}`")],
                    );
                }
            }
        }
        if mongo_backend || !self.validate_db_schema {
            return result;
        }
        let Some(schema) = self.db_schema.as_ref() else {
            let detail = self
                .db_schema_error
                .as_deref()
                .unwrap_or("database schema snapshot is unavailable");
            self.error_at_with_help(
                "E3301",
                format!("cannot validate `Model.{method_name}`: {detail}"),
                args[0].span,
                vec![
                    "configure `database` in tyrus.json and run `tyrus db introspect`".to_string(),
                ],
            );
            return result;
        };
        let parsed = match crate::db::parse_select_sql(&query.sql) {
            Ok(parsed) => parsed,
            Err(error) => {
                self.error_at_with_help(
                    "E3304",
                    error.message,
                    args[0].span,
                    vec!["use a supported field comparison in the filter".to_string()],
                );
                return result;
            }
        };
        let scalar_fields = fields
            .iter()
            .filter(|field| {
                !model
                    .relations
                    .iter()
                    .any(|relation| relation.field == field.name)
            })
            .cloned()
            .collect::<Vec<_>>();
        let field_columns = model
            .fields
            .iter()
            .map(|field| (field.field.clone(), field.column.clone()))
            .collect::<crate::collections::HashMap<_, _>>();
        if let Err(error) = crate::db::validate_select_against_snapshot_with_mappings(
            schema,
            &parsed,
            &scalar_fields,
            &parameter_types,
            &field_columns,
        ) {
            let source_span = parsed
                .parameter_spans
                .iter()
                .position(|parameter_span| *parameter_span == error.span)
                .and_then(|index| query.parameters.get(index))
                .map_or(args[0].span, |parameter| parameter.span);
            self.error_at_with_help(
                "E3302",
                error.message,
                source_span,
                vec!["correct the filter value types or refresh the schema snapshot".to_string()],
            );
        }
        result
    }

    fn check_db_find_many_pagination(&mut self, args: &[Expr]) -> bool {
        if args.len() < 2 {
            return false;
        }
        let ExprKind::ObjectLit(options) = args[1].kind() else {
            self.error_at_with_help(
                "E3304",
                "`findMany` pagination options must be an object literal".to_string(),
                args[1].span,
                vec!["pass `{ paginate: true, pageSize: 25 }` as the second argument".to_string()],
            );
            return false;
        };
        let allowed = [
            "paginate",
            "pageSize",
            "page",
            "cursor",
            "after",
            "include",
            "relationLimit",
            "transaction",
        ];
        for (name, value) in options {
            if !allowed.contains(&name.as_str()) {
                self.error_at_with_help(
                    "E3304",
                    format!("unknown `findMany` pagination option `{name}`"),
                    value.span,
                    vec!["use `paginate`, `pageSize`, `page`, `cursor`, or `after`".to_string()],
                );
            }
        }
        let paginate = options.iter().find(|(name, _)| name == "paginate");
        let Some((_, paginate_value)) = paginate else {
            if options.iter().any(|(name, _)| name == "transaction") {
                return false;
            }
            if options.iter().any(|(name, _)| name == "include")
                && options.iter().all(|(name, _)| {
                    matches!(name.as_str(), "include" | "relationLimit" | "transaction")
                })
            {
                return false;
            }
            self.error_at_with_help(
                "E3304",
                "pagination options require `paginate: true`".to_string(),
                args[1].span,
                vec!["set `paginate: true` to enable pagination".to_string()],
            );
            return false;
        };
        if !matches!(paginate_value.kind(), ExprKind::BoolLit(true)) {
            self.error_at_with_help(
                "E3304",
                "`findMany` pagination requires the literal `paginate: true`".to_string(),
                paginate_value.span,
                vec!["set `paginate: true` or omit the options argument".to_string()],
            );
            return false;
        }
        let cursor_mode = options
            .iter()
            .find(|(name, _)| name == "cursor")
            .is_some_and(|(_, value)| matches!(value.kind(), ExprKind::BoolLit(true)));
        if let Some((_, cursor)) = options.iter().find(|(name, _)| name == "cursor") {
            if !matches!(
                cursor.kind(),
                ExprKind::BoolLit(true) | ExprKind::BoolLit(false)
            ) {
                self.error_at_with_help(
                    "E3304",
                    "`cursor` must be the literal `true` when cursor pagination is selected"
                        .to_string(),
                    cursor.span,
                    vec!["use `cursor: true` or omit `cursor` for numbered pagination".to_string()],
                );
            }
        }
        if options.iter().all(|(name, _)| name != "pageSize") {
            self.error_at_with_help(
                "E3304",
                "numbered pagination requires `pageSize`".to_string(),
                args[1].span,
                vec!["set a positive integer `pageSize`".to_string()],
            );
            return false;
        };
        for name in if cursor_mode {
            ["pageSize", "after"]
        } else {
            ["pageSize", "page"]
        } {
            if let Some((_, value)) = options.iter().find(|(field, _)| field == name) {
                let actual = self.check_expr(value);
                let valid = if name == "after" {
                    matches!(
                        actual,
                        ValueType::Known(Type::Str) | ValueType::Unknown | ValueType::Error
                    )
                } else {
                    is_integer_value(&actual)
                };
                if !valid {
                    self.error_at_with_help(
                        "E3304",
                        if name == "after" {
                            "pagination option `after` must be a string cursor".to_string()
                        } else {
                            format!("pagination option `{name}` must be an integer")
                        },
                        value.span,
                        vec![if name == "after" {
                            "pass a `nextCursor` string returned by a previous cursor page"
                                .to_string()
                        } else {
                            format!("pass a positive integer for `{name}`")
                        }],
                    );
                }
            }
        }
        if cursor_mode && options.iter().any(|(name, _)| name == "page") {
            let page = options.iter().find(|(name, _)| name == "page").unwrap();
            self.error_at_with_help(
                "E3304",
                "`page` cannot be combined with cursor pagination".to_string(),
                page.1.span,
                vec!["remove `page` when `cursor: true` is set".to_string()],
            );
        }
        if !cursor_mode {
            if let Some((_, after)) = options.iter().find(|(name, _)| name == "after") {
                self.error_at_with_help(
                    "E3304",
                    "`after` is only valid with cursor pagination".to_string(),
                    after.span,
                    vec!["set `cursor: true` or remove `after`".to_string()],
                );
            }
        }
        true
    }

    fn check_db_transaction_options(&mut self, options: &Expr) {
        let ExprKind::ObjectLit(properties) = options.kind() else {
            self.error_at_with_help(
                "E3304",
                "database transaction options must be an object literal".to_string(),
                options.span,
                vec!["pass `{ transaction }` as the options object".to_string()],
            );
            return;
        };
        for (name, value) in properties {
            if name != "transaction" {
                self.error_at_with_help(
                    "E3304",
                    format!("unknown database transaction option `{name}`"),
                    value.span,
                    vec!["use only the `transaction` option".to_string()],
                );
            } else {
                self.check_db_transaction_handle(value);
            }
        }
    }

    fn check_db_transaction_handle(&mut self, value: &Expr) {
        let actual = self.check_expr(value);
        let expected = Type::U64;
        if !self.is_assignable(&expected, &actual) {
            self.error_at_with_help(
                "E3304",
                format!(
                    "database transaction option expects `{expected}`, found `{}`",
                    actual.display()
                ),
                value.span,
                vec!["pass the handle returned by `db.beginTransaction()`".to_string()],
            );
        }
    }

    fn check_db_model_mutation_call(
        &mut self,
        method: &str,
        model_name: &str,
        args: &[Expr],
        span: Span,
    ) -> Type {
        let result = db_promise(Type::Result {
            success: Box::new(Type::Named("ExecResult".to_string())),
            error: Box::new(Type::Named("DbError".to_string())),
        });
        let Some(model) = self.db_models.get(model_name).cloned() else {
            self.error_at_with_help(
                "E3304",
                format!("type `{model_name}` is not a database model"),
                span,
                vec!["declare the interface with `@model(\"table_name\")`".to_string()],
            );
            return result;
        };
        let required_arguments = if matches!(
            method,
            "insertOne" | "insertMany" | "deleteOne" | "deleteMany"
        ) {
            1
        } else {
            2
        };
        if args.len() != required_arguments && args.len() != required_arguments + 1 {
            self.error_at_with_help(
                "E3304",
                format!(
                    "`Model.{method}` received an invalid number of arguments: {}",
                    args.len()
                ),
                Span::new(span.start, span.end),
                vec![format!(
                    "pass the required arguments and optional `{{ transaction }}` options"
                )],
            );
            return result;
        }
        if let Some(options) = args.get(required_arguments) {
            self.check_db_transaction_options(options);
        }
        let mongo_backend = self.db_backend == Some(crate::db::DatabaseBackend::Mongodb);
        if mongo_backend
            && args
                .get(required_arguments)
                .is_some_and(object_has_transaction_option)
        {
            let options = &args[required_arguments];
            self.error_at_with_help(
                "E3304",
                "MongoDB Model operations do not support transaction handles yet".to_string(),
                options.span,
                vec!["remove the `transaction` option when using MongoDB".to_string()],
            );
        }
        if !self.check_mongo_model_capabilities(model_name, &model) {
            return result;
        }
        let mut mongo_parameter_fields = Vec::new();
        let query = match if mongo_backend {
            crate::db::mongo_model_mutation(
                method,
                &model,
                &args[..required_arguments],
                &self.interfaces,
            )
            .map(|query| {
                mongo_parameter_fields = query.parameter_fields;
                crate::db::OrmSelect {
                    sql: String::new(),
                    parameters: query.parameters,
                }
            })
        } else {
            crate::db::mutation_query(method, &model, &args[..required_arguments])
        } {
            Ok(parameters) => parameters,
            Err(message) => {
                self.error_at_with_help(
                    "E3304",
                    message,
                    args.first().map_or(span, |arg| arg.span),
                    vec![
                        "use model fields and a non-empty filter for every update or delete"
                            .to_string(),
                    ],
                );
                return result;
            }
        };
        let parameter_types = query
            .parameters
            .iter()
            .map(|parameter| {
                self.expression_types_by_span
                    .get(&parameter.span)
                    .cloned()
                    .filter(|ty| *ty != Type::Unknown)
                    .or_else(|| value_type_to_type(&self.check_expr(parameter)))
                    .unwrap_or(Type::Unknown)
            })
            .collect::<Vec<_>>();
        if mongo_backend {
            for (parameter, field_name) in query.parameters.iter().zip(&mongo_parameter_fields) {
                let expected = if field_name == "_id" {
                    Some(Type::Str)
                } else {
                    model
                        .fields
                        .iter()
                        .find(|field| field.field == *field_name)
                        .and_then(|_| self.interfaces.get(model_name))
                        .and_then(|fields| fields.iter().find(|field| field.name == *field_name))
                        .map(|field| field.ty.clone())
                };
                let Some(expected) = expected else {
                    continue;
                };
                let actual = self
                    .expression_types_by_span
                    .get(&parameter.span)
                    .cloned()
                    .filter(|ty| *ty != Type::Unknown)
                    .unwrap_or_else(|| {
                        value_type_to_type(&self.check_expr(parameter)).unwrap_or(Type::Unknown)
                    });
                if actual != Type::Unknown
                    && !self.is_assignable(&expected, &ValueType::Known(actual.clone()))
                {
                    self.error_at_with_help(
                        "E3304",
                        format!("MongoDB value for `{field_name}` expects `{expected}`, found `{actual}`"),
                        parameter.span,
                        vec![format!("pass a value compatible with `{expected}` for `{field_name}`")],
                    );
                }
            }
            return result;
        }
        if !self.validate_db_schema {
            return result;
        }
        let Some(schema) = self.db_schema.clone() else {
            let detail = self
                .db_schema_error
                .as_deref()
                .unwrap_or("database schema snapshot is unavailable");
            self.error_at_with_help(
                "E3301",
                format!("cannot validate `Model.{method}`: {detail}"),
                span,
                vec![
                    "configure `database` in tyrus.json and run `tyrus db introspect`".to_string(),
                ],
            );
            return result;
        };
        if method == "insertOne" || method == "insertMany" {
            let rows = match args.first().map(Expr::kind) {
                Some(ExprKind::ObjectLit(fields)) if method == "insertOne" => {
                    vec![fields.as_slice()]
                }
                Some(ExprKind::ArrayLit(rows)) if method == "insertMany" => rows
                    .iter()
                    .filter_map(|row| match row.kind() {
                        ExprKind::ObjectLit(fields) => Some(fields.as_slice()),
                        _ => None,
                    })
                    .collect(),
                _ => Vec::new(),
            };
            if let Some(table) = schema.tables.iter().find(|table| table.name == model.table) {
                for fields in rows {
                    for metadata in &model.fields {
                        if fields.iter().any(|(name, _)| name == &metadata.field) {
                            continue;
                        }
                        let Some(column) = table
                            .columns
                            .iter()
                            .find(|column| column.name == metadata.column)
                        else {
                            continue;
                        };
                        let generated_primary_key = metadata.id
                            && table.primary_key.len() == 1
                            && table.primary_key[0] == metadata.column;
                        if !column.nullable && column.default.is_none() && !generated_primary_key {
                            self.error_at_with_help(
                                "E3304",
                                format!(
                                    "insert into model `{model_name}` omits required field `{}`",
                                    metadata.field
                                ),
                                args[0].span,
                                vec![format!(
                                    "provide `{}` or give database column `{}.{}` a default",
                                    metadata.field, model.table, metadata.column
                                )],
                            );
                            return result;
                        }
                    }
                }
            }
        }
        let validation = crate::db::parse_exec_sql(&query.sql).and_then(|statement| {
            crate::db::validate_exec_against_snapshot(&schema, &statement, &parameter_types)
        });
        if let Err(error) = validation {
            self.error_at_with_help(
                "E3302",
                error.message,
                span,
                vec![
                    "correct the model values or refresh the database schema snapshot".to_string(),
                ],
            );
        }
        result
    }

    fn check_mongo_model_capabilities(
        &mut self,
        model_name: &str,
        model: &crate::ast::DbModelMetadata,
    ) -> bool {
        if self.db_backend != Some(crate::db::DatabaseBackend::Mongodb) {
            return true;
        }
        let mut supported = true;
        for field in &model.fields {
            if field.id || field.field == "_id" || field.column == "_id" {
                if let Some(declared) = self
                    .interfaces
                    .get(model_name)
                    .and_then(|fields| fields.iter().find(|item| item.name == field.field))
                {
                    if !self.is_assignable(&Type::Str, &ValueType::Known(declared.ty.clone())) {
                        self.error_at_with_help(
                            "E3304",
                            format!(
                                "MongoDB identifier `{}.{}` must use the `ObjectId` type",
                                model_name, field.field
                            ),
                            declared.span,
                            vec![format!(
                                "change `{}.{}` to `ObjectId`",
                                model_name, field.field
                            )],
                        );
                        supported = false;
                    }
                }
            }
            let unsupported = if field.unique {
                Some((
                    "`@unique`",
                    "MongoDB unique indexes must be created and managed explicitly",
                ))
            } else if field.default_value.is_some() {
                Some((
                    "`@default`",
                    "MongoDB Model defaults are not applied by Tyrus yet",
                ))
            } else if field.foreign_key.is_some() {
                Some((
                    "`@foreignKey`",
                    "MongoDB does not enforce relational foreign keys",
                ))
            } else {
                None
            };
            if let Some((metadata, reason)) = unsupported {
                self.error_at_with_help(
                    "E3304",
                    format!("Model `{model_name}` uses unsupported MongoDB metadata {metadata}: {reason}"),
                    field.span,
                    vec![format!("remove {metadata} from Model `{model_name}` or select a relational backend")],
                );
                supported = false;
            }
        }
        for relation in &model.relations {
            self.error_at_with_help(
                "E3304",
                format!(
                    "Model `{model_name}` relationship `{}` is not supported by MongoDB",
                    relation.field
                ),
                relation.span,
                vec![format!(
                    "remove relationship `{}` from Model `{model_name}` or select SQLite",
                    relation.field
                )],
            );
            supported = false;
        }
        supported
    }

    fn check_db_select_call(
        &mut self,
        function_name: &str,
        type_args: &[Type],
        args: &[Expr],
        span: Span,
    ) {
        let Some(source) = self.source_text.as_deref() else {
            return;
        };
        let captured =
            match crate::db::CapturedSqlCall::capture_arguments(source, args, span.to_range()) {
                Ok(captured) => captured,
                Err(error) => {
                    self.error_at_with_help(
                        "E3300",
                        error.message,
                        Span::new(error.span.start, error.span.end),
                        vec![
                        "write the SQL as a string literal and its parameters as an array literal"
                            .to_string(),
                    ],
                    );
                    return;
                }
            };
        let Some(Type::Named(result_name)) = type_args.first() else {
            self.error_at_with_help(
                "E3303",
                format!("`{function_name}` requires an explicit result interface type"),
                Span::new(span.start, span.start),
                vec![format!(
                    "call `{function_name}<UserRow>(sql, parameters)` with a declared interface"
                )],
            );
            return;
        };
        let Some(result_fields) = self.interfaces.get(result_name).cloned() else {
            self.error_at_with_help(
                "E3303",
                format!(
                    "`{function_name}` result type `{result_name}` must be a declared interface"
                ),
                Span::new(span.start, span.start),
                vec![format!(
                    "declare `interface {result_name}` with fields matching the selected columns"
                )],
            );
            return;
        };
        let Some(schema) = self.db_schema.as_ref() else {
            let detail = self
                .db_schema_error
                .as_deref()
                .unwrap_or("database schema snapshot is unavailable");
            self.error_at_with_help(
                "E3301",
                format!("cannot validate `{function_name}`: {detail}"),
                args[0].span,
                vec![
                    "configure `database` in tyrus.json and run `tyrus db introspect`".to_string(),
                ],
            );
            return;
        };
        let parameter_types = captured
            .parameters
            .iter()
            .map(|parameter| {
                self.expression_types_by_span
                    .get(&parameter.span)
                    .cloned()
                    .unwrap_or(Type::Unknown)
            })
            .collect::<Vec<_>>();
        let model_for_query = captured
            .parse_select()
            .ok()
            .filter(|query| query.select_all && query.joins.is_empty())
            .and_then(|query| {
                self.db_models
                    .get(result_name)
                    .filter(|model| model.table == query.table)
            });
        let field_columns = model_for_query
            .map(|model| {
                model
                    .fields
                    .iter()
                    .map(|field| (field.field.clone(), field.column.clone()))
                    .collect::<crate::collections::HashMap<_, _>>()
            })
            .unwrap_or_default();
        let validation = if field_columns.is_empty() {
            captured.validate_select_at_source(schema, &result_fields, &parameter_types)
        } else {
            captured.validate_select_at_source_with_mappings(
                schema,
                &result_fields,
                &parameter_types,
                &field_columns,
            )
        };
        if let Err(error) = validation {
            self.error_at_with_help(
                "E3302",
                error.message,
                Span::new(error.span.start, error.span.end),
                vec![
                    "correct the SQL or regenerate the snapshot with `tyrus db introspect`"
                        .to_string(),
                ],
            );
        }
    }

    pub(super) fn check_file_encoding_argument(&mut self, callee: &str, args: &[Expr]) {
        let target = self
            .import_targets
            .get(callee)
            .map(String::as_str)
            .unwrap_or(callee);
        let encoding_index = match target {
            "__tyrus_fs_readFileSync" => 1,
            "__tyrus_fs_writeFileSync" => 2,
            _ => return,
        };
        let Some(argument) = args.get(encoding_index) else {
            return;
        };
        match argument.kind() {
            ExprKind::StrLit(encoding) if encoding == "utf8" || encoding == "utf-8" => {}
            ExprKind::StrLit(encoding) => {
                self.error_at_with_help(
                    "E0790",
                    format!("unsupported file encoding `{encoding}`"),
                    argument.span,
                    vec![
                        "use `\"utf8\"` or `\"utf-8\"`; other encodings are not supported yet"
                            .to_string(),
                    ],
                );
            }
            _ => {
                self.error_at_with_help(
                    "E0790",
                    "file encoding must be a string literal".to_string(),
                    argument.span,
                    vec![
                        "write the encoding inline as `\"utf8\"`; it is resolved at compile time, so a variable cannot be used"
                            .to_string(),
                    ],
                );
            }
        }
    }

    pub(super) fn check_call_effects(&mut self, callee: &str, args: &[Expr], span: Span) {
        let mut effects = self.fn_throws.get(callee).cloned().unwrap_or_default();
        if effects.is_empty() {
            if let Some(ValueType::Known(Type::Throws {
                effects: declared, ..
            })) = self.lookup(callee).map(|symbol| symbol.ty.clone())
            {
                effects = declared;
            }
        }
        for effect in effects {
            if effect == Type::Named("ValidationError".to_string())
                && self.decorated_call_is_compile_time_validated(callee, args)
            {
                continue;
            }
            let synchronous = self.effect_reaches_the_caller_as_a_jump(callee);
            self.check_unhandled_effect(&effect, &format!("call to `{callee}`"), span, synchronous);
        }
    }

    pub(super) fn effect_reaches_the_caller_as_a_jump(&self, callee: &str) -> bool {
        if self.async_fns.contains(callee) {
            return false;
        }
        let returns_promise = self
            .lookup(callee)
            .and_then(|symbol| value_type_to_type(&symbol.ty))
            .is_some_and(|ty| {
                matches!(transparent_type(&ty), Type::Function { ret, .. } if promise_payload(ret).is_some())
            });
        !returns_promise
    }

    pub(super) fn decorated_call_is_compile_time_validated(
        &self,
        callee: &str,
        args: &[Expr],
    ) -> bool {
        let Some(params) = self.fn_param_metadata.get(callee) else {
            return false;
        };
        let mut has_decorators = false;
        for (param, arg) in params.iter().zip(args) {
            if param.decorators.is_empty() {
                continue;
            }
            has_decorators = true;
            if !is_validator_literal(arg) {
                return false;
            }
        }
        has_decorators
    }

    #[allow(clippy::too_many_lines)]
    pub(super) fn check_method_call(
        &mut self,
        object: &Expr,
        method: &str,
        method_span: Option<Span>,
        type_args: &[Type],
        args: &[Expr],
        optional: bool,
    ) -> ValueType {
        if !optional {
            if let ExprKind::Ident(model_name) = object.kind() {
                if self.db_models.contains_key(model_name) && method == "findMany" {
                    self.mark_used(model_name);
                    return ValueType::Known(self.check_db_find_many_call(
                        &[Type::Named(model_name.clone())],
                        args,
                        method_span.unwrap_or(object.span),
                    ));
                }
                if self.db_models.contains_key(model_name) && method == "findOne" {
                    self.mark_used(model_name);
                    return ValueType::Known(self.check_db_find_one_call(
                        &[Type::Named(model_name.clone())],
                        args,
                        method_span.unwrap_or(object.span),
                    ));
                }
                if self.db_models.contains_key(model_name) && method == "count" {
                    self.mark_used(model_name);
                    return ValueType::Known(self.check_db_count_call(
                        &[Type::Named(model_name.clone())],
                        args,
                        method_span.unwrap_or(object.span),
                    ));
                }
                if self.db_models.contains_key(model_name)
                    && crate::db::model_method_target(method).is_some()
                {
                    self.mark_used(model_name);
                    return ValueType::Known(self.check_db_model_mutation_call(
                        method,
                        model_name,
                        args,
                        method_span.unwrap_or(object.span),
                    ));
                }
            }
        }
        if !optional {
            if let ExprKind::Ident(name) = object.kind() {
                let target = self
                    .import_targets
                    .get(name)
                    .map(String::as_str)
                    .unwrap_or(name);
                if crate::test::is_registrar_target(target) {
                    let target = target.to_string();
                    self.mark_used(name);
                    return self.check_test_modifier_call(&target, method, method_span, args);
                }
            }
        }
        if !optional {
            if let ExprKind::Ident(type_name) = object.kind() {
                if self.data_interfaces.contains(type_name) {
                    if let Some(result) = self.check_automatic_data_static_method(
                        type_name,
                        method,
                        method_span.unwrap_or(object.span),
                        args,
                    ) {
                        return result;
                    }
                }
            }
        }
        if !optional {
            if let ExprKind::Ident(name) = object.kind() {
                if name == "fetch"
                    && self
                        .lookup(name)
                        .is_some_and(|symbol| symbol.kind == SymbolKind::Import)
                {
                    if crate::http_body::fetch_verb_method(method).is_some() {
                        return self.check_fetch_verb(method, method_span, args, object.span);
                    }
                    if method == "stream" {
                        return self.check_fetch_stream(method_span, args, object.span);
                    }
                }
            }
        }
        if !optional && method == "copy" && args.is_empty() {
            let receiver = self.check_expr(object);
            if let ValueType::Known(ty) = &receiver {
                let resolved = transparent_type(ty).clone();
                if !resolved.is_copy()
                    && matches!(
                        resolved,
                        Type::Str | Type::Array(_) | Type::Tuple(_) | Type::Optional(_)
                    )
                {
                    return ValueType::Known(resolved);
                }
            }
        }
        if !optional {
            if let ExprKind::Ident(type_name) = object.kind() {
                if let Some(enum_info) = self.enums.get(type_name).cloned() {
                    if let Some((_, _)) = enum_info.members.iter().find(|(m, _)| m == method) {
                        let member_index = enum_info
                            .members
                            .iter()
                            .position(|(m, _)| m == method)
                            .unwrap();
                        match &enum_info.member_kinds[member_index] {
                            EnumPayload::Unit => {
                                if !args.is_empty() {
                                    self.error(
                                        "E0061",
                                        format!(
                                            "`{type_name}.{method}` takes no arguments, but {} were provided",
                                            args.len()
                                        ),
                                        Some(method),
                                    );
                                }
                            }
                            EnumPayload::Tuple(types) => {
                                if args.len() != types.len() {
                                    self.error(
                                        "E0061",
                                        format!(
                                            "`{type_name}.{method}` expects {} argument(s), but {} were provided",
                                            types.len(),
                                            args.len()
                                        ),
                                        Some(method),
                                    );
                                }
                                for (arg, expected) in args.iter().zip(types) {
                                    let actual = self.check_expr(arg);
                                    if !self.is_assignable(expected, &actual) {
                                        if let ValueType::Known(actual_ty) = &actual {
                                            self.error(
                                                "E0308",
                                                format!(
                                                    "expected `{expected}`, found `{actual_ty}`",
                                                ),
                                                expression_subject(arg),
                                            );
                                        }
                                    }
                                }
                            }
                            EnumPayload::Struct(fields) => {
                                if args.len() != 1 {
                                    self.error(
                                        "E0061",
                                        format!(
                                            "`{type_name}.{method}` expects 1 argument (an object), but {} were provided",
                                            args.len()
                                        ),
                                        Some(method),
                                    );
                                } else if let Some(arg) = args.first() {
                                    let actual = self.check_expr(arg);
                                    if !self.is_assignable(&Type::Object(fields.clone()), &actual) {
                                        if let ValueType::Known(actual_ty) = &actual {
                                            self.error(
                                                "E0308",
                                                format!(
                                                    "expected `{{ {} }}`, found `{actual_ty}`",
                                                    fields
                                                        .iter()
                                                        .map(|f| format!("{}: {}", f.name, f.ty))
                                                        .collect::<Vec<_>>()
                                                        .join(", "),
                                                ),
                                                expression_subject(arg),
                                            );
                                        }
                                    }
                                }
                            }
                        }
                        self.mark_used(type_name);
                        return ValueType::Known(Type::Named(type_name.clone()));
                    }
                }
            }
        }
        if !optional
            && matches!(object.kind(), ExprKind::Ident(name) if name == "Array")
            && !self.has_symbol("Array")
        {
            return self.check_array_static_method(method, args);
        }
        if !optional
            && matches!(object.kind(), ExprKind::Ident(name) if name == "Promise")
            && !self.has_symbol("Promise")
        {
            return self.check_promise_static_method(method, type_args, args);
        }
        if !optional {
            if let ExprKind::Ident(name) = object.kind() {
                if matches!(name.as_str(), "BitSet" | "LinkedList" | "DoubleLinkedList") {
                    return self.check_algorithm_static_method(name, method, args);
                }
            }
        }
        if matches!(object.kind(), ExprKind::Ident(name) if name == "process")
            && !self.has_symbol("process")
        {
            let ordinal = self.expressions.len() as u32;
            self.expressions.push(InferredExpression {
                ordinal,
                ty: "process".to_string(),
            });
            if !matches!(
                method,
                "exit" | "cwd" | "uptime" | "memoryUsage" | "cpuUsage"
            ) {
                self.error(
                    "E3145",
                    format!("`process` has no method `{method}`; only `process.exit`, `process.cwd`, `process.uptime`, `process.memoryUsage`, and `process.cpuUsage` are available"),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
            if method != "exit" {
                if !args.is_empty() {
                    self.error(
                        "E0061",
                        format!(
                            "`process.{method}` expects 0 arguments, but {} were provided",
                            args.len()
                        ),
                        Some(method),
                    );
                }
                return ValueType::Known(match method {
                    "cwd" => Type::Str,
                    "uptime" => Type::U64,
                    "memoryUsage" => Type::Named("MemoryInfo".to_string()),
                    _ => Type::Named("CpuUsage".to_string()),
                });
            }
            if args.len() != 1 {
                self.error(
                    "E0061",
                    format!(
                        "`process.exit` expects 1 argument, but {} were provided",
                        args.len()
                    ),
                    Some(method),
                );
            }
            for arg in args {
                let actual = self.check_expr(arg);
                self.require_assignable(&Type::I32, &actual, "exit", "E0308");
            }
            return ValueType::Known(Type::Never);
        }
        if matches!(object.kind(), ExprKind::Ident(name) if name == "console") {
            let ordinal = self.expressions.len() as u32;
            self.expressions.push(InferredExpression {
                ordinal,
                ty: "console".to_string(),
            });
            if !matches!(method, "log" | "error" | "warn") {
                self.error(
                    "E0599",
                    format!("unknown console method `{method}`"),
                    Some(method),
                );
            }
            for arg in args {
                let ty = self.check_expr(arg);
                if !is_console_value(&ty) {
                    self.error(
                        "E0277",
                        format!("console output does not support type `{}`", ty.display()),
                        expression_subject(arg),
                    );
                }
            }
            return ValueType::Known(Type::Void);
        }

        let object_ty = self.check_expr(object);
        if !optional
            && matches!(
                &object_ty,
                ValueType::Known(Type::Named(name)) if name == crate::test::ASSERTION_TYPE
            )
        {
            let expectation = crate::test::expectation_actual(object, |callee| {
                self.import_targets
                    .get(callee)
                    .map(String::as_str)
                    .unwrap_or(callee)
                    == crate::test::EXPECT_TARGET
            });
            return self.check_test_assertion_method(method, method_span, args, expectation);
        }
        let object_ty = match &object_ty {
            ValueType::Known(Type::Union(variants)) => common_underlying_type(variants)
                .map(ValueType::Known)
                .unwrap_or(object_ty),
            _ => object_ty,
        };
        let (object_ty, optional_receiver) = if optional {
            match object_ty {
                ValueType::Known(Type::Optional(inner)) => (ValueType::Known(*inner), true),
                other @ (ValueType::Unknown | ValueType::Error) => (other, true),
                other => {
                    self.error(
                        "E0277",
                        format!(
                            "optional chaining requires an optional value, found `{}`",
                            other.display()
                        ),
                        expression_subject(object),
                    );
                    (other, false)
                }
            }
        } else {
            (object_ty, false)
        };
        let object_ty = match &object_ty {
            ValueType::Array(_) => match concrete_value_type(&object_ty) {
                Some(settled) => ValueType::Known(settled),
                None => object_ty,
            },
            _ => object_ty,
        };
        if let ValueType::Known(receiver_ty) = &object_ty {
            let matching_extensions = self
                .extension_methods
                .iter()
                .filter(|candidate| {
                    candidate.name == method
                        && self.is_assignable(
                            &candidate.target,
                            &ValueType::Known(receiver_ty.clone()),
                        )
                })
                .cloned()
                .collect::<Vec<_>>();
            let mut owners = matching_extensions
                .iter()
                .map(|extension| extension.owner.clone())
                .collect::<Vec<_>>();
            owners.sort();
            owners.dedup();
            if owners.len() > 1 {
                for arg in args {
                    self.check_expr(arg);
                }
                self.error_at_with_help(
                    "E0034",
                    format!(
                        "multiple extension methods named `{method}` apply to `{receiver_ty}` through {}",
                        owners
                            .iter()
                            .map(|owner| format!("`{owner}`"))
                            .collect::<Vec<_>>()
                            .join(" and ")
                    ),
                    method_span.unwrap_or(object.span),
                    vec![format!(
                        "remove one behavior interface, narrow its target, or rename `{method}` so dispatch is unambiguous"
                    )],
                );
                return ValueType::Error;
            }
            if let Some(extension) = matching_extensions.last().cloned() {
                let expected_args = extension.params.len().saturating_sub(1);
                if args.len() != expected_args {
                    self.error(
                        "E0061",
                        format!(
                            "extension method `{method}` expects {expected_args} argument(s), but {} were provided",
                            args.len()
                        ),
                        Some(method),
                    );
                }
                for (index, arg) in args.iter().enumerate() {
                    let actual = self.check_expr(arg);
                    if let Some(parameter) = extension.params.get(index + 1) {
                        self.require_assignable(&parameter.ty, &actual, method, "E0308");
                    }
                }
                return optional_value_type(
                    ValueType::Known(extension.ret_type),
                    optional_receiver,
                );
            }
        }
        if let Some(result) = self.check_automatic_data_method(
            &object_ty,
            method,
            method_span.unwrap_or(object.span),
            args,
        ) {
            return optional_value_type(result, optional_receiver);
        }
        if matches!(method, "pick" | "omit") {
            let result = match &object_ty {
                ValueType::Known(receiver_ty) => {
                    self.check_object_projection_method(object, receiver_ty, method, args)
                }
                _ => {
                    for arg in args {
                        self.check_expr(arg);
                    }
                    ValueType::Error
                }
            };
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(ty) = &object_ty {
            if let Some(payload) = promise_payload(ty) {
                let result = self.check_promise_instance_method(payload, method, args);
                return optional_value_type(result, optional_receiver);
            }
            if let Some(payload) = join_handle_payload(ty) {
                if matches!(method, "join" | "abort") {
                    if let ExprKind::Ident(name) = object.kind() {
                        let call_span = method_span.unwrap_or(object.span);
                        if self.is_join_handle_consumed(name, call_span) {
                            self.error_at(
                                "E3033",
                                format!(
                                    "`{name}` was already consumed by an earlier `.join()`; a `JoinHandle<T>` can only be joined once"
                                ),
                                call_span,
                            );
                        } else if method == "join" {
                            self.mark_join_handle_consumed(name, call_span);
                        }
                    }
                }
                let result = self.check_join_handle_instance_method(payload, method, args);
                return optional_value_type(result, optional_receiver);
            }
            if let Some(payload) = sender_payload(ty) {
                let result = self.check_sender_instance_method(payload, method, args);
                return optional_value_type(result, optional_receiver);
            }
            if let Some(payload) = readable_stream_payload(ty) {
                let result = self.check_readable_stream_instance_method(payload, method, args);
                return optional_value_type(result, optional_receiver);
            }
            if let Some(payload) = writable_stream_payload(ty) {
                let result = self.check_writable_stream_instance_method(payload, method, args);
                return optional_value_type(result, optional_receiver);
            }
            if let Type::Apply {
                name,
                args: type_args,
            } = transparent_type(ty)
            {
                if matches!(name.as_str(), "DuplexStream" | "TransformStream")
                    && type_args.len() == 2
                {
                    let result = self.check_composite_stream_instance_method(name, method, args);
                    return optional_value_type(result, optional_receiver);
                }
            }
            if let Some(payload) = receiver_payload(ty) {
                let result = self.check_receiver_instance_method(payload, method, args);
                return optional_value_type(result, optional_receiver);
            }
            if let Some(payload) = mutex_payload(ty) {
                let result = self.check_mutex_instance_method(payload, method, args);
                return optional_value_type(result, optional_receiver);
            }
            if let Some(payload) = rwlock_payload(ty) {
                let result = self.check_rwlock_instance_method(payload, method, args);
                return optional_value_type(result, optional_receiver);
            }
            if matches!(ty, Type::Named(name) if name == "Semaphore") {
                let result = self.check_semaphore_instance_method(method, args);
                return optional_value_type(result, optional_receiver);
            }
        }
        if method == "toString" && is_stringifiable_scalar(&object_ty) {
            if !args.is_empty() {
                self.error(
                    "E0061",
                    format!(
                        "`toString` expects 0 arguments, but {} were provided",
                        args.len()
                    ),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
            }
            return optional_value_type(ValueType::Known(Type::Str), optional_receiver);
        }
        if matches!(
            method,
            "algebraicAdd" | "algebraicSub" | "algebraicMul" | "algebraicDiv" | "algebraicRem"
        ) && matches!(&object_ty, ValueType::Known(Type::F32 | Type::F64))
        {
            if args.len() != 1 {
                self.error(
                    "E0061",
                    format!(
                        "`{method}` expects 1 argument, but {} were provided",
                        args.len()
                    ),
                    Some(method),
                );
            }
            let receiver = match &object_ty {
                ValueType::Known(ty) => ty.clone(),
                _ => unreachable!(),
            };
            for arg in args {
                let actual = self.check_expr(arg);
                self.require_assignable(&receiver, &actual, method, "E0308");
            }
            return optional_value_type(ValueType::Known(receiver), optional_receiver);
        }
        if let Some(result) = self.check_container_receiver_method(
            object,
            method,
            args,
            &object_ty,
            optional_receiver,
        ) {
            return result;
        }
        if let Some(result) =
            self.check_text_receiver_method(method, args, &object_ty, optional_receiver)
        {
            return result;
        }
        if let Some(result) = self.check_native_receiver_method(
            object,
            method,
            method_span,
            type_args,
            args,
            MethodReceiver {
                ty: &object_ty,
                optional: optional_receiver,
            },
        ) {
            return result;
        }
        let function_field = match &object_ty {
            ValueType::Known(Type::Named(name)) => self
                .interfaces
                .get(name)
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::BinaryHeap(_)) => self
                .interfaces
                .get("BinaryHeap")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::BinomialHeap(_)) => self
                .interfaces
                .get("BinomialHeap")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::UnionFind(_)) => self
                .interfaces
                .get("UnionFind")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::Counter(_)) => self
                .interfaces
                .get("Counter")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::Deque(_)) => self
                .interfaces
                .get("Deque")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::FenwickTree) => self
                .interfaces
                .get("FenwickTree")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::BubbleSort) => self
                .interfaces
                .get("BubbleSort")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::SegmentTree) => self
                .interfaces
                .get("SegmentTree")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::SparseTable) => self
                .interfaces
                .get("SparseTable")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::SegmentTreeLazy) => self
                .interfaces
                .get("SegmentTreeLazy")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::BitSet) => self
                .interfaces
                .get("BitSet")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::LinkedList(_)) => self
                .interfaces
                .get("LinkedList")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::DoubleLinkedList(_)) => self
                .interfaces
                .get("DoubleLinkedList")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::AvlTree(_)) => self
                .interfaces
                .get("AvlTree")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::RedBlackTree(_)) => self
                .interfaces
                .get("RedBlackTree")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::SplayTree(_)) => self
                .interfaces
                .get("SplayTree")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::Treap(_)) => self
                .interfaces
                .get("Treap")
                .and_then(|fields| fields.iter().find(|field| field.name == method))
                .map(|field| field.ty.clone()),
            ValueType::Known(Type::Object(fields)) => fields
                .iter()
                .find(|field| field.name == method)
                .map(|field| field.ty.clone()),
            _ => None,
        };
        let generic_function_field =
            matches!(&object_ty, ValueType::Known(Type::Named(name)) if name == "JwtNamespace")
                .then_some(function_field.clone())
                .flatten();
        if let Some(Type::GenericFunction {
            type_params,
            params,
            ret,
        }) = generic_function_field
        {
            if !type_args.is_empty() && type_args.len() != type_params.len() {
                self.error(
                    "E0107",
                    format!(
                        "method `{method}` expects {} type argument(s), but {} were provided",
                        type_params.len(),
                        type_args.len()
                    ),
                    Some(method),
                );
            }
            let actuals = args
                .iter()
                .map(|argument| self.check_expr(argument))
                .collect::<Vec<_>>();
            let minimum = params
                .iter()
                .rposition(|parameter| !matches!(parameter, Type::Optional(_)))
                .map_or(0, |index| index + 1);
            if args.len() < minimum || args.len() > params.len() {
                let expectation = if minimum == params.len() {
                    params.len().to_string()
                } else {
                    format!("{minimum} to {}", params.len())
                };
                self.error(
                    "E0061",
                    format!(
                        "`{method}` expects {expectation} argument(s), but {} were provided",
                        args.len()
                    ),
                    Some(method),
                );
            }
            let mut substitutions = HashMap::default();
            for (parameter, explicit) in type_params.iter().zip(type_args) {
                substitutions.insert(parameter.name.clone(), explicit.clone());
            }
            for (expected, actual) in params.iter().zip(&actuals) {
                infer_generic_types(expected, actual, &mut substitutions);
            }
            for parameter in &type_params {
                if !substitutions.contains_key(&parameter.name) {
                    self.error(
                        "E0282",
                        format!(
                            "cannot infer type parameter `{}` for method `{method}`",
                            parameter.name
                        ),
                        Some(method),
                    );
                }
                if let (Some(constraint), Some(actual)) =
                    (&parameter.constraint, substitutions.get(&parameter.name))
                {
                    if !self.is_assignable(constraint, &ValueType::Known(actual.clone())) {
                        self.error(
                            "E0277",
                            format!("type `{actual}` does not satisfy constraint `{constraint}`"),
                            Some(method),
                        );
                    }
                }
            }
            for (index, (expected, actual)) in params.iter().zip(&actuals).enumerate() {
                let expected = substitute_generics(expected, &substitutions);
                if !self.is_assignable(&expected, actual) {
                    self.span_stack.push(args[index].span);
                    self.error(
                        "E0308",
                        format!(
                            "type mismatch for argument {} of `{method}`: expected `{expected}`, found `{}`",
                            index + 1,
                            actual.display()
                        ),
                        Some(method),
                    );
                    self.span_stack.pop();
                }
            }
            let return_type = substitute_generics(&ret, &substitutions);
            if matches!(&object_ty, ValueType::Known(Type::Named(name)) if name == "JwtNamespace")
                && matches!(
                    method,
                    "sign" | "verify" | "verifyWithJwks" | "decodeUnverified"
                )
            {
                let claim_type = if method == "sign" {
                    substitutions.get("T")
                } else {
                    Some(&return_type)
                };
                if let Some(claim_type) = claim_type {
                    self.check_jwt_claim_type(claim_type, method);
                }
            }
            if let ValueType::Known(Type::Named(namespace)) = &object_ty {
                if crate::crypto::crypto_method_throws(namespace, method) {
                    self.check_unhandled_effect(
                        &Type::Named("Error".to_string()),
                        &format!("call to `{method}`"),
                        method_span.unwrap_or(object.span),
                        true,
                    );
                }
                if crate::encoding::encoding_method_throws(namespace, method) {
                    self.check_unhandled_effect(
                        &Type::Named("EncodingError".to_string()),
                        &format!("call to `{method}`"),
                        method_span.unwrap_or(object.span),
                        true,
                    );
                }
            }
            return optional_value_type(ValueType::Known(return_type), optional_receiver);
        }
        if !type_args.is_empty() {
            self.error(
                "E0107",
                format!("method `{method}` does not accept explicit type arguments"),
                Some(method),
            );
        }
        if let Some(Type::Function { params, ret }) = function_field {
            let minimum = params
                .iter()
                .rposition(|parameter| !matches!(parameter, Type::Optional(_)))
                .map_or(0, |index| index + 1);
            if args.len() < minimum || args.len() > params.len() {
                let expectation = if minimum == params.len() {
                    format!("{}", params.len())
                } else {
                    format!("{minimum} to {}", params.len())
                };
                self.error(
                    "E0061",
                    format!(
                        "`{method}` expects {expectation} argument(s), but {} were provided",
                        args.len()
                    ),
                    Some(method),
                );
            }
            for (index, arg) in args.iter().enumerate() {
                match params.get(index) {
                    Some(expected) => {
                        let actual = self.check_expr_as(arg, expected);
                        self.span_stack.push(arg.span);
                        self.require_assignable(expected, &actual, method, "E0308");
                        self.span_stack.pop();
                    }
                    None => {
                        self.check_expr(arg);
                    }
                }
            }
            if let ValueType::Known(Type::Named(namespace)) = &object_ty {
                if crate::crypto::crypto_method_throws(namespace, method) {
                    self.check_unhandled_effect(
                        &Type::Named("Error".to_string()),
                        &format!("call to `{method}`"),
                        method_span.unwrap_or(object.span),
                        true,
                    );
                }
                if crate::encoding::encoding_method_throws(namespace, method) {
                    self.check_unhandled_effect(
                        &Type::Named("EncodingError".to_string()),
                        &format!("call to `{method}`"),
                        method_span.unwrap_or(object.span),
                        true,
                    );
                }
            }
            return optional_value_type(ValueType::Known(*ret), optional_receiver);
        }
        for arg in args {
            self.check_expr(arg);
        }
        self.error(
            "E0599",
            format!(
                "no method named `{method}` for type `{}`",
                object_ty.display()
            ),
            Some(method),
        );
        ValueType::Error
    }

    pub(super) fn check_test_modifier_call(
        &mut self,
        target: &str,
        method: &str,
        method_span: Option<Span>,
        args: &[Expr],
    ) -> ValueType {
        use crate::test::{
            TestModifier, UNIMPLEMENTED_MODIFIERS, registrar_display, test_modifier,
        };
        let owner = registrar_display(target);
        let available = if owner == "describe" {
            "`describe.skip` or `describe.only`".to_string()
        } else {
            format!("`{owner}.skip`, `{owner}.only`, `{owner}.todo` or `{owner}.each`")
        };
        let Some(modifier) = test_modifier(target, method) else {
            let message = if UNIMPLEMENTED_MODIFIERS.contains(&method) {
                format!("`{owner}.{method}` is not implemented yet")
            } else {
                format!("no modifier named `{method}` on `{owner}`")
            };
            self.error_at_member_with_help(
                "E0599",
                message,
                method_span,
                method,
                vec![format!("the available modifiers are {available}")],
            );
            for arg in args {
                self.check_expr(arg);
            }
            return ValueType::Error;
        };
        let expected = match modifier {
            TestModifier::Todo => 1,
            TestModifier::Each => 3,
            _ => 2,
        };
        if args.len() != expected {
            let plural = if expected == 1 {
                "argument"
            } else {
                "arguments"
            };
            let shape = if modifier == TestModifier::Todo {
                format!("pass only the test name, as in `{owner}.{method}(\"name\")`")
            } else {
                format!(
                    "pass a name and a callback, as in `{owner}.{method}(\"name\", () => {{ ... }})`"
                )
            };
            self.error_at_member_with_help(
                "E0061",
                format!(
                    "`{owner}.{method}` expects {expected} {plural}, but {} were provided",
                    args.len()
                ),
                method_span,
                method,
                vec![shape],
            );
        }
        if let Some(name) = args.first() {
            let actual = self.check_expr(name);
            if !matches!(actual, ValueType::Unknown | ValueType::Error)
                && !self.is_assignable(&Type::Str, &actual)
            {
                let message = format!(
                    "the name passed to `{owner}.{method}` must be a `string`, found `{}`",
                    actual.display()
                );
                let example = if modifier == TestModifier::Todo {
                    format!("`{owner}.{method}(\"name\")`")
                } else {
                    format!("`{owner}.{method}(\"name\", () => {{ ... }})`")
                };
                let help = vec![format!("write the name as a string, as in {example}")];
                if name.span.is_dummy() {
                    self.error("E0308", message, expression_subject(name));
                } else {
                    self.error_at_with_help("E0308", message, name.span, help);
                }
            }
        }
        if modifier == TestModifier::Each {
            let cases = args.get(1).map(|cases| self.check_expr(cases));
            let element = match cases.as_ref().and_then(value_type_to_type) {
                Some(Type::Array(element)) => Some(element.as_ref().clone()),
                Some(other) => {
                    self.error_at_member(
                        "E0308",
                        format!("`{owner}.each` expects an array of cases, found `{other}`"),
                        method_span,
                        method,
                    );
                    None
                }
                None => None,
            };
            if let Some(cases) = args.get(1) {
                if !matches!(cases.kind(), ExprKind::ArrayLit(_)) {
                    self.error_on_expr(
                        "E0658",
                        format!(
                            "`{owner}.each` needs its cases written inline, as an array literal"
                        ),
                        cases,
                    );
                    if let Some(last) = self.diagnostics.last_mut() {
                        last.help = vec![format!(
                            "write the cases in the call, as in `{owner}.each(\"name\", [1, 2, 3], callback)`"
                        )];
                    }
                }
            }
            if let Some(callback) = args.get(2) {
                if let ExprKind::ArrowFn { params, .. } = callback.kind() {
                    if params.len() != 1 {
                        self.error_on_expr(
                            "E0057",
                            format!(
                                "the callback of `{owner}.each` takes exactly one case, but it declares {}",
                                params.len()
                            ),
                            callback,
                        );
                    }
                }
                let expected_callback = element.map(|element| Type::Function {
                    params: vec![element],
                    ret: Box::new(Type::Void),
                });
                self.check_expr_with_expected(callback, expected_callback.as_ref());
            }
            return ValueType::Known(Type::Void);
        }
        for arg in args.iter().skip(1) {
            self.check_expr(arg);
        }
        ValueType::Known(Type::Void)
    }

    pub(super) fn is_spawn_task_call(&self, expr: &Expr) -> bool {
        let ExprKind::FnCall { callee, .. } = expr.kind() else {
            return false;
        };
        self.lookup(callee).is_some_and(|symbol| {
            matches!(
                &symbol.ty,
                ValueType::Known(Type::GenericFunction { type_params, params, ret })
                    if is_spawn_shaped(type_params, params, ret)
            )
        })
    }

    pub(super) fn validate_decorated_call_arguments(&mut self, callee: &str, args: &[Expr]) {
        let Some(params) = self.fn_param_metadata.get(callee).cloned() else {
            return;
        };
        for (param, arg) in params.iter().zip(args) {
            if param.decorators.is_empty() {
                continue;
            }
            let param_name = param
                .pattern
                .binding_names()
                .first()
                .copied()
                .unwrap_or("parameter")
                .to_string();
            for decorator in &param.decorators {
                if let Some(message) = validate_literal_value(decorator, arg, &param.ty) {
                    let validator = validator_display(decorator);
                    self.error_at(
                        "E3165",
                        format!("`{validator}` failed for `{param_name}`: {message}"),
                        arg.span,
                    );
                }
            }
        }
    }
}

fn db_page_type(row_type: &Type) -> Type {
    let fields = crate::builtin_interfaces::db_page_fields()
        .into_iter()
        .map(|mut field| {
            if field.name == "items" {
                field.ty = Type::Array(Box::new(row_type.clone()));
            }
            field
        })
        .collect();
    Type::Object(fields)
}

fn db_promise(result: Type) -> Type {
    Type::Apply {
        name: "DbPromise".to_string(),
        args: vec![result],
    }
}

fn object_has_transaction_option(expression: &Expr) -> bool {
    matches!(expression.kind(), ExprKind::ObjectLit(properties) if properties.iter().any(|(name, _)| name == "transaction"))
}
