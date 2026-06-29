//! Runtime validation checks for Validator Decorations.

use super::*;
use rsts_core::validators::validator_display;

impl<'ctx> Codegen<'ctx> {
    pub(super) fn emit_validator_checks(
        &mut self,
        value: BasicValueEnum<'ctx>,
        ty: &Type,
        decorators: &[ValidatorDecorator],
        target: &str,
    ) -> Result<(), String> {
        if decorators.is_empty() {
            return Ok(());
        }
        let resolved = self.resolve_type(ty);
        for decorator in decorators {
            self.emit_numeric_validator_check(value, &resolved, decorator, target)?;
        }
        Ok(())
    }

    fn emit_numeric_validator_check(
        &self,
        value: BasicValueEnum<'ctx>,
        ty: &Type,
        decorator: &ValidatorDecorator,
        target: &str,
    ) -> Result<(), String> {
        let Some(invalid) = self.numeric_validator_invalid_condition(value, ty, decorator)? else {
            return Ok(());
        };
        let validator = validator_display(decorator);
        let message = format!("rsts validation error: `{validator}` failed for `{target}`");
        self.emit_validation_failure_if(invalid, &message);
        Ok(())
    }

    fn numeric_validator_invalid_condition(
        &self,
        value: BasicValueEnum<'ctx>,
        ty: &Type,
        decorator: &ValidatorDecorator,
    ) -> Result<Option<IntValue<'ctx>>, String> {
        if is_integer_type(ty) && value.is_int_value() {
            return self.integer_validator_invalid_condition(value.into_int_value(), ty, decorator);
        }
        if is_float_type(ty) && value.is_float_value() {
            return self.float_validator_invalid_condition(value.into_float_value(), decorator);
        }
        Ok(None)
    }

    fn integer_validator_invalid_condition(
        &self,
        value: IntValue<'ctx>,
        ty: &Type,
        decorator: &ValidatorDecorator,
    ) -> Result<Option<IntValue<'ctx>>, String> {
        let signed = !is_unsigned_int_type(ty);
        let invalid = match decorator.name.as_str() {
            "min" => self.integer_arg(&decorator.args, 0).map(|min| {
                let min = value.get_type().const_int(min as u64, signed);
                self.builder
                    .build_int_compare(
                        self.int_less_than_predicate(signed),
                        value,
                        min,
                        "validator.min",
                    )
                    .unwrap()
            }),
            "max" => self.integer_arg(&decorator.args, 0).map(|max| {
                let max = value.get_type().const_int(max as u64, signed);
                self.builder
                    .build_int_compare(
                        self.int_greater_than_predicate(signed),
                        value,
                        max,
                        "validator.max",
                    )
                    .unwrap()
            }),
            "range" => {
                let Some(min) = self.integer_arg(&decorator.args, 0) else {
                    return Ok(None);
                };
                let Some(max) = self.integer_arg(&decorator.args, 1) else {
                    return Ok(None);
                };
                let min = value.get_type().const_int(min as u64, signed);
                let max = value.get_type().const_int(max as u64, signed);
                let below = self
                    .builder
                    .build_int_compare(
                        self.int_less_than_predicate(signed),
                        value,
                        min,
                        "validator.range.min",
                    )
                    .unwrap();
                let above = self
                    .builder
                    .build_int_compare(
                        self.int_greater_than_predicate(signed),
                        value,
                        max,
                        "validator.range.max",
                    )
                    .unwrap();
                Some(
                    self.builder
                        .build_or(below, above, "validator.range")
                        .unwrap(),
                )
            }
            "positive" => Some(
                self.builder
                    .build_int_compare(
                        self.int_less_equal_predicate(signed),
                        value,
                        value.get_type().const_zero(),
                        "validator.positive",
                    )
                    .unwrap(),
            ),
            "negative" => Some(
                self.builder
                    .build_int_compare(
                        self.int_greater_equal_predicate(signed),
                        value,
                        value.get_type().const_zero(),
                        "validator.negative",
                    )
                    .unwrap(),
            ),
            "nonNegative" => Some(
                self.builder
                    .build_int_compare(
                        self.int_less_than_predicate(signed),
                        value,
                        value.get_type().const_zero(),
                        "validator.non_negative",
                    )
                    .unwrap(),
            ),
            "nonPositive" => Some(
                self.builder
                    .build_int_compare(
                        self.int_greater_than_predicate(signed),
                        value,
                        value.get_type().const_zero(),
                        "validator.non_positive",
                    )
                    .unwrap(),
            ),
            "notEqual" => self.integer_arg(&decorator.args, 0).map(|expected| {
                let expected = value.get_type().const_int(expected as u64, signed);
                self.builder
                    .build_int_compare(IntPredicate::EQ, value, expected, "validator.not_equal")
                    .unwrap()
            }),
            "multipleOf" => self.integer_arg(&decorator.args, 0).and_then(|divisor| {
                if divisor == 0 {
                    return None;
                }
                let divisor = value.get_type().const_int(divisor as u64, signed);
                let rem = if signed {
                    self.builder
                        .build_int_signed_rem(value, divisor, "validator.rem")
                        .unwrap()
                } else {
                    self.builder
                        .build_int_unsigned_rem(value, divisor, "validator.rem")
                        .unwrap()
                };
                Some(
                    self.builder
                        .build_int_compare(
                            IntPredicate::NE,
                            rem,
                            value.get_type().const_zero(),
                            "validator.multiple_of",
                        )
                        .unwrap(),
                )
            }),
            "integer" | "safeInteger" => Some(self.context.bool_type().const_zero()),
            _ => None,
        };
        Ok(invalid)
    }

    fn float_validator_invalid_condition(
        &self,
        value: FloatValue<'ctx>,
        decorator: &ValidatorDecorator,
    ) -> Result<Option<IntValue<'ctx>>, String> {
        let invalid = match decorator.name.as_str() {
            "min" => self.float_arg(&decorator.args, 0).map(|min| {
                self.builder
                    .build_float_compare(
                        inkwell::FloatPredicate::OLT,
                        value,
                        value.get_type().const_float(min),
                        "validator.min",
                    )
                    .unwrap()
            }),
            "max" => self.float_arg(&decorator.args, 0).map(|max| {
                self.builder
                    .build_float_compare(
                        inkwell::FloatPredicate::OGT,
                        value,
                        value.get_type().const_float(max),
                        "validator.max",
                    )
                    .unwrap()
            }),
            "range" => {
                let Some(min) = self.float_arg(&decorator.args, 0) else {
                    return Ok(None);
                };
                let Some(max) = self.float_arg(&decorator.args, 1) else {
                    return Ok(None);
                };
                let below = self
                    .builder
                    .build_float_compare(
                        inkwell::FloatPredicate::OLT,
                        value,
                        value.get_type().const_float(min),
                        "validator.range.min",
                    )
                    .unwrap();
                let above = self
                    .builder
                    .build_float_compare(
                        inkwell::FloatPredicate::OGT,
                        value,
                        value.get_type().const_float(max),
                        "validator.range.max",
                    )
                    .unwrap();
                Some(
                    self.builder
                        .build_or(below, above, "validator.range")
                        .unwrap(),
                )
            }
            "positive" => Some(
                self.builder
                    .build_float_compare(
                        inkwell::FloatPredicate::OLE,
                        value,
                        value.get_type().const_float(0.0),
                        "validator.positive",
                    )
                    .unwrap(),
            ),
            "negative" => Some(
                self.builder
                    .build_float_compare(
                        inkwell::FloatPredicate::OGE,
                        value,
                        value.get_type().const_float(0.0),
                        "validator.negative",
                    )
                    .unwrap(),
            ),
            "nonNegative" => Some(
                self.builder
                    .build_float_compare(
                        inkwell::FloatPredicate::OLT,
                        value,
                        value.get_type().const_float(0.0),
                        "validator.non_negative",
                    )
                    .unwrap(),
            ),
            "nonPositive" => Some(
                self.builder
                    .build_float_compare(
                        inkwell::FloatPredicate::OGT,
                        value,
                        value.get_type().const_float(0.0),
                        "validator.non_positive",
                    )
                    .unwrap(),
            ),
            "notEqual" => self.float_arg(&decorator.args, 0).map(|expected| {
                self.builder
                    .build_float_compare(
                        inkwell::FloatPredicate::OEQ,
                        value,
                        value.get_type().const_float(expected),
                        "validator.not_equal",
                    )
                    .unwrap()
            }),
            "multipleOf" => self.float_arg(&decorator.args, 0).and_then(|divisor| {
                if divisor == 0.0 {
                    return None;
                }
                let rem = self
                    .builder
                    .build_float_rem(
                        value,
                        value.get_type().const_float(divisor),
                        "validator.rem",
                    )
                    .unwrap();
                Some(
                    self.builder
                        .build_float_compare(
                            inkwell::FloatPredicate::ONE,
                            rem,
                            value.get_type().const_float(0.0),
                            "validator.multiple_of",
                        )
                        .unwrap(),
                )
            }),
            "integer" | "safeInteger" => {
                let rem = self
                    .builder
                    .build_float_rem(
                        value,
                        value.get_type().const_float(1.0),
                        "validator.int.rem",
                    )
                    .unwrap();
                Some(
                    self.builder
                        .build_float_compare(
                            inkwell::FloatPredicate::ONE,
                            rem,
                            value.get_type().const_float(0.0),
                            "validator.integer",
                        )
                        .unwrap(),
                )
            }
            _ => None,
        };
        Ok(invalid)
    }

    fn emit_validation_failure_if(&self, invalid: IntValue<'ctx>, message: &str) {
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .expect("internal: validator check outside function");
        let failure = self
            .context
            .append_basic_block(function, "validator.failure");
        let valid = self.context.append_basic_block(function, "validator.ok");
        self.builder
            .build_conditional_branch(invalid, failure, valid)
            .unwrap();
        self.builder.position_at_end(failure);
        let message = self
            .builder
            .build_global_string_ptr(message, "validator.message")
            .unwrap();
        let puts = self.declare_puts();
        self.builder
            .build_call(puts, &[message.as_pointer_value().into()], "")
            .unwrap();
        let exit = self.declare_libc_fn("exit", &[self.context.i32_type().into()], None);
        self.builder
            .build_call(
                exit,
                &[self.context.i32_type().const_int(1, false).into()],
                "",
            )
            .unwrap();
        self.builder.build_unreachable().unwrap();
        self.builder.position_at_end(valid);
    }

    fn integer_arg(&self, args: &[Expr], index: usize) -> Option<i64> {
        self.integer_expr(args.get(index)?)
    }

    fn integer_expr(&self, expr: &Expr) -> Option<i64> {
        match expr {
            Expr::IntLit(value) => Some(*value),
            Expr::Neg(inner) => self.integer_expr(inner).map(|value| -value),
            _ => None,
        }
    }

    fn float_arg(&self, args: &[Expr], index: usize) -> Option<f64> {
        self.float_expr(args.get(index)?)
    }

    fn float_expr(&self, expr: &Expr) -> Option<f64> {
        match expr {
            Expr::IntLit(value) => Some(*value as f64),
            Expr::FloatLit(value) => Some(*value),
            Expr::Neg(inner) => self.float_expr(inner).map(|value| -value),
            _ => None,
        }
    }

    fn int_less_than_predicate(&self, signed: bool) -> IntPredicate {
        if signed {
            IntPredicate::SLT
        } else {
            IntPredicate::ULT
        }
    }

    fn int_greater_than_predicate(&self, signed: bool) -> IntPredicate {
        if signed {
            IntPredicate::SGT
        } else {
            IntPredicate::UGT
        }
    }

    fn int_less_equal_predicate(&self, signed: bool) -> IntPredicate {
        if signed {
            IntPredicate::SLE
        } else {
            IntPredicate::ULE
        }
    }

    fn int_greater_equal_predicate(&self, signed: bool) -> IntPredicate {
        if signed {
            IntPredicate::SGE
        } else {
            IntPredicate::UGE
        }
    }
}
