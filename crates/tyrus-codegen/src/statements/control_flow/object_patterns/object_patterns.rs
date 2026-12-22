use super::*;

impl<'ctx> Codegen<'ctx> {
    pub(super) fn emit_object_pattern_condition(
        &mut self,
        pattern: &MatchPattern,
        subject_expr: &Expr,
        subject: BasicValueEnum<'ctx>,
    ) -> Result<IntValue<'ctx>, String> {
        match pattern {
            MatchPattern::Object(fields) => {
                let subject_type = self.expr_type_hint(subject_expr).ok_or_else(|| {
                    "error: cannot infer type for match object pattern".to_string()
                })?;

                let mut resolved_subject_type = self.resolve_type(&subject_type);
                let mut condition: Option<IntValue<'ctx>> = None;
                let mut subject = subject;
                if let Type::Optional(inner) = transparent_codegen_type(&resolved_subject_type) {
                    let inner = inner.as_ref().clone();
                    let (present, payload) = self.emit_optional_payload(subject, &inner)?;
                    condition = Some(present);
                    subject = payload;
                    resolved_subject_type = self.resolve_type(&inner);
                }
                let (subject_struct, struct_fields): (_, Vec<(String, Type)>) =
                    match transparent_codegen_type(&resolved_subject_type) {
                        Type::Union(variants) => {
                            let variant = self.pattern_variant(variants, fields)?;
                            let union_value = subject.into_struct_value();
                            let tag = self
                                .builder
                                .build_extract_value(union_value, 0, "match.union.tag")
                                .map_err(|error| error.to_string())?
                                .into_int_value();
                            let expected_tag = self.context.i8_type().const_int(
                                Self::union_variant_index(variants, variant) as u64,
                                false,
                            );
                            let is_member = self
                                .builder
                                .build_int_compare(
                                    IntPredicate::EQ,
                                    tag,
                                    expected_tag,
                                    "match.union.tag.cmp",
                                )
                                .map_err(|error| error.to_string())?;
                            condition = Some(match condition {
                                Some(present) => self
                                    .builder
                                    .build_and(present, is_member, "match.union.present")
                                    .map_err(|error| error.to_string())?,
                                None => is_member,
                            });
                            let union_ty = self.union_llvm_type(variants);
                            let union_slot =
                                self.builder.build_alloca(union_ty, "match.union").unwrap();
                            self.builder.build_store(union_slot, subject).unwrap();
                            let payload = self.load_union_payload(
                                variants,
                                union_slot,
                                variant,
                                "match.union.payload",
                            )?;
                            let readable = self
                                .builder
                                .build_select(
                                    is_member,
                                    payload,
                                    payload.get_type().const_zero(),
                                    "match.union.readable",
                                )
                                .map_err(|error| error.to_string())?;
                            (readable.into_struct_value(), self.pattern_fields(variant)?)
                        }
                        subject_type => (
                            subject.into_struct_value(),
                            self.pattern_fields(subject_type)?,
                        ),
                    };

                for field in fields {
                    if let Some(lit) = &field.literal {
                        let field_index = struct_fields
                            .iter()
                            .position(|(name, _)| name == &field.key)
                            .ok_or_else(|| {
                                format!(
                                    "error: field `{}` not found in match subject type",
                                    field.key
                                )
                            })?;
                        let field_ty = &struct_fields[field_index].1;
                        let field_val = self
                            .builder
                            .build_extract_value(subject_struct, field_index as u32, &field.key)
                            .unwrap();
                        let eq = self.emit_literal_match(
                            field_val,
                            field_ty,
                            lit,
                            &format!("match.field.{}", field.key),
                        )?;
                        condition = Some(match condition {
                            Some(prev) => self
                                .builder
                                .build_and(prev, eq, &format!("match.field.and.{}", field.key))
                                .unwrap(),
                            None => eq,
                        });
                    }
                }

                for field in fields {
                    if let Some(binding) = &field.binding {
                        let field_index = struct_fields
                            .iter()
                            .position(|(name, _)| name == &field.key)
                            .ok_or_else(|| {
                                format!(
                                    "error: field `{}` not found in match subject type",
                                    field.key
                                )
                            })?;
                        let field_ty = &struct_fields[field_index].1;
                        let field_val = self
                            .builder
                            .build_extract_value(subject_struct, field_index as u32, &field.key)
                            .unwrap();
                        let llvm_ty = self.llvm_type(field_ty);
                        let alloca = self.entry_alloca(llvm_ty, binding)?;
                        self.builder.build_store(alloca, field_val).unwrap();
                        self.store_var(binding, alloca, field_ty.clone());
                    }
                }

                Ok(condition.unwrap_or_else(|| self.context.bool_type().const_all_ones()))
            }
            _ => unreachable!("internal: not an object pattern"),
        }
    }

    /// The one member of a union that the pattern can describe.
    fn pattern_variant<'a>(
        &self,
        variants: &'a [Type],
        pattern: &[ObjectMatchField],
    ) -> Result<&'a Type, String> {
        let describes = |variant: &Type| {
            let Ok(fields) = self.pattern_fields(variant) else {
                return false;
            };
            pattern.iter().all(|wanted| {
                fields
                    .iter()
                    .find(|(name, _)| name == &wanted.key)
                    .is_some_and(|(_, ty)| {
                        wanted.literal.as_ref().is_none_or(
                            |literal| match transparent_codegen_type(ty) {
                                Type::Lit(expected) => {
                                    Self::literal_expr_matches(expected, literal)
                                }
                                _ => true,
                            },
                        )
                    })
            })
        };
        variants
            .iter()
            .find(|variant| describes(variant))
            .ok_or_else(|| {
                "internal: no member of the union has the fields of the pattern".to_string()
            })
    }

    fn pattern_fields(&self, ty: &Type) -> Result<Vec<(String, Type)>, String> {
        let resolved = self.resolve_type(ty);
        let fields = match transparent_codegen_type(&resolved) {
            Type::Object(fields) => fields,
            Type::Named(name) => self
                .interfaces
                .get(name)
                .ok_or_else(|| format!("internal: unknown interface `{name}` in a pattern"))?,
            other => {
                return Err(format!(
                    "internal: an object pattern cannot match a `{other}`"
                ));
            }
        };
        Ok(fields
            .iter()
            .map(|field| (field.name.clone(), field_storage_type(field)))
            .collect())
    }
}
