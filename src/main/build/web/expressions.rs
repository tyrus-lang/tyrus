use super::flow::{Flow, UnhandledFailure};
use super::*;

/// The value a `|>` passes on, inside the stage that receives it.
const TOPIC: &str = "__tyrus_topic";

/// Fields of a resource that are read from the resource, not from its value.
const RESOURCE_FIELDS: &[&str] = &["loading", "error", "status", "cancel", "mutate", "refetch"];

fn operator(op: &BinOp) -> &'static str {
    match op {
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Mul => "*",
        BinOp::Div => "/",
        BinOp::Mod => "%",
        BinOp::Pow => "**",
        BinOp::Eq => "===",
        BinOp::Neq => "!==",
        BinOp::Lt => "<",
        BinOp::Lte => "<=",
        BinOp::Gt => ">",
        BinOp::Gte => ">=",
        BinOp::And => "&&",
        BinOp::Or => "||",
        BinOp::NullCoalesce => "??",
        BinOp::BitAnd => "&",
        BinOp::BitOr => "|",
        BinOp::BitXor => "^",
        BinOp::Shl => "<<",
        BinOp::Shr => ">>",
        BinOp::UShr => ">>>",
    }
}

fn is_identifier(name: &str) -> bool {
    !name.starts_with(|character: char| character.is_ascii_digit())
        && name
            .chars()
            .all(|character| character.is_alphanumeric() || character == '_' || character == '$')
        && !name.is_empty()
}

fn builds_object(expr: &Expr) -> bool {
    matches!(
        &expr.kind,
        ExprKind::ObjectLit(_) | ExprKind::ObjectUpdate { .. }
    )
}

impl WebEmitter {
    /// Reads a variable, through its getter when it is a signal.
    pub(super) fn emit_name(&self, name: &str) -> String {
        let written = self.js_name(name);
        if self.signals.contains(name) {
            format!("{written}()")
        } else {
            written
        }
    }

    #[allow(clippy::too_many_lines)]
    pub(super) fn emit_expr_to_string(&mut self, expr: &Expr) -> String {
        match &expr.kind {
            ExprKind::StrLit(s) => serde_json::to_string(s).unwrap_or_else(|_| format!("\"{s}\"")),
            ExprKind::RegexLit { pattern, flags } => format!("/{pattern}/{flags}"),
            ExprKind::IntLit(n) => n.to_string(),
            ExprKind::UIntLit(n) => n.to_string(),
            ExprKind::FloatLit(f) => f.text().to_string(),
            ExprKind::DecimalLit(d) => d.text().to_string(),
            ExprKind::BoolLit(b) => if *b { "true" } else { "false" }.to_string(),
            ExprKind::Null | ExprKind::None => "null".to_string(),
            ExprKind::Ident(name) => self.emit_name(name),
            ExprKind::Topic => TOPIC.to_string(),

            ExprKind::PostfixIncr(inner) => self.emit_step(inner, "+", false),
            ExprKind::PostfixDecr(inner) => self.emit_step(inner, "-", false),
            ExprKind::PrefixIncr(inner) => self.emit_step(inner, "+", true),
            ExprKind::PrefixDecr(inner) => self.emit_step(inner, "-", true),

            ExprKind::BinOp { op, left, right } => {
                let mut left_str = self.emit_expr_to_string(left);
                let right_str = self.emit_expr_to_string(right);
                // JavaScript refuses `-a ** b`, whatever is inside the parentheses of `a`.
                if matches!(op, BinOp::Pow)
                    && matches!(left.kind, ExprKind::Neg(_) | ExprKind::BitNot(_))
                {
                    left_str = format!("({left_str})");
                }
                format!("({left_str} {} {right_str})", operator(op))
            }
            ExprKind::ChainedComparison { terms, ops } => self.emit_chained_comparison(terms, ops),
            ExprKind::Pipeline { left, right } => self.emit_pipeline(left, right),
            ExprKind::In { key, object } => {
                let key = self.emit_expr_to_string(key);
                let object = self.emit_expr_to_string(object);
                format!("({key} in {object})")
            }
            ExprKind::Is { expr, ty } => {
                let value = self.emit_expr_to_string(expr);
                format!(
                    "(typeof {value} === {})",
                    serde_json::Value::from(ty.to_string())
                )
            }
            ExprKind::Not(inner) => format!("!({})", self.emit_expr_to_string(inner)),
            ExprKind::Neg(inner) => format!("-({})", self.emit_expr_to_string(inner)),
            ExprKind::BitNot(inner) => format!("~({})", self.emit_expr_to_string(inner)),
            ExprKind::Typeof(inner) => format!("(typeof {})", self.emit_expr_to_string(inner)),
            ExprKind::Spread(inner) => format!("...{}", self.emit_expr_to_string(inner)),

            ExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                let cond_str = self.emit_expr_to_string(cond);
                let then_str = self.emit_expr_to_string(then_expr);
                let else_str = self.emit_expr_to_string(else_expr);
                format!("({cond_str} ? {then_str} : {else_str})")
            }
            ExprKind::If {
                cond,
                then_block,
                else_block,
            } => {
                let cond_str = self.emit_expr_to_string(cond);
                let then_val = self.emit_value_block(then_block);
                let else_val = else_block
                    .as_ref()
                    .map_or_else(|| "null".to_string(), |block| self.emit_value_block(block));
                format!("({cond_str} ? {then_val} : {else_val})")
            }
            ExprKind::Loop { body } => self.emit_loop_value(body),

            ExprKind::FieldAccess { object, field } => self.emit_field_access(expr, object, field),
            ExprKind::OptionalFieldAccess { object, field } => {
                if let ExprKind::Ident(name) = &object.kind
                    && self.resources.contains(name)
                    && RESOURCE_FIELDS.contains(&field.as_str())
                {
                    return format!("{}?.{field}", self.js_name(name));
                }
                let obj_str = self.emit_expr_to_string(object);
                format!("{obj_str}?.{field}")
            }
            ExprKind::IndexAccess { object, index } => {
                let obj_str = self.emit_expr_to_string(object);
                let idx_str = self.emit_expr_to_string(index);
                format!("{obj_str}[{idx_str}]")
            }

            ExprKind::FnCall { callee, args, .. } => self.emit_function_call(callee, args),
            ExprKind::CallValue { callee, args, .. } => {
                let callee_str = self.emit_expr_to_string(callee);
                let args = self.emit_call_arguments(&callee_str, args);
                if matches!(callee.kind, ExprKind::ArrowFn { .. }) {
                    format!("({callee_str})({args})")
                } else {
                    format!("{callee_str}({args})")
                }
            }
            ExprKind::MethodCall {
                object,
                method,
                args,
                ..
            } => self.emit_method_call(object, method, args),
            ExprKind::OptionalMethodCall {
                object,
                method,
                args,
                ..
            } => {
                let obj_str = self.emit_expr_to_string(object);
                let args = self.emit_arguments(args);
                format!("{obj_str}?.{method}({args})")
            }
            ExprKind::ArrowFn {
                is_async,
                params,
                body,
                ret_type,
                throws,
                ..
            } => self.emit_arrow(
                *is_async,
                params,
                body,
                UnhandledFailure::of(*is_async, ret_type, throws),
            ),

            ExprKind::ObjectLit(fields) => {
                let fields = self.emit_object_fields(fields);
                format!("{{ {} }}", fields.join(", "))
            }
            ExprKind::ObjectUpdate { base, fields } => {
                let mut parts = vec![format!("...{}", self.emit_expr_to_string(base))];
                parts.extend(self.emit_object_fields(fields));
                format!("{{ {} }}", parts.join(", "))
            }
            ExprKind::ArrayLit(elements) => format!("[{}]", self.emit_arguments(elements)),
            ExprKind::ArrayRepeat { value, count } => {
                let value = self.emit_expr_to_string(value);
                let count = self.emit_expr_to_string(count);
                format!("__tyrus_js_repeat({value}, {count})")
            }
            ExprKind::Range {
                start,
                end,
                inclusive,
            } => {
                let start = self.emit_expr_to_string(start);
                let end = self.emit_expr_to_string(end);
                format!("__tyrus_js_range({start}, {end}, {inclusive})")
            }
            ExprKind::NewMap { initial, .. } => {
                let entries = initial
                    .as_ref()
                    .map(|initial| self.emit_expr_to_string(initial))
                    .unwrap_or_default();
                format!("__tyrus_js_map_new({entries})")
            }
            ExprKind::NewSet { initial, .. } => {
                let values = initial
                    .as_ref()
                    .map(|initial| self.emit_expr_to_string(initial))
                    .unwrap_or_default();
                format!("__tyrus_js_set_new({values})")
            }

            ExprKind::JsxElement(elem) => self.emit_jsx_element(elem),
            ExprKind::JsxFragment(frag) => self.emit_jsx_fragment(frag),

            ExprKind::Await(inner) => {
                self.record_await();
                let inner_str = self.emit_expr_to_string(inner);
                format!("(await {inner_str})")
            }
            ExprKind::Try(inner) => {
                self.record_exit();
                format!("__tyrus_js_try({})", self.emit_expr_to_string(inner))
            }
            ExprKind::TypeAssert { value, .. }
            | ExprKind::ConstAssert(value)
            | ExprKind::Comptime(value)
            | ExprKind::Unwrap(value) => self.emit_expr_to_string(value),

            ExprKind::TemplateLit(parts) => self.emit_template(parts),
            ExprKind::Borrow { place, name, .. } => match place {
                Some(place) => self.emit_expr_to_string(place),
                None => self.emit_name(name),
            },
        }
    }

    /// `value++` and the like. A signal is stepped through its setter.
    fn emit_step(&mut self, inner: &Expr, sign: &str, prefix: bool) -> String {
        if let ExprKind::Ident(name) = &inner.kind
            && let Some(setter) = self
                .signal_setters
                .iter()
                .find(|(signal, _)| signal == name)
                .map(|(_, setter)| setter.clone())
        {
            return format!(
                "{}({}() {sign} 1)",
                self.js_name(&setter),
                self.js_name(name)
            );
        }
        let inner = self.emit_expr_to_string(inner);
        if prefix {
            format!("{sign}{sign}{inner}")
        } else {
            format!("{inner}{sign}{sign}")
        }
    }

    fn emit_chained_comparison(&mut self, terms: &[Expr], ops: &[BinOp]) -> String {
        let written = terms
            .iter()
            .map(|term| self.emit_expr_to_string(term))
            .collect::<Vec<_>>();
        let repeats_safely = terms.iter().skip(1).rev().skip(1).all(|term| {
            matches!(
                term.kind,
                ExprKind::Ident(_)
                    | ExprKind::IntLit(_)
                    | ExprKind::FloatLit(_)
                    | ExprKind::StrLit(_)
            )
        });
        let compare = |terms: &[String]| {
            terms
                .windows(2)
                .zip(ops)
                .map(|(pair, op)| format!("{} {} {}", pair[0], operator(op), pair[1]))
                .collect::<Vec<_>>()
                .join(" && ")
        };
        if repeats_safely {
            return format!("({})", compare(&written));
        }
        // Each term is evaluated once, whatever it does.
        let id = self.next_temporary();
        let names = (0..terms.len())
            .map(|index| format!("__tyrus_term_{id}_{index}"))
            .collect::<Vec<_>>();
        format!(
            "(({}) => {})({})",
            names.join(", "),
            compare(&names),
            written.join(", ")
        )
    }

    fn emit_pipeline(&mut self, left: &Expr, right: &Expr) -> String {
        let value = self.emit_expr_to_string(left);
        if !contains_topic(right) {
            let stage = self.emit_expr_to_string(right);
            return if matches!(right.kind, ExprKind::ArrowFn { .. }) {
                format!("({stage})({value})")
            } else {
                format!("{stage}({value})")
            };
        }
        self.enter(Flow::Value { awaits: false });
        let stage = self.emit_expr_to_string(right);
        let awaits = matches!(self.leave(), Some(Flow::Value { awaits: true }));
        let stage = if builds_object(right) {
            format!("({stage})")
        } else {
            stage
        };
        if awaits {
            format!("(await (async ({TOPIC}) => {stage})({value}))")
        } else {
            format!("(({TOPIC}) => {stage})({value})")
        }
    }

    fn emit_field_access(&mut self, expr: &Expr, object: &Expr, field: &str) -> String {
        if let ExprKind::Ident(enum_name) = &object.kind
            && let Some(members) = self.algebraic_enums.get(enum_name)
            && let Some((tag, member)) = members
                .iter()
                .enumerate()
                .find(|(_, member)| member.name == *field)
            && matches!(member.payload, EnumPayload::Unit)
        {
            return format!("({{ tag: {tag}, variant: {field:?} }})");
        }
        if is_process_env_expr(expr) {
            return "__TYRUS_PRIVATE_ENV_ACCESS__".to_string();
        }
        if is_process_env_expr(object) {
            return self
                .public_env
                .get(field)
                .cloned()
                .unwrap_or_else(|| "__TYRUS_PRIVATE_ENV_ACCESS__".to_string());
        }
        if let ExprKind::Ident(name) = &object.kind
            && self.resources.contains(name)
            && RESOURCE_FIELDS.contains(&field)
        {
            return format!("{}.{field}", self.js_name(name));
        }
        let obj_str = self.emit_expr_to_string(object);
        format!("{obj_str}.{field}")
    }

    fn emit_function_call(&mut self, callee: &str, args: &[Expr]) -> String {
        match callee {
            "Ok" | "Err" => {
                let (tag, field) = if callee == "Ok" {
                    (0, "value")
                } else {
                    (1, "error")
                };
                let value = args.first().map_or_else(
                    || "undefined".to_string(),
                    |value| self.emit_expr_to_string(value),
                );
                return format!("({{ tag: {tag}, {field}: {value} }})");
            }
            "__tyrus_js_try" => self.record_exit(),
            _ => {}
        }
        let name = self.js_name(callee);
        let args = self.emit_call_arguments(callee, args);
        format!("{name}({args})")
    }

    fn emit_method_call(&mut self, object: &Expr, method: &str, args: &[Expr]) -> String {
        if let ExprKind::Ident(enum_name) = &object.kind
            && let Some(members) = self.algebraic_enums.get(enum_name)
            && let Some((tag, member)) = members
                .iter()
                .enumerate()
                .find(|(_, member)| member.name == *method)
        {
            let payload = match member.payload {
                EnumPayload::Unit => return format!("{}.{method}", self.js_name(enum_name)),
                EnumPayload::Tuple(_) => format!("[{}]", self.emit_arguments(args)),
                EnumPayload::Struct(_) => args
                    .first()
                    .map_or_else(|| "{}".to_string(), |arg| self.emit_expr_to_string(arg)),
            };
            return format!("({{ tag: {tag}, variant: {method:?}, value: {payload} }})");
        }
        let obj_str = self.emit_expr_to_string(object);
        // A digit followed by a point starts a fraction.
        let obj_str = if matches!(object.kind, ExprKind::IntLit(_) | ExprKind::ArrowFn { .. }) {
            format!("({obj_str})")
        } else {
            obj_str
        };
        let args = self.emit_arguments(args);
        format!("{obj_str}.{method}({args})")
    }

    fn emit_arguments(&mut self, args: &[Expr]) -> String {
        args.iter()
            .map(|arg| self.emit_expr_to_string(arg))
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Arguments of a call. `setCount(count++)` passes the value that the step
    /// leads to, because the setter is what changes the signal.
    fn emit_call_arguments(&mut self, callee: &str, args: &[Expr]) -> String {
        args.iter()
            .map(|arg| {
                let step = match &arg.kind {
                    ExprKind::PostfixIncr(inner) | ExprKind::PrefixIncr(inner) => {
                        Some((inner, "+"))
                    }
                    ExprKind::PostfixDecr(inner) | ExprKind::PrefixDecr(inner) => {
                        Some((inner, "-"))
                    }
                    _ => None,
                };
                if let Some((inner, sign)) = step
                    && let ExprKind::Ident(name) = &inner.kind
                    && self
                        .signal_setters
                        .iter()
                        .any(|(signal, setter)| signal == name && setter == callee)
                {
                    return format!("{}() {sign} 1", self.js_name(name));
                }
                self.emit_expr_to_string(arg)
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn emit_object_fields(&mut self, fields: &[(String, Expr)]) -> Vec<String> {
        fields
            .iter()
            .map(|(key, value)| {
                let value = self.emit_expr_to_string(value);
                if is_identifier(key) {
                    format!("{key}: {value}")
                } else {
                    format!("{}: {value}", serde_json::Value::from(key.as_str()))
                }
            })
            .collect()
    }

    fn emit_template(&mut self, parts: &[TemplatePart]) -> String {
        let mut out = String::from("`");
        for part in parts {
            match part {
                TemplatePart::Text(t) => {
                    let escaped = t
                        .replace('\\', "\\\\")
                        .replace('`', "\\`")
                        .replace("${", "\\${")
                        .replace('\r', "\\r");
                    out.push_str(&escaped);
                }
                TemplatePart::Expr(e, _) => {
                    let e_str = self.emit_expr_to_string(e);
                    out.push_str(&format!("${{{e_str}}}"));
                }
            }
        }
        out.push('`');
        out
    }

    /// The parameters of a function, which hide the outer variables of the
    /// same names.
    pub(super) fn emit_parameters(&mut self, params: &[Param]) -> String {
        params
            .iter()
            .map(|param| {
                let default = param
                    .default_value
                    .as_ref()
                    .map(|value| format!(" = {}", self.emit_expr_to_string(value)))
                    .unwrap_or_default();
                let pattern = match &param.pattern {
                    ParamPattern::Name(name) => {
                        self.declare(name);
                        self.js_name(name)
                    }
                    ParamPattern::Array(names) => {
                        let names = names
                            .iter()
                            .map(|name| {
                                if name == "_" {
                                    return String::new();
                                }
                                self.declare(name);
                                self.js_name(name)
                            })
                            .collect::<Vec<_>>();
                        format!("[{}]", names.join(", "))
                    }
                    ParamPattern::Object(names) => {
                        let names = names
                            .iter()
                            .map(|name| {
                                self.declare(name);
                                self.destructured_field(name)
                            })
                            .collect::<Vec<_>>();
                        format!("{{ {} }}", names.join(", "))
                    }
                };
                let rest = if param.rest { "..." } else { "" };
                format!("{rest}{pattern}{default}")
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn emit_arrow(
        &mut self,
        is_async: bool,
        params: &[Param],
        body: &[Stmt],
        failure: UnhandledFailure,
    ) -> String {
        let mut nested = self.clone_context();
        let async_prefix = if is_async { "async " } else { "" };
        let params = nested.emit_parameters(params);
        let start = format!("{async_prefix}({params}) => ");

        if let [statement] = body {
            let value = match &statement.kind {
                StmtKind::Return(Some(value)) => Some(value),
                StmtKind::Expr(value) if !branches_need_statements(value) => Some(value),
                _ => None,
            };
            if let Some(value) = value {
                nested.enter(Flow::Function {
                    exits: false,
                    failure,
                });
                let written = nested.emit_arrow_value(value);
                if !matches!(nested.leave(), Some(Flow::Function { exits: true, .. })) {
                    return format!("{start}{written}");
                }
            }
        }

        nested.emit_function_body(body, "  ", failure);
        format!("{start}{{\n{}}}", nested.output)
    }

    /// The expression an arrow function consists of. In its branches `return`
    /// gives the value, since nothing follows them.
    fn emit_arrow_value(&mut self, value: &Expr) -> String {
        if let ExprKind::If {
            cond,
            then_block,
            else_block,
        } = &value.kind
        {
            let cond = self.emit_expr_to_string(cond);
            let then_value = self.emit_branch_value(then_block);
            let else_value = else_block
                .as_ref()
                .map_or_else(|| "null".to_string(), |block| self.emit_branch_value(block));
            return format!("({cond} ? {then_value} : {else_value})");
        }
        let written = self.emit_expr_to_string(value);
        if builds_object(value) {
            format!("({written})")
        } else {
            written
        }
    }

    fn emit_branch_value(&mut self, block: &[Stmt]) -> String {
        match block {
            [
                Stmt {
                    kind: StmtKind::Return(Some(value)) | StmtKind::Expr(value),
                    ..
                },
            ] => self.emit_expr_to_string(value),
            _ => "null".to_string(),
        }
    }
}

/// Whether the branches of an `if` that is the whole body of a function hold
/// more than one value each.
fn branches_need_statements(value: &Expr) -> bool {
    let ExprKind::If {
        then_block,
        else_block,
        ..
    } = &value.kind
    else {
        return matches!(value.kind, ExprKind::Loop { .. });
    };
    let single = |block: &[Stmt]| {
        matches!(
            block,
            [Stmt {
                kind: StmtKind::Return(Some(_)) | StmtKind::Expr(_),
                ..
            }]
        )
    };
    !single(then_block) || else_block.as_ref().is_some_and(|block| !single(block))
}

fn contains_topic(expr: &Expr) -> bool {
    tyrus_core::ast::contains_outer_topic(expr)
}
