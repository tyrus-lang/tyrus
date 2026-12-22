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

/// What the function being emitted owns, set aside while the body of another
/// one is emitted from inside it.
pub(crate) struct SuspendedOwnership<'ctx> {
    owned_native_vars: Vec<HashMap<String, ReleasePlan>>,
    pending_owned_native_results: Vec<(BasicValueEnum<'ctx>, Type, ReleasePlan)>,
    conditionally_owned_vars: Vec<HashMap<String, PointerValue<'ctx>>>,
    pending_conditionally_owned_results: Vec<(BasicValueEnum<'ctx>, Type, IntValue<'ctx>)>,
    mutable_string_ownership: Vec<HashMap<String, PointerValue<'ctx>>>,
    string_array_ownership: Vec<HashMap<String, PointerValue<'ctx>>>,
}

impl<'ctx> Codegen<'ctx> {
    /// Starts the body of another function: nothing the current one owns can
    /// be released from there.
    pub(crate) fn suspend_ownership(&mut self) -> SuspendedOwnership<'ctx> {
        use std::mem::{replace, take};
        SuspendedOwnership {
            owned_native_vars: replace(&mut self.owned_native_vars, vec![HashMap::default()]),
            pending_owned_native_results: take(&mut self.pending_owned_native_results),
            conditionally_owned_vars: replace(
                &mut self.conditionally_owned_vars,
                vec![HashMap::default()],
            ),
            pending_conditionally_owned_results: take(
                &mut self.pending_conditionally_owned_results,
            ),
            mutable_string_ownership: replace(
                &mut self.mutable_string_ownership,
                vec![HashMap::default()],
            ),
            string_array_ownership: replace(
                &mut self.string_array_ownership,
                vec![HashMap::default()],
            ),
        }
    }

    pub(crate) fn resume_ownership(&mut self, suspended: SuspendedOwnership<'ctx>) {
        self.owned_native_vars = suspended.owned_native_vars;
        self.pending_owned_native_results = suspended.pending_owned_native_results;
        self.conditionally_owned_vars = suspended.conditionally_owned_vars;
        self.pending_conditionally_owned_results = suspended.pending_conditionally_owned_results;
        self.mutable_string_ownership = suspended.mutable_string_ownership;
        self.string_array_ownership = suspended.string_array_ownership;
    }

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
        // Its environment is either pending or, for a confined closure, on the
        // stack, where it must never be copied.
        if matches!(value.kind(), ExprKind::ArrowFn { .. }) {
            if binding_changes {
                return self.own_changing_literal(val, ty);
            }
            return Ok((val, false));
        }
        let shared = is_shared_value(ty);
        if binding_changes && !source_changes && is_fresh_literal(value) {
            return self.own_changing_literal(val, ty);
        }
        if let ExprKind::Ident(source) = value.kind()
            && self.binding_has_ownership(source)
            && self.binding_has_type(source, ty)
        {
            // Sharing a string or a closure costs a counter, so the source keeps
            // its own reference whatever happens to it. Anything else is moved by
            // `transfer_owned_binding`, unless the source is a module variable,
            // which the next call reads again.
            if !shared && self.is_local_slot(source) {
                return Ok((val, false));
            }
        } else if !source_changes && !binding_changes {
            return Ok((val, false));
        }
        if !shared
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

    /// A binding declared without a value is assigned later, perhaps on some
    /// paths only and perhaps in a loop. It starts as zeros, which own nothing,
    /// so an assignment and the end of the scope can both release what it holds
    /// without knowing which path ran.
    pub(crate) fn own_unassigned_value(
        &mut self,
        name: &str,
        slot: PointerValue<'ctx>,
        ty: &Type,
    ) -> Result<(), String> {
        if self.may_own_synchronous_value(name, ty) {
            let zero = self.llvm_type(ty).const_zero();
            self.builder
                .build_store(slot, zero)
                .map_err(|error| error.to_string())?;
            self.mark_owned_synchronous_value(name);
        }
        Ok(())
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

    /// Whether a returned `Map`, `Set` or closure leaves as it is, because
    /// nothing else releases it: a fresh one, or a local collection given up
    /// here. Copying every entry just to free the original would make building a
    /// map in a function cost twice.
    pub(crate) fn returns_without_copy(
        &mut self,
        returned: &Expr,
        val: BasicValueEnum<'ctx>,
        ty: &Type,
    ) -> Result<bool, String> {
        let resolved = self.resolve_type(ty);
        let closure = matches!(transparent_codegen_type(&resolved), Type::Function { .. });
        if !closure
            && !matches!(
                transparent_codegen_type(&resolved),
                Type::Map(_, _) | Type::Set(_)
            )
        {
            return Ok(false);
        }
        if matches!(self.pending_plan(val), Some(ReleasePlan::Deep)) {
            return Ok(self.forget_owned_native_result(val));
        }
        match returned.kind() {
            ExprKind::Ident(name) if !closure => self.take_value_of_local(name, ty),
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
        if let Some(flag) = self.conditionally_owned_vars[scope_index]
            .get(source)
            .copied()
        {
            let owned = self.take_ownership_flag(flag);
            self.set_ownership_flag(current, name, owned)?;
        }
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
        Ok(())
    }

    /// Empties the local `source` so that the value just read from it has no
    /// other owner. Only a value the local owns entirely can leave like this.
    fn take_value_of_local(&mut self, source: &str, ty: &Type) -> Result<bool, String> {
        if is_shared_value(ty) || !self.is_local_slot(source) {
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

    /// `val` when the statement already owns it whole, or a copy that is owned.
    pub(crate) fn own_tracked_value(
        &mut self,
        val: BasicValueEnum<'ctx>,
        ty: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if matches!(self.pending_plan(val), Some(ReleasePlan::Deep)) {
            return Ok(val);
        }
        self.clone_value(val, ty)
    }

    pub(crate) fn clone_value(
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

    /// Whether `Ok(value)` holds something other than `value` itself: the box
    /// of a `T?`, or the union it was placed in. That is made for the `Result`,
    /// also when `value` is a binding, so the `Result` owns it.
    pub(crate) fn rebuilds_result_payload(&self, value: &Expr, payload: &Type) -> bool {
        let payload = self.resolve_type(payload);
        matches!(
            transparent_codegen_type(&payload),
            Type::Optional(_) | Type::Union(_)
        ) && !payload.is_plain_data()
            && self.async_owned_value_supported(&payload)
            && self.expr_type_hint(value).is_none_or(|hint| {
                transparent_codegen_type(&self.resolve_type(&hint))
                    != transparent_codegen_type(&payload)
            })
    }

    /// What a promise made from `value` keeps: the value itself when this
    /// statement just made it, or a copy when it belongs to a place.
    pub(crate) fn own_promise_payload(
        &mut self,
        value: &Expr,
        val: BasicValueEnum<'ctx>,
        ty: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let ty = self.resolve_type(ty);
        if ty.is_plain_data() || !self.async_owned_value_supported(&ty) {
            self.forget_owned_native_result(val);
            return Ok(val);
        }
        // Where temporaries are not registered, the parts of a literal may still
        // belong to the places they were read from.
        let holds_places = is_fresh_literal(value) && !matches!(value.kind(), ExprKind::StrLit(_));
        let fresh = matches!(self.pending_plan(val), Some(ReleasePlan::Deep))
            || (self.leaves_temporaries_unregistered() && !reads_a_place(value) && !holds_places);
        if fresh {
            self.forget_owned_native_result(val);
            return Ok(val);
        }
        self.clone_value(val, &ty)
    }

    /// `value` in a box the runtime owns, with the function that releases both,
    /// for what several tasks reach: a channel, a `Mutex` or a `RwLock`.
    pub(crate) fn box_shared_payload(
        &mut self,
        value: &Expr,
        ty: &Type,
        holder: &str,
    ) -> Result<(PointerValue<'ctx>, FunctionValue<'ctx>), String> {
        let ty = self.resolve_type(ty);
        let pending = self.pending_owned_native_results.len();
        let emitted = self.emit_expr_as(value, &ty)?;
        if self.owes_new_box(value, &ty, pending) {
            self.record_owned_native_result_with(emitted, ty.clone(), ReleasePlan::Value);
        }
        let owned = self.own_promise_payload(value, emitted, &ty)?;
        let boxed = self.heap_alloc(self.llvm_type(&ty), "shared.payload")?;
        self.builder
            .build_store(boxed, owned)
            .map_err(|error| error.to_string())?;
        let release = self.emit_promise_payload_drop(&ty)?.ok_or_else(|| {
            format!("error: {holder} payload `{ty}` is not supported by native code generation")
        })?;
        Ok((boxed, release))
    }

    /// A function read from a place and stored next to others, as in
    /// `[press, 1]`: the place keeps its reference and the new holder needs its
    /// own.
    pub(crate) fn own_copied_function(
        &mut self,
        value: &Expr,
        val: BasicValueEnum<'ctx>,
        ty: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let ty = self.resolve_type(ty);
        if !is_copied_with_functions(&ty)
            || !reads_a_place(value)
            || self.has_pending_plan(val)
            || self.leaves_temporaries_unregistered()
        {
            return Ok(val);
        }
        let owned = self.clone_value(val, &ty)?;
        self.record_owned_native_result(owned, ty);
        Ok(owned)
    }

    /// Whether `ty` is a native handle with a single owner and no copy: a
    /// collection of `tyrus:algorithm`, a router or a digest.
    pub(crate) fn moves_without_copy(&self, ty: &Type) -> bool {
        let ty = self.resolve_type(ty);
        let ty = transparent_codegen_type(&ty);
        matches!(ty, Type::Named(name) if name == "HttpRouter" || name == "DigestStream")
            || (native_collection_handle(ty) && !self.async_owned_value_supported(ty))
    }

    /// Whether the statement releases what a function or closure returned. A
    /// value with a copy of its own always leaves owned; a handle that cannot be
    /// copied leaves owned only on the paths that made it, and the `return`
    /// says so in a flag read right after the call.
    pub(crate) fn record_returned_value(&mut self, result: BasicValueEnum<'ctx>, ty: Type) {
        if self.async_owned_value_supported(&ty) {
            self.record_owned_native_result(result, ty);
        } else if self.moves_without_copy(&ty) {
            let owned = self
                .builder
                .build_load(
                    self.context.bool_type(),
                    self.get_or_declare_return_owned().as_pointer_value(),
                    "return.owned",
                )
                .unwrap()
                .into_int_value();
            self.record_conditionally_owned_result(result, ty, owned);
        }
    }

    /// Whether the value read from `source` arrives with its release, which the
    /// new holder takes over: a temporary gives it up, and so does a binding.
    pub(crate) fn take_moved_ownership(
        &mut self,
        source: &Expr,
        value: BasicValueEnum<'ctx>,
    ) -> IntValue<'ctx> {
        let made = self.take_made_ownership(value);
        let mut owned = made.unwrap_or_else(|| {
            let untracked = self.leaves_temporaries_unregistered() && !reads_a_place(source);
            self.context
                .bool_type()
                .const_int(u64::from(untracked), false)
        });
        let mut names = Vec::new();
        moved_bindings(source, &mut names);
        for name in names {
            let Some(((slot, ty), flag)) = self.load_var(name).zip(self.ownership_flag(name))
            else {
                continue;
            };
            // Of the bindings a ternary names, only the one it chose moves.
            let held = self
                .builder
                .build_load(self.llvm_type(&ty), slot, "moved.source")
                .unwrap();
            let chosen = self
                .builder
                .build_int_compare(
                    IntPredicate::EQ,
                    held.into_pointer_value(),
                    value.into_pointer_value(),
                    "moved.chosen",
                )
                .unwrap();
            let flagged = self
                .builder
                .build_load(self.context.bool_type(), flag, "moved.owned")
                .unwrap()
                .into_int_value();
            let moves = self.builder.build_and(chosen, flagged, "moved").unwrap();
            let stays = self
                .builder
                .build_and(
                    flagged,
                    self.builder.build_not(chosen, "moved.other").unwrap(),
                    "moved.stays",
                )
                .unwrap();
            self.builder.build_store(flag, stays).unwrap();
            owned = self
                .builder
                .build_or(owned, moves, "moved.release")
                .unwrap();
        }
        owned
    }

    /// Whether this statement was to release `value`, which it no longer does.
    /// `None` when it never answered for it.
    pub(crate) fn take_made_ownership(
        &mut self,
        value: BasicValueEnum<'ctx>,
    ) -> Option<IntValue<'ctx>> {
        if self.take_owned_native_result(value).is_some() {
            return Some(self.context.bool_type().const_int(1, false));
        }
        let index = self
            .pending_conditionally_owned_results
            .iter()
            .position(|(pending, _, _)| pending.as_value_ref() == value.as_value_ref())?;
        Some(self.pending_conditionally_owned_results.remove(index).2)
    }

    /// The flag that says at run time whether `name` releases what it holds.
    fn ownership_flag(&self, name: &str) -> Option<PointerValue<'ctx>> {
        if !self.async_results.is_empty() {
            return self
                .async_frame_owned_initialization
                .last()
                .and_then(|flags| flags.get(name))
                .copied();
        }
        let scope = self.scope_of(name)?;
        self.conditionally_owned_vars[scope].get(name).copied()
    }

    /// Reads `flag` and clears it: whoever asked answers for the value now.
    pub(crate) fn take_ownership_flag(&self, flag: PointerValue<'ctx>) -> IntValue<'ctx> {
        let bool_type = self.context.bool_type();
        let owned = self
            .builder
            .build_load(bool_type, flag, "value.owned")
            .unwrap()
            .into_int_value();
        self.builder
            .build_store(flag, bool_type.const_zero())
            .unwrap();
        owned
    }

    /// The flag lives in the entry block and starts clear there, so a path that
    /// never stored a value has nothing to release.
    pub(crate) fn set_ownership_flag(
        &mut self,
        scope: usize,
        name: &str,
        owned: IntValue<'ctx>,
    ) -> Result<(), String> {
        let known = self.conditionally_owned_vars[scope].get(name).copied();
        let flag = if let Some(flag) = known {
            flag
        } else {
            let bool_type = self.context.bool_type();
            let flag = self.entry_alloca(bool_type, "value.owned.flag")?;
            let next = flag
                .as_instruction()
                .and_then(inkwell::values::InstructionValue::get_next_instruction);
            let entry = self.context.create_builder();
            match (next, flag.as_instruction()) {
                (Some(next), _) => entry.position_before(&next),
                (None, Some(alloca)) => {
                    entry.position_at_end(alloca.get_parent().ok_or("internal: detached flag")?);
                }
                (None, None) => return Err("internal: an ownership flag is not a slot".to_string()),
            }
            entry
                .build_store(flag, bool_type.const_zero())
                .map_err(|error| error.to_string())?;
            self.conditionally_owned_vars[scope].insert(name.to_string(), flag);
            flag
        };
        self.builder
            .build_store(flag, owned)
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    /// Sets the flag that `record_returned_value` reads, and leaves the value to
    /// the caller when this statement was the one to release it.
    pub(crate) fn report_returned_ownership(
        &mut self,
        value: &Expr,
        returned: BasicValueEnum<'ctx>,
        ty: Option<&Type>,
    ) {
        if !ty.is_some_and(|ty| self.moves_without_copy(ty)) {
            return;
        }
        let owned = self.take_moved_ownership(value, returned);
        let flag = self.get_or_declare_return_owned();
        self.builder
            .build_store(flag.as_pointer_value(), owned)
            .unwrap();
    }

    pub(crate) fn pending_plan(&self, val: BasicValueEnum<'ctx>) -> Option<&ReleasePlan> {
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
    /// Whether this function holds `name` itself. What a closure reaches through
    /// its environment is loaded from there, and belongs to the function around.
    fn is_local_slot(&self, name: &str) -> bool {
        !self.is_reference_binding(name)
            && self.load_var(name).is_some_and(|(slot, _)| {
                slot.as_instruction().is_some_and(|instruction| {
                    instruction.get_opcode() != inkwell::values::InstructionOpcode::Load
                })
            })
    }
}

/// The bindings `value` may be, when it is one of them and nothing new.
fn moved_bindings<'a>(value: &'a Expr, names: &mut Vec<&'a str>) {
    match value.kind() {
        ExprKind::Ident(name) => names.push(name),
        ExprKind::Ternary {
            then_expr,
            else_expr,
            ..
        } => {
            moved_bindings(then_expr, names);
            moved_bindings(else_expr, names);
        }
        _ => {}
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
            | ExprKind::ArrowFn { .. }
            | ExprKind::Null
            | ExprKind::None
    )
}

/// A value whose copies share one allocation through a counter.
fn is_shared_value(ty: &Type) -> bool {
    matches!(transparent_codegen_type(ty), Type::Str) || is_copied_with_functions(ty)
}

/// A value the program may keep using after copying it, and whose copies share
/// the environments of the functions in it: reading it never takes it away.
pub(crate) fn is_copied_with_functions(ty: &Type) -> bool {
    let ty = transparent_codegen_type(ty);
    ty.is_copy() && !ty.is_plain_data()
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
