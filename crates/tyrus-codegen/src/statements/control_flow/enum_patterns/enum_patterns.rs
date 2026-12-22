use super::*;

impl<'ctx> Codegen<'ctx> {
    pub(super) fn emit_enum_variant_condition(
        &mut self,
        pattern: &MatchPattern,
        subject_expr: &Expr,
        subject: BasicValueEnum<'ctx>,
        index: usize,
    ) -> Result<IntValue<'ctx>, String> {
        match pattern {
            MatchPattern::EnumVariant {
                enum_name,
                variant,
                binding,
            } => {
                let subject_type = self.expr_type_hint(subject_expr).ok_or_else(|| {
                    "error: cannot infer type for match enum variant pattern".to_string()
                })?;
                let resolved_subject_ty = self.resolve_type(&subject_type);
                let carries_payload = matches!(
                    transparent_codegen_type(&resolved_subject_ty),
                    Type::Named(name) if self.enums.get(name).is_some_and(|info| info.is_algebraic)
                );
                if !carries_payload && binding.is_none() {
                    // The variant is the number or the string it stands for.
                    let member = Expr {
                        kind: ExprKind::FieldAccess {
                            object: Box::new(Expr {
                                kind: ExprKind::Ident(enum_name.clone()),
                                span: subject_expr.span,
                            }),
                            field: variant.clone(),
                        },
                        span: subject_expr.span,
                    };
                    return self.emit_match_condition(
                        &MatchPattern::Lit(member),
                        subject_expr,
                        subject,
                        index,
                    );
                }

                let mut condition = if let Type::Named(type_name) =
                    transparent_codegen_type(&resolved_subject_ty)
                {
                    if let Some(enum_info) = self.enums.get(type_name) {
                        if enum_info.is_algebraic {
                            let variant_index = enum_info
                                .members
                                .iter()
                                .position(|(name, _)| name == variant)
                                .ok_or_else(|| {
                                    format!(
                                        "error: variant `{variant}` not found in enum `{type_name}`"
                                    )
                                })?;
                            let tag = self
                                .builder
                                .build_extract_value(
                                    subject.into_struct_value(),
                                    0,
                                    &format!("match.enum.{enum_name}.{variant}.tag"),
                                )
                                .unwrap()
                                .into_int_value();
                            let expected_tag = self
                                .context
                                .i8_type()
                                .const_int(variant_index as u64, false);
                            Some(
                                self.builder
                                    .build_int_compare(
                                        IntPredicate::EQ,
                                        tag,
                                        expected_tag,
                                        &format!("match.enum.{enum_name}.{variant}.cond"),
                                    )
                                    .unwrap(),
                            )
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                } else {
                    None
                };

                if let Some(binding) = binding {
                    let single_field_payload = if let Type::Named(type_name) =
                        transparent_codegen_type(&resolved_subject_ty)
                    {
                        self.enums.get(type_name).is_some_and(|enum_info| {
                            enum_info
                                .members
                                .iter()
                                .position(|(name, _)| name == variant)
                                .is_some_and(|index| {
                                    matches!(
                                        &enum_info.member_kinds[index],
                                        EnumPayload::Tuple(types) if types.len() == 1
                                    )
                                })
                        })
                    } else {
                        false
                    };
                    let normalized;
                    let binding = match binding.as_ref() {
                        pattern @ (MatchPattern::Binding(_) | MatchPattern::Wildcard)
                            if single_field_payload =>
                        {
                            normalized = MatchPattern::Tuple(vec![pattern.clone()]);
                            &normalized
                        }
                        pattern => pattern,
                    };
                    match binding {
                        MatchPattern::Tuple(elements) => {
                            if let Type::Named(type_name) =
                                transparent_codegen_type(&resolved_subject_ty)
                                && let Some(enum_info) = self.enums.get(type_name).cloned()
                                && let Some(member_idx) = enum_info
                                    .members
                                    .iter()
                                    .position(|(name, _)| name == variant)
                                && let EnumPayload::Tuple(payload_types) =
                                    &enum_info.member_kinds[member_idx]
                                && payload_types.len() == elements.len()
                            {
                                let tag_size = self
                                    .context
                                    .i8_type()
                                    .size_of()
                                    .get_zero_extended_constant()
                                    .unwrap_or(1);
                                let byte_ptr_ty =
                                    self.context.ptr_type(inkwell::AddressSpace::default());
                                let payload_alloca = self
                                    .builder
                                    .build_alloca(
                                        self.llvm_type(&Type::Named(type_name.clone())),
                                        &format!("match.{enum_name}.{variant}.payload.alloca"),
                                    )
                                    .unwrap();
                                self.builder.build_store(payload_alloca, subject).unwrap();
                                let payload_struct_ptr = self
                                    .builder
                                    .build_pointer_cast(
                                        payload_alloca,
                                        byte_ptr_ty,
                                        &format!("match.{enum_name}.{variant}.payload.ptr"),
                                    )
                                    .map_err(|e| format!("pointer cast: {e}"))?;
                                let mut offset: u64 = tag_size;
                                for (elem, payload_ty) in elements.iter().zip(payload_types.iter())
                                {
                                    let elem_size = self.type_layout(payload_ty).0 as u64;
                                    if let MatchPattern::Binding(name) = elem {
                                        let elem_llvm_ty = self.llvm_type(payload_ty);
                                        let elem_ptr = unsafe {
                                            self.builder
                                                .build_gep(
                                                    self.context.i8_type(),
                                                    payload_struct_ptr,
                                                    &[self
                                                        .context
                                                        .i64_type()
                                                        .const_int(offset, false)],
                                                    &format!(
                                                        "match.{enum_name}.{variant}.{name}.ptr"
                                                    ),
                                                )
                                                .unwrap()
                                        };
                                        let alloca = self.entry_alloca(elem_llvm_ty, name)?;
                                        let alloca_byte_ptr = self
                                            .builder
                                            .build_pointer_cast(
                                                alloca,
                                                byte_ptr_ty,
                                                &format!(
                                                    "match.{enum_name}.{variant}.{name}.alloca.ptr"
                                                ),
                                            )
                                            .map_err(|e| format!("pointer cast: {e}"))?;
                                        let size_val =
                                            self.context.i64_type().const_int(elem_size, false);
                                        self.builder
                                            .build_memcpy(alloca_byte_ptr, 1, elem_ptr, 1, size_val)
                                            .map_err(|e| format!("memcpy: {e}"))?;
                                        self.store_var(name, alloca, payload_ty.clone());
                                    }
                                    offset += elem_size;
                                }
                            }
                        }
                        MatchPattern::Object(fields)
                            if self
                                .single_object_payload(&resolved_subject_ty, variant)
                                .is_some() =>
                        {
                            let object = self
                                .single_object_payload(&resolved_subject_ty, variant)
                                .ok_or("internal: a variant lost its object payload")?;
                            self.bind_object_payload_fields(fields, subject, &object)?;
                        }
                        MatchPattern::Object(fields) => {
                            if let Type::Named(type_name) =
                                transparent_codegen_type(&resolved_subject_ty)
                                && let Some(enum_info) = self.enums.get(type_name).cloned()
                                && let Some(member_idx) = enum_info
                                    .members
                                    .iter()
                                    .position(|(name, _)| name == variant)
                                && let EnumPayload::Struct(payload_fields) =
                                    &enum_info.member_kinds[member_idx]
                            {
                                let byte_ptr_ty =
                                    self.context.ptr_type(inkwell::AddressSpace::default());
                                let payload_alloca = self
                                    .builder
                                    .build_alloca(
                                        self.llvm_type(&Type::Named(type_name.clone())),
                                        &format!("match.{enum_name}.{variant}.payload.alloca"),
                                    )
                                    .unwrap();
                                self.builder.build_store(payload_alloca, subject).unwrap();
                                let payload_ptr = self
                                    .builder
                                    .build_pointer_cast(
                                        payload_alloca,
                                        byte_ptr_ty,
                                        &format!("match.{enum_name}.{variant}.payload.ptr"),
                                    )
                                    .map_err(|e| format!("pointer cast: {e}"))?;
                                let mut offset = self
                                    .context
                                    .i8_type()
                                    .size_of()
                                    .get_zero_extended_constant()
                                    .unwrap_or(1);
                                for payload_field in payload_fields {
                                    let field_ty = field_storage_type(payload_field);
                                    let field_llvm_ty = self.llvm_type(&field_ty);
                                    let field_size = self.type_layout(&field_ty).0 as u64;
                                    if let Some(pattern_field) =
                                        fields.iter().find(|field| field.key == payload_field.name)
                                        && let Some(name) = &pattern_field.binding
                                    {
                                        let field_ptr = unsafe {
                                            self.builder
                                                .build_gep(
                                                    self.context.i8_type(),
                                                    payload_ptr,
                                                    &[self
                                                        .context
                                                        .i64_type()
                                                        .const_int(offset, false)],
                                                    &format!(
                                                        "match.{enum_name}.{variant}.{name}.ptr"
                                                    ),
                                                )
                                                .unwrap()
                                        };
                                        let alloca = self.entry_alloca(field_llvm_ty, name)?;
                                        let alloca_byte_ptr = self
                                            .builder
                                            .build_pointer_cast(
                                                alloca,
                                                byte_ptr_ty,
                                                &format!(
                                                    "match.{enum_name}.{variant}.{name}.alloca.ptr"
                                                ),
                                            )
                                            .map_err(|e| format!("pointer cast: {e}"))?;
                                        let size_val =
                                            self.context.i64_type().const_int(field_size, false);
                                        self.builder
                                            .build_memcpy(
                                                alloca_byte_ptr,
                                                1,
                                                field_ptr,
                                                1,
                                                size_val,
                                            )
                                            .map_err(|e| format!("memcpy: {e}"))?;
                                        self.store_var(name, alloca, field_ty);
                                    }
                                    offset += field_size;
                                }
                            }
                        }
                        _ => {
                            let binding_cond =
                                self.emit_match_condition(binding, subject_expr, subject, index)?;
                            condition = Some(match condition {
                                Some(c) => self
                                    .builder
                                    .build_and(
                                        c,
                                        binding_cond,
                                        &format!("match.{enum_name}.{variant}.combined"),
                                    )
                                    .unwrap(),
                                None => binding_cond,
                            });
                        }
                    }
                }

                Ok(condition.unwrap_or_else(|| self.context.bool_type().const_all_ones()))
            }
            _ => unreachable!("internal: not an enum variant pattern"),
        }
    }

    /// The object `variant` holds when it holds that and nothing else, as in
    /// `Batch({ size: i32 })` or `Batch(Settings)`.
    fn single_object_payload(&self, subject: &Type, variant: &str) -> Option<Type> {
        let Type::Named(name) = transparent_codegen_type(subject) else {
            return None;
        };
        let info = self.enums.get(name)?;
        let member = info.members.iter().position(|(name, _)| name == variant)?;
        let EnumPayload::Tuple(types) = &info.member_kinds[member] else {
            return None;
        };
        let [payload] = types.as_slice() else {
            return None;
        };
        let payload = self.resolve_type(payload);
        match transparent_codegen_type(&payload) {
            Type::Object(_) => Some(payload),
            Type::Named(name) if self.interfaces.contains_key(name) => Some(payload),
            _ => None,
        }
    }

    fn bind_object_payload_fields(
        &mut self,
        fields: &[tyrus_core::ast::ObjectMatchField],
        subject: BasicValueEnum<'ctx>,
        object: &Type,
    ) -> Result<(), String> {
        let object = transparent_codegen_type(object).clone();
        let whole = self.entry_alloca(subject.get_type(), "match.payload.subject")?;
        self.builder.build_store(whole, subject).unwrap();
        let tag_size = self.context.i64_type().const_int(1, false);
        let stored = unsafe {
            self.builder
                .build_gep(self.context.i8_type(), whole, &[tag_size], "match.payload")
                .unwrap()
        };
        let storage = self.llvm_type(&object);
        let payload = self.entry_alloca(storage, "match.payload.object")?;
        let size = self
            .context
            .i64_type()
            .const_int(self.type_layout(&object).0 as u64, false);
        self.builder
            .build_memcpy(payload, 1, stored, 1, size)
            .map_err(|error| error.to_string())?;
        for field in fields {
            let Some(name) = &field.binding else {
                continue;
            };
            let index = self
                .struct_field_index(&object, &field.key)
                .ok_or_else(|| format!("internal: payload has no field `{}`", field.key))?;
            let ty = self
                .struct_field_type(&object, &field.key)
                .ok_or_else(|| format!("internal: field `{}` has no type", field.key))?;
            let place = self
                .builder
                .build_struct_gep(storage, payload, index, name)
                .map_err(|error| error.to_string())?;
            self.store_var(name, place, ty);
        }
        Ok(())
    }
}
