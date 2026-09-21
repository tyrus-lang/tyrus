use super::*;

impl TypeChecker {
    pub(super) fn check_stmt(&mut self, statement: &Stmt) {
        self.span_stack.push(statement.span);
        self.check_stmt_kind(statement);
        self.span_stack.pop();
    }

    pub(super) fn check_stmt_kind(&mut self, statement: &Stmt) {
        match statement.kind() {
            StmtKind::VarDecl {
                mutable,
                name,
                ty,
                value,
                onfail,
            } => {
                // Taken before anything else so it is consumed exactly once,
                // by the declaration the `for` arm parked it for.
                let index_hint = self.for_index_hint.take();
                self.reject_bare_literal_annotation(ty, Some(name));
                let anchor = self.current_span().unwrap_or(statement.span);
                self.check_type_name(ty, anchor);
                let Some(value) = value else {
                    // Deferred initialization (`let x: T;`): declare with the
                    // annotated type. The definite-assignment pass guarantees it
                    // is assigned before any read.
                    let resolved_ty = match ty {
                        Type::Named(alias) => {
                            self.type_aliases.get(alias).cloned().unwrap_or(ty.clone())
                        }
                        _ => ty.clone(),
                    };
                    self.declare(
                        name,
                        Symbol {
                            ty: ValueType::known(&resolved_ty),
                            mutable: *mutable,
                            kind: SymbolKind::Variable,
                            used: false,
                            array_len: None,
                        },
                    );
                    self.record_constant_integer(name, *mutable, None);
                    return;
                };
                // Without an annotation, check the initializer with no expected
                // type so literals keep their natural type (a string/boolean
                // literal would otherwise coerce to the `Infer` placeholder).
                // The one exception is a `for` counter, whose type the loop
                // condition already decided (`for_index_hint`).
                let expected_ty = (!matches!(ty, Type::Infer))
                    .then(|| self.resolve_type_annotation(ty))
                    .or(index_hint);
                // A direct call with one declared exception effect is protected
                // by `onfail` just as it would be by a one-arm `try`/`catch`.
                // Register that temporary catch before checking the expression
                // so the ordinary effect checker does not report an unhandled
                // throw before the contextual handler has a chance to consume
                // it.
                let onfail_exception = onfail
                    .as_ref()
                    .and_then(|_| self.direct_onfail_exception(value));
                if let Some(exception) = &onfail_exception {
                    // The suspension flags are pushed with the catch type so the
                    // three handler stacks stay indexable in lockstep. `onfail`
                    // runs no `await` of its own on either side.
                    self.try_catch_type.push(exception.clone());
                    self.try_body_suspends.push(false);
                    self.try_catch_suspends.push(false);
                    self.try_finally_suspends.push(false);
                }
                let actual = match expected_ty.as_ref() {
                    Some(expected) => self.check_expr_as(value, expected),
                    None => self.check_expr(value),
                };
                if onfail_exception.is_some() {
                    self.try_finally_suspends.pop();
                    self.try_catch_suspends.pop();
                    self.try_body_suspends.pop();
                    self.try_catch_type.pop();
                }
                let actual = if let Some(onfail) = onfail {
                    self.check_onfail(name, onfail, actual, onfail_exception)
                } else {
                    actual
                };
                let resolved_ty = expected_ty
                    .unwrap_or_else(|| self.resolve_declared_type(name, ty, value, &actual));
                self.require_assignable_on_declaration(&resolved_ty, &actual, name, "E0308");
                self.require_integer_literal_fits(&resolved_ty, value);
                if matches!(ty, Type::Infer) {
                    if let ExprKind::ObjectLit(fields) = value.kind() {
                        self.validate_object_literal_decorators(&resolved_ty, fields);
                    }
                }
                let kind = if matches!(actual, ValueType::Known(Type::Function { .. })) {
                    SymbolKind::Function
                } else {
                    SymbolKind::Variable
                };
                if is_mutex_guard_typed(&resolved_ty) || is_rwlock_guard_typed(&resolved_ty) {
                    self.mark_mutex_guard_local(name);
                }
                // Record a statically known length (array literal, or a length-
                // preserving method on another known-length array). It is kept up
                // to date as the binding is mutated.
                let array_len = self.initial_array_len(&resolved_ty, value);
                self.declare(
                    name,
                    Symbol {
                        ty: ValueType::known(&resolved_ty),
                        mutable: *mutable,
                        kind,
                        used: false,
                        array_len,
                    },
                );
                self.record_constant_integer(name, *mutable, Some(value));
            }
            StmtKind::ArrayDestructure {
                mutable,
                bindings,
                value,
            } => {
                let actual = self.check_expr(value);
                if let ValueType::Known(Type::Tuple(elements)) = &actual {
                    for (index, binding) in bindings.iter().enumerate() {
                        let Some(element_ty) = elements.get(index).cloned() else {
                            self.error(
                                "E2493",
                                format!(
                                    "tuple type of length {} has no element at index {index}",
                                    elements.len()
                                ),
                                Some(&binding.name),
                            );
                            continue;
                        };
                        let binding_type = binding.ty.clone();
                        let resolved = if matches!(binding_type, Type::Infer) {
                            element_ty.clone()
                        } else {
                            self.require_assignable(
                                &binding_type,
                                &ValueType::known(&element_ty),
                                &binding.name,
                                "E0308",
                            );
                            binding_type
                        };
                        // Report the inferred binding type so the analyzer can
                        // show it on hover (the destructuring has no annotation).
                        if matches!(binding.ty, Type::Infer) {
                            self.contextual_parameters.push(InferredParameter {
                                name: binding.name.clone(),
                                ty: resolved.clone(),
                            });
                        }
                        self.declare(
                            &binding.name,
                            Symbol {
                                ty: ValueType::known(&resolved),
                                mutable: *mutable || binding.mutable,
                                kind: SymbolKind::Variable,
                                used: false,
                                array_len: None,
                            },
                        );
                    }
                    return;
                }
                let element_ty = match &actual {
                    ValueType::Known(Type::Array(element)) => Some(element.as_ref().clone()),
                    ValueType::Known(Type::Readonly(inner)) => match inner.as_ref() {
                        Type::Array(element) => Some(element.as_ref().clone()),
                        _ => None,
                    },
                    ValueType::Array(values) => infer_array_element_type(values),
                    _ => None,
                };
                match element_ty {
                    Some(element_ty) => {
                        for binding in bindings.iter() {
                            let binding_type = binding.ty.clone();
                            let resolved = if matches!(binding_type, Type::Infer) {
                                element_ty.clone()
                            } else {
                                self.require_assignable(
                                    &binding_type,
                                    &ValueType::known(&element_ty),
                                    &binding.name,
                                    "E0308",
                                );
                                binding_type
                            };
                            self.declare(
                                &binding.name,
                                Symbol {
                                    ty: ValueType::known(&resolved),
                                    mutable: *mutable,
                                    kind: SymbolKind::Variable,
                                    used: false,
                                    array_len: None,
                                },
                            );
                        }
                    }
                    None => match &actual {
                        ValueType::Error | ValueType::Unknown => {
                            for binding in bindings {
                                self.declare(
                                    &binding.name,
                                    Symbol {
                                        ty: ValueType::Unknown,
                                        mutable: *mutable,
                                        kind: SymbolKind::Variable,
                                        used: false,
                                        array_len: None,
                                    },
                                );
                            }
                        }
                        other => {
                            self.error(
                                "E0308",
                                format!("cannot destructure array from type `{}`", other.display()),
                                expression_subject(value),
                            );
                        }
                    },
                }
            }
            StmtKind::ObjectDestructure {
                mutable,
                bindings,
                value,
            } => {
                let actual = self.check_expr(value);
                match &actual {
                    ValueType::Object(fields) => {
                        for binding in bindings {
                            let field_type = fields
                                .iter()
                                .find(|(name, _)| name == &binding.name)
                                .map(|(_, ty)| ty.clone())
                                .unwrap_or(ValueType::Unknown);
                            let binding_type = binding.ty.clone();
                            let resolved = if matches!(binding_type, Type::Infer) {
                                match &field_type {
                                    ValueType::Known(ty) => ty.clone(),
                                    _ => {
                                        self.error(
                                            "E0425",
                                            format!(
                                                "cannot destructure field `{}` from object literal",
                                                binding.name
                                            ),
                                            Some(&binding.name),
                                        );
                                        Type::Void
                                    }
                                }
                            } else {
                                self.require_assignable(
                                    &binding_type,
                                    &field_type,
                                    &binding.name,
                                    "E0308",
                                );
                                binding_type
                            };
                            self.contextual_parameters.push(InferredParameter {
                                name: binding.name.clone(),
                                ty: resolved.clone(),
                            });
                            self.declare(
                                &binding.name,
                                Symbol {
                                    ty: ValueType::known(&resolved),
                                    mutable: *mutable,
                                    kind: SymbolKind::Variable,
                                    used: false,
                                    array_len: None,
                                },
                            );
                        }
                    }
                    ValueType::Known(Type::Named(name)) => {
                        let name_str = name.clone();
                        let field_map = {
                            let iface = self.interfaces.get(name);
                            iface
                                .map(|f| {
                                    f.iter()
                                        .map(|f| (f.name.clone(), field_value_type(f)))
                                        .collect::<std::collections::HashMap<String, Type>>()
                                })
                                .unwrap_or_default()
                        };
                        for binding in bindings {
                            let field_type =
                                field_map.get(&binding.name).cloned().unwrap_or(Type::Void);
                            if matches!(field_type, Type::Void) {
                                self.error(
                                    "E0425",
                                    format!(
                                        "cannot destructure field `{}` from type `{name_str}`",
                                        binding.name
                                    ),
                                    Some(&binding.name),
                                );
                            }
                            let binding_type = binding.ty.clone();
                            let resolved = if matches!(binding_type, Type::Infer) {
                                field_type
                            } else {
                                self.require_assignable(
                                    &binding_type,
                                    &ValueType::known(&field_type),
                                    &binding.name,
                                    "E0308",
                                );
                                binding_type
                            };
                            if !matches!(resolved, Type::Void) {
                                self.contextual_parameters.push(InferredParameter {
                                    name: binding.name.clone(),
                                    ty: resolved.clone(),
                                });
                            }
                            self.declare(
                                &binding.name,
                                Symbol {
                                    ty: ValueType::known(&resolved),
                                    mutable: *mutable,
                                    kind: SymbolKind::Variable,
                                    used: false,
                                    array_len: None,
                                },
                            );
                        }
                    }
                    ValueType::Known(Type::Object(fields)) => {
                        let from_process_env = self.is_process_env(value);
                        for binding in bindings {
                            let field = fields
                                .iter()
                                .find(|candidate| candidate.name == binding.name)
                                .cloned();
                            let Some(field_type) = field.as_ref().map(field_value_type) else {
                                if from_process_env {
                                    // Anchor on the binding in the destructuring
                                    // pattern, not a later use of the same name.
                                    self.error_on_declaration(
                                        "E3141",
                                        format!(
                                            "environment variable `{}` is not declared in the env file",
                                            binding.name
                                        ),
                                        Some(&binding.name),
                                    );
                                } else {
                                    self.error(
                                        "E0425",
                                        format!(
                                            "cannot destructure field `{}` from object type",
                                            binding.name
                                        ),
                                        Some(&binding.name),
                                    );
                                }
                                self.declare(
                                    &binding.name,
                                    Symbol {
                                        ty: ValueType::Unknown,
                                        mutable: *mutable,
                                        kind: SymbolKind::Variable,
                                        used: false,
                                        array_len: None,
                                    },
                                );
                                continue;
                            };
                            let binding_type = binding.ty.clone();
                            let resolved = if matches!(binding_type, Type::Infer) {
                                field_type
                            } else {
                                self.require_assignable(
                                    &binding_type,
                                    &ValueType::known(&field_type),
                                    &binding.name,
                                    "E0308",
                                );
                                binding_type
                            };
                            // Record the resolved type so an omitted annotation
                            // is surfaced (hover/inlay) instead of `<inferred>`.
                            self.contextual_parameters.push(InferredParameter {
                                name: binding.name.clone(),
                                ty: resolved.clone(),
                            });
                            self.declare(
                                &binding.name,
                                Symbol {
                                    ty: ValueType::known(&resolved),
                                    mutable: *mutable,
                                    kind: SymbolKind::Variable,
                                    used: false,
                                    array_len: None,
                                },
                            );
                            if let Some(field) = field {
                                self.declare_validator_facts(
                                    &binding.name,
                                    facts_from_decorators(&field.decorators),
                                );
                            }
                        }
                    }
                    ValueType::Error | ValueType::Unknown => {
                        for binding in bindings {
                            self.declare(
                                &binding.name,
                                Symbol {
                                    ty: ValueType::Unknown,
                                    mutable: *mutable,
                                    kind: SymbolKind::Variable,
                                    used: false,
                                    array_len: None,
                                },
                            );
                        }
                    }
                    other => {
                        self.error(
                            "E0308",
                            format!("cannot destructure object from type `{}`", other.display()),
                            expression_subject(value),
                        );
                    }
                }
            }
            StmtKind::Assign { name, op, value } => {
                let target = self.lookup(name).cloned();
                let Some(target) = target else {
                    self.error(
                        "E0425",
                        format!("cannot assign to undeclared identifier `{name}`"),
                        Some(name),
                    );
                    self.check_expr(value);
                    return;
                };
                if !target.mutable {
                    self.error(
                        "E0384",
                        format!("cannot assign to immutable variable `{name}`"),
                        Some(name),
                    );
                }
                let actual = self.check_expr(value);
                let ValueType::Known(target_ty) = &target.ty else {
                    return;
                };
                if matches!(op, crate::ast::AssignOp::Assign) {
                    self.require_assignable(target_ty, &actual, name, "E0308");
                    let target_ty = target_ty.clone();
                    self.require_integer_literal_fits(&target_ty, value);
                } else {
                    self.check_compound_assignment(name, target_ty, &actual, op);
                }
                // A straight-line reassignment to a known-length value retains a
                // tracked length; a conditional one (or a non-literal value)
                // clears it.
                let new_len = if self.is_length_volatile() {
                    None
                } else {
                    self.initial_array_len(target_ty, value)
                };
                self.set_array_len(name, new_len);
            }
            StmtKind::IndexAssign { name, index, value } => {
                let target = self.lookup(name).cloned();
                let Some(target) = target else {
                    self.error(
                        "E0425",
                        format!("cannot assign to undeclared identifier `{name}`"),
                        Some(name),
                    );
                    self.check_expr(index);
                    self.check_expr(value);
                    return;
                };
                if !target.mutable {
                    self.error(
                        "E0384",
                        format!("cannot assign through immutable `{name}`"),
                        Some(name),
                    );
                }
                // `row["name"] = v` is `row.name = v`: the key is written in
                // the source, so it names a field rather than a run-time slot.
                // Only a literal key on a struct receiver, the same pair of
                // conditions the read form uses.
                if let ExprKind::StrLit(field) = index.kind() {
                    if self.is_struct_like(&target.ty) {
                        let field_ty = self.check_field_on_value(target.ty.clone(), field);
                        if let ValueType::Known(expected) = field_ty {
                            let actual = self.check_expr_as(value, &expected);
                            self.require_assignable(&expected, &actual, field, "E0308");
                        } else {
                            self.check_expr(value);
                        }
                        return;
                    }
                }
                // A dynamic map is keyed by string; every other indexable type
                // (arrays, tuples) is keyed by an integer.
                if let ValueType::Known(Type::Map(key_ty, value_ty)) = &target.ty {
                    let key_ty = key_ty.as_ref().clone();
                    let value_ty = value_ty.as_ref().clone();
                    let index_ty = self.check_expr_as(index, &key_ty);
                    self.require_assignable(&key_ty, &index_ty, name, "E0308");
                    let actual = self.check_expr_as(value, &value_ty);
                    self.require_assignable(&value_ty, &actual, name, "E0308");
                    return;
                }
                let index_ty = self.check_expr(index);
                if !matches!(index_ty, ValueType::IntegerLiteral)
                    && !matches!(index_ty, ValueType::Known(ref ty) if is_integer_type(transparent_type(ty)))
                {
                    self.error(
                        "E0277",
                        format!(
                            "array index must be an integer, found `{}`",
                            index_ty.display()
                        ),
                        expression_subject(index),
                    );
                }
                let actual = self.check_expr(value);
                match target.ty {
                    ValueType::Known(Type::Array(element)) => {
                        self.require_assignable(&element, &actual, name, "E0308");
                    }
                    ValueType::Known(Type::Tuple(elements)) => {
                        // A tuple position has a fixed type, so the index must be a
                        // literal; `tuple_index_type` validates that and the bounds.
                        if let ValueType::Known(element) = tuple_index_type(&elements, index, self)
                        {
                            self.require_assignable(&element, &actual, name, "E0308");
                        }
                    }
                    ValueType::Known(Type::Readonly(inner))
                        if matches!(inner.as_ref(), Type::Array(_) | Type::Tuple(_)) =>
                    {
                        self.error(
                            "E2540",
                            format!("cannot assign through readonly `{name}`"),
                            Some(name),
                        );
                    }
                    other => self.error(
                        "E0608",
                        format!("cannot index into type `{}`", other.display()),
                        Some(name),
                    ),
                }
            }
            StmtKind::FieldAssign {
                object,
                field,
                op,
                value,
            } => {
                // A `const` binding is deeply immutable, so mutating a field
                // through it is rejected exactly like an indexed assignment,
                // except `guard.value` on a `MutexGuard<T>`: the guard is a
                // handle to a lock, not the protected value itself, so its
                // own `const`/`let` binding is orthogonal to whether the
                // value it guards may be mutated (the same way Rust's own
                // `MutexGuard` permits `*guard = x` regardless of whether the
                // guard binding itself is `mut`). This is also the shape the
                // roadmap's own example uses: `const guard = await m.lock();
                // guard.value += 1;`.
                if let Some(root) = crate::ast::place_root_ident(object) {
                    // `RwWriteGuard<T>.value` gets the same exemption as
                    // `MutexGuard<T>.value` above, for the same reason,
                    // but `RwReadGuard<T>.value` deliberately does NOT: a
                    // read guard's whole purpose is read-only access, so
                    // `field_is_readonly` rejects an assignment through it
                    // below regardless of this exemption.
                    let is_mutex_guard_value = field == "value"
                        && self.lookup(root).is_some_and(|sym| {
                            matches!(&sym.ty, ValueType::Known(ty) if is_mutex_guard_typed(ty) || is_rwlock_write_guard_typed(ty))
                        });
                    if !is_mutex_guard_value {
                        match self.lookup(root) {
                            None => {
                                self.error(
                                    "E0425",
                                    format!("cannot assign to undeclared identifier `{root}`"),
                                    Some(root),
                                );
                                self.check_expr(value);
                                return;
                            }
                            Some(sym) if !sym.mutable => {
                                self.error(
                                    "E0384",
                                    format!("cannot assign through immutable `{root}`"),
                                    Some(root),
                                );
                            }
                            _ => {}
                        }
                    }
                }

                let object_ty = self.check_expr(object);

                // The whole receiver is deeply readonly: no reachable field may
                // be mutated through it.
                if let ValueType::Known(Type::Readonly(_)) = &object_ty {
                    self.error(
                        "E2541",
                        format!("cannot assign to `{field}` through a readonly value"),
                        Some(field),
                    );
                    self.check_expr(value);
                    return;
                }

                // The field itself is declared `readonly` on its interface, so it
                // cannot be reassigned even when the receiver is mutable.
                if self.field_is_readonly(&object_ty, field) {
                    self.error(
                        "E2542",
                        format!("cannot assign to readonly property `{field}`"),
                        Some(field),
                    );
                    self.check_expr(value);
                    return;
                }

                // Ordinary field assignment: `check_field_on_value` resolves the
                // field type and reports an unknown field, then the value must be
                // assignable to it.
                let field_ty = self.check_field_on_value(object_ty.clone(), field);
                if let ValueType::Known(field_ty) = field_ty {
                    let actual = self.check_expr(value);
                    if matches!(op, crate::ast::AssignOp::Assign) {
                        self.require_assignable(&field_ty, &actual, field, "E0308");
                        self.require_integer_literal_fits(&field_ty, value);
                    } else {
                        self.check_compound_assignment(field, &field_ty, &actual, op);
                    }
                } else {
                    self.check_expr(value);
                }
                self.check_assigned_field_decorators(&object_ty, field, value);
            }
            StmtKind::Return(value) => {
                if self.in_finalizer() {
                    self.error(
                        "E0D02",
                        format!(
                            "`return` cannot appear inside a `{}` body",
                            self.active_finalizer_name().unwrap_or("defer")
                        ),
                        Some("return"),
                    );
                }
                let expected = self.expected_return.clone();
                match (expected, value) {
                    (None, _) => self.error(
                        "E0572",
                        "return statement outside a function".to_string(),
                        None,
                    ),
                    (Some(Type::Void), None) => {}
                    (Some(Type::Void), Some(expr)) => {
                        let actual = self.check_expr(expr);
                        if !matches!(actual, ValueType::Known(Type::Void) | ValueType::Error) {
                            self.error(
                                "E0069",
                                "a void function cannot return a value".to_string(),
                                None,
                            );
                        }
                    }
                    (Some(Type::Infer), Some(expr)) => {
                        let actual = self.check_expr(expr);
                        if let Some(returns) = self.inferred_returns.last_mut() {
                            returns.push(actual);
                        }
                    }
                    (Some(Type::Infer), None) => {
                        if let Some(returns) = self.inferred_returns.last_mut() {
                            returns.push(ValueType::Known(Type::Void));
                        }
                    }
                    (Some(Type::Result { success, error }), Some(expr)) => {
                        if let ExprKind::FnCall {
                            callee,
                            args,
                            type_args,
                        } = expr.kind()
                        {
                            if matches!(callee.as_str(), "Ok" | "Err") {
                                let target = if callee == "Ok" {
                                    success.as_ref()
                                } else {
                                    error.as_ref()
                                };
                                if callee == "Ok"
                                    && type_args.is_empty()
                                    && args.is_empty()
                                    && matches!(target, Type::Void)
                                {
                                    return;
                                }
                                if !type_args.is_empty() || args.len() != 1 {
                                    self.error(
                                        "E3070",
                                        format!("`{callee}` requires exactly one payload argument, except `Ok()` for `Result<void, E>`"),
                                        Some(callee),
                                    );
                                    return;
                                }
                                let actual = self.check_expr(&args[0]);
                                let actual_ty = value_type_to_type(&actual);
                                let exact = actual_ty.as_ref().is_some_and(|ty| {
                                    ty == target
                                        || matches!(
                                            (&actual, target),
                                            (ValueType::IntegerLiteral, Type::I32)
                                                | (ValueType::NegativeIntegerLiteral, Type::I32)
                                                | (ValueType::FloatLiteral, Type::F64)
                                        )
                                });
                                if !exact && !matches!(actual, ValueType::Error) {
                                    self.error(
                                        "E0308",
                                        format!("`{callee}` payload must have exactly type `{target}`, found `{}`", actual.display()),
                                        expression_subject(&args[0]),
                                    );
                                }
                                return;
                            }
                        }
                        let actual = self.check_expr(expr);
                        let actual_ty = value_type_to_type(&actual);
                        if let Some(Type::Result {
                            success: actual_success,
                            error: actual_error,
                        }) = actual_ty.as_ref()
                        {
                            if actual_success.as_ref() == success.as_ref()
                                && actual_error.as_ref() == error.as_ref()
                            {
                                return;
                            }
                        }
                        let success_match = actual_ty.as_ref().is_some_and(|ty| {
                            ty == success.as_ref()
                                || matches!(
                                    (&actual, success.as_ref()),
                                    (ValueType::IntegerLiteral, Type::I32)
                                        | (ValueType::NegativeIntegerLiteral, Type::I32)
                                        | (ValueType::FloatLiteral, Type::F64)
                                )
                        });
                        let error_match = actual_ty.as_ref().is_some_and(|ty| {
                            ty == error.as_ref()
                                || matches!(
                                    (&actual, error.as_ref()),
                                    (ValueType::IntegerLiteral, Type::I32)
                                        | (ValueType::NegativeIntegerLiteral, Type::I32)
                                        | (ValueType::FloatLiteral, Type::F64)
                                )
                        });
                        if !matches!(actual, ValueType::Error) {
                            let (code, constructor, payload) = if success_match && !error_match {
                                ("result-return-requires-ok", "Ok", success.as_ref())
                            } else if error_match && !success_match {
                                ("result-return-requires-err", "Err", error.as_ref())
                            } else if success_match && error_match {
                                self.error_at_with_help(
                                    "E3074",
                                    format!(
                                        "a `Result<{success}, {error}>` return must use `Ok(...)` or `Err(...)`; found `{}`",
                                        actual.display()
                                    ),
                                    expr.span,
                                    vec![
                                        format!("wrap this `{success}` value in `Ok(...)`"),
                                        format!("wrap this `{error}` value in `Err(...)`"),
                                    ],
                                );
                                return;
                            } else {
                                self.error(
                                    "E0308",
                                    format!(
                                        "return value `{}` does not exactly match success type `{}` or error type `{}`",
                                        actual.display(), success, error
                                    ),
                                    Some("return"),
                                );
                                return;
                            };
                            self.error_at_with_help(
                                code,
                                format!("a `Result<{success}, {error}>` return must use `{constructor}(...)`; found `{}`", actual.display()),
                                expr.span,
                                vec![format!("wrap this `{payload}` value in `{constructor}(...)`")],
                            );
                        }
                    }
                    (Some(Type::Result { success, error }), None)
                        if matches!(success.as_ref(), Type::Void) =>
                    {
                        self.error_at_with_help(
                            "E3075",
                            format!(
                                "a `Result<{success}, {error}>` return must use `Ok()` instead of a bare return"
                            ),
                            statement.span,
                            vec!["replace `return;` with `return Ok();`".to_string()],
                        );
                    }
                    (Some(expected), Some(expr)) => {
                        // Check against the declared return type so literals coerce
                        // to it (e.g. `return false` to a `false` literal member of
                        // a union), matching how variable annotations coerce.
                        let actual = self.check_expr_as(expr, &expected);
                        let code = if self.async_function_stack.last().copied().unwrap_or(false) {
                            "E3296"
                        } else {
                            "E0308"
                        };
                        self.span_stack.push(expr.span);
                        let direct_promise_payload = if code == "E3296" {
                            match &actual {
                                ValueType::Known(actual_ty) => promise_payload(actual_ty),
                                _ => None,
                            }
                        } else {
                            None
                        };
                        let assignable = self.is_assignable(&expected, &actual)
                            || direct_promise_payload.is_some_and(|payload| {
                                self.is_assignable(&expected, &ValueType::Known(payload.clone()))
                            });
                        if code == "E3296"
                            && !assignable
                            && (self.missing_object_field(&expected, &actual).is_some()
                                || self.excess_object_field(&expected, &actual).is_some())
                        {
                            // A literal missing or adding a field says which one,
                            // the same as a synchronous `return` does.
                            self.require_assignable(&expected, &actual, "return", code);
                        } else if code == "E3296" && !assignable {
                            let expected_subject = expected.to_string();
                            self.error(
                                code,
                                format!(
                                    "async return type mismatch: expected `{expected}`, found `{}`",
                                    actual.display()
                                ),
                                Some(&expected_subject),
                            );
                        } else {
                            if !assignable {
                                self.require_assignable(&expected, &actual, "return", code);
                            }
                        }
                        self.span_stack.pop();
                    }
                    (Some(expected), None) => {
                        // A bare `return;` in a function whose return type is
                        // optional yields the absent value, tyrus has no `null`
                        // literal, so this is how absence is produced explicitly.
                        if !matches!(transparent_type(&expected), Type::Optional(_)) {
                            let is_async =
                                self.async_function_stack.last().copied().unwrap_or(false);
                            let code = if is_async { "E3296" } else { "E0069" };
                            let message = if is_async {
                                format!(
                                    "async return type mismatch: expected `{expected}`, found `void`"
                                )
                            } else {
                                format!("expected return value of type `{expected}`")
                            };
                            let expected_subject = expected.to_string();
                            self.error(
                                code,
                                message,
                                is_async.then_some(expected_subject.as_str()),
                            );
                        }
                    }
                }
            }
            StmtKind::Break(value) => {
                if self.in_finalizer() {
                    self.error(
                        "E0D03",
                        format!(
                            "`break` cannot appear inside a `{}` body",
                            self.active_finalizer_name().unwrap_or("defer")
                        ),
                        Some("break"),
                    );
                }
                let value_type = value.as_ref().map(|value| self.check_expr(value));
                match self.control_stack.last() {
                    Some(ControlContext::LoopExpr { value_type: slot }) => {
                        if let Some((value_expr, value_ty)) =
                            value.as_ref().zip(value_type.as_ref())
                        {
                            let slot = slot.clone();
                            let slot_ty = slot.borrow().clone();
                            match slot_ty {
                                Some(expected) => {
                                    self.require_assignable(
                                        &expected,
                                        value_ty,
                                        "break value",
                                        "E0308",
                                    );
                                }
                                None => {
                                    // Resolve literal breaks the way an inferred
                                    // binding does (`break 10` widens to `i64`),
                                    // so the loop's value type is concrete.
                                    if let Some(ty) = infer_binding_type(value_expr, value_ty) {
                                        *slot.borrow_mut() = Some(ty);
                                    }
                                }
                            }
                        }
                    }
                    Some(ControlContext::Loop | ControlContext::Switch) => {
                        if value.is_some() {
                            self.error(
                                "E0571",
                                "`break` with a value can only be used inside a `loop` expression"
                                    .to_string(),
                                Some("break"),
                            );
                        }
                    }
                    // A `break` under a non-breakable branch would otherwise target
                    // an outer loop or switch, which is too surprising to accept.
                    Some(ControlContext::Branch(kind))
                        if self.control_stack.iter().any(|context| {
                            matches!(
                                context,
                                ControlContext::Loop
                                    | ControlContext::LoopExpr { .. }
                                    | ControlContext::Switch
                            )
                        }) =>
                    {
                        self.error(
                            "E0269",
                            format!(
                                "`break` inside a `{kind}` arm would exit the enclosing control structure, not the `{kind}`"
                            ),
                            Some("break"),
                        )
                    }
                    _ => self.error(
                        "E0268",
                        "`break` outside a loop or switch".to_string(),
                        Some("break"),
                    ),
                }
            }
            StmtKind::Continue => {
                if self.in_finalizer() {
                    self.error(
                        "E0D04",
                        format!(
                            "`continue` cannot appear inside a `{}` body",
                            self.active_finalizer_name().unwrap_or("defer")
                        ),
                        Some("continue"),
                    );
                }
                if !self.control_stack.iter().any(|context| {
                    matches!(
                        context,
                        ControlContext::Loop | ControlContext::LoopExpr { .. }
                    )
                }) {
                    self.error(
                        "E0268",
                        "`continue` outside a loop".to_string(),
                        Some("continue"),
                    );
                }
            }
            StmtKind::While { cond, body } => {
                self.invalidate_loop_mutations(body);
                let condition = self.check_expr(cond);
                if !is_optional_value(&condition) {
                    self.require_bool(&condition, "while condition");
                }
                self.control_stack.push(ControlContext::Loop);
                self.branch_depth += 1;
                self.check_block(body);
                self.branch_depth -= 1;
                self.control_stack.pop();
                self.check_busy_wait_loop(cond, body, statement.span);
            }
            StmtKind::DoWhile { body, cond } => {
                self.invalidate_loop_mutations(body);
                self.control_stack.push(ControlContext::Loop);
                self.branch_depth += 1;
                self.check_block(body);
                self.branch_depth -= 1;
                self.control_stack.pop();
                let condition = self.check_expr(cond);
                if !is_optional_value(&condition) {
                    self.require_bool(&condition, "do-while condition");
                }
                self.check_busy_wait_loop(cond, body, statement.span);
            }
            StmtKind::For {
                init,
                cond,
                update,
                body,
            } => {
                self.push_scope();
                self.invalidate_loop_mutations(body);
                // A counter written without an annotation (`let i = 0`) would
                // settle on `i32` and then fail to compare against the `usize`
                // that `length` yields. Read the bound's type off the condition
                // and start the counter there instead.
                self.for_index_hint = self.for_index_hint(init, cond);
                self.check_stmt(init);
                // Cleared unconditionally: an initializer that is not a
                // declaration never consumes the hint, and it must not survive
                // into the condition or the body.
                self.for_index_hint = None;
                let condition = self.check_expr(cond);
                if !is_optional_value(&condition) {
                    self.require_bool(&condition, "for condition");
                }
                self.check_stmt(update);
                self.control_stack.push(ControlContext::Loop);
                self.branch_depth += 1;
                self.check_block(body);
                self.branch_depth -= 1;
                self.control_stack.pop();
                self.pop_scope();
            }
            StmtKind::ForOf {
                mutable,
                name,
                iterable,
                body,
            } => {
                let iterable_ty = self.check_expr(iterable);
                // A mixed tuple has no single element to bind, and no contiguous
                // run for the lowering to walk. It is reported here with a reason
                // of its own, instead of falling through to the generic "requires
                // an array" message or, worse, reaching codegen.
                if let Some(elements) = tuple_positions(&iterable_ty) {
                    if matches!(tuple_sequence(elements), TupleSequence::Mixed { .. }) {
                        self.error(
                            "E0277",
                            format!(
                                "cannot iterate `{}`: its positions have different types",
                                iterable_ty.display()
                            ),
                            expression_subject(iterable),
                        );
                        return;
                    }
                }
                let element_ty = match &iterable_ty {
                    ValueType::Known(Type::Array(element)) => Some(element.as_ref().clone()),
                    // A tuple iterates its fixed positions, so only a uniform one
                    // has a single element to bind.
                    ValueType::Known(Type::Tuple(elements)) => match tuple_sequence(elements) {
                        TupleSequence::Uniform { element } => Some(element),
                        TupleSequence::Mixed { .. } | TupleSequence::Empty => None,
                    },
                    // Iterating a deeply readonly array or tuple yields readonly
                    // elements, keeping `readonly` transitive through `for...of`.
                    ValueType::Known(Type::Readonly(inner)) => match inner.as_ref() {
                        Type::Array(element) => Some(deep_readonly(element.as_ref().clone())),
                        Type::Tuple(elements) => match tuple_sequence(elements) {
                            TupleSequence::Uniform { element } => Some(deep_readonly(element)),
                            TupleSequence::Mixed { .. } | TupleSequence::Empty => None,
                        },
                        _ => None,
                    },
                    ValueType::Array(values) => infer_array_element_type(values),
                    // A `Set<T>` iterates its values; a `Map<K, V>` iterates its
                    // `[K, V]` entries (matching JavaScript).
                    ValueType::Known(Type::Set(element))
                    | ValueType::Known(Type::BinaryHeap(element))
                    | ValueType::Known(Type::BinomialHeap(element))
                    | ValueType::Known(Type::UnionFind(element))
                    | ValueType::Known(Type::Counter(element))
                    | ValueType::Known(Type::Deque(element)) => Some(element.as_ref().clone()),
                    ValueType::Known(Type::Map(key, value)) => Some(Type::Tuple(vec![
                        key.as_ref().clone(),
                        value.as_ref().clone(),
                    ])),
                    // A `Range<T>` iterates its numeric values.
                    ValueType::Known(Type::Range(element)) => Some(element.as_ref().clone()),
                    ValueType::Error | ValueType::Unknown => Some(Type::Unknown),
                    _ => None,
                };

                let Some(element_ty) = element_ty else {
                    self.error(
                        "E0308",
                        format!(
                            "for...of requires an array, tuple, set, map or Range, found `{}`",
                            iterable_ty.display()
                        ),
                        expression_subject(iterable),
                    );
                    return;
                };

                self.invalidate_loop_mutations(body);
                self.push_scope();
                self.declare(
                    name,
                    Symbol {
                        ty: ValueType::known(&element_ty),
                        mutable: *mutable,
                        kind: SymbolKind::Variable,
                        used: false,
                        array_len: None,
                    },
                );
                self.control_stack.push(ControlContext::Loop);
                self.branch_depth += 1;
                self.check_block(body);
                self.branch_depth -= 1;
                self.control_stack.pop();
                self.pop_scope();
            }
            StmtKind::ForIn { name, object, body } => {
                let obj_ty = self.check_expr(object);
                let has_fields = match &obj_ty {
                    ValueType::Known(Type::Named(n)) => self.interfaces.contains_key(n.as_str()),
                    ValueType::Known(Type::Object(_)) => true,
                    _ => false,
                };
                if !has_fields {
                    self.error(
                        "E0308",
                        format!(
                            "for...in requires an object type, found `{}`",
                            obj_ty.display()
                        ),
                        expression_subject(object),
                    );
                    return;
                }
                self.invalidate_loop_mutations(body);
                self.push_scope();
                self.declare(
                    name,
                    Symbol {
                        ty: ValueType::Known(Type::Str),
                        mutable: false,
                        kind: SymbolKind::Variable,
                        used: false,
                        array_len: None,
                    },
                );
                self.control_stack.push(ControlContext::Loop);
                self.branch_depth += 1;
                self.check_block(body);
                self.branch_depth -= 1;
                self.control_stack.pop();
                self.pop_scope();
            }
            StmtKind::Expr(expr) => {
                // A logical expression statement (`cond && effect();`) runs the
                // right side for its short-circuit side effect, so, unlike the
                // expression form, the right operand need not be boolean.
                if self.check_panic_statement(expr) {
                } else if let Expr {
                    kind:
                        ExprKind::BinOp {
                            op: op @ (BinOp::And | BinOp::Or),
                            left,
                            right,
                        },
                    ..
                } = expr
                {
                    let left_ty = self.check_expr(left);
                    if !is_optional_value(&left_ty) {
                        self.require_bool(&left_ty, "left logical operand");
                    }
                    let narrow = null_narrowing(left);
                    self.check_expr_narrowed(right, narrow.as_ref(), matches!(op, BinOp::And));
                } else {
                    let value = self.check_expr(expr);
                    if matches!(value, ValueType::Known(ref ty) if promise_payload(ty).is_some()) {
                        self.error_at(
                            "E3005",
                            "unused `Promise<T>` may let asynchronous work outlive the program boundary"
                                .to_string(),
                            expr.span,
                        );
                    }
                    // A discarded `JoinHandle<T>` has the same failure shape as
                    // a discarded `Promise<T>`, plus one more: the caller also
                    // loses the only way to observe whether the spawned task
                    // panicked or its Promise rejected, since that only
                    // surfaces through `handle.join()`.
                    if matches!(value, ValueType::Known(ref ty) if join_handle_payload(ty).is_some())
                    {
                        self.error_at(
                            "E3005",
                            "unused `JoinHandle<T>` may let asynchronous work outlive the program boundary, and its result or rejection will never be observed"
                                .to_string(),
                            expr.span,
                        );
                    }
                }
            }
            StmtKind::Switch {
                expr,
                cases,
                default,
                ..
            } => {
                let _expr_ty = self.check_expr(expr);
                self.branch_depth += 1;
                self.control_stack.push(ControlContext::Switch);
                for case in cases {
                    let _ = self.check_expr(&case.value);
                    self.check_block(&case.body);
                }
                if let Some(default_body) = default {
                    self.check_block(default_body);
                }
                self.control_stack.pop();
                self.branch_depth -= 1;
            }
            StmtKind::Match {
                expr,
                arms,
                default,
            } => {
                let expr_ty = self.check_expr(expr);
                if self.check_match_exhaustiveness(&expr_ty, arms, default.is_some())
                    && !statement.span.is_dummy()
                {
                    self.exhaustive_matches.insert(statement.span);
                }
                self.branch_depth += 1;
                self.control_stack.push(ControlContext::Branch("match"));
                for (i, arm) in arms.iter().enumerate() {
                    self.push_scope();
                    self.check_match_pattern_support(&arm.pattern, &expr_ty, arm.pattern_span);
                    self.declare_match_bindings(&arm.pattern, &expr_ty, i);
                    if let Some(guard) = &arm.guard {
                        let guard_ty = self.check_expr(guard);
                        self.require_assignable(&Type::Bool, &guard_ty, "match guard", "E0308");
                    }
                    for stmt in &arm.body {
                        self.check_stmt(stmt);
                    }
                    self.pop_scope();
                }
                if let Some(default_body) = default {
                    self.check_block(default_body);
                }
                self.control_stack.pop();
                self.branch_depth -= 1;
            }
            StmtKind::Throw(expr) => {
                if self.in_finalizer() {
                    self.error_at_with_help(
                        "E0D08",
                        format!(
                            "`throw` is not allowed inside a `{}` finalizer",
                            self.active_finalizer_name().unwrap_or("defer")
                        ),
                        statement.span,
                        vec![
                            "handle the cleanup failure before the finalizer completes".to_string()
                        ],
                    );
                }
                let actual = self.check_expr(expr);
                // A thrown value carries its type, and a `catch` that does not
                // name it passes it on: any `catch` of this function that
                // accepts it handles it, and so does a `throws` clause that
                // declares it. With neither, the value is compared with the
                // innermost `catch`, which is where a reader looks first.
                let open_catches = self.try_catch_type.clone();
                let thrown_is_error =
                    matches!(&actual, ValueType::Known(actual) if self.type_extends_error(actual));
                let accepting = open_catches
                    .iter()
                    .rev()
                    .find(|expected| {
                        (thrown_is_error
                            && matches!(expected, Type::Named(name) if name == "Error"))
                            || self.is_assignable(expected, &actual)
                    })
                    .cloned();
                let propagated = matches!(&actual, ValueType::Known(actual) if self
                    .current_throws
                    .last()
                    .is_some_and(|types| types.contains(actual)));
                if let ValueType::Known(thrown) = &actual {
                    if accepting.is_some() || propagated {
                        let catching_try = open_catches.iter().rposition(|expected| {
                            (thrown_is_error
                                && matches!(expected, Type::Named(name) if name == "Error"))
                                || self.is_assignable(expected, &actual)
                        });
                        self.refuse_throw_past_awaiting_finally(
                            thrown,
                            "`throw`",
                            statement.span,
                            catching_try,
                        );
                    }
                }
                if let Some(expected) = accepting {
                    if !thrown_is_error {
                        self.require_assignable(&expected, &actual, "throw", "E0308");
                    }
                } else if let Some(expected) = open_catches.last().cloned() {
                    if !propagated {
                        self.require_assignable(&expected, &actual, "throw", "E0308");
                    }
                } else if let ValueType::Known(actual) = &actual {
                    if !propagated {
                        self.error(
                            "E3011",
                            format!("thrown error `{actual}` must be caught or declared with `throws {actual}`"),
                            expression_subject(expr),
                        );
                    }
                }
            }
            StmtKind::Defer {
                kind,
                keyword_span,
                body,
            } => {
                if self.async_function_stack.last() == Some(&true) {
                    self.error_at_with_help(
                        "E0D09",
                        "`defer` and `errdefer` are not supported inside async functions yet"
                            .to_string(),
                        *keyword_span,
                        vec!["perform cleanup in an explicit async control-flow path".to_string()],
                    );
                }
                if matches!(kind, DeferKind::OnError)
                    && !matches!(
                        self.expected_return.as_ref(),
                        Some(Type::Result { .. }) | Some(Type::Optional(_))
                    )
                {
                    self.error_at_with_help(
                        "E0D01",
                        "`errdefer` requires a function or closure with a fallible return type"
                            .to_string(),
                        *keyword_span,
                        vec!["use `errdefer` only in a function or closure that returns `Result<T, E>` or `T?`".to_string()],
                    );
                }
                if let Some(await_span) = first_await_in_block(body) {
                    self.error_at_with_help(
                        "E0D05",
                        "`await` is not supported inside a `defer` or `errdefer` body".to_string(),
                        await_span,
                        vec![
                            "move the awaited operation before registering the finalizer"
                                .to_string(),
                        ],
                    );
                }
                let captures = closure_capture_names(&[], body);
                self.register_finalizer(*kind, *keyword_span, captures.clone());
                self.finalizer_contexts.push(FinalizerContext {
                    kind: *kind,
                    keyword_span: *keyword_span,
                    captures,
                });
                self.check_block(body);
                self.finalizer_contexts.pop();
            }
            StmtKind::TryCatch {
                try_body,
                catch_binding,
                catch_type,
                catch_type_span,
                catch_body,
                finally_body,
            } => {
                self.branch_depth += 1;
                // A `catch` annotation naming no type used to pass silently and
                // resurface as a misleading "no field `code`" on every use of the
                // binding. It is reported once, on the type itself, and the
                // binding takes the error type so those uses stay quiet.
                let catch_type_known = self.check_type_name(catch_type, *catch_type_span);
                self.try_catch_type.push(catch_type.clone());
                self.try_body_suspends
                    .push(first_await_in_block(try_body).is_some());
                // A suspending `try` gets a jump target for its synchronous
                // stretches, so a throw there reaches the handler. That target
                // is a jump inside one poll call, and a `catch` that awaits has
                // to resume on a later one, which no jump can reach: that is
                // the case still refused below.
                self.try_catch_suspends
                    .push(first_await_in_block(catch_body).is_some());
                self.try_finally_suspends.push(
                    finally_body
                        .as_ref()
                        .is_some_and(|body| first_await_in_block(body).is_some()),
                );
                self.check_block(try_body);
                self.try_finally_suspends.pop();
                self.try_catch_suspends.pop();
                self.try_body_suspends.pop();
                self.try_catch_type.pop();

                self.push_scope();
                self.declare(
                    catch_binding,
                    Symbol {
                        ty: if catch_type_known {
                            ValueType::Known(catch_type.clone())
                        } else {
                            ValueType::Error
                        },
                        mutable: false,
                        kind: SymbolKind::Variable,
                        used: false,
                        array_len: None,
                    },
                );
                let binds_error = matches!(catch_type, Type::Named(name) if name == "Error");
                if binds_error {
                    self.error_catch_bindings
                        .push((catch_binding.clone(), self.fn_depth));
                }
                for stmt in catch_body {
                    self.check_stmt(stmt);
                }
                if binds_error {
                    self.error_catch_bindings.pop();
                }
                self.pop_scope();

                if let Some(finally_stmts) = finally_body {
                    self.check_block(finally_stmts);
                }
                self.branch_depth -= 1;
            }
        }
    }

    pub(super) fn check_block(&mut self, statements: &[Stmt]) {
        self.push_scope();
        for statement in statements {
            self.check_stmt(statement);
        }
        self.pop_scope();
    }

    /// `panic(message)`: unconditionally aborts the process (see
    /// `../tyrus-roadmaps/panic.md`). Recognized only as a bare statement,
    /// `panic("x");`, not `let y = panic("x");` or `f(panic("x"))`, because
    /// codegen ends the block with an LLVM `unreachable` and the statement
    /// loop already skips whatever (dead) code follows a terminated block;
    /// consuming `panic`'s "value" from inside a larger expression would
    /// require every expression-consuming codegen site (variable
    /// initializers, call arguments, binary operands, ...) to guard against
    /// evaluating an already-terminated block, which is not audited yet.
    /// Anywhere else, `panic` is simply an unresolved name (`E0425`).
    pub(super) fn check_panic_statement(&mut self, expr: &Expr) -> bool {
        let ExprKind::FnCall {
            callee,
            type_args,
            args,
        } = expr.kind()
        else {
            return false;
        };
        if callee != "panic" || !type_args.is_empty() || self.has_symbol(callee) {
            return false;
        }
        if args.len() != 1 {
            self.error(
                "E0061",
                format!(
                    "`panic` expects 1 argument, but {} were provided",
                    args.len()
                ),
                Some(callee.as_str()),
            );
        }
        for (index, arg) in args.iter().enumerate() {
            let actual = self.check_expr(arg);
            if index == 0 {
                self.require_assignable(&Type::Str, &actual, callee, "E0308");
            }
        }
        true
    }
}
