use super::*;

impl<'ctx> Codegen<'ctx> {
    pub(super) fn emit_literal_pattern_condition(
        &mut self,
        pattern: &MatchPattern,
        subject_expr: &Expr,
        subject: BasicValueEnum<'ctx>,
        index: usize,
    ) -> Result<IntValue<'ctx>, String> {
        match pattern {
            MatchPattern::Lit(literal) => {
                let subject_type = self
                    .expr_type_hint(subject_expr)
                    .ok_or_else(|| "error: cannot infer type for match pattern".to_string())?;
                self.emit_literal_match(
                    subject,
                    &subject_type,
                    literal,
                    &format!("match.literal.{index}"),
                )
            }
            MatchPattern::Wildcard => Ok(self.context.bool_type().const_all_ones()),
            MatchPattern::ResultVariant {
                success,
                binding: Some(name),
            } if name == "_" => {
                let tag = self
                    .builder
                    .build_extract_value(subject.into_struct_value(), 0, "match.result.tag")
                    .unwrap()
                    .into_int_value();
                let matches_variant = self
                    .builder
                    .build_int_compare(
                        IntPredicate::EQ,
                        tag,
                        self.context
                            .i8_type()
                            .const_int(usize::from(!success) as u64, false),
                        "match.result.variant",
                    )
                    .unwrap();
                Ok(matches_variant)
            }
            MatchPattern::Binding(name)
            | MatchPattern::ResultVariant {
                binding: Some(name),
                ..
            } => {
                if matches!(pattern, MatchPattern::ResultVariant { .. })
                    && let Some(bindings) = self.match_result_bindings.last_mut()
                {
                    bindings.insert(name.clone());
                }
                let subject_type = self.expr_type_hint(subject_expr).ok_or_else(|| {
                    format!("error: cannot infer type for match binding `{name}`")
                })?;
                let resolved_subject_ty = self.resolve_type(&subject_type);
                let mut present = self.context.bool_type().const_all_ones();
                let (resolved_ty, bound_value) =
                    match transparent_codegen_type(&resolved_subject_ty) {
                        Type::Optional(inner) => {
                            let (holds_value, payload) =
                                self.emit_optional_payload(subject, inner)?;
                            present = holds_value;
                            (inner.as_ref().clone(), Some(payload))
                        }
                        Type::Result { success, error } => {
                            let variants = vec![success.as_ref().clone(), error.as_ref().clone()];
                            let variant_index = match pattern {
                                MatchPattern::ResultVariant { success, .. } => {
                                    usize::from(!success)
                                }
                                _ => index.min(1),
                            };
                            let payload_ty = variants[variant_index].clone();
                            if matches!(transparent_codegen_type(&payload_ty), Type::Void) {
                                (payload_ty, None)
                            } else {
                                let slot = self.native_value_slot(
                                    self.llvm_type(&resolved_subject_ty),
                                    subject,
                                    &format!("match.binding.{name}.result"),
                                )?;
                                let payload = self.load_union_payload(
                                    &variants,
                                    slot,
                                    &payload_ty,
                                    &format!("match.binding.{name}.payload"),
                                )?;
                                (payload_ty, Some(payload))
                            }
                        }
                        _ => (resolved_subject_ty.clone(), Some(subject)),
                    };
                if let Some(bound_value) = bound_value {
                    let llvm_ty = self.llvm_type(&resolved_ty);
                    let alloca = self.entry_alloca(llvm_ty, name)?;
                    self.builder.build_store(alloca, bound_value).unwrap();
                    self.store_var(name, alloca, resolved_ty);
                }

                if matches!(
                    transparent_codegen_type(&resolved_subject_ty),
                    Type::Result { .. }
                ) {
                    let tag = self
                        .builder
                        .build_extract_value(subject.into_struct_value(), 0, "match.result.tag")
                        .unwrap()
                        .into_int_value();
                    Ok(self
                        .builder
                        .build_int_compare(
                            IntPredicate::EQ,
                            tag,
                            self.context.i8_type().const_int(
                                match pattern {
                                    MatchPattern::ResultVariant { success, .. } => {
                                        usize::from(!success)
                                    }
                                    _ => index.min(1),
                                } as u64,
                                false,
                            ),
                            "match.result.variant",
                        )
                        .unwrap())
                } else {
                    Ok(present)
                }
            }
            MatchPattern::ResultVariant {
                success,
                binding: None,
            } => {
                let tag = self
                    .builder
                    .build_extract_value(subject.into_struct_value(), 0, "match.result.tag")
                    .unwrap()
                    .into_int_value();
                let matches_variant = self
                    .builder
                    .build_int_compare(
                        IntPredicate::EQ,
                        tag,
                        self.context
                            .i8_type()
                            .const_int(usize::from(!success) as u64, false),
                        "match.result.variant",
                    )
                    .unwrap();
                Ok(matches_variant)
            }
            _ => unreachable!("internal: not a literal, wildcard or binding pattern"),
        }
    }
}
