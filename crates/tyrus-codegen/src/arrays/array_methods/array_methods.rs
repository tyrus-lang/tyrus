use super::*;

impl<'ctx> Codegen<'ctx> {
    /// Array methods that change how many items the array holds.
    ///
    /// Only these can break a `@minItems`/`@maxItems` declared on the field the
    /// array lives in. `reverse`, `fill` and `copyWithin` rearrange or overwrite
    /// in place and leave the count alone, so re-checking after them would cost
    /// something and prove nothing.
    pub(super) fn array_method_changes_length(method: &str) -> bool {
        matches!(method, "push" | "unshift" | "pop" | "shift" | "splice")
    }

    pub(crate) fn emit_array_method(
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

    pub(super) fn emit_array_method_inner(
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
}
