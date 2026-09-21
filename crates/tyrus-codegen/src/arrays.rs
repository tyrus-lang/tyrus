//! Native array representation, indexing, bounds checks, and method calls.

use super::*;
use tyrus_core::ast::ExprKind;

impl<'ctx> Codegen<'ctx> {
    /// How the runtime must compare two elements of this array, which has to be
    /// how `===` compares them. A `string` is its text and not its address, and
    /// a float is a number and not its bytes: `-0.0` and `0.0` are the same
    /// number with different bits, and two `NaN`s are different numbers with the
    /// same bits. Everything else is its bytes. Keep in step with the element
    /// kinds in `crates/tyrus-runtime/src/arrays.rs`.
    pub(super) fn array_element_kind(&self, element: &Type) -> u64 {
        match transparent_codegen_type(&self.resolve_type(element)) {
            Type::Str => 1,
            Type::F32 => 2,
            Type::F64 => 3,
            _ => 0,
        }
    }

    pub(super) fn emit_object_literal(
        &mut self,
        name: &str,
        values: &[(String, Expr)],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        // Declared order, not storage order: the field initializers are emitted
        // in the order this list gives, and their side effects, and the order
        // their validation issues come out, follow the source.
        let fields = self
            .declared_fields(&Type::Named(name.to_string()))
            .ok_or_else(|| format!("error: unknown interface `{name}`"))?;
        // The validation is emitted inside `emit_object_literal_with_fields`,
        // within the collection that construction owns.
        self.emit_object_literal_with_fields(&Type::Named(name.to_string()), &fields, values)
    }

    pub(super) fn emit_object_literal_with_fields(
        &mut self,
        ty: &Type,
        fields: &[Field],
        values: &[(String, Expr)],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        // The outermost validated construction owns the issue collection, and it
        // has to open before the fields are evaluated: a nested object literal
        // is emitted *while* they are, and its issues belong to this operation.
        // They used to belong to an operation of their own, which threw as soon
        // as the nested object failed, so an outer field that also failed was
        // never even checked, and the promise that one operation reports every
        // rule it broke held only until the first nesting.
        let owns_collection = self.validation_depth == 0 && self.type_has_validators(ty);
        if owns_collection {
            self.emit_validation_issues_begin();
        }
        self.validation_depth += 1;
        let result = self.emit_object_literal_fields(ty, fields, values);
        self.validation_depth -= 1;
        let result = result?;
        if owns_collection {
            self.emit_validation_issues_finish();
        }
        Ok(result)
    }

    fn emit_object_literal_fields(
        &mut self,
        ty: &Type,
        fields: &[Field],
        values: &[(String, Expr)],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let struct_type = self.llvm_type(ty).into_struct_type();
        let mut result = struct_type.get_undef();
        // Which fields the object will have to release, and how. Built as the
        // fields are emitted, because that is the only point where an
        // allocation is still distinguishable from a static value.
        let mut field_plans: Vec<(usize, crate::ReleasePlan)> = Vec::new();
        for (declared_index, field) in fields.iter().enumerate() {
            // Where the field is written to, which is not where it is read from
            // this list: the fields are emitted in declared order and stored at
            // whatever position the layout gave them.
            let index = self
                .struct_field_index(ty, &field.name)
                .unwrap_or(declared_index as u32) as usize;
            let storage_type = field_storage_type(field);
            let mut boxed_here = false;
            let mut cloned_here = false;
            let value = if let Some((_, expression)) = values
                .iter()
                .find(|(candidate, _)| candidate == &field.name)
            {
                self.validation_target_path.push(field.name.clone());
                let emitted = self.emit_expr_as(expression, &storage_type);
                self.validation_target_path.pop();
                let mut emitted = emitted?;
                // A `T?` field coerced from a bare value, a literal, a
                // numeric cast, anything whose own type is not already
                // `Optional`, passes through `emit_optional_box`, which
                // never registers its own release (see `VarDecl`'s identical
                // gate for the full reasoning: some of its callers use the
                // box inside a branch a caller later merges into a phi, so
                // registering *inside* the boxing helper broke IR snapshot
                // tests twice). Registering here, right after `emit_expr_as`
                // returns, is sound regardless of what branching happened
                // inside it, `emitted` is what it returned, and a callee's
                // return value always dominates its own call site, and
                // this is the one shape the object-literal path never
                // reached: every other field claim below starts from a
                // value some *other* call already registered.
                boxed_here = matches!(transparent_codegen_type(&storage_type), Type::Optional(_))
                    && !matches!(expression.kind(), ExprKind::Null | ExprKind::None)
                    && !self
                        .expr_type_hint(expression)
                        .map(|hint| self.resolve_type(&hint))
                        .is_some_and(|hint| {
                            matches!(transparent_codegen_type(&hint), Type::Optional(_))
                        })
                    && self.pending_owned_native_results.is_empty();
                // A field reading a place (`{ options: options }`) copies the
                // value, and the copy is shallow: it carries the very pointers
                // the binding allocated and still releases at its own scope
                // exit. Whoever later frees this object walks its type and
                // frees them a second time, a double free rather than a leak,
                // and `const a: T = { ... }` with an optional field stored into
                // another literal is enough to reach it.
                //
                // The language settles which of copy and move this is: the
                // borrow checker refuses `const b: T = a;` as a move and asks
                // for `&a`, yet accepts `a` inside a literal and leaves the
                // binding usable afterwards. So it is a copy, and a copy of an
                // owned value has to be a deep one. This is the clone `return`
                // already takes when it hands an owned value to a caller, for
                // exactly the same reason.
                if self.object_field_copies_a_borrowed_place(expression, &storage_type) {
                    if let Some(cloned) =
                        self.emit_owned_object_field_clone(emitted, &storage_type)?
                    {
                        if boxed_here {
                            // `emit_expr_as` boxed the shallow copy on the way
                            // in and the clone allocated a box of its own, so
                            // this one is redundant. Freeing the pointer alone
                            // is the whole job: what it points at was never
                            // this object's to release.
                            let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                            let free = self.declare_libc_fn("free", &[pointer.into()], None);
                            self.builder
                                .build_call(
                                    free,
                                    &[emitted.into_pointer_value().into()],
                                    "object.field.shallow.box",
                                )
                                .map_err(|error| error.to_string())?;
                        }
                        cloned_here = true;
                        emitted = cloned;
                    }
                }
                emitted
            } else {
                self.emit_zero(&storage_type)?
            };
            if boxed_here || cloned_here {
                self.record_owned_native_result_with(
                    value,
                    storage_type.clone(),
                    if cloned_here {
                        // The clone owns everything its type describes, unlike
                        // the box around a borrowed copy, which owned only
                        // itself.
                        crate::ReleasePlan::Deep
                    } else {
                        crate::ReleasePlan::Value
                    },
                );
            }
            // Each field is checked as soon as it is built, so the issues come
            // out in the order the fields are written. Checking them all at the
            // end instead put a nested object's issues, raised while its field
            // was being built, ahead of the fields declared before it.
            if !field.decorators.is_empty() {
                self.emit_validator_checks(value, &storage_type, &field.decorators, &field.name)?;
            }
            // The field now owns the value, so the enclosing scope must not
            // release it as a loose result as well, but the object has to
            // release it later, under the plan the value was recorded with.
            //
            // Taking the plan rather than discarding it is what reaches a field
            // the old group rule never looked at: an array held by an object
            // was consumed here and released by nobody.
            if let Some(plan) = self.take_owned_native_result(value) {
                // A string field is freed directly. Releasing it as `Deep`
                // instead routes it through the drop glue, which frees it a
                // second time, the object's own release already covers it.
                let plan = if matches!(
                    transparent_codegen_type(&self.resolve_type(&storage_type)),
                    Type::Str
                ) {
                    crate::ReleasePlan::Value
                } else {
                    plan
                };
                field_plans.push((index, plan));
            }
            result = self
                .builder
                .build_insert_value(result, value, index as u32, &field.name)
                .map_err(|error| error.to_string())?
                .into_struct_value();
        }
        if !field_plans.is_empty() {
            self.record_owned_native_result_with(
                result.into(),
                ty.clone(),
                crate::ReleasePlan::Fields(field_plans),
            );
        }
        Ok(result.into())
    }

    /// Whether this field takes its value by reading a place that a binding
    /// owns, which makes the store a shallow copy of allocations that stay the
    /// binding's.
    ///
    /// Only a place expression aliases storage this way. A literal, a call or
    /// any other expression produces a fresh value the field can simply keep,
    /// and cloning one would allocate a second copy and leak the first.
    fn object_field_copies_a_borrowed_place(&mut self, expression: &Expr, storage: &Type) -> bool {
        if !matches!(
            expression.kind(),
            ExprKind::Ident(_) | ExprKind::FieldAccess { .. } | ExprKind::IndexAccess { .. }
        ) {
            return false;
        }
        let resolved = self.resolve_type(storage);
        // A `Copy` field stores bytes and owns no allocation, so there is
        // nothing for two owners to disagree about. A string carries its own
        // ownership bit and is reference counted, so the copy and the binding
        // already release exactly what each holds.
        if resolved.is_copy() || matches!(transparent_codegen_type(&resolved), Type::Str) {
            return false;
        }
        // Synchronous code only. An async function accounts for the same
        // object by a different mechanism that assumes the field copy is
        // shallow: the cleanup after an async `return` releases an optional
        // field by freeing its box alone, deliberately, because the box held
        // a value borrowed from a parameter or local that the frame still
        // owns. A clone here puts a counted reference in that box, and the
        // box free drops it on the floor. Measured: without this guard
        // `tests/leaks/clean/async-owned-payload-transfer.tyr` leaked the
        // shared string of its `note: label` field, 30 bytes per iteration.
        //
        // Nothing is left unfixed by stopping here. The corrupting shape put
        // inside an `async` function reports zero bytes and no invalid free,
        // because the frame's drop glue, not the plan recorded here, is what
        // releases an async local. An optional chain is excluded for the
        // plainer reason that `record_owned_native_result_with` discards a
        // registration made inside one, so the clone would own nothing.
        if !self.async_results.is_empty() || self.optional_chain_depth > 0 {
            return false;
        }
        self.async_owned_value_supported(&resolved)
    }

    /// A deep copy of an object field read from a binding, so the object owns
    /// everything its type says it does. `None` for a type the clone walker
    /// does not cover, where the caller keeps the shallow copy rather than
    /// inventing ownership it cannot honour.
    fn emit_owned_object_field_clone(
        &mut self,
        value: BasicValueEnum<'ctx>,
        storage: &Type,
    ) -> Result<Option<BasicValueEnum<'ctx>>, String> {
        if !self.async_owned_value_supported(storage) {
            return Ok(None);
        }
        let storage_type = self.llvm_type(storage);
        let slot = self
            .builder
            .build_alloca(storage_type, "object.field.owned")
            .map_err(|error| error.to_string())?;
        self.emit_async_clone_value_into(slot, value, storage)?;
        let cloned = self
            .builder
            .build_load(storage_type, slot, "object.field.owned.value")
            .map_err(|error| error.to_string())?;
        Ok(Some(cloned))
    }

    /// Whether building a value of this type can raise a validation issue,
    /// looking through the fields it holds. A decorator anywhere inside it means
    /// the construction needs an issue collection around it.
    pub(super) fn type_has_validators(&self, ty: &Type) -> bool {
        let mut seen = HashSet::new();
        self.type_has_validators_inner(ty, &mut seen)
    }

    fn type_has_validators_inner(&self, ty: &Type, seen: &mut HashSet<String>) -> bool {
        match transparent_codegen_type(&self.resolve_type(ty)) {
            Type::Named(name) => {
                if !seen.insert(name.clone()) {
                    return false;
                }
                self.interfaces.get(name.as_str()).is_some_and(|fields| {
                    fields.iter().any(|field| {
                        !field.decorators.is_empty()
                            || self.type_has_validators_inner(&field_storage_type(field), seen)
                    })
                })
            }
            Type::Object(fields) => fields.iter().any(|field| {
                !field.decorators.is_empty()
                    || self.type_has_validators_inner(&field_storage_type(field), seen)
            }),
            Type::Array(element) => self.type_has_validators_inner(element, seen),
            Type::Optional(inner) => self.type_has_validators_inner(inner, seen),
            _ => false,
        }
    }

    /// The element type of `Set(initial)` inferred from an array-literal
    /// initializer (used when no explicit `<T>` is given).
    pub(super) fn new_set_element_type(&self, initial: Option<&Expr>) -> Option<Type> {
        match initial {
            Some(Expr {
                kind: ExprKind::ArrayLit(values),
                ..
            }) => self.infer_array_literal_type(values),
            _ => None,
        }
    }

    /// The key and value types of `Map([[k, v], ...])`, recovered from the
    /// initializer the same way [`Self::new_set_element_type`] recovers a set's
    /// element type. The type checker has already agreed these types exist;
    /// this reads them again because the constructor node carries no type once
    /// the author omitted the arguments.
    pub(super) fn new_map_entry_types(&self, initial: Option<&Expr>) -> Option<(Type, Type)> {
        let Some(Expr {
            kind: ExprKind::ArrayLit(entries),
            ..
        }) = initial
        else {
            return None;
        };
        let mut keys = Vec::with_capacity(entries.len());
        let mut values = Vec::with_capacity(entries.len());
        for entry in entries {
            let ExprKind::ArrayLit(pair) = entry.kind() else {
                return None;
            };
            if pair.len() != 2 {
                return None;
            }
            keys.push(pair[0].clone());
            values.push(pair[1].clone());
        }
        Some((
            self.infer_array_literal_type(&keys)?,
            self.infer_array_literal_type(&values)?,
        ))
    }

    pub(super) fn infer_array_literal_type(&self, values: &[Expr]) -> Option<Type> {
        let first = values.first()?;
        let inferred = match first.kind() {
            ExprKind::IntLit(_) => Type::I32,
            ExprKind::FloatLit(_) => Type::F64,
            _ => self.expr_type_hint(first)?,
        };
        if matches!(first.kind(), ExprKind::UIntLit(_)) {
            return None;
        }
        values
            .iter()
            .all(|value| {
                matches!(value.kind(), ExprKind::IntLit(_)) && matches!(inferred, Type::I32)
                    || matches!(value.kind(), ExprKind::FloatLit(_))
                        && matches!(inferred, Type::F64)
                    || self.expr_type_hint(value).as_ref() == Some(&inferred)
            })
            .then_some(inferred)
    }

    /// The heap buffer behind an array literal, or a null pointer when the
    /// literal is empty.
    ///
    /// An empty literal asks for zero bytes, and `malloc(0)` is not a harmless
    /// way to get a pointer nobody will read. What it returns is
    /// implementation-defined, and mimalloc hands back a shared sentinel, so
    /// `[]` inside a loop produced the *same* pointer every iteration, and the
    /// first `push` reallocated it. The second iteration then reallocated a
    /// block that no longer belonged to it. The program survived that for a
    /// while and died around two hundred thousand iterations, inside the
    /// allocator, far from the array that caused it.
    ///
    /// A null pointer is the honest empty buffer: `realloc(NULL, n)` is defined
    /// to be `malloc(n)`, which is exactly what growing an empty array should
    /// do, and `free(NULL)` is a no-op.
    pub(super) fn emit_array_buffer(
        &mut self,
        element_size: IntValue<'ctx>,
        length: IntValue<'ctx>,
    ) -> Result<PointerValue<'ctx>, String> {
        let usize_type = self.usize_type();
        let pointer_type = self.context.ptr_type(inkwell::AddressSpace::default());
        // `size_of` answers in 64 bits whatever the target, while `usize` is 32
        // bits on wasm32, so the element size is narrowed to the target's
        // width before it multiplies a length that already has it.
        let element_size = self.truncate_to_usize(element_size);
        let allocation_size = self
            .builder
            .build_int_mul(element_size, length, "array_allocation_size")
            .map_err(|error| error.to_string())?;
        let (malloc, allocation_size) = self.declare_malloc(allocation_size);

        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: an array literal is emitted inside a function")?;
        let allocate_block = self.context.append_basic_block(function, "array.allocate");
        let ready_block = self.context.append_basic_block(function, "array.ready");

        let wants_bytes = self
            .builder
            .build_int_compare(
                inkwell::IntPredicate::NE,
                allocation_size,
                usize_type.const_zero(),
                "array_wants_bytes",
            )
            .map_err(|error| error.to_string())?;
        let empty_block = self
            .builder
            .get_insert_block()
            .ok_or("internal: the builder is positioned")?;
        self.builder
            .build_conditional_branch(wants_bytes, allocate_block, ready_block)
            .map_err(|error| error.to_string())?;

        // A branch rather than a select, because the point is not to *ignore*
        // the pointer for an empty array, it is not to ask for one. Selecting
        // over the result still calls `malloc(0)`, which allocates something
        // (one byte, under AddressSanitizer) that nothing then frees.
        self.builder.position_at_end(allocate_block);
        let allocated = self
            .builder
            .build_call(malloc, &[allocation_size.into()], "array_data")
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("internal: `malloc` returns a pointer")?
            .into_pointer_value();
        self.builder
            .build_unconditional_branch(ready_block)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(ready_block);
        let data_phi = self
            .builder
            .build_phi(pointer_type, "array_data")
            .map_err(|error| error.to_string())?;
        data_phi.add_incoming(&[
            (&pointer_type.const_null(), empty_block),
            (&allocated, allocate_block),
        ]);
        Ok(data_phi.as_basic_value().into_pointer_value())
    }

    pub(super) fn emit_array_literal(
        &mut self,
        values: &[Expr],
        element: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        // Taken here, whatever happens next: a flag left set would be read by
        // an unrelated literal further on.
        let contained = std::mem::take(&mut self.stack_array_pending);
        let element_type = self.llvm_type(element);
        let usize_type = self.usize_type();
        let element_size = element_type
            .size_of()
            .ok_or_else(|| format!("error: array element type `{element}` has no native size"))?;

        // Each element is either a plain value or a spread of another array,
        // whose length is only known at run time. Evaluate every element once,
        // left to right, to preserve evaluation order before allocating.
        enum Segment<'v> {
            Value(BasicValueEnum<'v>),
            Spread {
                data: PointerValue<'v>,
                length: IntValue<'v>,
            },
        }
        let mut segments = Vec::with_capacity(values.len());
        let mut fixed_count: u64 = 0;
        for (index, value) in values.iter().enumerate() {
            if let ExprKind::Spread(inner) = value.kind() {
                let source = self.emit_expr(inner)?.into_struct_value();
                let data = self
                    .builder
                    .build_extract_value(source, 0, "spread_data")
                    .unwrap()
                    .into_pointer_value();
                let length = self
                    .builder
                    .build_extract_value(source, 1, "spread_length")
                    .unwrap()
                    .into_int_value();
                segments.push(Segment::Spread { data, length });
            } else {
                self.validation_target_path.push(format!("[{index}]"));
                let emitted = self.emit_expr_as(value, element);
                self.validation_target_path.pop();
                segments.push(Segment::Value(emitted?));
                fixed_count += 1;
            }
        }

        // Total length = fixed elements + the length of every spread source.
        let mut length = usize_type.const_int(fixed_count, false);
        for segment in &segments {
            if let Segment::Spread {
                length: spread_length,
                ..
            } = segment
            {
                length = self
                    .builder
                    .build_int_add(length, *spread_length, "array_length")
                    .unwrap();
            }
        }

        // A contained array of known length needs no heap at all: the slot is
        // reserved once at the top of the function, and the scope that ends
        // takes it back by returning. This is the whole optimization, the
        // analysis behind it is deliberately narrow, because a value wrongly
        // put here outlives its frame and nothing on the heap side would ever
        // notice.
        //
        // Two conditions are re-checked here rather than trusted from the
        // analysis, because this is the last place that can see them and the
        // cost of being wrong is a use-after-return. A spread makes the length
        // a run-time value, and a stack slot has to be sized now. And a
        // non-`Copy` element is an allocation of its own: releasing it is the
        // job of a plan that also releases the buffer, so those arrays stay on
        // the heap where that plan works.
        let all_fixed = fixed_count as usize == values.len();
        let on_stack = contained && all_fixed && element.is_copy();

        let data = if on_stack {
            self.entry_alloca(
                element_type.array_type(fixed_count as u32),
                "array_data_stack",
            )?
        } else {
            self.emit_array_buffer(element_size, length)?
        };

        // Ownership of each element moves into the array, so no element stays
        // a loose result the scope would release on its own.
        //
        // How the array is released depends on what was allocated, which is
        // known here and nowhere later, the declared type cannot tell a
        // literal of allocated strings from one of static strings.
        //
        // Every element owned  → release buffer and elements (`Deep`).
        // No element owned     → release the buffer alone (`Buffer`).
        // Some elements owned  → each owned segment's buffer offset is known
        //                        here (no spread present, so segment index is
        //                        the final offset), `ReleasePlan::ArrayElements`
        //                        names them, the same idea `Fields` gave a
        //                        mixed object, applied to buffer offsets.
        //                        A spread's runtime-only length makes offsets
        //                        past it unknowable here, so a mix alongside
        //                        a spread still falls back to leaking (rare:
        //                        a spread source is itself always a whole
        //                        array, and its own elements were already
        //                        claimed or not by whoever built it).
        let has_spread = segments
            .iter()
            .any(|segment| matches!(segment, Segment::Spread { .. }));
        let mut owned_elements = 0usize;
        let mut value_elements = 0usize;
        let mut owned_indices = Vec::new();
        for (index, segment) in segments.iter_mut().enumerate() {
            if let Segment::Value(value) = segment {
                value_elements += 1;
                if self.forget_owned_native_result(*value) {
                    owned_elements += 1;
                    owned_indices.push(index);
                    continue;
                }
                // An element named by a binding is not a temporary this literal
                // can claim: the binding's own cleanup still releases it. Storing
                // the value as-is gave the buffer a second owner of one
                // allocation, and the two disagreed the moment the array
                // outlived the binding, `return [v]` had the callee release `v`
                // at scope end and the caller release the same element when it
                // dropped the array it received.
                //
                // Taking a reference of our own is what a counted buffer is for:
                // the binding keeps its reference, the array gets one, and each
                // side releases exactly what it holds. A static element has no
                // count to raise and is copied instead, which balances the same
                // way.
                if matches!(transparent_codegen_type(element), Type::Str)
                    && matches!(values[index].kind(), ExprKind::Ident(_))
                {
                    let shared =
                        self.emit_string_clone(value.into_struct_value(), "array.element.share")?;
                    *value = shared;
                    owned_elements += 1;
                    owned_indices.push(index);
                }
            }
        }
        let claims_elements = value_elements > 0 && owned_elements == value_elements;
        let claims_mixed_elements =
            !has_spread && owned_elements > 0 && owned_elements < value_elements;
        // A `Copy` element is not an allocation, but the buffer holding the
        // elements is one. Only a literal bound to a name was being released,
        // so a literal used as a temporary, `[1, 2, 3].map(...)`, leaked its
        // buffer.
        //
        // A literal of *static strings* also allocates a buffer nobody frees,
        // no element is an allocation, but the buffer holding them is one, same
        // as the `Copy` case above. Two earlier attempts at claiming it each
        // aborted every example in `../hello-tyrus` with a double free, both
        // blamed on the buffer escaping into a native callee that frees it
        // (`Promise.all([...])` by name). Re-examined later: `Promise.all`'s
        // own runtime never frees the caller's buffer at all, it borrows it
        // and makes its own copy, and reconstructing both original crash
        // shapes measures zero leaks and zero invalid frees today. See
        // `tests/leaks/clean/array-of-static-strings.tyr`.
        //
        // An *empty* literal allocates a buffer too, and claiming it is what
        // distinguishes `let parts: string[] = []`, which owns a fresh, if
        // empty, allocation, from `const alias: string[] = other`, which owns
        // nothing and must never release anything. Both reach a binding with no
        // elements to inspect, and only the literal records a plan here, so the
        // binding can tell them apart by whether a plan arrived at all. Without
        // this the empty literal was claimed by nobody and leaked its whole
        // buffer, which grew with everything later pushed into it.
        let claims_buffer = element.is_copy()
            || (value_elements > 0 && owned_elements == 0)
            || (value_elements == 0 && !has_spread);

        // Fill the buffer, advancing a running element offset: a plain value
        // writes one slot; a spread `memcpy`s its whole source.
        let mut offset = usize_type.const_zero();
        for segment in segments {
            let slot = unsafe {
                self.builder
                    .build_gep(element_type, data, &[offset], "array_element")
                    .unwrap()
            };
            match segment {
                Segment::Value(value) => {
                    self.builder.build_store(slot, value).unwrap();
                    offset = self
                        .builder
                        .build_int_add(offset, usize_type.const_int(1, false), "array_offset")
                        .unwrap();
                }
                Segment::Spread {
                    data: source,
                    length: spread_length,
                } => {
                    let copy_size = self
                        .builder
                        .build_int_mul(element_size, spread_length, "spread_copy_size")
                        .unwrap();
                    self.builder
                        .build_memcpy(slot, 1, source, 1, copy_size)
                        .map_err(|error| error.to_string())?;
                    offset = self
                        .builder
                        .build_int_add(offset, spread_length, "array_offset")
                        .unwrap();
                }
            }
        }

        let array_type = self.llvm_type(&Type::Array(Box::new(element.clone())));
        let mut array = array_type.into_struct_type().get_undef();
        array = self
            .builder
            .build_insert_value(array, data, 0, "array_data_field")
            .unwrap()
            .into_struct_value();
        array = self
            .builder
            .build_insert_value(array, length, 1, "array_length_field")
            .unwrap()
            .into_struct_value();
        array = self
            .builder
            .build_insert_value(array, length, 2, "array_capacity_field")
            .unwrap()
            .into_struct_value();
        // A contained array's buffer lives on the stack, so nothing releases
        // it, but only when no *element* needs releasing. An owned element
        // still has to be freed, and the plan that frees it also frees the
        // buffer, so those arrays stay on the heap where that plan works.
        //
        // This is the release path that survived the first attempt at wiring
        // the stack allocation up, and it is the one that crashed it: a `Copy`
        // element makes `claims_buffer` true, so an `i32[]` registered a
        // `Buffer` plan and the scope handed the stack slot to `free`. It is in
        // this same function, a hundred lines below the allocation, not in the
        // binding, which was the first guess and was wrong.
        if !on_stack && (claims_elements || claims_buffer || claims_mixed_elements) {
            // A `string[]` is released deeply whatever its elements looked like
            // here, because a string says at run time whether it owns anything:
            // `TyrusString::release` returns immediately for a value over
            // `.rodata`, so a deep release of a literal of static strings frees
            // the buffer and touches nothing else. The static distinction this
            // plan exists to make (which elements are allocations) stopped
            // being answerable here once `push` could add one *later*, and
            // stopped being necessary at the same time, for the same reason.
            //
            // A plain local does not depend on this: mutating one promotes its
            // own runtime ownership mode (`string_array_ownership`), which
            // supersedes the plan. An array held by an object field has no such
            // slot, so the plan recorded here is the only answer it ever gets,
            // and `Buffer` left every element it was given by a later `push` to
            // leak.
            let element_is_string = matches!(transparent_codegen_type(element), Type::Str);
            let plan = if claims_elements || element_is_string {
                crate::ReleasePlan::Deep
            } else if claims_mixed_elements {
                crate::ReleasePlan::ArrayElements(owned_indices)
            } else {
                crate::ReleasePlan::Buffer
            };
            self.record_owned_native_result_with(
                array.into(),
                Type::Array(Box::new(element.clone())),
                plan,
            );
        }
        // Set last, so a nested literal cannot answer for the one that
        // encloses it: the outermost `emit_array_literal` finishes last.
        self.array_literal_on_stack = on_stack;
        Ok(array.into())
    }

    pub(super) fn emit_array_repeat_literal(
        &mut self,
        value: &Expr,
        count: &Expr,
        element: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let count_val = tyrus_core::type_checker::integer_constant_value(count)
            .and_then(Result::ok)
            .and_then(|value| usize::try_from(value).ok())
            .filter(|count| (1..=tyrus_core::type_checker::MAX_ARRAY_REPEAT_COUNT).contains(count))
            .ok_or_else(|| {
                format!(
                    "error: array repeat count must be a constant integer between 1 and {}",
                    tyrus_core::type_checker::MAX_ARRAY_REPEAT_COUNT
                )
            })?;
        let count_val = u64::try_from(count_val)
            .map_err(|_| "error: array repeat count does not fit the target size".to_string())?;

        // Consume the escape-analysis result before recursively emitting the
        // repeated value. A nested literal must not inherit the outer array's
        // stack slot permission.
        let contained = std::mem::take(&mut self.stack_array_pending);

        // Evaluate the value once.
        let element_type = self.llvm_type(element);
        let emitted_value = self.emit_expr_as(value, element)?;

        let usize_type = self.usize_type();
        let element_size = element_type
            .size_of()
            .ok_or_else(|| format!("error: array element type `{element}` has no native size"))?;

        // A contained fixed-size array of Copy elements has no element drop
        // work and cannot outlive this frame, so use a fixed stack slot. Any
        // array that may escape, or whose elements own memory, stays on the
        // heap where the ordinary release plan remains valid.
        let length = usize_type.const_int(count_val, false);
        let on_stack = contained && element.is_copy();
        let data = if on_stack {
            self.entry_alloca(
                element_type.array_type(u32::try_from(count_val).map_err(|_| {
                    "error: array repeat count does not fit LLVM array storage".to_string()
                })?),
                "array_repeat_data_stack",
            )?
        } else {
            self.emit_array_buffer(element_size, length)?
        };

        // Fill the buffer: byte-copy the same element value to all positions.
        // For Copy types this is the final representation. For non-Copy types
        // (strings, arrays, optionals, etc.) the byte copies share the original
        // element's internal allocations; tyru_array_own_elements breaks the
        // sharing below by deep-cloning each element in-place.
        let mut offset = usize_type.const_zero();
        for i in 0..count_val {
            let slot = unsafe {
                self.builder
                    .build_gep(element_type, data, &[offset], "array_element")
                    .unwrap()
            };
            self.builder.build_store(slot, emitted_value).unwrap();
            if i < count_val - 1 {
                offset = self
                    .builder
                    .build_int_add(offset, usize_type.const_int(1, false), "array_offset")
                    .unwrap();
            }
        }

        // Build the TyrusArray struct: { data, length, capacity }
        let array_type = self.llvm_type(&Type::Array(Box::new(element.clone())));
        let mut array = array_type.into_struct_type().get_undef();
        array = self
            .builder
            .build_insert_value(array, data, 0, "array_data_field")
            .unwrap()
            .into_struct_value();
        array = self
            .builder
            .build_insert_value(array, length, 1, "array_length_field")
            .unwrap()
            .into_struct_value();
        array = self
            .builder
            .build_insert_value(array, length, 2, "array_capacity_field")
            .unwrap()
            .into_struct_value();

        // For non-Copy, non-string types the byte copies share inner
        // allocations. Call tyru_array_own_elements to deep-clone each
        // element in-place, giving every slot its own independent copy.
        if !element.is_copy() && !matches!(transparent_codegen_type(element), Type::Str) {
            let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
            let clone_element = self.emit_array_element_clone(element)?;
            let array_struct_type = array_type.into_struct_type();
            let array_alloca = self
                .builder
                .build_alloca(array_struct_type, "array.repeat.own")
                .unwrap();
            self.builder.build_store(array_alloca, array).unwrap();
            let own_elements = self.declare_libc_fn(
                "tyrus_array_own_elements",
                &[
                    pointer.into(),
                    self.context.i64_type().into(),
                    pointer.into(),
                ],
                Some(self.context.i32_type().into()),
            );
            let status = self
                .builder
                .build_call(
                    own_elements,
                    &[
                        array_alloca.into(),
                        element_size.into(),
                        clone_element.as_global_value().as_pointer_value().into(),
                    ],
                    "array.repeat.own_elements",
                )
                .unwrap()
                .try_as_basic_value()
                .basic()
                .unwrap()
                .into_int_value();
            self.emit_abort_if_negative(status, "array repeat", "array.repeat.own")?;
            array = self
                .builder
                .build_load(array_struct_type, array_alloca, "array.repeat.owned")
                .unwrap()
                .into_struct_value();
        }

        // Record release plan for heap-backed arrays only. Stack-backed Copy
        // arrays have no buffer or element ownership to release.
        if on_stack {
            self.array_literal_on_stack = true;
        } else if !element.is_copy() {
            self.record_owned_native_result_with(
                array.into(),
                Type::Array(Box::new(element.clone())),
                crate::ReleasePlan::Deep,
            );
        } else {
            self.record_owned_native_result_with(
                array.into(),
                Type::Array(Box::new(element.clone())),
                crate::ReleasePlan::Buffer,
            );
        }

        Ok(array.into())
    }

    pub(super) fn emit_tuple_literal(
        &mut self,
        values: &[Expr],
        elements: &[Type],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if values.len() != elements.len() {
            return Err(format!(
                "error: tuple literal has {} elements but tuple type has {}",
                values.len(),
                elements.len()
            ));
        }
        let tuple_type = Type::Tuple(elements.to_vec());
        let mut tuple = self.llvm_type(&tuple_type).into_struct_type().get_undef();
        for (index, (value, element)) in values.iter().zip(elements).enumerate() {
            let value = self.emit_expr_as(value, element)?;
            tuple = self
                .builder
                .build_insert_value(tuple, value, index as u32, "tuple_element")
                .map_err(|error| error.to_string())?
                .into_struct_value();
        }
        Ok(tuple.into())
    }

    /// A tuple seen as a contiguous run of elements, with no allocation.
    ///
    /// A uniform tuple is laid out as adjacent elements of a single type, so
    /// spilling the value to a stack slot makes that slot *already* the element
    /// pointer: the sequence operations walk it in place instead of copying it
    /// into a heap array. Returns `None` when `expr` is not a tuple, so callers
    /// fall through to the array path; a mixed tuple is an error, because its
    /// union representation has no contiguous run to point at.
    pub(super) fn tuple_slice(
        &mut self,
        expr: &Expr,
        name: &str,
    ) -> Result<Option<TupleSlice<'ctx>>, String> {
        let Some(hint) = self.expr_type_hint(expr) else {
            return Ok(None);
        };
        let tuple_type = transparent_codegen_type(&hint).clone();
        let Type::Tuple(elements) = &tuple_type else {
            return Ok(None);
        };
        let element_type = self.tuple_iteration_element_type(elements)?;
        let element_llvm = self.llvm_type(&element_type);
        let length = self
            .context
            .i64_type()
            .const_int(elements.len() as u64, false);
        let tuple = self.emit_expr(expr)?.into_struct_value();
        let data = self
            .entry_alloca(self.llvm_type(&tuple_type), name)
            .unwrap();
        self.builder.build_store(data, tuple).unwrap();
        Ok(Some(TupleSlice {
            data,
            length,
            element_type,
            element_llvm,
        }))
    }

    /// Copy a tuple into an array that owns its storage.
    ///
    /// The tuple's slice view borrows a stack slot, which an array must never
    /// keep: it outlives the scope it was built in. `tyrus_array_slice` over the
    /// whole view allocates a fresh buffer and copies into it, which is exactly
    /// the guarantee `.slice(0)` already relies on.
    pub(super) fn materialize_tuple_as_array(
        &mut self,
        expr: &Expr,
        element: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let slice = self
            .tuple_slice(expr, "tuple_to_array")?
            .ok_or_else(|| "internal: expected a tuple receiver to materialize".to_string())?;
        let length = slice.length;
        let view = self.borrowed_array_view(slice, "tuple_to_array_view")?;
        let array_type = Type::Array(Box::new(element.clone()));
        let llvm_array_type = self.llvm_type(&array_type);
        let element_size = self
            .llvm_type(element)
            .size_of()
            .ok_or_else(|| format!("error: array element type `{element}` has no native size"))?;
        let output = self
            .entry_alloca(llvm_array_type, "tuple_to_array_output")
            .unwrap();
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let i64_type = self.context.i64_type();
        let i32_type = self.context.i32_type();
        let function = self.declare_libc_fn(
            "tyrus_array_slice",
            &[
                pointer.into(),
                i64_type.into(),
                i64_type.into(),
                i64_type.into(),
                pointer.into(),
            ],
            Some(i32_type.into()),
        );
        self.builder
            .build_call(
                function,
                &[
                    view.slot.into(),
                    i64_type.const_zero().into(),
                    length.into(),
                    element_size.into(),
                    output.into(),
                ],
                "tuple_to_array_copy",
            )
            .map_err(|error| error.to_string())?;
        let result = self
            .builder
            .build_load(llvm_array_type, output, "tuple_to_array_result")
            .map_err(|error| error.to_string())?;
        self.record_owned_native_result(result, array_type);
        Ok(result)
    }

    pub(super) fn emit_array_index(
        &mut self,
        object: &Expr,
        index: &Expr,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let array_type = self
            .expr_type_hint(object)
            .ok_or_else(|| "error: cannot infer indexed array type".to_string())?;
        let Type::Array(element) = transparent_codegen_type(&array_type) else {
            return Err(format!("error: cannot index into type `{array_type}`"));
        };
        let element = element.as_ref().clone();
        let array_value = self.emit_expr(object)?;
        let array = array_value.into_struct_value();
        let data = self
            .builder
            .build_extract_value(array, 0, "array_data")
            .unwrap()
            .into_pointer_value();
        let length = self
            .builder
            .build_extract_value(array, 1, "array_length")
            .unwrap()
            .into_int_value();
        let proved = self.checked_indexes.contains(index.span);
        let index = self.emit_expr_as(index, &Type::Usize)?.into_int_value();
        if !proved {
            self.emit_array_bounds_check(index, length)?;
        }
        let slot = unsafe {
            self.builder
                .build_gep(self.llvm_type(&element), data, &[index], "array_index")
                .unwrap()
        };
        let element_value = self
            .builder
            .build_load(self.llvm_type(&element), slot, "array_value")
            .map_err(|error| error.to_string())?;

        // `object` is not always a bound variable, `process.argv[2]` indexes
        // straight into a freshly computed native array with no binding to
        // ever claim it. Left alone, its `record_owned_native_result` entry
        // dangles in `pending_owned_native_results` past this expression: the
        // SSA value it tracks belongs to whatever block/function is
        // currently being emitted, and by the time something eventually
        // drains that entry, codegen has usually moved on to unrelated code
        // (even a different function), so releasing it there is an
        // out-of-scope reference and invalid LLVM IR. Free the array here
        // instead, in the block that actually defines it, immediately after
        // pulling out the one element this expression needs.
        if let Some((array_ty, plan)) = self.take_owned_native_result_with_type(array_value) {
            let kept_value = if element.is_copy() {
                element_value
            } else if matches!(transparent_codegen_type(&element), Type::Str) {
                let duplicated: BasicValueEnum<'ctx> =
                    self.emit_string_clone(element_value.into_struct_value(), "array_index.owned")?;
                // This is a fresh allocation the caller now owns, the same
                // as any other native call result, so it needs the same
                // registration, or nothing downstream ever claims or frees
                // it.
                self.record_owned_native_result(duplicated, element.clone());
                duplicated
            } else {
                // No general deep-clone for an arbitrary non-copy, non-`string`
                // element (e.g. a struct with its own owned fields) yet, no
                // native array of one exists today (`cpus(): CpuInfo[]` is the
                // only case, always used through a binding). Put the array's
                // pending entry back rather than release something we cannot
                // safely detach an owned element from first.
                self.record_owned_native_result_with(array_value, array_ty, plan);
                return Ok(element_value);
            };
            self.emit_owned_native_release(array_value, &array_ty, &plan);
            return Ok(kept_value);
        }
        Ok(element_value)
    }

    pub(super) fn emit_array_bounds_check(
        &self,
        index: IntValue<'ctx>,
        length: IntValue<'ctx>,
    ) -> Result<(), String> {
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: array access outside function")?;
        let error = self
            .context
            .append_basic_block(function, "array.bounds.error");
        let valid = self
            .context
            .append_basic_block(function, "array.bounds.valid");
        let too_large = self
            .builder
            .build_int_compare(IntPredicate::UGE, index, length, "index_too_large")
            .unwrap();
        self.builder
            .build_conditional_branch(too_large, error, valid)
            .unwrap();

        self.builder.position_at_end(error);
        let message = self
            .builder
            .build_global_string_ptr(
                "error: array index out of bounds: tried to access index %lld, but the array has %lld element(s)\n",
                "array_bounds_message",
            )
            .unwrap();
        let dprintf = self.declare_dprintf();
        self.builder
            .build_call(
                dprintf,
                &[
                    self.context.i32_type().const_int(2, false).into(),
                    message.as_pointer_value().into(),
                    index.into(),
                    length.into(),
                ],
                "",
            )
            .unwrap();
        self.emit_exit_failure();
        self.builder.position_at_end(valid);
        Ok(())
    }

    /// Like [`emit_array_bounds_check`], but for `splitAt`: `index == length`
    /// is valid there (it yields an empty second half), so only a strictly
    /// larger index aborts.
    fn emit_split_at_bounds_check(
        &self,
        index: IntValue<'ctx>,
        length: IntValue<'ctx>,
    ) -> Result<(), String> {
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: array access outside function")?;
        let error = self
            .context
            .append_basic_block(function, "array.splitat.error");
        let valid = self
            .context
            .append_basic_block(function, "array.splitat.valid");
        let too_large = self
            .builder
            .build_int_compare(IntPredicate::UGT, index, length, "splitat_too_large")
            .unwrap();
        self.builder
            .build_conditional_branch(too_large, error, valid)
            .unwrap();

        self.builder.position_at_end(error);
        let message = self
            .builder
            .build_global_string_ptr(
                "error: splitAt index out of bounds: tried to split at index %lld, but the array has %lld element(s)\n",
                "array_splitat_message",
            )
            .unwrap();
        let dprintf = self.declare_dprintf();
        self.builder
            .build_call(
                dprintf,
                &[
                    self.context.i32_type().const_int(2, false).into(),
                    message.as_pointer_value().into(),
                    index.into(),
                    length.into(),
                ],
                "",
            )
            .unwrap();
        self.emit_exit_failure();
        self.builder.position_at_end(valid);
        Ok(())
    }

    /// Emits a `tyrus_array_slice[_owned_strings]` call copying `[start, end)`
    /// from `array_slot` into `output`. Shared by `.slice()` and `.splitAt()`,
    /// which both need the exact same clone-vs-byte-copy dispatch on element
    /// type (see the comment on the `"slice"` arm of `emit_array_method`).
    pub(super) fn emit_array_slice_into(
        &mut self,
        array_slot: PointerValue<'ctx>,
        output: PointerValue<'ctx>,
        start: IntValue<'ctx>,
        end: IntValue<'ctx>,
        element_size: IntValue<'ctx>,
        owned_string: bool,
    ) -> Result<IntValue<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let i64_type = self.context.i64_type();
        let i32_type = self.context.i32_type();
        let result = if owned_string {
            let function = self.declare_libc_fn(
                "tyrus_array_slice_owned_strings",
                &[
                    pointer.into(),
                    i64_type.into(),
                    i64_type.into(),
                    pointer.into(),
                ],
                Some(i32_type.into()),
            );
            self.builder.build_call(
                function,
                &[array_slot.into(), start.into(), end.into(), output.into()],
                "array_copy",
            )
        } else {
            let function = self.declare_libc_fn(
                "tyrus_array_slice",
                &[
                    pointer.into(),
                    i64_type.into(),
                    i64_type.into(),
                    i64_type.into(),
                    pointer.into(),
                ],
                Some(i32_type.into()),
            );
            self.builder.build_call(
                function,
                &[
                    array_slot.into(),
                    start.into(),
                    end.into(),
                    element_size.into(),
                    output.into(),
                ],
                "array_copy",
            )
        };
        Ok(result
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value())
    }

    /// Array methods that change how many items the array holds.
    ///
    /// Only these can break a `@minItems`/`@maxItems` declared on the field the
    /// array lives in. `reverse`, `fill` and `copyWithin` rearrange or overwrite
    /// in place and leave the count alone, so re-checking after them would cost
    /// something and prove nothing.
    fn array_method_changes_length(method: &str) -> bool {
        matches!(method, "push" | "unshift" | "pop" | "shift" | "splice")
    }

    pub(super) fn emit_array_method(
        &mut self,
        object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let result = self.emit_array_method_inner(object, method, args)?;
        // A decoration on the field is a rule about the array, not about the
        // moment the object was built, so a mutation through the field has to
        // answer to it. Only the count is re-checked, and only when the method
        // could have changed it: the elements were each validated as they were
        // built, and re-walking them here would make a loop of pushes quadratic
        // for a guarantee that already holds.
        if Self::array_method_changes_length(method) {
            if let ExprKind::FieldAccess {
                object: owner,
                field,
            } = object.kind()
            {
                if let Some((decorators, ty)) = self.field_decorators(owner, field) {
                    let mutated = self.emit_expr(object)?;
                    let owns_collection = self.validation_depth == 0;
                    if owns_collection {
                        self.emit_validation_issues_begin();
                    }
                    self.emit_validator_checks(mutated, &ty, &decorators, field)?;
                    if owns_collection {
                        self.emit_validation_issues_finish();
                    }
                }
            }
        }
        Ok(result)
    }

    fn emit_array_method_inner(
        &mut self,
        object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if is_functional_array_method(method) {
            return self.emit_functional_array_method(object, method, args, None);
        }
        // A tuple receiver is borrowed as an array header over its own stack
        // slot, so the reading methods below run unchanged and without copying
        // the elements. The checker has already rejected the mutating ones on a
        // tuple, so nothing here grows or frees the borrowed data.
        let borrowed = self.tuple_slice(object, "tuple_receiver")?;
        let (array_type, element_owned, array_slot_borrowed) = match borrowed {
            Some(slice) => {
                let array_type = Type::Array(Box::new(slice.element_type.clone()));
                let view = self.borrowed_array_view(slice, "tuple_receiver_view")?;
                (array_type, Some(view.element_type), Some(view.slot))
            }
            None => (
                self.expr_type_hint(object)
                    .ok_or_else(|| "error: cannot infer array receiver type".to_string())?,
                None,
                None,
            ),
        };
        let element_from_type;
        let element = match &element_owned {
            Some(element) => element,
            None => {
                let Type::Array(element) = transparent_codegen_type(&array_type) else {
                    return Err(format!(
                        "error: method requires an array receiver, found `{array_type}`"
                    ));
                };
                element_from_type = element.as_ref().clone();
                &element_from_type
            }
        };
        let element = &element.clone();
        let llvm_array_type = self.llvm_type(&array_type);
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let i64_type = self.context.i64_type();
        let i32_type = self.context.i32_type();
        let (array_slot, temporary_receiver) = if let Some(slot) = array_slot_borrowed {
            (slot, None)
        } else if let ExprKind::Ident(name) = object.kind() {
            (
                self.load_var(name)
                    .map(|(slot, _)| slot)
                    .ok_or_else(|| format!("internal: array `{name}` was not found"))?,
                None,
            )
        } else if matches!(object.kind(), ExprKind::FieldAccess { .. }) {
            (self.emit_place_ptr(object)?.0, None)
        } else {
            let value = self.emit_expr(object)?;
            let slot = self
                .entry_alloca(llvm_array_type, "array_receiver")
                .unwrap();
            self.builder.build_store(slot, value).unwrap();
            (slot, Some(value))
        };
        let element_size = self
            .llvm_type(element)
            .size_of()
            .ok_or_else(|| format!("error: array element type `{element}` has no native size"))?;
        let async_owned_string_array =
            if matches!(
                method,
                "push" | "unshift" | "pop" | "shift" | "reverse" | "fill" | "copyWithin" | "splice"
            ) && matches!(transparent_codegen_type(element), Type::Str)
            {
                match object.kind() {
                    ExprKind::Ident(name) => self
                        .async_frame_string_array_ownership(name)
                        .map(|ownership| (name.as_str(), ownership)),
                    _ => None,
                }
            } else {
                None
            };
        let owned_object_string_array = matches!(transparent_codegen_type(element), Type::Str)
            && tyrus_core::ast::place_root_ident(object)
                .is_some_and(|name| self.async_frame_owns_value(name));
        // The synchronous counterpart of `async_owned_string_array`: a
        // `string[]` local whose ownership mode is tracked at run time by
        // `string_array_ownership`. Mutating one promotes it to mode `2` first,
        // so every element it holds afterwards is an allocation the array owns,
        // which is what lets the mutation run in its owned-string form and
        // what lets scope exit release the whole array.
        //
        // Before this, a mutation outside an async frame copied the argument's
        // 8 raw pointer bytes into the array and left ownership untouched, so a
        // freshly computed element (`parts.push("item-" + i.toString())`) was
        // released as an ordinary statement temporary right after the call and
        // the array kept a dangling pointer, a use-after-free that read
        // recycled heap bytes and segfaulted in `strlen` once anything walked
        // the element later.
        // `pop`/`shift` normalize for a different reason than the others: they
        // hand an element *out* of the array, and the caller can only be given
        // ownership of it if it is an allocation rather than one of the
        // literal's `.rodata` pointers. Promoting first makes the removal
        // uniform, so the result is always the caller's to release.
        let sync_tracked_string_array =
            if matches!(
                method,
                "push" | "unshift" | "fill" | "copyWithin" | "splice" | "pop" | "shift"
            ) && matches!(transparent_codegen_type(element), Type::Str)
                && async_owned_string_array.is_none()
                && !owned_object_string_array
            {
                match object.kind() {
                    ExprKind::Ident(name) => self
                        .string_array_ownership_slot(name)
                        .map(|mode_slot| (name.clone(), mode_slot)),
                    _ => None,
                }
            } else {
                None
            };
        if let Some((name, mode_slot)) = &sync_tracked_string_array {
            let function = self
                .builder
                .get_insert_block()
                .and_then(|block| block.get_parent())
                .ok_or("internal: string-array mutation outside function")?;
            self.normalize_string_array_for_mutation(
                function,
                name,
                array_slot,
                *mode_slot,
                &array_type,
            )?;
        }
        let owns_string_elements = async_owned_string_array.is_some()
            || owned_object_string_array
            || sync_tracked_string_array.is_some();
        // `push`/`unshift` specifically may widen further, to a receiver this
        // function cannot prove anything about at all, an object field
        // (`bucket.labels.push(...)`, whose `object` is a `FieldAccess`, not an
        // `Ident`, so none of the three checks above ever match it) chief among
        // them. Appending is always safe to store as a clone regardless of
        // proof, because it can only ever add a new slot, never free an
        // element already in the array, which is the one thing an unproven
        // receiver could make unsafe (freeing a `.rodata` pointer). `fill`,
        // `splice`, `copyWithin`, `pop` and `shift` all free or hand out an
        // *existing* element and must keep using the narrower, proven
        // `owns_string_elements` above.
        let appends_owned_string_elements =
            owns_string_elements || matches!(transparent_codegen_type(element), Type::Str);
        if let Some((name, ownership)) = async_owned_string_array {
            let function = self
                .builder
                .get_insert_block()
                .and_then(|block| block.get_parent())
                .ok_or("internal: async string-array mutation outside function")?;
            self.normalize_async_string_array_for_mutation(
                function,
                name,
                array_slot,
                ownership,
                &array_type,
            )?;
        }

        let value_pointer = |this: &mut Self, value: &Expr| -> Result<PointerValue<'ctx>, String> {
            let slot = this
                .entry_alloca(this.llvm_type(element), "array_method_value")
                .unwrap();
            let value = this.emit_expr_as(value, element)?;
            this.builder.build_store(slot, value).unwrap();
            Ok(slot)
        };

        let result = match method {
            "push" | "unshift" => {
                let owns_string_elements = appends_owned_string_elements;
                let symbol = if owns_string_elements {
                    format!("tyrus_array_{method}_owned_string")
                } else {
                    format!("tyrus_array_{method}")
                };
                let params = if owns_string_elements {
                    vec![pointer.into(), self.string_abi_type()]
                } else {
                    vec![pointer.into(), pointer.into(), i64_type.into()]
                };
                let function = self.declare_libc_fn(&symbol, &params, Some(i64_type.into()));
                let mut result = self.array_length_from_slot(array_slot, llvm_array_type);
                let values: Box<dyn Iterator<Item = &Expr>> = if method == "unshift" {
                    Box::new(args.iter().rev())
                } else {
                    Box::new(args.iter())
                };
                for source_expression in values {
                    // An owned string element is passed by value; anything else
                    // is copied from a stack slot by size, so the two paths
                    // build different argument lists.
                    let appended = if owns_string_elements {
                        Some(
                            self.emit_expr_as(source_expression, element)?
                                .into_struct_value(),
                        )
                    } else {
                        None
                    };
                    let arguments = match appended {
                        Some(value) => vec![array_slot.into(), value.into()],
                        None => vec![
                            array_slot.into(),
                            value_pointer(self, source_expression)?.into(),
                            element_size.into(),
                        ],
                    };
                    result = self
                        .builder
                        .build_call(function, &arguments, "array_length")
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap()
                        .into_int_value();
                    self.emit_abort_if_negative(result, method, "array.method")?;
                    if let Some(value) = appended {
                        self.emit_async_cleanup_source_expression(
                            value.into(),
                            element,
                            source_expression,
                        )?;
                    }
                }
                Ok(result.into())
            }
            "pop" | "shift" => {
                let function = self.declare_libc_fn(
                    &format!("tyrus_array_{method}"),
                    &[pointer.into(), i64_type.into()],
                    Some(pointer.into()),
                );
                let removed = self
                    .builder
                    .build_call(
                        function,
                        &[array_slot.into(), element_size.into()],
                        "array_removed_element",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .ok_or_else(|| format!("internal: array.{method} returned void"))?;
                Ok(removed)
            }
            "splice" => {
                let start = self.emit_expr_as(&args[0], &Type::I64)?.into_int_value();
                let length = self.array_length_from_slot(array_slot, llvm_array_type);
                let delete_count = if args.len() > 1 {
                    self.emit_expr_as(&args[1], &Type::I64)?.into_int_value()
                } else {
                    length
                };
                let inserted_value = self.emit_array_literal(&args[2..], element)?;
                let inserted_slot = self
                    .entry_alloca(llvm_array_type, "array_splice_inserted")
                    .unwrap();
                self.builder
                    .build_store(inserted_slot, inserted_value)
                    .unwrap();
                let inserted_data = self
                    .builder
                    .build_extract_value(
                        inserted_value.into_struct_value(),
                        0,
                        "array_splice_inserted_data",
                    )
                    .unwrap()
                    .into_pointer_value();
                let output = self
                    .entry_alloca(llvm_array_type, "array_splice_removed")
                    .unwrap();
                let owned_string = owns_string_elements;
                let function = if owned_string {
                    self.declare_libc_fn(
                        "tyrus_array_splice_owned_strings",
                        &[
                            pointer.into(),
                            i64_type.into(),
                            i64_type.into(),
                            pointer.into(),
                            i64_type.into(),
                            pointer.into(),
                        ],
                        Some(i32_type.into()),
                    )
                } else {
                    self.declare_libc_fn(
                        "tyrus_array_splice",
                        &[
                            pointer.into(),
                            i64_type.into(),
                            i64_type.into(),
                            pointer.into(),
                            i64_type.into(),
                            i64_type.into(),
                            pointer.into(),
                        ],
                        Some(i32_type.into()),
                    )
                };
                let mut arguments = vec![
                    array_slot.into(),
                    start.into(),
                    delete_count.into(),
                    inserted_data.into(),
                    i64_type
                        .const_int(args.len().saturating_sub(2) as u64, false)
                        .into(),
                ];
                if !owned_string {
                    arguments.push(element_size.into());
                }
                arguments.push(output.into());
                let status = self
                    .builder
                    .build_call(function, &arguments, "array_splice")
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                self.emit_abort_if_negative(status, "splice", "array.splice")?;
                // The runtime *clones* what it inserts (`clone_owned`), so the
                // temporary array built for the inserted elements is still owned
                // here. Releasing it is the generic pending-owned-native-result
                // cleanup's job: one call on the header releases every element
                // and frees the buffer. This branch used to do its own version of
                // the same work, and both ran, the generic one then walked a
                // buffer this one had already freed.
                self.builder
                    .build_load(llvm_array_type, output, "array_splice_result")
                    .map_err(|error| error.to_string())
            }
            // `a.equals(b)`: same length, same elements in the same order,
            // through the runtime helper that answers `includes` and `indexOf`,
            // so element equality means one thing across the language.
            "equals" => {
                let other = self.emit_expr_as(&args[0], &Type::Array(Box::new(element.clone())))?;
                let other_slot = self.entry_alloca(llvm_array_type, "array_equals_other")?;
                self.builder
                    .build_store(other_slot, other)
                    .map_err(|error| error.to_string())?;
                let function = self.declare_libc_fn(
                    "tyrus_array_equals",
                    &[
                        pointer.into(),
                        pointer.into(),
                        i64_type.into(),
                        i32_type.into(),
                    ],
                    Some(self.context.bool_type().into()),
                );
                Ok(self
                    .builder
                    .build_call(
                        function,
                        &[
                            array_slot.into(),
                            other_slot.into(),
                            element_size.into(),
                            i32_type
                                .const_int(self.array_element_kind(element), false)
                                .into(),
                        ],
                        "array_equals",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap())
            }
            "includes" | "indexOf" | "lastIndexOf" => {
                let value = value_pointer(self, &args[0])?;
                let function = self.declare_libc_fn(
                    "tyrus_array_index_of",
                    &[
                        pointer.into(),
                        pointer.into(),
                        i64_type.into(),
                        i32_type.into(),
                        self.context.bool_type().into(),
                    ],
                    Some(i64_type.into()),
                );
                let index = self
                    .builder
                    .build_call(
                        function,
                        &[
                            array_slot.into(),
                            value.into(),
                            element_size.into(),
                            i32_type
                                .const_int(self.array_element_kind(element), false)
                                .into(),
                            self.context
                                .bool_type()
                                .const_int((method == "lastIndexOf") as u64, false)
                                .into(),
                        ],
                        "array_index_of",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                if method == "includes" {
                    Ok(self
                        .builder
                        .build_int_compare(
                            IntPredicate::NE,
                            index,
                            i64_type.const_int(u64::MAX, true),
                            "array_includes",
                        )
                        .unwrap()
                        .into())
                } else {
                    Ok(index.into())
                }
            }
            "reverse" | "fill" | "copyWithin" => {
                let symbol = format!(
                    "tyrus_array_{}",
                    if method == "copyWithin" {
                        "copy_within"
                    } else {
                        method
                    }
                );
                let result = if method == "reverse" {
                    let function = self.declare_libc_fn(
                        &symbol,
                        &[pointer.into(), i64_type.into()],
                        Some(i32_type.into()),
                    );
                    self.builder.build_call(
                        function,
                        &[array_slot.into(), element_size.into()],
                        "array_mutation",
                    )
                } else if method == "fill" {
                    let owned_string = owns_string_elements;
                    // An owned string fill value travels by value; every other
                    // element type is read from a stack slot.
                    let filled = if owned_string {
                        Some(self.emit_expr_as(&args[0], element)?.into_struct_value())
                    } else {
                        None
                    };
                    let value: BasicMetadataValueEnum<'ctx> = match filled {
                        Some(value) => value.into(),
                        None => value_pointer(self, &args[0])?.into(),
                    };
                    let length = self.array_length_from_slot(array_slot, llvm_array_type);
                    let start = if args.len() > 1 {
                        self.emit_expr_as(&args[1], &Type::I64)?.into_int_value()
                    } else {
                        i64_type.const_zero()
                    };
                    let end = if args.len() > 2 {
                        self.emit_expr_as(&args[2], &Type::I64)?.into_int_value()
                    } else {
                        length
                    };
                    let function = if owned_string {
                        self.declare_libc_fn(
                            "tyrus_array_fill_owned_string",
                            &[
                                pointer.into(),
                                self.string_abi_type(),
                                i64_type.into(),
                                i64_type.into(),
                            ],
                            Some(i32_type.into()),
                        )
                    } else {
                        self.declare_libc_fn(
                            &symbol,
                            &[
                                pointer.into(),
                                pointer.into(),
                                i64_type.into(),
                                i64_type.into(),
                                i64_type.into(),
                            ],
                            Some(i32_type.into()),
                        )
                    };
                    let mut arguments = vec![array_slot.into(), value, start.into(), end.into()];
                    if !owned_string {
                        arguments.push(element_size.into());
                    }
                    let result = self
                        .builder
                        .build_call(function, &arguments, "array_mutation");
                    if let Some(filled) = filled {
                        self.emit_async_cleanup_source_expression(
                            filled.into(),
                            element,
                            &args[0],
                        )?;
                    }
                    result
                } else {
                    let length = self.array_length_from_slot(array_slot, llvm_array_type);
                    let target = self.emit_expr_as(&args[0], &Type::I64)?.into_int_value();
                    let start = self.emit_expr_as(&args[1], &Type::I64)?.into_int_value();
                    let end = if args.len() > 2 {
                        self.emit_expr_as(&args[2], &Type::I64)?.into_int_value()
                    } else {
                        length
                    };
                    let owned_string = owns_string_elements;
                    let function = if owned_string {
                        self.declare_libc_fn(
                            "tyrus_array_copy_within_owned_strings",
                            &[
                                pointer.into(),
                                i64_type.into(),
                                i64_type.into(),
                                i64_type.into(),
                            ],
                            Some(i32_type.into()),
                        )
                    } else {
                        self.declare_libc_fn(
                            &symbol,
                            &[
                                pointer.into(),
                                i64_type.into(),
                                i64_type.into(),
                                i64_type.into(),
                                i64_type.into(),
                            ],
                            Some(i32_type.into()),
                        )
                    };
                    let mut arguments =
                        vec![array_slot.into(), target.into(), start.into(), end.into()];
                    if !owned_string {
                        arguments.push(element_size.into());
                    }
                    self.builder
                        .build_call(function, &arguments, "array_mutation")
                };
                let result = result
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                self.emit_abort_if_negative(result, method, "array.method")?;
                self.builder
                    .build_load(llvm_array_type, array_slot, "array_result")
                    .map_err(|error| error.to_string())
            }
            "rotate" => self.emit_array_rotate(array_slot, llvm_array_type, element, &args[0]),
            "at" | "random" => {
                let index = if method == "at" {
                    self.emit_expr_as(&args[0], &Type::I64)?.into_int_value()
                } else {
                    let length = self.array_length_from_slot(array_slot, llvm_array_type);
                    let random_index = self.declare_libc_fn(
                        "tyrus_array_random_index",
                        &[i64_type.into()],
                        Some(i64_type.into()),
                    );
                    self.builder
                        .build_call(random_index, &[length.into()], "array_random_index")
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap()
                        .into_int_value()
                };
                let function = self.declare_libc_fn(
                    "tyrus_array_at",
                    &[pointer.into(), i64_type.into(), i64_type.into()],
                    Some(pointer.into()),
                );
                let result = self
                    .builder
                    .build_call(
                        function,
                        &[array_slot.into(), index.into(), element_size.into()],
                        "array_at",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .ok_or_else(|| "internal: array.at returned void".to_string())?;
                if method == "at" {
                    Ok(result)
                } else {
                    let pointer = result.into_pointer_value();
                    let function = self
                        .builder
                        .get_insert_block()
                        .and_then(|block| block.get_parent())
                        .ok_or("internal: array.random outside function")?;
                    let failure = self
                        .context
                        .append_basic_block(function, "array_random_empty");
                    let present = self
                        .context
                        .append_basic_block(function, "array_random_present");
                    let empty = self
                        .builder
                        .build_is_null(pointer, "array_random_is_empty")
                        .unwrap();
                    self.builder
                        .build_conditional_branch(empty, failure, present)
                        .unwrap();
                    self.builder.position_at_end(failure);
                    self.emit_runtime_panic(
                        "tyrus runtime error: cannot select a random element from an empty array",
                    );
                    self.builder.position_at_end(present);
                    let value = self
                        .builder
                        .build_load(self.llvm_type(element), pointer, "array_random_value")
                        .map_err(|error| error.to_string())?;
                    if matches!(transparent_codegen_type(element), Type::Str) {
                        Ok(self.emit_string_clone(
                            value.into_struct_value(),
                            "array_random_string_clone",
                        )?)
                    } else {
                        Ok(value)
                    }
                }
            }
            "shuffle" | "sample" => {
                let output = self
                    .entry_alloca(llvm_array_type, "array_random_output")
                    .unwrap();
                let status = if method == "shuffle" {
                    let function = self.declare_libc_fn(
                        "tyrus_array_shuffle",
                        &[pointer.into(), i64_type.into(), pointer.into()],
                        Some(i32_type.into()),
                    );
                    self.builder.build_call(
                        function,
                        &[array_slot.into(), element_size.into(), output.into()],
                        "array_shuffle",
                    )
                } else {
                    let count = self.emit_expr_as(&args[0], &Type::Usize)?.into_int_value();
                    let repeat = if args.len() == 1 {
                        i32_type.const_zero()
                    } else {
                        let ExprKind::ObjectLit(fields) = args[1].kind() else {
                            return Err(
                                "error: array.sample options must be an object literal".to_string()
                            );
                        };
                        match fields.iter().find(|(name, _)| name == "repeat") {
                            Some((_, value)) => {
                                let value = self.emit_expr_as(value, &Type::Bool)?.into_int_value();
                                self.builder
                                    .build_int_z_extend(value, i32_type, "array_sample_repeat")
                                    .map_err(|error| error.to_string())?
                            }
                            None => i32_type.const_zero(),
                        }
                    };
                    let function = self.declare_libc_fn(
                        "tyrus_array_sample",
                        &[
                            pointer.into(),
                            i64_type.into(),
                            i32_type.into(),
                            i64_type.into(),
                            pointer.into(),
                        ],
                        Some(i32_type.into()),
                    );
                    self.builder.build_call(
                        function,
                        &[
                            array_slot.into(),
                            count.into(),
                            repeat.into(),
                            element_size.into(),
                            output.into(),
                        ],
                        "array_sample",
                    )
                }
                .unwrap()
                .try_as_basic_value()
                .basic()
                .unwrap()
                .into_int_value();
                self.emit_abort_if_negative(status, method, "array.method")?;
                if !self.resolve_type(element).is_copy() {
                    let clone_element = self.emit_array_element_clone(element)?;
                    let own_elements = self.declare_libc_fn(
                        "tyrus_array_own_elements",
                        &[pointer.into(), i64_type.into(), pointer.into()],
                        Some(i32_type.into()),
                    );
                    let status = self
                        .builder
                        .build_call(
                            own_elements,
                            &[
                                output.into(),
                                element_size.into(),
                                clone_element.as_global_value().as_pointer_value().into(),
                            ],
                            "array_random_own_elements",
                        )
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap()
                        .into_int_value();
                    self.emit_abort_if_negative(status, method, "array.method")?;
                }
                self.builder
                    .build_load(llvm_array_type, output, "array_random_result")
                    .map_err(|error| error.to_string())
            }
            "first" | "last" => self.emit_array_extreme(
                array_slot,
                llvm_array_type,
                element,
                element_size,
                method == "last",
            ),
            "sum" | "product" => self.emit_array_numeric_reduction(
                array_slot,
                llvm_array_type,
                element,
                method == "product",
            ),
            "avg" => self.emit_array_average(array_slot, llvm_array_type, element),
            "sortBy" => {
                let view = self.functional_array_view(object)?;
                self.emit_keyed_sort(&view, args, false)
            }
            "sortedBy" => {
                let view = self.functional_array_view(object)?;
                self.emit_keyed_sort(&view, args, true)
            }
            "sumBy" => {
                let view = self.functional_array_view(object)?;
                self.emit_keyed_aggregate(&view, args, false)
            }
            "avgBy" => {
                let view = self.functional_array_view(object)?;
                self.emit_keyed_aggregate(&view, args, true)
            }
            "keys" => {
                let keys_array_type = self.llvm_type(&Type::Array(Box::new(Type::Usize)));
                let output = self
                    .entry_alloca(keys_array_type, "array_keys_out")
                    .unwrap();
                let function = self.declare_libc_fn(
                    "tyrus_array_keys",
                    &[pointer.into(), pointer.into()],
                    None,
                );
                self.builder
                    .build_call(function, &[array_slot.into(), output.into()], "array_keys")
                    .unwrap();
                self.builder
                    .build_load(keys_array_type, output, "array_keys_value")
                    .map_err(|error| error.to_string())
            }
            "entries" => self.emit_array_entries(array_slot, llvm_array_type, element),
            "slice" | "concat" | "toReversed" | "with" | "values" => {
                let output = self.entry_alloca(llvm_array_type, "array_output").unwrap();
                // A raw byte copy only duplicates each `string` pointer, never
                // the string it points to, the destination array still frees
                // its own elements at scope exit, so an aliased pointer (or,
                // for a literal source, a `.rodata` constant) gets freed
                // wrongly. Every element must be `strdup`ed instead; see
                // `tyrus_array_slice_owned_strings` in tyrus-runtime.
                let owned_string = matches!(transparent_codegen_type(element), Type::Str);
                let result = if method == "concat" {
                    let right_value = self.emit_expr_as(&args[0], &array_type)?;
                    let right = self
                        .entry_alloca(llvm_array_type, "array_concat_right")
                        .unwrap();
                    self.builder.build_store(right, right_value).unwrap();
                    let result = if owned_string {
                        let function = self.declare_libc_fn(
                            "tyrus_array_concat_owned_strings",
                            &[pointer.into(), pointer.into(), pointer.into()],
                            Some(i32_type.into()),
                        );
                        self.builder.build_call(
                            function,
                            &[array_slot.into(), right.into(), output.into()],
                            "array_copy",
                        )
                    } else {
                        let function = self.declare_libc_fn(
                            "tyrus_array_concat",
                            &[
                                pointer.into(),
                                pointer.into(),
                                i64_type.into(),
                                pointer.into(),
                            ],
                            Some(i32_type.into()),
                        );
                        self.builder.build_call(
                            function,
                            &[
                                array_slot.into(),
                                right.into(),
                                element_size.into(),
                                output.into(),
                            ],
                            "array_copy",
                        )
                    };
                    self.emit_async_cleanup_source_expression(right_value, &array_type, &args[0])?;
                    result
                } else if method == "with" {
                    let index = self.emit_expr_as(&args[0], &Type::I64)?.into_int_value();
                    if owned_string {
                        let source_value = self.emit_expr_as(&args[1], element)?;
                        let value = source_value.into_struct_value();
                        let function = self.declare_libc_fn(
                            "tyrus_array_with_owned_strings",
                            &[
                                pointer.into(),
                                i64_type.into(),
                                self.string_abi_type(),
                                pointer.into(),
                            ],
                            Some(i32_type.into()),
                        );
                        let result = self.builder.build_call(
                            function,
                            &[array_slot.into(), index.into(), value.into(), output.into()],
                            "array_copy",
                        );
                        self.emit_async_cleanup_source_expression(source_value, element, &args[1])?;
                        result
                    } else {
                        let value = value_pointer(self, &args[1])?;
                        let function = self.declare_libc_fn(
                            "tyrus_array_with",
                            &[
                                pointer.into(),
                                i64_type.into(),
                                pointer.into(),
                                i64_type.into(),
                                pointer.into(),
                            ],
                            Some(i32_type.into()),
                        );
                        self.builder.build_call(
                            function,
                            &[
                                array_slot.into(),
                                index.into(),
                                value.into(),
                                element_size.into(),
                                output.into(),
                            ],
                            "array_copy",
                        )
                    }
                } else {
                    let length = self.array_length_from_slot(array_slot, llvm_array_type);
                    let start = if method == "toReversed" || args.is_empty() {
                        i64_type.const_zero()
                    } else {
                        self.emit_expr_as(&args[0], &Type::I64)?.into_int_value()
                    };
                    let end = if method == "toReversed" || args.len() < 2 {
                        length
                    } else {
                        self.emit_expr_as(&args[1], &Type::I64)?.into_int_value()
                    };
                    if owned_string {
                        let function = self.declare_libc_fn(
                            "tyrus_array_slice_owned_strings",
                            &[
                                pointer.into(),
                                i64_type.into(),
                                i64_type.into(),
                                pointer.into(),
                            ],
                            Some(i32_type.into()),
                        );
                        self.builder.build_call(
                            function,
                            &[array_slot.into(), start.into(), end.into(), output.into()],
                            "array_copy",
                        )
                    } else {
                        let function = self.declare_libc_fn(
                            "tyrus_array_slice",
                            &[
                                pointer.into(),
                                i64_type.into(),
                                i64_type.into(),
                                i64_type.into(),
                                pointer.into(),
                            ],
                            Some(i32_type.into()),
                        );
                        self.builder.build_call(
                            function,
                            &[
                                array_slot.into(),
                                start.into(),
                                end.into(),
                                element_size.into(),
                                output.into(),
                            ],
                            "array_copy",
                        )
                    }
                };
                let result = result
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                self.emit_abort_if_negative(result, method, "array.method")?;
                // The helpers above copy bytes. For an element that owns memory
                // (an inner array, a struct holding a `string`) that copies
                // the pointer and leaves both arrays sharing one allocation,
                // which each of them frees at scope exit. `string` elements have
                // their own duplicating helpers (`owned_string` above); every
                // other owning element is given its own copy here.
                if !owned_string && !self.resolve_type(element).is_copy() {
                    let clone_element = self.emit_array_element_clone(element)?;
                    let own_elements = self.declare_libc_fn(
                        "tyrus_array_own_elements",
                        // `u64` on both targets, like every array element size.
                        &[
                            pointer.into(),
                            self.context.i64_type().into(),
                            pointer.into(),
                        ],
                        Some(i32_type.into()),
                    );
                    let status = self
                        .builder
                        .build_call(
                            own_elements,
                            &[
                                output.into(),
                                element_size.into(),
                                clone_element.as_global_value().as_pointer_value().into(),
                            ],
                            "array_own_elements",
                        )
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap()
                        .into_int_value();
                    self.emit_abort_if_negative(status, method, "array.method")?;
                }
                if method == "toReversed" {
                    let reverse = self.declare_libc_fn(
                        "tyrus_array_reverse",
                        &[pointer.into(), i64_type.into()],
                        Some(i32_type.into()),
                    );
                    self.builder
                        .build_call(
                            reverse,
                            &[output.into(), element_size.into()],
                            "array_reverse",
                        )
                        .unwrap();
                }
                self.builder
                    .build_load(llvm_array_type, output, "array_result")
                    .map_err(|error| error.to_string())
            }
            "splitAt" => {
                let length = self.array_length_from_slot(array_slot, llvm_array_type);
                let index = self.emit_expr_as(&args[0], &Type::I64)?.into_int_value();
                self.emit_split_at_bounds_check(index, length)?;
                let owned_string = matches!(transparent_codegen_type(element), Type::Str);
                let left_output = self
                    .entry_alloca(llvm_array_type, "array_split_left")
                    .unwrap();
                let left_result = self.emit_array_slice_into(
                    array_slot,
                    left_output,
                    i64_type.const_zero(),
                    index,
                    element_size,
                    owned_string,
                )?;
                self.emit_abort_if_negative(left_result, method, "array.method")?;
                let right_output = self
                    .entry_alloca(llvm_array_type, "array_split_right")
                    .unwrap();
                let right_result = self.emit_array_slice_into(
                    array_slot,
                    right_output,
                    index,
                    length,
                    element_size,
                    owned_string,
                )?;
                self.emit_abort_if_negative(right_result, method, "array.method")?;
                let left_value = self
                    .builder
                    .build_load(llvm_array_type, left_output, "array_split_left_value")
                    .unwrap();
                let right_value = self
                    .builder
                    .build_load(llvm_array_type, right_output, "array_split_right_value")
                    .unwrap();
                let tuple_ty = Type::Tuple(vec![array_type.clone(), array_type.clone()]);
                let tuple_llvm = self.llvm_type(&tuple_ty).into_struct_type();
                let tuple = tuple_llvm.get_undef();
                let tuple = self
                    .builder
                    .build_insert_value(tuple, left_value, 0, "array_split_tuple")
                    .map_err(|error| error.to_string())?;
                let tuple = self
                    .builder
                    .build_insert_value(tuple, right_value, 1, "array_split_tuple")
                    .map_err(|error| error.to_string())?;
                Ok(tuple.into_struct_value().into())
            }
            "join" => {
                let separator = if args.is_empty() {
                    self.const_string_abi(",", "array_join_separator")
                        .into_struct_value()
                } else {
                    self.emit_expr_as(&args[0], &Type::Str)?.into_struct_value()
                };
                let function = self.declare_libc_fn(
                    "tyrus_array_join",
                    &[pointer.into(), self.string_abi_type()],
                    Some(self.string_abi_type()),
                );
                Ok(self
                    .builder
                    .build_call(
                        function,
                        &[array_slot.into(), separator.into()],
                        "array_join",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap())
            }
            "toggle" => {
                let output = self
                    .entry_alloca(llvm_array_type, "array_toggle_out")
                    .unwrap();
                let item_value = value_pointer(self, &args[0])?;
                let has_key = args.len() > 1;
                let (key_offset, key_size) = if has_key {
                    match args[1].kind() {
                        ExprKind::StrLit(key) => {
                            let field_index =
                                self.struct_field_index(element, key).ok_or_else(|| {
                                    format!("error: `toggle` key `{key}` is not a field")
                                })?;
                            let field_type = self
                                .struct_field_type(element, key)
                                .expect("field index and field type must resolve together");
                            let llvm_field_type = self.llvm_type(&field_type);
                            let element_llvm_type = self.llvm_type(element);
                            let struct_type = match element_llvm_type {
                                BasicTypeEnum::StructType(s) => s,
                                _ => {
                                    return Err(
                                        "error: `toggle` key requires a struct element type"
                                            .to_string(),
                                    )
                                }
                            };
                            let offset_ptr = self
                                .builder
                                .build_struct_gep(
                                    struct_type,
                                    self.context
                                        .ptr_type(inkwell::AddressSpace::default())
                                        .const_null(),
                                    field_index as u32,
                                    "toggle_field_offset_ptr",
                                )
                                .map_err(|e| e.to_string())?;
                            let offset = self
                                .builder
                                .build_ptr_to_int(offset_ptr, i64_type, "toggle_field_offset")
                                .map_err(|e| e.to_string())?;
                            let size = llvm_field_type.size_of().ok_or_else(|| {
                                format!("error: `toggle` key field `{key}` has no fixed size")
                            })?;
                            (offset, size)
                        }
                        _ => unreachable!("type checker already validated key is a string literal"),
                    }
                } else {
                    (i64_type.const_zero(), i64_type.const_zero())
                };
                let element_kind = self.array_element_kind(element);
                let function = self.declare_libc_fn(
                    "tyrus_array_toggle",
                    &[
                        pointer.into(),
                        pointer.into(),
                        i64_type.into(),
                        i32_type.into(),
                        i64_type.into(),
                        i64_type.into(),
                        pointer.into(),
                    ],
                    Some(i32_type.into()),
                );
                let result = self
                    .builder
                    .build_call(
                        function,
                        &[
                            array_slot.into(),
                            item_value.into(),
                            element_size.into(),
                            i32_type.const_int(element_kind, false).into(),
                            key_offset.into(),
                            key_size.into(),
                            output.into(),
                        ],
                        "array_toggle",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                self.emit_abort_if_negative(result, method, "array.method")?;
                self.builder
                    .build_load(llvm_array_type, output, "array_toggle_result")
                    .map_err(|error| error.to_string())
            }
            "toggleAll" => {
                let output = self
                    .entry_alloca(llvm_array_type, "array_toggle_all_out")
                    .unwrap();
                let items_value = self.emit_expr_as(&args[0], &array_type)?;
                let items_alloca = self
                    .entry_alloca(llvm_array_type, "array_toggle_all_items")
                    .unwrap();
                self.builder.build_store(items_alloca, items_value).unwrap();
                let element_kind = self.array_element_kind(element);
                let function = self.declare_libc_fn(
                    "tyrus_array_toggle_all",
                    &[
                        pointer.into(),
                        pointer.into(),
                        i64_type.into(),
                        i32_type.into(),
                        pointer.into(),
                    ],
                    Some(i32_type.into()),
                );
                let result = self
                    .builder
                    .build_call(
                        function,
                        &[
                            array_slot.into(),
                            items_alloca.into(),
                            element_size.into(),
                            i32_type.const_int(element_kind, false).into(),
                            output.into(),
                        ],
                        "array_toggle_all",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                self.emit_abort_if_negative(result, method, "array.method")?;
                self.emit_async_cleanup_source_expression(items_value, &array_type, &args[0])?;
                self.builder
                    .build_load(llvm_array_type, output, "array_toggle_all_result")
                    .map_err(|error| error.to_string())
            }
            _ => Err(format!("error: unsupported array method `{method}`")),
        };
        if result.is_ok() {
            if let Some(receiver) = temporary_receiver {
                self.emit_async_cleanup_source_expression(receiver, &array_type, object)?;
            }
        }
        result
    }

    /// Return the first or last element as `T?` without calling the runtime.
    /// The optional representation is a nullable pointer to a boxed payload;
    /// only the box is owned because the source array remains unchanged.
    fn emit_array_extreme(
        &mut self,
        array_slot: PointerValue<'ctx>,
        llvm_array_type: BasicTypeEnum<'ctx>,
        element: &Type,
        element_size: IntValue<'ctx>,
        last: bool,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let _ = llvm_array_type;
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let i64_type = self.context.i64_type();
        let array = self
            .builder
            .build_load(
                self.llvm_type(&Type::Array(Box::new(element.clone()))),
                array_slot,
                "array_extreme",
            )
            .map_err(|error| error.to_string())?
            .into_struct_value();
        let data = self
            .builder
            .build_extract_value(array, 0, "array_extreme_data")
            .map_err(|error| error.to_string())?
            .into_pointer_value();
        let length = self
            .builder
            .build_extract_value(array, 1, "array_extreme_length")
            .map_err(|error| error.to_string())?
            .into_int_value();
        let result = self
            .builder
            .build_alloca(pointer, "array_extreme_result")
            .unwrap();
        self.builder
            .build_store(result, pointer.const_null())
            .unwrap();
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: array extreme outside function")?;
        let present = self
            .context
            .append_basic_block(function, "array_extreme.present");
        let done = self
            .context
            .append_basic_block(function, "array_extreme.done");
        let empty = self
            .builder
            .build_int_compare(
                IntPredicate::EQ,
                length,
                i64_type.const_zero(),
                "array_extreme_empty",
            )
            .unwrap();
        self.builder
            .build_conditional_branch(empty, done, present)
            .unwrap();
        self.builder.position_at_end(present);
        let index = if last {
            self.builder
                .build_int_sub(length, i64_type.const_int(1, false), "array_last_index")
                .unwrap()
        } else {
            i64_type.const_zero()
        };
        let element_pointer = unsafe {
            self.builder
                .build_gep(
                    self.llvm_type(element),
                    data,
                    &[index],
                    "array_extreme_element",
                )
                .unwrap()
        };
        let value = self
            .builder
            .build_load(
                self.llvm_type(element),
                element_pointer,
                "array_extreme_value",
            )
            .map_err(|error| error.to_string())?;
        let (malloc, size) = self.declare_malloc(element_size);
        let storage = self
            .builder
            .build_call(malloc, &[size.into()], "array_extreme_storage")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .ok_or("internal: array extreme malloc returned void")?
            .into_pointer_value();
        self.builder.build_store(storage, value).unwrap();
        self.builder.build_store(result, storage).unwrap();
        self.builder.build_unconditional_branch(done).unwrap();
        self.builder.position_at_end(done);
        self.builder
            .build_load(pointer, result, "array_extreme_result")
            .map_err(|error| error.to_string())
    }

    /// Emit a numeric reduction as a tight typed loop. The accumulator stays
    /// in the native element type, so this path has no callback, boxing,
    /// runtime dispatch or conversion overhead.
    fn emit_array_numeric_reduction(
        &mut self,
        array_slot: PointerValue<'ctx>,
        llvm_array_type: BasicTypeEnum<'ctx>,
        element: &Type,
        product: bool,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let array = self
            .builder
            .build_load(llvm_array_type, array_slot, "array_numeric_reduction")
            .map_err(|error| error.to_string())?
            .into_struct_value();
        let data = self
            .builder
            .build_extract_value(array, 0, "array_numeric_data")
            .map_err(|error| error.to_string())?
            .into_pointer_value();
        let length = self
            .builder
            .build_extract_value(array, 1, "array_numeric_length")
            .map_err(|error| error.to_string())?
            .into_int_value();
        let element_llvm = self.llvm_type(element);
        let accumulator = self
            .builder
            .build_alloca(element_llvm, "array_numeric_accumulator")
            .unwrap();
        let initial: BasicValueEnum<'ctx> = if element_llvm.is_float_type() {
            element_llvm
                .into_float_type()
                .const_float(if product { 1.0 } else { 0.0 })
                .into()
        } else {
            element_llvm
                .into_int_type()
                .const_int(if product { 1 } else { 0 }, false)
                .into()
        };
        self.builder.build_store(accumulator, initial).unwrap();
        let index = self
            .builder
            .build_alloca(self.context.i64_type(), "array_numeric_index")
            .unwrap();
        self.builder
            .build_store(index, self.context.i64_type().const_zero())
            .unwrap();
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: numeric array reduction outside function")?;
        let condition = self
            .context
            .append_basic_block(function, "array_numeric.condition");
        let body = self
            .context
            .append_basic_block(function, "array_numeric.body");
        let done = self
            .context
            .append_basic_block(function, "array_numeric.done");
        self.builder.build_unconditional_branch(condition).unwrap();
        self.builder.position_at_end(condition);
        let current_index = self
            .builder
            .build_load(self.context.i64_type(), index, "array_numeric_index_value")
            .unwrap()
            .into_int_value();
        let more = self
            .builder
            .build_int_compare(
                IntPredicate::ULT,
                current_index,
                length,
                "array_numeric_more",
            )
            .unwrap();
        self.builder
            .build_conditional_branch(more, body, done)
            .unwrap();
        self.builder.position_at_end(body);
        let element_pointer = unsafe {
            self.builder
                .build_gep(
                    element_llvm,
                    data,
                    &[current_index],
                    "array_numeric_element",
                )
                .unwrap()
        };
        let value = self
            .builder
            .build_load(element_llvm, element_pointer, "array_numeric_value")
            .map_err(|error| error.to_string())?;
        let current = self
            .builder
            .build_load(element_llvm, accumulator, "array_numeric_current")
            .map_err(|error| error.to_string())?;
        let next: BasicValueEnum<'ctx> = if element_llvm.is_float_type() {
            let result = if product {
                self.builder
                    .build_float_mul(
                        current.into_float_value(),
                        value.into_float_value(),
                        "array_product_next",
                    )
                    .unwrap()
            } else {
                self.builder
                    .build_float_add(
                        current.into_float_value(),
                        value.into_float_value(),
                        "array_sum_next",
                    )
                    .unwrap()
            };
            result.into()
        } else {
            let result = if product {
                self.builder
                    .build_int_mul(
                        current.into_int_value(),
                        value.into_int_value(),
                        "array_product_next",
                    )
                    .unwrap()
            } else {
                self.builder
                    .build_int_add(
                        current.into_int_value(),
                        value.into_int_value(),
                        "array_sum_next",
                    )
                    .unwrap()
            };
            result.into()
        };
        self.builder.build_store(accumulator, next).unwrap();
        let next_index = self
            .builder
            .build_int_add(
                current_index,
                self.context.i64_type().const_int(1, false),
                "array_numeric_next",
            )
            .unwrap();
        self.builder.build_store(index, next_index).unwrap();
        self.builder.build_unconditional_branch(condition).unwrap();
        self.builder.position_at_end(done);
        self.builder
            .build_load(element_llvm, accumulator, "array_numeric_result")
            .map_err(|error| error.to_string())
    }

    /// Compute an average in the widest floating representation required by
    /// the element type and box only the present result. Empty arrays return a
    /// null optional pointer without performing a division.
    fn emit_array_average(
        &mut self,
        array_slot: PointerValue<'ctx>,
        llvm_array_type: BasicTypeEnum<'ctx>,
        element: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let array = self
            .builder
            .build_load(llvm_array_type, array_slot, "array_average")
            .map_err(|error| error.to_string())?
            .into_struct_value();
        let data = self
            .builder
            .build_extract_value(array, 0, "array_average_data")
            .map_err(|error| error.to_string())?
            .into_pointer_value();
        let length = self
            .builder
            .build_extract_value(array, 1, "array_average_length")
            .map_err(|error| error.to_string())?
            .into_int_value();
        let result_pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let output_type = if matches!(transparent_codegen_type(element), Type::F128) {
            self.context.f128_type()
        } else {
            self.context.f64_type()
        };
        let result = self
            .builder
            .build_alloca(result_pointer, "array_average_result")
            .unwrap();
        self.builder
            .build_store(result, result_pointer.const_null())
            .unwrap();
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: array average outside function")?;
        let empty = self
            .context
            .append_basic_block(function, "array_average.empty");
        let present = self
            .context
            .append_basic_block(function, "array_average.present");
        let condition = self
            .context
            .append_basic_block(function, "array_average.condition");
        let body = self
            .context
            .append_basic_block(function, "array_average.body");
        let finish_value = self
            .context
            .append_basic_block(function, "array_average.finish_value");
        let done = self
            .context
            .append_basic_block(function, "array_average.done");
        let is_empty = self
            .builder
            .build_int_compare(
                IntPredicate::EQ,
                length,
                self.context.i64_type().const_zero(),
                "array_average_empty",
            )
            .unwrap();
        self.builder
            .build_conditional_branch(is_empty, empty, present)
            .unwrap();
        self.builder.position_at_end(empty);
        self.builder.build_unconditional_branch(done).unwrap();
        self.builder.position_at_end(present);
        let accumulator = self
            .builder
            .build_alloca(output_type, "array_average_accumulator")
            .unwrap();
        self.builder
            .build_store(accumulator, output_type.const_zero())
            .unwrap();
        let index = self
            .builder
            .build_alloca(self.context.i64_type(), "array_average_index")
            .unwrap();
        self.builder
            .build_store(index, self.context.i64_type().const_zero())
            .unwrap();
        self.builder.build_unconditional_branch(condition).unwrap();
        self.builder.position_at_end(condition);
        let current_index = self
            .builder
            .build_load(self.context.i64_type(), index, "array_average_index_value")
            .unwrap()
            .into_int_value();
        let more = self
            .builder
            .build_int_compare(
                IntPredicate::ULT,
                current_index,
                length,
                "array_average_more",
            )
            .unwrap();
        self.builder
            .build_conditional_branch(more, body, finish_value)
            .unwrap();
        self.builder.position_at_end(body);
        let element_llvm = self.llvm_type(element);
        let element_pointer = unsafe {
            self.builder
                .build_gep(
                    element_llvm,
                    data,
                    &[current_index],
                    "array_average_element",
                )
                .unwrap()
        };
        let value = self
            .builder
            .build_load(element_llvm, element_pointer, "array_average_value")
            .map_err(|error| error.to_string())?;
        let value = match transparent_codegen_type(element) {
            ty if is_float_type(ty) => {
                let value = value.into_float_value();
                if output_type.get_bit_width() == value.get_type().get_bit_width() {
                    value
                } else {
                    self.builder
                        .build_float_ext(value, output_type, "array_average_promote")
                        .unwrap()
                }
            }
            ty if is_unsigned_int_type(ty) => self
                .builder
                .build_unsigned_int_to_float(
                    value.into_int_value(),
                    output_type,
                    "array_average_convert",
                )
                .unwrap(),
            ty if is_integer_type(ty) => self
                .builder
                .build_signed_int_to_float(
                    value.into_int_value(),
                    output_type,
                    "array_average_convert",
                )
                .unwrap(),
            _ => {
                return Err(format!(
                    "error: array average is not supported for `{element}`"
                ));
            }
        };
        let current = self
            .builder
            .build_load(output_type, accumulator, "array_average_current")
            .unwrap()
            .into_float_value();
        let next = self
            .builder
            .build_float_add(current, value, "array_average_sum")
            .unwrap();
        self.builder.build_store(accumulator, next).unwrap();
        let next_index = self
            .builder
            .build_int_add(
                current_index,
                self.context.i64_type().const_int(1, false),
                "array_average_next",
            )
            .unwrap();
        self.builder.build_store(index, next_index).unwrap();
        self.builder.build_unconditional_branch(condition).unwrap();
        self.builder.position_at_end(finish_value);
        let total = self
            .builder
            .build_load(output_type, accumulator, "array_average_total")
            .unwrap()
            .into_float_value();
        let count = self
            .builder
            .build_unsigned_int_to_float(length, output_type, "array_average_count")
            .unwrap();
        let average = self
            .builder
            .build_float_div(total, count, "array_average_value")
            .unwrap();
        let (malloc, size) = self.declare_malloc(output_type.size_of());
        let storage = self
            .builder
            .build_call(malloc, &[size.into()], "array_average_storage")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .ok_or("internal: array average malloc returned void")?
            .into_pointer_value();
        self.builder.build_store(storage, average).unwrap();
        self.builder.build_store(result, storage).unwrap();
        self.builder.build_unconditional_branch(done).unwrap();
        self.builder.position_at_end(done);
        self.builder
            .build_load(result_pointer, result, "array_average_result_value")
            .map_err(|error| error.to_string())
    }

    /// Rotate an array in place with three reversals. This emits no allocation
    /// and uses only stack temporaries for indices and one element swap.
    fn emit_array_rotate(
        &mut self,
        array_slot: PointerValue<'ctx>,
        llvm_array_type: BasicTypeEnum<'ctx>,
        element: &Type,
        amount_expr: &Expr,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let array = self
            .builder
            .build_load(llvm_array_type, array_slot, "array_rotate")
            .map_err(|error| error.to_string())?
            .into_struct_value();
        let data = self
            .builder
            .build_extract_value(array, 0, "array_rotate_data")
            .map_err(|error| error.to_string())?
            .into_pointer_value();
        let length = self
            .builder
            .build_extract_value(array, 1, "array_rotate_length")
            .map_err(|error| error.to_string())?
            .into_int_value();
        let amount = self.emit_expr_as(amount_expr, &Type::I64)?.into_int_value();
        let i64_type = self.context.i64_type();
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: array rotation outside function")?;
        let skip = self
            .context
            .append_basic_block(function, "array_rotate.skip");
        let normalize = self
            .context
            .append_basic_block(function, "array_rotate.normalize");
        let rotate = self
            .context
            .append_basic_block(function, "array_rotate.body");
        let finish = self
            .context
            .append_basic_block(function, "array_rotate.done");
        let small = self
            .builder
            .build_int_compare(
                IntPredicate::ULE,
                length,
                i64_type.const_int(1, false),
                "array_rotate_small",
            )
            .unwrap();
        self.builder
            .build_conditional_branch(small, skip, normalize)
            .unwrap();
        self.builder.position_at_end(skip);
        self.builder.build_unconditional_branch(finish).unwrap();
        self.builder.position_at_end(normalize);
        let remainder = self
            .builder
            .build_int_signed_rem(amount, length, "array_rotate_remainder")
            .unwrap();
        let negative = self
            .builder
            .build_int_compare(
                IntPredicate::SLT,
                remainder,
                i64_type.const_zero(),
                "array_rotate_negative",
            )
            .unwrap();
        let positive_remainder = self
            .builder
            .build_int_add(remainder, length, "array_rotate_positive_remainder")
            .unwrap();
        let normalized = self
            .builder
            .build_select(
                negative,
                positive_remainder,
                remainder,
                "array_rotate_amount",
            )
            .unwrap()
            .into_int_value();
        let no_rotation = self
            .builder
            .build_int_compare(
                IntPredicate::EQ,
                normalized,
                i64_type.const_zero(),
                "array_rotate_noop",
            )
            .unwrap();
        self.builder
            .build_conditional_branch(no_rotation, finish, rotate)
            .unwrap();
        self.builder.position_at_end(rotate);
        self.emit_array_reverse_range(
            data,
            element,
            i64_type.const_zero(),
            normalized,
            "array_rotate.first",
        )?;
        self.emit_array_reverse_range(data, element, normalized, length, "array_rotate.second")?;
        self.emit_array_reverse_range(
            data,
            element,
            i64_type.const_zero(),
            length,
            "array_rotate.final",
        )?;
        self.builder.build_unconditional_branch(finish).unwrap();
        self.builder.position_at_end(finish);
        self.builder
            .build_load(llvm_array_type, array_slot, "array_rotate_result")
            .map_err(|error| error.to_string())
    }

    fn emit_array_reverse_range(
        &mut self,
        data: PointerValue<'ctx>,
        element: &Type,
        start: IntValue<'ctx>,
        end: IntValue<'ctx>,
        _name: &str,
    ) -> Result<(), String> {
        let i64_type = self.context.i64_type();
        let element_llvm = self.llvm_type(element);
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: array reverse range outside function")?;
        let left = self
            .builder
            .build_alloca(i64_type, "array_rotate_left")
            .unwrap();
        let right = self
            .builder
            .build_alloca(i64_type, "array_rotate_right")
            .unwrap();
        let temporary = self
            .builder
            .build_alloca(element_llvm, "array_rotate_temporary")
            .unwrap();
        self.builder.build_store(left, start).unwrap();
        let last = self
            .builder
            .build_int_sub(end, i64_type.const_int(1, false), "array_rotate_last")
            .unwrap();
        self.builder.build_store(right, last).unwrap();
        let condition = self
            .context
            .append_basic_block(function, "array_rotate.reverse.condition");
        let body = self
            .context
            .append_basic_block(function, "array_rotate.reverse.body");
        let done = self
            .context
            .append_basic_block(function, "array_rotate.reverse.done");
        self.builder.build_unconditional_branch(condition).unwrap();
        self.builder.position_at_end(condition);
        let left_value = self
            .builder
            .build_load(i64_type, left, "array_rotate_left_value")
            .unwrap()
            .into_int_value();
        let right_value = self
            .builder
            .build_load(i64_type, right, "array_rotate_right_value")
            .unwrap()
            .into_int_value();
        let continue_loop = self
            .builder
            .build_int_compare(
                IntPredicate::ULT,
                left_value,
                right_value,
                "array_rotate_continue",
            )
            .unwrap();
        self.builder
            .build_conditional_branch(continue_loop, body, done)
            .unwrap();
        self.builder.position_at_end(body);
        let left_pointer = unsafe {
            self.builder
                .build_gep(
                    element_llvm,
                    data,
                    &[left_value],
                    "array_rotate_left_pointer",
                )
                .unwrap()
        };
        let right_pointer = unsafe {
            self.builder
                .build_gep(
                    element_llvm,
                    data,
                    &[right_value],
                    "array_rotate_right_pointer",
                )
                .unwrap()
        };
        let left_element = self
            .builder
            .build_load(element_llvm, left_pointer, "array_rotate_left_element")
            .map_err(|error| error.to_string())?;
        let right_element = self
            .builder
            .build_load(element_llvm, right_pointer, "array_rotate_right_element")
            .map_err(|error| error.to_string())?;
        self.builder.build_store(temporary, left_element).unwrap();
        self.builder
            .build_store(left_pointer, right_element)
            .unwrap();
        let temporary_value = self
            .builder
            .build_load(element_llvm, temporary, "array_rotate_temporary_value")
            .map_err(|error| error.to_string())?;
        self.builder
            .build_store(right_pointer, temporary_value)
            .unwrap();
        let next_left = self
            .builder
            .build_int_add(
                left_value,
                i64_type.const_int(1, false),
                "array_rotate_next_left",
            )
            .unwrap();
        let next_right = self
            .builder
            .build_int_sub(
                right_value,
                i64_type.const_int(1, false),
                "array_rotate_next_right",
            )
            .unwrap();
        self.builder.build_store(left, next_left).unwrap();
        self.builder.build_store(right, next_right).unwrap();
        self.builder.build_unconditional_branch(condition).unwrap();
        self.builder.position_at_end(done);
        Ok(())
    }

    /// Builds `[usize, T][]` by pairing each index with its element.
    fn emit_array_entries(
        &mut self,
        array_slot: PointerValue<'ctx>,
        array_type: BasicTypeEnum<'ctx>,
        element: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let usize_type = self.usize_type();
        let array = self
            .builder
            .build_load(array_type, array_slot, "entries_src")
            .unwrap()
            .into_struct_value();
        let data = self
            .builder
            .build_extract_value(array, 0, "entries_data")
            .unwrap()
            .into_pointer_value();
        let length = self
            .builder
            .build_extract_value(array, 1, "entries_len")
            .unwrap()
            .into_int_value();
        let element_llvm = self.llvm_type(element);
        let tuple_ty = Type::Tuple(vec![Type::Usize, element.clone()]);
        let tuple_llvm = self.llvm_type(&tuple_ty);
        let entry_size = tuple_llvm
            .size_of()
            .ok_or_else(|| "error: array entry type has no native size".to_string())?;
        let bytes = self
            .builder
            .build_int_mul(entry_size, length, "entries_bytes")
            .unwrap();
        let (malloc, bytes) = self.declare_malloc(bytes);
        let out_data = self
            .builder
            .build_call(malloc, &[bytes.into()], "entries_out")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();

        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or_else(|| "internal: entries loop outside a function".to_string())?;
        let index_slot = self.entry_alloca(usize_type, "entries_i").unwrap();
        self.builder
            .build_store(index_slot, usize_type.const_zero())
            .unwrap();
        let cond = self.context.append_basic_block(function, "aentries.cond");
        let body = self.context.append_basic_block(function, "aentries.body");
        let end = self.context.append_basic_block(function, "aentries.end");
        self.builder.build_unconditional_branch(cond).unwrap();

        self.builder.position_at_end(cond);
        let index = self
            .builder
            .build_load(usize_type, index_slot, "entries_idx")
            .unwrap()
            .into_int_value();
        let more = self
            .builder
            .build_int_compare(IntPredicate::ULT, index, length, "entries_more")
            .unwrap();
        self.builder
            .build_conditional_branch(more, body, end)
            .unwrap();

        self.builder.position_at_end(body);
        let element_slot = unsafe {
            self.builder
                .build_gep(element_llvm, data, &[index], "entries_elem_ptr")
                .unwrap()
        };
        let element_value = self
            .builder
            .build_load(element_llvm, element_slot, "entries_elem")
            .unwrap();
        let mut tuple = tuple_llvm.into_struct_type().get_undef();
        tuple = self
            .builder
            .build_insert_value(tuple, index, 0, "entries_tuple_i")
            .unwrap()
            .into_struct_value();
        tuple = self
            .builder
            .build_insert_value(tuple, element_value, 1, "entries_tuple_v")
            .unwrap()
            .into_struct_value();
        let dest = unsafe {
            self.builder
                .build_gep(tuple_llvm, out_data, &[index], "entries_dest")
                .unwrap()
        };
        self.builder.build_store(dest, tuple).unwrap();
        let next = self
            .builder
            .build_int_add(index, usize_type.const_int(1, false), "entries_next")
            .unwrap();
        self.builder.build_store(index_slot, next).unwrap();
        self.builder.build_unconditional_branch(cond).unwrap();

        self.builder.position_at_end(end);
        let out_type = self.llvm_type(&Type::Array(Box::new(tuple_ty)));
        let mut result = out_type.into_struct_type().get_undef();
        result = self
            .builder
            .build_insert_value(result, out_data, 0, "aentries_data")
            .unwrap()
            .into_struct_value();
        result = self
            .builder
            .build_insert_value(result, length, 1, "aentries_len")
            .unwrap()
            .into_struct_value();
        result = self
            .builder
            .build_insert_value(result, length, 2, "aentries_cap")
            .unwrap()
            .into_struct_value();
        Ok(result.into())
    }

    pub(super) fn array_length_from_slot(
        &self,
        slot: PointerValue<'ctx>,
        array_type: BasicTypeEnum<'ctx>,
    ) -> IntValue<'ctx> {
        self.builder
            .build_extract_value(
                self.builder
                    .build_load(array_type, slot, "array")
                    .unwrap()
                    .into_struct_value(),
                1,
                "array_length",
            )
            .unwrap()
            .into_int_value()
    }
}

/// A tuple exposed as a contiguous run of elements, produced by
/// [`Codegen::tuple_slice`]. `data` points at the tuple's stack slot, which is
/// already the first element, so the sequence operations reuse the array
/// lowering without allocating a buffer.
pub(super) struct TupleSlice<'ctx> {
    pub(super) data: PointerValue<'ctx>,
    pub(super) length: IntValue<'ctx>,
    pub(super) element_type: Type,
    pub(super) element_llvm: BasicTypeEnum<'ctx>,
}
