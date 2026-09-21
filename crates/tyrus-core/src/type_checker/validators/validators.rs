use super::*;

impl TypeChecker {
    pub(super) fn warn_validator_fact_condition(&mut self, op: &BinOp, left: &Expr, right: &Expr) {
        let Some((name, fact_kind, literal, op)) = fact_condition_parts(op, left, right) else {
            return;
        };
        let Some(facts) = self.lookup_validator_facts(&name) else {
            return;
        };
        let result = match fact_kind {
            FactKind::Value => facts.evaluate_value_condition(&op, &literal),
            FactKind::Length => facts.evaluate_length_condition(&op, &literal),
        };
        let Some(result) = result else {
            return;
        };
        let literal = crate::ast::expr_display(&literal);
        let condition = match fact_kind {
            FactKind::Value => format!("`{name} {} {literal}`", binop_display_name(&op)),
            FactKind::Length => format!("`{name}.length {} {literal}`", binop_display_name(&op)),
        };
        match result {
            FactCondition::AlwaysTrue => self.warning(
                "E3167",
                format!("{condition} is always true because of Validator Decorations"),
                Some(&name),
            ),
            FactCondition::AlwaysFalse => self.warning(
                "E3166",
                format!("{condition} is impossible because of Validator Decorations"),
                Some(&name),
            ),
        }
    }

    pub(super) fn declare_validator_facts(&mut self, name: &str, facts: ValidatorFacts) {
        if !facts.is_empty() {
            self.validator_facts
                .last_mut()
                .unwrap()
                .insert(name.to_string(), facts);
        }
    }

    pub(super) fn lookup_validator_facts(&self, name: &str) -> Option<&ValidatorFacts> {
        self.validator_facts
            .iter()
            .rev()
            .find_map(|scope| scope.get(name))
            .filter(|facts| !facts.is_empty())
    }

    /// Applies a field's decorations to a value being assigned into it.
    ///
    /// The same treatment the field gets when the object is built. A decoration
    /// that only held at construction is a rule about one moment rather than
    /// about the field, and the object stays mutable long after that moment: a
    /// later assignment could put a value in it that the declaration forbids.
    ///
    /// A literal that the decoration already rejects is a compile error here,
    /// exactly as in a literal object. Anything the compiler cannot evaluate
    /// carries the same `ValidationError` the construction path carries, so the
    /// caller has to say what happens when the value does not hold.
    pub(super) fn check_assigned_field_decorators(
        &mut self,
        object_ty: &ValueType,
        field: &str,
        value: &Expr,
    ) {
        let Some(fields) = self.decorated_object_fields_from_value(object_ty) else {
            return;
        };
        let Some(declared) = fields.iter().find(|candidate| candidate.name == field) else {
            return;
        };
        if declared.decorators.is_empty() {
            return;
        }
        let enum_literal = matches!(transparent_type(&declared.ty), Type::Named(enum_name) if self.enums.contains_key(enum_name))
            && matches!(value.kind(), ExprKind::FieldAccess { object, .. } if matches!(object.as_ref().kind(), ExprKind::Ident(name) if self.enums.contains_key(name)));
        if !is_validator_literal(value) && !enum_literal {
            self.check_unhandled_effect(
                &Type::Named("ValidationError".to_string()),
                &format!("assignment to validated field `{field}`"),
                value.span,
                true,
            );
        }
        for decorator in &declared.decorators.clone() {
            if let Some(message) = validate_literal_value(decorator, value, &declared.ty) {
                let validator = validator_display(decorator);
                self.error_at(
                    "E3165",
                    format!("`{validator}` failed for `{field}`: {message}"),
                    value.span,
                );
            }
        }
    }

    /// The declared fields of whatever `object_ty` names, for decoration lookup.
    pub(super) fn decorated_object_fields_from_value(
        &self,
        object_ty: &ValueType,
    ) -> Option<Vec<Field>> {
        match object_ty {
            ValueType::Known(ty) => self.decorated_object_fields(ty),
            _ => None,
        }
    }

    pub(super) fn validate_object_literal_decorators(
        &mut self,
        expected: &Type,
        actual: &[(String, Expr)],
    ) {
        let Some(expected_fields) = self.decorated_object_fields(expected) else {
            return;
        };
        for field in expected_fields {
            if field.decorators.is_empty() {
                continue;
            }
            let Some((_, value)) = actual.iter().find(|(name, _)| name == &field.name) else {
                continue;
            };
            let enum_literal = matches!(transparent_type(&field.ty), Type::Named(enum_name) if self.enums.contains_key(enum_name))
                && matches!(value.kind(), ExprKind::FieldAccess { object, .. } if matches!(object.as_ref().kind(), ExprKind::Ident(name) if self.enums.contains_key(name)));
            if !is_validator_literal(value) && !enum_literal {
                self.check_unhandled_effect(
                    &Type::Named("ValidationError".to_string()),
                    &format!("validation of field `{}`", field.name),
                    value.span,
                    true,
                );
            }
            for decorator in &field.decorators {
                if let Some(message) = validate_literal_value(decorator, value, &field.ty) {
                    let validator = validator_display(decorator);
                    // The value's own span is the anchor. It used to be found by
                    // embedding the literal in the subject and re-scanning the
                    // tokens for it, because two object literals setting the same
                    // field were otherwise indistinguishable.
                    self.error_at(
                        "E3165",
                        format!("`{validator}` failed for `{}`: {message}", field.name),
                        value.span,
                    );
                }
            }
        }
    }

    pub(super) fn decorated_object_fields(&self, ty: &Type) -> Option<Vec<Field>> {
        match transparent_type(ty) {
            Type::Named(name) => self.interfaces.get(name).cloned().or_else(|| {
                self.type_aliases
                    .get(name)
                    .and_then(|alias| match transparent_type(alias) {
                        Type::Object(fields) => Some(fields.clone()),
                        _ => None,
                    })
            }),
            Type::Object(fields) => Some(fields.clone()),
            _ => None,
        }
    }

    pub(super) fn validate_field_decorators(&mut self, fields: &[Field]) {
        for field in fields {
            self.validate_decorators_for_target(&field.name, &field.decorators, &field.ty);
        }
    }

    pub(super) fn validate_param_decorators(&mut self, params: &[Param]) {
        for param in params {
            let name = param
                .pattern
                .binding_names()
                .first()
                .copied()
                .unwrap_or("parameter")
                .to_string();
            self.validate_decorators_for_target(&name, &param.decorators, &param.ty);
        }
    }

    /// Validate every decorator on a single target, scoping each diagnostic's
    /// `subject` to the target name (and the validator's occurrence within it) so
    /// the analyzer can anchor the squiggle to the precise decorator rather than
    /// the first one with the same name elsewhere in the file.
    pub(super) fn validate_decorators_for_target(
        &mut self,
        target: &str,
        decorators: &[ValidatorDecorator],
        ty: &Type,
    ) {
        for (index, decorator) in decorators.iter().enumerate() {
            let occurrence = decorators[..=index]
                .iter()
                .filter(|other| other.name == decorator.name)
                .count();
            let validation_type = if matches!(decorator.name.as_str(), "in" | "notIn") {
                match ty {
                    Type::Named(name) => self
                        .enums
                        .get(name)
                        .map(|resolved| &resolved.repr)
                        .unwrap_or(ty),
                    _ => ty,
                }
            } else {
                ty
            };
            for mut diagnostic in validate_decorator(decorator, validation_type) {
                diagnostic.subject =
                    Some(format!("{target}\u{1f}@{}#{occurrence}", decorator.name));
                self.push_validator_diagnostic(diagnostic);
            }
            self.check_unique_element_is_comparable(decorator, ty);
        }
        for mut diagnostic in validate_decorator_set(decorators) {
            if let Some(subject) = diagnostic.subject.take() {
                diagnostic.subject = Some(format!("{target}\u{1f}{subject}"));
            }
            self.push_validator_diagnostic(diagnostic);
        }
    }

    pub(super) fn push_validator_diagnostic(
        &mut self,
        diagnostic: crate::validators::ValidatorDiagnostic,
    ) {
        self.diagnostics.push(CheckDiagnostic {
            code: diagnostic.code,
            severity: match diagnostic.severity {
                ValidatorDiagnosticSeverity::Error => CheckSeverity::Error,
                ValidatorDiagnosticSeverity::Warning => CheckSeverity::Warning,
            },
            message: diagnostic.message,
            // The decorator's own span. `subject` is kept alongside it because the
            // locator still refines within the decorator when it can.
            span: (!diagnostic.span.is_dummy()).then_some(diagnostic.span),
            subject: diagnostic.subject,
            help: Vec::new(),
            prefer_declaration: false,
        });
    }
}
