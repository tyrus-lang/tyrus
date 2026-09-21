use super::*;

impl<'ctx> Codegen<'ctx> {
    pub(crate) fn async_frame_slot(&self, name: &str) -> Option<(PointerValue<'ctx>, Type)> {
        self.async_frame_slots
            .last()
            .and_then(|slots| slots.get(name))
            .cloned()
    }

    pub(super) fn bind_async_frame_locals(&mut self) {
        let slots = self
            .async_frame_slots
            .last()
            .into_iter()
            .flat_map(|slots| slots.iter())
            .map(|(name, (slot, ty))| (name.clone(), *slot, ty.clone()))
            .collect::<Vec<_>>();
        for (name, slot, ty) in slots {
            self.store_var(&name, slot, ty);
        }
    }

    pub(crate) fn async_frame_string_ownership(&self, name: &str) -> Option<PointerValue<'ctx>> {
        self.async_frame_string_ownership
            .last()
            .and_then(|slots| slots.get(name))
            .copied()
    }

    pub(crate) fn async_frame_tracks_copy_array(&self, name: &str) -> bool {
        self.async_frame_tracked_copy_arrays
            .last()
            .is_some_and(|arrays| arrays.contains(name))
    }

    pub(crate) fn async_frame_string_array_ownership(
        &mut self,
        name: &str,
    ) -> Option<PointerValue<'ctx>> {
        self.async_frame_string_array_ownership
            .last()
            .and_then(|slots| slots.get(name))
            .copied()
    }

    pub(crate) fn async_frame_owns_value(&self, name: &str) -> bool {
        self.async_frame_owned_values
            .last()
            .is_some_and(|values| values.contains(name))
    }

    pub(crate) fn mark_async_frame_value_initialized(&mut self, name: &str, initialized: bool) {
        let Some(slot) = self
            .async_frame_owned_initialization
            .last()
            .and_then(|slots| slots.get(name))
            .copied()
        else {
            return;
        };
        self.builder
            .build_store(
                slot,
                self.context
                    .bool_type()
                    .const_int(u64::from(initialized), false),
            )
            .unwrap();
    }

    pub(super) fn mark_async_frame_slot_uninitialized(&mut self, slot: PointerValue<'ctx>) {
        self.mark_async_frame_slot_initialized(slot, false);
    }

    /// The name of the async frame local `slot` points at, if it is one.
    pub(super) fn async_frame_slot_name(&self, slot: PointerValue<'ctx>) -> Option<String> {
        self.async_frame_slots.last().and_then(|slots| {
            slots
                .iter()
                .find(|(_, (candidate, _))| candidate.as_value_ref() == slot.as_value_ref())
                .map(|(name, _)| name.clone())
        })
    }

    pub(super) fn mark_async_frame_slot_initialized(
        &mut self,
        slot: PointerValue<'ctx>,
        initialized: bool,
    ) {
        let name = self.async_frame_slot_name(slot);
        if let Some(name) = name {
            self.mark_async_frame_value_initialized(&name, initialized);
        }
    }

    pub(crate) fn clear_async_frame_local_before_store(
        &mut self,
        function: FunctionValue<'ctx>,
        name: &str,
        slot: PointerValue<'ctx>,
        ty: &Type,
    ) -> Result<(), String> {
        let storage = if self
            .async_frame_owned_initialization
            .last()
            .is_some_and(|slots| slots.contains_key(name))
        {
            AsyncLocalStorage::OwnedValue
        } else if let Some(storage) = self
            .async_frame_local_storage
            .last()
            .and_then(|storage| storage.get(name))
            .copied()
        {
            storage
        } else {
            return Ok(());
        };
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        match storage {
            AsyncLocalStorage::OwnedString => {
                let value = self
                    .builder
                    .build_load(self.string_abi_type(), slot, "async.local.previous.string")
                    .unwrap()
                    .into_struct_value();
                self.emit_string_release(value)?;
            }
            AsyncLocalStorage::CopyArray | AsyncLocalStorage::StaticStringArray => {
                let value = self
                    .builder
                    .build_load(self.llvm_type(ty), slot, "async.local.previous.array")
                    .unwrap()
                    .into_struct_value();
                let data = self
                    .builder
                    .build_extract_value(value, 0, "async.local.previous.array.data")
                    .unwrap();
                let free = self.declare_libc_fn("free", &[pointer.into()], None);
                self.builder.build_call(free, &[data.into()], "").unwrap();
            }
            AsyncLocalStorage::OwnedStringArray => {
                let drop_contents = self.declare_libc_fn(
                    "tyrus_array_drop_string_contents",
                    &[pointer.into()],
                    None,
                );
                self.builder
                    .build_call(drop_contents, &[slot.into()], "")
                    .unwrap();
            }
            AsyncLocalStorage::OwnedValue => {
                let initialized = self
                    .async_frame_owned_initialization
                    .last()
                    .and_then(|slots| slots.get(name))
                    .copied()
                    .ok_or_else(|| {
                        format!("internal: async owned local `{name}` has no initialization flag")
                    })?;
                let present = self
                    .builder
                    .build_load(
                        self.context.bool_type(),
                        initialized,
                        "async.local.initialized",
                    )
                    .unwrap()
                    .into_int_value();
                let drop = self
                    .context
                    .append_basic_block(function, "async.local.drop");
                let next = self
                    .context
                    .append_basic_block(function, "async.local.drop.next");
                self.builder
                    .build_conditional_branch(present, drop, next)
                    .unwrap();
                self.builder.position_at_end(drop);
                self.emit_async_drop_value_in_place(function, slot, ty)?;
                if !self.current_block_terminated() {
                    self.builder.build_unconditional_branch(next).unwrap();
                }
                self.builder.position_at_end(next);
                self.mark_async_frame_value_initialized(name, false);
            }
            AsyncLocalStorage::StaticObject => {
                if let Some(fields) = self.async_object_fields(ty) {
                    let object_type = self.llvm_type(ty).into_struct_type();
                    for (index, field) in fields.iter().enumerate() {
                        let field_type = self.resolve_type(&field_storage_type(field));
                        if !async_string_array(&field_type) {
                            continue;
                        }
                        let field_slot = self
                            .builder
                            .build_struct_gep(
                                object_type,
                                slot,
                                index as u32,
                                "async.local.previous.object.array",
                            )
                            .unwrap();
                        let array = self
                            .builder
                            .build_load(
                                self.llvm_type(&field_type),
                                field_slot,
                                "async.local.previous.object.array.value",
                            )
                            .unwrap()
                            .into_struct_value();
                        let data = self
                            .builder
                            .build_extract_value(array, 0, "async.local.previous.object.array.data")
                            .unwrap();
                        let free = self.declare_libc_fn("free", &[pointer.into()], None);
                        self.builder.build_call(free, &[data.into()], "").unwrap();
                    }
                }
            }
            AsyncLocalStorage::TrackedString => {
                let ownership = self.async_frame_string_ownership(name).ok_or_else(|| {
                    format!("internal: async string `{name}` has no ownership flag")
                })?;
                self.replace_async_string_local(
                    function,
                    name,
                    slot,
                    ownership,
                    self.null_string(),
                    false,
                );
            }
            AsyncLocalStorage::TrackedCopyArray => {
                let value = self.llvm_type(ty).const_zero().into_struct_value();
                self.replace_async_copy_array_local(function, name, slot, value);
            }
            AsyncLocalStorage::TrackedStringArray => {
                let ownership = self
                    .async_frame_string_array_ownership(name)
                    .ok_or_else(|| {
                        format!("internal: async string array `{name}` has no ownership mode")
                    })?;
                let value = self.llvm_type(ty).const_zero().into_struct_value();
                self.replace_async_string_array_local(function, name, slot, ownership, value, 0);
            }
            AsyncLocalStorage::None => {}
        }
        Ok(())
    }

    pub(super) fn store_async_frame_parameter(
        &mut self,
        _function: FunctionValue<'ctx>,
        parameter: &AsyncFrameParam,
        slot: PointerValue<'ctx>,
        mut value: BasicValueEnum<'ctx>,
    ) -> Result<(), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        if async_promise_handle(&parameter.ty) {
            let retain = self.declare_libc_fn(
                "tyrus_promise_retain",
                &[pointer.into()],
                Some(pointer.into()),
            );
            self.builder
                .build_call(
                    retain,
                    &[value.into_pointer_value().into()],
                    "async.frame.param.retain",
                )
                .unwrap();
        } else if matches!(transparent_codegen_type(&parameter.ty), Type::Str) {
            value = self
                .emit_string_clone(value.into_struct_value(), "async.frame.param.string.clone")?;
        } else if let Type::Array(element) = transparent_codegen_type(&parameter.ty) {
            let string_elements = matches!(transparent_codegen_type(element), Type::Str);
            // A rest parameter of Copy elements used to be adopted by pointer
            // here (stored without cloning) while every other array
            // parameter below clones. That made two owners of one buffer: the
            // caller synthesizes the rest array as a temporary and releases it
            // right after the call (`async_argument_cleanups`), and the frame's
            // drop glue released it again. Worse than the double free, an async
            // callee's frame outlives the call, so reading `values[i]` after
            // the caller's release was a use-after-free. Cloning like every
            // sibling case gives the frame a buffer of its own.
            if !element.is_copy() && !string_elements {
                self.emit_async_clone_value_into(slot, value, &parameter.ty)?;
                return Ok(());
            }
            let array_type = self.llvm_type(&parameter.ty);
            let source = self
                .builder
                .build_alloca(array_type, "async.param.array.source")
                .unwrap();
            self.builder.build_store(source, value).unwrap();
            let status = if string_elements {
                let clone = self.declare_libc_fn(
                    "tyrus_array_clone_strings",
                    &[pointer.into(), pointer.into()],
                    Some(self.context.i32_type().into()),
                );
                self.builder
                    .build_call(
                        clone,
                        &[source.into(), slot.into()],
                        "async.param.string.array.clone",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value()
            } else {
                let array = value.into_struct_value();
                let length = self
                    .builder
                    .build_extract_value(array, 1, "async.param.array.length")
                    .unwrap()
                    .into_int_value();
                let element_size = self.llvm_type(element).size_of().ok_or_else(|| {
                    "error: async array parameter element must be sized".to_string()
                })?;
                let clone = self.declare_libc_fn(
                    "tyrus_array_slice",
                    &[
                        pointer.into(),
                        self.context.i64_type().into(),
                        self.context.i64_type().into(),
                        self.context.i64_type().into(),
                        pointer.into(),
                    ],
                    Some(self.context.i32_type().into()),
                );
                self.builder
                    .build_call(
                        clone,
                        &[
                            source.into(),
                            self.context.i64_type().const_zero().into(),
                            length.into(),
                            element_size.into(),
                            slot.into(),
                        ],
                        "async.param.array.clone",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value()
            };
            self.emit_abort_if_negative(status, "async parameter", "async.param.array")?;
            return Ok(());
        } else if async_ref_counted_native_handle(&parameter.ty) {
            // A call borrows its arguments (`docs/language/ownership.md`), so
            // the frame takes a reference of its own for every parameter, not
            // only for captures. The caller keeps the one it passed and the
            // frame's drop glue releases this one. Adopting the caller's
            // reference instead made the call a hidden move: the caller's slot
            // had to be zeroed, and its next use read a null handle.
            self.emit_async_clone_value_into(slot, value, &parameter.ty)?;
            return Ok(());
        } else if matches!(transparent_codegen_type(&parameter.ty), Type::Optional(_))
            || self.async_object_fields(&parameter.ty).is_some()
        {
            // A reference-counted native handle captured by the frame, an
            // optional, and an object all take the same deep clone into the
            // slot; they are listed apart only because the questions differ.
            self.emit_async_clone_value_into(slot, value, &parameter.ty)?;
            return Ok(());
        }
        self.builder.build_store(slot, value).unwrap();
        Ok(())
    }

    pub(super) fn bind_async_frame_parameter(
        &mut self,
        parameter: &AsyncFrameParam,
        slot: PointerValue<'ctx>,
    ) -> Result<(), String> {
        match &parameter.pattern {
            ParamPattern::Name(name) => {
                self.store_var(name, slot, parameter.ty.clone());
            }
            ParamPattern::Array(names) => {
                let Type::Array(element) = transparent_codegen_type(&parameter.ty) else {
                    return Err(
                        "error: async array destructure parameter must have array type".to_string(),
                    );
                };
                let array_type = self.llvm_type(&parameter.ty);
                let array = self
                    .builder
                    .build_load(array_type, slot, "async.param.array")
                    .map_err(|error| error.to_string())?
                    .into_struct_value();
                let data = self
                    .builder
                    .build_extract_value(array, 0, "async.param.array.data")
                    .unwrap()
                    .into_pointer_value();
                let length = self
                    .builder
                    .build_extract_value(array, 1, "async.param.array.length")
                    .unwrap()
                    .into_int_value();
                let element_type = self.resolve_type(element);
                let llvm_element = self.llvm_type(&element_type);
                for (index, name) in names.iter().enumerate() {
                    let index = self.context.i64_type().const_int(index as u64, false);
                    self.emit_array_bounds_check(index, length)?;
                    let binding = unsafe {
                        self.builder
                            .build_gep(llvm_element, data, &[index], name)
                            .unwrap()
                    };
                    self.store_var(name, binding, element_type.clone());
                }
            }
            ParamPattern::Object(names) => {
                let (fields, type_name) =
                    match transparent_codegen_type(&parameter.ty) {
                        Type::Named(name) => (
                            self.interfaces.get(name).cloned().unwrap_or_default(),
                            name.clone(),
                        ),
                        Type::Object(fields) => (fields.clone(), "{ ... }".to_string()),
                        _ => return Err(
                            "error: async object destructure parameter must have an object type"
                                .to_string(),
                        ),
                    };
                let object_type = self.llvm_type(&parameter.ty).into_struct_type();
                for name in names {
                    let index = fields
                        .iter()
                        .position(|field| field.name == *name)
                        .ok_or_else(|| {
                            format!("error: type `{type_name}` has no field `{name}`")
                        })?;
                    let field_type = self.resolve_type(&field_storage_type(&fields[index]));
                    let binding = self
                        .builder
                        .build_struct_gep(object_type, slot, index as u32, name)
                        .map_err(|error| error.to_string())?;
                    self.store_var(name, binding, field_type);
                }
            }
        }
        Ok(())
    }

    pub(super) fn async_frame_object(&self, ty: &Type) -> bool {
        self.async_object_fields(ty).is_some_and(|fields| {
            fields.iter().all(|field| {
                let field_type = self.resolve_type(&field_storage_type(field));
                self.is_copy_for_async(&field_type) || self.async_owned_value_supported(&field_type)
            })
        })
    }

    pub(super) fn emit_async_frame_drop(
        &mut self,
        name: &str,
        frame_type: inkwell::types::StructType<'ctx>,
        frame_params: &[AsyncFrameParam],
        frame_locals: &[(String, Type, AsyncLocalStorage)],
        expression_temporaries: &[(Span, Type)],
        for_of_field_count: usize,
    ) -> FunctionValue<'ctx> {
        let continuation_field_count = expression_temporaries.len() + for_of_field_count;
        // Read before any nested emission can change it: the leading parameters
        // of a closure's async function are its captures, and the environment
        // owns those.
        let capture_param_count = self.async_capture_param_count;
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let drop = self.module.add_function(
            &format!("__tyrus_async_drop_{name}"),
            self.context.void_type().fn_type(&[pointer.into()], false),
            None,
        );
        let entry = self.context.append_basic_block(drop, "entry");
        self.builder.position_at_end(entry);
        let frame = drop.get_first_param().unwrap().into_pointer_value();
        let mut promise_fields = vec![(1usize, "dependency")];
        promise_fields.extend(
            frame_params
                .iter()
                .enumerate()
                .filter(|(_, parameter)| async_promise_handle(&parameter.ty))
                .map(|(index, parameter)| (index + 2, parameter.storage_name.as_str())),
        );
        promise_fields.extend(
            frame_locals
                .iter()
                .enumerate()
                .filter(|(_, (_, ty, _))| async_promise_handle(ty))
                .map(|(index, (field, _, _))| (index + frame_params.len() + 2, field.as_str())),
        );
        let promise_free = self.declare_libc_fn("tyrus_promise_free", &[pointer.into()], None);
        for (index, field_name) in promise_fields {
            let slot = self
                .builder
                .build_struct_gep(
                    frame_type,
                    frame,
                    index as u32,
                    &format!("async.drop.{field_name}.slot"),
                )
                .unwrap();
            let value = self
                .builder
                .build_load(pointer, slot, &format!("async.drop.{field_name}"))
                .unwrap()
                .into_pointer_value();
            let release = self.context.append_basic_block(drop, "release.promise");
            let next = self.context.append_basic_block(drop, "next.promise");
            let present = self
                .builder
                .build_is_not_null(value, &format!("async.drop.{field_name}.present"))
                .unwrap();
            self.builder
                .build_conditional_branch(present, release, next)
                .unwrap();
            self.builder.position_at_end(release);
            self.builder
                .build_call(promise_free, &[value.into()], "")
                .unwrap();
            self.builder.build_unconditional_branch(next).unwrap();
            self.builder.position_at_end(next);
        }
        for (index, (_, ty)) in expression_temporaries.iter().enumerate() {
            if ty.is_copy() {
                continue;
            }
            let slot = self
                .builder
                .build_struct_gep(
                    frame_type,
                    frame,
                    (index + frame_params.len() + frame_locals.len() + 2) as u32,
                    "async.drop.expression.temporary",
                )
                .unwrap();
            self.emit_async_drop_value_in_place(drop, slot, ty)
                .expect("async expression temporary drop glue must be supported");
        }
        for (index, parameter) in frame_params
            .iter()
            .enumerate()
            .filter(|(_, parameter)| matches!(transparent_codegen_type(&parameter.ty), Type::Str))
        {
            let field_name = &parameter.storage_name;
            let slot = self
                .builder
                .build_struct_gep(
                    frame_type,
                    frame,
                    (index + 2) as u32,
                    &format!("async.drop.{field_name}.slot"),
                )
                .unwrap();
            let value = self
                .builder
                .build_load(
                    self.string_abi_type(),
                    slot,
                    &format!("async.drop.{field_name}"),
                )
                .unwrap()
                .into_struct_value();
            self.emit_string_release(value)
                .expect("releasing a captured string is always emittable");
        }
        for (index, (local_name, _, _storage)) in
            frame_locals
                .iter()
                .enumerate()
                .filter(|(_, (_, ty, storage))| {
                    matches!(storage, AsyncLocalStorage::OwnedString)
                        && matches!(transparent_codegen_type(ty), Type::Str)
                })
        {
            let slot = self
                .builder
                .build_struct_gep(
                    frame_type,
                    frame,
                    (index + frame_params.len() + 2) as u32,
                    &format!("async.drop.{local_name}.slot"),
                )
                .unwrap();
            let value = self
                .builder
                .build_load(
                    self.string_abi_type(),
                    slot,
                    &format!("async.drop.{local_name}"),
                )
                .unwrap()
                .into_struct_value();
            self.emit_string_release(value)
                .expect("releasing an async frame local is always emittable");
        }
        let mut ownership_index =
            frame_params.len() + frame_locals.len() + continuation_field_count + 2;
        for (index, (local_name, _, storage)) in frame_locals.iter().enumerate() {
            if !matches!(storage, AsyncLocalStorage::TrackedString) {
                continue;
            }
            let slot = self
                .builder
                .build_struct_gep(
                    frame_type,
                    frame,
                    (index + frame_params.len() + 2) as u32,
                    &format!("async.drop.{local_name}.slot"),
                )
                .unwrap();
            let ownership = self
                .builder
                .build_struct_gep(
                    frame_type,
                    frame,
                    ownership_index as u32,
                    &format!("async.drop.{local_name}.owned.slot"),
                )
                .unwrap();
            ownership_index += 1;
            let owned = self
                .builder
                .build_load(
                    self.context.bool_type(),
                    ownership,
                    &format!("async.drop.{local_name}.owned"),
                )
                .unwrap()
                .into_int_value();
            let release = self
                .context
                .append_basic_block(drop, "release.tracked.local.string");
            let next = self
                .context
                .append_basic_block(drop, "next.tracked.local.string");
            self.builder
                .build_conditional_branch(owned, release, next)
                .unwrap();
            self.builder.position_at_end(release);
            // The tracked bit says whether this frame owns the string; the
            // value says how to give it up, which is no longer "free the
            // pointer" now that the allocation starts before the text.
            let value = self
                .builder
                .build_load(
                    self.string_abi_type(),
                    slot,
                    &format!("async.drop.{local_name}"),
                )
                .unwrap()
                .into_struct_value();
            self.emit_string_release(value)
                .expect("releasing a tracked frame local is always emittable");
            self.builder.build_unconditional_branch(next).unwrap();
            self.builder.position_at_end(next);
        }
        for (index, (local_name, local_type, storage)) in frame_locals.iter().enumerate() {
            if !matches!(
                storage,
                AsyncLocalStorage::CopyArray
                    | AsyncLocalStorage::TrackedCopyArray
                    | AsyncLocalStorage::StaticStringArray
            ) {
                continue;
            }
            let slot = self
                .builder
                .build_struct_gep(
                    frame_type,
                    frame,
                    (index + frame_params.len() + 2) as u32,
                    &format!("async.drop.{local_name}.slot"),
                )
                .unwrap();
            let array = self
                .builder
                .build_load(
                    self.llvm_type(local_type),
                    slot,
                    &format!("async.drop.{local_name}"),
                )
                .unwrap()
                .into_struct_value();
            let data = self
                .builder
                .build_extract_value(array, 0, &format!("async.drop.{local_name}.data"))
                .unwrap()
                .into_pointer_value();
            let release = self.context.append_basic_block(drop, "release.local.array");
            let next = self.context.append_basic_block(drop, "next.local.array");
            let present = self
                .builder
                .build_is_not_null(data, &format!("async.drop.{local_name}.present"))
                .unwrap();
            self.builder
                .build_conditional_branch(present, release, next)
                .unwrap();
            self.builder.position_at_end(release);
            let free = self.declare_libc_fn("free", &[pointer.into()], None);
            self.builder.build_call(free, &[data.into()], "").unwrap();
            self.builder.build_unconditional_branch(next).unwrap();
            self.builder.position_at_end(next);
        }
        let drop_owned_string_array =
            self.declare_libc_fn("tyrus_array_drop_string_contents", &[pointer.into()], None);
        for (index, (local_name, _, storage)) in frame_locals.iter().enumerate() {
            if !matches!(storage, AsyncLocalStorage::OwnedStringArray) {
                continue;
            }
            let slot = self
                .builder
                .build_struct_gep(
                    frame_type,
                    frame,
                    (index + frame_params.len() + 2) as u32,
                    &format!("async.drop.{local_name}.slot"),
                )
                .unwrap();
            self.builder
                .build_call(drop_owned_string_array, &[slot.into()], "")
                .unwrap();
        }
        for (index, (local_name, local_type, storage)) in frame_locals.iter().enumerate() {
            if !matches!(storage, AsyncLocalStorage::TrackedStringArray) {
                continue;
            }
            let slot = self
                .builder
                .build_struct_gep(
                    frame_type,
                    frame,
                    (index + frame_params.len() + 2) as u32,
                    &format!("async.drop.{local_name}.slot"),
                )
                .unwrap();
            let mode_slot = self
                .builder
                .build_struct_gep(
                    frame_type,
                    frame,
                    ownership_index as u32,
                    &format!("async.drop.{local_name}.array.ownership.slot"),
                )
                .unwrap();
            ownership_index += 1;
            let mode = self
                .builder
                .build_load(
                    self.context.i8_type(),
                    mode_slot,
                    &format!("async.drop.{local_name}.array.ownership"),
                )
                .unwrap()
                .into_int_value();
            let release_deep = self
                .context
                .append_basic_block(drop, "release.tracked.local.string.array.deep");
            let check_shallow = self
                .context
                .append_basic_block(drop, "check.tracked.local.string.array.shallow");
            let release_shallow = self
                .context
                .append_basic_block(drop, "release.tracked.local.string.array.shallow");
            let next = self
                .context
                .append_basic_block(drop, "next.tracked.local.string.array");
            let deep = self
                .builder
                .build_int_compare(
                    inkwell::IntPredicate::EQ,
                    mode,
                    self.context.i8_type().const_int(2, false),
                    &format!("async.drop.{local_name}.array.deep"),
                )
                .unwrap();
            self.builder
                .build_conditional_branch(deep, release_deep, check_shallow)
                .unwrap();
            self.builder.position_at_end(release_deep);
            self.builder
                .build_call(drop_owned_string_array, &[slot.into()], "")
                .unwrap();
            self.builder.build_unconditional_branch(next).unwrap();
            self.builder.position_at_end(check_shallow);
            let shallow = self
                .builder
                .build_int_compare(
                    inkwell::IntPredicate::EQ,
                    mode,
                    self.context.i8_type().const_int(1, false),
                    &format!("async.drop.{local_name}.array.shallow"),
                )
                .unwrap();
            self.builder
                .build_conditional_branch(shallow, release_shallow, next)
                .unwrap();
            self.builder.position_at_end(release_shallow);
            let array = self
                .builder
                .build_load(
                    self.llvm_type(local_type),
                    slot,
                    &format!("async.drop.{local_name}"),
                )
                .unwrap()
                .into_struct_value();
            let data = self
                .builder
                .build_extract_value(array, 0, &format!("async.drop.{local_name}.data"))
                .unwrap()
                .into_pointer_value();
            let free = self.declare_libc_fn("free", &[pointer.into()], None);
            self.builder.build_call(free, &[data.into()], "").unwrap();
            self.builder.build_unconditional_branch(next).unwrap();
            self.builder.position_at_end(next);
        }
        for (index, (local_name, local_type, storage)) in frame_locals.iter().enumerate() {
            if !matches!(storage, AsyncLocalStorage::StaticObject) {
                continue;
            }
            let Some(fields) = self.async_object_fields(local_type) else {
                continue;
            };
            let object_type = self.llvm_type(local_type).into_struct_type();
            let object_slot = self
                .builder
                .build_struct_gep(
                    frame_type,
                    frame,
                    (index + frame_params.len() + 2) as u32,
                    &format!("async.drop.{local_name}.slot"),
                )
                .unwrap();
            for (field_index, field) in fields.iter().enumerate() {
                let field_type = self.resolve_type(&field_storage_type(field));
                if !async_string_array(&field_type) {
                    continue;
                }
                let field_slot = self
                    .builder
                    .build_struct_gep(
                        object_type,
                        object_slot,
                        field_index as u32,
                        &format!("async.drop.{local_name}.{}.slot", field.name),
                    )
                    .unwrap();
                let array = self
                    .builder
                    .build_load(
                        self.llvm_type(&field_type),
                        field_slot,
                        &format!("async.drop.{local_name}.{}", field.name),
                    )
                    .unwrap()
                    .into_struct_value();
                let data = self
                    .builder
                    .build_extract_value(
                        array,
                        0,
                        &format!("async.drop.{local_name}.{}.data", field.name),
                    )
                    .unwrap()
                    .into_pointer_value();
                let release = self
                    .context
                    .append_basic_block(drop, "release.static.object.string.array");
                let next = self
                    .context
                    .append_basic_block(drop, "next.static.object.string.array");
                let present = self
                    .builder
                    .build_is_not_null(
                        data,
                        &format!("async.drop.{local_name}.{}.present", field.name),
                    )
                    .unwrap();
                self.builder
                    .build_conditional_branch(present, release, next)
                    .unwrap();
                self.builder.position_at_end(release);
                let free = self.declare_libc_fn("free", &[pointer.into()], None);
                self.builder.build_call(free, &[data.into()], "").unwrap();
                self.builder.build_unconditional_branch(next).unwrap();
                self.builder.position_at_end(next);
            }
        }
        for (index, (local_name, local_type, storage)) in frame_locals.iter().enumerate() {
            if !matches!(storage, AsyncLocalStorage::OwnedValue) {
                continue;
            }
            let slot = self
                .builder
                .build_struct_gep(
                    frame_type,
                    frame,
                    (index + frame_params.len() + 2) as u32,
                    &format!("async.drop.{local_name}.slot"),
                )
                .unwrap();
            let initialized_slot = self
                .builder
                .build_struct_gep(
                    frame_type,
                    frame,
                    ownership_index as u32,
                    &format!("async.drop.{local_name}.initialized.slot"),
                )
                .unwrap();
            ownership_index += 1;
            let initialized = self
                .builder
                .build_load(
                    self.context.bool_type(),
                    initialized_slot,
                    &format!("async.drop.{local_name}.initialized"),
                )
                .unwrap()
                .into_int_value();
            let release = self
                .context
                .append_basic_block(drop, "release.initialized.owned.local");
            let next = self
                .context
                .append_basic_block(drop, "next.initialized.owned.local");
            self.builder
                .build_conditional_branch(initialized, release, next)
                .unwrap();
            self.builder.position_at_end(release);
            self.emit_async_drop_value_in_place(drop, slot, local_type)
                .unwrap();
            if !self.current_block_terminated() {
                self.builder.build_unconditional_branch(next).unwrap();
            }
            self.builder.position_at_end(next);
        }
        for (index, parameter) in frame_params
            .iter()
            .enumerate()
            .filter(|(_, parameter)| async_optional_copy(&parameter.ty))
        {
            let field_name = &parameter.storage_name;
            let slot = self
                .builder
                .build_struct_gep(
                    frame_type,
                    frame,
                    (index + 2) as u32,
                    &format!("async.drop.{field_name}.slot"),
                )
                .unwrap();
            let value = self
                .builder
                .build_load(pointer, slot, &format!("async.drop.{field_name}"))
                .unwrap()
                .into_pointer_value();
            let release = self.context.append_basic_block(drop, "release.optional");
            let next = self.context.append_basic_block(drop, "next.optional");
            let present = self
                .builder
                .build_is_not_null(value, &format!("async.drop.{field_name}.present"))
                .unwrap();
            self.builder
                .build_conditional_branch(present, release, next)
                .unwrap();
            self.builder.position_at_end(release);
            let free = self.declare_libc_fn("free", &[pointer.into()], None);
            self.builder.build_call(free, &[value.into()], "").unwrap();
            self.builder.build_unconditional_branch(next).unwrap();
            self.builder.position_at_end(next);
        }
        for (index, parameter) in frame_params
            .iter()
            .enumerate()
            .filter(|(_, parameter)| async_copy_array(&parameter.ty))
        {
            let field_name = &parameter.storage_name;
            let slot = self
                .builder
                .build_struct_gep(
                    frame_type,
                    frame,
                    (index + 2) as u32,
                    &format!("async.drop.{field_name}.slot"),
                )
                .unwrap();
            let array = self
                .builder
                .build_load(
                    self.llvm_type(&parameter.ty),
                    slot,
                    &format!("async.drop.{field_name}"),
                )
                .unwrap()
                .into_struct_value();
            let data = self
                .builder
                .build_extract_value(array, 0, &format!("async.drop.{field_name}.data"))
                .unwrap()
                .into_pointer_value();
            let release = self.context.append_basic_block(drop, "release.array");
            let next = self.context.append_basic_block(drop, "next.array");
            let present = self
                .builder
                .build_is_not_null(data, &format!("async.drop.{field_name}.present"))
                .unwrap();
            self.builder
                .build_conditional_branch(present, release, next)
                .unwrap();
            self.builder.position_at_end(release);
            let free = self.declare_libc_fn("free", &[pointer.into()], None);
            self.builder.build_call(free, &[data.into()], "").unwrap();
            self.builder.build_unconditional_branch(next).unwrap();
            self.builder.position_at_end(next);
        }
        let drop_string_array =
            self.declare_libc_fn("tyrus_array_drop_string_contents", &[pointer.into()], None);
        for (index, parameter) in frame_params
            .iter()
            .enumerate()
            .filter(|(_, parameter)| async_string_array(&parameter.ty))
        {
            let slot = self
                .builder
                .build_struct_gep(
                    frame_type,
                    frame,
                    (index + 2) as u32,
                    &format!("async.drop.{}.slot", parameter.storage_name),
                )
                .unwrap();
            self.builder
                .build_call(drop_string_array, &[slot.into()], "")
                .unwrap();
        }
        for (parameter_index, parameter) in frame_params.iter().enumerate() {
            let generic_owned = matches!(
                transparent_codegen_type(&parameter.ty),
                Type::Array(element) if !element.is_copy() && !matches!(transparent_codegen_type(element), Type::Str)
            ) || matches!(
                transparent_codegen_type(&parameter.ty),
                Type::Optional(inner) if !inner.is_copy()
            ) || matches!(
                transparent_codegen_type(&parameter.ty),
                Type::Apply { name, args }
                    if matches!(
                        name.as_str(),
                        "Sender"
                            | "Receiver"
                            | "Mutex"
                            | "MutexGuard"
                            | "RwLock"
                            | "RwReadGuard"
                            | "RwWriteGuard"
                    ) && args.len() == 1
            ) || matches!(
                transparent_codegen_type(&parameter.ty),
                Type::Apply { name, args }
                    if matches!(name.as_str(), "DuplexStream" | "TransformStream") && args.len() == 2
            ) || matches!(
                transparent_codegen_type(&parameter.ty),
                Type::Named(name) if matches!(name.as_str(), "Semaphore" | "SemaphorePermit" | "ChildProcess" | "WebSocket")
            ) || self.async_object_fields(&parameter.ty).is_some();
            if !generic_owned {
                continue;
            }
            // A capture is borrowed, not owned: the closure's environment drop
            // releases it. Releasing it here as well frees a reference nobody
            // took, measured as a double free of `Arc<TyrusMutex>` that valgrind
            // caught in `__tyrus_async_drop_*` and that showed up as heap
            // corruption far from here.
            if parameter_index < capture_param_count
                && !async_ref_counted_native_handle(&parameter.ty)
            {
                continue;
            }
            let object_slot = self
                .builder
                .build_struct_gep(
                    frame_type,
                    frame,
                    (parameter_index + 2) as u32,
                    &format!("async.drop.{}.slot", parameter.storage_name),
                )
                .unwrap();
            self.emit_async_drop_value_in_place(drop, object_slot, &parameter.ty)
                .unwrap();
        }
        let free = self.declare_libc_fn("free", &[pointer.into()], None);
        self.builder.build_call(free, &[frame.into()], "").unwrap();
        self.builder.build_return(None).unwrap();
        drop
    }
}
