use super::*;

impl TypeChecker {
    /// A bare literal type (`"active"`, `42`, `true`) as a standalone annotation
    /// on a binding or parameter pins the value to a single constant, which the
    /// value already is, so it is rejected. Literal types stay valid inside a
    /// union (`"a" | "b"`) and object fields (tagged unions), which are not bare.
    pub(super) fn reject_bare_literal_annotation(&mut self, ty: &Type, subject: Option<&str>) {
        let resolved = match ty {
            Type::Named(name) => self
                .type_aliases
                .get(name)
                .cloned()
                .unwrap_or_else(|| ty.clone()),
            _ => ty.clone(),
        };
        if let Type::Lit(expr) = &resolved {
            let display = crate::ast::lit_display(expr);
            self.error_on_declaration(
                "E0316",
                format!(
                    "a bare literal type `{display}` cannot be used as an annotation; use its primitive type (`string`, `i32`, `boolean`, …) or a union like `\"a\" | \"b\"`"
                ),
                subject,
            );
        }
    }

    /// The type of an expression, asked outside the scope that declares its names,
    /// a loop condition is inspected here after the loop scope is gone, and the
    /// `for` binding it mentions no longer resolves. The question is a query, not a
    /// check, so whatever it complained about is discarded.
    pub(super) fn probe_expr(&mut self, expr: &Expr) -> ValueType {
        let reported = self.diagnostics.len();
        let ty = self.check_expr(expr);
        self.diagnostics.truncate(reported);
        ty
    }

    pub(super) fn check_expr(&mut self, expr: &Expr) -> ValueType {
        self.check_expr_with_expected(expr, None)
    }

    pub(super) fn check_expr_as(&mut self, expr: &Expr, expected: &Type) -> ValueType {
        // Resolve an alias name (e.g. `Keys = keyof T` → a literal union) so a
        // literal expression can be matched against the literal type it names.
        let resolved = match expected {
            Type::Named(name) => self
                .type_aliases
                .get(name)
                .cloned()
                .unwrap_or_else(|| expected.clone()),
            _ => expected.clone(),
        };
        // A function that throws is refused where the function type it is used
        // as does not declare what it throws: whoever calls a value of that type
        // is never told to handle it.
        if matches!(
            transparent_type(&resolved),
            Type::Function { .. } | Type::GenericFunction { .. }
        ) {
            let declared = match &resolved {
                Type::Throws { effects, .. } => effects.clone(),
                _ => Vec::new(),
            };
            let undeclared = self
                .expression_function_effects(expr)
                .into_iter()
                .filter(|effect| !declared.contains(effect))
                .map(|effect| effect.to_string())
                .collect::<Vec<_>>();
            if !undeclared.is_empty() {
                let undeclared = undeclared.join(" | ");
                let shown = transparent_type(&resolved).to_string();
                self.error_at_with_help(
                    "E3298",
                    format!(
                        "a function that throws `{undeclared}` cannot be used as `{shown}`, which does not declare it"
                    ),
                    expr.span,
                    vec![format!(
                        "write the type as `{shown} throws {undeclared}` and handle the call where it is made"
                    )],
                );
            }
        }
        // Hooked on the expected type rather than on the `cors(...)` call site so
        // that `const cors: CorsOptions = { ... }` is checked too: the example
        // that names the value is the one a program is most likely to copy.
        // Through the `?`: `fetch`'s options parameter is `FetchOptions?`, and
        // without looking past it the literal is compared to an optional and
        // the named branch below never runs.
        let resolved_named = match transparent_type(&resolved) {
            Type::Optional(inner) => (**inner).clone(),
            other => other.clone(),
        };
        if let (Type::Named(name), ExprKind::ObjectLit(fields)) = (&resolved_named, expr.kind()) {
            if name == "CorsOptions" {
                self.check_http_cors_literals(fields);
            }
            // Hooked on the expected type rather than on the call, so it
            // reaches `fetch(url, { method })` and `fetch.post(url, { method })`
            // alike. Worth its own message because a reader arriving from the
            // web `fetch` will write it, and the generic "unknown property"
            // would leave them looking for a spelling rather than a verb.
            if name == "FetchOptions" {
                if let Some((_, value)) = fields.iter().find(|(field, _)| field == "method") {
                    self.error_at_with_help(
                        "E3295",
                        "`method` is not a `fetch` option; the verb is what names it".to_string(),
                        value.span,
                        vec![
                            "write `fetch.post(url, ...)`, `fetch.put(url, ...)` and so on; a plain `fetch(url, ...)` sends `GET`".to_string(),
                        ],
                    );
                }
            }
        }
        // A `char` is written as a string literal of exactly one Unicode scalar
        // value: `const letter: char = 'A';`. The annotation is what makes it a
        // `char`, the quotes carry no meaning, so `"A"` reads the same. A
        // literal of any other length is not a character.
        if matches!(transparent_type(&resolved), Type::Char) {
            if let ExprKind::StrLit(text) = expr.kind() {
                let mut characters = text.chars();
                return match (characters.next(), characters.next()) {
                    (Some(_), None) => ValueType::Known(Type::Char),
                    _ => {
                        self.error_at(
                            "E0708",
                            format!(
                                "a `char` holds exactly one character, but `{text}` has {}",
                                text.chars().count()
                            ),
                            expr.span,
                        );
                        ValueType::Error
                    }
                };
            }
        }
        if let Type::Lit(expected_lit) = transparent_type(&resolved) {
            if literal_expr_matches(expected_lit, expr) {
                return ValueType::Known(resolved.clone());
            }
        }
        // An array literal whose elements are each a member of the expected
        // element union is an array of that union. Without pushing the
        // annotation down, the elements unify on their own to `string` and
        // `const arr: Status[] = ["active", "pending"]` was rejected, valid
        // TypeScript, and the natural way to write a table of states.
        if let Type::Array(element) = transparent_type(&resolved) {
            if matches!(transparent_type(element), Type::Union(_)) {
                if let ExprKind::ArrayLit(values) = expr.kind() {
                    if !values
                        .iter()
                        .any(|value| matches!(value.kind(), ExprKind::Spread(_)))
                    {
                        let element = element.as_ref().clone();
                        for value in values {
                            let value_ty = self.check_expr_as(value, &element);
                            self.require_assignable(
                                &element,
                                &value_ty,
                                expression_subject(value).unwrap_or("array element"),
                                "E0308",
                            );
                        }
                        return ValueType::Known(resolved.clone());
                    }
                }
            }
        }
        // A ternary whose branches are each a member of the expected union is
        // that union. Without pushing the annotation down, the two branches
        // unify on their own to `string`, a type no literal union accepts,
        // and `const s: Status = flag ? "active" : "pending"` was rejected even
        // though each branch names a variant.
        //
        // Checking the branches against the annotation also moves the
        // diagnostic to where the cause is: a bad branch is now reported on
        // that branch, not on the binding it was being assigned to.
        if matches!(transparent_type(&resolved), Type::Union(_)) {
            if let ExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } = expr.kind()
            {
                let condition = self.check_expr(cond);
                if !is_optional_value(&condition) {
                    self.require_bool(&condition, "ternary condition");
                }
                for branch in [then_expr, else_expr] {
                    let branch_ty = self.check_expr_as(branch, &resolved);
                    self.require_assignable(
                        &resolved,
                        &branch_ty,
                        expression_subject(branch).unwrap_or("ternary branch"),
                        "E0308",
                    );
                }
                return ValueType::Known(resolved.clone());
            }
        }
        // A literal expression matching a member of a literal union is typed as
        // the union, so `const c: "a" | "b" = "a"` (and `keyof T` results) assign.
        if let Type::Union(variants) = transparent_type(&resolved) {
            if variants
                .iter()
                .any(|variant| matches!(variant, Type::Lit(lit) if literal_expr_matches(lit, expr)))
            {
                return ValueType::Known(resolved.clone());
            }
        }
        // An object literal checked against a dynamic map types each value
        // against the map's value type; the keys become dynamic string keys.
        if let (
            Type::Map(_, value_ty),
            Expr {
                kind: ExprKind::ObjectLit(fields),
                ..
            },
        ) = (transparent_type(&resolved), expr)
        {
            let value_ty = value_ty.as_ref().clone();
            for (_, value) in fields {
                let actual = self.check_expr_as(value, &value_ty);
                self.require_assignable(&value_ty, &actual, "value", "E0308");
            }
            return ValueType::Known(resolved.clone());
        }
        self.check_expr_with_expected(expr, Some(expected))
    }

    pub(super) fn check_expr_with_expected(
        &mut self,
        expr: &Expr,
        expected: Option<&Type>,
    ) -> ValueType {
        if let Some(expected_ty) = expected {
            if let Some(parsed) = self.check_parse_builtin_at_width(expr, expected_ty) {
                return parsed;
            }
        }
        // A fixed-length array literal checked against a tuple type is typed
        // positionally: each element is checked against the matching tuple slot
        // (recursing into nested tuples and propagating mismatches), so hover
        // and inference report `[i32, string]` instead of `integer literal[]`.
        if let (
            Expr {
                kind: ExprKind::ArrayLit(values),
                ..
            },
            Some(expected_ty),
        ) = (expr, expected)
        {
            if let Type::Tuple(positions) = transparent_type(expected_ty) {
                if positions.len() == values.len()
                    && !values
                        .iter()
                        .any(|value| matches!(value.kind(), ExprKind::Spread(_)))
                {
                    let positions = positions.clone();
                    let element_types = values
                        .iter()
                        .zip(positions.iter())
                        .map(|(value, position)| {
                            let actual = self.check_expr_as(value, position);
                            value_type_to_type(&actual).unwrap_or_else(|| position.clone())
                        })
                        .collect();
                    let ty = ValueType::Known(Type::Tuple(element_types));
                    let ordinal = self.expressions.len() as u32;
                    self.expressions.push(InferredExpression {
                        ordinal,
                        ty: ty.display(),
                    });
                    return ty;
                }
            }
        }
        // An object literal assigned to an interface must pass that interface's
        // field contexts down to its values. This preserves string literal
        // unions inside nested arrays: without it, `{ methods: ["GET"] }`
        // inferred `methods` as `string[]` before the `CorsOptions` contract
        // could check its element literals.
        if let (
            Expr {
                kind: ExprKind::ObjectLit(values),
                ..
            },
            Some(expected_ty),
        ) = (expr, expected)
        {
            if let Some(expected_fields) = self.decorated_object_fields(expected_ty) {
                let mut fields = Vec::with_capacity(values.len());
                for (name, value) in values {
                    let actual = if let Some(field) =
                        expected_fields.iter().find(|field| field.name == *name)
                    {
                        self.check_expr_as(value, &field.ty)
                    } else {
                        self.check_object_field_expr(value)
                    };
                    fields.push((name.clone(), actual));
                }
                let ty = ValueType::Object(fields);
                self.validate_object_literal_decorators(expected_ty, values);
                self.expressions.push(InferredExpression {
                    ordinal: self.expressions.len() as u32,
                    ty: ty.display(),
                });
                return ty;
            }
        }
        let ty = if let ExprKind::ArrowFn {
            is_async,
            type_params,
            params,
            ret_type,
            throws,
            body,
        } = expr.kind()
        {
            self.check_arrow(
                type_params,
                params,
                ret_type,
                throws,
                body,
                expected,
                *is_async,
                expr.span,
            )
        } else {
            self.check_expr_inner(expr, expected)
        };
        if let (
            Expr {
                kind: ExprKind::ObjectLit(fields),
                ..
            },
            Some(expected_ty),
        ) = (expr, expected)
        {
            self.validate_object_literal_decorators(expected_ty, fields);
        }
        let ordinal = self.expressions.len() as u32;
        // An integer literal checked against an integer type reports *that*
        // type to the editor instead of the pending "integer literal" kind:
        // the expected type is what the binding actually gets, so a hover or
        // an inlay hint reading `integer literal` would be noise. Only the
        // recorded string changes here, the value type returned to the rest
        // of the checker is untouched. Same motivation as the tuple case
        // above, which types positionally so hover reads `[i32, string]`
        // rather than `integer literal[]`.
        let recorded = match (&ty, expected) {
            (ValueType::IntegerLiteral, Some(expected_ty))
                if is_integer_type(transparent_type(expected_ty)) =>
            {
                transparent_type(expected_ty).to_string()
            }
            _ => ty.display(),
        };
        self.expressions.push(InferredExpression {
            ordinal,
            ty: recorded,
        });
        ty
    }

    pub(super) fn check_expr_inner(&mut self, expr: &Expr, expected: Option<&Type>) -> ValueType {
        self.span_stack.push(expr.span);
        let result = self.check_expr_kind(expr, expected);
        self.span_stack.pop();
        result
    }

    /// `expected` is the type the surrounding context requires, when it has
    /// one, the annotation on a binding, a parameter type, a return type. It
    /// is only consulted by the arms that cannot type themselves without it;
    /// everything else types bottom-up and is checked against the context by
    /// the caller.
    pub(super) fn check_expr_kind(&mut self, expr: &Expr, expected: Option<&Type>) -> ValueType {
        // `styleText(...)` and `styleText.a.b(...)` are recognized by shape and
        // always produce a `string`; intercept before the generic call paths.
        if let Some(styled) = self.check_style_text(expr) {
            return styled;
        }
        // `figlet(text, "font"?)` is likewise recognized by shape.
        if let Some(rendered) = self.check_figlet(expr) {
            return rendered;
        }
        match expr.kind() {
            // Calling the result of an expression. The callee has to be a
            // function value; there is no name to look a signature up by, so
            // its type is the whole contract.
            ExprKind::CallValue {
                callee,
                type_args,
                args,
            } => {
                if !type_args.is_empty() {
                    self.error(
                        "E0308",
                        "explicit type arguments are only supported when calling a named function"
                            .to_string(),
                        None,
                    );
                }
                let callee_ty = self.check_expr(callee);
                let (params, ret) = match value_type_to_type(&callee_ty) {
                    Some(Type::Function { params, ret }) => (params, *ret),
                    Some(other) => {
                        for arg in args {
                            self.check_expr(arg);
                        }
                        if !matches!(other, Type::Unknown) {
                            self.error_at(
                                "E0618",
                                format!("this expression is not callable: it has type `{other}`"),
                                callee.span,
                            );
                        }
                        return ValueType::Error;
                    }
                    None => {
                        for arg in args {
                            self.check_expr(arg);
                        }
                        return ValueType::Error;
                    }
                };
                if args.len() != params.len() {
                    self.error(
                        "E0061",
                        format!(
                            "this call expects {} argument(s), but {} were provided",
                            params.len(),
                            args.len()
                        ),
                        None,
                    );
                }
                for (arg, param) in args.iter().zip(params.iter()) {
                    let actual = self.check_expr_as(arg, param);
                    self.require_assignable(param, &actual, "call", "E0308");
                }
                for arg in args.iter().skip(params.len()) {
                    self.check_expr(arg);
                }
                ValueType::Known(self.resolve_type_annotation(&ret))
            }
            ExprKind::StrLit(_) | ExprKind::TemplateLit(_) => {
                if let ExprKind::TemplateLit(parts) = expr.kind() {
                    for part in parts {
                        if let TemplatePart::Expr(expr, spec) = part {
                            let ty = self.check_expr(expr);
                            if let Some(spec) = spec {
                                let matches_spec = matches!(&ty, ValueType::Known(known) if match spec {
                                    FormatSpec::FixedPoint(_) => is_float_type(transparent_type(known)),
                                    FormatSpec::ZeroPadded(_) => is_integer_type(transparent_type(known)),
                                });
                                if !matches_spec {
                                    let kind = match spec {
                                        FormatSpec::FixedPoint(_) => "a float",
                                        FormatSpec::ZeroPadded(_) => "an integer",
                                    };
                                    self.error(
                                        "E0717",
                                        format!(
                                            "format specifier `:{}` requires {kind}, found `{}`",
                                            spec.as_written(),
                                            ty.display()
                                        ),
                                        expression_subject(expr),
                                    );
                                }
                            } else if !is_template_value(&ty) {
                                self.error(
                                    "E0277",
                                    format!(
                                        "type `{}` cannot be interpolated into a string",
                                        ty.display()
                                    ),
                                    expression_subject(expr),
                                );
                            }
                        }
                    }
                }
                ValueType::Known(Type::Str)
            }
            ExprKind::RegexLit { flags, .. } => {
                if let Err(message) = regex_runtime_pattern_with_context("", flags, "Regex") {
                    self.error("E0309", message, None);
                }
                ValueType::Known(Type::Regex)
            }
            ExprKind::NewSet { ty, initial } => {
                self.check_new_set(ty.as_ref(), initial.as_deref(), expected)
            }
            ExprKind::NewMap {
                key,
                value,
                initial,
            } => self.check_new_map(key.as_ref(), value.as_ref(), initial.as_deref(), expected),
            ExprKind::IntLit(value) if *value < 0 => ValueType::NegativeIntegerLiteral,
            ExprKind::IntLit(_) => ValueType::IntegerLiteral,
            ExprKind::UIntLit(_) => ValueType::UnsignedIntegerLiteral,
            ExprKind::FloatLit(_) => ValueType::FloatLiteral,
            ExprKind::DecimalLit(_) => ValueType::Known(Type::Decimal),
            ExprKind::BoolLit(_) => ValueType::Known(Type::Bool),
            ExprKind::Null => {
                self.error(
                    "E3080",
                    "`null` is not a value in tyrus; use `T?` for nullable types and omit optional values instead".to_string(),
                    Some("null"),
                );
                ValueType::Error
            }
            ExprKind::None => ValueType::Null,
            ExprKind::ObjectLit(fields) => ValueType::Object(
                fields
                    .iter()
                    .map(|(name, value)| (name.clone(), self.check_object_field_expr(value)))
                    .collect(),
            ),
            ExprKind::ObjectUpdate { base, fields } => {
                let base_ty = self.check_expr(base);
                let Some(mut object_fields) = self.resolve_value_object_fields(&base_ty) else {
                    self.error(
                        "E0308",
                        format!(
                            "object update requires an object, found `{}`",
                            base_ty.display()
                        ),
                        expression_subject(base),
                    );
                    for (_, value) in fields {
                        self.check_expr(value);
                    }
                    return ValueType::Error;
                };

                for (name, value) in fields {
                    let Some(index) = object_fields
                        .iter()
                        .position(|(candidate, _)| candidate == name)
                    else {
                        self.error(
                            "E0609",
                            format!("no field `{name}` in object update"),
                            Some(name),
                        );
                        self.check_expr(value);
                        continue;
                    };
                    let actual = self.check_expr(value);
                    let expected = value_type_to_type(&object_fields[index].1);
                    if let Some(expected) = expected {
                        self.require_assignable(&expected, &actual, name, "E0308");
                        self.require_integer_literal_fits(&expected, value);
                    }
                    object_fields[index].1 = actual;
                }

                if let ValueType::Known(base_type) = &base_ty {
                    self.validate_object_literal_decorators(base_type, fields);
                }

                match base_ty {
                    ValueType::Known(_) => base_ty,
                    _ => ValueType::Object(object_fields),
                }
            }
            ExprKind::ArrayLit(values) => {
                let mut element_types = vec![];
                for value in values {
                    match value.kind() {
                        ExprKind::Spread(inner) => {
                            let inner_ty = self.check_expr(inner);
                            let spread_elem = match &inner_ty {
                                ValueType::Array(elems) if !elems.is_empty() => elems[0].clone(),
                                ValueType::Array(_) => ValueType::Unknown,
                                _ => {
                                    if let Some(Type::Array(elem_ty)) =
                                        transparent_value_type(&inner_ty)
                                    {
                                        ValueType::Known(*elem_ty.clone())
                                    } else if matches!(inner_ty, ValueType::Unknown) {
                                        ValueType::Unknown
                                    } else {
                                        self.error(
                                            "E0308",
                                            format!(
                                                "Spread requires an array, found `{}`",
                                                inner_ty.display()
                                            ),
                                            expression_subject(inner),
                                        );
                                        ValueType::Known(Type::I64)
                                    }
                                }
                            };
                            element_types.push(spread_elem);
                        }
                        _ => {
                            element_types.push(self.check_expr(value));
                        }
                    }
                }
                ValueType::Array(element_types)
            }
            ExprKind::ArrayRepeat { value, count } => {
                // A repeated literal has a statically materialized backing
                // store. Bound its cardinality before code generation so a
                // malformed source cannot make the compiler construct an
                // impractically large IR module or allocation.
                match integer_constant_value(count) {
                    None => {
                        self.error(
                            "E0308",
                            "Array repeat count must be a constant integer".to_string(),
                            expression_subject(count),
                        );
                    }
                    Some(Err(())) => {
                        self.error(
                            "E0308",
                            "Array repeat count overflows".to_string(),
                            expression_subject(count),
                        );
                    }
                    Some(Ok(value)) if !(1..=MAX_ARRAY_REPEAT_COUNT as i128).contains(&value) => {
                        self.error(
                            "E0308",
                            format!(
                                "Array repeat count must be between 1 and {MAX_ARRAY_REPEAT_COUNT}"
                            ),
                            expression_subject(count),
                        );
                    }
                    Some(Ok(_)) => {}
                }
                let element_type = self.check_expr(value);
                // Return array with single element type (inference will fill the rest)
                ValueType::Array(vec![element_type])
            }
            ExprKind::Ident(name) => self.read_symbol(name),
            ExprKind::FieldAccess { object, field } => {
                // `process` is the compiler-provided environment namespace
                // unless a user declaration shadows it.
                if matches!(object.as_ref().kind(), ExprKind::Ident(name) if name == "process")
                    && !self.has_symbol("process")
                {
                    // The process arguments, as `string[]`. Index 0 is the
                    // program's own path, so the user's arguments start at 1.
                    if field == "argv" {
                        return ValueType::Known(Type::Array(Box::new(Type::Str)));
                    }
                    if field == "pid" || field == "ppid" {
                        return ValueType::Known(Type::U32);
                    }
                    if field != "env" {
                        self.error(
                            "E3145",
                            format!("`process` has no member `{field}`; only `process.env`, `process.argv`, `process.pid`, and `process.ppid` are available"),
                            Some(field),
                        );
                        return ValueType::Error;
                    }
                    return match &self.env_fields {
                        Some(fields) => ValueType::Known(Type::Object(fields.clone())),
                        None => {
                            self.error(
                                "E3140",
                                "`process.env` requires an env file configured in tyrus.json under `security.envFile`"
                                    .to_string(),
                                None,
                            );
                            ValueType::Error
                        }
                    };
                }
                if self.is_process_env(object) {
                    let object_ty = self.check_expr(object);
                    if let ValueType::Known(Type::Object(fields)) = &object_ty {
                        if let Some(field_ty) = fields
                            .iter()
                            .find(|candidate| candidate.name == *field)
                            .map(field_value_type)
                        {
                            return ValueType::Known(field_ty);
                        }
                        self.error(
                            "E3141",
                            format!(
                                "environment variable `{field}` is not declared in the env file"
                            ),
                            Some(field),
                        );
                    }
                    return ValueType::Error;
                }
                if let ExprKind::Ident(type_name) = object.as_ref().kind() {
                    if let Some(ty) = numeric_constant_type(type_name, field) {
                        return ValueType::Known(ty);
                    }
                    if matches!(type_name.as_str(), "isize" | "usize")
                        && matches!(field.as_str(), "MIN" | "MAX")
                    {
                        self.error(
                            "E0707",
                            format!(
                                "`{type_name}` has no `{field}`: it is as wide as a pointer on the machine the program is built for, so its bounds are not fixed by the language"
                            ),
                            Some(type_name),
                        );
                        return ValueType::Error;
                    }
                    // Enum member access: `Status.Success` has the enum's type.
                    if self.enums.get(type_name).is_some_and(|enum_info| {
                        enum_info.members.iter().any(|(member, _)| member == field)
                    }) {
                        self.mark_used(type_name);
                        return ValueType::Known(Type::Named(type_name.clone()));
                    }
                    if self.enums.contains_key(type_name) {
                        self.error(
                            "E0609",
                            format!("no member `{field}` on enum `{type_name}`"),
                            Some(field),
                        );
                        return ValueType::Error;
                    }
                }
                let object_ty = self.check_expr(object);
                let field_ty = self.check_field_on_value(object_ty, field);
                // A condition that proved this exact path present makes the
                // value here the payload rather than the optional wrapping it.
                match (&field_ty, expression_path(expr)) {
                    (ValueType::Known(Type::Optional(inner)), Some(path))
                        if self.path_is_narrowed(&path) =>
                    {
                        ValueType::Known(inner.as_ref().clone())
                    }
                    _ => field_ty,
                }
            }
            ExprKind::OptionalFieldAccess { object, field } => {
                let object_ty = self.check_expr(object);
                if matches!(object_ty, ValueType::Error) {
                    return ValueType::Error;
                }
                let Some(Type::Optional(inner)) = concrete_value_type(&object_ty) else {
                    self.error(
                        "E0277",
                        format!(
                            "optional chaining with `?.` requires an optional receiver, found `{}`",
                            object_ty.display()
                        ),
                        expression_subject(object),
                    );
                    return ValueType::Error;
                };
                // The field is read off the present value; the access as a whole
                // stays optional, because the receiver may be absent.
                match self.check_field_on_value(ValueType::Known(*inner), field) {
                    ValueType::Known(Type::Optional(field_ty)) => {
                        ValueType::Known(Type::Optional(field_ty))
                    }
                    ValueType::Known(field_ty) => {
                        ValueType::Known(Type::Optional(Box::new(field_ty)))
                    }
                    other => other,
                }
            }
            ExprKind::IndexAccess { object, index } => {
                // `process.env["X"]` is not supported; guide to member access.
                if self.is_process_env(object) {
                    let suggestion = match index.as_ref().kind() {
                        ExprKind::StrLit(name) => format!("process.env.{name}"),
                        _ => "process.env.<NAME>".to_string(),
                    };
                    self.error(
                        "E3144",
                        format!("`process.env` cannot be indexed; use `{suggestion}`"),
                        None,
                    );
                    return ValueType::Error;
                }
                let object_ty = self.check_expr(object);
                // `row["name"]` is `row.name` when the receiver is a struct: the
                // key is written in the source, so the field it names is known
                // at compile time and the access is a fixed offset. Only a
                // *literal* key qualifies, `row[key]` stays `E0608`, because a
                // struct has no run-time lookup, and only a struct receiver,
                // since `Record<string, T>` is a real hash map whose string
                // index is a genuine lookup and is handled just below.
                if let ExprKind::StrLit(field) = index.kind() {
                    if self.is_struct_like(&object_ty) {
                        return self.check_field_on_value(object_ty, field);
                    }
                }
                // Reading `m[k]` on a map yields `V?`, since the key may be absent
                // at runtime. The index must be assignable to the key type.
                if let ValueType::Known(Type::Map(key, value)) = &object_ty {
                    let key = key.as_ref().clone();
                    let value = value.as_ref().clone();
                    let index_ty = self.check_expr_as(index, &key);
                    self.require_assignable(&key, &index_ty, "index", "E0308");
                    return ValueType::Known(Type::Optional(Box::new(value)));
                }
                let index_ty = self.check_expr(index);
                if !matches!(index_ty, ValueType::IntegerLiteral)
                    && !matches!(
                        index_ty,
                        ValueType::Known(ref ty) if is_integer_type(transparent_type(ty))
                    )
                    && !matches!(index_ty, ValueType::Error | ValueType::Unknown)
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
                // Catch a constant index that is provably out of bounds when the
                // array's length is statically known and stable.
                if let Some(len) = self.known_array_len(object, &object_ty) {
                    self.check_constant_index_bounds(index, len, expression_subject(object));
                }
                match object_ty {
                    ValueType::Known(Type::Tuple(elements)) => {
                        tuple_index_type(&elements, index, self)
                    }
                    ValueType::Known(Type::Array(element)) => ValueType::Known(*element),
                    // Indexing a deeply readonly array or tuple yields a readonly
                    // element, keeping `readonly` transitive through subscripts.
                    ValueType::Known(Type::Readonly(inner)) => match *inner {
                        Type::Tuple(elements) => match tuple_index_type(&elements, index, self) {
                            ValueType::Known(ty) => ValueType::Known(deep_readonly(ty)),
                            other => other,
                        },
                        Type::Array(element) => ValueType::Known(deep_readonly(*element)),
                        other => {
                            self.error(
                                "E0608",
                                format!("cannot index into type `{other}`"),
                                expression_subject(object),
                            );
                            ValueType::Error
                        }
                    },
                    ValueType::Known(Type::Ref(inner)) | ValueType::Known(Type::MutRef(inner)) => {
                        // Auto-deref a borrowed tuple/array before indexing, as Rust does.
                        match *inner {
                            Type::Array(element) => ValueType::Known(*element),
                            Type::Tuple(elements) => tuple_index_type(&elements, index, self),
                            other => {
                                self.error(
                                    "E0608",
                                    format!("cannot index into type `{other}`"),
                                    expression_subject(object),
                                );
                                ValueType::Error
                            }
                        }
                    }
                    ValueType::Array(values) => infer_array_element_type(&values)
                        .map(ValueType::Known)
                        .unwrap_or(ValueType::Unknown),
                    ValueType::Error => ValueType::Error,
                    other => {
                        self.error(
                            "E0608",
                            format!("cannot index into type `{}`", other.display()),
                            expression_subject(object),
                        );
                        ValueType::Error
                    }
                }
            }
            ExprKind::Borrow {
                mutable,
                name,
                place,
            } => {
                // The reference is to the part that was written, while the
                // binding that must outlive it is the root. Reading the place
                // is also what reports a field that does not exist, at the
                // field rather than at the `&`.
                let borrowed = match place {
                    Some(place) => self.check_expr(place),
                    None => self.read_symbol(name),
                };
                match borrowed {
                    ValueType::Known(ty) if *mutable => {
                        // A mutable borrow can grow or shrink the array elsewhere.
                        self.invalidate_array_len(name);
                        ValueType::Known(Type::MutRef(Box::new(ty)))
                    }
                    ValueType::Known(ty) => ValueType::Known(Type::Ref(Box::new(ty))),
                    other => other,
                }
            }
            ExprKind::Unwrap(inner) => {
                let subject = expression_subject(inner).map(str::to_string);
                match self.check_expr(inner) {
                    ValueType::Known(Type::Optional(optional_inner)) => {
                        self.error(
                            "E0716",
                            "forced unwrap of optional value is not allowed".to_string(),
                            subject.as_deref(),
                        );
                        ValueType::Known(*optional_inner)
                    }
                    ValueType::Error => ValueType::Error,
                    actual => {
                        self.error(
                            "E0277",
                            format!("cannot unwrap non-optional type `{}`", actual.display()),
                            expression_subject(inner),
                        );
                        ValueType::Error
                    }
                }
            }
            ExprKind::Try(inner) => {
                if self.in_finalizer() {
                    self.error(
                        "E0D06",
                        format!(
                            "`?` cannot appear inside a `{}` body",
                            self.active_finalizer_name().unwrap_or("defer")
                        ),
                        None,
                    );
                    self.check_expr(inner);
                    return ValueType::Error;
                }
                let actual = self.check_expr(inner);
                match actual {
                    ValueType::Known(Type::Result { success, error }) => {
                        let Some(expected) = self.expected_return.as_ref() else {
                            self.error(
                                "E3077",
                                "`?` can only be used inside a function returning `Result`"
                                    .to_string(),
                                expression_subject(inner),
                            );
                            return ValueType::Error;
                        };
                        let Type::Result {
                            error: expected_error,
                            ..
                        } = expected
                        else {
                            self.error(
                                "E3078",
                                "`?` requires the enclosing function to return `Result<T, E>`"
                                    .to_string(),
                                expression_subject(inner),
                            );
                            return ValueType::Error;
                        };
                        if *error != **expected_error {
                            self.error(
                                "E3071",
                                format!("`?` propagates `{error}`, but the enclosing function returns `{expected_error}` as its error type"),
                                expression_subject(inner),
                            );
                        }
                        ValueType::Known(*success)
                    }
                    ValueType::Error => ValueType::Error,
                    other => {
                        self.error(
                            "E3076",
                            format!(
                                "`?` requires a `Result<T, E>` value, found `{}`",
                                other.display()
                            ),
                            expression_subject(inner),
                        );
                        ValueType::Error
                    }
                }
            }
            ExprKind::Not(inner) => {
                let actual = self.check_expr(inner);
                // `!opt` tests absence, so an optional operand is accepted.
                if !is_optional_value(&actual) && !is_result_value(&actual) {
                    self.require_bool(&actual, "operand of `!`");
                }
                ValueType::Known(Type::Bool)
            }
            ExprKind::Neg(inner) => {
                let actual = self.check_expr(inner);
                if !is_numeric(&actual) {
                    self.error(
                        "E0308",
                        format!(
                            "operand of unary `-` must be a number, found `{}`",
                            actual.display()
                        ),
                        expression_subject(inner),
                    );
                }
                if matches!(
                    actual,
                    ValueType::IntegerLiteral | ValueType::NegativeIntegerLiteral
                ) {
                    return ValueType::NegativeIntegerLiteral;
                }
                actual
            }
            ExprKind::BitNot(inner) => {
                let actual = self.check_expr(inner);
                if !is_integer_value(&actual) {
                    self.error(
                        "E0308",
                        format!(
                            "operand of unary `~` must be an integer, found `{}`",
                            actual.display()
                        ),
                        expression_subject(inner),
                    );
                }
                actual
            }
            ExprKind::Typeof(inner) => {
                self.check_expr(inner);
                ValueType::Known(Type::Str)
            }
            ExprKind::BinOp { op, left, right } => self.check_binary(op, left, right),
            ExprKind::ChainedComparison { terms, ops } => self.check_chained_comparison(terms, ops),
            // `left |> right` has two modes. If the RHS contains `%`, evaluate
            // it with `%` bound to the LHS type. Otherwise keep the existing
            // first-argument injection fallback.
            ExprKind::Pipeline { left, right } => {
                if contains_outer_topic(right) {
                    let topic = self.check_expr(left);
                    self.topic_stack.push(topic);
                    let result = self.check_expr(right);
                    self.topic_stack.pop();
                    result
                } else {
                    match desugar_pipeline(left, right) {
                        Some(call) => self.check_expr(&call),
                        None => {
                            self.error(
                                "E3290",
                                "the right side of `|>` must be a function or contain `%`"
                                    .to_string(),
                                expression_subject(right),
                            );
                            self.check_expr(left);
                            ValueType::Error
                        }
                    }
                }
            }
            ExprKind::Topic => {
                if let Some(topic) = self.topic_stack.last() {
                    topic.clone()
                } else {
                    self.error(
                        "E3291",
                        "`%` can only be used on the right side of `|>`".to_string(),
                        Some("%"),
                    );
                    ValueType::Error
                }
            }
            ExprKind::FnCall {
                callee,
                type_args,
                args,
            } => self.check_call(callee, type_args, args, expr.span),
            ExprKind::MethodCall {
                object,
                method,
                method_span,
                type_args,
                args,
            } => {
                // `Array.withCapacity(n)` infers its element type from the
                // surrounding type annotation. Intercept before the general
                // method-call path, which discards the expected type.
                if matches!(object.kind(), ExprKind::Ident(name) if name == "Array")
                    && !self.has_symbol("Array")
                    && method == "withCapacity"
                {
                    if let Some(expected) = expected {
                        if let Type::Array(_element) = transparent_type(expected) {
                            if args.len() != 1 {
                                self.error(
                                    "E0061",
                                    format!(
                                        "`Array.withCapacity` expects 1 argument, but {} were provided",
                                        args.len()
                                    ),
                                    Some(method),
                                );
                            } else {
                                let actual =
                                    self.check_expr_as(args.first().unwrap(), &Type::Usize);
                                self.require_assignable(&Type::Usize, &actual, "capacity", "E0308");
                            }
                            return ValueType::Known(expected.clone());
                        }
                    }
                    // Without an annotation, fall through to the general
                    // path which will report the error.
                }
                let result = self.check_method_call(
                    object,
                    method,
                    Some(*method_span),
                    type_args,
                    args,
                    false,
                );
                self.update_len_after_method(object, method, args);
                result
            }
            ExprKind::OptionalMethodCall {
                object,
                method,
                type_args,
                args,
            } => {
                let result = self.check_method_call(object, method, None, type_args, args, true);
                self.update_len_after_method(object, method, args);
                result
            }
            ExprKind::ArrowFn { .. } => unreachable!("arrow functions are checked contextually"),
            ExprKind::PrefixIncr(inner) | ExprKind::PrefixDecr(inner) => {
                let actual = self.check_expr(inner);
                self.require_mutable_numeric_target(inner, &actual);
                actual
            }
            ExprKind::PostfixIncr(inner) | ExprKind::PostfixDecr(inner) => {
                let actual = self.check_expr(inner);
                self.require_mutable_numeric_target(inner, &actual);
                actual
            }
            ExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                let condition = self.check_expr(cond);
                if !is_optional_value(&condition) {
                    self.require_bool(&condition, "ternary condition");
                }
                // An optional condition narrows its variable to the present type
                // in the branch where it is truthy, exactly like an `if` body.
                let narrow = null_narrowing(cond);
                let then_ty = self.check_expr_narrowed(then_expr, narrow.as_ref(), true);
                let else_ty = self.check_expr_narrowed(else_expr, narrow.as_ref(), false);
                if is_same_value_type(&then_ty, &else_ty) {
                    then_ty
                } else if let Some(else_concrete) = concrete_value_type(&else_ty) {
                    if self.is_assignable(&else_concrete, &then_ty) {
                        ValueType::Known(else_concrete)
                    } else {
                        self.error(
                            "E0308",
                            format!(
                                "ternary types do not match: `{}` and `{}`",
                                then_ty.display(),
                                else_ty.display()
                            ),
                            expression_subject(cond),
                        );
                        ValueType::Error
                    }
                } else if let Some(then_concrete) = concrete_value_type(&then_ty) {
                    if self.is_assignable(&then_concrete, &else_ty) {
                        ValueType::Known(then_concrete)
                    } else {
                        self.error(
                            "E0308",
                            format!(
                                "ternary types do not match: `{}` and `{}`",
                                then_ty.display(),
                                else_ty.display()
                            ),
                            expression_subject(cond),
                        );
                        ValueType::Error
                    }
                } else {
                    self.error(
                        "E0308",
                        format!(
                            "ternary types do not match: `{}` and `{}`",
                            then_ty.display(),
                            else_ty.display()
                        ),
                        expression_subject(cond),
                    );
                    ValueType::Error
                }
            }
            ExprKind::If {
                cond,
                then_block,
                else_block,
            } => {
                let condition = self.check_expr(cond);
                if !is_optional_value(&condition) {
                    self.require_bool(&condition, "if condition");
                }
                let null_narrow = null_narrowing(cond);
                let result_narrow = result_narrowing(cond);
                let typeof_narrow = typeof_narrowing(cond);
                let discriminant_narrow = discriminant_narrowing(cond);
                let is_narrow = is_narrowing(cond);
                let known_condition = self.known_integer_condition(cond);
                let initial_lengths = self.array_length_snapshot();
                self.check_narrowed_block(
                    then_block,
                    null_narrow.as_ref(),
                    result_narrow.as_ref(),
                    typeof_narrow.as_ref(),
                    discriminant_narrow.as_ref(),
                    is_narrow.as_ref(),
                    true,
                    known_condition == Some(true),
                );
                let then_lengths = self.array_length_snapshot();
                if known_condition == Some(false) {
                    self.restore_array_lengths(&initial_lengths);
                }
                if let Some(block) = else_block {
                    self.check_narrowed_block(
                        block,
                        null_narrow.as_ref(),
                        result_narrow.as_ref(),
                        typeof_narrow.as_ref(),
                        discriminant_narrow.as_ref(),
                        is_narrow.as_ref(),
                        false,
                        known_condition == Some(false),
                    );
                }
                match known_condition {
                    Some(true) => self.restore_array_lengths(&then_lengths),
                    Some(false) if else_block.is_none() => {
                        self.restore_array_lengths(&initial_lengths)
                    }
                    _ => {}
                }
                ValueType::Known(Type::Void)
            }
            ExprKind::Loop { body } => {
                self.invalidate_loop_mutations(body);
                let value_type = Rc::new(RefCell::new(None));
                self.control_stack.push(ControlContext::LoopExpr {
                    value_type: value_type.clone(),
                });
                self.branch_depth += 1;
                self.check_block(body);
                self.branch_depth -= 1;
                self.control_stack.pop();
                let loop_type = value_type.borrow().clone();
                match loop_type {
                    Some(ty) => ValueType::Known(ty),
                    // A loop with no `break` never exits (infinite), and a loop
                    // whose breaks carry no value yields nothing: both are void.
                    None => ValueType::Known(Type::Void),
                }
            }
            ExprKind::TypeAssert { value, ty } => {
                let source = self.check_expr(value);
                self.check_type_assertion(&source, ty, value);
                ValueType::Known(ty.clone())
            }
            ExprKind::ConstAssert(value) => {
                if !is_const_assertion_value(value) {
                    self.error(
                        "E1355",
                        "`as const` can only be applied to literals, arrays, and object literals"
                            .to_string(),
                        expression_subject(value),
                    );
                }
                self.check_expr(value);
                ValueType::Known(const_assertion_type(value))
            }
            ExprKind::Comptime(value) => self.check_expr(value),
            ExprKind::Spread(inner) => self.check_expr(inner),
            ExprKind::Await(inner) => {
                if let Some(name) = self.live_mutex_guard_name() {
                    self.error_at(
                        "E3034",
                        format!(
                            "`{name}` is a lock guard still holding a lock; it cannot be alive across `await`, holding a lock across a suspension point is a common source of deadlock and starvation"
                        ),
                        expr.span,
                    );
                }
                if self.async_function_stack.last() != Some(&true) {
                    self.error_at_with_help(
                        "E3000",
                        "`await` can only be used inside an async function".to_string(),
                        expr.span,
                        vec!["move this `await` into an `async` function or mark its enclosing function `async`".to_string()],
                    );
                }
                let previous_awaited = self.awaited_operand.replace(inner.span);
                let awaits_spawn_directly = self.is_spawn_task_call(inner);
                let awaits_spawn_join_chain = matches!(
                    inner.kind(),
                    ExprKind::MethodCall { object, method, .. }
                        if method == "join" && self.is_spawn_task_call(object)
                );
                let actual = self.check_expr(inner);
                self.awaited_operand = previous_awaited;
                if let ExprKind::Ident(name) = inner.kind() {
                    if matches!(&actual, ValueType::Known(ty) if promise_payload(ty).is_some()) {
                        if self.is_promise_awaited(name, inner.span) {
                            self.error_at_with_help(
                                "E3006",
                                format!(
                                    "`{name}` was already consumed by an earlier `await`; a `Promise<T>` can only be awaited once"
                                ),
                                inner.span,
                                vec![
                                    "store the awaited value in a binding and read that instead of awaiting `{name}` again"
                                        .replace("{name}", name),
                                ],
                            );
                        } else {
                            self.mark_promise_awaited(name, inner.span);
                        }
                    }
                }
                if awaits_spawn_directly {
                    self.error_at_with_help(
                        "E3031",
                        "awaiting `spawn(...)` directly defeats the purpose of running it in the background".to_string(),
                        inner.span,
                        vec!["call the task function directly instead of `spawn(...)`, or store the `JoinHandle` and `await` its `.join()` later".to_string()],
                    );
                    return ValueType::Error;
                }
                if awaits_spawn_join_chain {
                    self.error_at_with_help(
                        "E3031",
                        "awaiting `spawn(...).join()` in the same expression defeats the purpose of running it in the background".to_string(),
                        inner.span,
                        vec!["store the `JoinHandle` in a variable, do other work, then `await` its `.join()`".to_string()],
                    );
                    // Falls through to the normal unwrapping below instead of
                    // returning early: `actual` here is `Promise<T>` (the
                    // `.join()` call's own return type), and `await` still
                    // has to peel it down to `T`, exactly as it would for any
                    // other `Promise<T>`, the diagnostic just rides along.
                }
                match actual {
                    ValueType::Known(ty) => match promise_payload(&ty) {
                        Some(payload) => ValueType::Known(payload.clone()),
                        None => {
                            if is_external_thenable(&ty, &self.interfaces) {
                                self.error(
                                    "E3008",
                                    "external thenables are not supported; `await` accepts only the native `Promise<T>` type"
                                        .to_string(),
                                    expression_subject(inner),
                                );
                            } else {
                                self.error(
                                    "E3001",
                                    format!("`await` expects `Promise<T>`, found `{ty}`"),
                                    expression_subject(inner),
                                );
                            }
                            ValueType::Error
                        }
                    },
                    ValueType::Error => ValueType::Error,
                    ValueType::Unknown => ValueType::Unknown,
                    other => {
                        self.error(
                            "E3001",
                            format!("`await` expects `Promise<T>`, found `{}`", other.display()),
                            expression_subject(inner),
                        );
                        ValueType::Error
                    }
                }
            }
            ExprKind::In { key, object } => self.check_in(key, object),
            ExprKind::Is { expr, ty } => self.check_is(expr, ty),
            ExprKind::Range { start, end, .. } => {
                let start_ty = self.check_expr(start);
                let end_ty = self.check_expr(end);
                match self.numeric_result("..", &start_ty, &end_ty, start, end) {
                    ValueType::Error => ValueType::Error,
                    ValueType::Unknown => ValueType::Known(Type::Range(Box::new(Type::Unknown))),
                    ValueType::Known(elem) => ValueType::Known(Type::Range(Box::new(elem))),
                    _ => unreachable!("numeric_result only ever returns Known, Unknown or Error"),
                }
            }
        }
    }

    pub(super) fn check_typeof_category_literal(&mut self, left: &Expr, right: &Expr) {
        let literal = match (left.kind(), right.kind()) {
            (ExprKind::Typeof(_), ExprKind::StrLit(_)) => right,
            (ExprKind::StrLit(_), ExprKind::Typeof(_)) => left,
            _ => return,
        };
        let ExprKind::StrLit(name) = literal.kind() else {
            return;
        };
        if crate::typeof_category::is_typeof_category(name) || self.is_producible_typeof_name(name)
        {
            return;
        }
        let mut help = Vec::new();
        if let Some(category) = crate::typeof_category::typeof_category_suggestion(name) {
            help.push(format!("replace `\"{name}\"` with `\"{category}\"`"));
        }
        let categories = crate::typeof_category::TYPEOF_CATEGORIES
            .iter()
            .map(|category| format!("`\"{category}\"`"))
            .collect::<Vec<_>>()
            .join(", ");
        help.push(format!("`typeof` produces one of {categories}"));
        self.error_at_with_help(
            "E0795",
            format!("`typeof` never produces `\"{name}\"`, so this comparison is constant"),
            literal.span,
            help,
        );
    }

    pub(super) fn check_binary(&mut self, op: &BinOp, left: &Expr, right: &Expr) -> ValueType {
        // `&&`/`||` short-circuit, so the right operand is checked with the
        // left's narrowing applied; both accept optional operands (present/
        // absent truthiness), like an `if` condition.
        if matches!(op, BinOp::And | BinOp::Or) {
            let left_ty = self.check_expr(left);
            if !is_optional_value(&left_ty) {
                self.require_bool(&left_ty, "left logical operand");
            }
            let narrow = null_narrowing(left);
            let right_ty =
                self.check_expr_narrowed(right, narrow.as_ref(), matches!(op, BinOp::And));
            if !is_optional_value(&right_ty) {
                self.require_bool(&right_ty, "right logical operand");
            }
            self.warn_validator_fact_condition(op, left, right);
            return ValueType::Known(Type::Bool);
        }
        if matches!(op, BinOp::Eq | BinOp::Neq) {
            self.check_typeof_category_literal(left, right);
        }
        let left_ty = self.check_expr(left);
        let right_ty = self.check_expr(right);
        match op {
            BinOp::Add => {
                if is_string(&left_ty) || is_string(&right_ty) {
                    if is_string(&left_ty) && is_string(&right_ty) {
                        ValueType::Known(Type::Str)
                    } else {
                        self.binary_mismatch("+", &left_ty, &right_ty, left, right)
                    }
                } else {
                    self.numeric_result("+", &left_ty, &right_ty, left, right)
                }
            }
            BinOp::Sub => self.numeric_result("-", &left_ty, &right_ty, left, right),
            BinOp::Mul => self.numeric_result("*", &left_ty, &right_ty, left, right),
            BinOp::Div => self.numeric_result("/", &left_ty, &right_ty, left, right),
            BinOp::Mod => self.numeric_result("%", &left_ty, &right_ty, left, right),
            BinOp::Pow => self.numeric_result("**", &left_ty, &right_ty, left, right),
            BinOp::Gt | BinOp::Lt | BinOp::Gte | BinOp::Lte => {
                self.numeric_result("comparison", &left_ty, &right_ty, left, right);
                self.warn_validator_fact_condition(op, left, right);
                ValueType::Known(Type::Bool)
            }
            BinOp::Eq | BinOp::Neq => {
                if matches!(left.kind(), ExprKind::None) || matches!(right.kind(), ExprKind::None) {
                    let optional = if matches!(left.kind(), ExprKind::None) {
                        right
                    } else {
                        left
                    };
                    let help = if let ExprKind::Ident(name) = optional.kind() {
                        format!(
                            "use `if ({name})` to test presence or `if (!{name})` to test absence"
                        )
                    } else {
                        "use presence narrowing with `if (value)` or `if (!value)`".to_string()
                    };
                    let none = if matches!(left.kind(), ExprKind::None) {
                        left
                    } else {
                        right
                    };
                    self.error_at_with_help(
                        "E3079",
                        "optional presence cannot be compared with `None`".to_string(),
                        none.span,
                        vec![help],
                    );
                }
                if value_type_is_decimal(&left_ty) != value_type_is_decimal(&right_ty) {
                    self.error(
                        "E0308",
                        format!(
                            "cannot compare `decimal` with `{}` without an explicit conversion",
                            if value_type_is_decimal(&left_ty) {
                                right_ty.display()
                            } else {
                                left_ty.display()
                            }
                        ),
                        expression_subject(right),
                    );
                } else if !types_overlap(&left_ty, &right_ty) {
                    self.error(
                        "E0308",
                        format!(
                            "cannot compare `{}` with `{}`",
                            left_ty.display(),
                            right_ty.display()
                        ),
                        expression_subject(right),
                    );
                } else if let Some((kind, has_equals)) = self.compared_by_contents(&left_ty) {
                    // The operator has no meaning for these: the code generator
                    // used to abort with an `internal:` error at build time,
                    // after `tyrus check` had reported nothing at all.
                    let operator = if matches!(op, BinOp::Eq) {
                        "==="
                    } else {
                        "!=="
                    };
                    let help = if has_equals {
                        format!("compare them with `left.equals(right)`, which compares {kind} by their contents")
                    } else {
                        "compare the fields that matter, one by one".to_string()
                    };
                    let message = format!(
                        "`{operator}` cannot compare `{}` with `{}`, because {kind} are compared by their contents",
                        left_ty.display(),
                        right_ty.display()
                    );
                    let span = left.span.join(right.span);
                    if span.is_dummy() {
                        self.error("E0369", message, expression_subject(right));
                        if let Some(last) = self.diagnostics.last_mut() {
                            last.help = vec![help];
                        }
                    } else {
                        self.error_at_with_help("E0369", message, span, vec![help]);
                    }
                }
                self.warn_validator_fact_condition(op, left, right);
                ValueType::Known(Type::Bool)
            }
            BinOp::And | BinOp::Or => {
                // Handled above with short-circuit narrowing.
                ValueType::Known(Type::Bool)
            }
            BinOp::BitAnd
            | BinOp::BitOr
            | BinOp::BitXor
            | BinOp::Shl
            | BinOp::Shr
            | BinOp::UShr => {
                if !is_integer_value(&left_ty) || !is_integer_value(&right_ty) {
                    self.binary_mismatch(binop_display_name(op), &left_ty, &right_ty, left, right);
                }
                self.numeric_result(binop_display_name(op), &left_ty, &right_ty, left, right)
            }
            BinOp::NullCoalesce => match &left_ty {
                ValueType::Known(Type::Optional(inner)) => {
                    // The fallback is checked against the payload type, so a
                    // literal takes its meaning from it, `letter ?? 'x'` reads
                    // `'x'` as the `char` the left side promises.
                    let inner = inner.as_ref().clone();
                    let right_ty = self.check_expr_as(right, &inner);
                    self.require_assignable(&inner, &right_ty, "right operand of `??`", "E0308");
                    ValueType::Known(inner)
                }
                ValueType::Unknown | ValueType::Error => left_ty,
                _ => {
                    self.error(
                        "E0277",
                        format!(
                            "left operand of `??` must be optional, found `{}`",
                            left_ty.display()
                        ),
                        expression_subject(left),
                    );
                    ValueType::Error
                }
            },
        }
    }

    pub(super) fn check_object_field_expr(&mut self, expr: &Expr) -> ValueType {
        match expr.kind() {
            ExprKind::StrLit(_)
            | ExprKind::IntLit(_)
            | ExprKind::FloatLit(_)
            | ExprKind::BoolLit(_)
            | ExprKind::Null => {
                let ty = ValueType::Known(Type::Lit(Box::new(expr.clone())));
                self.expressions.push(InferredExpression {
                    ordinal: self.expressions.len() as u32,
                    ty: ty.display(),
                });
                ty
            }
            _ => self.check_expr(expr),
        }
    }

    /// What a function used as a value may throw at the point it is called: a
    /// named function's `throws`, the `throws` a function type declares, or an
    /// arrow function's own `throws`. An `async` function throws nothing where
    /// it is called (its error becomes a rejection), so it contributes none.
    pub(super) fn expression_function_effects(&self, expr: &Expr) -> Vec<Type> {
        match expr.kind() {
            ExprKind::Ident(name) => {
                let symbol_type = self
                    .lookup(name)
                    .and_then(|symbol| value_type_to_type(&symbol.ty));
                if let Some(Type::Throws { effects, .. }) = &symbol_type {
                    return effects.clone();
                }
                let names_a_function = symbol_type.as_ref().is_some_and(|ty| {
                    matches!(
                        transparent_type(ty),
                        Type::Function { .. } | Type::GenericFunction { .. }
                    )
                });
                if names_a_function && !self.async_fns.contains(name) {
                    self.fn_throws.get(name).cloned().unwrap_or_default()
                } else {
                    Vec::new()
                }
            }
            ExprKind::ArrowFn {
                is_async: false,
                throws,
                ..
            } => throws.clone(),
            _ => Vec::new(),
        }
    }

    pub(super) fn check_binary_heap_method(
        &mut self,
        _object: &Expr,
        element: &Type,
        method: &str,
        args: &[Expr],
    ) -> ValueType {
        let (minimum, maximum, return_type) = match method {
            "push" => (1, 1, Type::Void),
            "pop" | "peek" => (0, 0, Type::Optional(Box::new(element.clone()))),
            "len" => (0, 0, Type::Usize),
            "isEmpty" => (0, 0, Type::Bool),
            "clear" => (0, 0, Type::Void),
            _ => {
                self.error(
                    "E0599",
                    format!("no method named `{method}` for `BinaryHeap<{element}>`"),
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
                format!(
                    "`{method}` expects {minimum} argument(s), but {} were provided",
                    args.len()
                ),
                Some(method),
            );
        }
        for arg in args {
            let actual = self.check_expr_as(arg, element);
            self.require_assignable(element, &actual, method, "E0308");
        }
        ValueType::Known(return_type)
    }

    /// Checks a single expression with an optional-presence narrowing applied,
    /// used by ternary branches and `&&`/`||` right operands: they narrow the
    /// same way an `if` body does, but over an expression rather than a block.
    pub(super) fn check_expr_narrowed(
        &mut self,
        expr: &Expr,
        null_narrowing: Option<&(String, bool)>,
        positive_branch: bool,
    ) -> ValueType {
        self.push_scope();
        if let Some((name, non_null_in_then)) = null_narrowing {
            if *non_null_in_then == positive_branch {
                if let Some(symbol) = self.lookup(name).cloned() {
                    if let ValueType::Known(Type::Optional(inner)) = symbol.ty.clone() {
                        self.declare(
                            name,
                            Symbol {
                                ty: ValueType::Known(*inner),
                                ..symbol
                            },
                        );
                    }
                }
            }
        }
        let ty = self.check_expr(expr);
        self.pop_scope();
        ty
    }

    pub(super) fn binary_mismatch(
        &mut self,
        operator: &str,
        left: &ValueType,
        right: &ValueType,
        _left_expr: &Expr,
        right_expr: &Expr,
    ) -> ValueType {
        self.error(
            "E0369",
            format!(
                "operator `{operator}` cannot be applied to `{}` and `{}`",
                left.display(),
                right.display()
            ),
            expression_subject(right_expr),
        );
        ValueType::Error
    }

    /// An integer literal must fit the type it is written against. Nothing else
    /// rejects it: the literal is assignable to every integer type, so without
    /// this check the value silently wraps at code generation, `const a: i32 =
    /// 3_000_000_000` would run as `-1294967296`.
    ///
    /// The caret lands on the literal, which is the value that is wrong, not on
    /// the binding that holds it.
    pub(super) fn require_integer_literal_fits(&mut self, expected: &Type, value: &Expr) {
        let expected = transparent_type(expected).clone();
        // An object literal carries its own literals: `{ red: 300 }` against a
        // `{ red: u8 }` is the same error, one level down.
        if let ExprKind::ObjectLit(fields) = value.kind() {
            let declared = match &expected {
                Type::Object(fields) => Some(fields.clone()),
                Type::Named(name) => self.interfaces.get(name).cloned(),
                _ => None,
            };
            if let Some(declared) = declared {
                for (name, field_value) in fields {
                    let Some(field) = declared.iter().find(|field| &field.name == name) else {
                        continue;
                    };
                    let field_ty = field.ty.clone();
                    self.require_integer_literal_fits(&field_ty, field_value);
                }
            }
            return;
        }
        let Some((min, max)) = integer_type_bounds(&expected) else {
            return;
        };
        let Some(constant) = integer_constant_value(value) else {
            return;
        };
        let literal = match constant {
            Ok(value) => value,
            Err(()) => {
                self.error_at_with_help(
                    "E0706",
                    format!("integer constant expression overflows `{expected}`"),
                    value.span,
                    vec![format!(
                        "keep the operation within the bounds of `{expected}`"
                    )],
                );
                return;
            }
        };
        if literal >= min && max.is_none_or(|max| literal <= max) {
            return;
        }
        let bounds = match max {
            Some(max) => format!("values from {min} to {max}"),
            None => format!("values from {min} up"),
        };
        let value_kind = if is_integer_literal(value) {
            "integer literal"
        } else {
            "integer constant result"
        };
        let mut help = Vec::new();
        if let Some(wider) = narrowest_integer_type_for(literal, &expected) {
            help.push(format!(
                "the narrowest type that holds this value is `{wider}`; widen the type or change the value to fit"
            ));
        } else {
            help.push(format!("keep the value within the bounds of `{expected}`"));
        }
        self.error_at_with_help(
            "E0706",
            format!("{value_kind} `{literal}` does not fit in `{expected}`, which holds {bounds}"),
            value.span,
            help,
        );
    }

    /// An error anchored at `expr` itself, falling back to the name search only
    /// for a synthesized node that has no place in the source.
    pub(super) fn error_on_expr(&mut self, code: &'static str, message: String, expr: &Expr) {
        if expr.span.is_dummy() {
            self.error(code, message, expression_subject(expr));
        } else {
            self.error_at(code, message, expr.span);
        }
    }
}
