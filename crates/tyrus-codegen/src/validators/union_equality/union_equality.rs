//! Compares two values of one union type.

use super::*;

impl<'ctx> Codegen<'ctx> {
    /// Two values are equal when they hold the same variant and, for a variant
    /// that carries something, when what it carries is equal.
    pub(super) fn emit_union_structural_equality(
        &self,
        left: BasicValueEnum<'ctx>,
        right: BasicValueEnum<'ctx>,
        variants: &[Type],
    ) -> Result<IntValue<'ctx>, String> {
        let storage = self.union_llvm_type(variants);
        let left_slot = self.entry_alloca(storage, "union.eq.left")?;
        let right_slot = self.entry_alloca(storage, "union.eq.right")?;
        self.builder.build_store(left_slot, left).unwrap();
        self.builder.build_store(right_slot, right).unwrap();
        let tag = self.load_union_tag(variants, left_slot)?;
        let other_tag = self.load_union_tag(variants, right_slot)?;
        let same_variant = self
            .builder
            .build_int_compare(IntPredicate::EQ, tag, other_tag, "union.eq.variant")
            .unwrap();
        let carried = variants
            .iter()
            .enumerate()
            .filter(|(_, variant)| !matches!(variant, Type::Lit(_)))
            .collect::<Vec<_>>();
        if carried.is_empty() {
            return Ok(same_variant);
        }

        let start = self
            .builder
            .get_insert_block()
            .ok_or("internal: union equality outside a function")?;
        let function = start
            .get_parent()
            .ok_or("internal: union equality outside a function")?;
        let block = |name: &str| self.context.append_basic_block(function, name);
        let same = block("union.eq.same");
        let literal = block("union.eq.literal");
        let done = block("union.eq.done");
        self.builder
            .build_conditional_branch(same_variant, same, done)
            .unwrap();

        let bool_type = self.context.bool_type();
        let mut results = vec![(bool_type.const_zero(), start)];
        let mut cases = Vec::new();
        for (index, variant) in carried {
            let case = block("union.eq.payload");
            cases.push((self.context.i8_type().const_int(index as u64, false), case));
            self.builder.position_at_end(case);
            let ours = self.load_union_payload(variants, left_slot, variant, "union.eq.ours")?;
            let theirs =
                self.load_union_payload(variants, right_slot, variant, "union.eq.theirs")?;
            let equal = self.emit_structural_equality(ours, theirs, variant)?;
            results.push((equal, self.builder.get_insert_block().unwrap()));
            self.builder.build_unconditional_branch(done).unwrap();
        }
        self.builder.position_at_end(literal);
        self.builder.build_unconditional_branch(done).unwrap();
        results.push((bool_type.const_all_ones(), literal));
        self.builder.position_at_end(same);
        self.builder.build_switch(tag, literal, &cases).unwrap();

        self.builder.position_at_end(done);
        let result = self.builder.build_phi(bool_type, "union.eq").unwrap();
        for (value, from) in &results {
            result.add_incoming(&[(value, *from)]);
        }
        Ok(result.as_basic_value().into_int_value())
    }
}
