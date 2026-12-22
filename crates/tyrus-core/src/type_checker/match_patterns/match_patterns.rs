use super::*;
use crate::ast::ObjectMatchField;

impl TypeChecker {
    pub(super) fn check_match_exhaustiveness(
        &mut self,
        subject_ty: &ValueType,
        arms: &[crate::ast::MatchArm],
        has_default: bool,
    ) -> bool {
        let Some(variants) = self.match_subject_variants(subject_ty) else {
            return has_default
                || arms
                    .iter()
                    .any(|arm| arm.guard.is_none() && matches_anything(&arm.pattern))
                || self.matches_every_plain_variant(subject_ty, arms);
        };
        if variants.is_empty() {
            return false;
        }

        // An interface in a union is matched by the fields it declares.
        let members = variants
            .iter()
            .map(|variant| match transparent_type(variant) {
                Type::Named(name) => self
                    .interfaces
                    .get(name)
                    .map_or_else(|| variant.clone(), |fields| Type::Object(fields.clone())),
                _ => variant.clone(),
            })
            .collect::<Vec<_>>();
        let is_optional = matches!(subject_ty, ValueType::Known(Type::Optional(_)));
        let mut covered = vec![false; variants.len()];
        let mut fully_covered = false;

        for (arm_index, arm) in arms.iter().enumerate() {
            let matched = if matches!(subject_ty, ValueType::Known(Type::Result { .. })) {
                match &arm.pattern {
                    MatchPattern::ResultVariant { success, .. } => vec![usize::from(!success)],
                    MatchPattern::Binding(_) => vec![arm_index.min(1)],
                    _ => {
                        match_pattern_variant_indices(&self.spelled_pattern(&arm.pattern), &members)
                    }
                }
            } else if is_optional && matches!(arm.pattern, MatchPattern::Binding(_)) {
                // The name stands for the value, which an absent one has not.
                vec![0]
            } else {
                match_pattern_variant_indices(&self.spelled_pattern(&arm.pattern), &members)
            };
            let contributes = matched.iter().any(|index| !covered[*index]);

            if (fully_covered || matched.is_empty() || !contributes)
                && !self.names_unknown_variant(&arm.pattern)
            {
                if !arm.pattern_span.is_dummy() {
                    self.warning_at(
                        "W0002",
                        "unreachable match arm".to_string(),
                        arm.pattern_span,
                    );
                    continue;
                }
                self.warning(
                    "W0002",
                    "unreachable match arm".to_string(),
                    match_pattern_subject(&arm.pattern).as_deref(),
                );
            }

            if arm.guard.is_none() && !crate::payload_literals::compares_payload(&arm.pattern) {
                for index in matched {
                    let whole_boolean = matches!(transparent_type(&members[index]), Type::Bool)
                        && [true, false].iter().all(|wanted| {
                            arms[..=arm_index].iter().any(|arm| {
                                arm.guard.is_none() && names_boolean(&arm.pattern, *wanted)
                            })
                        });
                    if whole_boolean || covers_variant(&arm.pattern, &members[index]) {
                        covered[index] = true;
                    }
                }
                fully_covered = covered.iter().all(|is_covered| *is_covered);
            }
        }

        if has_default {
            return true;
        }

        let is_result = matches!(subject_ty, ValueType::Known(Type::Result { .. }));
        let missing = variants
            .iter()
            .zip(&covered)
            .enumerate()
            .filter(|(_, (_, is_covered))| !**is_covered)
            .map(|(index, (variant, _))| match index {
                0 if is_result => "`Ok(value)`".to_string(),
                _ if is_result => "`Err(error)`".to_string(),
                _ => variant.to_string(),
            })
            .collect::<Vec<_>>();
        if !missing.is_empty() {
            self.error(
                "E0004",
                format!(
                    "non-exhaustive match: missing pattern(s) for {}",
                    missing.join(", ")
                ),
                None,
            );
            return false;
        }
        true
    }

    /// Whether the arms name every variant of an enum without payloads. Leaving
    /// one out is allowed there, but then something can follow the `match`.
    fn matches_every_plain_variant(
        &self,
        subject_ty: &ValueType,
        arms: &[crate::ast::MatchArm],
    ) -> bool {
        fn names<'a>(pattern: &'a MatchPattern, variants: &mut Vec<&'a str>) {
            match pattern {
                MatchPattern::EnumVariant {
                    variant,
                    binding: None,
                    ..
                } => variants.push(variant),
                MatchPattern::Or(alternatives) => {
                    for alternative in alternatives {
                        names(alternative, variants);
                    }
                }
                _ => {}
            }
        }
        let name = match transparent_value_type(subject_ty) {
            Some(Type::Named(name)) => name,
            Some(Type::Bool) => {
                let names = |wanted: bool| {
                    arms.iter()
                        .any(|arm| arm.guard.is_none() && names_boolean(&arm.pattern, wanted))
                };
                return names(true) && names(false);
            }
            _ => return false,
        };
        let Some(enum_info) = self.enums.get(name.as_str()) else {
            return false;
        };
        let mut named = Vec::new();
        for arm in arms.iter().filter(|arm| arm.guard.is_none()) {
            names(&arm.pattern, &mut named);
        }
        !enum_info.members.is_empty()
            && enum_info
                .members
                .iter()
                .all(|(member, _)| named.contains(&member.as_str()))
    }

    /// A declaration needs a value whichever arm runs, so some arm has to match
    /// and each one gives a value or leaves.
    pub(super) fn check_match_gives_a_value(
        &mut self,
        result: &crate::ast::MatchResult,
        arms: &[crate::ast::MatchArm],
        exhaustive: bool,
        before: usize,
    ) {
        let name = &result.name;
        if !exhaustive && self.diagnostics.len() == before {
            self.error_at_with_help(
                "E0004",
                format!("this `match` can leave `{name}` without a value: no arm takes what the others do not"),
                result.temporary,
                vec!["add a last arm `_ => value`, or one that leaves, as in `_ => { return; }`".to_string()],
            );
        }
        if !arms.is_empty() && !arms.iter().any(|arm| arm.compact) {
            self.error_at_with_help(
                "E3322",
                format!("no arm of this `match` gives a value to `{name}`"),
                result.temporary,
                vec![format!(
                    "write the value of `{name}` after the arrow of an arm, as in `pattern => value,`, or remove the declaration"
                )],
            );
            return;
        }
        for arm in arms {
            if !arm.compact && !crate::exit_narrowing::leaves(&arm.body) {
                self.error_at_with_help(
                    "E3322",
                    format!("this arm of the `match` gives no value to `{name}`"),
                    arm.pattern_span,
                    vec![
                        "write the value after the arrow, as in `pattern => value,`, or end the block with `return`, `throw` or `continue`"
                            .to_string(),
                    ],
                );
            }
        }
    }

    /// The first arm that gives a value settles the type of a declaration
    /// without an annotation, and the other arms are checked against it.
    pub(super) fn settle_match_declaration(&mut self, temporary: &str, value: &Expr) -> bool {
        let Some(result) = self.match_declaration.clone().filter(|result| {
            matches!(result.ty, Type::Infer)
                && crate::match_results::declared_name(temporary) == Some(&result.name)
        }) else {
            return false;
        };
        let actual = self.check_expr(value);
        let ty = self.resolve_declared_type(&result.name, &Type::Infer, value, &actual);
        self.resolved_bindings.push(ResolvedBinding {
            name: temporary.to_string(),
            span: result.temporary,
            ty: ty.clone(),
        });
        self.arrow_signatures.insert(result.temporary, ty.clone());
        for scope in self.scopes.iter_mut().rev() {
            if let Some(symbol) = scope.get_mut(temporary) {
                symbol.ty = match ty {
                    Type::Unknown => ValueType::Error,
                    _ => ValueType::known(&ty),
                };
                break;
            }
        }
        true
    }

    pub(super) fn match_subject_variants(&self, subject_ty: &ValueType) -> Option<Vec<Type>> {
        match subject_ty {
            ValueType::Known(Type::Optional(inner)) => {
                Some(vec![inner.as_ref().clone(), Type::Optional(inner.clone())])
            }
            ValueType::Known(Type::Union(variants)) => Some(variants.clone()),
            ValueType::Known(Type::Result { success, error }) => {
                Some(vec![success.as_ref().clone(), error.as_ref().clone()])
            }
            ValueType::Known(Type::Named(name)) => {
                if let Some(enum_info) = self.enums.get(name)
                    && enum_info.is_algebraic
                {
                    return Some(
                        enum_info
                            .members
                            .iter()
                            .map(|(member_name, _)| Type::Named(format!("{name}.{member_name}")))
                            .collect(),
                    );
                }
                match self.type_aliases.get(name) {
                    Some(Type::Union(variants)) => Some(variants.clone()),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn spelled_pattern(&self, pattern: &MatchPattern) -> MatchPattern {
        match pattern {
            MatchPattern::EnumVariant {
                enum_name,
                variant,
                binding,
            } => MatchPattern::EnumVariant {
                enum_name: self.enum_spelling(enum_name).to_string(),
                variant: variant.clone(),
                binding: binding.clone(),
            },
            MatchPattern::Or(patterns) => MatchPattern::Or(
                patterns
                    .iter()
                    .map(|pattern| self.spelled_pattern(pattern))
                    .collect(),
            ),
            other => other.clone(),
        }
    }

    /// Keeps the types of the names `arm` just declared, for the editor.
    pub(super) fn record_pattern_bindings(&mut self, arm: &crate::ast::MatchArm) {
        let Some(scope) = self.scopes.last() else {
            return;
        };
        for name in arm.pattern.binding_names() {
            if let Some(ty) = scope
                .get(name)
                .and_then(|symbol| value_type_to_type(&symbol.ty))
            {
                self.pattern_bindings.push(ResolvedBinding {
                    name: name.to_string(),
                    span: arm.pattern_span,
                    ty,
                });
            }
        }
    }

    pub(super) fn declare_match_bindings(
        &mut self,
        pattern: &MatchPattern,
        subject_ty: &ValueType,
        arm_index: usize,
    ) {
        let resolved_ty = match subject_ty {
            ValueType::Known(Type::Optional(inner)) => ValueType::Known(inner.as_ref().clone()),
            ValueType::Known(Type::Union(variants)) => ValueType::Union(
                variants
                    .iter()
                    .map(|t| match self.resolve_object_type(t) {
                        Some(fields) => ValueType::Object(fields),
                        None => ValueType::Known(t.clone()),
                    })
                    .collect(),
            ),
            ValueType::Known(Type::Result { success, error }) => {
                let variant = match pattern {
                    MatchPattern::ResultVariant { success: true, .. } => success,
                    MatchPattern::ResultVariant { success: false, .. } => error,
                    _ if arm_index == 0 => success,
                    _ => error,
                };
                if crate::native_handles::is_handle_type(variant) {
                    ValueType::Known((**variant).clone())
                } else {
                    match variant.as_ref() {
                        Type::Named(name) if self.interfaces.contains_key(name) => {
                            ValueType::Known((**variant).clone())
                        }
                        _ => match self.resolve_object_type(variant) {
                            Some(fields) => ValueType::Object(fields),
                            None => ValueType::Known((**variant).clone()),
                        },
                    }
                }
            }
            ValueType::Known(Type::Named(name)) => match self.type_aliases.get(name) {
                Some(Type::Union(variants)) => ValueType::Union(
                    variants
                        .iter()
                        .map(|t| match self.resolve_object_type(t) {
                            Some(fields) => ValueType::Object(fields),
                            None => ValueType::Known(t.clone()),
                        })
                        .collect(),
                ),
                _ => subject_ty.clone(),
            },
            _ => subject_ty.clone(),
        };
        match pattern {
            MatchPattern::Binding(name) => {
                self.declare(
                    name,
                    Symbol {
                        ty: resolved_ty.clone(),
                        mutable: false,
                        kind: SymbolKind::Variable,
                        used: false,
                        array_len: None,
                        narrowed: None,
                    },
                );
            }
            MatchPattern::ResultVariant {
                binding: Some(name),
                ..
            } => {
                self.declare(
                    name,
                    Symbol {
                        ty: resolved_ty.clone(),
                        mutable: false,
                        kind: SymbolKind::Variable,
                        used: false,
                        array_len: None,
                        narrowed: None,
                    },
                );
            }
            MatchPattern::Object(fields) => {
                let described = self.described_members(&resolved_ty, fields);
                let Some(members) = described.first() else {
                    return;
                };
                for field in fields {
                    if let Some(binding) = &field.binding
                        && let Some((_, ty)) = members.iter().find(|(name, _)| name == &field.key)
                    {
                        self.declare(
                            binding,
                            Symbol {
                                ty: ty.clone(),
                                mutable: false,
                                kind: SymbolKind::Variable,
                                used: false,
                                array_len: None,
                                narrowed: None,
                            },
                        );
                    }
                }
            }
            MatchPattern::EnumVariant {
                enum_name,
                variant,
                binding: Some(binding),
            } => {
                let payload_ty = self
                    .enums
                    .get(enum_name)
                    .and_then(|enum_info| {
                        enum_info
                            .members
                            .iter()
                            .position(|(name, _)| name == variant)
                            .map(|index| match &enum_info.member_kinds[index] {
                                EnumPayload::Unit => ValueType::Known(Type::Void),
                                EnumPayload::Tuple(types) if types.len() == 1 => {
                                    ValueType::Known(types[0].clone())
                                }
                                EnumPayload::Tuple(types) => {
                                    ValueType::Known(Type::Tuple(types.clone()))
                                }
                                EnumPayload::Struct(fields) => ValueType::Object(
                                    fields
                                        .iter()
                                        .map(|field| {
                                            (
                                                field.name.clone(),
                                                ValueType::Known(field_value_type(field)),
                                            )
                                        })
                                        .collect(),
                                ),
                            })
                    })
                    .unwrap_or_else(|| resolved_ty.clone());
                self.declare_part_bindings(binding, &payload_ty, arm_index);
            }
            MatchPattern::Tuple(elements) => match &resolved_ty {
                ValueType::Known(Type::Tuple(element_types))
                    if element_types.len() == elements.len() =>
                {
                    for (element, ty) in elements.iter().zip(element_types.iter()) {
                        self.declare_part_bindings(
                            element,
                            &ValueType::Known(ty.clone()),
                            arm_index,
                        );
                    }
                }
                _ => {
                    for element in elements {
                        self.declare_match_bindings(element, &resolved_ty, arm_index);
                    }
                }
            },
            MatchPattern::Array { elements, .. } => {
                let ValueType::Known(subject) = &resolved_ty else {
                    return;
                };
                let Type::Array(element) = transparent_type(subject) else {
                    return;
                };
                let element_ty = element.as_ref().clone();
                for element in elements {
                    let binding_ty = if element.is_rest() {
                        ValueType::Known(Type::Array(Box::new(element_ty.clone())))
                    } else {
                        ValueType::Known(element_ty.clone())
                    };
                    self.declare_part_bindings(&element.pattern, &binding_ty, arm_index);
                }
            }
            _ => {}
        }
    }

    pub(super) fn check_match_pattern_support(
        &mut self,
        pattern: &MatchPattern,
        subject_ty: &ValueType,
        pattern_span: Span,
    ) {
        match pattern {
            MatchPattern::Array { elements, span } => {
                let ValueType::Known(subject) = subject_ty else {
                    return;
                };
                let Type::Array(element_ty) = transparent_type(subject) else {
                    self.error_at(
                        "E0529",
                        format!(
                            "array match patterns require an array subject, found `{}`",
                            subject_ty.display()
                        ),
                        *span,
                    );
                    return;
                };
                for element in elements {
                    if element.is_rest() {
                        if !matches!(
                            element.pattern,
                            MatchPattern::Binding(_) | MatchPattern::Wildcard
                        ) {
                            self.error_at(
                                "E0793",
                                "an array rest pattern must bind an identifier or use `_`"
                                    .to_string(),
                                element.span,
                            );
                        }
                        continue;
                    }
                    match &element.pattern {
                        MatchPattern::Binding(_) | MatchPattern::Wildcard => {}
                        MatchPattern::Lit(literal) => {
                            let actual = self.check_expr(literal);
                            if !self.is_assignable(element_ty, &actual) {
                                self.error_at(
                                    "E0308",
                                    format!(
                                        "array pattern element must be `{element_ty}`, found `{}`",
                                        actual.display()
                                    ),
                                    literal.span,
                                );
                            }
                        }
                        _ => self.error_at(
                            "E0658",
                            "nested array match patterns are not supported yet".to_string(),
                            element.span,
                        ),
                    }
                }
            }
            MatchPattern::Or(patterns) => {
                if patterns.iter().any(match_pattern_has_bindings) {
                    self.error_at(
                        "E0658",
                        "OR-pattern alternatives cannot introduce bindings yet".to_string(),
                        pattern_span,
                    );
                } else {
                    for alternative in patterns {
                        self.check_match_pattern_support(alternative, subject_ty, pattern_span);
                    }
                }
            }
            MatchPattern::Object(fields) => {
                self.check_object_pattern(fields, subject_ty, pattern_span);
            }
            MatchPattern::Range {
                start,
                end,
                inclusive,
            } => {
                let subject = subject_ty.clone();
                let bound_ty = |this: &mut Self, bound: &Expr| -> ValueType {
                    let actual = this.check_expr(bound);
                    if !is_numeric(&actual) {
                        this.error_at(
                            "E0308",
                            format!(
                                "range pattern bound must be numeric, found `{}`",
                                actual.display()
                            ),
                            bound.span,
                        );
                    } else if let ValueType::Known(expected) = &subject
                        && !this.is_assignable(expected, &actual)
                    {
                        this.error_at(
                            "E0308",
                            format!(
                                "range pattern bound must be `{expected}`, found `{}`",
                                actual.display()
                            ),
                            bound.span,
                        );
                    }
                    actual
                };
                let start_ty = start.as_ref().map(|bound| bound_ty(self, bound));
                let end_ty = end.as_ref().map(|bound| bound_ty(self, bound));
                if let (Some(start), Some(end)) = (start, end)
                    && let (Some(start_value), Some(end_value)) =
                        (numeric_literal_value(start), numeric_literal_value(end))
                {
                    let empty = if *inclusive {
                        start_value > end_value
                    } else {
                        start_value >= end_value
                    };
                    if empty {
                        self.warning_at(
                            "W0003",
                            "range pattern is empty or inverted: the start is not before the end"
                                .to_string(),
                            start.span,
                        );
                    }
                }
                let _ = (start_ty, end_ty);
            }
            MatchPattern::ResultVariant { .. } => {
                if !matches!(subject_ty, ValueType::Known(Type::Result { .. })) {
                    self.error(
                        "E3073",
                        "`Ok(...)` and `Err(...)` patterns require a `Result` subject".to_string(),
                        None,
                    );
                }
            }
            MatchPattern::Lit(literal) => self.check_literal_pattern(literal, subject_ty),
            MatchPattern::Wildcard | MatchPattern::Binding(_) => {}
            MatchPattern::Tuple(elements) => {
                for element in elements {
                    self.check_match_pattern_support(element, subject_ty, pattern_span);
                }
            }
            MatchPattern::EnumVariant {
                enum_name,
                variant,
                binding,
            } => {
                if self.report_unknown_variant(enum_name, variant, binding.as_deref(), pattern_span)
                {
                    return;
                }
                if let Some(enum_info) = self.enums.get(enum_name)
                    && let Some(member_idx) = enum_info
                        .members
                        .iter()
                        .position(|(name, _)| name == variant)
                    && let Some(binding) = binding
                {
                    if !is_flat_payload_pattern(binding) {
                        self.error_at_with_help(
                            "E0658",
                            format!(
                                "a pattern inside the payload of `{enum_name}.{variant}` can only be a name, `_` or a literal"
                            ),
                            pattern_span,
                            vec![format!(
                                "bind the field, as in `{enum_name}.{variant}(value)`, and use another `match` on `value`"
                            )],
                        );
                        return;
                    }
                    match (&enum_info.member_kinds[member_idx], binding.as_ref()) {
                        (EnumPayload::Tuple(payload_types), MatchPattern::Tuple(elements)) => {
                            if payload_types.len() != elements.len() {
                                self.error_at_with_help(
                                    "E3292",
                                    format!(
                                        "variant `{}.{}` expects {} field(s), but {} were given",
                                        enum_name,
                                        variant,
                                        payload_types.len(),
                                        elements.len()
                                    ),
                                    pattern_span,
                                    vec![format!(
                                        "bind every field, as in `{}.{}({})`",
                                        enum_name,
                                        variant,
                                        enum_payload_binding_list(payload_types.len())
                                    )],
                                );
                            }
                        }
                        (EnumPayload::Tuple(payload_types), MatchPattern::Binding(_))
                            if payload_types.len() > 1 =>
                        {
                            self.error_at_with_help(
                                "E3292",
                                format!(
                                    "variant `{}.{}` expects {} field(s), but 1 was given",
                                    enum_name,
                                    variant,
                                    payload_types.len()
                                ),
                                pattern_span,
                                vec![format!(
                                    "bind every field, as in `{}.{}({})`",
                                    enum_name,
                                    variant,
                                    enum_payload_binding_list(payload_types.len())
                                )],
                            );
                        }
                        (EnumPayload::Tuple(payload_types), _) if !payload_types.is_empty() => {}
                        (EnumPayload::Unit, _) => {
                            self.error_at_with_help(
                                        "E3292",
                                        format!(
                                            "variant `{enum_name}.{variant}` has no payload, but a binding was given"
                                        ),
                                        pattern_span,
                                        vec![format!(
                                            "drop the binding and write `{}.{}`",
                                            enum_name, variant
                                        )],
                                    );
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    /// Such a pattern has an error of its own.
    fn names_unknown_variant(&self, pattern: &MatchPattern) -> bool {
        let MatchPattern::EnumVariant {
            enum_name, variant, ..
        } = pattern
        else {
            return false;
        };
        self.enums
            .get(enum_name)
            .is_none_or(|info| info.members.iter().all(|(name, _)| name != variant))
    }

    /// Refuses a pattern that names an enum, a variant or a field that does not
    /// exist.
    fn report_unknown_variant(
        &mut self,
        enum_name: &str,
        variant: &str,
        payload: Option<&MatchPattern>,
        span: Span,
    ) -> bool {
        let shown = crate::module_loader::namespace_member_display(enum_name)
            .unwrap_or_else(|| enum_name.to_string());
        let Some(info) = self.enums.get(enum_name) else {
            if self
                .unresolved_namespaces
                .iter()
                .any(|prefix| enum_name.starts_with(prefix))
            {
                return false;
            }
            self.error_at_with_help(
                "E0425",
                format!("cannot find enum `{shown}` in this scope"),
                span,
                vec![format!(
                    "declare the enum, or import it by name where `{shown}.{variant}` is used"
                )],
            );
            return true;
        };
        let Some(member) = info.members.iter().position(|(name, _)| name == variant) else {
            let variants = info
                .members
                .iter()
                .map(|(name, _)| format!("`{name}`"))
                .collect::<Vec<_>>()
                .join(", ");
            self.error_at_with_help(
                "E0425",
                format!("enum `{shown}` has no variant `{variant}`"),
                span,
                vec![format!("the variants of `{shown}` are {variants}")],
            );
            return true;
        };
        let Some(MatchPattern::Object(wanted)) = payload else {
            return false;
        };
        let held = match &info.member_kinds.get(member) {
            Some(EnumPayload::Struct(fields)) => fields
                .iter()
                .map(|field| field.name.clone())
                .collect::<Vec<_>>(),
            Some(EnumPayload::Tuple(types)) if types.len() == 1 => {
                let held = ValueType::Known(types[0].clone());
                let Some(fields) = self.object_members(&held).into_iter().next() else {
                    return self.report_payload_without_fields(&shown, variant, 1, span);
                };
                fields.into_iter().map(|(name, _)| name).collect()
            }
            Some(EnumPayload::Tuple(types)) => {
                let count = types.len();
                return self.report_payload_without_fields(&shown, variant, count, span);
            }
            _ => return false,
        };
        let Some(unknown) = wanted.iter().find(|field| !held.contains(&field.key)) else {
            return false;
        };
        let fields = held
            .iter()
            .map(|name| format!("`{name}`"))
            .collect::<Vec<_>>()
            .join(", ");
        self.error_at_with_help(
            "E0609",
            format!("variant `{shown}.{variant}` has no field `{}`", unknown.key),
            span,
            vec![format!("the fields of `{shown}.{variant}` are {fields}")],
        );
        true
    }

    fn report_payload_without_fields(
        &mut self,
        shown: &str,
        variant: &str,
        count: usize,
        span: Span,
    ) -> bool {
        self.error_at_with_help(
            "E3292",
            format!("the values of `{shown}.{variant}` have no field names to match"),
            span,
            vec![format!(
                "bind them by position, as in `{shown}.{variant}({})`",
                enum_payload_binding_list(count)
            )],
        );
        true
    }

    /// The fields of each member of the subject that an object pattern can
    /// describe: it has every field, and the literals it is discriminated by.
    fn described_members(
        &self,
        subject: &ValueType,
        pattern: &[ObjectMatchField],
    ) -> Vec<Vec<(String, ValueType)>> {
        let describes = |fields: &Vec<(String, ValueType)>| {
            pattern.iter().all(|wanted| {
                fields
                    .iter()
                    .find(|(name, _)| name == &wanted.key)
                    .is_some_and(|(_, ty)| {
                        let (Some(literal), ValueType::Known(ty)) = (&wanted.literal, ty) else {
                            return true;
                        };
                        match transparent_type(ty) {
                            Type::Lit(expected) => literal_expr_matches(expected, literal),
                            _ => true,
                        }
                    })
            })
        };
        self.object_members(subject)
            .into_iter()
            .filter(describes)
            .collect()
    }

    fn object_members(&self, subject: &ValueType) -> Vec<Vec<(String, ValueType)>> {
        match subject {
            ValueType::Object(fields) => vec![fields.clone()],
            ValueType::Union(members) => members
                .iter()
                .flat_map(|member| self.object_members(member))
                .collect(),
            ValueType::Known(ty) => match transparent_type(ty) {
                Type::Optional(inner) => {
                    self.object_members(&ValueType::Known(inner.as_ref().clone()))
                }
                Type::Union(members) => members
                    .iter()
                    .flat_map(|member| self.object_members(&ValueType::Known(member.clone())))
                    .collect(),
                Type::Named(name) => match self.type_aliases.get(name) {
                    Some(alias) => self.object_members(&ValueType::Known(alias.clone())),
                    None => self
                        .resolve_object_type(transparent_type(ty))
                        .into_iter()
                        .collect(),
                },
                ty => self.resolve_object_type(ty).into_iter().collect(),
            },
            _ => Vec::new(),
        }
    }

    fn check_object_pattern(
        &mut self,
        pattern: &[ObjectMatchField],
        subject_ty: &ValueType,
        pattern_span: Span,
    ) {
        if matches!(subject_ty, ValueType::Error | ValueType::Unknown) {
            return;
        }
        let members = self.object_members(subject_ty);
        if members.is_empty() {
            self.error_at(
                "E0529",
                format!(
                    "an object pattern needs a value with fields, found `{}`",
                    subject_ty.display()
                ),
                pattern_span,
            );
            return;
        }
        let mut refused = false;
        for field in pattern {
            let declared = members
                .iter()
                .filter_map(|fields| fields.iter().find(|(name, _)| name == &field.key))
                .map(|(_, ty)| ty.clone())
                .collect::<Vec<_>>();
            if declared.is_empty() {
                let mut known = Vec::new();
                for (name, _) in members.iter().flatten() {
                    let name = format!("`{name}`");
                    if !known.contains(&name) {
                        known.push(name);
                    }
                }
                self.error_at_with_help(
                    "E0609",
                    format!(
                        "no field `{}` on type `{}`",
                        field.key,
                        subject_ty.display()
                    ),
                    field.span,
                    vec![format!("the fields are {}", known.join(", "))],
                );
                refused = true;
                continue;
            }
            if let Some(literal) = &field.literal {
                refused |= !self.check_literal_against(literal, &declared);
            }
        }
        if refused {
            return;
        }
        match self.described_members(subject_ty, pattern).len() {
            0 => self.error_at_with_help(
                "E0529",
                format!(
                    "no member of `{}` has the fields of this pattern together",
                    subject_ty.display()
                ),
                pattern_span,
                vec!["name only the fields that one member of the union has".to_string()],
            ),
            1 => {}
            _ => self.error_at_with_help(
                "E0658",
                format!(
                    "this pattern can describe more than one member of `{}`",
                    subject_ty.display()
                ),
                pattern_span,
                vec![
                    "compare the field that tells the members apart with its literal, as in `{ kind: \"circle\" }`"
                        .to_string(),
                ],
            ),
        }
    }

    pub(super) fn check_switch_case(&mut self, value: &Expr, subject_ty: &ValueType) {
        let is_literal = match value.kind() {
            ExprKind::Neg(number) => is_plain_literal(number),
            _ => is_plain_literal(value),
        };
        if is_literal {
            self.check_literal_pattern(value, subject_ty);
            return;
        }
        let actual = self.check_expr(value);
        let (ValueType::Known(subject), false) = (subject_ty, matches!(actual, ValueType::Error))
        else {
            return;
        };
        if matches!(
            transparent_type(subject),
            Type::Optional(_) | Type::Union(_)
        ) {
            self.error_on_expr(
                "E0658",
                format!("a `case` over `{subject}` can only be a literal"),
                value,
            );
        } else if !self.is_assignable(subject, &actual) {
            self.error_on_expr(
                "E0308",
                format!(
                    "this `case` must be `{subject}`, found `{}`",
                    actual.display()
                ),
                value,
            );
        }
    }

    fn check_literal_pattern(&mut self, literal: &Expr, subject_ty: &ValueType) {
        if matches!(subject_ty, ValueType::Error | ValueType::Unknown)
            || matches!(literal.kind(), ExprKind::Null | ExprKind::None)
        {
            return;
        }
        self.check_literal_against(literal, std::slice::from_ref(subject_ty));
    }

    /// Whether the literal can be a value of one of the types. Says so where
    /// the literal is written when it cannot.
    fn check_literal_against(&mut self, literal: &Expr, types: &[ValueType]) -> bool {
        let actual = self.check_expr(literal);
        if matches!(actual, ValueType::Error) {
            return false;
        }
        let mut fitting = None;
        for ty in types {
            let Some(expected) = concrete_value_type(ty) else {
                return true;
            };
            if self.literal_fits(literal, &expected, &actual) {
                fitting = Some(expected);
                break;
            }
        }
        let Some(fitting) = fitting else {
            let expected = types.iter().map(ValueType::display).collect::<Vec<_>>();
            let wants_float = types
                .iter()
                .filter_map(concrete_value_type)
                .any(|ty| is_float_type(transparent_type(&ty)));
            let help = match integer_literal_value(literal) {
                Some(number) if wants_float => vec![format!("write it as `{number}.0`")],
                _ => Vec::new(),
            };
            self.error_at_with_help(
                "E0308",
                format!(
                    "this pattern must be `{}`, found `{}`",
                    expected.join(" | "),
                    actual.display()
                ),
                literal.span,
                help,
            );
            return false;
        };
        let before = self.diagnostics.len();
        self.require_integer_literal_fits(&fitting, literal);
        self.diagnostics.len() == before
    }

    fn literal_fits(&self, literal: &Expr, expected: &Type, actual: &ValueType) -> bool {
        match transparent_type(expected) {
            Type::Lit(member) => literal_expr_matches(member, literal),
            Type::Optional(inner) => self.literal_fits(literal, inner, actual),
            Type::Union(members) => members
                .iter()
                .any(|member| self.literal_fits(literal, member, actual)),
            Type::Named(name) if self.type_aliases.contains_key(name) => {
                self.literal_fits(literal, &self.type_aliases[name], actual)
            }
            Type::Char => {
                matches!(literal.kind(), ExprKind::StrLit(text) if text.chars().count() == 1)
            }
            _ => self.is_assignable(expected, actual),
        }
    }
}

fn is_plain_literal(value: &Expr) -> bool {
    matches!(
        value.kind(),
        ExprKind::IntLit(_)
            | ExprKind::UIntLit(_)
            | ExprKind::FloatLit(_)
            | ExprKind::StrLit(_)
            | ExprKind::BoolLit(_)
    )
}

/// Whether a pattern accepts every value its subject can hold.
fn matches_anything(pattern: &MatchPattern) -> bool {
    match pattern {
        MatchPattern::Binding(_) | MatchPattern::Wildcard => true,
        MatchPattern::Object(fields) => fields.iter().all(|field| field.literal.is_none()),
        MatchPattern::Or(alternatives) => alternatives.iter().any(matches_anything),
        _ => false,
    }
}

fn names_boolean(pattern: &MatchPattern, wanted: bool) -> bool {
    match pattern {
        MatchPattern::Lit(literal) => {
            matches!(literal.kind(), ExprKind::BoolLit(value) if *value == wanted)
        }
        MatchPattern::Or(alternatives) => alternatives
            .iter()
            .any(|alternative| names_boolean(alternative, wanted)),
        _ => false,
    }
}

/// Whether a pattern that can match a variant matches all its values.
fn covers_variant(pattern: &MatchPattern, variant: &Type) -> bool {
    match pattern {
        MatchPattern::Lit(literal) => match transparent_type(variant) {
            Type::Lit(expected) => literal_expr_matches(expected, literal),
            Type::Optional(_) | Type::Never => true,
            _ => false,
        },
        MatchPattern::Object(pattern) => {
            let Type::Object(fields) = transparent_type(variant) else {
                return false;
            };
            pattern.iter().all(|wanted| {
                wanted.literal.is_none()
                    || fields
                        .iter()
                        .find(|field| field.name == wanted.key)
                        .is_some_and(|field| {
                            matches!(transparent_type(&field_value_type(field)), Type::Lit(_))
                        })
            })
        }
        MatchPattern::Or(alternatives) => alternatives
            .iter()
            .any(|alternative| covers_variant(alternative, variant)),
        _ => true,
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/match_patterns.rs"]
mod tests;
