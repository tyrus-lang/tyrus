use super::*;

impl<'ctx> Codegen<'ctx> {
    pub(crate) fn emit_async_clone_value_into(
        &mut self,
        destination: PointerValue<'ctx>,
        value: BasicValueEnum<'ctx>,
        ty: &Type,
    ) -> Result<(), String> {
        let ty = self.resolve_type(ty);
        // `Result<T, E>` has exactly the same runtime representation and
        // ownership rules as the equivalent two-variant union. Keep the
        // public type intact for LLVM layout queries, but dispatch cloning
        // through the union walker so an owned payload receives its own
        // reference instead of being shallow-copied into the destination.
        let result_union = match transparent_codegen_type(&ty) {
            Type::Result { success, error } => Some(Type::Union(vec![
                success.as_ref().clone(),
                error.as_ref().clone(),
            ])),
            _ => None,
        };
        let clone_ty = result_union.as_ref().unwrap_or(&ty);
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        match transparent_codegen_type(clone_ty) {
            Type::Named(name) if name == "DigestStream" => {
                self.builder.build_store(destination, value).unwrap();
            }
            Type::Named(name) if name == "TcpStream" => {
                self.builder.build_store(destination, value).unwrap();
            }
            Type::Named(name) if name == "TcpListener" => {
                self.builder.build_store(destination, value).unwrap();
            }
            Type::Named(name) if name == "UdpSocket" => {
                self.builder.build_store(destination, value).unwrap();
            }
            Type::Apply { name, args } if name == "Sender" && args.len() == 1 => {
                // Unlike the plain-store handles above, `Sender`/`Receiver`
                // are `Arc`-refcounted (`tyrus_channel_sender_retain` exists
                // for exactly this): retaining here, rather than aliasing
                // the same reference the source binding still owns, is what
                // lets the source and this clone each be freed independently
                // at their own scope exit instead of double-freeing the one
                // reference they'd otherwise share.
                let retain = self.declare_libc_fn(
                    "tyrus_channel_sender_retain",
                    &[pointer.into()],
                    Some(pointer.into()),
                );
                let retained = self
                    .builder
                    .build_call(
                        retain,
                        &[value.into()],
                        "async.closure.capture.sender.retain",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                self.builder.build_store(destination, retained).unwrap();
            }
            Type::Apply { name, args } if name == "Receiver" && args.len() == 1 => {
                let retain = self.declare_libc_fn(
                    "tyrus_channel_receiver_retain",
                    &[pointer.into()],
                    Some(pointer.into()),
                );
                let retained = self
                    .builder
                    .build_call(
                        retain,
                        &[value.into()],
                        "async.closure.capture.receiver.retain",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                self.builder.build_store(destination, retained).unwrap();
            }
            Type::Apply { name, args }
                if matches!(name.as_str(), "ReadableStream" | "WritableStream")
                    && args.len() == 1 =>
            {
                let (symbol, label) = if name == "ReadableStream" {
                    ("tyrus_readable_stream_retain", "readable")
                } else {
                    ("tyrus_writable_stream_retain", "writable")
                };
                let retain = self.declare_libc_fn(symbol, &[pointer.into()], Some(pointer.into()));
                let retained = self
                    .builder
                    .build_call(
                        retain,
                        &[value.into()],
                        &format!("async.stream.{label}.retain"),
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                self.builder.build_store(destination, retained).unwrap();
            }
            Type::Apply { name, args }
                if matches!(name.as_str(), "DuplexStream" | "TransformStream")
                    && args.len() == 2 =>
            {
                let (symbol, label) = if name == "DuplexStream" {
                    ("tyrus_duplex_stream_retain", "duplex")
                } else {
                    ("tyrus_transform_stream_retain", "transform")
                };
                let retain = self.declare_libc_fn(symbol, &[pointer.into()], Some(pointer.into()));
                let retained = self
                    .builder
                    .build_call(
                        retain,
                        &[value.into()],
                        &format!("async.stream.{label}.retain"),
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                self.builder.build_store(destination, retained).unwrap();
            }
            Type::Apply { name, args } if name == "Mutex" && args.len() == 1 => {
                // `Mutex<T>` is `Arc`-refcounted like `Sender`/`Receiver`
                // above, for the same reason: a `Mutex<T>` captured into a
                // `spawn`ed task needs its own independent reference so the
                // source binding and the captured copy can each be freed
                // independently. When this clone instead moves a *fresh*
                // constructor/method result into a plain local (no separate
                // source binding survives), `emit_async_cleanup_source_
                // expression`'s matching `owned_mutex_expression` arm frees
                // the pre-retain reference right back off, so the net effect
                // is a plain move rather than a leaked extra reference.
                let retain = self.declare_libc_fn(
                    "tyrus_mutex_retain",
                    &[pointer.into()],
                    Some(pointer.into()),
                );
                let retained = self
                    .builder
                    .build_call(
                        retain,
                        &[value.into()],
                        "async.closure.capture.mutex.retain",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                self.builder.build_store(destination, retained).unwrap();
            }
            Type::Apply { name, args } if name == "MutexGuard" && args.len() == 1 => {
                // Unlike `Mutex<T>`, a `MutexGuard<T>` is a unique, move-only
                // resource (like `TcpStream` above): there is never a
                // scenario where both a source binding and a clone need to
                // independently outlive each other, so a plain store (moving
                // the one reference) is always correct.
                self.builder.build_store(destination, value).unwrap();
            }
            Type::Apply { name, args } if name == "RwLock" && args.len() == 1 => {
                // `RwLock<T>` mirrors `Mutex<T>` exactly: `Arc`-refcounted,
                // retained here for the same capture-vs-fresh-constructor
                // reasoning (see `owned_rwlock_expression`).
                let retain = self.declare_libc_fn(
                    "tyrus_rwlock_retain",
                    &[pointer.into()],
                    Some(pointer.into()),
                );
                let retained = self
                    .builder
                    .build_call(
                        retain,
                        &[value.into()],
                        "async.closure.capture.rwlock.retain",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                self.builder.build_store(destination, retained).unwrap();
            }
            Type::Apply { name, args }
                if matches!(name.as_str(), "RwReadGuard" | "RwWriteGuard") && args.len() == 1 =>
            {
                // Unique, move-only resources, like `MutexGuard<T>` above.
                self.builder.build_store(destination, value).unwrap();
            }
            Type::Named(name) if name == "Semaphore" => {
                // `Semaphore` mirrors `Mutex<T>`/`RwLock<T>` exactly: `Arc`-
                // refcounted, retained here for the same capture-vs-fresh-
                // constructor reasoning (see `owned_semaphore_expression`).
                let retain = self.declare_libc_fn(
                    "tyrus_semaphore_retain",
                    &[pointer.into()],
                    Some(pointer.into()),
                );
                let retained = self
                    .builder
                    .build_call(
                        retain,
                        &[value.into()],
                        "async.closure.capture.semaphore.retain",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                self.builder.build_store(destination, retained).unwrap();
            }
            Type::Named(name) if name == "HttpServer" => {
                // Refcounted like `Semaphore`: the frame takes its own
                // reference so releasing it later cannot free a handle the
                // caller still holds.
                let retain = self.declare_libc_fn(
                    "tyrus_http_server_retain",
                    &[pointer.into()],
                    Some(pointer.into()),
                );
                let retained = self
                    .builder
                    .build_call(
                        retain,
                        &[value.into()],
                        "async.closure.capture.http_server.retain",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                self.builder.build_store(destination, retained).unwrap();
            }
            Type::Named(name) if name == "ChildProcess" => {
                let retain = self.declare_libc_fn(
                    "tyrus_child_process_retain",
                    &[pointer.into()],
                    Some(pointer.into()),
                );
                let retained = self
                    .builder
                    .build_call(
                        retain,
                        &[value.into()],
                        "async.closure.capture.child_process.retain",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                self.builder.build_store(destination, retained).unwrap();
            }
            Type::Named(name) if name == "WebSocket" => {
                let retain = self.declare_libc_fn(
                    "tyrus_websocket_retain",
                    &[pointer.into()],
                    Some(pointer.into()),
                );
                let retained = self
                    .builder
                    .build_call(
                        retain,
                        &[value.into()],
                        "async.closure.capture.websocket.retain",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                self.builder.build_store(destination, retained).unwrap();
            }
            Type::Named(name) if name == "SemaphorePermit" => {
                // Unique, move-only resource, like `MutexGuard<T>` above.
                self.builder.build_store(destination, value).unwrap();
            }
            // The clone walker's half of what the drop walker now does for a
            // literal type: stored as whatever the literal is, so a literal
            // `string` has to be shared like any other rather than copied as
            // bytes that two values would then both consider theirs.
            Type::Lit(expr) => {
                let underlying = self.lit_underlying_type(expr);
                self.emit_async_clone_value_into(destination, value, &underlying)?;
            }
            Type::Str => {
                let cloned: BasicValueEnum<'ctx> = self
                    .emit_string_clone(value.into_struct_value(), "async.payload.string.clone")?;
                self.builder.build_store(destination, cloned).unwrap();
            }
            Type::Array(element) if matches!(transparent_codegen_type(element), Type::Str) => {
                let source = self
                    .builder
                    .build_alloca(self.llvm_type(&ty), "async.payload.string.array.source")
                    .unwrap();
                self.builder.build_store(source, value).unwrap();
                let clone = self.declare_libc_fn(
                    "tyrus_array_clone_strings",
                    &[pointer.into(), pointer.into()],
                    Some(self.context.i32_type().into()),
                );
                let status = self
                    .builder
                    .build_call(
                        clone,
                        &[source.into(), destination.into()],
                        "async.payload.string.array.clone",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                self.emit_abort_if_negative(status, "async payload", "async.payload.string.array")?;
            }
            Type::Array(element) => {
                let source = self
                    .builder
                    .build_alloca(self.llvm_type(&ty), "async.payload.owned.array.source")
                    .unwrap();
                self.builder.build_store(source, value).unwrap();
                let clone_element = self.emit_async_array_element_clone(element)?;
                let element_size = self.llvm_type(element).size_of().ok_or_else(|| {
                    format!("error: async array element `{element}` must be sized")
                })?;
                let clone = self.declare_libc_fn(
                    "tyrus_array_clone_owned",
                    &[
                        pointer.into(),
                        pointer.into(),
                        // `u64` on both targets, like every array element size.
                        self.context.i64_type().into(),
                        pointer.into(),
                    ],
                    Some(self.context.i32_type().into()),
                );
                let status = self
                    .builder
                    .build_call(
                        clone,
                        &[
                            source.into(),
                            destination.into(),
                            element_size.into(),
                            clone_element.as_global_value().as_pointer_value().into(),
                        ],
                        "async.payload.owned.array.clone",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                self.emit_abort_if_negative(status, "async payload", "async.payload.owned.array")?;
            }
            Type::Optional(inner) => {
                let source = value.into_pointer_value();
                if source.is_null() {
                    self.builder.build_store(destination, source).unwrap();
                    return Ok(());
                }
                let function = self
                    .builder
                    .get_insert_block()
                    .unwrap()
                    .get_parent()
                    .unwrap();
                let clone = self
                    .context
                    .append_basic_block(function, "async.optional.clone");
                let empty = self
                    .context
                    .append_basic_block(function, "async.optional.empty");
                let merge = self
                    .context
                    .append_basic_block(function, "async.optional.merge");
                let present = self
                    .builder
                    .build_is_not_null(source, "async.optional.present")
                    .unwrap();
                self.builder
                    .build_conditional_branch(present, clone, empty)
                    .unwrap();
                self.builder.position_at_end(clone);
                let cloned = self.heap_alloc(self.llvm_type(inner), "async.optional.value")?;
                let loaded = self
                    .builder
                    .build_load(self.llvm_type(inner), source, "async.optional.source")
                    .unwrap();
                self.emit_async_clone_value_into(cloned, loaded, inner)?;
                let cloned_block = self.builder.get_insert_block().unwrap();
                self.builder.build_unconditional_branch(merge).unwrap();
                self.builder.position_at_end(empty);
                self.builder.build_unconditional_branch(merge).unwrap();
                self.builder.position_at_end(merge);
                let result = self
                    .builder
                    .build_phi(pointer, "async.optional.result")
                    .unwrap();
                result.add_incoming(&[(&cloned, cloned_block), (&pointer.const_null(), empty)]);
                self.builder
                    .build_store(destination, result.as_basic_value())
                    .unwrap();
            }
            Type::Union(variants) => {
                let function = self
                    .builder
                    .get_insert_block()
                    .and_then(|block| block.get_parent())
                    .ok_or("internal: union clone outside a function")?;
                let source = self
                    .builder
                    .build_alloca(self.llvm_type(&ty), "async.union.source")
                    .unwrap();
                self.builder.build_store(source, value).unwrap();
                let tag = self.load_union_tag(variants, source)?;
                let union_type = self.union_llvm_type(variants);
                let destination_tag = self
                    .builder
                    .build_struct_gep(union_type, destination, 0, "async.union.destination.tag")
                    .map_err(|error| error.to_string())?;
                self.builder.build_store(destination_tag, tag).unwrap();
                // A union of literal types is entirely its tag, and the tag has
                // just been copied. There is no payload to walk and nothing a
                // constant could own.
                if Self::union_is_payload_free(variants) {
                    return Ok(());
                }
                let merge = self
                    .context
                    .append_basic_block(function, "async.union.clone.merge");
                let mut next = self.builder.get_insert_block().unwrap();
                for (index, variant) in variants.iter().enumerate() {
                    let clone = self
                        .context
                        .append_basic_block(function, "async.union.clone.variant");
                    let otherwise = if index + 1 == variants.len() {
                        merge
                    } else {
                        self.context
                            .append_basic_block(function, "async.union.clone.next")
                    };
                    self.builder.position_at_end(next);
                    let is_variant = self
                        .builder
                        .build_int_compare(
                            IntPredicate::EQ,
                            tag,
                            self.context.i8_type().const_int(index as u64, false),
                            "async.union.clone.matches",
                        )
                        .unwrap();
                    self.builder
                        .build_conditional_branch(is_variant, clone, otherwise)
                        .unwrap();
                    self.builder.position_at_end(clone);
                    let source_value = self.load_union_payload(
                        variants,
                        source,
                        variant,
                        "async.union.clone.source",
                    )?;
                    let destination_value = self.union_payload_slot(
                        variants,
                        destination,
                        variant,
                        "async.union.clone.destination",
                    )?;
                    self.emit_async_clone_value_into(destination_value, source_value, variant)?;
                    if !self.current_block_terminated() {
                        self.builder.build_unconditional_branch(merge).unwrap();
                    }
                    next = otherwise;
                }
                self.builder.position_at_end(merge);
            }
            // A handle is a pointer to something the runtime owns, with no
            // fields to walk. Copying the pointer is the whole clone, which is
            // what the frame already did for a handle it stored directly.
            Type::Named(ref name) if tyrus_core::native_handles::is_opaque_handle_name(name) => {
                self.builder
                    .build_store(destination, value)
                    .map_err(|error| error.to_string())?;
            }
            Type::Named(_) | Type::Object(_) => {
                let fields = self.async_object_fields(&ty).ok_or_else(|| {
                    format!("internal: async object payload `{ty}` has no fields")
                })?;
                let object_type = self.llvm_type(&ty).into_struct_type();
                let object = value.into_struct_value();
                for (index, field) in fields.iter().enumerate() {
                    let field_type = self.resolve_type(&field_storage_type(field));
                    let field_value = self
                        .builder
                        .build_extract_value(
                            object,
                            index as u32,
                            &format!("async.payload.{}.value", field.name),
                        )
                        .map_err(|error| error.to_string())?;
                    let field_destination = self
                        .builder
                        .build_struct_gep(
                            object_type,
                            destination,
                            index as u32,
                            &format!("async.payload.{}.slot", field.name),
                        )
                        .map_err(|error| error.to_string())?;
                    self.emit_async_clone_value_into(field_destination, field_value, &field_type)?;
                }
            }
            // Same shape as `Named`/`Object` just above, positional rather than
            // named: without this, a tuple carrying an owned element (a
            // `string`) fell through to the catch-all below, which stores the
            // struct as-is, the literal/borrowed pointer inside it, never
            // cloned. The caller then believes it owns a fresh allocation
            // (this function's whole point) and frees that pointer at scope
            // exit, which is a `free` on a `@str`-style global constant, not a
            // heap chunk: `munmap_chunk(): invalid pointer`.
            Type::Tuple(elements) => {
                let tuple_type = self.llvm_type(&ty).into_struct_type();
                let tuple = value.into_struct_value();
                for (index, element_type) in elements.iter().enumerate() {
                    let element_type = self.resolve_type(element_type);
                    let element_value = self
                        .builder
                        .build_extract_value(
                            tuple,
                            index as u32,
                            &format!("async.payload.tuple.{index}.value"),
                        )
                        .map_err(|error| error.to_string())?;
                    let element_destination = self
                        .builder
                        .build_struct_gep(
                            tuple_type,
                            destination,
                            index as u32,
                            &format!("async.payload.tuple.{index}.slot"),
                        )
                        .map_err(|error| error.to_string())?;
                    self.emit_async_clone_value_into(
                        element_destination,
                        element_value,
                        &element_type,
                    )?;
                }
            }
            _ => {
                self.builder.build_store(destination, value).unwrap();
            }
        }
        Ok(())
    }

    pub(super) fn emit_async_array_element_clone(
        &mut self,
        element: &Type,
    ) -> Result<FunctionValue<'ctx>, String> {
        let element = self.resolve_type(element);
        let symbol = format!("__tyrus_clone_async_element_{}", mangle_type(&element));
        if let Some(function) = self.module.get_function(&symbol) {
            return Ok(function);
        }
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let function = self.module.add_function(
            &symbol,
            self.context
                .void_type()
                .fn_type(&[pointer.into(), pointer.into()], false),
            None,
        );
        let outer = self.builder.get_insert_block();
        let entry = self.context.append_basic_block(function, "entry");
        self.builder.position_at_end(entry);
        let destination = function.get_nth_param(0).unwrap().into_pointer_value();
        let source = function.get_nth_param(1).unwrap().into_pointer_value();
        let value = self
            .builder
            .build_load(self.llvm_type(&element), source, "async.element.source")
            .unwrap();
        self.emit_async_clone_value_into(destination, value, &element)?;
        self.builder.build_return(None).unwrap();
        if let Some(outer) = outer {
            self.builder.position_at_end(outer);
        }
        Ok(function)
    }

    pub(super) fn emit_async_array_element_drop(
        &mut self,
        element: &Type,
    ) -> Result<FunctionValue<'ctx>, String> {
        let element = self.resolve_type(element);
        let symbol = format!("__tyrus_drop_async_element_{}", mangle_type(&element));
        if let Some(function) = self.module.get_function(&symbol) {
            return Ok(function);
        }
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let function = self.module.add_function(
            &symbol,
            self.context.void_type().fn_type(&[pointer.into()], false),
            None,
        );
        let outer = self.builder.get_insert_block();
        let entry = self.context.append_basic_block(function, "entry");
        self.builder.position_at_end(entry);
        let slot = function.get_first_param().unwrap().into_pointer_value();
        self.emit_async_drop_value_in_place(function, slot, &element)?;
        if !self.current_block_terminated() {
            self.builder.build_return(None).unwrap();
        }
        if let Some(outer) = outer {
            self.builder.position_at_end(outer);
        }
        Ok(function)
    }

    pub(crate) fn emit_async_cleanup_source_expression(
        &mut self,
        value: BasicValueEnum<'ctx>,
        ty: &Type,
        expression: &Expr,
    ) -> Result<(), String> {
        if matches!(expression.kind(), ExprKind::Null | ExprKind::None) {
            return Ok(());
        }
        let ty = self.resolve_type(ty);
        // Widening a bare value into `T?` registers a plan describing the *box*
        // that widening allocated, and the shortcut below releases the source
        // under it: the box, and nothing reachable through it. That is right
        // for a payload the clone moved into the destination and wrong for one
        // the clone retained. `HttpServer` is the second case, because the
        // frame slot takes a reference of its own, so the source box is left
        // holding a reference nothing will ever drop. Ninety-six bytes per server
        // started, hidden behind the box's own plan, which is why this runs
        // ahead of it and why the non-optional form was already correct.
        // Only the reference is released here; the box stays for the plan.
        if self.owned_http_server_expression(expression)
            && matches!(
                transparent_codegen_type(&ty),
                Type::Optional(inner)
                    if matches!(
                        transparent_codegen_type(inner),
                        Type::Named(name) if name == "HttpServer"
                    )
            )
        {
            let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
            let function = self
                .builder
                .get_insert_block()
                .and_then(|block| block.get_parent())
                .ok_or("internal: optional server cleanup outside function")?;
            let box_pointer = value.into_pointer_value();
            let release = self
                .context
                .append_basic_block(function, "async.source.http_server.release");
            let next = self
                .context
                .append_basic_block(function, "async.source.http_server.next");
            let present = self
                .builder
                .build_is_not_null(box_pointer, "async.source.http_server.present")
                .unwrap();
            self.builder
                .build_conditional_branch(present, release, next)
                .unwrap();
            self.builder.position_at_end(release);
            let server = self
                .builder
                .build_load(pointer, box_pointer, "async.source.http_server")
                .map_err(|error| error.to_string())?
                .into_pointer_value();
            let free = self.declare_libc_fn("tyrus_http_server_free", &[pointer.into()], None);
            self.builder.build_call(free, &[server.into()], "").unwrap();
            self.builder.build_unconditional_branch(next).unwrap();
            self.builder.position_at_end(next);
        }
        // An exact pending entry is the authoritative ownership description of
        // this source. The clone now owns an independent copy, so release the
        // source under its recorded plan and stop: reconstructing the release
        // from expression shape loses distinctions such as an optional box
        // that owns its string payload versus one that only owns the box.
        if let Some(plan) = self.take_owned_native_result(value) {
            self.emit_owned_native_release(value, &ty, &plan);
            return Ok(());
        }
        // Reference-counted native handles cross an async function boundary
        // by borrow, like any other argument. The callee's frame retained a
        // reference of its own in `store_async_frame_parameter`, so an
        // identifier source keeps owning the reference it already had and
        // nothing is released here. This used to be a move that zeroed the
        // caller's slot, which the checker never enforced: `await
        // produce(tx); await tx.send(2);` compiled and dereferenced null.
        if async_ref_counted_native_handle(&ty) {
            if let ExprKind::Ident(_) = expression.kind() {
                return Ok(());
            }
            // Only an identifier transfers an existing binding's reference
            // into the callee. A constructor or another fresh expression was
            // retained while being copied into the destination frame, so its
            // original reference still has to reach the type-specific cleanup
            // below. Returning here leaked one Arc allocation for every
            // Mutex, RwLock, and Semaphore constructed inside an async frame.
        }
        let removed_direct = false;
        // `value` is not always the same SSA register the call itself
        // registered: reloaded out of a box (the recursive `Type::Optional`
        // arm below, for a bare value boxed into `T?`) or out of a `??`'s
        // phi, it is a different register holding the same runtime pointer,
        // so the direct forget above never matches it by identity. The
        // pending entry then survives to be swept and freed a second time,
        // this once double-freed `const label: string? = "a".toUpperCase();`
        // for exactly that reason. Falling back to a type-keyed removal, the
        // same way `owned_user_function_call` already does for a user
        // function's own owned result, covers a native method call too: any
        // expression `async_owned_string_expression` already treats as
        // provably an allocation is about to be freed by shape below, so its
        // registration (if the direct forget missed it) must go now as well.
        if !removed_direct
            && (self.owned_user_function_call(expression)
                || self.async_owned_string_expression(expression)
                || self.owned_algorithm_method_call(expression))
        {
            if let Some(index) = self
                .pending_owned_native_results
                .iter()
                .rposition(|(_, pending_type, _)| self.resolve_type(pending_type) == ty)
            {
                self.pending_owned_native_results.remove(index);
            }
        }
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let transfers_native_handle = match transparent_codegen_type(&ty) {
            Type::Apply { name, args }
                if args.len() == 1
                    && matches!(
                        name.as_str(),
                        "Sender"
                            | "Receiver"
                            | "Mutex"
                            | "MutexGuard"
                            | "RwLock"
                            | "RwReadGuard"
                            | "RwWriteGuard"
                    ) =>
            {
                true
            }
            Type::Named(name)
                if matches!(
                    name.as_str(),
                    "DigestStream"
                        | "TcpStream"
                        | "TcpListener"
                        | "UdpSocket"
                        | "Semaphore"
                        | "SemaphorePermit"
                        | "WebSocket"
                ) =>
            {
                true
            }
            _ => false,
        };
        if transfers_native_handle {
            if let ExprKind::Ident(name) = expression.kind() {
                if self.async_frame_owns_value(name) {
                    // The async callee stored this exact handle in its own
                    // frame. The checker has already made the source binding
                    // unusable after the move, so its frame slot must stop
                    // claiming the same reference before either frame drops.
                    self.mark_async_frame_value_initialized(name, false);
                } else if !self.async_results.is_empty() {
                    // A captured parameter is borrowed from the closure
                    // environment, whose destructor remains its owner. The
                    // callee stored the same handle, so give that frame an
                    // independent reference instead of trying to transfer a
                    // capture slot the environment itself owns.
                    let retain = match transparent_codegen_type(&ty) {
                        Type::Apply { name, args }
                            if args.len() == 1
                                || (args.len() == 2
                                    && matches!(
                                        name.as_str(),
                                        "DuplexStream" | "TransformStream"
                                    )) =>
                        {
                            match name.as_str() {
                                "Sender" => Some("tyrus_channel_sender_retain"),
                                "Receiver" => Some("tyrus_channel_receiver_retain"),
                                "ReadableStream" => Some("tyrus_readable_stream_retain"),
                                "WritableStream" => Some("tyrus_writable_stream_retain"),
                                "DuplexStream" => Some("tyrus_duplex_stream_retain"),
                                "TransformStream" => Some("tyrus_transform_stream_retain"),
                                "Mutex" => Some("tyrus_mutex_retain"),
                                "RwLock" => Some("tyrus_rwlock_retain"),
                                _ => None,
                            }
                        }
                        Type::Named(name) if name == "Semaphore" => Some("tyrus_semaphore_retain"),
                        Type::Named(name) if name == "ChildProcess" => {
                            Some("tyrus_child_process_retain")
                        }
                        Type::Named(name) if name == "WebSocket" => Some("tyrus_websocket_retain"),
                        _ => None,
                    };
                    if let Some(retain) = retain {
                        let retain =
                            self.declare_libc_fn(retain, &[pointer.into()], Some(pointer.into()));
                        self.builder
                            .build_call(retain, &[value.into_pointer_value().into()], "")
                            .unwrap();
                    }
                } else {
                    self.dispose_owned_native_binding(name);
                }
                return Ok(());
            }
        }
        match transparent_codegen_type(&ty) {
            Type::Apply { name, args }
                if (name == "Promise" || name == "JoinHandle")
                    && args.len() == 1
                    && (self.owned_promise_expression(expression)
                        || self.owned_join_handle_expression(expression)) =>
            {
                let free = self.declare_libc_fn("tyrus_promise_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into_pointer_value().into()], "")
                    .unwrap();
            }
            // `Mutex<T>` mirrors the `Promise`/`JoinHandle` arm above for the
            // same reason: `emit_async_clone_value_into` always retains a
            // `Mutex<T>` clone, which is correct for capturing an *existing*
            // binding into a `spawn`ed closure (source and clone each need
            // their own reference) but leaves a fresh constructor call's
            // pre-retain reference (this `value`) with nowhere left to go
            // when the destination is a plain local instead. Freeing it here
            // turns that case back into a plain move.
            Type::Apply { name, args }
                if name == "Mutex"
                    && args.len() == 1
                    && self.owned_mutex_expression(expression) =>
            {
                let free = self.declare_libc_fn("tyrus_mutex_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into_pointer_value().into()], "")
                    .unwrap();
            }
            // `RwLock<T>` mirrors `Mutex<T>` above for the same reason.
            Type::Apply { name, args }
                if name == "RwLock"
                    && args.len() == 1
                    && self.owned_rwlock_expression(expression) =>
            {
                let free = self.declare_libc_fn("tyrus_rwlock_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into_pointer_value().into()], "")
                    .unwrap();
            }
            // `Semaphore` mirrors `Mutex<T>`/`RwLock<T>` above for the same
            // reason.
            Type::Named(name)
                if name == "Semaphore" && self.owned_semaphore_expression(expression) =>
            {
                let free = self.declare_libc_fn("tyrus_semaphore_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into_pointer_value().into()], "")
                    .unwrap();
            }
            // `HttpServer` mirrors `Semaphore` above for the same reason. The
            // frame retains the handle on its way into a slot, which is what a
            // capture of an existing binding needs, and leaves a fresh
            // `app.start(...)`'s own reference (this `value`) with nowhere
            // left to go when the destination is a local instead. Freeing it
            // here turns that case back into a plain move. Ninety-six bytes per
            // server started, which is what `spawn_http_server`'s `Arc` costs.
            Type::Named(name)
                if name == "HttpServer" && self.owned_http_server_expression(expression) =>
            {
                let free = self.declare_libc_fn("tyrus_http_server_free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into_pointer_value().into()], "")
                    .unwrap();
            }
            // `removed_direct` alone already proves this exact value was
            // independently registered as an owned allocation elsewhere
            // (identity-matched above), a source expression this predicate
            // does not otherwise recognize, such as a template literal
            // (`` `Hello, ${name}!` ``, which registers its own result at
            // construction but whose shape `async_owned_string_expression`
            // never learned), still needs freeing here, not silently
            // forgotten.
            Type::Str if removed_direct || self.async_owned_string_expression(expression) => {
                self.emit_string_release(value.into_struct_value())
                    .expect("releasing an async temporary is always emittable");
            }
            // A native crypto call returning a claims aggregate
            // (`jwt.verify(...)`) is neither a user function nor an array
            // method, so neither predicate above recognizes it. It also never
            // leaves a pending registration to identity-match: inside an async
            // function `record_owned_native_result` is a no-op by design,
            // because a value *moved* into the frame must not be freed at its
            // source. This aggregate is not moved, `emit_async_clone_value_
            // into` `strdup`s each string field, so the original buffers from
            // `tyrus_json_document_get_string` leak unless freed right here.
            _ if (self.owned_user_function_call(expression)
                || self.owned_array_method_call(expression)
                || self.owned_crypto_claims_call(expression))
                && self.async_owned_value_supported(&ty) =>
            {
                self.emit_owned_native_value_free(value, &ty);
            }
            Type::Optional(_) if self.async_owned_array_removal(expression) => {
                self.emit_owned_native_value_free(value, &ty);
            }
            // `Receiver.tryRecv()` hands back the very box `trySend` allocated
            // for the message, a real `T?`, which is why the arm below (for a
            // bare value boxed *here*) skips it, and why nothing was freeing
            // it: the frame clones the box and releases the clone, leaving the
            // original with no owner. Eight bytes per receive.
            //
            // Released through the ordinary drop glue rather than a bare
            // `free`, so a payload that owns memory has that released too and a
            // `Copy` one still costs nothing: the glue loads the box, drops the
            // value inside under its own type, then frees the box.
            //
            // Balanced because this runs only *after* the destination has been
            // cloned (that is what this function is for) and cloning a
            // `string` shares its buffer, taking a reference of its own. The
            // source's reference is then this one's to drop. A payload that
            // owns nothing (a literal over `.rodata`, any number) makes the
            // inner release a no-op through the same ownership bit that already
            // decides it everywhere else.
            Type::Optional(_) if self.owned_channel_receive_expression(expression) => {
                self.emit_owned_native_value_free(value, &ty);
            }
            // `tryLock`/`tryRead`/`tryWrite`/`tryAcquire` return a fresh
            // optional box around a unique guard. The frame clone allocates a
            // new box and plain-stores that unique pointer into it. Free only
            // the now-empty source container: deep-dropping it would release
            // the guard that the destination frame has just taken ownership
            // of, while leaving it allocated leaks one box per acquisition.
            Type::Optional(_) if self.owned_optional_sync_guard_expression(expression) => {
                let free = self.declare_libc_fn("free", &[pointer.into()], None);
                self.builder
                    .build_call(free, &[value.into_pointer_value().into()], "")
                    .unwrap();
            }
            Type::Optional(inner)
                if !matches!(
                    self.expr_type_hint(expression)
                        .map(|source| self.resolve_type(&source)),
                    Some(Type::Optional(_))
                ) =>
            {
                let source = value.into_pointer_value();
                let function = self
                    .builder
                    .get_insert_block()
                    .and_then(|block| block.get_parent())
                    .ok_or("internal: optional argument cleanup outside function")?;
                let release = self
                    .context
                    .append_basic_block(function, "async.argument.optional.release");
                let next = self
                    .context
                    .append_basic_block(function, "async.argument.optional.next");
                let present = self
                    .builder
                    .build_is_not_null(source, "async.argument.optional.present")
                    .unwrap();
                self.builder
                    .build_conditional_branch(present, release, next)
                    .unwrap();
                self.builder.position_at_end(release);
                // The widening box owns its slot, while ownership of values inside
                // that slot depends on the source expression. Reuse the recursive,
                // expression-aware cleanup so dynamic object fields and array
                // elements are released without ever freeing literals or bindings
                // borrowed from another scope.
                let inner_type = self.resolve_type(inner);
                let inner_value = self
                    .builder
                    .build_load(
                        self.llvm_type(&inner_type),
                        source,
                        "async.argument.optional.inner",
                    )
                    .unwrap();
                self.emit_async_cleanup_source_expression(inner_value, &inner_type, expression)?;
                let free = self.declare_libc_fn("free", &[pointer.into()], None);
                self.builder.build_call(free, &[source.into()], "").unwrap();
                if !self.current_block_terminated() {
                    self.builder.build_unconditional_branch(next).unwrap();
                }
                self.builder.position_at_end(next);
            }
            Type::Array(element) if element.is_copy() => {
                // `removed_direct` alone already proves this exact value was
                // independently registered as an owned allocation elsewhere
                // (identity-matched above), a native call this predicate
                // does not otherwise recognize, such as a `tyrus:crypto`
                // namespace method (`hmac.sha256(...)`, `digest.sha256(...)`),
                // still needs its buffer freed here, not silently forgotten.
                if removed_direct || self.async_owned_copy_array_expression(expression) {
                    let data = self
                        .builder
                        .build_extract_value(
                            value.into_struct_value(),
                            0,
                            "async.return.source.array.data",
                        )
                        .unwrap();
                    let free = self.declare_libc_fn("free", &[pointer.into()], None);
                    self.builder.build_call(free, &[data.into()], "").unwrap();
                }
            }
            Type::Array(element) if matches!(transparent_codegen_type(element), Type::Str) => {
                if let Some(mode) = self.async_string_array_ownership_mode(expression) {
                    let slot = self
                        .builder
                        .build_alloca(self.llvm_type(&ty), "async.return.source.string.array")
                        .unwrap();
                    self.builder.build_store(slot, value).unwrap();
                    if mode == 1 {
                        let array = value.into_struct_value();
                        let data = self
                            .builder
                            .build_extract_value(array, 0, "async.return.source.array.data")
                            .unwrap();
                        let free = self.declare_libc_fn("free", &[pointer.into()], None);
                        self.builder.build_call(free, &[data.into()], "").unwrap();
                    } else {
                        let drop_contents = self.declare_libc_fn(
                            "tyrus_array_drop_string_contents",
                            &[pointer.into()],
                            None,
                        );
                        self.builder
                            .build_call(drop_contents, &[slot.into()], "")
                            .unwrap();
                    }
                }
            }
            Type::Array(element) => {
                let ExprKind::ArrayLit(elements) = expression.kind() else {
                    return Ok(());
                };
                let array = value.into_struct_value();
                let data = self
                    .builder
                    .build_extract_value(array, 0, "async.return.source.array.data")
                    .unwrap()
                    .into_pointer_value();
                let element_type = self.resolve_type(element);
                let llvm_element = self.llvm_type(&element_type);
                for (index, element_expression) in elements.iter().enumerate() {
                    let element_pointer = unsafe {
                        self.builder
                            .build_gep(
                                llvm_element,
                                data,
                                &[self.context.i64_type().const_int(index as u64, false)],
                                "async.return.source.array.element",
                            )
                            .unwrap()
                    };
                    let element_value = self
                        .builder
                        .build_load(
                            llvm_element,
                            element_pointer,
                            "async.return.source.array.element.value",
                        )
                        .unwrap();
                    self.emit_async_cleanup_source_expression(
                        element_value,
                        &element_type,
                        element_expression,
                    )?;
                }
                let free = self.declare_libc_fn("free", &[pointer.into()], None);
                self.builder.build_call(free, &[data.into()], "").unwrap();
            }
            Type::Union(variants) if matches!(expression.kind(), ExprKind::ObjectLit(_)) => {
                // A discriminated object literal widened to a union has one
                // statically known payload. Clone-before-return preserves that
                // payload for the caller; release the original payload here so
                // its field-level pending results cannot escape into codegen of
                // the next function (where their SSA values would not dominate).
                let concrete = self.union_variant_for_expr(expression, variants);
                let source = self
                    .builder
                    .build_alloca(self.llvm_type(&ty), "union.return.source")
                    .unwrap();
                self.builder.build_store(source, value).unwrap();
                let payload = self.load_union_payload(
                    variants,
                    source,
                    &concrete,
                    "union.return.source.payload",
                )?;
                if let Some(index) =
                    self.pending_owned_native_results
                        .iter()
                        .rposition(|(_, pending_type, _)| {
                            self.resolve_type(pending_type) == self.resolve_type(&concrete)
                        })
                {
                    let (_, _, plan) = self.pending_owned_native_results.remove(index);
                    self.emit_owned_native_release(payload, &concrete, &plan);
                }
            }
            Type::Named(_) | Type::Object(_) => {
                // An `ObjectUpdate` (`{ ...base, field: value }`) only owns
                // its *overridden* fields, the base's own fields are
                // aliased through it, not owned by this expression, which
                // `values.iter().find` below already expresses correctly: a
                // field absent from `values` finds nothing and is skipped.
                // Recognizing the shape at all is what was missing: this
                // walk only ever matched `ObjectLit`, so an update's own
                // override, most commonly a `T?` field boxed here, since
                // `emit_optional_box` never registers its own release,
                // reached no recursive cleanup and leaked.
                let values = match expression.kind() {
                    ExprKind::ObjectLit(values) => values,
                    ExprKind::ObjectUpdate { fields, .. } => fields,
                    _ => return Ok(()),
                };
                let fields = self
                    .async_object_fields(&ty)
                    .ok_or_else(|| format!("internal: async return object `{ty}` has no fields"))?;
                let object = value.into_struct_value();
                for (index, field) in fields.iter().enumerate() {
                    let Some((_, field_expression)) =
                        values.iter().find(|(name, _)| name == &field.name)
                    else {
                        continue;
                    };
                    let field_type = self.resolve_type(&field_storage_type(field));
                    if field_type.is_copy() {
                        continue;
                    }
                    let field_value = self
                        .builder
                        .build_extract_value(
                            object,
                            index as u32,
                            &format!("async.return.source.{}", field.name),
                        )
                        .unwrap();
                    self.emit_async_cleanup_source_expression(
                        field_value,
                        &field_type,
                        field_expression,
                    )?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub(crate) fn emit_async_object_payload_drop(
        &mut self,
        ty: &Type,
    ) -> Result<FunctionValue<'ctx>, String> {
        let symbol = format!(
            "__tyrus_drop_async_payload_{}",
            mangle_type(&self.resolve_type(ty))
        );
        if let Some(function) = self.module.get_function(&symbol) {
            return Ok(function);
        }
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let function = self.module.add_function(
            &symbol,
            self.context.void_type().fn_type(&[pointer.into()], false),
            None,
        );
        let entry = self.context.append_basic_block(function, "entry");
        let outer_block = self.builder.get_insert_block();
        self.builder.position_at_end(entry);
        let payload = function.get_first_param().unwrap().into_pointer_value();
        self.emit_async_drop_value_in_place(function, payload, ty)?;
        let free = self.declare_libc_fn("free", &[pointer.into()], None);
        self.builder
            .build_call(free, &[payload.into()], "")
            .unwrap();
        self.builder.build_return(None).unwrap();
        if let Some(block) = outer_block {
            self.builder.position_at_end(block);
        }
        Ok(function)
    }

    pub(crate) fn emit_async_drop_value_in_place(
        &mut self,
        function: FunctionValue<'ctx>,
        slot: PointerValue<'ctx>,
        ty: &Type,
    ) -> Result<(), String> {
        let ty = self.resolve_type(ty);
        // `Result<T, E>` uses the tagged-union layout. Dispatch its drop glue
        // through the same variant walker so only the active payload is
        // released. Without this normalization, deep cleanup treated Result
        // as an unknown aggregate and silently left its payload untouched.
        let result_union = match transparent_codegen_type(&ty) {
            Type::Result { success, error } => Some(Type::Union(vec![
                success.as_ref().clone(),
                error.as_ref().clone(),
            ])),
            _ => None,
        };
        let drop_ty = result_union.as_ref().unwrap_or(&ty);
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        match transparent_codegen_type(drop_ty) {
            Type::Named(name) if name == "DigestStream" => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.digest.stream")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let release = self
                    .context
                    .append_basic_block(function, "drop.digest.stream");
                let next = self
                    .context
                    .append_basic_block(function, "drop.digest.stream.next");
                let present = self
                    .builder
                    .build_is_not_null(value, "async.payload.drop.digest.stream.present")
                    .unwrap();
                self.builder
                    .build_conditional_branch(present, release, next)
                    .unwrap();
                self.builder.position_at_end(release);
                let free = self.declare_libc_fn(
                    "tyrus_crypto_digest_stream_free",
                    &[pointer.into()],
                    None,
                );
                self.builder.build_call(free, &[value.into()], "").unwrap();
                self.builder.build_unconditional_branch(next).unwrap();
                self.builder.position_at_end(next);
            }
            Type::Named(name) if name == "TcpStream" => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.tcp.stream")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let release = self.context.append_basic_block(function, "drop.tcp.stream");
                let next = self
                    .context
                    .append_basic_block(function, "drop.tcp.stream.next");
                let present = self
                    .builder
                    .build_is_not_null(value, "async.payload.drop.tcp.stream.present")
                    .unwrap();
                self.builder
                    .build_conditional_branch(present, release, next)
                    .unwrap();
                self.builder.position_at_end(release);
                let free =
                    self.declare_libc_fn("tyrus_net_tcp_stream_free", &[pointer.into()], None);
                self.builder.build_call(free, &[value.into()], "").unwrap();
                self.builder.build_unconditional_branch(next).unwrap();
                self.builder.position_at_end(next);
            }
            Type::Apply { name, args } if name == "Sender" && args.len() == 1 => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.sender")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let free =
                    self.declare_libc_fn("tyrus_channel_sender_free", &[pointer.into()], None);
                self.builder.build_call(free, &[value.into()], "").unwrap();
            }
            Type::Apply { name, args } if name == "Receiver" && args.len() == 1 => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.receiver")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let free =
                    self.declare_libc_fn("tyrus_channel_receiver_free", &[pointer.into()], None);
                self.builder.build_call(free, &[value.into()], "").unwrap();
            }
            Type::Apply { name, args }
                if matches!(name.as_str(), "ReadableStream" | "WritableStream")
                    && args.len() == 1 =>
            {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.stream")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let symbol = if name == "ReadableStream" {
                    "tyrus_readable_stream_free"
                } else {
                    "tyrus_writable_stream_free"
                };
                let free = self.declare_libc_fn(symbol, &[pointer.into()], None);
                self.builder.build_call(free, &[value.into()], "").unwrap();
            }
            Type::Apply { name, args }
                if matches!(name.as_str(), "DuplexStream" | "TransformStream")
                    && args.len() == 2 =>
            {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.composite_stream")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let symbol = if name == "DuplexStream" {
                    "tyrus_duplex_stream_free"
                } else {
                    "tyrus_transform_stream_free"
                };
                let free = self.declare_libc_fn(symbol, &[pointer.into()], None);
                self.builder.build_call(free, &[value.into()], "").unwrap();
            }
            Type::Apply { name, args } if name == "Mutex" && args.len() == 1 => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.mutex")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let free = self.declare_libc_fn("tyrus_mutex_free", &[pointer.into()], None);
                self.builder.build_call(free, &[value.into()], "").unwrap();
            }
            Type::Apply { name, args } if name == "MutexGuard" && args.len() == 1 => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.mutex_guard")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let unlock =
                    self.declare_libc_fn("tyrus_mutex_guard_unlock", &[pointer.into()], None);
                self.builder
                    .build_call(unlock, &[value.into()], "")
                    .unwrap();
            }
            Type::Apply { name, args } if name == "RwLock" && args.len() == 1 => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.rwlock")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let free = self.declare_libc_fn("tyrus_rwlock_free", &[pointer.into()], None);
                self.builder.build_call(free, &[value.into()], "").unwrap();
            }
            Type::Apply { name, args } if name == "RwReadGuard" && args.len() == 1 => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.rwlock_read_guard")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let unlock =
                    self.declare_libc_fn("tyrus_rwlock_read_guard_unlock", &[pointer.into()], None);
                self.builder
                    .build_call(unlock, &[value.into()], "")
                    .unwrap();
            }
            Type::Apply { name, args } if name == "RwWriteGuard" && args.len() == 1 => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.rwlock_write_guard")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let unlock = self.declare_libc_fn(
                    "tyrus_rwlock_write_guard_unlock",
                    &[pointer.into()],
                    None,
                );
                self.builder
                    .build_call(unlock, &[value.into()], "")
                    .unwrap();
            }
            Type::Named(name) if name == "Semaphore" => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.semaphore")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let free = self.declare_libc_fn("tyrus_semaphore_free", &[pointer.into()], None);
                self.builder.build_call(free, &[value.into()], "").unwrap();
            }
            Type::Named(name) if name == "HttpServer" => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.http_server")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                // Releasing the handle does not stop the server: it drops one
                // reference, and a program that wanted the server stopped says
                // so with `close()`.
                let free = self.declare_libc_fn("tyrus_http_server_free", &[pointer.into()], None);
                self.builder.build_call(free, &[value.into()], "").unwrap();
            }
            Type::Named(name) if name == "ChildProcess" => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.child_process")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let free =
                    self.declare_libc_fn("tyrus_child_process_free", &[pointer.into()], None);
                self.builder.build_call(free, &[value.into()], "").unwrap();
            }
            Type::Named(name) if name == "WebSocket" => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.websocket")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let free = self.declare_libc_fn("tyrus_websocket_free", &[pointer.into()], None);
                self.builder.build_call(free, &[value.into()], "").unwrap();
            }
            // Unlike the router below, a response is a handle the program
            // *can* give up, with `close()`. The two cannot both free it, so
            // `close()` gives its ownership up where it stands: it writes a
            // null back into the slot and clears the initialization bit, which
            // is what keeps this arm from running at all on that path, and
            // `tyrus_http_client_response_free` ignores a null besides.
            // Without this arm, every response a program read and did not
            // explicitly close leaked, which is every response in the
            // documentation, since `close()` appears nowhere in it.
            Type::Named(name)
                if matches!(
                    name.as_str(),
                    "HttpClientResponse" | "HttpClientStreamResponse"
                ) =>
            {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.http_response")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let free = self.declare_libc_fn(
                    if name == "HttpClientResponse" {
                        "tyrus_http_client_response_free"
                    } else {
                        "tyrus_http_client_stream_response_free"
                    },
                    &[pointer.into()],
                    None,
                );
                self.builder.build_call(free, &[value.into()], "").unwrap();
            }
            Type::Named(name) if name == "HttpRouter" => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.http_router")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let free = self.declare_libc_fn("tyrus_http_router_free", &[pointer.into()], None);
                self.builder.build_call(free, &[value.into()], "").unwrap();
            }
            Type::Named(name) if name == "SemaphorePermit" => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.semaphore_permit")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let release =
                    self.declare_libc_fn("tyrus_semaphore_permit_release", &[pointer.into()], None);
                self.builder
                    .build_call(release, &[value.into()], "")
                    .unwrap();
            }
            Type::Named(name) if name == "TcpListener" => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.tcp.listener")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let release = self
                    .context
                    .append_basic_block(function, "drop.tcp.listener");
                let next = self
                    .context
                    .append_basic_block(function, "drop.tcp.listener.next");
                let present = self
                    .builder
                    .build_is_not_null(value, "async.payload.drop.tcp.listener.present")
                    .unwrap();
                self.builder
                    .build_conditional_branch(present, release, next)
                    .unwrap();
                self.builder.position_at_end(release);
                let free =
                    self.declare_libc_fn("tyrus_net_tcp_listener_free", &[pointer.into()], None);
                self.builder.build_call(free, &[value.into()], "").unwrap();
                self.builder.build_unconditional_branch(next).unwrap();
                self.builder.position_at_end(next);
            }
            Type::Named(name) if name == "UdpSocket" => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.udp.socket")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let release = self.context.append_basic_block(function, "drop.udp.socket");
                let next = self
                    .context
                    .append_basic_block(function, "drop.udp.socket.next");
                let present = self
                    .builder
                    .build_is_not_null(value, "async.payload.drop.udp.socket.present")
                    .unwrap();
                self.builder
                    .build_conditional_branch(present, release, next)
                    .unwrap();
                self.builder.position_at_end(release);
                let free =
                    self.declare_libc_fn("tyrus_net_udp_socket_free", &[pointer.into()], None);
                self.builder.build_call(free, &[value.into()], "").unwrap();
                self.builder.build_unconditional_branch(next).unwrap();
                self.builder.position_at_end(next);
            }
            // A literal type is stored as whatever its literal is, which
            // `llvm_type` and `type_layout` have always resolved through
            // `lit_underlying_type` while the two walkers here did not. So a
            // `kind: "failed"` field was laid out as a `string`, decoded into an
            // allocated one, and then released by nobody: one string per
            // discriminated union read back from JSON. `async_owned_value_
            // supported` already answers `true` for `Type::Lit`, which is what
            // made the omission a leak rather than a refusal.
            Type::Lit(expr) => {
                let underlying = self.lit_underlying_type(expr);
                self.emit_async_drop_value_in_place(function, slot, &underlying)?;
            }
            Type::Str => {
                // Loads the whole string and releases it through its ownership
                // bit, rather than loading the first eight bytes as a pointer
                // and freeing those. The old shape assumed field zero is always
                // an address; it is text in a value that carries its own, and
                // `free` on `"alpha,be"` is what that assumption looks like
                // when it is wrong.
                let value = self
                    .builder
                    .build_load(self.string_abi_type(), slot, "async.payload.drop.string")
                    .map_err(|error| error.to_string())?
                    .into_struct_value();
                self.emit_string_release(value)?;
            }
            Type::Array(element) if matches!(transparent_codegen_type(element), Type::Str) => {
                let drop_array = self.declare_libc_fn(
                    "tyrus_array_drop_string_contents",
                    &[pointer.into()],
                    None,
                );
                self.builder
                    .build_call(drop_array, &[slot.into()], "")
                    .unwrap();
            }
            Type::Array(element) if element.is_copy() => {
                let array = self
                    .builder
                    .build_load(self.llvm_type(&ty), slot, "async.payload.drop.copy.array")
                    .unwrap()
                    .into_struct_value();
                let data = self
                    .builder
                    .build_extract_value(array, 0, "async.payload.drop.copy.array.data")
                    .unwrap();
                let free = self.declare_libc_fn("free", &[pointer.into()], None);
                self.builder.build_call(free, &[data.into()], "").unwrap();
            }
            Type::Array(element) => {
                let drop_element = self.emit_async_array_element_drop(element)?;
                let element_size = self.llvm_type(element).size_of().ok_or_else(|| {
                    format!("error: async array element `{element}` must be sized")
                })?;
                // The runtime takes this width as `u64` on both targets, not
                // `usize`: element sizes travel at a fixed width so the array
                // helpers keep one signature everywhere. Declaring it as
                // `usize` made the call pass an `i64` into an `i32` parameter
                // on wasm, which LLVM rejects.
                let drop_contents = self.declare_libc_fn(
                    "tyrus_array_drop_owned_contents",
                    &[
                        pointer.into(),
                        self.context.i64_type().into(),
                        pointer.into(),
                    ],
                    None,
                );
                self.builder
                    .build_call(
                        drop_contents,
                        &[
                            slot.into(),
                            element_size.into(),
                            drop_element.as_global_value().as_pointer_value().into(),
                        ],
                        "",
                    )
                    .unwrap();
            }
            Type::Optional(inner) => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.optional")
                    .unwrap()
                    .into_pointer_value();
                let release = self.context.append_basic_block(function, "drop.optional");
                let next = self
                    .context
                    .append_basic_block(function, "drop.optional.next");
                let present = self
                    .builder
                    .build_is_not_null(value, "async.payload.drop.optional.present")
                    .unwrap();
                self.builder
                    .build_conditional_branch(present, release, next)
                    .unwrap();
                self.builder.position_at_end(release);
                self.emit_async_drop_value_in_place(function, value, inner)?;
                let free = self.declare_libc_fn("free", &[pointer.into()], None);
                self.builder.build_call(free, &[value.into()], "").unwrap();
                self.builder.build_unconditional_branch(next).unwrap();
                self.builder.position_at_end(next);
            }
            Type::Union(variants) if Self::union_is_payload_free(variants) => {
                // Every variant is a constant, so nothing here owns anything.
            }
            Type::Union(variants) => {
                let tag = self.load_union_tag(variants, slot)?;
                let merge = self
                    .context
                    .append_basic_block(function, "drop.union.merge");
                let mut next = self.builder.get_insert_block().unwrap();
                for (index, variant) in variants.iter().enumerate() {
                    let release = self
                        .context
                        .append_basic_block(function, "drop.union.variant");
                    let otherwise = if index + 1 == variants.len() {
                        merge
                    } else {
                        self.context.append_basic_block(function, "drop.union.next")
                    };
                    self.builder.position_at_end(next);
                    let is_variant = self
                        .builder
                        .build_int_compare(
                            IntPredicate::EQ,
                            tag,
                            self.context.i8_type().const_int(index as u64, false),
                            "drop.union.matches",
                        )
                        .unwrap();
                    self.builder
                        .build_conditional_branch(is_variant, release, otherwise)
                        .unwrap();
                    self.builder.position_at_end(release);
                    let variant_slot =
                        self.union_payload_slot(variants, slot, variant, "drop.union.payload")?;
                    self.emit_async_drop_value_in_place(function, variant_slot, variant)?;
                    if !self.current_block_terminated() {
                        self.builder.build_unconditional_branch(merge).unwrap();
                    }
                    next = otherwise;
                }
                self.builder.position_at_end(merge);
            }
            // Dropping a handle frees nothing here: what it points at belongs
            // to the runtime, and the program releases it explicitly, the way
            // `server.close()` does. This mirrors the frame that stores a bare
            // handle and releases none of it.
            //
            // Only for a handle the program can actually give up. The arms
            // above are the handles with no such call, and `HttpRouter` is the
            // one that taught the difference: it has no `close()`, so falling
            // through to here left it with no owner at all, which cost a leak
            // per router created in an `async` function. Reaching this arm is a
            // claim that some other call releases the handle, not a default.
            Type::Named(ref name) if tyrus_core::native_handles::is_opaque_handle_name(name) => {}
            Type::Named(_) | Type::Object(_) => {
                let fields = self.async_object_fields(&ty).ok_or_else(|| {
                    format!("internal: async object payload `{ty}` has no fields")
                })?;
                let object_type = self.llvm_type(&ty).into_struct_type();
                for (index, field) in fields.iter().enumerate() {
                    let field_type = self.resolve_type(&field_storage_type(field));
                    if self.is_copy_for_async(&field_type) {
                        continue;
                    }
                    let field_slot = self
                        .builder
                        .build_struct_gep(
                            object_type,
                            slot,
                            index as u32,
                            &format!("async.payload.drop.{}.slot", field.name),
                        )
                        .map_err(|error| error.to_string())?;
                    self.emit_async_drop_value_in_place(function, field_slot, &field_type)?;
                }
            }
            // Same shape as `Named`/`Object` just above, positional rather
            // than named: a tuple built by `Map.entries()` (a `string` key
            // paired with a `Copy` value, say) is the first caller of this,
            // nothing walked a `Type::Tuple` to release an owned element
            // before.
            Type::Tuple(elements) => {
                let tuple_type = self.llvm_type(&ty).into_struct_type();
                for (index, element_type) in elements.iter().enumerate() {
                    let element_type = self.resolve_type(element_type);
                    if element_type.is_copy() {
                        continue;
                    }
                    let element_slot = self
                        .builder
                        .build_struct_gep(
                            tuple_type,
                            slot,
                            index as u32,
                            &format!("async.payload.drop.tuple.{index}.slot"),
                        )
                        .map_err(|error| error.to_string())?;
                    self.emit_async_drop_value_in_place(function, element_slot, &element_type)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}
