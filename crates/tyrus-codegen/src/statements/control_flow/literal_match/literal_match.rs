use super::*;

impl<'ctx> Codegen<'ctx> {
    /// Whether a value of type `ty` is the literal a pattern or a `case` names.
    pub(crate) fn emit_literal_match(
        &mut self,
        value: BasicValueEnum<'ctx>,
        ty: &Type,
        literal: &Expr,
        name: &str,
    ) -> Result<IntValue<'ctx>, String> {
        let resolved = self.resolve_type(ty);
        match transparent_codegen_type(&resolved) {
            Type::Lit(expected) => {
                let underlying = self.lit_underlying_type(expected);
                self.emit_literal_match(value, &underlying, literal, name)
            }
            Type::Optional(inner) => {
                if matches!(literal.kind(), ExprKind::Null | ExprKind::None) {
                    return self
                        .builder
                        .build_is_null(value.into_pointer_value(), &format!("{name}.absent"))
                        .map_err(|error| error.to_string());
                }
                let (present, payload) = self.emit_optional_payload(value, inner)?;
                let equal = self.emit_literal_match(payload, inner, literal, name)?;
                self.builder
                    .build_and(present, equal, &format!("{name}.matches"))
                    .map_err(|error| error.to_string())
            }
            Type::Union(variants) => self.emit_union_literal_match(value, variants, literal, name),
            ty @ Type::Decimal => {
                let literal = self.emit_expr_as(literal, ty)?;
                self.emit_structural_equality(value, literal, ty)
            }
            ty => {
                let literal = if matches!(ty, Type::Str | Type::Char | Type::Bool)
                    || is_integer_type(ty)
                    || is_float_type(ty)
                {
                    self.emit_expr_as(literal, ty)?
                } else {
                    self.emit_expr(literal)?
                };
                if self.is_string_value(value) && self.is_string_value(literal) {
                    return Ok(self
                        .emit_string_equality(
                            value.into_struct_value(),
                            literal.into_struct_value(),
                            true,
                        )?
                        .into_int_value());
                }
                Ok(self
                    .emit_comparison(
                        value,
                        literal,
                        IntPredicate::EQ,
                        inkwell::FloatPredicate::OEQ,
                        name,
                    )?
                    .into_int_value())
            }
        }
    }

    /// Whether an optional holds a value, and that value. An absent one reads
    /// as zeros, so that a pattern can look at it without a branch.
    pub(super) fn emit_optional_payload(
        &self,
        value: BasicValueEnum<'ctx>,
        inner: &Type,
    ) -> Result<(IntValue<'ctx>, BasicValueEnum<'ctx>), String> {
        let payload_type = self.llvm_type(inner);
        let pointer = value.into_pointer_value();
        let present = self
            .builder
            .build_is_not_null(pointer, "match.present")
            .map_err(|error| error.to_string())?;
        let blank = self.entry_alloca(payload_type, "match.blank")?;
        self.builder
            .build_store(blank, payload_type.const_zero())
            .map_err(|error| error.to_string())?;
        let readable = self
            .builder
            .build_select(present, pointer, blank, "match.readable")
            .map_err(|error| error.to_string())?
            .into_pointer_value();
        let payload = self
            .builder
            .build_load(payload_type, readable, "match.payload")
            .map_err(|error| error.to_string())?;
        Ok((present, payload))
    }

    fn emit_union_literal_match(
        &mut self,
        value: BasicValueEnum<'ctx>,
        variants: &[Type],
        literal: &Expr,
        name: &str,
    ) -> Result<IntValue<'ctx>, String> {
        let union = value.into_struct_value();
        let tag = self
            .builder
            .build_extract_value(union, 0, &format!("{name}.tag"))
            .map_err(|error| error.to_string())?
            .into_int_value();
        let exact = variants.iter().position(
            |variant| matches!(variant, Type::Lit(expected) if Self::literal_expr_matches(expected, literal)),
        );
        let index = exact
            .or_else(|| {
                variants
                    .iter()
                    .position(|variant| self.literal_can_be(variant, literal))
            })
            .ok_or_else(|| {
                format!(
                    "internal: `{:?}` is not a member of the union being matched",
                    literal.kind()
                )
            })?;
        let is_member = self
            .builder
            .build_int_compare(
                IntPredicate::EQ,
                tag,
                self.context.i8_type().const_int(index as u64, false),
                &format!("{name}.member"),
            )
            .map_err(|error| error.to_string())?;
        if exact.is_some() {
            return Ok(is_member);
        }
        let member = &variants[index];
        let slot = self.entry_alloca(self.union_llvm_type(variants), &format!("{name}.union"))?;
        self.builder
            .build_store(slot, union)
            .map_err(|error| error.to_string())?;
        let payload =
            self.load_union_payload(variants, slot, member, &format!("{name}.payload"))?;
        let blank = payload.get_type().const_zero();
        let readable = self
            .builder
            .build_select(is_member, payload, blank, &format!("{name}.readable"))
            .map_err(|error| error.to_string())?;
        let equal = self.emit_literal_match(readable, member, literal, name)?;
        self.builder
            .build_and(is_member, equal, &format!("{name}.matches"))
            .map_err(|error| error.to_string())
    }

    fn literal_can_be(&self, ty: &Type, literal: &Expr) -> bool {
        let resolved = self.resolve_type(ty);
        let ty = transparent_codegen_type(&resolved);
        let literal = match literal.kind() {
            ExprKind::Neg(inner) => inner,
            _ => literal,
        };
        match literal.kind() {
            ExprKind::StrLit(_) => matches!(ty, Type::Str),
            ExprKind::BoolLit(_) => matches!(ty, Type::Bool),
            ExprKind::IntLit(_) | ExprKind::UIntLit(_) => is_integer_type(ty),
            ExprKind::FloatLit(_) => is_float_type(ty) || matches!(ty, Type::Decimal),
            _ => false,
        }
    }
}
