use super::*;

impl TypeChecker {
    pub(super) fn check_conditional_expr(&mut self, expr: &Expr) -> ValueType {
        match expr.kind() {
            ExprKind::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                let condition = self.check_expr(cond);
                if !is_optional_value(&condition) {
                    self.require_bool(&condition, "ternary condition");
                }
                let then_ty = self.check_expr_narrowed(then_expr, cond, true);
                let else_ty = self.check_expr_narrowed(else_expr, cond, false);
                if is_same_value_type(&then_ty, &else_ty) {
                    return then_ty;
                }
                // The arms share the type of whichever can hold the other.
                for (wide, narrow) in [(&else_ty, &then_ty), (&then_ty, &else_ty)] {
                    if let Some(concrete) = concrete_value_type(wide)
                        && self.is_assignable(&concrete, narrow)
                    {
                        return ValueType::Known(concrete);
                    }
                }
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
            ExprKind::If {
                cond,
                then_block,
                else_block,
            } => {
                let condition = self.check_expr(cond);
                if !is_optional_value(&condition) {
                    self.require_bool(&condition, "if condition");
                }
                let known_after = self.exit_narrowing.after(expr.span);
                let known_condition = self.known_integer_condition(cond);
                let initial_lengths = self.array_length_snapshot();
                self.check_narrowed_block(then_block, cond, true, known_condition == Some(true));
                let then_lengths = self.array_length_snapshot();
                if known_condition == Some(false) {
                    self.restore_array_lengths(&initial_lengths);
                }
                if let Some(block) = else_block {
                    self.check_narrowed_block(block, cond, false, known_condition == Some(false));
                }
                match known_condition {
                    Some(true) => self.restore_array_lengths(&then_lengths),
                    Some(false) if else_block.is_none() => {
                        self.restore_array_lengths(&initial_lengths);
                    }
                    _ => {}
                }
                if let Some(holds) = known_after {
                    self.narrow_by_condition(cond, holds, Self::narrow_for_the_rest);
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
            _ => unreachable!("internal: not a conditional expression"),
        }
    }
}
