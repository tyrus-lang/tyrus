use super::*;

impl TypeChecker {
    /// Whether `callee` is a native import whose declared parameters are not a
    /// source annotation.
    ///
    /// Native signatures use `unknown` for "any value" (`expect(value)`,
    /// `describe(name, callback)`): the runtime receives each argument in its
    /// own representation, so the storage rule for an `unknown` binding does
    /// not apply to them. A function imported from a source module is lowered
    /// like any other and keeps the rule; so does anything declared locally.
    pub(super) fn callee_has_native_signature(&self, callee: &str) -> bool {
        self.lookup(callee)
            .is_some_and(|symbol| matches!(symbol.kind, SymbolKind::Import))
            && !self
                .import_targets
                .get(callee)
                .is_some_and(|target| target.starts_with("__tyrus_module_"))
    }

    /// Rejects a composite argument passed where an `unknown` is declared,
    /// anchored on the argument itself.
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
                format!("`unknown` holds only `string`, `boolean`, `char`, numeric and `decimal` values, and `{found}` is none of them"),
                format!("pass a scalar value as {label}, or give that parameter a type that describes the value"),
            ];
        }
    }

    pub(super) fn check_call(
        &mut self,
        callee: &str,
        type_args: &[Type],
        args: &[Expr],
        span: Span,
    ) -> ValueType {
        // Namespace imports rewrite `alg.SkipList<string>()` into a call on the
        // synthesized binding `__tyrus_ns$alg$SkipList`, so the builtin
        // algorithm constructors below must also match the bare member name
        // while diagnostics keep the author's `alg.SkipList` spelling.
        let callee_short = crate::module_loader::namespace_member_display(callee)
            .and_then(|display| {
                display
                    .rsplit_once('.')
                    .map(|(_, member)| member.to_owned())
            })
            .unwrap_or_else(|| callee.to_owned());
        self.check_call_effects(callee, args, span);
        self.check_file_encoding_argument(callee, args);
        // Built-in conversion and assertion functions, unless shadowed.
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
            // Its effects were checked above; the call itself only needs the
            // function's shape.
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
                                "mark the function `async`, e.g. `async () => { ... }`".to_string()
                            ],
                        );
                        return ValueType::Error;
                    }
                }
            }
            // `check_expr` refuses arrow-fn literals outright (they are
            // checked contextually); a native generic function whose
            // parameter is itself a function type, like `spawn<T>(task: ()
            // => Promise<T>)`, has to route such an argument through
            // `check_expr_with_expected` instead, the same way a fixed
            // (non-generic) function parameter would.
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
            let mut substitutions = HashMap::new();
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
                            // Both targets ask for the same thing, so the
                            // message does not branch on which one it was.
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

        // `Semaphore` is not generic, so it never reaches the shaped checks
        // above. Its signature is what identifies it, for the same reason
        // `is_channel_shaped` reads a shape instead of a name: an import can
        // rename it, and no symbol-table provenance ties the call back to the
        // module it came from.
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
                    // The signature says it too: a trailing `T?` is a parameter
                    // that may be left out. Reading it from there is what keeps
                    // an aliased import (`import { readdir as ls }`) working,
                    // since the table below knows functions by the name the
                    // module exports and an alias is a name it never sees.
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
        // Fixed (non-rest) parameters are checked positionally. When the last
        // parameter is a rest `T[]`, it is excluded here and every argument from
        // that position on is checked against the rest element type below.
        let fixed_count = if has_rest {
            sig_params.len().saturating_sub(1)
        } else {
            sig_params.len()
        };
        for (index, arg) in args.iter().enumerate().take(fixed_count) {
            let expected = sig_params.get(index);
            // Counted around the argument's own check so a specific complaint
            // about it suppresses the generic one: an options literal carrying
            // a field the interface removed is reported by name and by fix, and
            // repeating "expected X, found object" after that says nothing the
            // reader can act on.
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
        // Rest arguments: an individual value must match the element type, while
        // a `...spread` argument provides a whole array of that element type.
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
        // BinaryHeap<T> / BinomialHeap<T> are generic: thread the type argument
        // through the return type.
        let heap_name = if callee_short == "BinaryHeap" {
            Some("BinaryHeap")
        } else if callee_short == "BinomialHeap" {
            Some("BinomialHeap")
        } else {
            None
        };
        if let Some(heap_name) = heap_name {
            let element = if type_args.is_empty() {
                self.error(
                    "E0107",
                    format!("`{heap_name}` requires exactly one explicit element type"),
                    Some(callee),
                );
                return ValueType::Error;
            } else {
                type_args[0].clone()
            };
            if !matches!(
                &element,
                Type::I8
                    | Type::I16
                    | Type::I32
                    | Type::I64
                    | Type::I128
                    | Type::Isize
                    | Type::U8
                    | Type::U16
                    | Type::U32
                    | Type::U64
                    | Type::U128
                    | Type::Usize
                    | Type::F32
                    | Type::F64
                    | Type::F128
            ) {
                self.error(
                    "E0277",
                    format!("`{heap_name}` element type must be an ordered numeric type, found `{element}`"),
                    Some(callee),
                );
                return ValueType::Error;
            }
            let heap_ty = if heap_name == "BinaryHeap" {
                Type::BinaryHeap(Box::new(element))
            } else {
                Type::BinomialHeap(Box::new(element))
            };
            return ValueType::Known(heap_ty);
        }
        // UnionFind<T> is generic: thread the type argument and validate unsigned integer.
        if callee_short == "UnionFind" {
            let element = if type_args.is_empty() {
                Type::Usize
            } else {
                let element = &type_args[0];
                if !matches!(
                    element,
                    Type::U8 | Type::U16 | Type::U32 | Type::U64 | Type::U128 | Type::Usize
                ) {
                    self.error(
                        "E3242",
                        format!(
                            "`UnionFind` element type must be an unsigned integer (u8, u16, u32, u64, u128, usize), found `{element}`"
                        ),
                        Some(callee),
                    );
                    return ValueType::Error;
                }
                element.clone()
            };
            return ValueType::Known(Type::UnionFind(Box::new(element)));
        }
        // Counter<T> is generic: thread the type argument.
        if callee_short == "Counter" {
            let element = if type_args.is_empty() {
                self.error(
                    "E0107",
                    "`Counter` requires exactly one explicit element type".to_string(),
                    Some(callee),
                );
                return ValueType::Error;
            } else {
                type_args[0].clone()
            };
            if !matches!(
                &element,
                Type::Bool
                    | Type::Char
                    | Type::I8
                    | Type::I16
                    | Type::I32
                    | Type::I64
                    | Type::I128
                    | Type::Isize
                    | Type::U8
                    | Type::U16
                    | Type::U32
                    | Type::U64
                    | Type::U128
                    | Type::Usize
                    | Type::F32
                    | Type::F64
                    | Type::F128
            ) {
                self.error(
                    "E0277",
                    format!(
                        "`Counter` element type must be a scalar value type, found `{element}`"
                    ),
                    Some(callee),
                );
                return ValueType::Error;
            }
            return ValueType::Known(Type::Counter(Box::new(element)));
        }
        // Deque<T> is generic: thread the type argument.
        if callee_short == "Deque" {
            let element = if type_args.is_empty() {
                self.error(
                    "E0107",
                    "`Deque` requires exactly one explicit element type".to_string(),
                    Some(callee),
                );
                return ValueType::Error;
            } else {
                type_args[0].clone()
            };
            if !matches!(
                &element,
                Type::Bool
                    | Type::Char
                    | Type::I8
                    | Type::I16
                    | Type::I32
                    | Type::I64
                    | Type::I128
                    | Type::Isize
                    | Type::U8
                    | Type::U16
                    | Type::U32
                    | Type::U64
                    | Type::U128
                    | Type::Usize
                    | Type::F32
                    | Type::F64
                    | Type::F128
            ) {
                self.error(
                    "E0277",
                    format!("`Deque` element type must be a scalar value type, found `{element}`"),
                    Some(callee),
                );
                return ValueType::Error;
            }
            return ValueType::Known(Type::Deque(Box::new(element)));
        }
        // FenwickTree is non-generic: it stores `i32` deltas sized by `n`.
        if callee_short == "FenwickTree" {
            if args.len() != 1 {
                self.error(
                    "E0061",
                    format!(
                        "`FenwickTree` expects 1 argument, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            if let Some(size_arg) = args.first() {
                let actual = self.check_expr_as(size_arg, &Type::Usize);
                self.require_assignable(&Type::Usize, &actual, callee, "E0308");
            }
            return ValueType::Known(Type::FenwickTree);
        }
        if callee_short == "BubbleSort" {
            if !type_args.is_empty() {
                self.error(
                    "E0107",
                    "`BubbleSort` does not accept type arguments".to_string(),
                    Some(callee),
                );
            }
            if args.len() != 1 {
                self.error(
                    "E0061",
                    format!(
                        "`BubbleSort` expects 1 argument, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            if let Some(values) = args.first() {
                let expected = Type::Array(Box::new(Type::I32));
                let actual = self.check_expr_as(values, &expected);
                self.require_assignable(&expected, &actual, callee, "E0308");
            }
            return ValueType::Known(Type::BubbleSort);
        }
        // SegmentTree is non-generic: it stores `i32` leaves built from an array.
        if callee_short == "SegmentTree" {
            if args.len() != 1 {
                self.error(
                    "E0061",
                    format!(
                        "`SegmentTree` expects 1 argument, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            if let Some(data_arg) = args.first() {
                let expected = Type::Array(Box::new(Type::I32));
                let actual = self.check_expr_as(data_arg, &expected);
                self.require_assignable(&expected, &actual, callee, "E0308");
            }
            return ValueType::Known(Type::SegmentTree);
        }
        // SparseTable is non-generic: it precomputes an immutable RMQ table
        // from an array of `i32` values.
        if callee_short == "SparseTable" {
            if args.len() != 1 {
                self.error(
                    "E0061",
                    format!(
                        "`SparseTable` expects 1 argument, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            if let Some(data_arg) = args.first() {
                let expected = Type::Array(Box::new(Type::I32));
                let actual = self.check_expr_as(data_arg, &expected);
                self.require_assignable(&expected, &actual, callee, "E0308");
            }
            return ValueType::Known(Type::SparseTable);
        }
        // SegmentTreeLazy is non-generic: it stores `i32` leaves and pending
        // `i32` deltas built from an array.
        if callee_short == "SegmentTreeLazy" {
            if args.len() != 1 {
                self.error(
                    "E0061",
                    format!(
                        "`SegmentTreeLazy` expects 1 argument, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            if let Some(data_arg) = args.first() {
                let expected = Type::Array(Box::new(Type::I32));
                let actual = self.check_expr_as(data_arg, &expected);
                self.require_assignable(&expected, &actual, callee, "E0308");
            }
            return ValueType::Known(Type::SegmentTreeLazy);
        }
        // BitSet is non-generic: `BitSet(size)` creates a bit set with capacity
        // for `size` bits, all cleared.
        if callee_short == "BitSet" {
            if args.len() != 1 {
                self.error(
                    "E0061",
                    format!(
                        "`BitSet` expects 1 argument, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            if let Some(size_arg) = args.first() {
                let actual = self.check_expr_as(size_arg, &Type::Usize);
                self.require_assignable(&Type::Usize, &actual, callee, "E0308");
            }
            return ValueType::Known(Type::BitSet);
        }
        // Trie is non-generic: it stores strings and accepts no arguments.
        if callee_short == "Trie" {
            if !args.is_empty() {
                self.error(
                    "E0061",
                    format!(
                        "`Trie` expects 0 arguments, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            return ValueType::Known(Type::Trie);
        }
        // BloomFilter is non-generic: `BloomFilter(k, m)` builds a filter with
        // `k` hash functions over `m` bits, all cleared.
        if callee_short == "BloomFilter" {
            if args.len() != 2 {
                self.error(
                    "E0061",
                    format!(
                        "`BloomFilter` expects 2 arguments, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            if let Some(k_arg) = args.first() {
                let actual = self.check_expr_as(k_arg, &Type::Usize);
                self.require_assignable(&Type::Usize, &actual, callee, "E0308");
            }
            if let Some(m_arg) = args.get(1) {
                let actual = self.check_expr_as(m_arg, &Type::Usize);
                self.require_assignable(&Type::Usize, &actual, callee, "E0308");
            }
            return ValueType::Known(Type::BloomFilter);
        }
        // suffixTreeUkkonen is non-generic: it builds a SuffixTree from a string.
        if callee_short == "suffixTreeUkkonen" {
            if args.len() != 1 {
                self.error(
                    "E0061",
                    format!(
                        "`suffixTreeUkkonen` expects 1 argument, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            if let Some(text_arg) = args.first() {
                let actual = self.check_expr_as(text_arg, &Type::Str);
                self.require_assignable(&Type::Str, &actual, callee, "E0308");
            }
            return ValueType::Known(Type::SuffixTree);
        }
        // lcaBinaryLifting is non-generic: it builds an Lca from an adjacency
        // list (`adj[v]` holds the neighbors of vertex `v`) and a root vertex.
        if callee_short == "lcaBinaryLifting" {
            if args.len() != 2 {
                self.error(
                    "E0061",
                    format!(
                        "`lcaBinaryLifting` expects 2 arguments, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            if let Some(adj_arg) = args.first() {
                let expected = Type::Array(Box::new(Type::Array(Box::new(Type::Usize))));
                let actual = self.check_expr_as(adj_arg, &expected);
                self.require_assignable(&expected, &actual, callee, "E0308");
            }
            if let Some(root_arg) = args.get(1) {
                let actual = self.check_expr_as(root_arg, &Type::Usize);
                self.require_assignable(&Type::Usize, &actual, callee, "E0308");
            }
            return ValueType::Known(Type::Lca);
        }
        // heavyLightDecomposition is non-generic: it builds an Hld from an
        // adjacency list (`adj[v]` holds the neighbors of vertex `v`) and a
        // root vertex.
        if callee_short == "heavyLightDecomposition" {
            if args.len() != 2 {
                self.error(
                    "E0061",
                    format!(
                        "`heavyLightDecomposition` expects 2 arguments, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            if let Some(adj_arg) = args.first() {
                let expected = Type::Array(Box::new(Type::Array(Box::new(Type::Usize))));
                let actual = self.check_expr_as(adj_arg, &expected);
                self.require_assignable(&expected, &actual, callee, "E0308");
            }
            if let Some(root_arg) = args.get(1) {
                let actual = self.check_expr_as(root_arg, &Type::Usize);
                self.require_assignable(&Type::Usize, &actual, callee, "E0308");
            }
            return ValueType::Known(Type::Hld);
        }
        // centroidDecomposition is non-generic: it builds a Centroid from an
        // adjacency list (`adj[v]` holds the neighbors of vertex `v`).
        if callee_short == "centroidDecomposition" {
            if args.len() != 1 {
                self.error(
                    "E0061",
                    format!(
                        "`centroidDecomposition` expects 1 argument, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            if let Some(adj_arg) = args.first() {
                let expected = Type::Array(Box::new(Type::Array(Box::new(Type::Usize))));
                let actual = self.check_expr_as(adj_arg, &expected);
                self.require_assignable(&expected, &actual, callee, "E0308");
            }
            return ValueType::Known(Type::Centroid);
        }
        // LinkedList<T> is generic: thread the type argument.
        if callee_short == "LinkedList" {
            let element = if type_args.is_empty() {
                self.error(
                    "E0107",
                    "`LinkedList` requires exactly one explicit element type".to_string(),
                    Some(callee),
                );
                return ValueType::Error;
            } else {
                type_args[0].clone()
            };
            if !matches!(
                &element,
                Type::Bool
                    | Type::Char
                    | Type::I8
                    | Type::I16
                    | Type::I32
                    | Type::I64
                    | Type::I128
                    | Type::Isize
                    | Type::U8
                    | Type::U16
                    | Type::U32
                    | Type::U64
                    | Type::U128
                    | Type::Usize
                    | Type::F32
                    | Type::F64
                    | Type::F128
            ) {
                self.error(
                    "E0277",
                    format!(
                        "`LinkedList` element type must be a scalar value type, found `{element}`"
                    ),
                    Some(callee),
                );
                return ValueType::Error;
            }
            if !args.is_empty() {
                self.error(
                    "E0061",
                    format!(
                        "`LinkedList` expects 0 arguments, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            return ValueType::Known(Type::LinkedList(Box::new(element)));
        }
        // DoubleLinkedList<T> is generic: thread the type argument.
        if callee_short == "DoubleLinkedList" {
            let element = if type_args.is_empty() {
                self.error(
                    "E0107",
                    "`DoubleLinkedList` requires exactly one explicit element type".to_string(),
                    Some(callee),
                );
                return ValueType::Error;
            } else {
                type_args[0].clone()
            };
            if !matches!(
                &element,
                Type::Bool
                    | Type::Char
                    | Type::I8
                    | Type::I16
                    | Type::I32
                    | Type::I64
                    | Type::I128
                    | Type::Isize
                    | Type::U8
                    | Type::U16
                    | Type::U32
                    | Type::U64
                    | Type::U128
                    | Type::Usize
                    | Type::F32
                    | Type::F64
                    | Type::F128
            ) {
                self.error(
                    "E0277",
                    format!(
                        "`DoubleLinkedList` element type must be a scalar value type, found `{element}`"
                    ),
                    Some(callee),
                );
                return ValueType::Error;
            }
            if !args.is_empty() {
                self.error(
                    "E0061",
                    format!(
                        "`DoubleLinkedList` expects 0 arguments, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            return ValueType::Known(Type::DoubleLinkedList(Box::new(element)));
        }
        // AvlTree<T>, RedBlackTree<T>, SplayTree<T> and Treap<T> are generic
        // ordered sets: thread the element type through the return type.
        let ordered_tree_name = ["AvlTree", "RedBlackTree", "SplayTree", "Treap"]
            .into_iter()
            .find(|name| callee_short == *name);
        if let Some(name) = ordered_tree_name {
            let element = if type_args.is_empty() {
                self.error(
                    "E0107",
                    format!("`{name}` requires exactly one explicit element type"),
                    Some(callee),
                );
                return ValueType::Error;
            } else {
                type_args[0].clone()
            };
            if !ordered_tree_element_allowed(&element) {
                self.error(
                    "E0277",
                    format!("`{name}` element type must be an ordered type (numeric, boolean, or string), found `{element}`"),
                    Some(callee),
                );
                return ValueType::Error;
            }
            if !args.is_empty() {
                self.error(
                    "E0061",
                    format!(
                        "`{name}` expects 0 arguments, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            return ValueType::Known(match name {
                "AvlTree" => Type::AvlTree(Box::new(element)),
                "RedBlackTree" => Type::RedBlackTree(Box::new(element)),
                "SplayTree" => Type::SplayTree(Box::new(element)),
                _ => Type::Treap(Box::new(element)),
            });
        }
        // SortedSet<T> is a generic ordered set: thread the element type through
        // the return type.
        if callee_short == "SortedSet" {
            let element = if type_args.is_empty() {
                self.error(
                    "E0107",
                    "`SortedSet` requires exactly one explicit element type".to_string(),
                    Some(callee),
                );
                return ValueType::Error;
            } else {
                type_args[0].clone()
            };
            if !ordered_tree_element_allowed(&element) {
                self.error(
                    "E0277",
                    format!("`SortedSet` element type must be an ordered type (numeric, boolean, or string), found `{element}`"),
                    Some(callee),
                );
                return ValueType::Error;
            }
            if !args.is_empty() {
                self.error(
                    "E0061",
                    format!(
                        "`SortedSet` expects 0 arguments, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            return ValueType::Known(Type::SortedSet(Box::new(element)));
        }
        // SkipList<T> is a generic ordered set backed by a probabilistic skip
        // list: thread the element type through the return type.
        if callee_short == "SkipList" {
            let element = if type_args.is_empty() {
                self.error(
                    "E0107",
                    "`SkipList` requires exactly one explicit element type".to_string(),
                    Some(callee),
                );
                return ValueType::Error;
            } else {
                type_args[0].clone()
            };
            if !ordered_tree_element_allowed(&element) {
                self.error(
                    "E0277",
                    format!("`SkipList` element type must be an ordered type (numeric, boolean, or string), found `{element}`"),
                    Some(callee),
                );
                return ValueType::Error;
            }
            if !args.is_empty() {
                self.error(
                    "E0061",
                    format!(
                        "`SkipList` expects 0 arguments, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            return ValueType::Known(Type::SkipList(Box::new(element)));
        }
        // SortedMap<K, V> is a generic ordered map: thread the key and value
        // types through the return type.
        if callee_short == "SortedMap" {
            if type_args.len() < 2 {
                self.error(
                    "E0107",
                    "`SortedMap` requires exactly two explicit type arguments, like `SortedMap<i32, string>()`"
                        .to_string(),
                    Some(callee),
                );
                return ValueType::Error;
            }
            let key = type_args[0].clone();
            let value = type_args[1].clone();
            if !ordered_tree_element_allowed(&key) {
                self.error(
                    "E0277",
                    format!("`SortedMap` key type must be an ordered type (numeric, boolean, or string), found `{key}`"),
                    Some(callee),
                );
                return ValueType::Error;
            }
            if !args.is_empty() {
                self.error(
                    "E0061",
                    format!(
                        "`SortedMap` expects 0 arguments, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            return ValueType::Known(Type::SortedMap(Box::new(key), Box::new(value)));
        }
        // Graph<N, W> is a generic directed, weighted graph: thread the node and
        // weight types through the return type.
        if callee_short == "Graph" {
            if type_args.len() < 2 {
                self.error(
                    "E0107",
                    "`Graph` requires exactly two explicit type arguments, like `Graph<string, i32>()`"
                        .to_string(),
                    Some(callee),
                );
                return ValueType::Error;
            }
            let node = type_args[0].clone();
            let weight = type_args[1].clone();
            if !ordered_tree_element_allowed(&node) {
                self.error(
                    "E0277",
                    format!("`Graph` node type must be an ordered type (numeric, boolean, or string), found `{node}`"),
                    Some(callee),
                );
                return ValueType::Error;
            }
            if !is_numeric_type(&weight) {
                self.error(
                    "E0277",
                    format!("`Graph` weight type must be a numeric type, found `{weight}`"),
                    Some(callee),
                );
                return ValueType::Error;
            }
            if !args.is_empty() {
                self.error(
                    "E0061",
                    format!(
                        "`Graph` expects 0 arguments, but {} were provided",
                        args.len()
                    ),
                    Some(callee),
                );
            }
            return ValueType::Known(Type::Graph(Box::new(node), Box::new(weight)));
        }
        let return_type = self.resolve_type_annotation(&ret);
        ValueType::Known(return_type)
    }

    /// The `encoding` argument of `tyrus:fs` reads and writes.
    ///
    /// The backend resolves it at compile time, so it has to be a literal and
    /// one the runtime supports. That validation lived only in code generation,
    /// which meant `readFileSync(path, "latin1")` passed `tyrus check` and then
    /// failed the build, the front end has to answer for it instead.
    pub(super) fn check_file_encoding_argument(&mut self, callee: &str, args: &[Expr]) {
        // The author may have aliased the import, so the target is what
        // identifies the function.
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
        // A value of a function type that declares `throws` (a parameter, a
        // local holding a function) has no declaration of its own to read.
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

    /// Whether a call's declared effect reaches its caller as a jump.
    ///
    /// An `async` callee does not throw at its call site: the effect becomes a
    /// rejection of the promise it returns, which the awaiting path delivers to
    /// a `catch` correctly. Only a synchronous callee longjmps, and only that
    /// is what a suspending `try` fails to catch. The return type is the test
    /// rather than the `async` keyword so a native module function, whose
    /// declaration this compiler never sees, is classified the same way.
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

    pub(super) fn check_method_call(
        &mut self,
        object: &Expr,
        method: &str,
        method_span: Option<Span>,
        type_args: &[Type],
        args: &[Expr],
        optional: bool,
    ) -> ValueType {
        // `test.skip(...)`, `it.only(...)`, `describe.skip(...)`: a method on a
        // `tyrus:test` registrar. The registrar is a function and has no other
        // methods, so every member of it is decided here.
        if !optional {
            if let ExprKind::Ident(name) = object.kind() {
                // Checking runs on the names the source wrote, before the
                // loader renames imports to their targets, so an alias like
                // `import { test as check }` is resolved through the imports.
                let target = self
                    .import_targets
                    .get(name)
                    .map(String::as_str)
                    .unwrap_or(name);
                if crate::test::is_registrar_target(target) {
                    let target = target.to_string();
                    // Registrar modifiers bypass the normal function-call
                    // path below, which is where an identifier read would
                    // normally be recorded. Keep the unused-import analysis
                    // accurate for `test.skip`, `it.todo`, and friends.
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
        // `fetch.get(url)`, `fetch.post(url, options)`. The verbs hang off
        // `fetch` rather than being exported on their own, which would put
        // `get` and `post` in the scope of every file that imports one.
        //
        // Guarded on `fetch` not being a local: a program is free to name its
        // own value `fetch`, and if it does, its methods are its own.
        if !optional {
            if let ExprKind::Ident(name) = object.kind() {
                // The import, not a local of the same name: a program is free
                // to name its own value `fetch`, and if it does, its methods
                // are its own.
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
        // `copy()` on a value that owns a buffer, answered once for every type
        // instead of per method table. A named interface keeps its own automatic
        // `copy()` below, which already exists and carries its own rules.
        //
        // The result is a plain value of the same type: a decoration belongs to
        // the field a value was read from, not to the value, so nothing about
        // the source's declaration follows the copy.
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
        // Enum variant constructor: `EnumName.Variant(args)` or `EnumName.Variant`.
        if !optional {
            if let ExprKind::Ident(type_name) = object.kind() {
                if let Some(enum_info) = self.enums.get(type_name).cloned() {
                    if let Some((_, _)) = enum_info.members.iter().find(|(m, _)| m == method) {
                        let member_index = enum_info
                            .members
                            .iter()
                            .position(|(m, _)| m == method)
                            .unwrap();
                        // Check payload arity.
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
        // `process.exit(code)`, `process.cwd()`, and `process.uptime()` are
        // the zero/one-argument process methods.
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
            // The analyzer records an expression node for the receiver of every
            // method call (here `console`). It is not type-checked, so emit a
            // matching expression slot to keep the node/expression zip aligned;
            // otherwise every expression hover after the first `console.log`
            // would be shifted by one.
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
        // `expect(...)` returns a compiler-controlled assertion value whose
        // methods are the `tyrus:test` matchers. Validate them against the
        // catalog instead of resolving the type as an interface, which has no
        // source (and no interface table entry) behind it.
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
        // Every variant of `"active" | "inactive" | "pending"` is a `string`,
        // so the union has every method a `string` has. Without this the
        // receiver stayed the union and every method on it was `E0599`, which
        // made a literal union a value you could hold but not use.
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
        // An array literal carries its elements' value types rather than a
        // settled `Type`, which is what lets `const xs: i64[] = [1, 2]` widen
        // the literals. Method dispatch below matches on `Type::Array`, so a
        // call straight on the literal (`[1, 2, 3].map(...)`) found no method
        // and reported `integer literal[]`. Settling the element type here is
        // the same unification the binding path already performs.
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
        // `x.toString()` on any primitive scalar produces a string.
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
        if let ValueType::Known(Type::Map(key, value)) = &object_ty {
            let (key, value) = (key.as_ref().clone(), value.as_ref().clone());
            let result = self.check_map_method(object, &key, &value, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::Set(element)) = &object_ty {
            let element = element.as_ref().clone();
            let result = self.check_set_method(object, &element, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::BinaryHeap(element)) = &object_ty {
            let element = element.as_ref().clone();
            let result = self.check_binary_heap_method(object, &element, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::BinomialHeap(element)) = &object_ty {
            let element = element.as_ref().clone();
            let result = self.check_binomial_heap_method(object, &element, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::UnionFind(element)) = &object_ty {
            let element = element.as_ref().clone();
            let result = self.check_union_find_method(object, &element, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::Counter(element)) = &object_ty {
            let element = element.as_ref().clone();
            let result = self.check_counter_method(object, &element, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::Deque(element)) = &object_ty {
            let element = element.as_ref().clone();
            let result = self.check_deque_method(object, &element, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::FenwickTree) = &object_ty {
            let result = self.check_fenwick_tree_method(object, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::BubbleSort) = &object_ty {
            let result = self.check_bubble_sort_method(method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::SegmentTree) = &object_ty {
            let result = self.check_segment_tree_method(object, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::SparseTable) = &object_ty {
            let result = self.check_sparse_table_method(object, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::SegmentTreeLazy) = &object_ty {
            let result = self.check_segment_tree_lazy_method(object, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::BitSet) = &object_ty {
            let result = self.check_bit_set_method(object, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::Trie) = &object_ty {
            let result = self.check_trie_method(object, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::SuffixTree) = &object_ty {
            let result = self.check_suffix_tree_method(object, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::Lca) = &object_ty {
            let result = self.check_lca_method(object, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::Hld) = &object_ty {
            let result = self.check_hld_method(object, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::Centroid) = &object_ty {
            let result = self.check_centroid_method(object, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::BloomFilter) = &object_ty {
            let result = self.check_bloom_filter_method(object, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::LinkedList(element)) = &object_ty {
            let element = element.as_ref().clone();
            let result = self.check_linked_list_method(object, &element, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::DoubleLinkedList(element)) = &object_ty {
            let element = element.as_ref().clone();
            let result = self.check_double_linked_list_method(object, &element, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(ty) = &object_ty {
            let (element, type_name) = match ty {
                Type::AvlTree(element) => (Some(element.as_ref().clone()), "AvlTree"),
                Type::RedBlackTree(element) => (Some(element.as_ref().clone()), "RedBlackTree"),
                Type::SplayTree(element) => (Some(element.as_ref().clone()), "SplayTree"),
                Type::Treap(element) => (Some(element.as_ref().clone()), "Treap"),
                _ => (None, ""),
            };
            if let Some(element) = element {
                let result =
                    self.check_ordered_tree_method(object, &element, type_name, method, args);
                return optional_value_type(result, optional_receiver);
            }
        }
        if let ValueType::Known(Type::SortedSet(element)) = &object_ty {
            let element = element.as_ref().clone();
            let result = self.check_sorted_set_method(object, &element, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::SkipList(element)) = &object_ty {
            let element = element.as_ref().clone();
            let result = self.check_skip_list_method(object, &element, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::SortedMap(key, value)) = &object_ty {
            let key = key.as_ref().clone();
            let value = value.as_ref().clone();
            let result = self.check_sorted_map_method(object, &key, &value, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::Graph(node, weight)) = &object_ty {
            let node = node.as_ref().clone();
            let weight = weight.as_ref().clone();
            let result = self.check_graph_method(object, &node, &weight, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let ValueType::Known(Type::Range(element)) = &object_ty {
            let element = element.as_ref().clone();
            let result = self.check_range_method(object, &element, method, args);
            return optional_value_type(result, optional_receiver);
        }
        if let Some(SequenceReceiver {
            element,
            readonly: readonly_receiver,
            fixed_length,
        }) = match &object_ty {
            ValueType::Known(array_ty) => sequence_receiver(array_ty),
            _ => None,
        } {
            let element = &element;
            // A tuple's length is fixed by its type, so no method may grow or
            // shrink it. This is checked before the functional dispatch below,
            // because some mutating methods (`sort`) take the functional path and
            // would otherwise slip through.
            if fixed_length && is_array_mutating_method(method) {
                self.error_at(
                    "E2543",
                    format!(
                        "cannot call mutating method `{method}` on a tuple: its length is fixed"
                    ),
                    object.span,
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
            if is_functional_array_method(method) {
                // `sort` mutates its receiver in place, and this path returns
                // before the mutation gate below ever runs, so a readonly array
                // could be sorted through a `let` binding, which `E0384` does not
                // catch either.
                if readonly_receiver && is_array_mutating_method(method) {
                    self.error_at(
                        "E2540",
                        format!("cannot call mutating method `{method}` on readonly array"),
                        object.span,
                    );
                }
                let result = self.check_functional_array_method(object, element, method, args);
                return optional_value_type(result, optional_receiver);
            }
            if matches!(method, "sortBy" | "sortedBy") {
                let mutates = method == "sortBy";
                if mutates && readonly_receiver {
                    self.error_at(
                        "E2540",
                        format!("cannot call mutating method `{method}` on readonly array"),
                        object.span,
                    );
                }
                if mutates
                    && matches!(object.kind(), ExprKind::Ident(name) if self.lookup(name).is_some_and(|symbol| !symbol.mutable))
                {
                    self.error_at(
                        "E0384",
                        format!("cannot call mutating method `{method}` on immutable array"),
                        object.span,
                    );
                }
                let result = self.check_array_keyed_sort(element, method, args);
                return optional_value_type(result, optional_receiver);
            }
            if method == "count" {
                let result = self.check_array_count(element, args);
                return optional_value_type(result, optional_receiver);
            }
            if matches!(method, "sumBy" | "avgBy") {
                let result = self.check_array_keyed_aggregate(element, method, args);
                return optional_value_type(result, optional_receiver);
            }
            if matches!(method, "toggle" | "toggleAll") {
                let result = self.check_array_toggle(element, method, args);
                return optional_value_type(result, optional_receiver);
            }
            let (minimum, maximum, return_type, mutates) = match method {
                "push" | "unshift" => (0, usize::MAX, Type::Usize, true),
                "pop" | "shift" => (0, 0, Type::Optional(Box::new(element.clone())), true),
                "first" | "last" => (0, 0, Type::Optional(Box::new(element.clone())), false),
                "random" => (0, 0, element.clone(), false),
                "sum" | "product" => {
                    if !is_numeric_type(element) {
                        self.error(
                            "E0277",
                            format!("array method `{method}` requires a numeric element type, found `{element}`"),
                            Some(method),
                        );
                    }
                    (0, 0, element.clone(), false)
                }
                "avg" => {
                    if !is_numeric_type(element) {
                        self.error(
                            "E0277",
                            format!("array method `avg` requires a numeric element type, found `{element}`"),
                            Some(method),
                        );
                    }
                    let average_type = if matches!(transparent_type(element), Type::F128) {
                        Type::F128
                    } else {
                        Type::F64
                    };
                    (0, 0, Type::Optional(Box::new(average_type)), false)
                }
                "rotate" => (1, 1, Type::Array(Box::new(element.clone())), true),
                "splice" => (1, usize::MAX, Type::Array(Box::new(element.clone())), true),
                "reverse" => (0, 0, Type::Array(Box::new(element.clone())), true),
                "at" => (1, 1, Type::Optional(Box::new(element.clone())), false),
                "keys" => (0, 0, Type::Array(Box::new(Type::Usize)), false),
                "values" => (0, 0, Type::Array(Box::new(element.clone())), false),
                "entries" => (
                    0,
                    0,
                    Type::Array(Box::new(Type::Tuple(vec![Type::Usize, element.clone()]))),
                    false,
                ),
                "includes" => (1, 1, Type::Bool, false),
                // `equals` compares two arrays by their elements, with the
                // element equality `includes` and `indexOf` already use. It is
                // restricted to scalar elements because the runtime compares
                // an element kind it does not know byte by byte, which for an
                // array of arrays or of objects would compare addresses and
                // call equal contents different.
                "equals" => {
                    let scalar = is_numeric_type(element)
                        || matches!(
                            transparent_type(element),
                            Type::Str | Type::Bool | Type::Char
                        );
                    if !scalar {
                        self.error(
                            "E0277",
                            format!(
                                "array method `equals` compares arrays of numbers, `boolean`, `char` or `string`, but the elements are `{element}`"
                            ),
                            Some(method),
                        );
                    }
                    (1, 1, Type::Bool, false)
                }
                "indexOf" | "lastIndexOf" => (1, 1, Type::I64, false),
                // An independent duplicate. A decoration lives on the field a
                // value was read from, not on the value, so the copy carries
                // none: it is a plain array from here on.
                "copy" => (0, 0, Type::Array(Box::new(element.clone())), false),
                "slice" => (0, 2, Type::Array(Box::new(element.clone())), false),
                "concat" => (1, 1, Type::Array(Box::new(element.clone())), false),
                "fill" => (1, 3, Type::Array(Box::new(element.clone())), true),
                "copyWithin" => (2, 3, Type::Array(Box::new(element.clone())), true),
                "toReversed" => (0, 0, Type::Array(Box::new(element.clone())), false),
                "shuffle" => (0, 0, Type::Array(Box::new(element.clone())), false),
                "sample" => (1, 2, Type::Array(Box::new(element.clone())), false),
                "with" => (2, 2, Type::Array(Box::new(element.clone())), false),
                "splitAt" => (
                    1,
                    1,
                    Type::Tuple(vec![Type::Array(Box::new(element.clone())); 2]),
                    false,
                ),
                "join" if matches!(element, Type::Str) => (0, 1, Type::Str, false),
                "join" => {
                    self.error(
                        "E0277",
                        "`join` currently requires a `string[]` receiver".to_string(),
                        Some(method),
                    );
                    (0, 1, Type::Str, false)
                }
                _ => {
                    self.error(
                        "E0599",
                        format!(
                            "no method named `{method}` for type `{object_ty_display}`",
                            object_ty_display = object_ty.display()
                        ),
                        Some(method),
                    );
                    for arg in args {
                        self.check_expr(arg);
                    }
                    return ValueType::Error;
                }
            };
            if args.len() < minimum || args.len() > maximum {
                self.error(
                    "E0061",
                    format!("method `{method}` expects {minimum} to {maximum} argument(s), but {} were provided", args.len()),
                    Some(method),
                );
            }
            if mutates {
                // The receiver is what cannot be mutated, so the caret belongs on
                // it rather than on the whole call.
                //
                if readonly_receiver {
                    self.error_at(
                        "E2540",
                        format!("cannot call mutating method `{method}` on readonly array"),
                        object.span,
                    );
                }
                if let ExprKind::Ident(name) = object.kind() {
                    if self.lookup(name).is_some_and(|symbol| !symbol.mutable) {
                        self.error_at(
                            "E0384",
                            format!(
                                "cannot call mutating method `{method}` on immutable array `{name}`"
                            ),
                            object.span,
                        );
                    }
                }
            }
            for (index, arg) in args.iter().enumerate() {
                let actual = self.check_expr(arg);
                let expected = match method {
                    "push" | "unshift" => Some(element.clone()),
                    "splice" if index < 2 => Some(Type::I64),
                    "splice" => Some(element.clone()),
                    "includes" | "indexOf" | "lastIndexOf" | "fill" => {
                        (index == 0).then(|| element.clone())
                    }
                    // `equals` takes the other array, not an element.
                    "equals" => (index == 0).then(|| Type::Array(Box::new(element.clone()))),
                    "at" | "copyWithin" | "rotate" => Some(Type::I64),
                    "concat" => None,
                    "with" => (index == 1).then(|| element.clone()),
                    "sample" if index == 0 => Some(Type::Usize),
                    "sample" => Some(Type::Object(vec![Field {
                        name: "repeat".to_string(),
                        ty: Type::Bool,
                        readonly: false,
                        optional: true,
                        decorators: Vec::new(),
                        span: Span::DUMMY,
                    }])),
                    "join" => Some(Type::Str),
                    _ => None,
                };
                if method == "concat" {
                    self.require_assignable(
                        &Type::Array(Box::new(element.clone())),
                        &actual,
                        method,
                        "E0308",
                    );
                } else if let Some(expected) = expected {
                    self.require_assignable(&expected, &actual, method, "E0308");
                } else {
                    self.require_assignable(&Type::Usize, &actual, method, "E0308");
                }
            }
            if method == "splitAt" {
                if let Some(len) = self.known_array_len(object, &object_ty) {
                    self.check_split_at_bounds(&args[0], len);
                }
            }
            if method == "sample" {
                if let Some(len) = self.known_array_len(object, &object_ty) {
                    self.check_sample_bounds(&args[0], len);
                }
            }
            if matches!(method, "random" | "shuffle") {
                if let Some(len) = self.known_array_len(object, &object_ty) {
                    self.check_random_array_minimum_length(method, object, len);
                }
            }
            return optional_value_type(ValueType::Known(return_type), optional_receiver);
        }
        if let ValueType::Known(Type::Char) = &object_ty {
            let (arity, return_type) = match method {
                "toUpperCase" | "toLowerCase" => (0, Type::Char),
                "isDigit" | "isAlphabetic" | "isAlphanumeric" | "isWhitespace" => (0, Type::Bool),
                "toString" => (0, Type::Str),
                other => {
                    self.error(
                        "E0599",
                        format!(
                            "no method named `{other}` for a `char`; use `toUpperCase`, `toLowerCase`, `isDigit`, `isAlphabetic`, `isAlphanumeric`, `isWhitespace` or `toString`"
                        ),
                        Some(method),
                    );
                    return ValueType::Error;
                }
            };
            if args.len() != arity {
                self.error(
                    "E0061",
                    format!(
                        "`{method}` takes {arity} argument(s), but {} were supplied",
                        args.len()
                    ),
                    Some(method),
                );
            }
            for arg in args {
                self.check_expr(arg);
            }
            return optional_value_type(ValueType::Known(return_type), optional_receiver);
        }
        if let ValueType::Known(Type::Str) = &object_ty {
            let (minimum, maximum, return_type) = match method {
                "charAt" => (1, 1, Type::Str),
                "charCodeAt" => (1, 1, Type::I32),
                "indexOf" => (1, 2, Type::I64),
                "lastIndexOf" => (1, 2, Type::I64),
                "includes" => (1, 1, Type::Bool),
                "startsWith" | "endsWith" => (1, 1, Type::Bool),
                "copy" => (0, 0, Type::Str),
                "slice" => (1, 2, Type::Str),
                "substring" => (1, 2, Type::Str),
                "trim" | "trimStart" | "trimEnd" => (0, 0, Type::Str),
                "toLowerCase" | "toUpperCase" => (0, 0, Type::Str),
                "match" => (
                    1,
                    1,
                    Type::Optional(Box::new(Type::Array(Box::new(Type::Str)))),
                ),
                "search" => (1, 1, Type::I32),
                "split" => (1, 1, Type::Array(Box::new(Type::Str))),
                // The string's Unicode scalar values, in order. Indexing by
                // byte would split a character apart; this does not.
                "chars" => (0, 0, Type::Array(Box::new(Type::Char))),
                // A grapheme cluster is a `string`, not a `char`: it can hold
                // several scalar values, which is the whole point of asking.
                "graphemes" => (0, 0, Type::Array(Box::new(Type::Str))),
                "matchAll" => (
                    1,
                    1,
                    Type::Array(Box::new(Type::Array(Box::new(Type::Str)))),
                ),
                "concat" => (1, usize::MAX, Type::Str),
                "replace" => (2, 2, Type::Str),
                "repeat" => (1, 1, Type::Str),
                "padStart" | "padEnd" => (1, 2, Type::Str),
                // No argument returns the length (mirrors `array.count()`);
                // with one, the number of non-overlapping occurrences of
                // `sub`.
                "count" => (0, 1, Type::Usize),
                // Advanced string utilities.
                "toSlugCase" | "toDashCase" | "toKebabCase" | "toPascalCase" | "toCamelCase"
                | "toSnakeCase" | "stripHtml" | "escapeHtml" | "urlEncode" | "urlDecode" => {
                    (0, 0, Type::Str)
                }
                "truncate" | "truncateEllipsis" => (1, 1, Type::Str),
                _ => {
                    self.error(
                        "E0599",
                        format!("no method named `{method}` for type `string`",),
                        Some(method),
                    );
                    for arg in args {
                        self.check_expr(arg);
                    }
                    return ValueType::Error;
                }
            };
            if args.len() < minimum || args.len() > maximum {
                self.error(
                    "E0061",
                    format!("method `{method}` expects {minimum} to {maximum} argument(s), but {} were provided", args.len()),
                    Some(method),
                );
            }
            if matches!(
                method,
                "charAt"
                    | "charCodeAt"
                    | "indexOf"
                    | "lastIndexOf"
                    | "slice"
                    | "substring"
                    | "repeat"
                    | "padStart"
                    | "padEnd"
                    | "truncate"
                    | "truncateEllipsis"
            ) {
                for (index, arg) in args.iter().enumerate() {
                    let actual = self.check_expr(arg);
                    let expected = match method {
                        "charAt" | "charCodeAt" => Some(Type::Usize),
                        "indexOf" | "lastIndexOf" => {
                            if index == 0 {
                                Some(Type::Str)
                            } else {
                                Some(Type::I64)
                            }
                        }
                        "slice" | "substring" => Some(Type::I64),
                        "includes" | "startsWith" | "endsWith" => Some(Type::Str),
                        "split" => Some(Type::Str),
                        "replace" => Some(Type::Str),
                        "repeat" | "truncate" | "truncateEllipsis" => Some(Type::Usize),
                        "padStart" | "padEnd" => {
                            if index == 0 {
                                Some(Type::Usize)
                            } else {
                                Some(Type::Str)
                            }
                        }
                        "concat" => Some(Type::Str),
                        _ => None,
                    };
                    if let Some(expected) = expected {
                        self.require_assignable(&expected, &actual, method, "E0308");
                    }
                }
            } else {
                for (index, arg) in args.iter().enumerate() {
                    let actual = self.check_expr(arg);
                    let expected = match method {
                        "includes" | "startsWith" | "endsWith" => Some(Type::Str),
                        "match" | "search" => Some(Type::Regex),
                        "split" => {
                            if self.is_assignable(&Type::Regex, &actual) {
                                None
                            } else {
                                Some(Type::Str)
                            }
                        }
                        "replace" => {
                            if index == 0 {
                                if self.is_assignable(&Type::Regex, &actual) {
                                    None
                                } else {
                                    Some(Type::Str)
                                }
                            } else {
                                Some(Type::Str)
                            }
                        }
                        "matchAll" => Some(Type::Regex),
                        "concat" => Some(Type::Str),
                        "padStart" | "padEnd" => {
                            if index == 0 {
                                None
                            } else {
                                Some(Type::Str)
                            }
                        }
                        "count" => Some(Type::Str),
                        _ => None,
                    };
                    if let Some(expected) = expected {
                        self.require_assignable(&expected, &actual, method, "E0308");
                    }
                }
            }
            return optional_value_type(ValueType::Known(return_type), optional_receiver);
        }
        if let ValueType::Known(Type::Regex) = &object_ty {
            let (minimum, maximum, return_type) = match method {
                "test" => (1, 1, Type::Bool),
                "exec" => (
                    1,
                    1,
                    Type::Optional(Box::new(Type::Array(Box::new(Type::Str)))),
                ),
                "execAll" => (
                    1,
                    1,
                    Type::Optional(Box::new(Type::Array(Box::new(Type::Array(Box::new(
                        Type::Str,
                    )))))),
                ),
                "toString" => (0, 0, Type::Str),
                _ => {
                    self.error(
                        "E0599",
                        format!("no method named `{method}` for type `Regex`"),
                        Some(method),
                    );
                    for arg in args {
                        self.check_expr(arg);
                    }
                    return ValueType::Error;
                }
            };
            if args.len() < minimum || args.len() > maximum {
                self.error(
                    "E0061",
                    format!("method `{method}` expects {minimum} to {maximum} argument(s), but {} were provided", args.len()),
                    Some(method),
                );
            }
            for arg in args {
                let actual = self.check_expr(arg);
                let expected = match method {
                    "test" | "exec" | "execAll" => Some(Type::Str),
                    _ => None,
                };
                if let Some(expected) = expected {
                    self.require_assignable(&expected, &actual, method, "E0308");
                }
            }
            return optional_value_type(ValueType::Known(return_type), optional_receiver);
        }
        if matches!(object_ty, ValueType::Known(Type::Named(ref name)) if name == "HttpServer") {
            let return_type = match method {
                "close" | "closed" => Some(Type::Apply {
                    name: "Promise".to_string(),
                    args: vec![Type::Void],
                }),
                "port" => Some(Type::I32),
                _ => None,
            };
            let Some(return_type) = return_type else {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for type `HttpServer`"),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            };
            if !args.is_empty() {
                self.error(
                    "E0061",
                    format!(
                        "`{method}` expects 0 argument(s), but {} were provided",
                        args.len()
                    ),
                    Some(method),
                );
            }
            for arg in args {
                self.check_expr(arg);
            }
            return ValueType::Known(return_type);
        }
        if matches!(object_ty, ValueType::Known(Type::Named(ref name)) if name == "WebSocket") {
            let promise_of = |payload: Type| Type::Apply {
                name: "Promise".to_string(),
                args: vec![payload],
            };
            let (expected, result, rejects) = match method {
                "stream" => (
                    Vec::new(),
                    promise_of(Type::Apply {
                        name: "DuplexStream".to_string(),
                        args: vec![
                            Type::Array(Box::new(Type::U8)),
                            Type::Array(Box::new(Type::U8)),
                        ],
                    }),
                    true,
                ),
                "receive" => (
                    Vec::new(),
                    promise_of(Type::Optional(Box::new(Type::Named(
                        "WebSocketMessage".to_string(),
                    )))),
                    true,
                ),
                "sendText" => (vec![Type::Str], promise_of(Type::Void), true),
                "sendBytes" => (
                    vec![Type::Array(Box::new(Type::U8))],
                    promise_of(Type::Void),
                    true,
                ),
                // A plain close never fails: a peer that already left has
                // closed it. A code or reason can be one the protocol refuses.
                "close" => (vec![Type::I32, Type::Str], promise_of(Type::Void), false),
                "protocol" => (Vec::new(), Type::Str, false),
                "closeCode" => (Vec::new(), Type::Optional(Box::new(Type::I32)), false),
                _ => {
                    self.error(
                        "E0599",
                        format!("no method named `{method}` for type `WebSocket`"),
                        Some(method),
                    );
                    for arg in args {
                        self.check_expr(arg);
                    }
                    return ValueType::Error;
                }
            };
            if method == "receive" && !self.interfaces.contains_key("WebSocketMessage") {
                self.error(
                    "E0412",
                    "cannot find type `WebSocketMessage` in this scope".to_string(),
                    Some(method),
                );
            }
            let minimum = if method == "close" { 0 } else { expected.len() };
            if args.len() < minimum || args.len() > expected.len() {
                self.error(
                    "E0061",
                    if minimum == expected.len() {
                        format!(
                            "`{method}` expects {} argument(s), but {} were provided",
                            expected.len(),
                            args.len()
                        )
                    } else {
                        format!(
                            "`{method}` expects {minimum} to {} argument(s), but {} were provided",
                            expected.len(),
                            args.len()
                        )
                    },
                    Some(method),
                );
            }
            for (index, arg) in args.iter().enumerate() {
                let actual = self.check_expr(arg);
                if let Some(expected) = expected.get(index) {
                    self.require_assignable(expected, &actual, method, "E0308");
                }
            }
            if rejects || (method == "close" && !args.is_empty()) {
                self.check_unhandled_effect(
                    &Type::Named("HttpError".to_string()),
                    &format!("call to `{method}`"),
                    method_span.unwrap_or(object.span),
                    true,
                );
            }
            return optional_value_type(ValueType::Known(result), optional_receiver);
        }
        if matches!(object_ty, ValueType::Known(Type::Named(ref name)) if name == "ChildProcess") {
            let return_type = match method {
                "wait" => Type::Apply {
                    name: "Promise".to_string(),
                    args: vec![Type::I32],
                },
                "kill" => Type::Apply {
                    name: "Promise".to_string(),
                    args: vec![Type::Void],
                },
                _ => {
                    self.error(
                        "E0599",
                        format!("no method named `{method}` for type `ChildProcess`"),
                        Some(method),
                    );
                    for arg in args {
                        self.check_expr(arg);
                    }
                    return ValueType::Error;
                }
            };
            if !args.is_empty() {
                self.error(
                    "E0061",
                    format!(
                        "`{method}` expects 0 argument(s), but {} were provided",
                        args.len()
                    ),
                    Some(method),
                );
            }
            for arg in args {
                self.check_expr(arg);
            }
            return ValueType::Known(return_type);
        }
        if matches!(object_ty, ValueType::Known(Type::Named(ref name)) if name == "HttpRouter") {
            let is_route = matches!(
                method,
                "get"
                    | "post"
                    | "put"
                    | "patch"
                    | "delete"
                    | "head"
                    | "options"
                    | "connect"
                    | "query"
                    | "trace"
            );
            if is_route {
                self.check_http_route_options(method, args);
                return ValueType::Known(Type::Void);
            }
            if method == "ws" {
                self.check_http_websocket_route(args);
                return ValueType::Known(Type::Void);
            }
            if method == "docs" {
                self.check_http_docs(args);
                return ValueType::Known(Type::Void);
            }
            if method == "onResponse" {
                if !self.interfaces.contains_key("HttpAccessLog") {
                    self.error(
                        "E0412",
                        "cannot find type `HttpAccessLog` in this scope".to_string(),
                        Some(method),
                    );
                    for arg in args {
                        self.check_expr(arg);
                    }
                    return ValueType::Error;
                }
                if args.len() != 1 {
                    self.error(
                        "E0061",
                        format!(
                            "`onResponse` expects 1 argument(s), but {} were provided",
                            args.len()
                        ),
                        Some(method),
                    );
                    for arg in args {
                        self.check_expr(arg);
                    }
                    return ValueType::Known(Type::Void);
                }
                let actual = self.check_expr(&args[0]);
                if !matches!(args[0].kind(), ExprKind::Ident(_)) {
                    self.error(
                        "E0308",
                        "HTTP response hooks must be named functions".to_string(),
                        Some("onResponse"),
                    );
                }
                let expected = Type::Function {
                    params: vec![Type::Named("HttpAccessLog".to_string())],
                    ret: Box::new(Type::Void),
                };
                if !self.is_assignable(&expected, &actual) {
                    self.error(
                        "E0308",
                        "HTTP response hooks must accept `HttpAccessLog` and return `void`"
                            .to_string(),
                        Some("onResponse"),
                    );
                }
                return ValueType::Known(Type::Void);
            }
            if method == "cors" && !self.interfaces.contains_key("CorsOptions") {
                self.error(
                    "E0412",
                    "cannot find type `CorsOptions` in this scope".to_string(),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
            if method == "csrf" && !self.interfaces.contains_key("CsrfOptions") {
                self.error(
                    "E0412",
                    "cannot find type `CsrfOptions` in this scope".to_string(),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            }
            // The limit every route counts against unless it declares its own.
            // Set on the router, beside the other two server policies, rather
            // than in the `listen` options: a reader of the router sees
            // everything the server enforces, and `listen` keeps to the address
            // and the connection.
            //
            // Checked structurally rather than against the `RateLimit` name, as
            // a route's own `config.rateLimit` already is. The object is read
            // during compilation and never becomes a value, so requiring the
            // program to import a type it never writes would be friction with
            // nothing behind it.
            if method == "rateLimit" {
                if args.len() != 1 {
                    self.error(
                        "E0061",
                        format!(
                            "`rateLimit` expects 1 argument(s), but {} were provided",
                            args.len()
                        ),
                        Some(method),
                    );
                    for arg in args {
                        self.check_expr(arg);
                    }
                    return ValueType::Known(Type::Void);
                }
                self.check_http_rate_limit(&args[0], "server");
                return ValueType::Known(Type::Void);
            }
            if method == "start" {
                self.check_http_listen(args);
                if !self.interfaces.contains_key("HttpServer") {
                    self.error(
                        "E0412",
                        "cannot find type `HttpServer` in this scope".to_string(),
                        Some(method),
                    );
                    return ValueType::Error;
                }
                self.check_unhandled_effect(
                    &Type::Named("HttpError".to_string()),
                    "call to `start`",
                    method_span.unwrap_or(object.span),
                    true,
                );
                return ValueType::Known(Type::Named("HttpServer".to_string()));
            }
            if method == "listen" {
                self.check_http_listen(args);
                // Binding a port fails for reasons the program can see coming
                // (the address is taken, the port is privileged), so it is a
                // recoverable `HttpError` rather than an abort.
                self.check_unhandled_effect(
                    &Type::Named("HttpError".to_string()),
                    "call to `listen`",
                    method_span.unwrap_or(object.span),
                    true,
                );
                return ValueType::Known(Type::Void);
            }
            let expected = match method {
                "cors" => Some(vec![Type::Named("CorsOptions".to_string())]),
                "csrf" => Some(vec![Type::Named("CsrfOptions".to_string())]),
                "fetchPolicy" => Some(vec![Type::Named("FetchPolicyOptions".to_string())]),
                "trustedProxies" => Some(vec![
                    Type::Array(Box::new(Type::Str)),
                    Type::Optional(Box::new(Type::Str)),
                ]),
                _ => None,
            };
            if method == "trustedProxies" {
                if let Some(arg) = args.first() {
                    self.check_http_trusted_proxy_literals(arg);
                }
                if let Some(arg) = args.get(1) {
                    self.check_http_trusted_proxy_identity_header_literal(arg);
                }
            }
            let Some(expected) = expected else {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for type `HttpRouter`"),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            };
            let minimum = expected
                .iter()
                .rposition(|parameter| !matches!(parameter, Type::Optional(_)))
                .map_or(0, |index| index + 1);
            if args.len() < minimum || args.len() > expected.len() {
                self.error(
                    "E0061",
                    format!(
                        "method `{method}` expects {} to {} argument(s), but {} were provided",
                        minimum,
                        expected.len(),
                        args.len()
                    ),
                    Some(method),
                );
            }
            let expected_len = expected.len();
            for (index, arg) in args.iter().enumerate() {
                // The parameter type has to reach inside the argument, not just
                // meet it afterwards: `app.cors({ methods: ["GET"] })` infers
                // `string[]` on its own, and `CorsOptions` declares a union of
                // method literals, so the two only agree once the expectation
                // reaches the array elements. Limited to the methods whose
                // parameter is a plain named type; the route methods below read
                // the inferred shape of their handler and must keep it.
                let actual = match expected.get(index) {
                    Some(parameter)
                        if matches!(method, "cors" | "csrf" | "fetchPolicy" | "trustedProxies") =>
                    {
                        self.check_expr_as(arg, parameter)
                    }
                    _ => self.check_expr(arg),
                };
                if let Some(expected) = expected.get(index) {
                    if index == expected_len - 1
                        && matches!(
                            method,
                            "get"
                                | "post"
                                | "put"
                                | "patch"
                                | "delete"
                                | "head"
                                | "options"
                                | "connect"
                                | "query"
                                | "trace"
                                | "fallback"
                        )
                        && self.is_legacy_http_schema_handler(&actual)
                    {
                        continue;
                    }
                    self.require_assignable(expected, &actual, method, "E0308");
                }
            }
            return ValueType::Known(Type::Void);
        }
        if matches!(object_ty, ValueType::Known(Type::Named(ref name)) if name == "FSWatcher") {
            let expected: Option<Vec<Type>> = match method {
                "close" => Some(vec![]),
                _ => None,
            };
            let Some(expected) = expected else {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for type `FSWatcher`"),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            };
            let minimum = expected
                .iter()
                .rposition(|parameter| !matches!(parameter, Type::Optional(_)))
                .map_or(0, |index| index + 1);
            if args.len() < minimum || args.len() > expected.len() {
                self.error(
                    "E0061",
                    format!(
                        "method `{method}` expects {} to {} argument(s), but {} were provided",
                        minimum,
                        expected.len(),
                        args.len()
                    ),
                    Some(method),
                );
            }
            for arg in args {
                self.check_expr(arg);
            }
            return optional_value_type(ValueType::Known(Type::Void), optional_receiver);
        }
        if matches!(object_ty, ValueType::Known(Type::Named(ref name)) if name == "HttpClientResponse")
        {
            // `text` and `bytes` are two views of one body that was already
            // read, so neither suspends and neither is a `Promise`. Making them
            // asynchronous would say a wait happens where none does.
            // `json<T>()` reads the body through the same decoder a
            // `T.fromJson(text)` uses, so a response and a string carrying the
            // same document cannot disagree about what it says, and a failure
            // arrives as the same `JsonError` naming the same field.
            if method == "json" {
                return self.check_http_client_response_json(type_args, method, args);
            }
            let expected: Option<Vec<Type>> = match method {
                "status" | "ok" | "text" | "bytes" | "close" => Some(Vec::new()),
                "header" => Some(vec![Type::Str]),
                _ => None,
            };
            let Some(expected) = expected else {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for type `HttpClientResponse`"),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            };
            if args.len() != expected.len() {
                self.error(
                    "E0061",
                    format!(
                        "method `{method}` expects {} argument(s), but {} were provided",
                        expected.len(),
                        args.len()
                    ),
                    Some(method),
                );
            }
            for (index, arg) in args.iter().enumerate() {
                let actual = self.check_expr(arg);
                if let Some(expected) = expected.get(index) {
                    self.require_assignable(expected, &actual, method, "E0308");
                }
            }
            let result = match method {
                "status" => Type::I32,
                "ok" => Type::Bool,
                "text" => Type::Str,
                "bytes" => Type::Array(Box::new(Type::U8)),
                // A header the response did not carry is absent, not empty: a
                // server that sends `x-total: ` and one that sends nothing are
                // different answers.
                "header" => Type::Optional(Box::new(Type::Str)),
                _ => Type::Void,
            };
            return optional_value_type(ValueType::Known(result), optional_receiver);
        }
        if matches!(object_ty, ValueType::Known(Type::Named(ref name)) if name == "HttpClientStreamResponse")
        {
            let expected: Option<Vec<Type>> = match method {
                "status" | "ok" | "stream" | "close" => Some(Vec::new()),
                "header" => Some(vec![Type::Str]),
                _ => None,
            };
            let Some(expected) = expected else {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for type `HttpClientStreamResponse`"),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            };
            if args.len() != expected.len() {
                self.error(
                    "E0061",
                    format!(
                        "method `{method}` expects {} argument(s), but {} were provided",
                        expected.len(),
                        args.len()
                    ),
                    Some(method),
                );
            }
            for (index, arg) in args.iter().enumerate() {
                let actual = self.check_expr(arg);
                if let Some(expected) = expected.get(index) {
                    self.require_assignable(expected, &actual, method, "E0308");
                }
            }
            let result = match method {
                "status" => Type::I32,
                "ok" => Type::Bool,
                "header" => Type::Optional(Box::new(Type::Str)),
                "stream" => Type::Apply {
                    name: "Promise".to_string(),
                    args: vec![Type::Apply {
                        name: "ReadableStream".to_string(),
                        args: vec![Type::Array(Box::new(Type::U8))],
                    }],
                },
                _ => Type::Void,
            };
            return optional_value_type(ValueType::Known(result), optional_receiver);
        }
        if matches!(object_ty, ValueType::Known(Type::Named(ref name)) if name == "TcpStream") {
            let expected = match method {
                "read" => Some(vec![Type::U32, Type::Optional(Box::new(Type::U64))]),
                "write" => Some(vec![
                    Type::Array(Box::new(Type::U8)),
                    Type::Optional(Box::new(Type::U64)),
                ]),
                "shutdown" => Some(Vec::new()),
                "localAddress" => Some(Vec::new()),
                "peerAddress" => Some(Vec::new()),
                "close" => Some(Vec::new()),
                "stream" => Some(Vec::new()),
                _ => None,
            };
            let Some(expected) = expected else {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for type `TcpStream`"),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            };
            let minimum = expected
                .iter()
                .rposition(|parameter| !matches!(parameter, Type::Optional(_)))
                .map_or(0, |index| index + 1);
            if args.len() < minimum || args.len() > expected.len() {
                self.error(
                    "E0061",
                    format!(
                        "method `{method}` expects {} to {} argument(s), but {} were provided",
                        minimum,
                        expected.len(),
                        args.len()
                    ),
                    Some(method),
                );
            }
            for (index, arg) in args.iter().enumerate() {
                let actual = self.check_expr(arg);
                if let Some(expected) = expected.get(index) {
                    self.require_assignable(expected, &actual, method, "E0308");
                }
            }
            let result = match method {
                "read" => Type::Apply {
                    name: "Promise".to_string(),
                    args: vec![Type::Array(Box::new(Type::U8))],
                },
                "write" => Type::Apply {
                    name: "Promise".to_string(),
                    args: vec![Type::U64],
                },
                "shutdown" => Type::Apply {
                    name: "Promise".to_string(),
                    args: vec![Type::Void],
                },
                "localAddress" | "peerAddress" => Type::Str,
                "stream" => Type::Apply {
                    name: "Promise".to_string(),
                    args: vec![Type::Apply {
                        name: "DuplexStream".to_string(),
                        args: vec![
                            Type::Array(Box::new(Type::U8)),
                            Type::Array(Box::new(Type::U8)),
                        ],
                    }],
                },
                _ => Type::Void,
            };
            return optional_value_type(ValueType::Known(result), optional_receiver);
        }
        if matches!(object_ty, ValueType::Known(Type::Named(ref name)) if name == "TcpListener") {
            let expected = match method {
                "accept" => Some(vec![Type::Optional(Box::new(Type::U64))]),
                "localAddress" => Some(Vec::<Type>::new()),
                "close" => Some(Vec::<Type>::new()),
                _ => None,
            };
            let Some(expected) = expected else {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for type `TcpListener`"),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            };
            let minimum = expected
                .iter()
                .rposition(|parameter| !matches!(parameter, Type::Optional(_)))
                .map_or(0, |index| index + 1);
            if args.len() < minimum || args.len() > expected.len() {
                self.error(
                    "E0061",
                    format!(
                        "method `{method}` expects {} to {} argument(s), but {} were provided",
                        minimum,
                        expected.len(),
                        args.len()
                    ),
                    Some(method),
                );
            }
            for arg in args {
                self.check_expr(arg);
            }
            let result = match method {
                "accept" => Type::Apply {
                    name: "Promise".to_string(),
                    args: vec![Type::Named("TcpStream".to_string())],
                },
                "localAddress" => Type::Str,
                _ => Type::Void,
            };
            return optional_value_type(ValueType::Known(result), optional_receiver);
        }
        if matches!(object_ty, ValueType::Known(Type::Named(ref name)) if name == "UdpSocket") {
            let expected = match method {
                "sendTo" => Some(vec![
                    Type::Array(Box::new(Type::U8)),
                    Type::Str,
                    Type::Optional(Box::new(Type::U64)),
                ]),
                "receiveFrom" => Some(vec![Type::U32, Type::Optional(Box::new(Type::U64))]),
                "setBroadcast" => Some(vec![Type::Bool]),
                "setTtl" => Some(vec![Type::U32]),
                "localAddress" => Some(Vec::new()),
                "close" => Some(Vec::new()),
                _ => None,
            };
            let Some(expected) = expected else {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for type `UdpSocket`"),
                    Some(method),
                );
                for arg in args {
                    self.check_expr(arg);
                }
                return ValueType::Error;
            };
            let minimum = expected
                .iter()
                .rposition(|parameter| !matches!(parameter, Type::Optional(_)))
                .map_or(0, |index| index + 1);
            if args.len() < minimum || args.len() > expected.len() {
                self.error(
                    "E0061",
                    format!(
                        "method `{method}` expects {} to {} argument(s), but {} were provided",
                        minimum,
                        expected.len(),
                        args.len()
                    ),
                    Some(method),
                );
            }
            for (index, arg) in args.iter().enumerate() {
                let actual = self.check_expr(arg);
                if let Some(expected) = expected.get(index) {
                    self.require_assignable(expected, &actual, method, "E0308");
                }
            }
            let result = match method {
                "sendTo" => Type::Apply {
                    name: "Promise".to_string(),
                    args: vec![Type::U64],
                },
                "receiveFrom" => Type::Apply {
                    name: "Promise".to_string(),
                    args: vec![Type::Named("UdpPacket".to_string())],
                },
                "setBroadcast" | "setTtl" => Type::Apply {
                    name: "Promise".to_string(),
                    args: vec![Type::Void],
                },
                "localAddress" => Type::Str,
                _ => Type::Void,
            };
            return optional_value_type(ValueType::Known(result), optional_receiver);
        }
        if let Some(reply_result) =
            self.check_http_reply_method(&object_ty, method, args, optional_receiver)
        {
            return reply_result;
        }
        if matches!(&object_ty, ValueType::Known(Type::Named(name)) if name == "DigestNamespace")
            && method == "md5"
        {
            self.warning_at(
                "E3278",
                "`digest.md5` is cryptographically broken and must be restricted to legacy compatibility".to_string(),
                method_span.unwrap_or(object.span),
            );
        }
        // A field whose type is a function may be called directly
        // (`obj.onClick(x)`), not only through an intermediate variable.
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
            let mut substitutions = HashMap::new();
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
                    // Anchor the mismatch on the argument, not on the call.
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
                        // Contextual typing, as a declaration gets: a literal
                        // argument is checked against the parameter's type, so
                        // `16` satisfies `2 | 8 | 10 | 16` instead of widening to
                        // `integer literal` and failing the comparison.
                        let actual = self.check_expr_as(arg, expected);
                        // Anchor a mismatch on the argument that does not fit,
                        // not on the whole call around it.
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

    /// Validate `test.skip(name, fn)`, `test.only(name, fn)`, `test.todo(name)`,
    /// `describe.skip(name, fn)` and `describe.only(name, fn)`, and their `it`
    /// spellings. The name must be a `string`; the callback is analyzed like
    /// the callback of the plain registrar, so a skipped test still has to
    /// compile.
    pub(super) fn check_test_modifier_call(
        &mut self,
        target: &str,
        method: &str,
        method_span: Option<Span>,
        args: &[Expr],
    ) -> ValueType {
        use crate::test::{
            registrar_display, test_modifier, TestModifier, UNIMPLEMENTED_MODIFIERS,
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
                format!("pass a name and a callback, as in `{owner}.{method}(\"name\", () => {{ ... }})`")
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
            // The callback takes one case, so it is checked against the element
            // type of the cases: a parameter left unannotated is inferred from
            // there rather than reported as needing an annotation.
            // An array literal comes back as `ValueType::Array`, an annotated
            // one as `Known(Type::Array)`; the conversion normalizes both, and
            // answers `None` for a type the checker could not work out, where a
            // second diagnostic would only repeat the first.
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
            // The cases are unrolled when the program is compiled, so they have
            // to be written out. Saying so here, on the argument itself, beats
            // the code generator saying it later without a place to point at.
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

    /// Whether `expr` is a call to a `spawn`-shaped generic function (see
    /// `is_spawn_shaped`), used to flag `await spawn(...)` and `await
    /// spawn(...).join()` as `E3031`. A read-only
    /// `lookup`, not `read_symbol`: this only peeks at the callee's type to
    /// classify the call shape, and must not report an unrelated
    /// undeclared-identifier error as a side effect if the name happens not
    /// to resolve.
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
                    // The argument's own span, for the same reason.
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
