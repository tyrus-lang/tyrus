//! Native array representation, indexing, bounds checks, and method calls.

use super::*;

impl<'ctx> Codegen<'ctx> {
    pub(super) fn emit_object_literal(
        &mut self,
        name: &str,
        values: &[(String, Expr)],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let fields = self
            .interfaces
            .get(name)
            .cloned()
            .ok_or_else(|| format!("error: unknown interface `{name}`"))?;
        let value =
            self.emit_object_literal_with_fields(&Type::Named(name.to_string()), &fields, values)?;
        self.emit_named_object_validator_call(name, value)?;
        Ok(value)
    }

    pub(super) fn emit_object_literal_with_fields(
        &mut self,
        ty: &Type,
        fields: &[Field],
        values: &[(String, Expr)],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let struct_type = self.llvm_type(ty).into_struct_type();
        let mut result = struct_type.get_undef();
        for (index, field) in fields.iter().enumerate() {
            let storage_type = field_storage_type(field);
            let value = if let Some((_, expression)) = values
                .iter()
                .find(|(candidate, _)| candidate == &field.name)
            {
                self.emit_expr_as(expression, &storage_type)?
            } else {
                self.emit_zero(&storage_type)?
            };
            result = self
                .builder
                .build_insert_value(result, value, index as u32, &field.name)
                .map_err(|error| error.to_string())?
                .into_struct_value();
        }
        if matches!(transparent_codegen_type(ty), Type::Object(_)) {
            self.emit_object_value_validator_checks(result, fields)?;
        }
        Ok(result.into())
    }

    /// The element type of `new Set(initial)` inferred from an array-literal
    /// initializer (used when no explicit `<T>` is given).
    pub(super) fn new_set_element_type(&self, initial: Option<&Expr>) -> Option<Type> {
        match initial {
            Some(Expr::ArrayLit(values)) => self.infer_array_literal_type(values),
            _ => None,
        }
    }

    pub(super) fn infer_array_literal_type(&self, values: &[Expr]) -> Option<Type> {
        let first = values.first()?;
        let inferred = match first {
            Expr::IntLit(_) => Type::I32,
            Expr::FloatLit(_) => Type::F64,
            _ => self.expr_type_hint(first)?,
        };
        if matches!(first, Expr::UIntLit(_)) {
            return None;
        }
        values
            .iter()
            .all(|value| {
                matches!(value, Expr::IntLit(_)) && matches!(inferred, Type::I32)
                    || matches!(value, Expr::FloatLit(_)) && matches!(inferred, Type::F64)
                    || self.expr_type_hint(value).as_ref() == Some(&inferred)
            })
            .then_some(inferred)
    }

    pub(super) fn emit_array_literal(
        &mut self,
        values: &[Expr],
        element: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let element_type = self.llvm_type(element);
        let usize_type = self.usize_type();
        let pointer_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let element_size = element_type
            .size_of()
            .ok_or_else(|| format!("error: array element type `{element}` has no native size"))?;

        // Each element is either a plain value or a spread of another array,
        // whose length is only known at run time. Evaluate every element once,
        // left to right, to preserve evaluation order before allocating.
        enum Segment<'v> {
            Value(BasicValueEnum<'v>),
            Spread {
                data: PointerValue<'v>,
                length: IntValue<'v>,
            },
        }
        let mut segments = Vec::with_capacity(values.len());
        let mut fixed_count: u64 = 0;
        for value in values {
            if let Expr::Spread(inner) = value {
                let source = self.emit_expr(inner)?.into_struct_value();
                let data = self
                    .builder
                    .build_extract_value(source, 0, "spread_data")
                    .unwrap()
                    .into_pointer_value();
                let length = self
                    .builder
                    .build_extract_value(source, 1, "spread_length")
                    .unwrap()
                    .into_int_value();
                segments.push(Segment::Spread { data, length });
            } else {
                segments.push(Segment::Value(self.emit_expr_as(value, element)?));
                fixed_count += 1;
            }
        }

        // Total length = fixed elements + the length of every spread source.
        let mut length = usize_type.const_int(fixed_count, false);
        for segment in &segments {
            if let Segment::Spread {
                length: spread_length,
                ..
            } = segment
            {
                length = self
                    .builder
                    .build_int_add(length, *spread_length, "array_length")
                    .unwrap();
            }
        }

        let allocation_size = self
            .builder
            .build_int_mul(element_size, length, "array_allocation_size")
            .unwrap();
        let malloc =
            self.declare_libc_fn("malloc", &[usize_type.into()], Some(pointer_type.into()));
        let data = self
            .builder
            .build_call(malloc, &[allocation_size.into()], "array_data")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();

        // Fill the buffer, advancing a running element offset: a plain value
        // writes one slot; a spread `memcpy`s its whole source.
        let mut offset = usize_type.const_zero();
        for segment in segments {
            let slot = unsafe {
                self.builder
                    .build_gep(element_type, data, &[offset], "array_element")
                    .unwrap()
            };
            match segment {
                Segment::Value(value) => {
                    self.builder.build_store(slot, value).unwrap();
                    offset = self
                        .builder
                        .build_int_add(offset, usize_type.const_int(1, false), "array_offset")
                        .unwrap();
                }
                Segment::Spread {
                    data: source,
                    length: spread_length,
                } => {
                    let copy_size = self
                        .builder
                        .build_int_mul(element_size, spread_length, "spread_copy_size")
                        .unwrap();
                    self.builder
                        .build_memcpy(slot, 1, source, 1, copy_size)
                        .map_err(|error| error.to_string())?;
                    offset = self
                        .builder
                        .build_int_add(offset, spread_length, "array_offset")
                        .unwrap();
                }
            }
        }

        let array_type = self.llvm_type(&Type::Array(Box::new(element.clone())));
        let mut array = array_type.into_struct_type().get_undef();
        array = self
            .builder
            .build_insert_value(array, data, 0, "array_data_field")
            .unwrap()
            .into_struct_value();
        array = self
            .builder
            .build_insert_value(array, length, 1, "array_length_field")
            .unwrap()
            .into_struct_value();
        array = self
            .builder
            .build_insert_value(array, length, 2, "array_capacity_field")
            .unwrap()
            .into_struct_value();
        Ok(array.into())
    }

    pub(super) fn emit_tuple_literal(
        &mut self,
        values: &[Expr],
        elements: &[Type],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if values.len() != elements.len() {
            return Err(format!(
                "error: tuple literal has {} elements but tuple type has {}",
                values.len(),
                elements.len()
            ));
        }
        let tuple_type = Type::Tuple(elements.to_vec());
        let mut tuple = self.llvm_type(&tuple_type).into_struct_type().get_undef();
        for (index, (value, element)) in values.iter().zip(elements).enumerate() {
            let value = self.emit_expr_as(value, element)?;
            tuple = self
                .builder
                .build_insert_value(tuple, value, index as u32, "tuple_element")
                .map_err(|error| error.to_string())?
                .into_struct_value();
        }
        Ok(tuple.into())
    }

    pub(super) fn emit_array_index(
        &mut self,
        object: &Expr,
        index: &Expr,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let array_type = self
            .expr_type_hint(object)
            .ok_or_else(|| "error: cannot infer indexed array type".to_string())?;
        let Type::Array(element) = transparent_codegen_type(&array_type) else {
            return Err(format!("error: cannot index into type `{array_type}`"));
        };
        let element = element.as_ref();
        let array = self.emit_expr(object)?.into_struct_value();
        let data = self
            .builder
            .build_extract_value(array, 0, "array_data")
            .unwrap()
            .into_pointer_value();
        let length = self
            .builder
            .build_extract_value(array, 1, "array_length")
            .unwrap()
            .into_int_value();
        let index = self.emit_expr_as(index, &Type::Usize)?.into_int_value();
        self.emit_array_bounds_check(index, length)?;
        let slot = unsafe {
            self.builder
                .build_gep(self.llvm_type(element), data, &[index], "array_index")
                .unwrap()
        };
        self.builder
            .build_load(self.llvm_type(element), slot, "array_value")
            .map_err(|error| error.to_string())
    }

    pub(super) fn emit_array_bounds_check(
        &self,
        index: IntValue<'ctx>,
        length: IntValue<'ctx>,
    ) -> Result<(), String> {
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: array access outside function")?;
        let error = self
            .context
            .append_basic_block(function, "array.bounds.error");
        let valid = self
            .context
            .append_basic_block(function, "array.bounds.valid");
        let too_large = self
            .builder
            .build_int_compare(IntPredicate::UGE, index, length, "index_too_large")
            .unwrap();
        self.builder
            .build_conditional_branch(too_large, error, valid)
            .unwrap();

        self.builder.position_at_end(error);
        let message = self
            .builder
            .build_global_string_ptr(
                "error: array index out of bounds: tried to access index %lld, but the array has %lld element(s)\n",
                "array_bounds_message",
            )
            .unwrap();
        let dprintf = self.declare_dprintf();
        self.builder
            .build_call(
                dprintf,
                &[
                    self.context.i32_type().const_int(2, false).into(),
                    message.as_pointer_value().into(),
                    index.into(),
                    length.into(),
                ],
                "",
            )
            .unwrap();
        self.emit_exit_failure();
        self.builder.position_at_end(valid);
        Ok(())
    }

    pub(super) fn emit_array_method(
        &mut self,
        object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if is_functional_array_method(method) {
            return self.emit_functional_array_method(object, method, args, None);
        }
        let array_type = self
            .expr_type_hint(object)
            .ok_or_else(|| "error: cannot infer array receiver type".to_string())?;
        let Type::Array(element) = transparent_codegen_type(&array_type) else {
            unreachable!()
        };
        let element = element.as_ref();
        let llvm_array_type = self.llvm_type(&array_type);
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let i64_type = self.context.i64_type();
        let i32_type = self.context.i32_type();
        let array_slot = if let Expr::Ident(name) = object {
            self.load_var(name)
                .map(|(slot, _)| slot)
                .ok_or_else(|| format!("internal: array `{name}` was not found"))?
        } else {
            let value = self.emit_expr(object)?;
            let slot = self
                .builder
                .build_alloca(llvm_array_type, "array_receiver")
                .unwrap();
            self.builder.build_store(slot, value).unwrap();
            slot
        };
        let element_size = self
            .llvm_type(element)
            .size_of()
            .ok_or_else(|| format!("error: array element type `{element}` has no native size"))?;

        let value_pointer = |this: &mut Self, value: &Expr| -> Result<PointerValue<'ctx>, String> {
            let slot = this
                .builder
                .build_alloca(this.llvm_type(element), "array_method_value")
                .unwrap();
            let value = this.emit_expr_as(value, element)?;
            this.builder.build_store(slot, value).unwrap();
            Ok(slot)
        };

        match method {
            "push" | "unshift" => {
                let symbol = format!("rsts_array_{method}");
                let function = self.declare_libc_fn(
                    &symbol,
                    &[pointer.into(), pointer.into(), i64_type.into()],
                    Some(i64_type.into()),
                );
                let mut result = self.array_length_from_slot(array_slot, llvm_array_type);
                let values: Box<dyn Iterator<Item = &Expr>> = if method == "unshift" {
                    Box::new(args.iter().rev())
                } else {
                    Box::new(args.iter())
                };
                for value in values {
                    let value = value_pointer(self, value)?;
                    result = self
                        .builder
                        .build_call(
                            function,
                            &[array_slot.into(), value.into(), element_size.into()],
                            "array_length",
                        )
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap()
                        .into_int_value();
                }
                Ok(result.into())
            }
            "includes" | "indexOf" | "lastIndexOf" => {
                let value = value_pointer(self, &args[0])?;
                let function = self.declare_libc_fn(
                    "rsts_array_index_of",
                    &[
                        pointer.into(),
                        pointer.into(),
                        i64_type.into(),
                        i32_type.into(),
                        self.context.bool_type().into(),
                    ],
                    Some(i64_type.into()),
                );
                let index = self
                    .builder
                    .build_call(
                        function,
                        &[
                            array_slot.into(),
                            value.into(),
                            element_size.into(),
                            i32_type
                                .const_int(matches!(element, Type::Str) as u64, false)
                                .into(),
                            self.context
                                .bool_type()
                                .const_int((method == "lastIndexOf") as u64, false)
                                .into(),
                        ],
                        "array_index_of",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                if method == "includes" {
                    Ok(self
                        .builder
                        .build_int_compare(
                            IntPredicate::NE,
                            index,
                            i64_type.const_int(u64::MAX, true),
                            "array_includes",
                        )
                        .unwrap()
                        .into())
                } else {
                    Ok(index.into())
                }
            }
            "reverse" | "fill" | "copyWithin" => {
                let symbol = format!(
                    "rsts_array_{}",
                    if method == "copyWithin" {
                        "copy_within"
                    } else {
                        method
                    }
                );
                let result = if method == "reverse" {
                    let function = self.declare_libc_fn(
                        &symbol,
                        &[pointer.into(), i64_type.into()],
                        Some(i32_type.into()),
                    );
                    self.builder.build_call(
                        function,
                        &[array_slot.into(), element_size.into()],
                        "array_mutation",
                    )
                } else if method == "fill" {
                    let value = value_pointer(self, &args[0])?;
                    let length = self.array_length_from_slot(array_slot, llvm_array_type);
                    let start = if args.len() > 1 {
                        self.emit_expr_as(&args[1], &Type::I64)?.into_int_value()
                    } else {
                        i64_type.const_zero()
                    };
                    let end = if args.len() > 2 {
                        self.emit_expr_as(&args[2], &Type::I64)?.into_int_value()
                    } else {
                        length
                    };
                    let function = self.declare_libc_fn(
                        &symbol,
                        &[
                            pointer.into(),
                            pointer.into(),
                            i64_type.into(),
                            i64_type.into(),
                            i64_type.into(),
                        ],
                        Some(i32_type.into()),
                    );
                    self.builder.build_call(
                        function,
                        &[
                            array_slot.into(),
                            value.into(),
                            start.into(),
                            end.into(),
                            element_size.into(),
                        ],
                        "array_mutation",
                    )
                } else {
                    let length = self.array_length_from_slot(array_slot, llvm_array_type);
                    let target = self.emit_expr_as(&args[0], &Type::I64)?.into_int_value();
                    let start = self.emit_expr_as(&args[1], &Type::I64)?.into_int_value();
                    let end = if args.len() > 2 {
                        self.emit_expr_as(&args[2], &Type::I64)?.into_int_value()
                    } else {
                        length
                    };
                    let function = self.declare_libc_fn(
                        &symbol,
                        &[
                            pointer.into(),
                            i64_type.into(),
                            i64_type.into(),
                            i64_type.into(),
                            i64_type.into(),
                        ],
                        Some(i32_type.into()),
                    );
                    self.builder.build_call(
                        function,
                        &[
                            array_slot.into(),
                            target.into(),
                            start.into(),
                            end.into(),
                            element_size.into(),
                        ],
                        "array_mutation",
                    )
                };
                let result = result
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                self.emit_abort_if_negative(result, method, "array.method")?;
                self.builder
                    .build_load(llvm_array_type, array_slot, "array_result")
                    .map_err(|error| error.to_string())
            }
            "slice" | "concat" | "toReversed" | "with" => {
                let output = self
                    .builder
                    .build_alloca(llvm_array_type, "array_output")
                    .unwrap();
                let result = if method == "concat" {
                    let right_value = self.emit_expr_as(&args[0], &array_type)?;
                    let right = self
                        .builder
                        .build_alloca(llvm_array_type, "array_concat_right")
                        .unwrap();
                    self.builder.build_store(right, right_value).unwrap();
                    let function = self.declare_libc_fn(
                        "rsts_array_concat",
                        &[
                            pointer.into(),
                            pointer.into(),
                            i64_type.into(),
                            pointer.into(),
                        ],
                        Some(i32_type.into()),
                    );
                    self.builder.build_call(
                        function,
                        &[
                            array_slot.into(),
                            right.into(),
                            element_size.into(),
                            output.into(),
                        ],
                        "array_copy",
                    )
                } else if method == "with" {
                    let index = self.emit_expr_as(&args[0], &Type::I64)?.into_int_value();
                    let value = value_pointer(self, &args[1])?;
                    let function = self.declare_libc_fn(
                        "rsts_array_with",
                        &[
                            pointer.into(),
                            i64_type.into(),
                            pointer.into(),
                            i64_type.into(),
                            pointer.into(),
                        ],
                        Some(i32_type.into()),
                    );
                    self.builder.build_call(
                        function,
                        &[
                            array_slot.into(),
                            index.into(),
                            value.into(),
                            element_size.into(),
                            output.into(),
                        ],
                        "array_copy",
                    )
                } else {
                    let length = self.array_length_from_slot(array_slot, llvm_array_type);
                    let start = if method == "toReversed" || args.is_empty() {
                        i64_type.const_zero()
                    } else {
                        self.emit_expr_as(&args[0], &Type::I64)?.into_int_value()
                    };
                    let end = if method == "toReversed" || args.len() < 2 {
                        length
                    } else {
                        self.emit_expr_as(&args[1], &Type::I64)?.into_int_value()
                    };
                    let function = self.declare_libc_fn(
                        "rsts_array_slice",
                        &[
                            pointer.into(),
                            i64_type.into(),
                            i64_type.into(),
                            i64_type.into(),
                            pointer.into(),
                        ],
                        Some(i32_type.into()),
                    );
                    self.builder.build_call(
                        function,
                        &[
                            array_slot.into(),
                            start.into(),
                            end.into(),
                            element_size.into(),
                            output.into(),
                        ],
                        "array_copy",
                    )
                };
                let result = result
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                self.emit_abort_if_negative(result, method, "array.method")?;
                if method == "toReversed" {
                    let reverse = self.declare_libc_fn(
                        "rsts_array_reverse",
                        &[pointer.into(), i64_type.into()],
                        Some(i32_type.into()),
                    );
                    self.builder
                        .build_call(
                            reverse,
                            &[output.into(), element_size.into()],
                            "array_reverse",
                        )
                        .unwrap();
                }
                self.builder
                    .build_load(llvm_array_type, output, "array_result")
                    .map_err(|error| error.to_string())
            }
            "join" => {
                let separator = if args.is_empty() {
                    self.builder
                        .build_global_string_ptr(",", "array_join_separator")
                        .unwrap()
                        .as_pointer_value()
                } else {
                    self.emit_expr_as(&args[0], &Type::Str)?
                        .into_pointer_value()
                };
                let function = self.declare_libc_fn(
                    "rsts_array_join",
                    &[pointer.into(), pointer.into()],
                    Some(pointer.into()),
                );
                Ok(self
                    .builder
                    .build_call(
                        function,
                        &[array_slot.into(), separator.into()],
                        "array_join",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap())
            }
            _ => Err(format!("error: unsupported array method `{method}`")),
        }
    }

    pub(super) fn array_length_from_slot(
        &self,
        slot: PointerValue<'ctx>,
        array_type: BasicTypeEnum<'ctx>,
    ) -> IntValue<'ctx> {
        self.builder
            .build_extract_value(
                self.builder
                    .build_load(array_type, slot, "array")
                    .unwrap()
                    .into_struct_value(),
                1,
                "array_length",
            )
            .unwrap()
            .into_int_value()
    }
}
