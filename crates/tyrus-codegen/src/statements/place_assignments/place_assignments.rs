//! Assignments to a place inside a value: `a.b = v`, `a.b[i] = v`, `xs[i] += v`.

use super::*;

/// The name the place being written answers to while its new value is made, so
/// `xs[next()] += 1` reads and writes the same element.
const ASSIGNED_PLACE: &str = "__tyrus_assigned_place";
const SETTLED_INDEX: &str = "__tyrus_settled_index";

/// Whether making `value` runs code that could move what a place points at,
/// such as a function that pushes to the array being written.
pub(super) fn may_change_storage(value: &Expr) -> bool {
    if matches!(
        value.kind(),
        ExprKind::FnCall { .. } | ExprKind::MethodCall { .. } | ExprKind::CallValue { .. }
    ) {
        return true;
    }
    let mut found = false;
    tyrus_core::ctfe::visit_expr_children(value, &mut |child| {
        found = found || may_change_storage(child);
    });
    found
}

impl<'ctx> Codegen<'ctx> {
    /// Writes `value` to `object.field`, or to `object` itself when it is the
    /// place.
    pub(super) fn emit_place_assignment(
        &mut self,
        object: &Expr,
        field: Option<&str>,
        op: &AssignOp,
        value: &Expr,
        function: FunctionValue<'ctx>,
    ) -> Result<(), String> {
        let place = match field {
            Some(field) => Expr::synthetic(ExprKind::FieldAccess {
                object: Box::new(object.clone()),
                field: field.to_string(),
            }),
            None => object.clone(),
        };
        if let ExprKind::IndexAccess {
            object: owner,
            index,
        } = place.kind()
            && let Some(Type::Map(key, held)) = self
                .referent_type_hint(owner)
                .map(|ty| transparent_codegen_type(&self.resolve_type(&ty)).clone())
        {
            let handle = self.emit_expr(owner)?.into_pointer_value();
            return self.emit_map_insert(handle, index, &key, value, &held);
        }
        self.own_the_strings_of_a_written_array(&place, function)?;
        let place = self.settle_indexes(&place)?;
        let (mut slot, ty) = self.emit_place_ptr(&place)?;
        let combined;
        let value = if matches!(op, AssignOp::Assign) {
            value
        } else {
            let operator = combining_operator(op)
                .ok_or_else(|| format!("internal: `{op:?}` does not combine two values"))?;
            self.store_var(ASSIGNED_PLACE, slot, ty.clone());
            combined = Expr::synthetic(ExprKind::BinOp {
                op: operator,
                left: Box::new(Expr::synthetic(ExprKind::Ident(ASSIGNED_PLACE.to_string()))),
                right: Box::new(value.clone()),
            });
            &combined
        };
        let moves = may_change_storage(value);
        let stored = self.emit_expr_as(value, &ty)?;
        if transparent_codegen_type(&ty).is_plain_data() {
            if moves {
                slot = self.emit_place_ptr(&place)?.0;
            }
            self.check_assigned_field(object, field, stored)?;
            self.builder.build_store(slot, stored).unwrap();
            return Ok(());
        }
        if !self.async_owned_value_supported(&ty) {
            return Err(format!(
                "error: a value of type `{ty}` cannot be replaced in place"
            ));
        }
        let storage = self.llvm_type(&ty);
        let temporary = self.entry_alloca(storage, "owned.place.replacement")?;
        self.builder
            .build_store(temporary, storage.const_zero())
            .unwrap();
        self.emit_async_clone_value_into(temporary, stored, &ty)?;
        self.emit_async_cleanup_source_expression(stored, &ty, value)?;
        if moves {
            slot = self.emit_place_ptr(&place)?.0;
        }
        self.emit_async_drop_value_in_place(function, slot, &ty)?;
        let replacement = self
            .builder
            .build_load(storage, temporary, "owned.place.replacement.value")
            .unwrap();
        self.check_assigned_field(object, field, replacement)?;
        self.builder.build_store(slot, replacement).unwrap();
        if let Some(root) = tyrus_core::ast::place_root_ident(object) {
            self.promote_owned_synchronous_binding(root);
        }
        Ok(())
    }

    fn check_assigned_field(
        &mut self,
        object: &Expr,
        field: Option<&str>,
        stored: BasicValueEnum<'ctx>,
    ) -> Result<(), String> {
        match field {
            Some(field) => self.emit_assigned_field_validator_checks(object, field, stored),
            None => Ok(()),
        }
    }

    /// Evaluates once, and before the new value, every index the place is
    /// reached through.
    fn settle_indexes(&mut self, place: &Expr) -> Result<Expr, String> {
        let kind = match place.kind() {
            ExprKind::FieldAccess { object, field } => ExprKind::FieldAccess {
                object: Box::new(self.settle_indexes(object)?),
                field: field.clone(),
            },
            ExprKind::IndexAccess { object, index } => {
                let object = Box::new(self.settle_indexes(object)?);
                let index = if matches!(index.kind(), ExprKind::IntLit(_) | ExprKind::StrLit(_)) {
                    index.clone()
                } else {
                    let value = self.emit_expr_as(index, &Type::Usize)?;
                    let slot = self.entry_alloca(self.llvm_type(&Type::Usize), "settled.index")?;
                    self.builder.build_store(slot, value).unwrap();
                    let name = format!("{SETTLED_INDEX}_{}", index.span.start);
                    self.store_var(&name, slot, Type::Usize);
                    Box::new(ExprKind::Ident(name).spanned(index.span))
                };
                ExprKind::IndexAccess { object, index }
            }
            _ => return Ok(place.clone()),
        };
        Ok(kind.spanned(place.span))
    }

    /// The strings of a local array may still be literals nobody allocated.
    /// Writing one of them needs the array to own them all.
    fn own_the_strings_of_a_written_array(
        &mut self,
        place: &Expr,
        function: FunctionValue<'ctx>,
    ) -> Result<(), String> {
        let ExprKind::IndexAccess { object, .. } = place.kind() else {
            return Ok(());
        };
        let ExprKind::Ident(name) = object.kind() else {
            return Ok(());
        };
        if let Some(ownership) = self.async_frame_string_array_ownership(name)
            && let Some((slot, ty)) = self.async_frame_slot(name)
        {
            self.normalize_async_string_array_for_mutation(function, name, slot, ownership, &ty)?;
        }
        if let Some((slot, ty)) = self.load_var(name)
            && let Some(mode) = self.string_array_ownership_slot(name)
        {
            self.normalize_string_array_for_mutation(function, name, slot, mode, &ty)?;
        }
        Ok(())
    }
}

fn combining_operator(op: &AssignOp) -> Option<BinOp> {
    match op {
        AssignOp::AndAssign => Some(BinOp::And),
        AssignOp::OrAssign => Some(BinOp::Or),
        AssignOp::NullCoalesceAssign => Some(BinOp::NullCoalesce),
        _ => assign_op_binop(op),
    }
}
