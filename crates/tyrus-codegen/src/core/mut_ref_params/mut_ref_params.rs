//! Passes a `&mut T` parameter by address.
//!
//! A `&mut T` value is lowered as the referent itself, which is right for a
//! read but loses every write: a parameter received the caller's value by copy,
//! so `user.name = "b"` or `count += 1` changed the callee's copy and the caller
//! kept the old value. A function now receives the address of the caller's
//! storage for each `&mut T` parameter and binds the parameter to that address
//! instead of to a fresh slot, so reads and writes through the parameter reach
//! the caller's binding, field or element directly. The binding keeps its
//! `&mut T` type, so it is never released by the callee: the caller still owns
//! the value.

use super::*;

impl<'ctx> Codegen<'ctx> {
    pub(crate) fn is_mut_ref_parameter(&self, ty: &Type) -> bool {
        matches!(self.resolve_type(ty), Type::MutRef(_))
    }

    pub(crate) fn abi_parameter_type(&self, ty: &Type) -> BasicMetadataTypeEnum<'ctx> {
        if self.is_mut_ref_parameter(ty) {
            self.context
                .ptr_type(inkwell::AddressSpace::default())
                .into()
        } else {
            self.llvm_type(ty).into()
        }
    }

    /// Binds a named parameter and returns its value, as the validators read
    /// it: the incoming value itself, or for a `&mut T` the referent.
    pub(crate) fn bind_named_parameter(
        &mut self,
        name: &str,
        incoming: BasicValueEnum<'ctx>,
        ty: &Type,
    ) -> BasicValueEnum<'ctx> {
        let llvm_ty = self.llvm_type(ty);
        if self.is_mut_ref_parameter(ty) {
            let referent = incoming.into_pointer_value();
            self.store_var(name, referent, ty.clone());
            return self
                .builder
                .build_load(llvm_ty, referent, name)
                .expect("a `&mut` parameter points at a value of its referent type");
        }
        let alloca = self.builder.build_alloca(llvm_ty, name).unwrap();
        self.builder.build_store(alloca, incoming).unwrap();
        self.store_var(name, alloca, ty.clone());
        incoming
    }

    /// The callee may store fresh values into the borrowed place and releases
    /// what it replaces or removes, so from here on the root binding has to own
    /// all it holds and release it when its scope ends. A `string` and a
    /// `string[]` local track their ownership at run time instead of by a plan:
    /// one that still aliases another value gets a copy of its own, and its
    /// own tracking keeps releasing it.
    pub(crate) fn own_borrowed_root(&mut self, name: &str) -> Result<(), String> {
        let string_bit = self.mutable_string_ownership_slot(name);
        let array_mode = self.string_array_ownership_slot(name);
        if string_bit.is_none() && array_mode.is_none() {
            self.promote_owned_synchronous_binding(name);
            return Ok(());
        }
        let (slot, ty) = self
            .load_var(name)
            .ok_or_else(|| format!("internal: `{name}` not in codegen scope"))?;
        let function = self
            .builder
            .get_insert_block()
            .and_then(inkwell::basic_block::BasicBlock::get_parent)
            .ok_or("internal: `&mut` argument outside function")?;
        if let Some(mode_slot) = array_mode {
            return self.normalize_string_array_for_mutation(function, name, slot, mode_slot, &ty);
        }
        if let Some(bit_slot) = string_bit {
            self.emit_own_mutable_string(function, slot, bit_slot, &ty)?;
        }
        Ok(())
    }

    /// An assignment may leave a string or a `string[]` aliasing another value.
    /// One a closure of this frame also assigns takes a copy of its own.
    pub(crate) fn own_lent_assignment(&mut self, stmt: &Stmt) -> Result<(), String> {
        if let StmtKind::Assign { name, .. } = stmt.kind()
            && !self.current_block_terminated()
            && !self.is_reference_binding(name)
            && self
                .load_var(name)
                .is_some_and(|(slot, _)| self.lent_bindings.contains(&slot))
        {
            return self.own_borrowed_root(name);
        }
        Ok(())
    }

    fn emit_own_mutable_string(
        &mut self,
        function: FunctionValue<'ctx>,
        slot: PointerValue<'ctx>,
        bit_slot: PointerValue<'ctx>,
        ty: &Type,
    ) -> Result<(), String> {
        let bool_type = self.context.bool_type();
        let owned = self
            .builder
            .build_load(bool_type, bit_slot, "mut_ref.string.owned")
            .unwrap()
            .into_int_value();
        let copy = self
            .context
            .append_basic_block(function, "mut_ref.string.copy");
        let ready = self
            .context
            .append_basic_block(function, "mut_ref.string.ready");
        self.builder
            .build_conditional_branch(owned, ready, copy)
            .unwrap();
        self.builder.position_at_end(copy);
        let llvm_ty = self.llvm_type(ty);
        let value = self
            .builder
            .build_load(llvm_ty, slot, "mut_ref.string.value")
            .unwrap();
        self.emit_async_clone_value_into(slot, value, ty)?;
        self.builder
            .build_store(bit_slot, bool_type.const_int(1, false))
            .unwrap();
        self.builder.build_unconditional_branch(ready).unwrap();
        self.builder.position_at_end(ready);
        Ok(())
    }

    /// The address a `&mut T` argument passes: the storage of the borrowed
    /// place, or the referent a `&mut T` binding already points at.
    pub(crate) fn emit_mut_ref_argument(
        &mut self,
        argument: &Expr,
        parameter: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let address = match argument.kind() {
            ExprKind::Borrow { name, place, .. } => {
                let root = Expr::synthetic(ExprKind::Ident(name.clone()));
                let place = place.as_deref().unwrap_or(&root);
                let expected = self.resolve_type(parameter);
                if matches!(
                    transparent_codegen_type(&expected),
                    Type::Optional(_) | Type::Union(_)
                ) {
                    self.emit_place_ptr(place)?.0
                } else {
                    self.emit_present_place_ptr(place)?.0
                }
            }
            ExprKind::Ident(name) => {
                self.load_var(name)
                    .ok_or_else(|| format!("internal: `{name}` not in codegen scope"))?
                    .0
            }
            _ => {
                return Err(
                    "error: a `&mut` argument must borrow a variable, field or element, as in `&mut value`"
                        .to_string(),
                );
            }
        };
        if let ExprKind::Borrow { name, .. } = argument.kind() {
            self.own_borrowed_root(name)?;
        }
        Ok(address.into())
    }

    /// A local `&mut T` borrowing a place aliases that place, exactly as a
    /// parameter does, so a write through it reaches the borrowed value. A
    /// local kept in an async frame is left to the frame's own storage.
    pub(crate) fn binds_mut_ref_alias(&self, name: &str, ty: &Type, value: &Expr) -> bool {
        if !matches!(ty, Type::MutRef(_)) || self.async_frame_slot(name).is_some() {
            return false;
        }
        match value.kind() {
            ExprKind::Borrow { mutable, .. } => *mutable,
            ExprKind::Ident(source) => self
                .load_var(source)
                .is_some_and(|(_, ty)| matches!(ty, Type::MutRef(_))),
            _ => false,
        }
    }

    /// Replaces the whole value a `&mut T` binding points at. The value
    /// belongs to the borrowed place, not to this binding, so the replacement
    /// is cloned into storage of its own (a literal may live on this frame's
    /// stack), the previous value is released in place and the clone stored.
    pub(crate) fn emit_write_through_mut_ref(
        &mut self,
        function: FunctionValue<'ctx>,
        referent: PointerValue<'ctx>,
        ty: &Type,
        value: &Expr,
    ) -> Result<(), String> {
        let ty = self.resolve_type(ty);
        if !self.async_owned_value_supported(&ty) {
            return Err(format!(
                "error: assignment through a `&mut {ty}` reference requires supported clone and drop glue"
            ));
        }
        let llvm_ty = self.llvm_type(&ty);
        let replacement = self.emit_expr_as(value, &ty)?;
        let temporary = self
            .builder
            .build_alloca(llvm_ty, "mut_ref.replacement")
            .unwrap();
        self.builder
            .build_store(temporary, llvm_ty.const_zero())
            .unwrap();
        self.emit_async_clone_value_into(temporary, replacement, &ty)?;
        self.emit_async_cleanup_source_expression(replacement, &ty, value)?;
        self.emit_async_drop_value_in_place(function, referent, &ty)?;
        let replacement = self
            .builder
            .build_load(llvm_ty, temporary, "mut_ref.replacement.value")
            .unwrap();
        self.builder.build_store(referent, replacement).unwrap();
        self.discard_owned_native_result();
        Ok(())
    }

    pub(crate) fn is_reference_binding(&self, name: &str) -> bool {
        self.load_var(name)
            .is_some_and(|(_, ty)| matches!(ty, Type::Ref(_) | Type::MutRef(_)))
    }
}
