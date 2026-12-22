use super::*;

impl TypeChecker {
    /// Whether `value` fits what a condition settled about the binding it is
    /// assigned to. When it does not, nothing is reported: the declared type
    /// may still hold it.
    fn value_keeps_narrowing(&mut self, value: &Expr, settled: &Type) -> bool {
        let reported = self.diagnostics.len();
        let actual = self.check_expr_as(value, settled);
        if self.is_assignable(settled, &actual) {
            self.require_integer_literal_fits(settled, value);
        }
        let fits = self.is_assignable(settled, &actual)
            && !self.diagnostics[reported..]
                .iter()
                .any(|diagnostic| diagnostic.severity == CheckSeverity::Error);
        if !fits {
            self.diagnostics.truncate(reported);
        }
        fits
    }

    fn set_assigned_array_len(&mut self, name: &str, target: &Type, value: &Expr) {
        let length = if self.is_length_volatile() {
            None
        } else {
            self.initial_array_len(target, value)
        };
        self.set_array_len(name, length);
    }

    #[allow(clippy::too_many_lines)]
    pub(super) fn check_binding_stmt(&mut self, statement: &Stmt) {
        match statement.kind() {
            StmtKind::VarDecl {
                mutable,
                name,
                ty,
                value,
                onfail,
            } => {
                let index_hint = self.for_index_hint.take();
                self.reject_bare_literal_annotation(ty, Some(name));
                let anchor = self.current_span().unwrap_or(statement.span);
                self.check_type_name(ty, anchor);
                self.check_value_type(ty, anchor);
                let Some(value) = value else {
                    if matches!(ty, Type::Infer) {
                        self.declare(
                            name,
                            Symbol {
                                ty: ValueType::Unknown,
                                mutable: true,
                                kind: SymbolKind::Variable,
                                used: false,
                                array_len: None,
                                narrowed: None,
                            },
                        );
                        return;
                    }
                    let resolved_ty = match ty {
                        Type::Named(alias) => {
                            self.type_aliases.get(alias).cloned().unwrap_or(ty.clone())
                        }
                        _ => ty.clone(),
                    };
                    self.resolved_bindings.push(ResolvedBinding {
                        name: name.clone(),
                        span: statement.span,
                        ty: resolved_ty.clone(),
                    });
                    if matches!(resolved_ty, Type::MutRef(_)) {
                        self.error_with_help(
                            "E3316",
                            format!("`&mut` binding `{name}` must be initialized with the value it borrows"),
                            Some(name),
                            vec![format!(
                                "borrow the value in the declaration, as in `const {name}: {resolved_ty} = &mut value;`"
                            )],
                        );
                    }
                    self.declare(
                        name,
                        Symbol {
                            ty: ValueType::known(&resolved_ty),
                            mutable: *mutable,
                            kind: SymbolKind::Variable,
                            used: false,
                            array_len: None,
                            narrowed: None,
                        },
                    );
                    self.record_constant_integer(name, *mutable, None);
                    return;
                };
                let expected_ty = (!matches!(ty, Type::Infer))
                    .then(|| self.resolve_type_annotation(ty))
                    .or(index_hint);
                let onfail_exception = onfail
                    .as_ref()
                    .and_then(|_| self.direct_onfail_exception(value));
                if let Some(exception) = &onfail_exception {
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
                    // A promise that carries a `Result` reports its failure in
                    // the value, not by rejecting.
                    if !matches!(actual, ValueType::Known(Type::Result { .. })) {
                        self.thrown_failures.insert(value.span);
                    }
                    self.try_finally_suspends.pop();
                    self.try_catch_suspends.pop();
                    self.try_body_suspends.pop();
                    self.try_catch_type.pop();
                }
                let actual = if let Some(onfail) = onfail {
                    // Declared for its failure, which the handler reads.
                    self.check_onfail(name, onfail, actual, onfail_exception)
                } else if !matches!(ty, Type::Void)
                    && !crate::await_hoist::is_hoisted_await_name(name)
                    && self.refuse_no_value(value, &actual)
                {
                    ValueType::Error
                } else {
                    actual
                };
                let resolved_ty = expected_ty
                    .unwrap_or_else(|| self.resolve_declared_type(name, ty, value, &actual));
                self.resolved_bindings.push(ResolvedBinding {
                    name: name.clone(),
                    span: statement.span,
                    ty: resolved_ty.clone(),
                });
                // A type that could not be inferred was reported already.
                if !matches!((ty, &resolved_ty), (Type::Infer, Type::Unknown)) {
                    self.require_assignable_on_declaration(&resolved_ty, &actual, name, "E0308");
                }
                self.require_mut_ref_place(&resolved_ty, value);
                self.require_integer_literal_fits(&resolved_ty, value);
                if matches!(ty, Type::Infer)
                    && let ExprKind::ObjectLit(fields) = value.kind()
                {
                    self.validate_object_literal_decorators(&resolved_ty, fields);
                }
                let kind = if matches!(actual, ValueType::Known(Type::Function { .. })) {
                    SymbolKind::Function
                } else {
                    SymbolKind::Variable
                };
                if is_mutex_guard_typed(&resolved_ty) || is_rwlock_guard_typed(&resolved_ty) {
                    self.mark_mutex_guard_local(name);
                }
                let array_len = self.initial_array_len(&resolved_ty, value);
                // The error in the value is the one to report, not what its
                // uses would need.
                let failed = matches!(
                    (ty, &resolved_ty, &actual),
                    (Type::Infer, Type::Unknown, ValueType::Error)
                );
                self.declare(
                    name,
                    Symbol {
                        ty: if failed {
                            ValueType::Error
                        } else {
                            ValueType::known(&resolved_ty)
                        },
                        // An awaited value nobody named is a temporary, free
                        // to be changed like the result of any other call.
                        mutable: *mutable || crate::await_hoist::is_hoisted_await_name(name),
                        kind,
                        used: false,
                        array_len,
                        narrowed: None,
                    },
                );
                self.record_constant_integer(name, *mutable, Some(value));
                if !*mutable
                    && let ExprKind::ArrowFn { params, .. } = value.kind()
                    && let Some(scope) = self.local_functions.last_mut()
                {
                    scope.insert(name.clone(), params.clone());
                }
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
                        if matches!(binding.ty, Type::Infer) {
                            self.contextual_parameters.push(InferredParameter {
                                name: binding.name.clone(),
                                ty: resolved.clone(),
                            });
                        }
                        self.resolved_bindings.push(ResolvedBinding {
                            name: binding.name.clone(),
                            span: statement.span,
                            ty: resolved.clone(),
                        });
                        self.declare(
                            &binding.name,
                            Symbol {
                                ty: ValueType::known(&resolved),
                                mutable: *mutable || binding.mutable,
                                kind: SymbolKind::Variable,
                                used: false,
                                array_len: None,
                                narrowed: None,
                            },
                        );
                    }
                    if let ExprKind::FnCall { callee, .. } = value.kind()
                        && self.import_targets.get(callee).unwrap_or(callee)
                            == crate::web::SIGNAL_NEW_TARGET
                        && let (Some(setter), Some(scope)) =
                            (bindings.get(1), self.signal_setters.last_mut())
                    {
                        scope.insert(setter.name.clone());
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
                        for binding in bindings {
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
                            self.resolved_bindings.push(ResolvedBinding {
                                name: binding.name.clone(),
                                span: statement.span,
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
                                    narrowed: None,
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
                                        narrowed: None,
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
                            self.resolved_bindings.push(ResolvedBinding {
                                name: binding.name.clone(),
                                span: statement.span,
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
                                    narrowed: None,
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
                                    narrowed: None,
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
                                        narrowed: None,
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
                            self.contextual_parameters.push(InferredParameter {
                                name: binding.name.clone(),
                                ty: resolved.clone(),
                            });
                            self.resolved_bindings.push(ResolvedBinding {
                                name: binding.name.clone(),
                                span: statement.span,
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
                                    narrowed: None,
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
                                    narrowed: None,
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
                    let help = self.immutable_assignment_help(name);
                    self.error_with_help(
                        "E0384",
                        self.immutable_assignment_message(
                            name,
                            format!("cannot assign to immutable variable `{name}`"),
                        ),
                        Some(name),
                        help,
                    );
                }
                if matches!(
                    target.ty,
                    ValueType::Unknown | ValueType::Known(Type::Infer)
                ) && self.settle_match_declaration(name, value)
                {
                    return;
                }
                let ValueType::Known(target_ty) = &target.ty else {
                    self.check_expr(value);
                    return;
                };
                let declared = matches!(op, crate::ast::AssignOp::Assign)
                    .then(|| self.assignable_type(&target))
                    .flatten();
                let settled = declared.is_some().then(|| target_ty.clone());
                let target_ty = declared.as_ref().unwrap_or(target_ty);
                self.assignment_targets
                    .insert(statement.span, target_ty.clone());
                let target_ty = match target_ty {
                    Type::MutRef(referent) => referent.as_ref(),
                    other => other,
                };
                if let Some(settled) = &settled
                    && self.value_keeps_narrowing(value, settled)
                {
                    self.assignment_targets
                        .insert(statement.span, settled.clone());
                    self.set_assigned_array_len(name, settled, value);
                    return;
                }
                let actual = if matches!(op, crate::ast::AssignOp::Assign) {
                    self.check_expr_as(value, target_ty)
                } else {
                    self.check_expr(value)
                };
                let shown = crate::match_results::declared_name(name).unwrap_or(name);
                let widens = target
                    .narrowed
                    .as_ref()
                    .is_some_and(|narrowed| self.is_assignable(&narrowed.declared, &actual));
                if matches!(op, crate::ast::AssignOp::Assign)
                    && widens
                    && !self.is_assignable(target_ty, &actual)
                {
                    let expected = target_ty.to_string();
                    self.error_with_help(
                        "E0308",
                        format!(
                            "type mismatch for `{shown}`: expected `{expected}`, found `{}`",
                            actual.display()
                        ),
                        Some(shown),
                        vec![format!(
                            "a condition outside this loop or function settled `{shown}` as `{expected}`, and this assignment may run before the condition is asked again; test `{shown}` inside instead"
                        )],
                    );
                } else if matches!(op, crate::ast::AssignOp::Assign) {
                    self.require_assignable(target_ty, &actual, shown, "E0308");
                    let target_ty = target_ty.clone();
                    self.require_integer_literal_fits(&target_ty, value);
                    if settled.is_some() {
                        self.forget_narrowing(name);
                    }
                } else {
                    self.check_compound_assignment(name, target_ty, &actual, op);
                }
                let target_ty = target_ty.clone();
                self.set_assigned_array_len(name, &target_ty, value);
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
                    let help = self.immutable_assignment_help(name);
                    self.error_with_help(
                        "E0384",
                        self.immutable_assignment_message(
                            name,
                            format!("cannot assign through immutable `{name}`"),
                        ),
                        Some(name),
                        help,
                    );
                }
                if let ExprKind::StrLit(field) = index.kind()
                    && self.is_struct_like(&target.ty)
                {
                    let field_ty = self.check_field_on_value(target.ty.clone(), field);
                    if let ValueType::Known(expected) = field_ty {
                        let actual = self.check_expr_as(value, &expected);
                        self.require_assignable(&expected, &actual, field, "E0308");
                    } else {
                        self.check_expr(value);
                    }
                    return;
                }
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
                let target_ty = match target.ty {
                    ValueType::Known(Type::MutRef(referent)) => ValueType::Known(*referent),
                    other => other,
                };
                let actual = match &target_ty {
                    ValueType::Known(Type::Array(element)) => self.check_expr_as(value, element),
                    _ => self.check_expr(value),
                };
                match target_ty {
                    ValueType::Known(Type::Array(element)) => {
                        self.require_assignable(&element, &actual, name, "E0308");
                    }
                    ValueType::Known(Type::Tuple(elements)) => {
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
                if let Some(root) = crate::ast::place_root_ident(object) {
                    let is_mutex_guard_value = crate::ast::place_first_field(object, field.as_deref())
                        == Some("value")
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
                            // Making the binding mutable would not let the
                            // value be written: the readonly error says why.
                            Some(sym) if matches!(&sym.ty, ValueType::Known(Type::Readonly(_))) => {
                            }
                            Some(sym) if !sym.mutable => {
                                let help = self.immutable_assignment_help(root);
                                self.error_with_help(
                                    "E0384",
                                    self.immutable_assignment_message(
                                        root,
                                        format!("cannot assign through immutable `{root}`"),
                                    ),
                                    Some(root),
                                    help,
                                );
                            }
                            _ => {}
                        }
                    }
                }

                let Some(field) = field else {
                    self.check_element_assignment(statement.span, object, op, value);
                    return;
                };
                let object_ty = self.check_expr(object);

                if let ValueType::Known(Type::Readonly(_)) = &object_ty {
                    self.error_at(
                        "E2541",
                        format!("cannot assign to `{field}` through a readonly value"),
                        assigned_field_span(object, field),
                    );
                    self.check_expr(value);
                    return;
                }

                if let Some((owner, help)) = self.builtin_readonly_field(
                    &object_ty,
                    field,
                    crate::ast::place_root_ident(object)
                        .filter(|_| matches!(object.kind(), ExprKind::Ident(_))),
                ) {
                    self.error_with_help(
                        "E2542",
                        format!("cannot assign to readonly property `{field}` of {owner}"),
                        Some(field),
                        vec![help],
                    );
                    self.check_expr(value);
                    return;
                }

                if self.field_is_readonly(&object_ty, field) {
                    self.error_at(
                        "E2542",
                        format!("cannot assign to readonly property `{field}`"),
                        assigned_field_span(object, field),
                    );
                    self.check_expr(value);
                    return;
                }

                let before = self.diagnostics.len();
                let field_ty = self.check_field_on_value(object_ty.clone(), field);
                self.say_at_the_field(before, assigned_field_span(object, field));
                if self.diagnostics.len() == before
                    && let Some(types) = self.differing_field_types(&object_ty, field)
                {
                    self.error_at_with_help(
                        "E0308",
                        format!(
                            "cannot assign to `{field}`, which is not the same in every variant of the union: {types}"
                        ),
                        assigned_field_span(object, field),
                        vec![format!(
                            "settle the variant first, with a condition on the field that tells them apart, and assign to `{field}` inside it"
                        )],
                    );
                    self.check_expr(value);
                    return;
                }
                if let ValueType::Known(field_ty) = field_ty {
                    self.assignment_targets
                        .insert(statement.span, field_ty.clone());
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
            _ => {}
        }
    }

    /// The types `field` has in the variants of a union, when they are not one.
    fn differing_field_types(&self, object_ty: &ValueType, field: &str) -> Option<String> {
        let ValueType::Known(mut ty) = object_ty.clone() else {
            return None;
        };
        if let Type::Ref(inner) | Type::MutRef(inner) = ty {
            ty = *inner;
        }
        if let Type::Named(name) = &ty {
            ty = self.type_aliases.get(name)?.clone();
        }
        let Type::Union(variants) = ty else {
            return None;
        };
        let mut types: Vec<String> = Vec::new();
        for variant in self.union_variants_with_interface_fields(&variants) {
            let Type::Object(fields) = variant else {
                return None;
            };
            let ty = fields
                .iter()
                .find(|candidate| candidate.name == field)
                .map(field_value_type)?;
            let shown = format!("`{ty}`");
            if !types.contains(&shown) {
                types.push(shown);
            }
        }
        (types.len() > 1).then(|| types.join(", "))
    }

    /// `a.b[i] = value` and `xs[i] += value`: the place is an element of
    /// whatever the expression before the brackets holds.
    fn check_element_assignment(
        &mut self,
        span: Span,
        place: &Expr,
        op: &crate::ast::AssignOp,
        value: &Expr,
    ) {
        let ExprKind::IndexAccess {
            object: owner,
            index,
        } = place.kind()
        else {
            return;
        };
        let owner_text = expression_path(owner).unwrap_or_else(|| "this value".to_string());
        let owner_ty = self.check_expr(owner);
        let owner_ty = match owner_ty {
            ValueType::Known(Type::MutRef(referent)) => ValueType::Known(*referent),
            other => other,
        };
        if let ValueType::Known(Type::Map(key, held)) = &owner_ty {
            let (key, held) = (key.as_ref().clone(), held.as_ref().clone());
            let index_ty = self.check_expr_as(index, &key);
            self.require_assignable(&key, &index_ty, &owner_text, "E0308");
            if matches!(op, crate::ast::AssignOp::Assign) {
                let actual = self.check_expr_as(value, &held);
                self.assignment_targets.insert(span, held.clone());
                self.require_assignable(&held, &actual, &owner_text, "E0308");
            } else {
                self.check_expr(value);
                self.error_at_with_help(
                    "E0368",
                    format!(
                        "a compound assignment reads the entry first, and `{owner_text}` may have none for this key"
                    ),
                    place.span,
                    vec![format!(
                        "say what an absent entry counts as, as in `{owner_text}[key] = ({owner_text}[key] ?? 0) + 1`"
                    )],
                );
            }
            return;
        }
        let index_ty = self.check_expr(index);
        if !matches!(index_ty, ValueType::IntegerLiteral | ValueType::Error)
            && !matches!(index_ty, ValueType::Known(ref ty) if is_integer_type(transparent_type(ty)))
        {
            self.error_at(
                "E0277",
                format!(
                    "array index must be an integer, found `{}`",
                    index_ty.display()
                ),
                index.span,
            );
        }
        let element = match owner_ty {
            ValueType::Known(Type::Array(element)) => *element,
            ValueType::Known(Type::Tuple(elements)) => {
                let ValueType::Known(element) = tuple_index_type(&elements, index, self) else {
                    self.check_expr(value);
                    return;
                };
                element
            }
            ValueType::Known(Type::Readonly(_)) => {
                self.error_at(
                    "E2540",
                    format!("cannot assign through readonly `{owner_text}`"),
                    place.span,
                );
                self.check_expr(value);
                return;
            }
            ValueType::Error => {
                self.check_expr(value);
                return;
            }
            other => {
                self.error_at(
                    "E0608",
                    format!("cannot assign to an element of type `{}`", other.display()),
                    place.span,
                );
                self.check_expr(value);
                return;
            }
        };
        self.assignment_targets.insert(span, element.clone());
        if matches!(op, crate::ast::AssignOp::Assign) {
            let actual = self.check_expr_as(value, &element);
            self.require_assignable(&element, &actual, &owner_text, "E0308");
            self.require_integer_literal_fits(&element, value);
        } else {
            let actual = self.check_expr(value);
            self.check_compound_assignment(&owner_text, &element, &actual, op);
        }
    }
}

/// Where the field of `object.field = value` is written.
fn assigned_field_span(object: &Expr, field: &str) -> Span {
    let start = object.span.end + 1;
    Span {
        start,
        end: start + field.len(),
    }
}
