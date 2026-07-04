//! Code generation for dynamic maps (`Record<string, T>`): literal
//! construction, indexed read/write and the `size`/`has`/`delete`/`keys`
//! operations. Values are stored as opaque byte blobs by the runtime; a read
//! returns the runtime's nullable pointer, which is exactly the `T?`
//! representation the rest of the backend expects.

use super::*;

impl<'ctx> Codegen<'ctx> {
    fn pointer_type(&self) -> inkwell::types::PointerType<'ctx> {
        self.context.ptr_type(inkwell::AddressSpace::default())
    }

    /// The byte size of the map's value type, passed to `rsts_map_new`.
    fn map_value_size(&self, value_ty: &Type) -> Result<IntValue<'ctx>, String> {
        self.llvm_type(value_ty)
            .size_of()
            .ok_or_else(|| format!("error: map value type `{value_ty}` has no native size"))
    }

    /// Emits a map literal `{ a: 1, ... }` as a fresh runtime map plus one
    /// insertion per entry, returning the map handle.
    pub(super) fn emit_map_literal(
        &mut self,
        values: &[(String, Expr)],
        value_ty: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer_type = self.pointer_type();
        let usize_type = self.usize_type();
        let value_size = self.map_value_size(value_ty)?;
        let new_fn = self.declare_libc_fn(
            "rsts_map_new",
            &[usize_type.into()],
            Some(pointer_type.into()),
        );
        let handle = self
            .builder
            .build_call(new_fn, &[value_size.into()], "map_new")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        for (key, value) in values {
            let key_ptr = self
                .builder
                .build_global_string_ptr(key, "map_key")
                .unwrap()
                .as_pointer_value();
            self.emit_map_store(handle, key_ptr, value, value_ty)?;
        }
        Ok(handle.into())
    }

    /// Inserts `m[key] = value`, evaluating `key` as a string expression.
    pub(super) fn emit_map_insert(
        &mut self,
        handle: PointerValue<'ctx>,
        key: &Expr,
        value: &Expr,
        value_ty: &Type,
    ) -> Result<(), String> {
        let key_ptr = self.emit_expr_as(key, &Type::Str)?.into_pointer_value();
        self.emit_map_store(handle, key_ptr, value, value_ty)
    }

    /// Stores a value under an already-evaluated key pointer, passing the value
    /// by reference (the runtime copies its bytes).
    fn emit_map_store(
        &mut self,
        handle: PointerValue<'ctx>,
        key_ptr: PointerValue<'ctx>,
        value: &Expr,
        value_ty: &Type,
    ) -> Result<(), String> {
        let pointer_type = self.pointer_type();
        let stored = self.emit_expr_as(value, value_ty)?;
        let slot = self
            .builder
            .build_alloca(self.llvm_type(value_ty), "map_value_slot")
            .unwrap();
        self.builder.build_store(slot, stored).unwrap();
        let insert_fn = self.declare_libc_fn(
            "rsts_map_insert",
            &[
                pointer_type.into(),
                pointer_type.into(),
                pointer_type.into(),
            ],
            None,
        );
        self.builder
            .build_call(
                insert_fn,
                &[handle.into(), key_ptr.into(), slot.into()],
                "map_insert",
            )
            .unwrap();
        Ok(())
    }

    /// Reads `m[key]`, returning the runtime's nullable pointer as a `T?` value.
    pub(super) fn emit_map_get(
        &mut self,
        object: &Expr,
        key: &Expr,
        _value_ty: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer_type = self.pointer_type();
        let handle = self.emit_expr(object)?.into_pointer_value();
        let key_ptr = self.emit_expr_as(key, &Type::Str)?.into_pointer_value();
        let get_fn = self.declare_libc_fn(
            "rsts_map_get",
            &[pointer_type.into(), pointer_type.into()],
            Some(pointer_type.into()),
        );
        let value = self
            .builder
            .build_call(get_fn, &[handle.into(), key_ptr.into()], "map_get")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap();
        Ok(value)
    }

    /// Emits `m.size` as the runtime entry count.
    pub(super) fn emit_map_size(&mut self, object: &Expr) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer_type = self.pointer_type();
        let usize_type = self.usize_type();
        let handle = self.emit_expr(object)?.into_pointer_value();
        let size_fn = self.declare_libc_fn(
            "rsts_map_size",
            &[pointer_type.into()],
            Some(usize_type.into()),
        );
        let size = self
            .builder
            .build_call(size_fn, &[handle.into()], "map_size")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap();
        Ok(size)
    }

    /// Emits `m.has(k)`, `m.delete(k)` and `m.keys()`.
    pub(super) fn emit_map_method(
        &mut self,
        object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer_type = self.pointer_type();
        let handle = self.emit_expr(object)?.into_pointer_value();
        match method {
            "has" | "delete" => {
                let key_ptr = self
                    .emit_expr_as(&args[0], &Type::Str)?
                    .into_pointer_value();
                let name = if method == "has" {
                    "rsts_map_has"
                } else {
                    "rsts_map_delete"
                };
                let function = self.declare_libc_fn(
                    name,
                    &[pointer_type.into(), pointer_type.into()],
                    Some(self.context.bool_type().into()),
                );
                let result = self
                    .builder
                    .build_call(function, &[handle.into(), key_ptr.into()], method)
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                Ok(result)
            }
            "keys" => {
                let array_type = self.llvm_type(&Type::Array(Box::new(Type::Str)));
                let output = self
                    .builder
                    .build_alloca(array_type, "map_keys_out")
                    .unwrap();
                let keys_fn = self.declare_libc_fn(
                    "rsts_map_keys",
                    &[pointer_type.into(), pointer_type.into()],
                    None,
                );
                self.builder
                    .build_call(keys_fn, &[handle.into(), output.into()], "map_keys")
                    .unwrap();
                let value = self
                    .builder
                    .build_load(array_type, output, "map_keys_value")
                    .unwrap();
                Ok(value)
            }
            other => Err(format!("error: unknown map method `{other}`")),
        }
    }
}
