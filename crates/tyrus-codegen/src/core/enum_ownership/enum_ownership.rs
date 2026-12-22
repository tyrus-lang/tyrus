//! Gives an enum with payload one owner, as an object has.
//!
//! The payload of a variant is kept as bytes right after the tag, packed, so
//! its fields are never read in place: they are moved to a slot of their own
//! type, where clone and drop glue find them aligned, and moved back.

use super::*;

impl<'ctx> Codegen<'ctx> {
    /// Whether a value of the enum `name` holds anything to release.
    pub(crate) fn enum_owns_payload(&self, name: &str) -> bool {
        self.enums.get(name).is_some_and(|info| {
            info.is_algebraic
                && info
                    .payload_types()
                    .iter()
                    .any(|ty| !self.is_copy_for_async(&self.resolve_type(ty)))
        })
    }

    /// The payload types of every variant of the enum `name`.
    pub(crate) fn enum_payload_types(&self, name: &str) -> Vec<Type> {
        self.enums
            .get(name)
            .map_or_else(Vec::new, tyrus_core::ast::ResolvedEnum::payload_types)
    }

    /// The value a variant keeps of one of its arguments: the argument itself
    /// when this statement made it, or a copy of what another place owns.
    pub(crate) fn own_enum_argument(
        &mut self,
        argument: &Expr,
        value: BasicValueEnum<'ctx>,
        ty: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let ty = self.resolve_type(ty);
        if self.boxes_argument(argument, &ty) {
            self.record_owned_native_result_with(value, ty.clone(), ReleasePlan::Value);
        }
        if self.is_copy_for_async(&ty) || !self.async_owned_value_supported(&ty) {
            return Ok(value);
        }
        let owned = self.own_tracked_value(value, &ty)?;
        if owned.as_value_ref() == value.as_value_ref() {
            self.forget_owned_native_result(value);
        }
        Ok(owned)
    }

    pub(crate) fn emit_enum_clone_into(
        &mut self,
        destination: PointerValue<'ctx>,
        value: BasicValueEnum<'ctx>,
        name: &str,
    ) -> Result<(), String> {
        self.builder.build_store(destination, value).unwrap();
        if !self.enum_owns_payload(name) {
            return Ok(());
        }
        self.for_each_owned_enum_field(destination, name, |codegen, _, field, ty| {
            let llvm_ty = codegen.llvm_type(ty);
            let source = codegen
                .builder
                .build_load(llvm_ty, field, "enum.clone.source")
                .unwrap();
            let copy = codegen.entry_alloca(llvm_ty, "enum.clone.copy")?;
            codegen
                .builder
                .build_store(copy, llvm_ty.const_zero())
                .unwrap();
            codegen.emit_async_clone_value_into(copy, source, ty)?;
            Ok(Some(copy))
        })
    }

    pub(crate) fn emit_enum_drop_in_place(
        &mut self,
        slot: PointerValue<'ctx>,
        name: &str,
    ) -> Result<(), String> {
        if !self.enum_owns_payload(name) {
            return Ok(());
        }
        self.for_each_owned_enum_field(slot, name, |codegen, function, field, ty| {
            codegen.emit_async_drop_value_in_place(function, field, ty)?;
            Ok(None)
        })
    }

    /// Runs `work` on an aligned copy of every field that has something to
    /// release, in the variant the enum at `slot` holds. A slot `work` gives
    /// back replaces the field.
    fn for_each_owned_enum_field(
        &mut self,
        slot: PointerValue<'ctx>,
        name: &str,
        mut work: impl FnMut(
            &mut Self,
            FunctionValue<'ctx>,
            PointerValue<'ctx>,
            &Type,
        ) -> Result<Option<PointerValue<'ctx>>, String>,
    ) -> Result<(), String> {
        let info = self
            .enums
            .get(name)
            .cloned()
            .ok_or_else(|| format!("internal: enum `{name}` is not declared"))?;
        let function = self
            .builder
            .get_insert_block()
            .and_then(inkwell::basic_block::BasicBlock::get_parent)
            .ok_or("internal: enum payload outside a function")?;
        let tag_type = self.context.i8_type();
        let tag = self
            .builder
            .build_load(tag_type, slot, "enum.tag")
            .unwrap()
            .into_int_value();
        let dispatch = self
            .builder
            .get_insert_block()
            .ok_or("internal: enum payload outside a block")?;
        let done = self.context.append_basic_block(function, "enum.owned.done");
        let mut cases = Vec::new();
        for (index, payload) in info.member_kinds.iter().enumerate() {
            let fields = payload.types();
            if fields
                .iter()
                .all(|ty| self.is_copy_for_async(&self.resolve_type(ty)))
            {
                continue;
            }
            let block = self
                .context
                .append_basic_block(function, "enum.owned.variant");
            cases.push((tag_type.const_int(index as u64, false), block));
            self.builder.position_at_end(block);
            let mut offset = 1;
            for field in fields {
                let size = self.type_layout(&field).0 as u64;
                let ty = self.resolve_type(&field);
                if !self.is_copy_for_async(&ty) {
                    let place = self.enum_payload_place(slot, offset);
                    let size = self.context.i64_type().const_int(size, false);
                    let aligned = self.entry_alloca(self.llvm_type(&ty), "enum.field")?;
                    self.builder
                        .build_memcpy(aligned, 1, place, 1, size)
                        .map_err(|error| error.to_string())?;
                    if let Some(replacement) = work(self, function, aligned, &ty)? {
                        self.builder
                            .build_memcpy(place, 1, replacement, 1, size)
                            .map_err(|error| error.to_string())?;
                    }
                }
                offset += self.type_layout(&field).0 as u64;
            }
            self.builder.build_unconditional_branch(done).unwrap();
        }
        self.builder.position_at_end(dispatch);
        self.builder.build_switch(tag, done, &cases).unwrap();
        self.builder.position_at_end(done);
        Ok(())
    }

    fn enum_payload_place(&self, slot: PointerValue<'ctx>, offset: u64) -> PointerValue<'ctx> {
        // SAFETY: the offset is inside the bytes the enum reserves for the
        // payload of its largest variant.
        unsafe {
            self.builder
                .build_gep(
                    self.context.i8_type(),
                    slot,
                    &[self.context.i64_type().const_int(offset, false)],
                    "enum.payload.field",
                )
                .unwrap()
        }
    }
}
