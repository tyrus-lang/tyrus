//! Canonical LLVM representation of a Tyrus string during the ABI migration.
//!
//! The language value is `{ ptr, i64 }`: the pointer addresses UTF-8 bytes;
//! the `i64` packs byte length plus ownership in its low half and character
//! length in its high half. This is bit-compatible with the 16-byte runtime
//! representation and conforms to the two-register ABI classification.

use super::*;

impl<'ctx> Codegen<'ctx> {
    pub(super) fn string_type(&self) -> StructType<'ctx> {
        self.context.struct_type(
            &[
                self.context
                    .ptr_type(inkwell::AddressSpace::default())
                    .into(),
                self.context.i64_type().into(),
            ],
            false,
        )
    }

    pub(super) fn build_string(
        &self,
        data: PointerValue<'ctx>,
        packed_lengths: IntValue<'ctx>,
    ) -> StructValue<'ctx> {
        self.string_type()
            .const_named_struct(&[data.into(), packed_lengths.into()])
    }

    pub(super) fn const_string(&self, value: &str, name: &str) -> StructValue<'ctx> {
        let bytes = self.context.const_string(value.as_bytes(), false);
        let global = self.module.add_global(bytes.get_type(), None, name);
        global.set_initializer(&bytes);
        global.set_constant(true);
        global.set_unnamed_addr(true);
        global.set_linkage(inkwell::module::Linkage::Private);
        let packed =
            tyrus_string::pack_lengths(value.len() as u32, value.chars().count() as u32, false);
        self.build_string(
            global.as_pointer_value(),
            self.context.i64_type().const_int(packed, false),
        )
    }

    pub(super) fn string_data_ptr(&self, value: StructValue<'ctx>) -> PointerValue<'ctx> {
        self.builder
            .build_extract_value(value, 0, "string.data")
            .unwrap()
            .into_pointer_value()
    }

    pub(super) fn string_packed_lengths(&self, value: StructValue<'ctx>) -> IntValue<'ctx> {
        self.builder
            .build_extract_value(value, 1, "string.lengths")
            .unwrap()
            .into_int_value()
    }

    pub(super) fn string_byte_len(&self, value: StructValue<'ctx>) -> IntValue<'ctx> {
        self.builder
            .build_int_truncate(
                self.string_packed_lengths(value),
                self.context.i32_type(),
                "string.bytes",
            )
            .unwrap()
    }

    pub(super) fn string_char_len(&self, value: StructValue<'ctx>) -> IntValue<'ctx> {
        let shifted = self
            .builder
            .build_right_shift(
                self.string_packed_lengths(value),
                self.context.i64_type().const_int(32, false),
                false,
                "string.chars.shifted",
            )
            .unwrap();
        self.builder
            .build_int_truncate(shifted, self.context.i32_type(), "string.chars")
            .unwrap()
    }

    pub(super) fn string_is_owned(&self, value: StructValue<'ctx>) -> IntValue<'ctx> {
        let ownership = self
            .builder
            .build_and(
                self.string_byte_len(value),
                self.context.i32_type().const_int(1_u64 << 31, false),
                "string.ownership",
            )
            .unwrap();
        self.builder
            .build_int_compare(
                IntPredicate::NE,
                ownership,
                self.context.i32_type().const_zero(),
                "string.is_owned",
            )
            .unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_uses_a_non_terminated_byte_buffer_and_packed_lengths() {
        let context = Context::create();
        let codegen = Codegen::new(&context, "string_repr_test", false);
        let function =
            codegen
                .module
                .add_function("main", context.i64_type().fn_type(&[], false), None);
        let entry = context.append_basic_block(function, "entry");
        codegen.builder.position_at_end(entry);
        let literal = codegen.const_string("hé", "string.literal");
        let _ = codegen.string_data_ptr(literal);
        let _ = codegen.string_byte_len(literal);
        let _ = codegen.string_char_len(literal);
        let _ = codegen.string_is_owned(literal);
        codegen
            .builder
            .build_return(Some(&codegen.string_packed_lengths(literal)))
            .unwrap();

        let ir = codegen.module.print_to_string().to_string();
        assert!(
            ir.contains("private unnamed_addr constant [3 x i8]"),
            "{ir}"
        );
        assert!(ir.contains("ret i64 8589934595"), "{ir}");
        assert!(!ir.contains("[4 x i8]"), "{ir}");
    }
}
