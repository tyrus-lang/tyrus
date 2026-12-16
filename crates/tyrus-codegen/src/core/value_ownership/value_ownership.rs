//! When a binding aliases a value, moves it or takes a copy.
//!
//! A read of a place (`rows[0]`, `box.name`, another binding) yields the bits of
//! a value somebody else releases. Keeping those bits is free and right while
//! the owner keeps the value, which `tyrus_core::borrowed_bindings` decides by
//! looking at what runs during the life of the binding. Otherwise the binding
//! moves the value out of its owner, when the owner is a local that gives it up
//! for good, or clones it. Async functions are not concerned: their frame slots
//! always own what they hold.

use super::*;
use tyrus_core::borrowed_bindings::IterationChange;

impl<'ctx> Codegen<'ctx> {
    /// Returns the value the declaration at `span` stores, and whether the
    /// binding owns it apart from the one it was read from.
    pub(crate) fn own_declared_value(
        &mut self,
        span: Span,
        name: &str,
        value: &Expr,
        val: BasicValueEnum<'ctx>,
        ty: &Type,
    ) -> Result<(BasicValueEnum<'ctx>, bool), String> {
        if !self.may_own_synchronous_value(name, ty) {
            return Ok((val, false));
        }
        let source_changes = self.borrowed_bindings.source_changes(span);
        let binding_changes = self.borrowed_bindings.binding_changes(span);
        let string = matches!(transparent_codegen_type(ty), Type::Str);
        if binding_changes && !source_changes && is_fresh_literal(value) {
            return self.own_changing_literal(val, ty);
        }
        if let ExprKind::Ident(source) = value.kind()
            && self.binding_has_ownership(source)
            && self.binding_has_type(source, ty)
        {
            // Sharing a string costs a counter, so the source keeps its own
            // reference whatever happens to it. Anything else is moved by
            // `transfer_owned_binding`, unless the source is a module variable,
            // which the next call reads again.
            if !string && self.is_local_slot(source) {
                return Ok((val, false));
            }
        } else if !source_changes && !binding_changes {
            return Ok((val, false));
        }
        if !string
            && !matches!(transparent_codegen_type(ty), Type::Array(element)
                if matches!(transparent_codegen_type(element), Type::Str))
            && !self.has_pending_plan(val)
            && self.has_nested_owned_native_results(val, ty)
        {
            return Ok((val, false));
        }
        self.own_value(value, val, ty)
    }

    /// Returns the value an assignment to `name` stores. An assigned binding
    /// always owns its value: it outlives the block the value came from, and a
    /// later assignment releases what it holds.
    pub(crate) fn own_assigned_value(
        &mut self,
        name: &str,
        value: &Expr,
        val: BasicValueEnum<'ctx>,
        ty: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if !self.may_own_synchronous_value(name, ty) {
            return Ok(val);
        }
        if !self.has_pending_plan(val) {
            if let ExprKind::Ident(source) = value.kind()
                && source != name
                && self.take_value_of_local(source, ty)?
            {
                self.record_owned_native_result(val, ty.clone());
                return Ok(val);
            }
            // The parts of a literal may be temporaries of this statement, which
            // ends by releasing them.
            let holds_temporaries = self.has_nested_owned_native_results(val, ty);
            if !holds_temporaries && is_fresh_literal(value) {
                return Ok(self.own_changing_literal(val, ty)?.0);
            }
            if !holds_temporaries && !reads_a_place(value) {
                return Ok(val);
            }
        }
        Ok(self.own_value(value, val, ty)?.0)
    }

    /// The value a union binding stores. Building the union copied the bits of
    /// its payload, which belongs to a temporary or to a place, so anything but
    /// a whole union nobody else holds is cloned.
    pub(crate) fn own_assigned_union(
        &mut self,
        name: &str,
        slot: PointerValue<'ctx>,
        val: BasicValueEnum<'ctx>,
        ty: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if !self.may_own_synchronous_value(name, ty) {
            return Ok(val);
        }
        let owned = if matches!(self.pending_plan(val), Some(ReleasePlan::Deep)) {
            val
        } else {
            let owned = self.clone_value(val, ty)?;
            self.record_owned_native_result(owned, ty.clone());
            owned
        };
        self.prepare_owned_native_assignment(name, slot, ty, owned);
        Ok(owned)
    }

    /// A literal that starts a binding assigned again later. The plan a binding
    /// has when it is declared is the one its first assignment releases under,
    /// on every turn of a loop, so it has to cover values that are not literals.
    fn own_changing_literal(
        &mut self,
        val: BasicValueEnum<'ctx>,
        ty: &Type,
    ) -> Result<(BasicValueEnum<'ctx>, bool), String> {
        // These track their ownership at run time, or have a single plan.
        let tracked = match transparent_codegen_type(ty) {
            Type::Str => true,
            Type::Array(element) => {
                matches!(transparent_codegen_type(element), Type::Str)
                    || self.is_copy_for_async(element)
            }
            _ => false,
        };
        if tracked || self.array_literal_on_stack {
            return Ok((val, false));
        }
        match self.take_owned_native_result(val) {
            Some(ReleasePlan::Deep) => self.record_owned_native_result(val, ty.clone()),
            Some(plan) => {
                let owned = self.clone_value(val, ty)?;
                self.emit_owned_native_release(val, ty, &plan);
                self.record_owned_native_result(owned, ty.clone());
                return Ok((owned, true));
            }
            None if self.has_nested_owned_native_results(val, ty) => {}
            None => self.record_owned_native_result(val, ty.clone()),
        }
        Ok((val, false))
    }

    /// A `T?` declared without a value is assigned later, possibly in a loop,
    /// so each assignment has to find the plan that releases the previous one.
    pub(crate) fn own_unassigned_optional(&mut self, name: &str, ty: &Type) {
        if self.may_own_synchronous_value(name, ty) {
            self.mark_owned_synchronous_value(name);
        }
    }

    /// Clones `val` unless it is already a temporary nobody else releases, and
    /// leaves the result pending under a `Deep` plan.
    fn own_value(
        &mut self,
        value: &Expr,
        val: BasicValueEnum<'ctx>,
        ty: &Type,
    ) -> Result<(BasicValueEnum<'ctx>, bool), String> {
        if self
            .pending_conditionally_owned_results
            .iter()
            .any(|(pending, _, _)| pending.as_value_ref() == val.as_value_ref())
        {
            return Ok((val, true));
        }
        let plan = self.take_owned_native_result(val);
        let keeps_value = match &plan {
            Some(ReleasePlan::Deep) => true,
            Some(ReleasePlan::Buffer) => {
                matches!(transparent_codegen_type(ty), Type::Array(element)
                    if self.is_copy_for_async(element))
                    || is_static_string_array(value)
            }
            _ => false,
        };
        if keeps_value {
            self.record_owned_native_result_with(val, ty.clone(), plan.unwrap());
            return Ok((val, true));
        }
        if plan.is_none()
            && is_fresh_literal(value)
            && matches!(transparent_codegen_type(ty), Type::Array(element)
                if self.is_copy_for_async(element))
        {
            return Ok((val, true));
        }
        let owned = self.clone_value(val, ty)?;
        if let Some(plan) = plan {
            self.emit_owned_native_release(val, ty, &plan);
        }
        self.record_owned_native_result(owned, ty.clone());
        Ok((owned, true))
    }

    /// The receiver of `rows.find(...)?.push(...)`: the box holds a shallow copy
    /// of an element that still belongs to `rows`, and the method would free or
    /// move the buffer both of them name.
    pub(crate) fn own_mutated_receiver(
        &mut self,
        receiver: &Expr,
        val: BasicValueEnum<'ctx>,
        ty: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if !matches!(receiver.kind(), ExprKind::MethodCall { .. })
            || !self.async_owned_value_supported(ty)
            || !self.has_pending_plan(val)
        {
            return Ok(val);
        }
        Ok(self.own_value(receiver, val, ty)?.0)
    }

    /// Whether a returned `Map` or `Set` leaves as it is, because nothing else
    /// releases it: a fresh one, or a local that gives it up here. Copying every
    /// entry just to free the original would make building a map in a function
    /// cost twice.
    pub(crate) fn returns_whole_collection(
        &mut self,
        returned: &Expr,
        val: BasicValueEnum<'ctx>,
        ty: &Type,
    ) -> Result<bool, String> {
        if !matches!(
            transparent_codegen_type(&self.resolve_type(ty)),
            Type::Map(_, _) | Type::Set(_)
        ) {
            return Ok(false);
        }
        if matches!(self.pending_plan(val), Some(ReleasePlan::Deep)) {
            return Ok(self.forget_owned_native_result(val));
        }
        match returned.kind() {
            ExprKind::Ident(name) => self.take_value_of_local(name, ty),
            _ => Ok(false),
        }
    }

    /// The box a method called through `?.` returned, owned entirely. It was
    /// made in a branch, so whatever the call left pending since `pending` is
    /// settled here: after the branches meet those values are out of reach.
    pub(crate) fn own_method_box(
        &mut self,
        pending: usize,
        val: BasicValueEnum<'ctx>,
        ty: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let plan = self.take_owned_native_result(val);
        let supported = self.async_owned_value_supported(ty);
        let owned = match &plan {
            Some(ReleasePlan::Deep) => val,
            Some(_) if supported => self.clone_value(val, ty)?,
            _ => val,
        };
        if let Some(plan) = plan
            && owned.as_value_ref() != val.as_value_ref()
        {
            self.emit_owned_native_release(val, ty, &plan);
        }
        self.settle_method_temporaries(pending, owned);
        Ok(owned)
    }

    /// Releases the arguments a method called through `?.` left pending, in the
    /// branch that made them, and leaves `result` to the box that receives it.
    pub(crate) fn settle_method_temporaries(
        &mut self,
        pending: usize,
        result: BasicValueEnum<'ctx>,
    ) {
        self.forget_owned_native_result(result);
        let first = pending.min(self.pending_owned_native_results.len());
        for (value, ty, plan) in self.pending_owned_native_results.split_off(first) {
            self.emit_owned_native_release(value, &ty, &plan);
        }
    }

    /// What a `for...of` over an array that its own body changes iterates: the
    /// array itself, or a snapshot when the body may replace the buffer.
    pub(crate) fn own_iterated_array(
        &mut self,
        span: Span,
        val: BasicValueEnum<'ctx>,
        ty: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if self.borrowed_bindings.iteration_change(span) != Some(IterationChange::Buffer)
            || !self.async_results.is_empty()
            || self.has_pending_plan(val)
            || !self.async_owned_value_supported(ty)
        {
            return Ok(val);
        }
        let snapshot = self.clone_value(val, ty)?;
        self.record_owned_native_result(snapshot, ty.clone());
        Ok(snapshot)
    }

    /// Whether each turn of the loop at `span` copies its element, because the
    /// body replaces elements of the array being iterated.
    pub(crate) fn iteration_owns_element(&self, span: Span, element: &Type) -> bool {
        self.borrowed_bindings.iteration_change(span) == Some(IterationChange::Elements)
            && self.async_results.is_empty()
            && !self.is_copy_for_async(element)
            && self.async_owned_value_supported(element)
    }

    /// Hands what `source` owns to `name`, which was just initialized with it.
    pub(crate) fn transfer_owned_binding(
        &mut self,
        source: &str,
        name: &str,
    ) -> Result<(), String> {
        if !self.async_results.is_empty() {
            return Ok(());
        }
        let Some(scope_index) = self.scope_of(source) else {
            return Ok(());
        };
        let current = self.vars.len() - 1;
        let (slot, ty) = self.vars[scope_index][source].clone();
        // The block that takes the value may not run. The outer binding then
        // still has to release it, so it keeps its plan and gives up the value
        // at run time instead.
        let conditional = scope_index != current
            && self.async_owned_value_supported(&ty)
            && self.is_local_slot(source);
        if conditional {
            if let Some(plan) = self.owned_native_vars[scope_index].get(source).cloned() {
                self.owned_native_vars[current].insert(name.to_string(), plan);
            }
            if let Some(mode_slot) = self.string_array_ownership[scope_index]
                .get(source)
                .copied()
            {
                let mode_type = self.context.i8_type();
                let mode = self
                    .builder
                    .build_load(mode_type, mode_slot, "moved.array.mode")
                    .map_err(|error| error.to_string())?;
                let moved = self.entry_alloca(mode_type, &format!("{name}.array.mode"))?;
                self.builder.build_store(moved, mode).unwrap();
                self.builder
                    .build_store(mode_slot, mode_type.const_zero())
                    .unwrap();
                self.string_array_ownership[current].insert(name.to_string(), moved);
            }
            if let Some(bit) = self.conditionally_owned_vars[scope_index]
                .get(source)
                .copied()
            {
                self.conditionally_owned_vars[current].insert(name.to_string(), bit);
            }
            self.builder
                .build_store(slot, self.llvm_type(&ty).const_zero())
                .unwrap();
            return Ok(());
        }
        if let Some(plan) = self.owned_native_vars[scope_index].remove(source) {
            self.owned_native_vars[current].insert(name.to_string(), plan);
        }
        if let Some(mode_slot) = self.string_array_ownership[scope_index].remove(source) {
            self.string_array_ownership[current].insert(name.to_string(), mode_slot);
        }
        if let Some(bit_slot) = self.mutable_string_ownership[scope_index].remove(source) {
            self.mutable_string_ownership[current].insert(name.to_string(), bit_slot);
        }
        if let Some(bit) = self.conditionally_owned_vars[scope_index].remove(source) {
            self.conditionally_owned_vars[current].insert(name.to_string(), bit);
        }
        Ok(())
    }

    /// Empties the local `source` so that the value just read from it has no
    /// other owner. Only a value the local owns entirely can leave like this.
    fn take_value_of_local(&mut self, source: &str, ty: &Type) -> Result<bool, String> {
        if matches!(transparent_codegen_type(ty), Type::Str) || !self.is_local_slot(source) {
            return Ok(false);
        }
        let Some((slot, source_ty)) = self.load_var(source) else {
            return Ok(false);
        };
        let movable = self.resolve_type(&source_ty) == self.resolve_type(ty)
            && matches!(self.owned_native_plan_for(source), Some(ReleasePlan::Deep))
            && self.string_array_ownership_slot(source).is_none();
        if movable {
            self.builder
                .build_store(slot, self.llvm_type(&source_ty).const_zero())
                .map_err(|error| error.to_string())?;
        }
        Ok(movable)
    }

    fn clone_value(
        &mut self,
        val: BasicValueEnum<'ctx>,
        ty: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let llvm_ty = self.llvm_type(ty);
        let slot = self.entry_alloca(llvm_ty, "owned.copy")?;
        self.emit_async_clone_value_into(slot, val, ty)?;
        self.builder
            .build_load(llvm_ty, slot, "owned.copy.value")
            .map_err(|error| error.to_string())
    }

    fn may_own_synchronous_value(&self, name: &str, ty: &Type) -> bool {
        self.async_results.is_empty()
            && !self.async_frame_owns_value(name)
            && !matches!(ty, Type::Ref(_) | Type::MutRef(_))
            && !self.is_copy_for_async(&self.resolve_type(ty))
            && self.async_owned_value_supported(ty)
    }

    fn pending_plan(&self, val: BasicValueEnum<'ctx>) -> Option<&ReleasePlan> {
        self.pending_owned_native_results
            .iter()
            .find(|(pending, _, _)| pending.as_value_ref() == val.as_value_ref())
            .map(|(_, _, plan)| plan)
    }

    fn has_pending_plan(&self, val: BasicValueEnum<'ctx>) -> bool {
        self.pending_plan(val).is_some()
    }

    /// `let name: string? = text` boxes what `text` names, so the two bindings
    /// hold different values and neither takes over the plan of the other.
    pub(crate) fn binding_has_type(&self, name: &str, ty: &Type) -> bool {
        self.load_var(name).is_some_and(|(_, source)| {
            transparent_codegen_type(&self.resolve_type(&source))
                == transparent_codegen_type(&self.resolve_type(ty))
        })
    }

    fn scope_of(&self, name: &str) -> Option<usize> {
        (0..self.vars.len())
            .rev()
            .find(|index| self.vars[*index].contains_key(name))
    }

    fn binding_has_ownership(&self, name: &str) -> bool {
        self.scope_of(name).is_some_and(|scope| {
            self.owned_native_vars[scope].contains_key(name)
                || self.string_array_ownership[scope].contains_key(name)
                || self.mutable_string_ownership[scope].contains_key(name)
                || self.conditionally_owned_vars[scope].contains_key(name)
        })
    }

    /// Whether the binding lives in this call. A module variable does not, and
    /// neither does what a reference names.
    fn is_local_slot(&self, name: &str) -> bool {
        !self.is_reference_binding(name)
            && self
                .load_var(name)
                .is_some_and(|(slot, _)| slot.as_instruction().is_some())
    }
}

fn is_fresh_literal(value: &Expr) -> bool {
    matches!(
        value.kind(),
        ExprKind::ArrayLit(_)
            | ExprKind::ArrayRepeat { .. }
            | ExprKind::ObjectLit(_)
            | ExprKind::NewMap { .. }
            | ExprKind::NewSet { .. }
            | ExprKind::StrLit(_)
            | ExprKind::Null
            | ExprKind::None
    )
}

fn is_static_string_array(value: &Expr) -> bool {
    matches!(value.kind(), ExprKind::ArrayLit(elements)
        if elements.iter().all(|element| matches!(element.kind(), ExprKind::StrLit(_))))
}

/// Whether the value of `value` may be one that a place keeps.
fn reads_a_place(value: &Expr) -> bool {
    match value.kind() {
        ExprKind::Ident(_)
        | ExprKind::IndexAccess { .. }
        | ExprKind::FieldAccess { .. }
        | ExprKind::OptionalFieldAccess { .. } => true,
        ExprKind::Unwrap(inner) | ExprKind::ConstAssert(inner) => reads_a_place(inner),
        ExprKind::TypeAssert { value, .. } => reads_a_place(value),
        ExprKind::Ternary {
            then_expr,
            else_expr,
            ..
        } => reads_a_place(then_expr) || reads_a_place(else_expr),
        _ => false,
    }
}
