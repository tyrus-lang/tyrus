//! Rebuilding a value as a type that stores it differently.
//!
//! The checker accepts `i32[]` where `(i32?)[]` is expected, an object whose
//! fields are written in another order, or one without an optional field. The
//! bytes of those types differ: an optional is a pointer, a union has a tag and
//! an object type keeps its own field order. Such a value is rebuilt here, one
//! part at a time, as a copy the receiver owns. The source keeps its own.

use super::*;

impl<'ctx> Codegen<'ctx> {
    /// Whether an arm of a ternary has to be rebuilt to be read as `expected`,
    /// which then every arm is emitted as.
    pub(crate) fn ternary_to_convert(&self, expression: &Expr, expected: &Type) -> bool {
        match expression.kind() {
            ExprKind::Ternary {
                then_expr,
                else_expr,
                ..
            } => {
                self.ternary_to_convert(then_expr, expected)
                    || self.ternary_to_convert(else_expr, expected)
            }
            _ => self.shape_to_convert(expression, expected).is_some(),
        }
    }

    /// The type of `expression` when it has to be rebuilt to be read as
    /// `expected`. A literal never does: its parts are emitted as `expected`.
    pub(crate) fn shape_to_convert(&self, expression: &Expr, expected: &Type) -> Option<Type> {
        let built_in_place = match expression.kind() {
            ExprKind::Ident(_)
            | ExprKind::FieldAccess { .. }
            | ExprKind::OptionalFieldAccess { .. }
            | ExprKind::IndexAccess { .. }
            | ExprKind::MethodCall { .. }
            | ExprKind::OptionalMethodCall { .. }
            | ExprKind::CallValue { .. }
            | ExprKind::ObjectUpdate { .. }
            | ExprKind::Await(_)
            | ExprKind::BinOp {
                op: BinOp::NullCoalesce,
                ..
            }
            | ExprKind::Unwrap(_) => false,
            ExprKind::FnCall { callee, .. } => matches!(callee.as_str(), "Ok" | "Err"),
            _ => true,
        };
        if built_in_place {
            return None;
        }
        let from = self.resolve_type(&self.expr_type_hint(expression)?);
        let comparable = match (
            transparent_codegen_type(&from),
            transparent_codegen_type(expected),
        ) {
            (Type::Array(_) | Type::Tuple(_), Type::Array(_))
            | (Type::Tuple(_), Type::Tuple(_))
            | (Type::Optional(_), Type::Optional(_))
            | (Type::Result { .. }, Type::Result { .. }) => true,
            (source, target) => {
                self.stored_fields(source).is_some() && self.stored_fields(target).is_some()
            }
        };
        let tuple_fills_array = match (
            transparent_codegen_type(&from),
            transparent_codegen_type(expected),
        ) {
            (Type::Tuple(elements), Type::Array(element)) => elements
                .iter()
                .all(|position| self.has_same_shape(position, element)),
            _ => false,
        };
        (comparable && !tuple_fills_array && !self.has_same_shape(&from, expected)).then_some(from)
    }

    /// Emits `expression`, of type `from`, as a copy stored like `to`.
    pub(crate) fn emit_converted_shape(
        &mut self,
        expression: &Expr,
        from: &Type,
        to: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let value = self.emit_expr(expression)?;
        let storage = self.llvm_type(to);
        let slot = self.entry_alloca(storage, "converted.shape")?;
        self.emit_converted_into(slot, value, from, to)?;
        let converted = self
            .builder
            .build_load(storage, slot, "converted.shape.value")
            .map_err(|error| error.to_string())?;
        if !to.is_plain_data() {
            self.record_owned_native_result(converted, to.clone());
        }
        Ok(converted)
    }

    fn stored_fields(&self, ty: &Type) -> Option<Vec<Field>> {
        match ty {
            Type::Named(name) => self.interfaces.get(name).cloned(),
            Type::Object(fields) => Some(fields.clone()),
            _ => None,
        }
    }

    /// Whether a value of type `left` can be read in place as `right`. Types it
    /// cannot tell apart, such as native handles, count as the same.
    pub(crate) fn has_same_shape(&self, left: &Type, right: &Type) -> bool {
        let (left, right) = (self.resolve_type(left), self.resolve_type(right));
        let (left, right) = (
            transparent_codegen_type(&left),
            transparent_codegen_type(&right),
        );
        if left == right {
            return true;
        }
        let same_list = |left: &[Type], right: &[Type]| {
            left.len() == right.len()
                && left
                    .iter()
                    .zip(right)
                    .all(|(left, right)| self.has_same_shape(left, right))
        };
        match (left, right) {
            (Type::Optional(left), Type::Optional(right))
            | (Type::Array(left), Type::Array(right))
            | (Type::Set(left), Type::Set(right)) => self.has_same_shape(left, right),
            (Type::Optional(_), other) | (other, Type::Optional(_)) => {
                matches!(
                    other,
                    Type::Infer | Type::Unknown | Type::Generic(_) | Type::Never
                )
            }
            (Type::Tuple(left), Type::Tuple(right)) | (Type::Union(left), Type::Union(right)) => {
                same_list(left, right)
            }
            (Type::Array(_), Type::Tuple(_)) | (Type::Tuple(_), Type::Array(_)) => false,
            // A union of literals is only its tag, and a plain `string` never
            // turns into one: the checker refuses it.
            (Type::Union(variants), other) | (other, Type::Union(variants)) => {
                Self::union_is_payload_free(variants)
                    || matches!(
                        other,
                        Type::Infer | Type::Unknown | Type::Generic(_) | Type::Never
                    )
            }
            (
                Type::Result {
                    success: left,
                    error: left_error,
                },
                Type::Result {
                    success: right,
                    error: right_error,
                },
            ) => self.has_same_shape(left, right) && self.has_same_shape(left_error, right_error),
            (Type::Map(key, value), Type::Map(other_key, other_value)) => {
                self.has_same_shape(key, other_key) && self.has_same_shape(value, other_value)
            }
            (
                Type::Function { params, ret },
                Type::Function {
                    params: other_params,
                    ret: other_ret,
                },
            ) => {
                params
                    .iter()
                    .zip(other_params)
                    .all(|(param, other)| self.has_same_shape(param, other))
                    && self.has_same_shape(ret, other_ret)
            }
            (
                Type::Apply { name, args },
                Type::Apply {
                    name: other_name,
                    args: other_args,
                },
            ) => name != other_name || same_list(args, other_args),
            (Type::Object(_), Type::Object(_) | Type::Named(_))
            | (Type::Named(_), Type::Object(_)) => {
                match (self.stored_fields(left), self.stored_fields(right)) {
                    (Some(left), Some(right)) => {
                        left.len() == right.len()
                            && left.iter().zip(&right).all(|(left, right)| {
                                left.name == right.name
                                    && self.has_same_shape(
                                        &field_storage_type(left),
                                        &field_storage_type(right),
                                    )
                            })
                    }
                    _ => true,
                }
            }
            _ => true,
        }
    }

    /// Stores in `destination` an owned copy of `value`, a `from`, laid out as a
    /// `to`.
    fn emit_converted_into(
        &mut self,
        destination: PointerValue<'ctx>,
        value: BasicValueEnum<'ctx>,
        from: &Type,
        to: &Type,
    ) -> Result<(), String> {
        let (from, to) = (self.resolve_type(from), self.resolve_type(to));
        if self.has_same_shape(&from, &to) {
            if !to.is_plain_data() && self.async_owned_value_supported(&to) {
                return self.emit_async_clone_value_into(destination, value, &to);
            }
            self.builder
                .build_store(destination, value)
                .map_err(|error| error.to_string())?;
            return Ok(());
        }
        let refused = || format!("error: a value of type `{from}` cannot be stored as `{to}`");
        match (
            transparent_codegen_type(&from),
            transparent_codegen_type(&to),
        ) {
            (Type::Optional(source), Type::Optional(target)) => self.emit_converted_optional(
                destination,
                value.into_pointer_value(),
                source,
                target,
            ),
            (_, Type::Optional(target)) => {
                let boxed = self.heap_alloc(self.llvm_type(target), "converted.box")?;
                self.emit_converted_into(boxed, value, &from, target)?;
                self.builder
                    .build_store(destination, boxed)
                    .map_err(|error| error.to_string())?;
                Ok(())
            }
            (Type::Union(source), Type::Union(target)) => {
                self.emit_converted_variants(destination, value, source, target)
            }
            (
                Type::Result {
                    success: source,
                    error: source_error,
                },
                Type::Result {
                    success: target,
                    error: target_error,
                },
            ) => {
                let source = [(**source).clone(), (**source_error).clone()];
                let target = [(**target).clone(), (**target_error).clone()];
                self.emit_converted_variants(destination, value, &source, &target)
            }
            (_, Type::Union(target)) => {
                let index = self.converted_variant(&from, target).ok_or_else(refused)?;
                self.emit_converted_variant(destination, value, &from, target, index)
            }
            (Type::Array(source), Type::Array(target)) => {
                self.emit_converted_array(destination, value, source, target)
            }
            (Type::Tuple(source), Type::Tuple(target)) if source.len() == target.len() => {
                let storage = self.llvm_type(&to).into_struct_type();
                for (index, (source, target)) in source.iter().zip(target).enumerate() {
                    let part = self.extract_part(value, index as u32)?;
                    let slot = self.part_slot(storage, destination, index as u32)?;
                    self.emit_converted_into(slot, part, source, target)?;
                }
                Ok(())
            }
            (Type::Tuple(source), Type::Array(target)) => {
                let length = self
                    .context
                    .i64_type()
                    .const_int(source.len() as u64, false);
                let element = self.llvm_type(target);
                let data = self.emit_converted_buffer(target, length)?;
                for (index, source) in source.iter().enumerate() {
                    let part = self.extract_part(value, index as u32)?;
                    let index = self.context.i64_type().const_int(index as u64, false);
                    let slot = unsafe {
                        self.builder
                            .build_gep(element, data, &[index], "converted.element")
                            .map_err(|error| error.to_string())?
                    };
                    self.emit_converted_into(slot, part, source, target)?;
                }
                self.store_converted_array(destination, &to, data, length)
            }
            (source, target) => {
                let (Some(source), Some(target)) =
                    (self.stored_fields(source), self.stored_fields(target))
                else {
                    return Err(refused());
                };
                let storage = self.llvm_type(&to).into_struct_type();
                for (index, field) in target.iter().enumerate() {
                    let slot = self.part_slot(storage, destination, index as u32)?;
                    let target = field_storage_type(field);
                    let Some(position) = source
                        .iter()
                        .position(|candidate| candidate.name == field.name)
                    else {
                        let absent = self.emit_zero(&target)?;
                        self.builder
                            .build_store(slot, absent)
                            .map_err(|error| error.to_string())?;
                        continue;
                    };
                    let part = self.extract_part(value, position as u32)?;
                    let source = field_storage_type(&source[position]);
                    self.emit_converted_into(slot, part, &source, &target)?;
                }
                Ok(())
            }
        }
    }

    fn extract_part(
        &self,
        value: BasicValueEnum<'ctx>,
        index: u32,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        self.builder
            .build_extract_value(value.into_struct_value(), index, "converted.part")
            .map_err(|error| error.to_string())
    }

    fn part_slot(
        &self,
        storage: StructType<'ctx>,
        destination: PointerValue<'ctx>,
        index: u32,
    ) -> Result<PointerValue<'ctx>, String> {
        self.builder
            .build_struct_gep(storage, destination, index, "converted.slot")
            .map_err(|error| error.to_string())
    }

    fn conversion_block(
        &self,
        name: &str,
    ) -> Result<inkwell::basic_block::BasicBlock<'ctx>, String> {
        let function = self
            .builder
            .get_insert_block()
            .and_then(inkwell::basic_block::BasicBlock::get_parent)
            .ok_or("internal: shape conversion outside a function")?;
        Ok(self.context.append_basic_block(function, name))
    }

    fn emit_converted_optional(
        &mut self,
        destination: PointerValue<'ctx>,
        source: PointerValue<'ctx>,
        from: &Type,
        to: &Type,
    ) -> Result<(), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        self.builder
            .build_store(destination, pointer.const_null())
            .map_err(|error| error.to_string())?;
        let present = self.conversion_block("converted.optional.present")?;
        let merge = self.conversion_block("converted.optional.merge")?;
        let is_null = self
            .builder
            .build_is_null(source, "converted.optional.absent")
            .map_err(|error| error.to_string())?;
        self.builder
            .build_conditional_branch(is_null, merge, present)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(present);
        let payload = self
            .builder
            .build_load(self.llvm_type(from), source, "converted.optional.payload")
            .map_err(|error| error.to_string())?;
        let boxed = self.heap_alloc(self.llvm_type(to), "converted.optional.box")?;
        self.emit_converted_into(boxed, payload, from, to)?;
        self.builder
            .build_store(destination, boxed)
            .map_err(|error| error.to_string())?;
        self.builder
            .build_unconditional_branch(merge)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(merge);
        Ok(())
    }

    /// The variant of `target` that receives a value of type `from`.
    fn converted_variant(&self, from: &Type, target: &[Type]) -> Option<usize> {
        let from = transparent_codegen_type(from);
        target
            .iter()
            .position(|variant| transparent_codegen_type(variant) == from)
            .or_else(|| Self::union_retag_target(from, target).map(usize::from))
            .or_else(|| {
                target.iter().position(|variant| {
                    std::mem::discriminant(transparent_codegen_type(variant))
                        == std::mem::discriminant(from)
                        && self.has_same_shape(from, variant)
                })
            })
    }

    fn emit_converted_variant(
        &mut self,
        destination: PointerValue<'ctx>,
        value: BasicValueEnum<'ctx>,
        from: &Type,
        target: &[Type],
        index: usize,
    ) -> Result<(), String> {
        let storage = self.union_llvm_type(target);
        let tag = u8::try_from(index).map_err(|error| error.to_string())?;
        self.store_union_variant_tag(storage, destination, tag)?;
        if Self::union_is_payload_free(target) || matches!(target[index], Type::Void) {
            return Ok(());
        }
        let slot =
            self.union_payload_slot(target, destination, &target[index], "converted.payload")?;
        self.emit_converted_into(slot, value, from, &target[index])
    }

    fn emit_converted_variants(
        &mut self,
        destination: PointerValue<'ctx>,
        value: BasicValueEnum<'ctx>,
        source: &[Type],
        target: &[Type],
    ) -> Result<(), String> {
        let storage = self.union_llvm_type(source);
        let slot = self.entry_alloca(storage, "converted.union.source")?;
        self.builder
            .build_store(slot, value)
            .map_err(|error| error.to_string())?;
        let tag = self.load_union_tag(source, slot)?;
        let merge = self.conversion_block("converted.union.merge")?;
        let mut cases = Vec::with_capacity(source.len());
        for index in 0..source.len() {
            let block = self.conversion_block("converted.union.variant")?;
            cases.push((self.context.i8_type().const_int(index as u64, false), block));
        }
        self.builder
            .build_switch(tag, merge, &cases)
            .map_err(|error| error.to_string())?;
        for (index, (variant, (_, block))) in source.iter().zip(cases).enumerate() {
            self.builder.position_at_end(block);
            let position =
                if source.len() == target.len() && self.has_same_shape(variant, &target[index]) {
                    Some(index)
                } else {
                    self.converted_variant(variant, target)
                };
            // The two sides of a `Result` never trade places.
            let position = position.unwrap_or(index).min(target.len() - 1);
            let payload = if matches!(variant, Type::Void) {
                self.context.i8_type().const_zero().into()
            } else {
                self.load_union_payload(source, slot, variant, "converted.union.payload")?
            };
            self.emit_converted_variant(destination, payload, variant, target, position)?;
            self.builder
                .build_unconditional_branch(merge)
                .map_err(|error| error.to_string())?;
        }
        self.builder.position_at_end(merge);
        Ok(())
    }

    fn emit_converted_buffer(
        &mut self,
        element: &Type,
        length: IntValue<'ctx>,
    ) -> Result<PointerValue<'ctx>, String> {
        let size = self
            .llvm_type(element)
            .size_of()
            .ok_or_else(|| format!("error: array element type `{element}` has no native size"))?;
        self.emit_array_buffer(size, length)
    }

    fn store_converted_array(
        &mut self,
        destination: PointerValue<'ctx>,
        ty: &Type,
        data: PointerValue<'ctx>,
        length: IntValue<'ctx>,
    ) -> Result<(), String> {
        let storage = self.llvm_type(ty).into_struct_type();
        for (index, part) in [data.into(), length.into(), length.into()]
            .into_iter()
            .enumerate()
        {
            let part: BasicValueEnum<'ctx> = part;
            let slot = self.part_slot(storage, destination, index as u32)?;
            self.builder
                .build_store(slot, part)
                .map_err(|error| error.to_string())?;
        }
        Ok(())
    }

    fn emit_converted_array(
        &mut self,
        destination: PointerValue<'ctx>,
        value: BasicValueEnum<'ctx>,
        from: &Type,
        to: &Type,
    ) -> Result<(), String> {
        let i64_type = self.context.i64_type();
        let source = self.extract_part(value, 0)?.into_pointer_value();
        let length = self.extract_part(value, 1)?.into_int_value();
        let data = self.emit_converted_buffer(to, length)?;
        let index_slot = self.entry_alloca(i64_type, "converted.array.index")?;
        self.builder
            .build_store(index_slot, i64_type.const_zero())
            .map_err(|error| error.to_string())?;
        let head = self.conversion_block("converted.array.head")?;
        let body = self.conversion_block("converted.array.body")?;
        let done = self.conversion_block("converted.array.done")?;
        self.builder
            .build_unconditional_branch(head)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(head);
        let index = self
            .builder
            .build_load(i64_type, index_slot, "converted.array.position")
            .map_err(|error| error.to_string())?
            .into_int_value();
        let more = self
            .builder
            .build_int_compare(IntPredicate::ULT, index, length, "converted.array.more")
            .map_err(|error| error.to_string())?;
        self.builder
            .build_conditional_branch(more, body, done)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(body);
        let (from_storage, to_storage) = (self.llvm_type(from), self.llvm_type(to));
        // SAFETY: the loop only reaches positions below the length both
        // buffers were sized for.
        let (read, write) = unsafe {
            (
                self.builder
                    .build_gep(from_storage, source, &[index], "converted.array.read")
                    .map_err(|error| error.to_string())?,
                self.builder
                    .build_gep(to_storage, data, &[index], "converted.array.write")
                    .map_err(|error| error.to_string())?,
            )
        };
        let element = self
            .builder
            .build_load(from_storage, read, "converted.array.element")
            .map_err(|error| error.to_string())?;
        self.emit_converted_into(write, element, from, to)?;
        let next = self
            .builder
            .build_int_add(index, i64_type.const_int(1, false), "converted.array.next")
            .map_err(|error| error.to_string())?;
        self.builder
            .build_store(index_slot, next)
            .map_err(|error| error.to_string())?;
        self.builder
            .build_unconditional_branch(head)
            .map_err(|error| error.to_string())?;
        self.builder.position_at_end(done);
        self.store_converted_array(
            destination,
            &Type::Array(Box::new(to.clone())),
            data,
            length,
        )
    }
}
