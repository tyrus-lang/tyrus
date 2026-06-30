//! Runtime validation checks for Validator Decorations.

use super::*;
use rsts_core::validators::{normalize_decorator_set, validator_display, validator_message};

impl<'ctx> Codegen<'ctx> {
    pub(super) fn emit_parameter_validator_call(
        &mut self,
        owner: &str,
        target: &str,
        value: BasicValueEnum<'ctx>,
        ty: &Type,
        decorators: &[ValidatorDecorator],
    ) -> Result<(), String> {
        if decorators.is_empty() {
            return Ok(());
        }
        let resolved = self.resolve_type(ty);
        let function =
            self.ensure_parameter_validator_function(owner, target, &resolved, decorators)?;
        self.builder
            .build_call(function, &[value.into()], "validator.param")
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    pub(super) fn emit_named_object_validator_call(
        &mut self,
        name: &str,
        value: BasicValueEnum<'ctx>,
    ) -> Result<(), String> {
        let fields = self
            .interfaces
            .get(name)
            .cloned()
            .ok_or_else(|| format!("error: unknown interface `{name}`"))?;
        if fields.iter().all(|field| field.decorators.is_empty()) {
            return Ok(());
        }
        let function = self.ensure_named_object_validator_function(name, &fields)?;
        self.builder
            .build_call(function, &[value.into()], "validator.object")
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    pub(super) fn emit_object_value_validator_checks(
        &mut self,
        value: StructValue<'ctx>,
        fields: &[Field],
    ) -> Result<(), String> {
        for (index, field) in fields.iter().enumerate() {
            if field.decorators.is_empty() {
                continue;
            }
            let storage_type = field_storage_type(field);
            let field_value = self
                .builder
                .build_extract_value(value, index as u32, &field.name)
                .map_err(|error| error.to_string())?;
            self.emit_validator_checks(field_value, &storage_type, &field.decorators, &field.name)?;
        }
        Ok(())
    }

    fn ensure_parameter_validator_function(
        &mut self,
        owner: &str,
        target: &str,
        ty: &Type,
        decorators: &[ValidatorDecorator],
    ) -> Result<FunctionValue<'ctx>, String> {
        let symbol = format!(
            "rsts_validate_param_{}_{}_{}",
            sanitize_validator_symbol(owner),
            sanitize_validator_symbol(target),
            mangle_type(ty)
        );
        if let Some(function) = self.module.get_function(&symbol) {
            return Ok(function);
        }

        let llvm_type = self.llvm_type(ty);
        let function_type = self.context.void_type().fn_type(&[llvm_type.into()], false);
        let function = self.module.add_function(&symbol, function_type, None);
        let previous_block = self.builder.get_insert_block();
        let entry = self.context.append_basic_block(function, "entry");
        self.builder.position_at_end(entry);

        let result = (|| -> Result<(), String> {
            let value = function
                .get_first_param()
                .ok_or_else(|| format!("internal: validator `{symbol}` has no parameter value"))?;
            self.emit_validator_checks(value, ty, decorators, target)?;
            if !self.current_block_terminated() {
                self.builder.build_return(None).unwrap();
            }
            Ok(())
        })();

        if let Some(block) = previous_block {
            self.builder.position_at_end(block);
        }
        result?;
        Ok(function)
    }

    fn ensure_named_object_validator_function(
        &mut self,
        name: &str,
        fields: &[Field],
    ) -> Result<FunctionValue<'ctx>, String> {
        let symbol = format!("rsts_validate_{name}");
        if let Some(function) = self.module.get_function(&symbol) {
            return Ok(function);
        }

        let object_type = Type::Named(name.to_string());
        let llvm_type = self.llvm_type(&object_type);
        let function_type = self.context.void_type().fn_type(&[llvm_type.into()], false);
        let function = self.module.add_function(&symbol, function_type, None);
        let previous_block = self.builder.get_insert_block();
        let entry = self.context.append_basic_block(function, "entry");
        self.builder.position_at_end(entry);

        let result = (|| -> Result<(), String> {
            let value = function
                .get_first_param()
                .ok_or_else(|| format!("internal: validator `{symbol}` has no object parameter"))?
                .into_struct_value();
            self.emit_object_value_validator_checks(value, fields)?;
            if !self.current_block_terminated() {
                self.builder.build_return(None).unwrap();
            }
            Ok(())
        })();

        if let Some(block) = previous_block {
            self.builder.position_at_end(block);
        }
        result?;
        Ok(function)
    }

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
        let decorators = normalize_decorator_set(decorators);
        for decorator in &decorators {
            self.emit_membership_validator_check(value, &resolved, decorator, target)?;
            self.emit_numeric_validator_check(value, &resolved, decorator, target)?;
            self.emit_string_validator_check(value, &resolved, decorator, target)?;
            self.emit_array_validator_check(value, &resolved, decorator, target)?;
            self.emit_presence_validator_check(value, &resolved, decorator, target)?;
        }
        Ok(())
    }

    fn emit_membership_validator_check(
        &self,
        value: BasicValueEnum<'ctx>,
        ty: &Type,
        decorator: &ValidatorDecorator,
        target: &str,
    ) -> Result<(), String> {
        let Some(invalid) = self.membership_validator_invalid_condition(value, ty, decorator)?
        else {
            return Ok(());
        };
        self.emit_validator_failure_if(invalid, decorator, target);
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
        self.emit_validator_failure_if(invalid, decorator, target);
        Ok(())
    }

    fn emit_string_validator_check(
        &self,
        value: BasicValueEnum<'ctx>,
        ty: &Type,
        decorator: &ValidatorDecorator,
        target: &str,
    ) -> Result<(), String> {
        if !matches!(transparent_codegen_type(ty), Type::Str) || !value.is_pointer_value() {
            return Ok(());
        }
        let Some(invalid) =
            self.string_validator_invalid_condition(value.into_pointer_value(), decorator)?
        else {
            return Ok(());
        };
        self.emit_validator_failure_if(invalid, decorator, target);
        Ok(())
    }

    fn emit_array_validator_check(
        &self,
        value: BasicValueEnum<'ctx>,
        ty: &Type,
        decorator: &ValidatorDecorator,
        target: &str,
    ) -> Result<(), String> {
        let Some(invalid) = self.array_validator_invalid_condition(value, ty, decorator)? else {
            return Ok(());
        };
        self.emit_validator_failure_if(invalid, decorator, target);
        Ok(())
    }

    fn emit_presence_validator_check(
        &self,
        value: BasicValueEnum<'ctx>,
        ty: &Type,
        decorator: &ValidatorDecorator,
        target: &str,
    ) -> Result<(), String> {
        let Some(invalid) = self.presence_validator_invalid_condition(value, ty, decorator) else {
            return Ok(());
        };
        self.emit_validator_failure_if(invalid, decorator, target);
        Ok(())
    }

    fn array_validator_invalid_condition(
        &self,
        value: BasicValueEnum<'ctx>,
        ty: &Type,
        decorator: &ValidatorDecorator,
    ) -> Result<Option<IntValue<'ctx>>, String> {
        let Type::Array(element) = transparent_codegen_type(ty) else {
            return Ok(None);
        };
        if !value.is_struct_value() {
            return Ok(None);
        }
        let array = value.into_struct_value();
        let length = self
            .builder
            .build_extract_value(array, 1, "validator.array_len")
            .map_err(|error| error.to_string())?
            .into_int_value();
        let invalid = match decorator.name.as_str() {
            "minItems" => self.integer_arg(&decorator.args, 0).map(|min| {
                self.builder
                    .build_int_compare(
                        IntPredicate::SLT,
                        length,
                        length.get_type().const_int(min as u64, true),
                        "validator.min_items",
                    )
                    .unwrap()
            }),
            "maxItems" => self.integer_arg(&decorator.args, 0).map(|max| {
                self.builder
                    .build_int_compare(
                        IntPredicate::SGT,
                        length,
                        length.get_type().const_int(max as u64, true),
                        "validator.max_items",
                    )
                    .unwrap()
            }),
            "lengthItems" => self.integer_arg(&decorator.args, 0).map(|expected| {
                self.builder
                    .build_int_compare(
                        IntPredicate::NE,
                        length,
                        length.get_type().const_int(expected as u64, true),
                        "validator.length_items",
                    )
                    .unwrap()
            }),
            "notEmptyItems" => Some(
                self.builder
                    .build_int_compare(
                        IntPredicate::EQ,
                        length,
                        length.get_type().const_zero(),
                        "validator.not_empty_items",
                    )
                    .unwrap(),
            ),
            "unique" => self
                .emit_array_unique_predicate(array, element.as_ref())?
                .map(|valid| self.invert_runtime_predicate(valid)),
            _ => None,
        };
        Ok(invalid)
    }

    fn presence_validator_invalid_condition(
        &self,
        value: BasicValueEnum<'ctx>,
        ty: &Type,
        decorator: &ValidatorDecorator,
    ) -> Option<IntValue<'ctx>> {
        if !matches!(decorator.name.as_str(), "notNull" | "required")
            || !matches!(transparent_codegen_type(ty), Type::Optional(_))
            || !value.is_pointer_value()
        {
            return None;
        }
        Some(
            self.builder
                .build_is_null(value.into_pointer_value(), "validator.required")
                .unwrap(),
        )
    }

    fn string_validator_invalid_condition(
        &self,
        value: PointerValue<'ctx>,
        decorator: &ValidatorDecorator,
    ) -> Result<Option<IntValue<'ctx>>, String> {
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let i64_type = self.context.i64_type();
        let invalid = match decorator.name.as_str() {
            "minLength" => self.integer_arg(&decorator.args, 0).map(|min| {
                let length = self.emit_string_length(value);
                self.builder
                    .build_int_compare(
                        IntPredicate::SLT,
                        length,
                        i64_type.const_int(min as u64, true),
                        "validator.min_length",
                    )
                    .unwrap()
            }),
            "maxLength" => self.integer_arg(&decorator.args, 0).map(|max| {
                let length = self.emit_string_length(value);
                self.builder
                    .build_int_compare(
                        IntPredicate::SGT,
                        length,
                        i64_type.const_int(max as u64, true),
                        "validator.max_length",
                    )
                    .unwrap()
            }),
            "length" => self.integer_arg(&decorator.args, 0).map(|expected| {
                let length = self.emit_string_length(value);
                self.builder
                    .build_int_compare(
                        IntPredicate::NE,
                        length,
                        i64_type.const_int(expected as u64, true),
                        "validator.length",
                    )
                    .unwrap()
            }),
            "notEmpty" => {
                let length = self.emit_string_length(value);
                Some(
                    self.builder
                        .build_int_compare(
                            IntPredicate::EQ,
                            length,
                            i64_type.const_zero(),
                            "validator.not_empty",
                        )
                        .unwrap(),
                )
            }
            "notBlank" => self
                .emit_string_predicate(value, "rsts_string_not_blank")
                .map(|valid| self.invert_runtime_predicate(valid)),
            "isTrimmed" => self
                .emit_string_predicate(value, "rsts_string_is_trimmed")
                .map(|valid| self.invert_runtime_predicate(valid)),
            "isLowercase" => self
                .emit_string_predicate(value, "rsts_string_is_lowercase")
                .map(|valid| self.invert_runtime_predicate(valid)),
            "isUppercase" => self
                .emit_string_predicate(value, "rsts_string_is_uppercase")
                .map(|valid| self.invert_runtime_predicate(valid)),
            "startsWith" | "endsWith" | "includes" => {
                let Some(search) = self.string_arg_pointer(&decorator.args, 0) else {
                    return Ok(None);
                };
                let runtime_name = match decorator.name.as_str() {
                    "startsWith" => "rsts_string_starts_with",
                    "endsWith" => "rsts_string_ends_with",
                    "includes" => "rsts_string_includes",
                    _ => unreachable!(),
                };
                let function = self.declare_libc_fn(
                    runtime_name,
                    &[ptr_type.into(), ptr_type.into()],
                    Some(i64_type.into()),
                );
                let result = self
                    .builder
                    .build_call(function, &[value.into(), search.into()], "validator.string")
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                Some(self.invert_runtime_predicate(result))
            }
            "email" => self
                .emit_string_predicate(value, "rsts_string_is_email")
                .map(|valid| self.invert_runtime_predicate(valid)),
            "url" => self
                .emit_string_predicate(value, "rsts_string_is_url")
                .map(|valid| self.invert_runtime_predicate(valid)),
            "uuid" => {
                let version = self
                    .integer_arg(&decorator.args, 0)
                    .map(|value| i64_type.const_int(value as u64, true))
                    .unwrap_or_else(|| i64_type.const_zero());
                let function = self.declare_libc_fn(
                    "rsts_string_is_uuid",
                    &[ptr_type.into(), i64_type.into()],
                    Some(i64_type.into()),
                );
                let result = self
                    .builder
                    .build_call(function, &[value.into(), version.into()], "validator.uuid")
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                Some(self.invert_runtime_predicate(result))
            }
            "ip" => self
                .emit_string_predicate(value, "rsts_string_is_ip")
                .map(|valid| self.invert_runtime_predicate(valid)),
            "ipv4" => self
                .emit_string_predicate(value, "rsts_string_is_ipv4")
                .map(|valid| self.invert_runtime_predicate(valid)),
            "ipv6" => self
                .emit_string_predicate(value, "rsts_string_is_ipv6")
                .map(|valid| self.invert_runtime_predicate(valid)),
            "e164" => self
                .emit_string_predicate(value, "rsts_string_is_e164")
                .map(|valid| self.invert_runtime_predicate(valid)),
            "cep" => self
                .emit_string_predicate(value, "rsts_string_is_cep")
                .map(|valid| self.invert_runtime_predicate(valid)),
            "cpf" => self
                .emit_string_predicate(value, "rsts_string_is_cpf")
                .map(|valid| self.invert_runtime_predicate(valid)),
            "cnpj" => self
                .emit_string_predicate(value, "rsts_string_is_cnpj")
                .map(|valid| self.invert_runtime_predicate(valid)),
            "equal" => self.string_arg_pointer(&decorator.args, 0).map(|expected| {
                let strcmp = self.declare_libc_fn(
                    "strcmp",
                    &[ptr_type.into(), ptr_type.into()],
                    Some(self.context.i32_type().into()),
                );
                let result = self
                    .builder
                    .build_call(strcmp, &[value.into(), expected.into()], "validator.equal")
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                self.builder
                    .build_int_compare(
                        IntPredicate::NE,
                        result,
                        self.context.i32_type().const_zero(),
                        "validator.equal",
                    )
                    .unwrap()
            }),
            "notEqual" => self.string_arg_pointer(&decorator.args, 0).map(|expected| {
                let strcmp = self.declare_libc_fn(
                    "strcmp",
                    &[ptr_type.into(), ptr_type.into()],
                    Some(self.context.i32_type().into()),
                );
                let result = self
                    .builder
                    .build_call(
                        strcmp,
                        &[value.into(), expected.into()],
                        "validator.not_equal",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                self.builder
                    .build_int_compare(
                        IntPredicate::EQ,
                        result,
                        self.context.i32_type().const_zero(),
                        "validator.not_equal",
                    )
                    .unwrap()
            }),
            "regex" => {
                let Some(pattern) = self.string_arg_pointer(&decorator.args, 0) else {
                    return Ok(None);
                };
                let function = self.declare_libc_fn(
                    "rsts_string_matches_regex",
                    &[ptr_type.into(), ptr_type.into()],
                    Some(i64_type.into()),
                );
                let result = self
                    .builder
                    .build_call(function, &[value.into(), pattern.into()], "validator.regex")
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                Some(self.invert_runtime_predicate(result))
            }
            _ => None,
        };
        Ok(invalid)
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

    fn membership_validator_invalid_condition(
        &self,
        value: BasicValueEnum<'ctx>,
        ty: &Type,
        decorator: &ValidatorDecorator,
    ) -> Result<Option<IntValue<'ctx>>, String> {
        if !matches!(decorator.name.as_str(), "in" | "notIn") {
            return Ok(None);
        }
        let Some(Expr::ArrayLit(values)) = decorator.args.first() else {
            return Ok(None);
        };
        let bool_type = self.context.bool_type();
        let mut matched = bool_type.const_zero();
        for candidate in values {
            let Some(candidate_match) = self.literal_membership_match(value, ty, candidate)? else {
                continue;
            };
            matched = self
                .builder
                .build_or(matched, candidate_match, "validator.membership")
                .unwrap();
        }
        let invalid = if decorator.name == "in" {
            self.builder
                .build_int_compare(
                    IntPredicate::EQ,
                    matched,
                    bool_type.const_zero(),
                    "validator.in",
                )
                .unwrap()
        } else {
            matched
        };
        Ok(Some(invalid))
    }

    fn literal_membership_match(
        &self,
        value: BasicValueEnum<'ctx>,
        ty: &Type,
        candidate: &Expr,
    ) -> Result<Option<IntValue<'ctx>>, String> {
        let ty = transparent_codegen_type(ty);
        if matches!(ty, Type::Str) && value.is_pointer_value() {
            let Expr::StrLit(expected) = candidate else {
                return Ok(None);
            };
            let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
            let expected = self
                .builder
                .build_global_string_ptr(expected, "validator.in_string")
                .unwrap()
                .as_pointer_value();
            let strcmp = self.declare_libc_fn(
                "strcmp",
                &[ptr_type.into(), ptr_type.into()],
                Some(self.context.i32_type().into()),
            );
            let result = self
                .builder
                .build_call(
                    strcmp,
                    &[value.into_pointer_value().into(), expected.into()],
                    "validator.in_strcmp",
                )
                .unwrap()
                .try_as_basic_value()
                .basic()
                .unwrap()
                .into_int_value();
            return Ok(Some(
                self.builder
                    .build_int_compare(
                        IntPredicate::EQ,
                        result,
                        self.context.i32_type().const_zero(),
                        "validator.in_string",
                    )
                    .unwrap(),
            ));
        }
        if matches!(ty, Type::Bool) && value.is_int_value() {
            let Expr::BoolLit(expected) = candidate else {
                return Ok(None);
            };
            return Ok(Some(
                self.builder
                    .build_int_compare(
                        IntPredicate::EQ,
                        value.into_int_value(),
                        self.context.bool_type().const_int(*expected as u64, false),
                        "validator.in_bool",
                    )
                    .unwrap(),
            ));
        }
        if is_integer_type(&ty) && value.is_int_value() {
            let Some(expected) = self.integer_expr(candidate) else {
                return Ok(None);
            };
            let value = value.into_int_value();
            return Ok(Some(
                self.builder
                    .build_int_compare(
                        IntPredicate::EQ,
                        value,
                        value
                            .get_type()
                            .const_int(expected as u64, !is_unsigned_int_type(&ty)),
                        "validator.in_integer",
                    )
                    .unwrap(),
            ));
        }
        if is_float_type(&ty) && value.is_float_value() {
            let Some(expected) = self.float_expr(candidate) else {
                return Ok(None);
            };
            let value = value.into_float_value();
            return Ok(Some(
                self.builder
                    .build_float_compare(
                        inkwell::FloatPredicate::OEQ,
                        value,
                        value.get_type().const_float(expected),
                        "validator.in_float",
                    )
                    .unwrap(),
            ));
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
            "port" => {
                let min = value.get_type().const_int(1, signed);
                let max = value.get_type().const_int(65_535, signed);
                let below = self
                    .builder
                    .build_int_compare(
                        self.int_less_than_predicate(signed),
                        value,
                        min,
                        "validator.port.min",
                    )
                    .unwrap();
                let above = self
                    .builder
                    .build_int_compare(
                        self.int_greater_than_predicate(signed),
                        value,
                        max,
                        "validator.port.max",
                    )
                    .unwrap();
                Some(
                    self.builder
                        .build_or(below, above, "validator.port")
                        .unwrap(),
                )
            }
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
        // Route the failure through the runtime panic helper, which reports the
        // message on stderr and aborts. Centralizing it here keeps every
        // validator failure on a single path (the foundation for structured
        // HTTP and `.env` reporting later).
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let panic_fn = self.declare_libc_fn("rsts_panic_validation", &[ptr_type.into()], None);
        self.builder
            .build_call(panic_fn, &[message.as_pointer_value().into()], "")
            .unwrap();
        self.builder.build_unreachable().unwrap();
        self.builder.position_at_end(valid);
    }

    fn emit_validator_failure_if(
        &self,
        invalid: IntValue<'ctx>,
        decorator: &ValidatorDecorator,
        target: &str,
    ) {
        let validator = validator_display(decorator);
        let detail = validator_message(decorator).unwrap_or_else(|| "value is invalid".to_string());
        let message =
            format!("rsts validation error: `{validator}` failed for `{target}`: {detail}");
        self.emit_validation_failure_if(invalid, &message);
    }

    fn emit_string_length(&self, value: PointerValue<'ctx>) -> IntValue<'ctx> {
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let i64_type = self.context.i64_type();
        let function =
            self.declare_libc_fn("rsts_string_len", &[ptr_type.into()], Some(i64_type.into()));
        self.builder
            .build_call(function, &[value.into()], "validator.string_len")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value()
    }

    fn emit_string_predicate(
        &self,
        value: PointerValue<'ctx>,
        name: &str,
    ) -> Option<IntValue<'ctx>> {
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let i64_type = self.context.i64_type();
        let function = self.declare_libc_fn(name, &[ptr_type.into()], Some(i64_type.into()));
        Some(
            self.builder
                .build_call(function, &[value.into()], "validator.string_predicate")
                .unwrap()
                .try_as_basic_value()
                .basic()
                .unwrap()
                .into_int_value(),
        )
    }

    fn invert_runtime_predicate(&self, result: IntValue<'ctx>) -> IntValue<'ctx> {
        self.builder
            .build_int_compare(
                IntPredicate::EQ,
                result,
                result.get_type().const_zero(),
                "validator.invalid",
            )
            .unwrap()
    }

    fn string_arg_pointer(&self, args: &[Expr], index: usize) -> Option<PointerValue<'ctx>> {
        let Expr::StrLit(value) = args.get(index)? else {
            return None;
        };
        Some(
            self.builder
                .build_global_string_ptr(value, "validator.string_arg")
                .unwrap()
                .as_pointer_value(),
        )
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

    fn emit_array_unique_predicate(
        &self,
        array: StructValue<'ctx>,
        element: &Type,
    ) -> Result<Option<IntValue<'ctx>>, String> {
        let element = self.resolve_type(element);
        if !matches!(element, Type::Bool | Type::Str)
            && !is_integer_type(&element)
            && !is_float_type(&element)
        {
            return Ok(None);
        }
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let i64_type = self.context.i64_type();
        let i32_type = self.context.i32_type();
        let array_type = self.llvm_type(&Type::Array(Box::new(element.clone())));
        let slot = self
            .builder
            .build_alloca(array_type, "validator.unique_array")
            .unwrap();
        self.builder.build_store(slot, array).unwrap();
        let element_size = self
            .llvm_type(&element)
            .size_of()
            .ok_or_else(|| format!("error: array element type `{element}` has no native size"))?;
        let function = self.declare_libc_fn(
            "rsts_array_unique",
            &[pointer.into(), i64_type.into(), i32_type.into()],
            Some(i64_type.into()),
        );
        Ok(Some(
            self.builder
                .build_call(
                    function,
                    &[
                        slot.into(),
                        element_size.into(),
                        i32_type
                            .const_int(matches!(element, Type::Str) as u64, false)
                            .into(),
                    ],
                    "validator.unique",
                )
                .unwrap()
                .try_as_basic_value()
                .basic()
                .unwrap()
                .into_int_value(),
        ))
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

fn sanitize_validator_symbol(value: &str) -> String {
    value
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character
            } else {
                '_'
            }
        })
        .collect()
}

pub(super) fn validators_imply_non_zero(decorators: &[ValidatorDecorator]) -> bool {
    decorators.iter().any(|decorator| {
        decorator.name == "notEqual" && matches!(decorator.args.first(), Some(Expr::IntLit(0)))
    })
}
