use super::flow::{Flow, called_on_the_spot};
use super::*;

fn assignment_operator(op: &AssignOp) -> &'static str {
    match op {
        AssignOp::Assign => "=",
        AssignOp::AddAssign => "+=",
        AssignOp::SubAssign => "-=",
        AssignOp::MulAssign => "*=",
        AssignOp::DivAssign => "/=",
        AssignOp::ModAssign => "%=",
        AssignOp::PowAssign => "**=",
        AssignOp::AndAssign => "&&=",
        AssignOp::OrAssign => "||=",
        AssignOp::NullCoalesceAssign => "??=",
        AssignOp::BitAndAssign => "&=",
        AssignOp::BitOrAssign => "|=",
        AssignOp::BitXorAssign => "^=",
        AssignOp::ShlAssign => "<<=",
        AssignOp::ShrAssign => ">>=",
        AssignOp::UShrAssign => ">>>=",
    }
}

fn calls_web_function(value: &Expr, names: &[&str]) -> bool {
    matches!(&value.kind, ExprKind::FnCall { callee, .. } if names.contains(&callee.as_str()))
}

impl WebEmitter {
    /// Writes the statements of one scope.
    pub(super) fn emit_block(&mut self, body: &[Stmt], indent: &str) {
        self.emit_scope(body, None, indent);
    }

    /// Writes statements followed by the value they lead to.
    pub(super) fn emit_block_with_value(&mut self, body: &[Stmt], value: &Expr, indent: &str) {
        self.emit_scope(body, Some(value), indent);
    }

    fn emit_scope(&mut self, body: &[Stmt], value: Option<&Expr>, indent: &str) {
        self.scoped(|emitter| {
            let first_finalizer = body
                .iter()
                .position(|statement| matches!(statement.kind, StmtKind::Defer { .. }));
            let (before, finalized) = body.split_at(first_finalizer.unwrap_or(body.len()));
            for statement in before {
                emitter.emit_stmt(statement, indent);
            }
            if finalized.is_empty() {
                emitter.emit_block_value(value, indent);
                return;
            }
            let scope = format!("__tyrus_scope_{}", emitter.next_temporary());
            emitter.output.push_str(&format!(
                "{indent}const {scope} = __tyrus_js_scope();\n{indent}try {{\n"
            ));
            let nested_indent = format!("{indent}  ");
            emitter.enter(Flow::Finalizers(scope.clone()));
            for statement in finalized {
                emitter.emit_stmt(statement, &nested_indent);
            }
            emitter.emit_block_value(value, &nested_indent);
            emitter.leave();
            emitter.output.push_str(&format!(
                "{indent}}} catch (__tyrus_error) {{\n{nested_indent}throw {scope}.fail(__tyrus_error);\n{indent}}} finally {{\n{nested_indent}{scope}.finish();\n{indent}}}\n"
            ));
        });
    }

    fn emit_block_value(&mut self, value: Option<&Expr>, indent: &str) {
        if let Some(value) = value {
            let value = self.emit_expr_to_string(value);
            self.output.push_str(&format!("{indent}return {value};\n"));
        }
    }

    pub(super) fn emit_stmt(&mut self, stmt: &Stmt, indent: &str) {
        self.record_source_mapping(stmt.span);
        let nested_indent = format!("{indent}  ");
        match &stmt.kind {
            StmtKind::VarDecl {
                mutable,
                name,
                value,
                onfail,
                ..
            } => self.emit_variable(
                stmt,
                *mutable,
                name,
                value.as_ref(),
                onfail.as_ref(),
                indent,
            ),

            StmtKind::ArrayDestructure {
                mutable,
                bindings,
                value,
            } => self.emit_array_destructure(*mutable, bindings, value, indent),

            StmtKind::ObjectDestructure {
                mutable,
                bindings,
                value,
            } => {
                let kw = if *mutable { "let" } else { "const" };
                let val_str = self.emit_expr_to_string(value);
                let names = bindings
                    .iter()
                    .filter(|binding| !binding.discarded)
                    .map(|binding| {
                        self.declare(&binding.name);
                        self.destructured_field(&binding.name)
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                self.output
                    .push_str(&format!("{indent}{kw} {{ {names} }} = {val_str};\n"));
            }

            StmtKind::Assign { name, op, value } => self.emit_assignment(name, op, value, indent),

            StmtKind::IndexAssign { name, index, value } => {
                let target = self.emit_name(name);
                let idx_str = self.emit_expr_to_string(index);
                let val_str = self.emit_expr_to_string(value);
                self.output
                    .push_str(&format!("{indent}{target}[{idx_str}] = {val_str};\n"));
            }

            StmtKind::FieldAssign {
                object,
                field,
                op,
                value,
            } => {
                let obj_str = self.emit_expr_to_string(object);
                let val_str = self.emit_expr_to_string(value);
                let op_str = assignment_operator(op);
                let target = match field {
                    Some(field) => format!("{obj_str}.{field}"),
                    None => obj_str,
                };
                self.output
                    .push_str(&format!("{indent}{target} {op_str} {val_str};\n"));
            }

            StmtKind::Return(value) => {
                let value = value.as_ref().map(|value| self.emit_expr_to_string(value));
                let statement = self.return_statement(value);
                self.output.push_str(&format!("{indent}{statement}\n"));
            }

            StmtKind::Break(value) => {
                let value = value.as_ref().map(|value| self.emit_expr_to_string(value));
                let statement = self.break_statement(value);
                self.output.push_str(&format!("{indent}{statement}\n"));
            }

            StmtKind::Continue => {
                let statement = self.continue_statement();
                self.output.push_str(&format!("{indent}{statement}\n"));
            }

            StmtKind::Throw(value) => {
                let value = self.emit_expr_to_string(value);
                self.output.push_str(&format!("{indent}throw {value};\n"));
            }

            StmtKind::Defer { kind, body, .. } => {
                let scope = self
                    .flow
                    .borrow()
                    .iter()
                    .rev()
                    .find_map(|flow| match flow {
                        Flow::Finalizers(scope) => Some(scope.clone()),
                        _ => None,
                    })
                    .unwrap_or_default();
                let method = match kind {
                    DeferKind::Always => "defer",
                    DeferKind::OnError => "errdefer",
                };
                self.output
                    .push_str(&format!("{indent}{scope}.{method}(() => {{\n"));
                self.emit_block(body, &nested_indent);
                self.output.push_str(&format!("{indent}}});\n"));
            }

            StmtKind::Expr(expr) => self.emit_expression_statement(expr, indent),

            StmtKind::TryCatch {
                try_body,
                catch_binding,
                catch_body,
                finally_body,
                ..
            } => {
                let binding = self.js_name(catch_binding);
                self.output.push_str(&format!("{indent}try {{\n"));
                self.emit_block(try_body, &nested_indent);
                self.output.push_str(&format!(
                    "{indent}}} catch ({binding}) {{\n{nested_indent}{binding} = __tyrus_js_caught({binding});\n"
                ));
                self.scoped(|emitter| {
                    emitter.declare(catch_binding);
                    emitter.emit_block(catch_body, &nested_indent);
                });
                if let Some(finally_body) = finally_body {
                    self.output.push_str(&format!("{indent}}} finally {{\n"));
                    self.emit_block(finally_body, &nested_indent);
                }
                self.output.push_str(&format!("{indent}}}\n"));
            }

            StmtKind::Match {
                expr,
                arms,
                default,
                ..
            } => self.emit_match(expr, arms, default.as_deref(), indent),

            StmtKind::Switch {
                expr,
                cases,
                default,
                default_index,
            } => self.emit_switch(expr, cases, default.as_deref(), *default_index, indent),

            StmtKind::While { cond, body } => {
                let cond_str = self.emit_expr_to_string(cond);
                self.output
                    .push_str(&format!("{indent}while ({cond_str}) {{\n"));
                self.emit_loop_body(body, &nested_indent, false);
                self.output.push_str(&format!("{indent}}}\n"));
            }

            StmtKind::DoWhile { body, cond } => {
                self.output.push_str(&format!("{indent}do {{\n"));
                self.emit_loop_body(body, &nested_indent, false);
                let cond_str = self.emit_expr_to_string(cond);
                self.output
                    .push_str(&format!("{indent}}} while ({cond_str});\n"));
            }

            StmtKind::For {
                init,
                cond,
                update,
                body,
            } => self.scoped(|emitter| {
                let mut init_sub = emitter.clone_context();
                init_sub.emit_stmt(init, "");
                let init_str = init_sub.output.trim().trim_end_matches(';');
                if let StmtKind::VarDecl { name, .. } = &init.kind {
                    emitter.declare(name);
                }
                let cond_str = emitter.emit_expr_to_string(cond);
                let mut update_sub = emitter.clone_context();
                update_sub.emit_stmt(update, "");
                let update_str = update_sub.output.trim().trim_end_matches(';');
                emitter.output.push_str(&format!(
                    "{indent}for ({init_str}; {cond_str}; {update_str}) {{\n"
                ));
                emitter.emit_loop_body(body, &nested_indent, false);
                emitter.output.push_str(&format!("{indent}}}\n"));
            }),

            StmtKind::ForOf {
                mutable,
                name,
                iterable,
                body,
            } => self.scoped(|emitter| {
                let kw = if *mutable { "let" } else { "const" };
                let iter_str = emitter.emit_expr_to_string(iterable);
                emitter.declare(name);
                let name = emitter.js_name(name);
                emitter
                    .output
                    .push_str(&format!("{indent}for ({kw} {name} of {iter_str}) {{\n"));
                emitter.emit_loop_body(body, &nested_indent, false);
                emitter.output.push_str(&format!("{indent}}}\n"));
            }),

            StmtKind::ForIn { name, object, body } => self.scoped(|emitter| {
                let object = emitter.emit_expr_to_string(object);
                emitter.declare(name);
                let name = emitter.js_name(name);
                emitter
                    .output
                    .push_str(&format!("{indent}for (const {name} in {object}) {{\n"));
                emitter.emit_loop_body(body, &nested_indent, false);
                emitter.output.push_str(&format!("{indent}}}\n"));
            }),
        }
    }

    /// The text that binds field `name` of an object to the variable of the
    /// same name.
    pub(super) fn destructured_field(&self, name: &str) -> String {
        let binding = self.js_name(name);
        if binding == name {
            binding
        } else {
            format!("{name}: {binding}")
        }
    }

    /// Records the signals the module declares outside every function. Functions
    /// are emitted first, and they can read them.
    pub(super) fn observe_module(&mut self, program: &Program) {
        for item in &program.items {
            let Item::Stmt(statement) = item else {
                continue;
            };
            match &statement.kind {
                StmtKind::VarDecl {
                    name,
                    value: Some(value),
                    onfail: None,
                    ..
                } => self.observe_variable(name, value),
                StmtKind::ArrayDestructure {
                    bindings, value, ..
                } => self.observe_bindings(bindings, value),
                _ => {}
            }
        }
    }

    /// Records that `name` is read by calling it, when `value` makes it so.
    fn observe_variable(&mut self, name: &str, value: &Expr) {
        if matches!(
            &value.kind,
            ExprKind::FnCall { callee, args, .. } if args.is_empty() && is_router_view_hook(callee)
        ) {
            self.router_views.insert(name.to_string());
        }
        let is_resource = calls_web_function(value, &["resource", "__tyrus_web_resource"]);
        if is_resource {
            self.resources.insert(name.to_string());
        }
        if is_resource || calls_web_function(value, &["computed", "__tyrus_web_computed"]) {
            self.signals.insert(name.to_string());
        }
    }

    /// The same for `let [reader, setter] = value`.
    fn observe_bindings(&mut self, bindings: &[DestructureBinding], value: &Expr) {
        let is_signal = calls_web_function(value, &["signal", "__tyrus_web_signal_new"]);
        let is_resource = calls_web_function(value, &["resource", "__tyrus_web_resource"]);
        let is_transition = calls_web_function(value, &["transition", "__tyrus_web_transition"]);
        if let Some(reader) = bindings.first().filter(|binding| !binding.discarded) {
            if is_signal && let [_, setter] = bindings {
                self.signals.insert(reader.name.clone());
                if !setter.discarded {
                    self.signal_setters
                        .push((reader.name.clone(), setter.name.clone()));
                }
            }
            if is_resource {
                self.resources.insert(reader.name.clone());
            }
            if is_resource || is_transition {
                self.signals.insert(reader.name.clone());
            }
        }
    }

    fn emit_variable(
        &mut self,
        stmt: &Stmt,
        mutable: bool,
        name: &str,
        value: Option<&Expr>,
        onfail: Option<&OnFail>,
        indent: &str,
    ) {
        let kw = if mutable { "let" } else { "const" };
        // A failure that is thrown reaches the handler as a value.
        let thrown_failure = value.and_then(|value| match &value.kind {
            ExprKind::FnCall { callee, args, .. } if callee == "__tyrus_js_thrown_failure" => {
                args.first()
            }
            _ => None,
        });
        let val_str = match thrown_failure.or(value) {
            Some(value) => self.emit_expr_to_string(value),
            None => "undefined".to_string(),
        };

        let Some(onfail) = onfail else {
            self.declare(name);
            if let Some(value) = value {
                self.observe_variable(name, value);
            }
            let name = self.js_name(name);
            self.output
                .push_str(&format!("{indent}{kw} {name} = {val_str};\n"));
            return;
        };

        let result_name = format!("__tyrus_result_at_{}", stmt.span.start);
        let nested_indent = format!("{indent}  ");
        if thrown_failure.is_some() {
            self.output.push_str(&format!(
                "{indent}let {result_name};\n{indent}try {{\n{nested_indent}{result_name} = {{ tag: 0, value: {val_str} }};\n{indent}}} catch (__tyrus_error) {{\n{nested_indent}{result_name} = {{ tag: 1, error: __tyrus_js_caught(__tyrus_error) }};\n{indent}}}\n"
            ));
        } else {
            self.output
                .push_str(&format!("{indent}const {result_name} = {val_str};\n"));
        }
        self.declare(name);
        let name = self.js_name(name);
        self.output.push_str(&format!(
            "{indent}if ({result_name}.tag === 1) {{\n{nested_indent}const {name} = {result_name}.error;\n"
        ));
        let leaves = match &onfail.handler {
            OnFailHandler::Expr(handler) => {
                let handler = self.emit_expr_to_string(handler);
                self.output
                    .push_str(&format!("{nested_indent}{handler};\n"));
                false
            }
            OnFailHandler::Block(handler) => {
                self.emit_block(handler, &nested_indent);
                handler.last().is_some_and(|statement| {
                    matches!(
                        statement.kind,
                        StmtKind::Return(_)
                            | StmtKind::Throw(_)
                            | StmtKind::Break(_)
                            | StmtKind::Continue
                    )
                })
            }
        };
        if !leaves {
            let statement = self.unhandled_failure_statement(&name);
            self.output
                .push_str(&format!("{nested_indent}{statement}\n"));
        }
        self.output.push_str(&format!(
            "{indent}}}\n{indent}{kw} {name} = {result_name}.value;\n"
        ));
    }

    fn emit_array_destructure(
        &mut self,
        mutable: bool,
        bindings: &[DestructureBinding],
        value: &Expr,
        indent: &str,
    ) {
        let kw = if mutable { "let" } else { "const" };
        let val_str = self.emit_expr_to_string(value);
        for binding in bindings.iter().filter(|binding| !binding.discarded) {
            self.declare(&binding.name);
        }
        let names = bindings
            .iter()
            .map(|binding| {
                if binding.discarded {
                    String::new()
                } else {
                    self.js_name(&binding.name)
                }
            })
            .collect::<Vec<_>>();
        self.observe_bindings(bindings, value);
        // A hole at the end needs its comma to count as one.
        let trailing = if bindings.last().is_some_and(|binding| binding.discarded) {
            ","
        } else {
            ""
        };
        let names = names.join(", ");
        self.output
            .push_str(&format!("{indent}{kw} [{names}{trailing}] = {val_str};\n"));
    }

    fn emit_assignment(&mut self, name: &str, op: &AssignOp, value: &Expr, indent: &str) {
        let val_str = self.emit_expr_to_string(value);
        let op_str = assignment_operator(op);
        let setter = self
            .signal_setters
            .iter()
            .find(|(signal, _)| signal == name)
            .map(|(_, setter)| setter.clone());
        let name = self.js_name(name);
        if let Some(setter) = setter {
            let setter = self.js_name(&setter);
            let value = if matches!(op, AssignOp::Assign) {
                val_str
            } else {
                format!("{name}() {} {val_str}", op_str.trim_end_matches('='))
            };
            self.output
                .push_str(&format!("{indent}{setter}({value});\n"));
        } else {
            self.output
                .push_str(&format!("{indent}{name} {op_str} {val_str};\n"));
        }
    }

    fn emit_expression_statement(&mut self, expr: &Expr, indent: &str) {
        let nested_indent = format!("{indent}  ");
        match &expr.kind {
            ExprKind::If {
                cond,
                then_block,
                else_block,
            } => {
                let cond_str = self.emit_expr_to_string(cond);
                self.output
                    .push_str(&format!("{indent}if ({cond_str}) {{\n"));
                self.emit_block(then_block, &nested_indent);
                if let Some(else_block) = else_block {
                    self.output.push_str(&format!("{indent}}} else {{\n"));
                    self.emit_block(else_block, &nested_indent);
                }
                self.output.push_str(&format!("{indent}}}\n"));
            }
            ExprKind::Loop { body } => {
                self.output.push_str(&format!("{indent}while (true) {{\n"));
                self.emit_loop_body(body, &nested_indent, false);
                self.output.push_str(&format!("{indent}}}\n"));
            }
            _ => {
                let expr_str = self.emit_expr_to_string(expr);
                self.output.push_str(&format!("{indent}{expr_str};\n"));
            }
        }
    }

    /// A `loop` whose `break` gives it a value.
    pub(super) fn emit_loop_value(&mut self, body: &[Stmt]) -> String {
        let mut nested = self.clone_context();
        nested.output.push_str("  while (true) {\n");
        let awaits = nested.emit_loop_body(body, "    ", true);
        nested.output.push_str("  }\n");
        if awaits {
            self.record_await();
        }
        called_on_the_spot(&nested.output, awaits)
    }

    fn emit_switch(
        &mut self,
        expr: &Expr,
        cases: &[SwitchCase],
        default: Option<&[Stmt]>,
        default_index: Option<usize>,
        indent: &str,
    ) {
        let subject = self.emit_expr_to_string(expr);
        self.output
            .push_str(&format!("{indent}switch ({subject}) {{\n"));
        self.enter(Flow::Switch);
        let label_indent = format!("{indent}  ");
        let body_indent = format!("{indent}    ");
        let default_position = default.map(|_| default_index.unwrap_or(cases.len()));
        for index in 0..=cases.len() {
            if default_position == Some(index)
                && let Some(body) = default
            {
                self.output
                    .push_str(&format!("{label_indent}default: {{\n"));
                self.emit_block(body, &body_indent);
                self.output.push_str(&format!("{label_indent}}}\n"));
            }
            if let Some(case) = cases.get(index) {
                let value = self.emit_expr_to_string(&case.value);
                self.output
                    .push_str(&format!("{label_indent}case {value}: {{\n"));
                self.emit_block(&case.body, &body_indent);
                self.output.push_str(&format!("{label_indent}}}\n"));
            }
        }
        self.leave();
        self.output.push_str(&format!("{indent}}}\n"));
    }

    fn emit_match(
        &mut self,
        expr: &Expr,
        arms: &[MatchArm],
        default: Option<&[Stmt]>,
        indent: &str,
    ) {
        let subject_name = format!("__tyrus_match_{}", self.next_temporary());
        let subject = self.emit_expr_to_string(expr);
        self.output
            .push_str(&format!("{indent}const {subject_name} = {subject};\n"));
        let matched_name = format!("{subject_name}_matched");
        self.output
            .push_str(&format!("{indent}let {matched_name} = false;\n"));
        let nested_indent = format!("{indent}  ");
        for arm in arms {
            let mut bindings = Vec::new();
            let mut condition = self.emit_match_pattern(&arm.pattern, &subject_name, &mut bindings);
            if matches!(arm.pattern, MatchPattern::Binding(_)) {
                // The name stands for a value, which an absent optional has not.
                condition = format!("{subject_name} !== undefined");
            }
            self.output.push_str(&format!(
                "{indent}if (!{matched_name} && ({condition})) {{\n"
            ));
            self.scoped(|emitter| {
                for (name, value) in &bindings {
                    emitter.declare(name);
                    let name = emitter.js_name(name);
                    emitter
                        .output
                        .push_str(&format!("{nested_indent}const {name} = {value};\n"));
                }
                if let Some(guard) = &arm.guard {
                    let guard_condition = emitter.emit_expr_to_string(guard);
                    emitter
                        .output
                        .push_str(&format!("{nested_indent}if ({guard_condition}) {{\n"));
                    let body_indent = format!("{nested_indent}  ");
                    emitter
                        .output
                        .push_str(&format!("{body_indent}{matched_name} = true;\n"));
                    emitter.emit_block(&arm.body, &body_indent);
                    emitter.output.push_str(&format!("{nested_indent}}}\n"));
                } else {
                    emitter
                        .output
                        .push_str(&format!("{nested_indent}{matched_name} = true;\n"));
                    emitter.emit_block(&arm.body, &nested_indent);
                }
            });
            self.output.push_str(&format!("{indent}}}\n"));
        }
        if let Some(default_body) = default {
            self.output
                .push_str(&format!("{indent}if (!{matched_name}) {{\n"));
            self.emit_block(default_body, &nested_indent);
            self.output.push_str(&format!("{indent}}}\n"));
        }
    }
}
