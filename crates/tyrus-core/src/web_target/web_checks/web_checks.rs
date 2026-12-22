use super::*;
use crate::analysis::{AnalysisDiagnostic, DiagnosticSeverity};

/// What the browser cannot do, found while lowering the program.
pub(super) struct Finding {
    span: Span,
    severity: DiagnosticSeverity,
    code: &'static str,
    message: String,
    help: String,
}

/// Refuses what has no counterpart in a browser, where it was written.
pub(crate) fn check(program: &Program, types: &SettledTypes) -> Vec<AnalysisDiagnostic> {
    let mut lowered = program.clone();
    let lowering = Lowering::new(program, types);
    for import in &program.imports {
        lowering.inspect_import(import);
    }
    for item in &program.items {
        if let Item::InterfaceDecl { name, fields, .. } = item {
            lowering.inspect_fields(name, fields);
        }
    }
    lowering.program(&mut lowered);
    lowering
        .findings
        .into_inner()
        .into_iter()
        .map(|finding| AnalysisDiagnostic {
            code: finding.code.to_string(),
            range: finding.span.to_range(),
            severity: finding.severity,
            message: finding.message,
            related: Vec::new(),
            help: vec![finding.help],
        })
        .collect()
}

const DECIMAL_HELP: &str =
    "keep the amount as an integer number of cents, or as the `string` a server formatted";

impl Lowering<'_> {
    fn refuse(&self, span: Span, message: String, help: &str) {
        self.report(span, DiagnosticSeverity::Error, "E3319", message, help);
    }

    fn report(
        &self,
        span: Span,
        severity: DiagnosticSeverity,
        code: &'static str,
        message: String,
        help: &str,
    ) {
        let mut findings = self.findings.borrow_mut();
        if findings
            .iter()
            .any(|finding| finding.span == span && finding.code == code)
        {
            return;
        }
        findings.push(Finding {
            span,
            severity,
            code,
            message,
            help: help.to_string(),
        });
    }

    fn inspect_import(&self, import: &ImportDecl) {
        if !import.source.starts_with("tyrus:")
            || WEB_MODULES.contains(&import.source.as_str())
            || import.source == "tyrus:test"
            || import
                .specifiers
                .iter()
                .all(|specifier| specifier.kind == ImportKind::Type)
        {
            return;
        }
        self.report(
            import.span,
            DiagnosticSeverity::Error,
            "E3318",
            format!(
                "module `{}` runs natively and is not available when `project.target` is `web`",
                import.source
            ),
            "remove the import and use what `tyrus:web` provides, or move this code to a program with a native target",
        );
    }

    /// Validator decorators run where a native program builds the value.
    fn inspect_fields(&self, name: &str, fields: &[Field]) {
        let Some(decorator) = fields.iter().find_map(|field| field.decorators.first()) else {
            return;
        };
        self.report(
            decorator.span,
            DiagnosticSeverity::Warning,
            "E3319",
            format!(
                "the validators of `{name}` are not checked when `project.target` is `web`"
            ),
            "validate the form with `createFieldValidator` from `tyrus:web`, and keep the validators where the value is received",
        );
    }

    pub(super) fn inspect(&self, expr: &Expr) {
        match expr.kind() {
            ExprKind::RegexLit { pattern, flags } => {
                if let Err(part) = web_regex::translate(pattern, flags) {
                    self.refuse(
                        expr.span,
                        format!(
                            "`{part}` in a regular expression is not available when `project.target` is `web`"
                        ),
                        "write the pattern without it",
                    );
                }
            }
            ExprKind::FnCall { callee, .. } if callee == "parseDecimal" => self.refuse(
                expr.span,
                "`parseDecimal` is not available when `project.target` is `web`".to_string(),
                DECIMAL_HELP,
            ),
            ExprKind::Borrow {
                mutable: true,
                name,
                place,
            } => self.inspect_mutable_reference(expr, name, place.as_deref()),
            ExprKind::MethodCall {
                object,
                method,
                method_span,
                args,
                ..
            } => self.inspect_method(expr, object, method, *method_span, args),
            ExprKind::OptionalMethodCall {
                object,
                method,
                args,
                ..
            } => self.inspect_method(expr, object, method, expr.span, args),
            _ => {}
        }
        if let Some(ty @ (Type::I128 | Type::U128 | Type::F128)) = self.types.of(expr) {
            self.refuse(
                expr.span,
                format!("`{ty}` values are not available when `project.target` is `web`"),
                "use `i64` or `f64`",
            );
        }
        if self.types.of(expr) == Some(&Type::Decimal)
            || matches!(expr.kind(), ExprKind::DecimalLit(_))
        {
            self.refuse(
                expr.span,
                "`decimal` values are not available when `project.target` is `web`".to_string(),
                DECIMAL_HELP,
            );
        }
    }

    fn inspect_mutable_reference(&self, expr: &Expr, name: &str, place: Option<&Expr>) {
        let referent = place
            .and_then(|place| self.types.of(place))
            .or_else(|| self.types.of(expr));
        let Some(referent) = referent else {
            return;
        };
        if self.is_shared(referent) || matches!(referent, Type::Named(_)) {
            return;
        }
        self.refuse(
            expr.span,
            format!(
                "a `&mut` reference to a `{referent}` is not available when `project.target` is `web`"
            ),
            &format!("return the new value and assign it to `{name}`"),
        );
    }

    fn inspect_method(
        &self,
        expr: &Expr,
        object: &Expr,
        method: &str,
        method_span: Span,
        args: &[Expr],
    ) {
        let span = if method_span.is_dummy() {
            expr.span
        } else {
            method_span
        };
        if let ExprKind::Ident(name) = object.kind() {
            if name == "process" && !self.types.expressions.contains_key(&object.span) {
                self.refuse(
                    span,
                    format!("`process.{method}` is not available when `project.target` is `web`"),
                    "a page has no process; read public environment variables with `process.env`",
                );
                return;
            }
            if method == "fromJson" && self.types.interfaces.contains_key(name) {
                self.refuse(
                    span,
                    format!("`{name}.fromJson` is not available when `project.target` is `web`"),
                    "load the value with `fetchJson`, which returns it already decoded",
                );
                return;
            }
        }
        if self.types.extensions.contains_key(&expr.span) {
            return;
        }
        let Some(receiver) = self.types.of(object) else {
            return;
        };
        let receiver = match receiver {
            Type::Optional(inner) => transparent(inner),
            receiver => receiver,
        };
        if method_home(receiver, method, args, self.types) == MethodHome::Missing {
            self.refuse(
                span,
                format!(
                    "`{method}` of `{receiver}` is not available when `project.target` is `web`"
                ),
                "compute the value with the methods the page has, or on a server",
            );
        }
    }

    /// Describes `tested` for the runtime, and refuses a question JavaScript
    /// values cannot answer.
    pub(super) fn type_description(&self, value: &Expr, tested: &Type, span: Span) -> Expr {
        if let Some(variants) = self.union_variants(value) {
            self.refuse_twin(&variants, tested, "is", span);
        }
        text(&self.description(tested), span)
    }

    /// The variants of the union `value` has, if it has one. A value of type
    /// `unknown` is one of everything that fits in it; a `char` there is the
    /// string it is in a page.
    fn union_variants(&self, value: &Expr) -> Option<Vec<Type>> {
        match skip_references(self.types.expressions.get(&value.span)?) {
            Type::Union(variants) => Some(variants.clone()),
            Type::Unknown => {
                let mut variants = crate::typeof_category::unknown_runtime_variants();
                variants.retain(|variant| *variant != Type::Char);
                Some(variants)
            }
            _ => None,
        }
    }

    fn refuse_twin(&self, variants: &[Type], tested: &Type, operator: &str, span: Span) {
        let wanted = self.description(tested);
        let twin = variants
            .iter()
            .find(|variant| *variant != tested && self.description(variant) == wanted);
        if let Some(twin) = twin {
            self.refuse(
                span,
                format!(
                    "`{tested}` and `{twin}` are the same JavaScript value, so `{operator}` cannot tell them apart when `project.target` is `web`"
                ),
                "give each variant a field with a different literal type and compare that field",
            );
        }
    }

    /// A page has one kind of number, so `1` and `1.0` are one value there and
    /// their text cannot differ.
    pub(super) fn refuse_mixed_numbers(&self, ty: &Type, span: Span) {
        self.refuse(
            span,
            format!(
                "`{}` holds whole and fractional numbers, which are the same JavaScript value, so its text cannot tell them apart",
                shown_type_name(ty)
            ),
            "convert the value to one numeric type before writing it",
        );
    }

    /// What `typeof value` becomes: the name of its type, or for a union the
    /// name of the variant it holds.
    pub(super) fn type_name(&self, value: &Expr, span: Span) -> Option<Expr> {
        let Some(variants) = self.union_variants(value) else {
            let ty = self.types.expressions.get(&value.span)?;
            return Some(text(&shown_type_name(ty), span));
        };
        let mut args = vec![value.clone()];
        for (index, variant) in variants.iter().enumerate() {
            self.refuse_twin(&variants[index..], variant, "typeof", span);
            args.push(text(&self.description(variant), span));
            args.push(text(&shown_type_name(variant), span));
        }
        Some(helper("type_name", args, span))
    }

    /// `typeof value === "string"` on a union asks about one variant, so only
    /// that one has to be told apart from the others.
    pub(super) fn type_name_test(&self, left: &Expr, right: &Expr, span: Span) -> Option<Expr> {
        let (value, name) = match (left.kind(), right.kind()) {
            (ExprKind::Typeof(value), ExprKind::StrLit(name))
            | (ExprKind::StrLit(name), ExprKind::Typeof(value)) => (value, name),
            _ => return None,
        };
        let variants = self.union_variants(value)?;
        let tested = variants
            .iter()
            .find(|variant| shown_type_name(variant) == *name)?;
        self.refuse_twin(&variants, tested, "typeof", span);
        let description = text(&self.description(tested), span);
        Some(helper("is", vec![(**value).clone(), description], span))
    }

    fn description(&self, ty: &Type) -> String {
        match skip_references(ty) {
            Type::Str | Type::Char => "string".to_string(),
            Type::Bool => "boolean".to_string(),
            ty if is_integer(ty) || is_float(ty) => "number".to_string(),
            Type::Array(_) | Type::Tuple(_) => "array".to_string(),
            Type::Function { .. } => "function".to_string(),
            Type::Map(..) => "map".to_string(),
            Type::Set(_) => "set".to_string(),
            Type::Optional(inner) => format!("{}?", self.description(inner)),
            Type::Lit(value) => match value.kind() {
                ExprKind::StrLit(value) => format!("={}", serde_json::Value::from(value.as_str())),
                ExprKind::IntLit(value) => format!("={value}"),
                ExprKind::BoolLit(value) => format!("={value}"),
                _ => "unknown".to_string(),
            },
            Type::Object(fields) => self.object_description(None, fields),
            Type::Named(name) => match self.types.interfaces.get(name) {
                Some(fields) => self.object_description(Some(name), fields),
                None => "unknown".to_string(),
            },
            _ => "unknown".to_string(),
        }
    }

    fn object_description(&self, name: Option<&str>, fields: &[Field]) -> String {
        let mut parts = fields
            .iter()
            .filter(|field| !field.optional && !matches!(field.ty, Type::Optional(_)))
            .map(|field| {
                let kind = match skip_references(&field.ty) {
                    Type::Named(_) | Type::Object(_) => "object".to_string(),
                    ty => self.description(ty),
                };
                format!(
                    "{}:{}",
                    serde_json::Value::from(field.name.as_str()),
                    serde_json::Value::from(kind)
                )
            })
            .collect::<Vec<_>>();
        parts.sort();
        let name = name.map_or("", crate::module_loader::original_global_name);
        format!("{name}{{{}}}", parts.join(","))
    }
}

/// The name `typeof` gives a type.
fn shown_type_name(ty: &Type) -> String {
    match skip_references(ty) {
        Type::Lit(_) => crate::typeof_category::typeof_category(ty).to_string(),
        ty => crate::typeof_name::typeof_name(ty),
    }
}

fn skip_references(ty: &Type) -> &Type {
    match ty {
        Type::Ref(inner) | Type::MutRef(inner) | Type::Readonly(inner) => skip_references(inner),
        _ => ty,
    }
}
