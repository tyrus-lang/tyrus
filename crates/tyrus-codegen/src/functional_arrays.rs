//! Functional array methods and synchronous typed callback invocation.

use super::*;
use tyrus_core::ast::ExprKind;
use tyrus_core::ast::StmtKind;

pub(super) struct ArrayView<'ctx> {
    pub(super) slot: PointerValue<'ctx>,
    value: inkwell::values::StructValue<'ctx>,
    data: PointerValue<'ctx>,
    length: IntValue<'ctx>,
    array_type: Type,
    pub(super) element_type: Type,
    llvm_array_type: BasicTypeEnum<'ctx>,
}

impl<'ctx> Codegen<'ctx> {
    pub(super) fn emit_functional_array_method(
        &mut self,
        object: &Expr,
        method: &str,
        args: &[Expr],
        expected: Option<&Type>,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if method == "sort" {
            if let ExprKind::Ident(name) = object.kind() {
                if let Some(ownership) = self.async_frame_string_array_ownership(name) {
                    if let Some(ref array_type @ Type::Array(ref element)) =
                        self.expr_type_hint(object)
                    {
                        if matches!(transparent_codegen_type(element.as_ref()), Type::Str) {
                            let slot = self
                                .load_var(name)
                                .map(|(slot, _)| slot)
                                .ok_or_else(|| format!("internal: array `{name}` was not found"))?;
                            let function = self
                                .builder
                                .get_insert_block()
                                .and_then(|block| block.get_parent())
                                .ok_or("internal: async string-array sort outside function")?;
                            self.normalize_async_string_array_for_mutation(
                                function, name, slot, ownership, array_type,
                            )?;
                        }
                    }
                }
            }
        }
        let view = self.functional_array_view(object)?;
        match method {
            "map" => self.emit_map(&view, args, expected),
            "filter" => self.emit_filter(&view, args),
            "partition" => self.emit_partition(&view, args),
            "windows" => self.emit_windows(&view, args),
            "scan" => self.emit_scan(&view, args),
            "unique" => self.emit_unique(&view),
            "uniqueBy" => self.emit_unique_by(&view, args),
            "groupBy" => self.emit_group_by(&view, args),
            "cartesianProduct" => self.emit_cartesian_product(&view, args),
            "zip" => self.emit_zip(&view, args),
            "transpose" => self.emit_transpose(&view),
            "some" => self.emit_predicate_terminal(&view, args, false, true, "some"),
            "every" => self.emit_predicate_terminal(&view, args, true, false, "every"),
            "find" => self.emit_find_variant(&view, args, false, false),
            "findLast" => self.emit_find_variant(&view, args, true, false),
            "findIndex" => self.emit_find_variant(&view, args, false, true),
            "findLastIndex" => self.emit_find_variant(&view, args, true, true),
            "forEach" => self.emit_for_each(&view, args),
            "reduce" => self.emit_reduce(&view, args, expected, false),
            "reduceRight" => self.emit_reduce(&view, args, expected, true),
            "sort" => self.emit_sort(&view, args, false, None),
            "toSorted" => self.emit_sort(&view, args, true, None),
            "flat" => self.emit_flat(&view, args),
            "flatMap" => self.emit_flat_map(&view, args, expected),
            "count" => self.emit_count(&view, args),
            _ => Err(format!(
                "error: unsupported functional array method `{method}`"
            )),
        }
    }

    /// An array view that borrows a tuple's stack slot instead of owning a heap
    /// buffer. Only the three-word `{ data, length, capacity }` header is built;
    /// the elements are not copied, which is what keeps the tuple's advantage
    /// over an array. Safe for readers only: nothing here may grow or free the
    /// view, because the data is not heap memory.
    pub(super) fn borrowed_array_view(
        &mut self,
        slice: crate::arrays::TupleSlice<'ctx>,
        name: &str,
    ) -> Result<ArrayView<'ctx>, String> {
        let array_type = Type::Array(Box::new(slice.element_type.clone()));
        let llvm_array_type = self.llvm_type(&array_type);
        let struct_type = llvm_array_type.into_struct_type();
        let mut value = struct_type.get_undef();
        // `{ data, length, capacity }`: capacity equals length, because a
        // borrowed view has no spare room to grow into. The two size fields are
        // pointer-sized, while `slice.length` is an i64 element count.
        let stored_length = self.truncate_to_usize(slice.length);
        let fields: [BasicValueEnum<'ctx>; 3] = [
            slice.data.into(),
            stored_length.into(),
            stored_length.into(),
        ];
        for (index, field) in fields.into_iter().enumerate() {
            value = self
                .builder
                .build_insert_value(value, field, index as u32, name)
                .map_err(|error| error.to_string())?
                .into_struct_value();
        }
        let slot = self.entry_alloca(llvm_array_type, name).unwrap();
        self.builder.build_store(slot, value).unwrap();
        Ok(ArrayView {
            slot,
            value,
            data: slice.data,
            length: slice.length,
            array_type,
            element_type: slice.element_type,
            llvm_array_type,
        })
    }

    pub(super) fn functional_array_view(
        &mut self,
        object: &Expr,
    ) -> Result<ArrayView<'ctx>, String> {
        // A tuple has no heap buffer, so it is borrowed as an array view over its
        // own stack slot: the functional methods only read the receiver, and the
        // array they return is allocated fresh, so nothing frees or grows the
        // slot behind the view.
        if let Some(slice) = self.tuple_slice(object, "functional_tuple")? {
            return self.borrowed_array_view(slice, "functional_tuple_view");
        }
        let array_type = self
            .expr_type_hint(object)
            .ok_or_else(|| "error: cannot infer array receiver type".to_string())?;
        let Type::Array(element) = transparent_codegen_type(&array_type) else {
            return Err(format!(
                "error: functional method requires an array, found `{array_type}`"
            ));
        };
        let element_type = element.as_ref().clone();
        let llvm_array_type = self.llvm_type(&array_type);
        let slot = if let ExprKind::Ident(name) = object.kind() {
            self.load_var(name)
                .map(|(slot, _)| slot)
                .ok_or_else(|| format!("internal: array `{name}` was not found"))?
        } else {
            let value = self.emit_expr(object)?;
            let slot = self
                .entry_alloca(llvm_array_type, "functional_array_receiver")
                .unwrap();
            self.builder.build_store(slot, value).unwrap();
            slot
        };
        let value = self
            .builder
            .build_load(llvm_array_type, slot, "functional_array")
            .unwrap()
            .into_struct_value();
        let data = self
            .builder
            .build_extract_value(value, 0, "functional_array_data")
            .unwrap()
            .into_pointer_value();
        let length = self
            .builder
            .build_extract_value(value, 1, "functional_array_length")
            .unwrap()
            .into_int_value();
        // Stored pointer-sized in the struct; widened here so the callers can
        // keep doing their index arithmetic in i64 on every target.
        let length = self.extend_to_i64(length);
        Ok(ArrayView {
            slot,
            value,
            data,
            length,
            array_type,
            element_type,
            llvm_array_type,
        })
    }

    fn callback_arity(&self, callback: &Expr) -> Result<usize, String> {
        match callback.kind() {
            ExprKind::ArrowFn { params, .. } => Ok(params.len()),
            ExprKind::Ident(name) => self
                .expr_type_hint(callback)
                .and_then(|ty| match ty {
                    Type::Function { params, .. } => Some(params.len()),
                    _ => None,
                })
                .ok_or_else(|| format!("error: `{name}` is not a callback function")),
            _ => Err("error: array callback must be a function value".to_string()),
        }
    }

    pub(super) fn infer_callback_return_type(
        &self,
        callback: &Expr,
        available_params: &[Type],
    ) -> Option<Type> {
        match callback.kind() {
            ExprKind::Ident(_) => match self.expr_type_hint(callback)? {
                Type::Function { ret, .. } => Some(*ret),
                _ => None,
            },
            ExprKind::ArrowFn {
                params,
                ret_type,
                body,
                ..
            } => {
                if !matches!(ret_type, Type::Infer) {
                    return Some(ret_type.clone());
                }
                let bindings = params
                    .iter()
                    .enumerate()
                    .filter_map(|(index, parameter)| {
                        available_params.get(index).map(|ty| {
                            let name = parameter
                                .pattern
                                .binding_names()
                                .first()
                                .copied()
                                .unwrap_or("param")
                                .to_string();
                            (name, ty.clone())
                        })
                    })
                    .collect::<HashMap<_, _>>();
                body.iter().find_map(|statement| match statement {
                    Stmt {
                        kind: StmtKind::Return(Some(expression)),
                        ..
                    } => self.contextual_expr_type_hint(expression, &bindings),
                    _ => None,
                })
            }
            _ => None,
        }
    }

    pub(super) fn contextual_expr_type_hint(
        &self,
        expression: &Expr,
        bindings: &HashMap<String, Type>,
    ) -> Option<Type> {
        match expression.kind() {
            ExprKind::Ident(name) => bindings
                .get(name)
                .cloned()
                .or_else(|| self.expr_type_hint(expression)),
            ExprKind::IntLit(_) => Some(Type::I32),
            ExprKind::UIntLit(_) => Some(Type::U128),
            ExprKind::FloatLit(_) => Some(Type::F64),
            ExprKind::StrLit(_) | ExprKind::TemplateLit(_) => Some(Type::Str),
            ExprKind::BoolLit(_) | ExprKind::Not(_) => Some(Type::Bool),
            ExprKind::ArrayLit(values) => values.first().and_then(|value| {
                self.contextual_expr_type_hint(value, bindings)
                    .map(|element| Type::Array(Box::new(element)))
            }),
            ExprKind::ArrayRepeat { value, .. } => self
                .contextual_expr_type_hint(value, bindings)
                .map(|element| Type::Array(Box::new(element))),
            ExprKind::BinOp { op, left, right } => {
                if matches!(
                    op,
                    BinOp::Eq
                        | BinOp::Neq
                        | BinOp::Gt
                        | BinOp::Lt
                        | BinOp::Gte
                        | BinOp::Lte
                        | BinOp::And
                        | BinOp::Or
                ) {
                    Some(Type::Bool)
                } else {
                    self.contextual_expr_type_hint(left, bindings)
                        .or_else(|| self.contextual_expr_type_hint(right, bindings))
                }
            }
            _ => self.expr_type_hint(expression),
        }
    }

    pub(super) fn emit_callback(
        &mut self,
        callback: &Expr,
        available_params: &[Type],
        return_type: &Type,
    ) -> Result<(BasicValueEnum<'ctx>, Vec<Type>), String> {
        let arity = self.callback_arity(callback)?;
        if arity > available_params.len() {
            return Err(format!(
                "error: callback accepts {arity} parameters, but at most {} are available",
                available_params.len()
            ));
        }
        let params = available_params[..arity].to_vec();
        let callback_type = Type::Function {
            params: params.clone(),
            ret: Box::new(return_type.clone()),
        };
        // Arrow functions passed directly as synchronous callbacks are non-escaping:
        // their environment is stack-allocated (no malloc) and captures are borrowed
        // by pointer rather than moved.  Stored function values are emitted as-is.
        let closure = match callback.kind() {
            ExprKind::ArrowFn {
                is_async,
                params: fn_params,
                ret_type,
                body,
                ..
            } => self.emit_contextual_arrow_fn(
                fn_params,
                ret_type,
                body,
                &params,
                return_type,
                *is_async,
                false,
            )?,
            _ => self.emit_expr_as(callback, &callback_type)?,
        };
        Ok((closure, params))
    }

    fn callback_arguments(
        &self,
        arity: usize,
        element: BasicValueEnum<'ctx>,
        index: IntValue<'ctx>,
        array: inkwell::values::StructValue<'ctx>,
    ) -> Vec<BasicValueEnum<'ctx>> {
        [element, index.into(), array.into()]
            .into_iter()
            .take(arity)
            .collect()
    }

    fn load_array_element(
        &self,
        view: &ArrayView<'ctx>,
        index: IntValue<'ctx>,
    ) -> BasicValueEnum<'ctx> {
        let slot = unsafe {
            self.builder
                .build_gep(
                    self.llvm_type(&view.element_type),
                    view.data,
                    &[index],
                    "functional_array_index",
                )
                .unwrap()
        };
        self.builder
            .build_load(
                self.llvm_type(&view.element_type),
                slot,
                "functional_array_value",
            )
            .unwrap()
    }

    fn empty_array_slot(
        &self,
        element: &Type,
        name: &str,
    ) -> (PointerValue<'ctx>, BasicTypeEnum<'ctx>) {
        let array_type = self.llvm_type(&Type::Array(Box::new(element.clone())));
        // The slot is reserved once per call; only the zeroing belongs where the
        // caller stands, so every iteration starts from an empty array without
        // reserving another slot for it.
        let slot = self
            .entry_alloca(array_type, name)
            .expect("a stack slot needs an enclosing function");
        self.builder
            .build_store(slot, array_type.const_zero())
            .unwrap();
        (slot, array_type)
    }

    /// An `alloca` in the current function's entry block, so it runs once per
    /// call however deep inside a loop the caller is. Only for slots whose
    /// lifetime does not span an iteration boundary: every iteration reuses the
    /// same memory.
    fn push_array_value(
        &mut self,
        array: PointerValue<'ctx>,
        element_type: &Type,
        value: BasicValueEnum<'ctx>,
    ) -> Result<(), String> {
        if matches!(transparent_codegen_type(element_type), Type::Str) {
            let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
            let push = self.declare_libc_fn(
                "tyrus_array_push_owned_string",
                &[pointer.into(), self.string_abi_type()],
                Some(self.context.i64_type().into()),
            );
            self.builder
                .build_call(
                    push,
                    &[array.into(), value.into()],
                    "functional_array_push_string",
                )
                .unwrap();
            return Ok(());
        }
        let value = if !self.resolve_type(element_type).is_copy() {
            let source = self.entry_alloca(
                self.llvm_type(element_type),
                "functional_array_owned_source",
            )?;
            let cloned =
                self.entry_alloca(self.llvm_type(element_type), "functional_array_owned_clone")?;
            self.builder.build_store(source, value).unwrap();
            self.builder
                .build_store(cloned, self.llvm_type(element_type).const_zero())
                .unwrap();
            let clone_element = self.emit_array_element_clone(element_type)?;
            self.builder
                .build_call(
                    clone_element,
                    &[cloned.into(), source.into()],
                    "functional_array_clone_element",
                )
                .unwrap();
            self.builder
                .build_load(
                    self.llvm_type(element_type),
                    cloned,
                    "functional_array_cloned_element",
                )
                .map_err(|error| error.to_string())?
        } else {
            value
        };
        self.push_owned_array_value(array, element_type, value)
    }

    /// Moves a freshly created value into an array without cloning it.
    ///
    /// The caller must own `value` and must not release it after this call. This
    /// is the nested-array counterpart to a move into a local binding: the
    /// destination becomes the sole owner of every allocation reachable from
    /// the copied header. Borrowed input elements must continue to use
    /// `push_array_value`, which clones non-Copy values first.
    fn push_owned_array_value(
        &mut self,
        array: PointerValue<'ctx>,
        element_type: &Type,
        value: BasicValueEnum<'ctx>,
    ) -> Result<(), String> {
        // Every functional method calls this from inside its own loop, and an
        // `alloca` there runs once per element: the stack grew with the input
        // and a long enough array overflowed it. The scratch slot is only alive
        // across the `tyrus_array_push` call below, so one slot in the entry
        // block serves every iteration.
        let value_slot = self.entry_alloca(
            self.llvm_type(element_type),
            "functional_array_output_value",
        )?;
        self.builder.build_store(value_slot, value).unwrap();
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let i64_type = self.context.i64_type();
        let push = self.declare_libc_fn(
            "tyrus_array_push",
            &[pointer.into(), pointer.into(), i64_type.into()],
            Some(i64_type.into()),
        );
        let size = self
            .llvm_type(element_type)
            .size_of()
            .ok_or_else(|| format!("error: type `{element_type}` has no native size"))?;
        self.builder
            .build_call(push, &[array.into(), value_slot.into(), size.into()], "")
            .unwrap();
        Ok(())
    }

    fn reserve_array(
        &mut self,
        array: PointerValue<'ctx>,
        count: IntValue<'ctx>,
        element: &Type,
    ) -> Result<(), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let size = self
            .llvm_type(element)
            .size_of()
            .ok_or_else(|| format!("error: type `{element}` has no native size"))?;
        let reserve = self.declare_libc_fn(
            "tyrus_array_reserve",
            &[
                pointer.into(),
                self.context.i64_type().into(),
                self.context.i64_type().into(),
            ],
            Some(self.context.i32_type().into()),
        );
        let status = self
            .builder
            .build_call(
                reserve,
                &[array.into(), count.into(), size.into()],
                "array_reserve",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();
        self.emit_abort_if_negative(status, "reserve", "array.reserve")
    }

    pub(super) fn emit_forward_loop<F>(
        &mut self,
        length: IntValue<'ctx>,
        label: &str,
        mut body: F,
    ) -> Result<(), String>
    where
        F: FnMut(&mut Self, IntValue<'ctx>) -> Result<(), String>,
    {
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: array method outside function")?;
        let index_type = self.context.i64_type();
        let index_slot = self
            .entry_alloca(index_type, &format!("{label}_index"))
            .expect("a stack slot needs an enclosing function");
        self.builder
            .build_store(index_slot, index_type.const_zero())
            .unwrap();
        let condition = self
            .context
            .append_basic_block(function, &format!("{label}.condition"));
        let loop_body = self
            .context
            .append_basic_block(function, &format!("{label}.body"));
        let done = self
            .context
            .append_basic_block(function, &format!("{label}.done"));
        self.builder.build_unconditional_branch(condition).unwrap();
        self.builder.position_at_end(condition);
        let index = self
            .builder
            .build_load(index_type, index_slot, "index")
            .unwrap()
            .into_int_value();
        let continues = self
            .builder
            .build_int_compare(
                IntPredicate::ULT,
                index,
                length,
                "array_iteration_continues",
            )
            .unwrap();
        self.builder
            .build_conditional_branch(continues, loop_body, done)
            .unwrap();
        self.builder.position_at_end(loop_body);
        body(self, index)?;
        if !self.current_block_terminated() {
            let next = self
                .builder
                .build_int_add(index, index_type.const_int(1, false), "next_index")
                .unwrap();
            self.builder.build_store(index_slot, next).unwrap();
            self.builder.build_unconditional_branch(condition).unwrap();
        }
        self.builder.position_at_end(done);
        Ok(())
    }

    fn emit_map(
        &mut self,
        view: &ArrayView<'ctx>,
        args: &[Expr],
        expected: Option<&Type>,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let inferred_output;
        let result_type = if let Some(expected) = expected {
            expected
        } else {
            inferred_output = Type::Array(Box::new(
                self.infer_callback_return_type(
                    &args[0],
                    &[
                        view.element_type.clone(),
                        Type::Usize,
                        view.array_type.clone(),
                    ],
                )
                .ok_or("error: cannot infer `map` callback return type")?,
            ));
            &inferred_output
        };
        let Type::Array(output_element) = result_type else {
            return Err("error: `map` result must be an array".to_string());
        };
        let available = [
            view.element_type.clone(),
            Type::Usize,
            view.array_type.clone(),
        ];
        let (callback, callback_params) =
            self.emit_callback(&args[0], &available, output_element)?;
        let (output, output_type) = self.empty_array_slot(output_element, "map_output");
        self.emit_forward_loop(view.length, "array.map", |this, index| {
            let element = this.load_array_element(view, index);
            let arguments =
                this.callback_arguments(callback_params.len(), element, index, view.value);
            let mapped = this
                .emit_closure_call(callback, &callback_params, output_element, &arguments)?
                .ok_or("internal: map callback returned void")?;
            this.push_array_value(output, output_element, mapped)?;
            // An owned callback return is a temporary. `push_array_value`
            // clones it so the output array has independent storage, but the
            // callback's original still belongs to this iteration and must be
            // released before the loop advances. Copy results borrow no
            // allocation and need no cleanup.
            if !this.resolve_type(output_element).is_copy() {
                this.emit_owned_native_release(mapped, output_element, &crate::ReleasePlan::Deep);
            }
            Ok(())
        })?;
        self.release_synchronous_closure(callback, false)?;
        self.builder
            .build_load(output_type, output, "map_result")
            .map_err(|error| error.to_string())
    }

    fn emit_filter(
        &mut self,
        view: &ArrayView<'ctx>,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let available = [
            view.element_type.clone(),
            Type::Usize,
            view.array_type.clone(),
        ];
        let predicate = self.hash_callback_expr(&args[0]);
        let (callback, callback_params) =
            self.emit_callback(&predicate, &available, &Type::Bool)?;
        let (output, output_type) = self.empty_array_slot(&view.element_type, "filter_output");
        self.emit_forward_loop(view.length, "array.filter", |this, index| {
            let element = this.load_array_element(view, index);
            let arguments =
                this.callback_arguments(callback_params.len(), element, index, view.value);
            let keep = this
                .emit_closure_call(callback, &callback_params, &Type::Bool, &arguments)?
                .unwrap()
                .into_int_value();
            let function = this
                .builder
                .get_insert_block()
                .unwrap()
                .get_parent()
                .unwrap();
            let append = this.context.append_basic_block(function, "filter.append");
            let resume = this.context.append_basic_block(function, "filter.resume");
            this.builder
                .build_conditional_branch(keep, append, resume)
                .unwrap();
            this.builder.position_at_end(append);
            this.push_array_value(output, &view.element_type, element)?;
            this.builder.build_unconditional_branch(resume).unwrap();
            this.builder.position_at_end(resume);
            Ok(())
        })?;
        self.release_synchronous_closure(callback, false)?;
        self.builder
            .build_load(output_type, output, "filter_result")
            .map_err(|error| error.to_string())
    }

    fn emit_partition(
        &mut self,
        view: &ArrayView<'ctx>,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let field = matches!(
            args.first().map(|argument| argument.kind()),
            Some(ExprKind::StrLit(_))
        )
        .then(|| self.array_hash_field(view, args, "partition"))
        .transpose()?;
        let match_values = field
            .as_ref()
            .filter(|_| args.len() > 1)
            .map(|(_, field_type)| {
                args[1..]
                    .iter()
                    .map(|value| self.emit_expr_as(value, field_type))
                    .collect::<Result<Vec<_>, _>>()
            })
            .transpose()?
            .unwrap_or_default();
        let available = [
            view.element_type.clone(),
            Type::Usize,
            view.array_type.clone(),
        ];
        let callback = field
            .is_none()
            .then(|| {
                let predicate = self
                    .count_free_variable(&args[0])
                    .map(|name| implicit_count_condition(&name, args[0].clone()))
                    .unwrap_or_else(|| args[0].clone());
                self.emit_callback(&predicate, &available, &Type::Bool)
            })
            .transpose()?;
        let (accepted, accepted_type) = self.empty_array_slot(&view.element_type, "partition_true");
        let (rejected, rejected_type) =
            self.empty_array_slot(&view.element_type, "partition_false");
        self.emit_forward_loop(view.length, "array.partition", |this, index| {
            let element = this.load_array_element(view, index);
            let keep = if let Some((field_index, _)) = &field {
                let field_value = this
                    .builder
                    .build_extract_value(
                        element.into_struct_value(),
                        *field_index as u32,
                        "partition_field",
                    )
                    .map_err(|error| error.to_string())?;
                if match_values.is_empty() {
                    field_value.into_int_value()
                } else {
                    let mut matches = this.context.bool_type().const_zero();
                    for (offset, expected) in match_values.iter().enumerate() {
                        let equal = this
                            .emit_value_equality(
                                field_value,
                                *expected,
                                &args[0],
                                &args[offset + 1],
                            )?
                            .into_int_value();
                        matches = this
                            .builder
                            .build_or(matches, equal, "partition_match")
                            .unwrap();
                    }
                    matches
                }
            } else {
                let (callback, callback_params) = callback.as_ref().unwrap();
                let arguments =
                    this.callback_arguments(callback_params.len(), element, index, view.value);
                this.emit_closure_call(*callback, callback_params, &Type::Bool, &arguments)?
                    .unwrap()
                    .into_int_value()
            };
            let function = this
                .builder
                .get_insert_block()
                .unwrap()
                .get_parent()
                .unwrap();
            let accepted_block = this
                .context
                .append_basic_block(function, "partition.accepted");
            let rejected_block = this
                .context
                .append_basic_block(function, "partition.rejected");
            let resume = this
                .context
                .append_basic_block(function, "partition.resume");
            this.builder
                .build_conditional_branch(keep, accepted_block, rejected_block)
                .unwrap();
            this.builder.position_at_end(accepted_block);
            this.push_array_value(accepted, &view.element_type, element)?;
            this.builder.build_unconditional_branch(resume).unwrap();
            this.builder.position_at_end(rejected_block);
            this.push_array_value(rejected, &view.element_type, element)?;
            this.builder.build_unconditional_branch(resume).unwrap();
            this.builder.position_at_end(resume);
            Ok(())
        })?;
        if let Some((callback, _)) = callback {
            self.release_synchronous_closure(callback, false)?;
        }
        let accepted_value = self
            .builder
            .build_load(accepted_type, accepted, "partition_true_result")
            .map_err(|error| error.to_string())?;
        let rejected_value = self
            .builder
            .build_load(rejected_type, rejected, "partition_false_result")
            .map_err(|error| error.to_string())?;
        let array_type = Type::Array(Box::new(view.element_type.clone()));
        let tuple_type = Type::Tuple(vec![array_type.clone(), array_type]);
        let tuple_llvm = self.llvm_type(&tuple_type).into_struct_type();
        let tuple = tuple_llvm.get_undef();
        let tuple = self
            .builder
            .build_insert_value(tuple, accepted_value, 0, "partition_tuple")
            .map_err(|error| error.to_string())?;
        let tuple = self
            .builder
            .build_insert_value(tuple, rejected_value, 1, "partition_tuple")
            .map_err(|error| error.to_string())?;
        Ok(tuple.into_struct_value().into())
    }

    fn emit_windows(
        &mut self,
        view: &ArrayView<'ctx>,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let size = self.emit_expr_as(&args[0], &Type::Usize)?.into_int_value();
        let output_element = Type::Array(Box::new(view.element_type.clone()));
        let (output, output_type) = self.empty_array_slot(&output_element, "windows_output");
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: windows outside function")?;
        let invalid = self.context.append_basic_block(function, "windows.invalid");
        let check_length = self
            .context
            .append_basic_block(function, "windows.check.length");
        let too_large = self
            .context
            .append_basic_block(function, "windows.too.large");
        let body = self.context.append_basic_block(function, "windows.body");
        let done = self.context.append_basic_block(function, "windows.done");
        let nonzero = self
            .builder
            .build_int_compare(
                IntPredicate::NE,
                size,
                self.context.i64_type().const_zero(),
                "windows_size_nonzero",
            )
            .unwrap();
        self.builder
            .build_conditional_branch(nonzero, check_length, invalid)
            .unwrap();
        self.builder.position_at_end(invalid);
        let message = self
            .builder
            .build_global_string_ptr(
                "error: windows size must be greater than zero\n",
                "windows_error",
            )
            .unwrap();
        self.builder
            .build_call(
                self.declare_dprintf(),
                &[
                    self.context.i32_type().const_int(2, false).into(),
                    message.as_pointer_value().into(),
                ],
                "",
            )
            .unwrap();
        self.emit_exit_failure();
        self.builder.position_at_end(check_length);
        let valid = self
            .builder
            .build_int_compare(IntPredicate::ULE, size, view.length, "windows_size_valid")
            .unwrap();
        self.builder
            .build_conditional_branch(valid, body, too_large)
            .unwrap();
        self.builder.position_at_end(too_large);
        self.builder.build_unconditional_branch(done).unwrap();
        self.builder.position_at_end(body);
        let count = self
            .builder
            .build_int_sub(view.length, size, "windows_count_base")
            .unwrap();
        let count = self
            .builder
            .build_int_add(
                count,
                self.context.i64_type().const_int(1, false),
                "windows_count",
            )
            .unwrap();
        self.reserve_array(output, count, &output_element)?;
        // One slot reused by every iteration. An `alloca` inside the loop body
        // runs once per window, so the stack grew with the input instead of
        // staying flat. Nothing reads the slot before the slice below fills it:
        // `tyrus_array_slice` overwrites the whole `TyrusArray` and allocates
        // the window's buffer itself. Reserving capacity here first was both
        // unsound, `tyrus_array_reserve` reads `data`/`capacity`, and a fresh
        // `alloca` holds whatever the stack left behind, so it called `realloc`
        // on a garbage pointer, and a leak, since the slice replaced the
        // buffer it had just allocated.
        let window_type = self.llvm_type(&output_element);
        let window = self.entry_alloca(window_type, "windows_window").unwrap();
        self.emit_forward_loop(count, "array.windows", |this, index| {
            let end = this
                .builder
                .build_int_add(index, size, "windows_end")
                .unwrap();
            let pointer = this.context.ptr_type(inkwell::AddressSpace::default());
            let i64_type = this.context.i64_type();
            let i32_type = this.context.i32_type();
            // The two slice helpers do not take the same arguments:
            // `tyrus_array_slice_owned_strings` knows its element size (it
            // duplicates each string) and so has no `element_size` parameter.
            // Declaring both with the byte-copy signature made a `string[]`
            // receiver pass `element_size` where the callee reads `output`,
            // and the copy landed on address 8.
            let owned_strings = matches!(transparent_codegen_type(&view.element_type), Type::Str);
            let element_size = this.llvm_type(&view.element_type).size_of().unwrap();
            let (slice, arguments) = if owned_strings {
                let slice = this.declare_libc_fn(
                    "tyrus_array_slice_owned_strings",
                    &[
                        pointer.into(),
                        i64_type.into(),
                        i64_type.into(),
                        pointer.into(),
                    ],
                    Some(i32_type.into()),
                );
                (
                    slice,
                    vec![view.slot.into(), index.into(), end.into(), window.into()],
                )
            } else {
                let slice = this.declare_libc_fn(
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
                (
                    slice,
                    vec![
                        view.slot.into(),
                        index.into(),
                        end.into(),
                        element_size.into(),
                        window.into(),
                    ],
                )
            };
            let status = this
                .builder
                .build_call(slice, &arguments, "windows_slice")
                .unwrap()
                .try_as_basic_value()
                .basic()
                .unwrap()
                .into_int_value();
            this.emit_abort_if_negative(status, "windows", "array.windows")?;
            let value = this
                .builder
                .build_load(window_type, window, "windows_value")
                .unwrap();
            // The slice is already a fresh owned array. Cloning it here made
            // the outer result own the clone while the original buffer was
            // overwritten in `window` on the next iteration and leaked.
            this.push_owned_array_value(output, &output_element, value)
        })?;
        self.builder.build_unconditional_branch(done).unwrap();
        self.builder.position_at_end(done);
        self.builder
            .build_load(output_type, output, "windows_result")
            .map_err(|error| error.to_string())
    }

    fn emit_scan(
        &mut self,
        view: &ArrayView<'ctx>,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let accumulator_type = self
            .expr_type_hint(&args[0])
            .ok_or("error: cannot infer scan accumulator type")?;
        let available = [accumulator_type.clone(), view.element_type.clone()];
        let (callback, callback_params) =
            self.emit_callback(&args[1], &available, &accumulator_type)?;
        let (output, output_type) = self.empty_array_slot(&accumulator_type, "scan_output");
        let accumulator = self
            .entry_alloca(self.llvm_type(&accumulator_type), "scan_accumulator")
            .unwrap();
        let initial = self.emit_expr_as(&args[0], &accumulator_type)?;
        self.builder.build_store(accumulator, initial).unwrap();
        let output_length = self
            .builder
            .build_int_add(
                view.length,
                self.context.i64_type().const_int(1, false),
                "scan_output_length",
            )
            .unwrap();
        self.reserve_array(output, output_length, &accumulator_type)?;
        self.push_array_value(output, &accumulator_type, initial)?;
        self.emit_forward_loop(view.length, "array.scan", |this, index| {
            let current = this
                .builder
                .build_load(
                    this.llvm_type(&accumulator_type),
                    accumulator,
                    "scan_current",
                )
                .unwrap();
            let element = this.load_array_element(view, index);
            let arguments = [current, element]
                .into_iter()
                .take(callback_params.len())
                .collect::<Vec<_>>();
            let next = this
                .emit_closure_call(callback, &callback_params, &accumulator_type, &arguments)?
                .ok_or("internal: scan callback returned void")?;
            this.builder.build_store(accumulator, next).unwrap();
            this.push_array_value(output, &accumulator_type, next)
        })?;
        self.release_synchronous_closure(callback, false)?;
        self.builder
            .build_load(output_type, output, "scan_result")
            .map_err(|error| error.to_string())
    }

    fn emit_unique(&mut self, view: &ArrayView<'ctx>) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let output_type = self.llvm_type(&Type::Array(Box::new(view.element_type.clone())));
        let output = self.entry_alloca(output_type, "unique_output").unwrap();
        self.builder
            .build_store(output, output_type.const_zero())
            .unwrap();
        let function = self.declare_libc_fn(
            "tyrus_array_unique_values",
            &[
                pointer.into(),
                pointer.into(),
                self.context.i64_type().into(),
                self.context.i32_type().into(),
            ],
            Some(self.context.i32_type().into()),
        );
        let element_size = self
            .llvm_type(&view.element_type)
            .size_of()
            .ok_or_else(|| format!("error: type `{}` has no native size", view.element_type))?;
        let status = self
            .builder
            .build_call(
                function,
                &[
                    view.slot.into(),
                    output.into(),
                    element_size.into(),
                    self.context
                        .i32_type()
                        .const_int(self.array_element_kind(&view.element_type), false)
                        .into(),
                ],
                "unique_status",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();
        self.emit_abort_if_negative(status, "unique", "array.unique")?;
        self.builder
            .build_load(output_type, output, "unique_result")
            .map_err(|error| error.to_string())
    }

    fn array_hash_field(
        &self,
        view: &ArrayView<'ctx>,
        args: &[Expr],
        method: &str,
    ) -> Result<(usize, Type), String> {
        let key = match args.first().map(|argument| argument.kind()) {
            Some(ExprKind::StrLit(key)) => key,
            _ => {
                return Err(format!(
                    "error: `{method}` requires a string literal field name"
                ));
            }
        };
        let is_object = matches!(
            transparent_codegen_type(&view.element_type),
            Type::Object(_)
        ) || matches!(transparent_codegen_type(&view.element_type), Type::Named(name) if self.interfaces.contains_key(name));
        if !is_object {
            return Err(format!("error: `{method}` requires object elements"));
        }
        let index = self
            .struct_field_index(&view.element_type, key)
            .ok_or_else(|| format!("error: `{method}` key `{key}` is not a field"))?;
        let field_type = self
            .struct_field_type(&view.element_type, key)
            .expect("field index and field type must resolve together");
        Ok((index as usize, field_type))
    }

    fn hash_callback_expr(&self, expression: &Expr) -> Expr {
        if matches!(
            expression.kind(),
            ExprKind::ArrowFn { .. } | ExprKind::Ident(_)
        ) {
            return expression.clone();
        }
        let Some(name) = self.count_free_variable(expression) else {
            return expression.clone();
        };
        implicit_count_condition(&name, expression.clone())
    }

    fn emit_unique_by(
        &mut self,
        view: &ArrayView<'ctx>,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let field_index = matches!(
            args.first().map(|argument| argument.kind()),
            Some(ExprKind::StrLit(_))
        )
        .then(|| self.array_hash_field(view, args, "uniqueBy"))
        .transpose()?;
        let callback_expr = field_index
            .is_none()
            .then(|| self.hash_callback_expr(&args[0]));
        let available = [
            view.element_type.clone(),
            Type::Usize,
            view.array_type.clone(),
        ];
        let key_type = field_index
            .as_ref()
            .map(|(_, key_type)| key_type.clone())
            .or_else(|| {
                callback_expr
                    .as_ref()
                    .and_then(|callback| self.infer_callback_return_type(callback, &available))
            })
            .ok_or("error: cannot infer uniqueBy key type")?;
        let callback = callback_expr
            .as_ref()
            .map(|callback| self.emit_callback(callback, &available, &key_type))
            .transpose()?;
        let map = self.emit_map_new(&key_type, &Type::Bool)?;
        let (output, output_type) = self.empty_array_slot(&view.element_type, "unique_by_output");
        self.reserve_array(output, view.length, &view.element_type)?;
        let pointer = self.collection_ptr_type();
        let has = self.declare_libc_fn(
            "tyrus_map_has",
            &[pointer.into(), pointer.into()],
            Some(self.context.bool_type().into()),
        );
        let insert = self.declare_libc_fn(
            "tyrus_map_insert",
            &[pointer.into(), pointer.into(), pointer.into()],
            None,
        );
        self.emit_forward_loop(view.length, "array.unique_by", |this, index| {
            let element = this.load_array_element(view, index);
            let key = if let Some((callback, callback_params)) = &callback {
                let arguments =
                    this.callback_arguments(callback_params.len(), element, index, view.value);
                this.emit_closure_call(*callback, callback_params, &key_type, &arguments)?
                    .ok_or("internal: uniqueBy callback returned void")?
            } else {
                this.builder
                    .build_extract_value(
                        element.into_struct_value(),
                        field_index.as_ref().unwrap().0 as u32,
                        "unique_by_key",
                    )
                    .map_err(|error| error.to_string())?
            };
            let key_ptr = this.emit_value_slot(key, &key_type);
            let present = this
                .builder
                .build_call(has, &[map.into(), key_ptr.into()], "unique_by_present")
                .unwrap()
                .try_as_basic_value()
                .basic()
                .unwrap()
                .into_int_value();
            let function = this
                .builder
                .get_insert_block()
                .and_then(|block| block.get_parent())
                .ok_or("internal: uniqueBy outside function")?;
            let skip = this.context.append_basic_block(function, "unique_by.skip");
            let take = this.context.append_basic_block(function, "unique_by.take");
            this.builder
                .build_conditional_branch(present, skip, take)
                .unwrap();
            this.builder.position_at_end(take);
            this.push_array_value(output, &view.element_type, element)?;
            let value = this.context.bool_type().const_int(1, false);
            let value_ptr = this.emit_value_slot(value.into(), &Type::Bool);
            this.builder
                .build_call(
                    insert,
                    &[map.into(), key_ptr.into(), value_ptr.into()],
                    "unique_by_insert",
                )
                .unwrap();
            this.builder.build_unconditional_branch(skip).unwrap();
            this.builder.position_at_end(skip);
            Ok(())
        })?;
        if let Some((callback, _)) = callback {
            self.release_synchronous_closure(callback, false)?;
        }
        let free = self.declare_libc_fn("tyrus_map_free", &[pointer.into()], None);
        self.builder
            .build_call(free, &[map.into()], "unique_by_free")
            .unwrap();
        self.builder
            .build_load(output_type, output, "unique_by_result")
            .map_err(|error| error.to_string())
    }

    fn emit_group_by(
        &mut self,
        view: &ArrayView<'ctx>,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let field_index = matches!(
            args.first().map(|argument| argument.kind()),
            Some(ExprKind::StrLit(_))
        )
        .then(|| self.array_hash_field(view, args, "groupBy"))
        .transpose()?;
        let callback_expr = field_index
            .is_none()
            .then(|| self.hash_callback_expr(&args[0]));
        let available = [
            view.element_type.clone(),
            Type::Usize,
            view.array_type.clone(),
        ];
        let key_type = field_index
            .as_ref()
            .map(|(_, key_type)| key_type.clone())
            .or_else(|| {
                callback_expr
                    .as_ref()
                    .and_then(|callback| self.infer_callback_return_type(callback, &available))
            })
            .ok_or("error: cannot infer groupBy key type")?;
        let callback = callback_expr
            .as_ref()
            .map(|callback| self.emit_callback(callback, &available, &key_type))
            .transpose()?;
        let pointer = self.collection_ptr_type();
        // Both sizes are `usize` at the runtime boundary, so they follow the
        // target's pointer width rather than a fixed `i64`.
        let key_size = self
            .llvm_type(&key_type)
            .size_of()
            .map(|size| self.truncate_to_usize(size))
            .ok_or("error: groupBy key has no native size")?;
        let element_size = self
            .llvm_type(&view.element_type)
            .size_of()
            .map(|size| self.truncate_to_usize(size))
            .ok_or("error: groupBy element has no native size")?;
        let usize_type = self.usize_type();
        let new = self.declare_libc_fn(
            "tyrus_map_new_grouped",
            &[
                usize_type.into(),
                self.context.i32_type().into(),
                usize_type.into(),
            ],
            Some(pointer.into()),
        );
        let map = self
            .builder
            .build_call(
                new,
                &[
                    key_size.into(),
                    self.context
                        .i32_type()
                        .const_int(self.array_element_kind(&key_type), false)
                        .into(),
                    element_size.into(),
                ],
                "group_by_map",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        let push = self.declare_libc_fn(
            "tyrus_map_group_push",
            &[pointer.into(), pointer.into(), pointer.into()],
            Some(self.context.i32_type().into()),
        );
        self.emit_forward_loop(view.length, "array.group_by", |this, index| {
            let element = this.load_array_element(view, index);
            let key = if let Some((callback, callback_params)) = &callback {
                let arguments =
                    this.callback_arguments(callback_params.len(), element, index, view.value);
                this.emit_closure_call(*callback, callback_params, &key_type, &arguments)?
                    .ok_or("internal: groupBy callback returned void")?
            } else {
                this.builder
                    .build_extract_value(
                        element.into_struct_value(),
                        field_index.as_ref().unwrap().0 as u32,
                        "group_by_key",
                    )
                    .map_err(|error| error.to_string())?
            };
            let key_ptr = this.emit_value_slot(key, &key_type);
            let value_ptr = this.emit_value_slot(element, &view.element_type);
            let status = this
                .builder
                .build_call(
                    push,
                    &[map.into(), key_ptr.into(), value_ptr.into()],
                    "group_by_push",
                )
                .unwrap()
                .try_as_basic_value()
                .basic()
                .unwrap()
                .into_int_value();
            this.emit_abort_if_negative(status, "groupBy", "array.groupBy")
        })?;
        if let Some((callback, _)) = callback {
            self.release_synchronous_closure(callback, false)?;
        }
        self.record_owned_native_result(
            map.into(),
            Type::Map(
                Box::new(key_type),
                Box::new(Type::Array(Box::new(view.element_type.clone()))),
            ),
        );
        Ok(map.into())
    }

    fn emit_cartesian_product(
        &mut self,
        view: &ArrayView<'ctx>,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let other = self.functional_array_view(&args[0])?;
        let tuple_element =
            Type::Tuple(vec![view.element_type.clone(), other.element_type.clone()]);
        let (output, output_type) = self.empty_array_slot(&tuple_element, "cartesian_output");
        let product = self
            .builder
            .build_int_mul(view.length, other.length, "cartesian_product_length")
            .unwrap();
        let overflow = self
            .builder
            .build_int_compare(
                IntPredicate::ULT,
                product,
                view.length,
                "cartesian_overflow",
            )
            .unwrap();
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: cartesianProduct outside function")?;
        let error = self
            .context
            .append_basic_block(function, "cartesian.overflow");
        let proceed = self
            .context
            .append_basic_block(function, "cartesian.proceed");
        self.builder
            .build_conditional_branch(overflow, error, proceed)
            .unwrap();
        self.builder.position_at_end(error);
        let message = self
            .builder
            .build_global_string_ptr(
                "error: cartesianProduct result is too large\n",
                "cartesian_error",
            )
            .unwrap();
        self.builder
            .build_call(
                self.declare_dprintf(),
                &[
                    self.context.i32_type().const_int(2, false).into(),
                    message.as_pointer_value().into(),
                ],
                "",
            )
            .unwrap();
        self.emit_exit_failure();
        self.builder.position_at_end(proceed);
        self.reserve_array(output, product, &tuple_element)?;
        self.emit_forward_loop(view.length, "array.cartesian.outer", |this, left_index| {
            let left = this.load_array_element(view, left_index);
            this.emit_forward_loop(
                other.length,
                "array.cartesian.inner",
                |this, right_index| {
                    let right = this.load_array_element(&other, right_index);
                    let tuple_type = this.llvm_type(&tuple_element).into_struct_type();
                    let tuple = tuple_type.get_undef();
                    let tuple = this
                        .builder
                        .build_insert_value(tuple, left, 0, "cartesian_left")
                        .map_err(|error| error.to_string())?;
                    let tuple = this
                        .builder
                        .build_insert_value(tuple, right, 1, "cartesian_right")
                        .map_err(|error| error.to_string())?;
                    this.push_array_value(output, &tuple_element, tuple.into_struct_value().into())
                },
            )
        })?;
        self.builder
            .build_load(output_type, output, "cartesian_result")
            .map_err(|error| error.to_string())
    }

    fn emit_zip(
        &mut self,
        view: &ArrayView<'ctx>,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let other = self.functional_array_view(&args[0])?;
        let tuple_element =
            Type::Tuple(vec![view.element_type.clone(), other.element_type.clone()]);
        let (output, output_type) = self.empty_array_slot(&tuple_element, "zip_output");
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: zip outside function")?;
        // The two collections must have the same length. A mismatch is a
        // recoverable `ZipError`, never a panic, so the caller can catch it.
        let same_length = self
            .builder
            .build_int_compare(
                IntPredicate::EQ,
                view.length,
                other.length,
                "zip.same_length",
            )
            .map_err(|error| error.to_string())?;
        let mismatch = self.context.append_basic_block(function, "zip.mismatch");
        let proceed = self.context.append_basic_block(function, "zip.proceed");
        self.builder
            .build_conditional_branch(same_length, proceed, mismatch)
            .map_err(|error| error.to_string())?;

        self.builder.position_at_end(mismatch);
        self.emit_zip_mismatch_error(function)?;

        self.builder.position_at_end(proceed);
        self.reserve_array(output, view.length, &tuple_element)?;
        self.emit_forward_loop(view.length, "array.zip", |this, index| {
            let left = this.load_array_element(view, index);
            let right = this.load_array_element(&other, index);
            let tuple_type = this.llvm_type(&tuple_element).into_struct_type();
            let tuple = tuple_type.get_undef();
            let tuple = this
                .builder
                .build_insert_value(tuple, left, 0, "zip_left")
                .map_err(|error| error.to_string())?;
            let tuple = this
                .builder
                .build_insert_value(tuple, right, 1, "zip_right")
                .map_err(|error| error.to_string())?;
            this.push_array_value(output, &tuple_element, tuple.into_struct_value().into())
        })?;
        self.builder
            .build_load(output_type, output, "zip_result")
            .map_err(|error| error.to_string())
    }

    /// Builds and throws the recoverable `ZipError` for a length mismatch,
    /// mirroring the failure path of `guard_os_runtime_error`. The static
    /// `code`/`message` literals live over `.rodata`, so nothing here allocates
    /// and the ownership bit keeps the release path a no-op.
    fn emit_zip_mismatch_error(
        &mut self,
        function: inkwell::values::FunctionValue<'ctx>,
    ) -> Result<(), String> {
        let code = self.const_string_abi("ERR_ARRAY_ZIP_MISMATCH", "zip.error.code");
        let message = self.const_string_abi(
            "zip: arrays passed to zip must have the same length",
            "zip.error.message",
        );
        let error_type = Type::Named("ZipError".to_string());
        let error = self
            .builder
            .build_insert_value(
                self.llvm_type(&error_type).into_struct_type().const_zero(),
                code,
                0,
                "zip.error.value.code",
            )
            .map_err(|error| error.to_string())?;
        let error = self
            .builder
            .build_insert_value(error, message, 1, "zip.error.value.message")
            .map_err(|error| error.to_string())?
            .into_struct_value();
        let async_throw = self.async_results.last().copied().map(|promise| {
            (
                promise,
                // `ZipError` is `{ code, message }`, so the rejection
                // carries both and an awaiting `catch` reads the code.
                super::statements::AsyncRejection::Structured {
                    code_index: 0,
                    message_index: 1,
                },
            )
        });
        self.emit_recoverable_runtime_error_cleanups()?;
        self.emit_throw_value_in_async(
            error.into(),
            super::statements::ThrownValue::Coded("ZipError"),
            function,
            async_throw,
            self.context.bool_type().const_zero(),
            &Type::Named("ZipError".to_string()),
        )?;
        Ok(())
    }

    fn emit_transpose(&mut self, view: &ArrayView<'ctx>) -> Result<BasicValueEnum<'ctx>, String> {
        let Type::Array(inner) = transparent_codegen_type(&view.element_type) else {
            return Err("error: `transpose` requires a two-dimensional array".to_string());
        };
        let output_element = Type::Array(inner.clone());
        let (output, output_type) = self.empty_array_slot(&output_element, "transpose_output");
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: transpose outside function")?;
        let no_rows = self.context.append_basic_block(function, "transpose.empty");
        let rows_body = self.context.append_basic_block(function, "transpose.rows");
        let done = self.context.append_basic_block(function, "transpose.done");
        let has_rows = self
            .builder
            .build_int_compare(
                IntPredicate::UGT,
                view.length,
                self.context.i64_type().const_zero(),
                "transpose_has_rows",
            )
            .unwrap();
        self.builder
            .build_conditional_branch(has_rows, rows_body, no_rows)
            .unwrap();
        self.builder.position_at_end(no_rows);
        self.builder.build_unconditional_branch(done).unwrap();
        self.builder.position_at_end(rows_body);
        let first_row = self
            .load_array_element(view, self.context.i64_type().const_zero())
            .into_struct_value();
        let columns = self
            .builder
            .build_extract_value(first_row, 1, "transpose_columns")
            .map_err(|error| error.to_string())?
            .into_int_value();
        self.reserve_array(output, columns, &output_element)?;
        self.emit_forward_loop(view.length, "array.transpose.validate", |this, row| {
            let row_value = this.load_array_element(view, row).into_struct_value();
            let row_length = this
                .builder
                .build_extract_value(row_value, 1, "transpose_row_length")
                .map_err(|error| error.to_string())?
                .into_int_value();
            let rectangular = this
                .builder
                .build_int_compare(
                    IntPredicate::EQ,
                    row_length,
                    columns,
                    "transpose_rectangular",
                )
                .unwrap();
            let function = this
                .builder
                .get_insert_block()
                .and_then(|block| block.get_parent())
                .ok_or("internal: transpose validation outside function")?;
            let error = this
                .context
                .append_basic_block(function, "transpose.invalid");
            let valid = this.context.append_basic_block(function, "transpose.valid");
            this.builder
                .build_conditional_branch(rectangular, valid, error)
                .unwrap();
            this.builder.position_at_end(error);
            let message = this
                .builder
                .build_global_string_ptr(
                    "error: transpose requires rows with equal length\n",
                    "transpose_error",
                )
                .unwrap();
            this.builder
                .build_call(
                    this.declare_dprintf(),
                    &[
                        this.context.i32_type().const_int(2, false).into(),
                        message.as_pointer_value().into(),
                    ],
                    "",
                )
                .unwrap();
            this.emit_exit_failure();
            this.builder.position_at_end(valid);
            Ok(())
        })?;
        self.emit_forward_loop(columns, "array.transpose.columns", |this, column| {
            let (column_output, column_type) = this.empty_array_slot(inner, "transpose_column");
            this.reserve_array(column_output, view.length, inner)?;
            this.emit_forward_loop(view.length, "array.transpose.rows", |this, row| {
                let row_value = this.load_array_element(view, row).into_struct_value();
                let row_data = this
                    .builder
                    .build_extract_value(row_value, 0, "transpose_row_data")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let element_slot = unsafe {
                    this.builder
                        .build_gep(
                            this.llvm_type(inner),
                            row_data,
                            &[column],
                            "transpose_element_slot",
                        )
                        .unwrap()
                };
                let element = this
                    .builder
                    .build_load(this.llvm_type(inner), element_slot, "transpose_element")
                    .unwrap();
                this.push_array_value(column_output, inner, element)
            })?;
            let column_value = this
                .builder
                .build_load(column_type, column_output, "transpose_column_value")
                .map_err(|error| error.to_string())?;
            // `column_output` was built from scratch for this iteration, so
            // move its header into the result. Cloning it would leave the
            // original column buffer with no owner after the slot is reused.
            this.push_owned_array_value(output, &output_element, column_value)
        })?;
        self.builder.build_unconditional_branch(done).unwrap();
        self.builder.position_at_end(done);
        self.builder
            .build_load(output_type, output, "transpose_result")
            .map_err(|error| error.to_string())
    }

    fn emit_for_each(
        &mut self,
        view: &ArrayView<'ctx>,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let available = [
            view.element_type.clone(),
            Type::Usize,
            view.array_type.clone(),
        ];
        let (callback, callback_params) = self.emit_callback(&args[0], &available, &Type::Void)?;
        self.emit_forward_loop(view.length, "array.forEach", |this, index| {
            let element = this.load_array_element(view, index);
            let arguments =
                this.callback_arguments(callback_params.len(), element, index, view.value);
            this.emit_closure_call(callback, &callback_params, &Type::Void, &arguments)?;
            Ok(())
        })?;
        self.release_synchronous_closure(callback, false)?;
        Ok(self.context.i32_type().const_zero().into())
    }

    fn emit_predicate_terminal(
        &mut self,
        view: &ArrayView<'ctx>,
        args: &[Expr],
        initial: bool,
        terminal: bool,
        label: &str,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let available = [
            view.element_type.clone(),
            Type::Usize,
            view.array_type.clone(),
        ];
        let predicate = self.hash_callback_expr(&args[0]);
        let (callback, callback_params) =
            self.emit_callback(&predicate, &available, &Type::Bool)?;
        let result = self
            .entry_alloca(self.context.bool_type(), "predicate_result")
            .unwrap();
        self.builder
            .build_store(
                result,
                self.context.bool_type().const_int(initial as u64, false),
            )
            .unwrap();
        let function = self
            .builder
            .get_insert_block()
            .unwrap()
            .get_parent()
            .unwrap();
        let done = self
            .context
            .append_basic_block(function, &format!("array.{label}.terminal"));
        self.emit_forward_loop(view.length, &format!("array.{label}"), |this, index| {
            let element = this.load_array_element(view, index);
            let arguments =
                this.callback_arguments(callback_params.len(), element, index, view.value);
            let predicate = this
                .emit_closure_call(callback, &callback_params, &Type::Bool, &arguments)?
                .unwrap()
                .into_int_value();
            let reached = if terminal {
                predicate
            } else {
                this.builder
                    .build_not(predicate, "predicate_negated")
                    .unwrap()
            };
            let resume = this
                .context
                .append_basic_block(function, "predicate.resume");
            let terminal_block = this
                .context
                .append_basic_block(function, "predicate.terminal");
            this.builder
                .build_conditional_branch(reached, terminal_block, resume)
                .unwrap();
            this.builder.position_at_end(terminal_block);
            this.builder
                .build_store(
                    result,
                    this.context.bool_type().const_int(terminal as u64, false),
                )
                .unwrap();
            this.builder.build_unconditional_branch(done).unwrap();
            this.builder.position_at_end(resume);
            Ok(())
        })?;
        self.builder.build_unconditional_branch(done).unwrap();
        self.builder.position_at_end(done);
        self.release_synchronous_closure(callback, false)?;
        self.builder
            .build_load(self.context.bool_type(), result, "predicate_result")
            .map_err(|error| error.to_string())
    }

    /// `array.count(...)`: no argument returns the length (`view.length`,
    /// already extracted, zero allocation, zero loop, same value `.length`
    /// itself reads); one argument is either a plain value to compare every
    /// element against (`tyrus_array_count_equal`, the same comparison
    /// `.includes()`/`.indexOf()` already use, adapted to visit every
    /// element instead of stopping at the first) or, when it references
    /// exactly one name not already bound in scope, an implicit per-element
    /// condition, sugar for `count((implicitParam: T): boolean => condition)`.
    ///
    /// The type checker (`type_checker/count.rs`) already decided which
    /// shape this is and rejected anything invalid (more than one free
    /// name, a value of the wrong type); this only ever runs on an
    /// already-valid program, so it re-derives the same "is there a free
    /// name" answer independently rather than needing a channel from that
    /// earlier pass, the same pattern `expr_type_hint` already uses
    /// elsewhere in this crate.
    fn emit_count(
        &mut self,
        view: &ArrayView<'ctx>,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let i64_type = self.context.i64_type();
        let Some(arg) = args.first() else {
            return Ok(view.length.into());
        };
        match self.count_free_variable(arg) {
            None => {
                let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                let i32_type = self.context.i32_type();
                let value_slot = self
                    .entry_alloca(self.llvm_type(&view.element_type), "count_value")
                    .unwrap();
                let value = self.emit_expr_as(arg, &view.element_type)?;
                self.builder.build_store(value_slot, value).unwrap();
                let element_size =
                    self.llvm_type(&view.element_type)
                        .size_of()
                        .ok_or_else(|| {
                            format!(
                                "error: array element type `{}` has no native size",
                                view.element_type
                            )
                        })?;
                let kind = i32_type.const_int(self.array_element_kind(&view.element_type), false);
                let function = self.declare_libc_fn(
                    "tyrus_array_count_equal",
                    &[
                        pointer.into(),
                        pointer.into(),
                        i64_type.into(),
                        i32_type.into(),
                    ],
                    Some(i64_type.into()),
                );
                Ok(self
                    .builder
                    .build_call(
                        function,
                        &[
                            view.slot.into(),
                            value_slot.into(),
                            element_size.into(),
                            kind.into(),
                        ],
                        "array_count_equal",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap())
            }
            Some(free_name) => {
                let available = [
                    view.element_type.clone(),
                    Type::Usize,
                    view.array_type.clone(),
                ];
                let synthetic = implicit_count_condition(&free_name, arg.clone());
                let (callback, callback_params) =
                    self.emit_callback(&synthetic, &available, &Type::Bool)?;
                let counter = self.entry_alloca(i64_type, "count_result").unwrap();
                self.builder
                    .build_store(counter, i64_type.const_zero())
                    .unwrap();
                self.emit_forward_loop(view.length, "array.count", |this, index| {
                    let element = this.load_array_element(view, index);
                    let arguments =
                        this.callback_arguments(callback_params.len(), element, index, view.value);
                    let matched = this
                        .emit_closure_call(callback, &callback_params, &Type::Bool, &arguments)?
                        .unwrap()
                        .into_int_value();
                    let current = this
                        .builder
                        .build_load(i64_type, counter, "count_current")
                        .unwrap()
                        .into_int_value();
                    let incremented = this
                        .builder
                        .build_int_add(current, i64_type.const_int(1, false), "count_incremented")
                        .unwrap();
                    let next = this
                        .builder
                        .build_select(matched, incremented, current, "count_next")
                        .unwrap()
                        .into_int_value();
                    this.builder.build_store(counter, next).unwrap();
                    Ok(())
                })?;
                self.release_synchronous_closure(callback, false)?;
                self.builder
                    .build_load(i64_type, counter, "count_result")
                    .map_err(|error| error.to_string())
            }
        }
    }

    /// The single identifier `arg` references that is not a known local or
    /// function name in the current codegen scope, if there is exactly one
    /// (the only shape the type checker ever lets reach codegen).
    fn count_free_variable(&self, arg: &Expr) -> Option<String> {
        let mut free: Vec<String> = tyrus_core::ast::expr_referenced_identifiers(arg)
            .into_iter()
            .filter(|name| self.load_var(name).is_none() && !self.fn_signatures.contains_key(name))
            .collect();
        free.sort();
        free.into_iter().next()
    }

    fn emit_find_variant(
        &mut self,
        view: &ArrayView<'ctx>,
        args: &[Expr],
        reverse: bool,
        return_index: bool,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let available = [
            view.element_type.clone(),
            Type::Usize,
            view.array_type.clone(),
        ];
        let predicate = self.hash_callback_expr(&args[0]);
        let (callback, callback_params) =
            self.emit_callback(&predicate, &available, &Type::Bool)?;
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let i64_type = self.context.i64_type();
        let result_type: BasicTypeEnum<'ctx> = if return_index {
            i64_type.into()
        } else {
            pointer.into()
        };
        let result = self.entry_alloca(result_type, "find_result").unwrap();
        let initial_result: BasicValueEnum<'ctx> = if return_index {
            i64_type.const_int(u64::MAX, true).into()
        } else {
            pointer.const_null().into()
        };
        self.builder.build_store(result, initial_result).unwrap();
        let function = self
            .builder
            .get_insert_block()
            .unwrap()
            .get_parent()
            .unwrap();
        let done = self.context.append_basic_block(function, "array.find.done");
        let condition = self.context.append_basic_block(function, "find.condition");
        let body = self.context.append_basic_block(function, "find.body");
        let found = self.context.append_basic_block(function, "find.found");
        let advance = self.context.append_basic_block(function, "find.advance");
        let index_slot = self.entry_alloca(i64_type, "find_index").unwrap();
        let start = if reverse {
            self.builder
                .build_int_sub(view.length, i64_type.const_int(1, false), "find_last_start")
                .unwrap()
        } else {
            i64_type.const_zero()
        };
        self.builder.build_store(index_slot, start).unwrap();
        self.builder.build_unconditional_branch(condition).unwrap();
        self.builder.position_at_end(condition);
        let index = self
            .builder
            .build_load(i64_type, index_slot, "find_index")
            .unwrap()
            .into_int_value();
        let continues = if reverse {
            self.builder
                .build_int_compare(
                    IntPredicate::SGE,
                    index,
                    i64_type.const_zero(),
                    "find_continues",
                )
                .unwrap()
        } else {
            self.builder
                .build_int_compare(IntPredicate::ULT, index, view.length, "find_continues")
                .unwrap()
        };
        self.builder
            .build_conditional_branch(continues, body, done)
            .unwrap();
        self.builder.position_at_end(body);
        let element = self.load_array_element(view, index);
        let arguments = self.callback_arguments(callback_params.len(), element, index, view.value);
        let matches = self
            .emit_closure_call(callback, &callback_params, &Type::Bool, &arguments)?
            .unwrap()
            .into_int_value();
        self.builder
            .build_conditional_branch(matches, found, advance)
            .unwrap();
        self.builder.position_at_end(found);
        if return_index {
            self.builder.build_store(result, index).unwrap();
        } else {
            let size = self.llvm_type(&view.element_type).size_of().unwrap();
            let (malloc, size) = self.declare_malloc(size);
            let storage = self
                .builder
                .build_call(malloc, &[size.into()], "find_storage")
                .unwrap()
                .try_as_basic_value()
                .basic()
                .unwrap()
                .into_pointer_value();
            self.builder.build_store(storage, element).unwrap();
            self.builder.build_store(result, storage).unwrap();
        }
        self.builder.build_unconditional_branch(done).unwrap();
        self.builder.position_at_end(advance);
        let next = if reverse {
            self.builder
                .build_int_sub(index, i64_type.const_int(1, false), "find_previous")
                .unwrap()
        } else {
            self.builder
                .build_int_add(index, i64_type.const_int(1, false), "find_next")
                .unwrap()
        };
        self.builder.build_store(index_slot, next).unwrap();
        self.builder.build_unconditional_branch(condition).unwrap();
        self.builder.position_at_end(done);
        self.release_synchronous_closure(callback, false)?;
        self.builder
            .build_load(result_type, result, "find_result")
            .map_err(|error| error.to_string())
    }

    /// Whether every call to `reduce`'s callback hands back a value this loop
    /// alone is responsible for freeing.
    ///
    /// This does not need to look at the callback's body at all: any arrow
    /// function is compiled through `emit_arrow_fn`, and every one of its
    /// `return`s already clones into a fresh, independently-owned value
    /// whenever the return type is owned-value-supported (`Str` among
    /// them), that is the same general rule a plain function's owned return
    /// already relies on, not something specific to `reduce`. A first
    /// attempt here tried to prove freshness from the callback's AST shape
    /// instead (matching `acc.concat(w)`, rejecting a bare `acc`) and got it
    /// backwards: a bare `(acc, w) => acc` clones just as much as a `concat`
    /// call does, so restricting to a handful of provable shapes only
    /// under-counted which calls actually needed freeing, narrowed to
    /// `Str` here rather than every owned-value-supported type since that is
    /// what was actually reported leaking; broadening to `Array`/`Optional`/
    /// object accumulators is a distinct change with its own performance
    /// shape (a full clone per iteration) worth its own testing.
    fn reduce_callback_result_is_owned(&self, accumulator_type: &Type) -> bool {
        matches!(transparent_codegen_type(accumulator_type), Type::Str)
    }

    fn emit_reduce(
        &mut self,
        view: &ArrayView<'ctx>,
        args: &[Expr],
        expected: Option<&Type>,
        reverse: bool,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let accumulator_type = expected
            .cloned()
            .or_else(|| args.get(1).and_then(|value| self.codegen_expr_type(value)))
            .unwrap_or_else(|| view.element_type.clone());
        let callback_builds_fresh_string = self.reduce_callback_result_is_owned(&accumulator_type);
        // The loop below is compiled exactly once and runs at runtime for
        // however many elements the array holds, so whether the accumulator
        // is currently owned cannot be tracked as a plain Rust `bool`, that
        // would bake a single yes/no decision into the loop body for every
        // pass through it. It has to be a runtime bit, read and rewritten on
        // each iteration, the same fix `mutable-string-reassignment-in-loop`
        // already needed for the identical reason.
        let owned_slot = self
            .entry_alloca(self.context.bool_type(), "reduce_accumulator_owned")
            .unwrap();
        let accumulator = self
            .entry_alloca(self.llvm_type(&accumulator_type), "reduce_accumulator")
            .unwrap();
        let start = if let Some(initial) = args.get(1) {
            let value = self.emit_expr_as(initial, &accumulator_type)?;
            self.builder.build_store(accumulator, value).unwrap();
            if callback_builds_fresh_string {
                let is_owned = self.forget_owned_native_result(value);
                self.builder
                    .build_store(
                        owned_slot,
                        self.context.bool_type().const_int(is_owned as u64, false),
                    )
                    .unwrap();
            }
            if reverse {
                self.builder
                    .build_int_sub(
                        view.length,
                        self.context.i64_type().const_int(1, false),
                        "reduce_right_start",
                    )
                    .unwrap()
            } else {
                self.context.i64_type().const_zero()
            }
        } else {
            self.emit_array_bounds_check(self.context.i64_type().const_zero(), view.length)?;
            let initial_index = if reverse {
                self.builder
                    .build_int_sub(
                        view.length,
                        self.context.i64_type().const_int(1, false),
                        "reduce_right_initial",
                    )
                    .unwrap()
            } else {
                self.context.i64_type().const_zero()
            };
            let value = self.load_array_element(view, initial_index);
            self.builder.build_store(accumulator, value).unwrap();
            if callback_builds_fresh_string {
                // An array element is always an alias into the array's own
                // buffer, never itself owned.
                self.builder
                    .build_store(owned_slot, self.context.bool_type().const_zero())
                    .unwrap();
            }
            if reverse {
                self.builder
                    .build_int_sub(
                        initial_index,
                        self.context.i64_type().const_int(1, false),
                        "reduce_right_next",
                    )
                    .unwrap()
            } else {
                self.context.i64_type().const_int(1, false)
            }
        };
        let available = [
            accumulator_type.clone(),
            view.element_type.clone(),
            Type::Usize,
            view.array_type.clone(),
        ];
        let (callback, callback_params) =
            self.emit_callback(&args[0], &available, &accumulator_type)?;
        let function = self
            .builder
            .get_insert_block()
            .unwrap()
            .get_parent()
            .unwrap();
        let index_slot = self
            .entry_alloca(self.context.i64_type(), "reduce_index")
            .unwrap();
        self.builder.build_store(index_slot, start).unwrap();
        let condition = self
            .context
            .append_basic_block(function, "reduce.condition");
        let body = self.context.append_basic_block(function, "reduce.body");
        let done = self.context.append_basic_block(function, "reduce.done");
        self.builder.build_unconditional_branch(condition).unwrap();
        self.builder.position_at_end(condition);
        let index = self
            .builder
            .build_load(self.context.i64_type(), index_slot, "reduce_index")
            .unwrap()
            .into_int_value();
        let continues = if reverse {
            self.builder
                .build_int_compare(
                    IntPredicate::SGE,
                    index,
                    self.context.i64_type().const_zero(),
                    "reduce_right_continues",
                )
                .unwrap()
        } else {
            self.builder
                .build_int_compare(IntPredicate::ULT, index, view.length, "reduce_continues")
                .unwrap()
        };
        self.builder
            .build_conditional_branch(continues, body, done)
            .unwrap();
        self.builder.position_at_end(body);
        let current = self
            .builder
            .build_load(
                self.llvm_type(&accumulator_type),
                accumulator,
                "accumulator",
            )
            .unwrap();
        let element = self.load_array_element(view, index);
        let all = [current, element, index.into(), view.value.into()];
        let callback_args = all
            .into_iter()
            .take(callback_params.len())
            .collect::<Vec<_>>();
        let next = self
            .emit_closure_call(
                callback,
                &callback_params,
                &accumulator_type,
                &callback_args,
            )?
            .unwrap();
        if callback_builds_fresh_string {
            // `next` is a brand new allocation on every call this predicate
            // proved (never the same pointer as `current`) so freeing
            // whatever `current` held right before it is overwritten can
            // never double free `next` itself. Whether *this* runtime pass
            // needs that free depends on the bit, not on anything knowable
            // while compiling the loop body once.
            let owned_now = self
                .builder
                .build_load(
                    self.context.bool_type(),
                    owned_slot,
                    "reduce_accumulator_owned",
                )
                .unwrap()
                .into_int_value();
            let free_block = self
                .context
                .append_basic_block(function, "reduce.accumulator.free");
            let after_free_block = self
                .context
                .append_basic_block(function, "reduce.accumulator.after_free");
            self.builder
                .build_conditional_branch(owned_now, free_block, after_free_block)
                .unwrap();
            self.builder.position_at_end(free_block);
            self.emit_owned_native_release(current, &accumulator_type, &ReleasePlan::Deep);
            self.builder
                .build_unconditional_branch(after_free_block)
                .unwrap();
            self.builder.position_at_end(after_free_block);
            self.builder
                .build_store(owned_slot, self.context.bool_type().const_int(1, false))
                .unwrap();
        }
        self.builder.build_store(accumulator, next).unwrap();
        let next_index = if reverse {
            self.builder
                .build_int_sub(
                    index,
                    self.context.i64_type().const_int(1, false),
                    "reduce_right_next",
                )
                .unwrap()
        } else {
            self.builder
                .build_int_add(
                    index,
                    self.context.i64_type().const_int(1, false),
                    "reduce_next",
                )
                .unwrap()
        };
        self.builder.build_store(index_slot, next_index).unwrap();
        self.builder.build_unconditional_branch(condition).unwrap();
        self.builder.position_at_end(done);
        self.release_synchronous_closure(callback, false)?;
        let result = self
            .builder
            .build_load(
                self.llvm_type(&accumulator_type),
                accumulator,
                "reduce_result",
            )
            .map_err(|error| error.to_string())?;
        if callback_builds_fresh_string {
            // Whether the final value is owned depends on how many times the
            // loop actually ran at runtime (zero iterations returns the seed
            // unchanged), exactly the "known only at runtime" shape
            // `record_conditionally_owned_result` exists for, reusing the
            // same mechanism a user function's per-path-owned return already
            // relies on.
            let owned_bit = self
                .builder
                .build_load(
                    self.context.bool_type(),
                    owned_slot,
                    "reduce_accumulator_owned_final",
                )
                .unwrap()
                .into_int_value();
            self.record_conditionally_owned_result(result, accumulator_type, owned_bit);
        }
        Ok(result)
    }

    fn emit_sort(
        &mut self,
        view: &ArrayView<'ctx>,
        args: &[Expr],
        copy: bool,
        keyed: Option<(usize, Type, bool)>,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        self.emit_stable_merge_sort(view, args, copy, keyed)
    }

    fn emit_stable_merge_sort(
        &mut self,
        view: &ArrayView<'ctx>,
        args: &[Expr],
        copy: bool,
        keyed: Option<(usize, Type, bool)>,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let target = if copy {
            let output = self
                .entry_alloca(view.llvm_array_type, "sorted_output")
                .unwrap();
            let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
            let i64_type = self.context.i64_type();
            let i32_type = self.context.i32_type();
            let slice = self.declare_libc_fn(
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
            let size = self.llvm_type(&view.element_type).size_of().unwrap();
            self.builder
                .build_call(
                    slice,
                    &[
                        view.slot.into(),
                        i64_type.const_zero().into(),
                        view.length.into(),
                        size.into(),
                        output.into(),
                    ],
                    "array_to_sorted_copy",
                )
                .unwrap();
            output
        } else {
            view.slot
        };
        let target_value = self
            .builder
            .build_load(view.llvm_array_type, target, "stable_sort_array")
            .unwrap()
            .into_struct_value();
        let data = self
            .builder
            .build_extract_value(target_value, 0, "stable_sort_data")
            .unwrap()
            .into_pointer_value();
        let element_type = self.llvm_type(&view.element_type);
        let element_size = element_type
            .size_of()
            .ok_or_else(|| format!("error: type `{}` has no native size", view.element_type))?;
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let allocation_size = self
            .builder
            .build_int_mul(view.length, element_size, "stable_sort_buffer_size")
            .unwrap();
        let (malloc, allocation_size) = self.declare_malloc(allocation_size);
        let scratch = self
            .builder
            .build_call(malloc, &[allocation_size.into()], "stable_sort_scratch")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .ok_or("internal: stable sort malloc returned void")?
            .into_pointer_value();
        let callback = if let Some(callback) = args.first() {
            Some(self.emit_callback(
                callback,
                &[view.element_type.clone(), view.element_type.clone()],
                &Type::I32,
            )?)
        } else {
            None
        };
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: stable sort outside function")?;
        let i64_type = self.context.i64_type();
        let zero = i64_type.const_zero();
        let one = i64_type.const_int(1, false);
        let width_slot = self.entry_alloca(i64_type, "stable_sort_width").unwrap();
        let left_slot = self.entry_alloca(i64_type, "stable_sort_left").unwrap();
        let left_cursor = self.entry_alloca(i64_type, "stable_sort_i").unwrap();
        let right_cursor = self.entry_alloca(i64_type, "stable_sort_j").unwrap();
        let output_cursor = self.entry_alloca(i64_type, "stable_sort_k").unwrap();
        self.builder.build_store(width_slot, one).unwrap();

        let pass_condition = self
            .context
            .append_basic_block(function, "stable_sort.pass.condition");
        let pass_body = self
            .context
            .append_basic_block(function, "stable_sort.pass.body");
        let left_condition = self
            .context
            .append_basic_block(function, "stable_sort.left.condition");
        let merge_setup = self
            .context
            .append_basic_block(function, "stable_sort.merge.setup");
        let merge_condition = self
            .context
            .append_basic_block(function, "stable_sort.merge.condition");
        let compare = self
            .context
            .append_basic_block(function, "stable_sort.compare");
        let take_left = self
            .context
            .append_basic_block(function, "stable_sort.take.left");
        let take_right = self
            .context
            .append_basic_block(function, "stable_sort.take.right");
        let drain_left_condition = self
            .context
            .append_basic_block(function, "stable_sort.drain.left.condition");
        let drain_left = self
            .context
            .append_basic_block(function, "stable_sort.drain.left");
        let drain_right_condition = self
            .context
            .append_basic_block(function, "stable_sort.drain.right.condition");
        let drain_right = self
            .context
            .append_basic_block(function, "stable_sort.drain.right");
        let copy_condition = self
            .context
            .append_basic_block(function, "stable_sort.copy.condition");
        let copy_body = self
            .context
            .append_basic_block(function, "stable_sort.copy.body");
        let next_left = self
            .context
            .append_basic_block(function, "stable_sort.next.left");
        let next_width = self
            .context
            .append_basic_block(function, "stable_sort.next.width");
        let width_to_length = self
            .context
            .append_basic_block(function, "stable_sort.width.to.length");
        let width_double = self
            .context
            .append_basic_block(function, "stable_sort.width.double");
        let done = self
            .context
            .append_basic_block(function, "stable_sort.done");
        self.builder
            .build_unconditional_branch(pass_condition)
            .unwrap();

        self.builder.position_at_end(pass_condition);
        let width = self
            .builder
            .build_load(i64_type, width_slot, "stable_sort_width_value")
            .unwrap()
            .into_int_value();
        let has_pass = self
            .builder
            .build_int_compare(
                IntPredicate::ULT,
                width,
                view.length,
                "stable_sort_has_pass",
            )
            .unwrap();
        self.builder
            .build_conditional_branch(has_pass, pass_body, done)
            .unwrap();

        self.builder.position_at_end(pass_body);
        self.builder.build_store(left_slot, zero).unwrap();
        self.builder
            .build_unconditional_branch(left_condition)
            .unwrap();

        self.builder.position_at_end(left_condition);
        let left = self
            .builder
            .build_load(i64_type, left_slot, "stable_sort_left_value")
            .unwrap()
            .into_int_value();
        let has_left = self
            .builder
            .build_int_compare(IntPredicate::ULT, left, view.length, "stable_sort_has_left")
            .unwrap();
        self.builder
            .build_conditional_branch(has_left, merge_setup, next_width)
            .unwrap();

        self.builder.position_at_end(merge_setup);
        let remaining = self
            .builder
            .build_int_sub(view.length, left, "stable_sort_remaining")
            .unwrap();
        let left_width = self
            .builder
            .build_select(
                self.builder
                    .build_int_compare(
                        IntPredicate::ULT,
                        width,
                        remaining,
                        "stable_sort_left_has_width",
                    )
                    .unwrap(),
                width,
                remaining,
                "stable_sort_left_width",
            )
            .unwrap()
            .into_int_value();
        let mid = self
            .builder
            .build_int_add(left, left_width, "stable_sort_mid")
            .unwrap();
        let after_mid = self
            .builder
            .build_int_sub(view.length, mid, "stable_sort_after_mid")
            .unwrap();
        let right_width = self
            .builder
            .build_select(
                self.builder
                    .build_int_compare(
                        IntPredicate::ULT,
                        width,
                        after_mid,
                        "stable_sort_right_has_width",
                    )
                    .unwrap(),
                width,
                after_mid,
                "stable_sort_right_width",
            )
            .unwrap()
            .into_int_value();
        let right = self
            .builder
            .build_int_add(mid, right_width, "stable_sort_right")
            .unwrap();
        self.builder.build_store(left_cursor, left).unwrap();
        self.builder.build_store(right_cursor, mid).unwrap();
        self.builder.build_store(output_cursor, left).unwrap();
        self.builder
            .build_unconditional_branch(merge_condition)
            .unwrap();

        self.builder.position_at_end(merge_condition);
        let i = self
            .builder
            .build_load(i64_type, left_cursor, "stable_sort_i_value")
            .unwrap()
            .into_int_value();
        let j = self
            .builder
            .build_load(i64_type, right_cursor, "stable_sort_j_value")
            .unwrap()
            .into_int_value();
        let left_available = self
            .builder
            .build_int_compare(IntPredicate::ULT, i, mid, "stable_sort_left_available")
            .unwrap();
        let right_available = self
            .builder
            .build_int_compare(IntPredicate::ULT, j, right, "stable_sort_right_available")
            .unwrap();
        let both_available = self
            .builder
            .build_and(
                left_available,
                right_available,
                "stable_sort_both_available",
            )
            .unwrap();
        let drain_left_or_right = self
            .context
            .append_basic_block(function, "stable_sort.drain.select");
        self.builder
            .build_conditional_branch(both_available, compare, drain_left_or_right)
            .unwrap();

        self.builder.position_at_end(drain_left_or_right);
        self.builder
            .build_conditional_branch(left_available, drain_left_condition, drain_right_condition)
            .unwrap();

        self.builder.position_at_end(compare);
        let left_slot_value = unsafe {
            self.builder
                .build_gep(element_type, data, &[i], "stable_sort_left_slot")
                .unwrap()
        };
        let right_slot_value = unsafe {
            self.builder
                .build_gep(element_type, data, &[j], "stable_sort_right_slot")
                .unwrap()
        };
        let left_value = self
            .builder
            .build_load(
                element_type,
                left_slot_value,
                "stable_sort_left_value_loaded",
            )
            .unwrap();
        let right_value = self
            .builder
            .build_load(
                element_type,
                right_slot_value,
                "stable_sort_right_value_loaded",
            )
            .unwrap();
        let comparison = if let Some((closure, params)) = &callback {
            self.emit_closure_call(*closure, params, &Type::I32, &[left_value, right_value])?
                .unwrap()
                .into_int_value()
        } else if let Some((field_index, field_type, descending)) = &keyed {
            let left_key = self
                .builder
                .build_extract_value(
                    left_value.into_struct_value(),
                    *field_index as u32,
                    "stable_sort_key_left",
                )
                .map_err(|error| error.to_string())?;
            let right_key = self
                .builder
                .build_extract_value(
                    right_value.into_struct_value(),
                    *field_index as u32,
                    "stable_sort_key_right",
                )
                .map_err(|error| error.to_string())?;
            if *descending {
                self.emit_default_sort_comparison(field_type, right_key, left_key)?
            } else {
                self.emit_default_sort_comparison(field_type, left_key, right_key)?
            }
        } else {
            self.emit_default_sort_comparison(&view.element_type, left_value, right_value)?
        };
        let choose_right = self
            .builder
            .build_int_compare(
                IntPredicate::SGT,
                comparison,
                self.context.i32_type().const_zero(),
                "stable_sort_choose_right",
            )
            .unwrap();
        self.builder
            .build_conditional_branch(choose_right, take_right, take_left)
            .unwrap();

        self.builder.position_at_end(take_left);
        let k = self
            .builder
            .build_load(i64_type, output_cursor, "stable_sort_k_left")
            .unwrap()
            .into_int_value();
        let temp_left = unsafe {
            self.builder
                .build_gep(element_type, scratch, &[k], "stable_sort_temp_left")
                .unwrap()
        };
        self.builder.build_store(temp_left, left_value).unwrap();
        self.builder
            .build_store(
                left_cursor,
                self.builder
                    .build_int_add(i, one, "stable_sort_i_next")
                    .unwrap(),
            )
            .unwrap();
        self.builder
            .build_store(
                output_cursor,
                self.builder
                    .build_int_add(k, one, "stable_sort_k_next")
                    .unwrap(),
            )
            .unwrap();
        self.builder
            .build_unconditional_branch(merge_condition)
            .unwrap();

        self.builder.position_at_end(take_right);
        let k = self
            .builder
            .build_load(i64_type, output_cursor, "stable_sort_k_right")
            .unwrap()
            .into_int_value();
        let temp_right = unsafe {
            self.builder
                .build_gep(element_type, scratch, &[k], "stable_sort_temp_right")
                .unwrap()
        };
        self.builder.build_store(temp_right, right_value).unwrap();
        self.builder
            .build_store(
                right_cursor,
                self.builder
                    .build_int_add(j, one, "stable_sort_j_next")
                    .unwrap(),
            )
            .unwrap();
        self.builder
            .build_store(
                output_cursor,
                self.builder
                    .build_int_add(k, one, "stable_sort_k_next")
                    .unwrap(),
            )
            .unwrap();
        self.builder
            .build_unconditional_branch(merge_condition)
            .unwrap();

        self.builder.position_at_end(drain_left_condition);
        let i = self
            .builder
            .build_load(i64_type, left_cursor, "stable_sort_drain_i")
            .unwrap()
            .into_int_value();
        let has_i = self
            .builder
            .build_int_compare(IntPredicate::ULT, i, mid, "stable_sort_drain_has_i")
            .unwrap();
        self.builder
            .build_conditional_branch(has_i, drain_left, drain_right_condition)
            .unwrap();
        self.builder.position_at_end(drain_left);
        let k = self
            .builder
            .build_load(i64_type, output_cursor, "stable_sort_drain_left_k")
            .unwrap()
            .into_int_value();
        let source = unsafe {
            self.builder
                .build_gep(element_type, data, &[i], "stable_sort_drain_left_source")
                .unwrap()
        };
        let destination = unsafe {
            self.builder
                .build_gep(
                    element_type,
                    scratch,
                    &[k],
                    "stable_sort_drain_left_destination",
                )
                .unwrap()
        };
        self.builder
            .build_store(
                destination,
                self.builder
                    .build_load(element_type, source, "stable_sort_drain_left_value")
                    .unwrap(),
            )
            .unwrap();
        self.builder
            .build_store(
                left_cursor,
                self.builder
                    .build_int_add(i, one, "stable_sort_drain_left_next_i")
                    .unwrap(),
            )
            .unwrap();
        self.builder
            .build_store(
                output_cursor,
                self.builder
                    .build_int_add(k, one, "stable_sort_drain_left_next_k")
                    .unwrap(),
            )
            .unwrap();
        self.builder
            .build_unconditional_branch(drain_left_condition)
            .unwrap();

        self.builder.position_at_end(drain_right_condition);
        let j = self
            .builder
            .build_load(i64_type, right_cursor, "stable_sort_drain_j")
            .unwrap()
            .into_int_value();
        let has_j = self
            .builder
            .build_int_compare(IntPredicate::ULT, j, right, "stable_sort_drain_has_j")
            .unwrap();
        self.builder
            .build_conditional_branch(has_j, drain_right, copy_condition)
            .unwrap();
        self.builder.position_at_end(drain_right);
        let k = self
            .builder
            .build_load(i64_type, output_cursor, "stable_sort_drain_right_k")
            .unwrap()
            .into_int_value();
        let source = unsafe {
            self.builder
                .build_gep(element_type, data, &[j], "stable_sort_drain_right_source")
                .unwrap()
        };
        let destination = unsafe {
            self.builder
                .build_gep(
                    element_type,
                    scratch,
                    &[k],
                    "stable_sort_drain_right_destination",
                )
                .unwrap()
        };
        self.builder
            .build_store(
                destination,
                self.builder
                    .build_load(element_type, source, "stable_sort_drain_right_value")
                    .unwrap(),
            )
            .unwrap();
        self.builder
            .build_store(
                right_cursor,
                self.builder
                    .build_int_add(j, one, "stable_sort_drain_right_next_j")
                    .unwrap(),
            )
            .unwrap();
        self.builder
            .build_store(
                output_cursor,
                self.builder
                    .build_int_add(k, one, "stable_sort_drain_right_next_k")
                    .unwrap(),
            )
            .unwrap();
        self.builder
            .build_unconditional_branch(drain_right_condition)
            .unwrap();

        self.builder.position_at_end(copy_condition);
        let copy_index = self
            .builder
            .build_load(i64_type, left_slot, "stable_sort_copy_index")
            .unwrap()
            .into_int_value();
        let copy_end = right;
        let has_copy = self
            .builder
            .build_int_compare(
                IntPredicate::ULT,
                copy_index,
                copy_end,
                "stable_sort_has_copy",
            )
            .unwrap();
        self.builder
            .build_conditional_branch(has_copy, copy_body, next_left)
            .unwrap();
        self.builder.position_at_end(copy_body);
        let source = unsafe {
            self.builder
                .build_gep(
                    element_type,
                    scratch,
                    &[copy_index],
                    "stable_sort_copy_source",
                )
                .unwrap()
        };
        let destination = unsafe {
            self.builder
                .build_gep(
                    element_type,
                    data,
                    &[copy_index],
                    "stable_sort_copy_destination",
                )
                .unwrap()
        };
        self.builder
            .build_store(
                destination,
                self.builder
                    .build_load(element_type, source, "stable_sort_copy_value")
                    .unwrap(),
            )
            .unwrap();
        self.builder
            .build_store(
                left_slot,
                self.builder
                    .build_int_add(copy_index, one, "stable_sort_copy_next")
                    .unwrap(),
            )
            .unwrap();
        self.builder
            .build_unconditional_branch(copy_condition)
            .unwrap();

        self.builder.position_at_end(next_left);
        self.builder.build_store(left_slot, right).unwrap();
        self.builder
            .build_unconditional_branch(left_condition)
            .unwrap();

        self.builder.position_at_end(next_width);
        let half = self
            .builder
            .build_int_unsigned_div(
                view.length,
                i64_type.const_int(2, false),
                "stable_sort_half_length",
            )
            .unwrap();
        let width_large = self
            .builder
            .build_int_compare(IntPredicate::UGT, width, half, "stable_sort_width_large")
            .unwrap();
        self.builder
            .build_conditional_branch(width_large, width_to_length, width_double)
            .unwrap();
        self.builder.position_at_end(width_to_length);
        self.builder.build_store(width_slot, view.length).unwrap();
        self.builder
            .build_unconditional_branch(pass_condition)
            .unwrap();
        self.builder.position_at_end(width_double);
        self.builder
            .build_store(
                width_slot,
                self.builder
                    .build_int_mul(
                        width,
                        i64_type.const_int(2, false),
                        "stable_sort_width_next",
                    )
                    .unwrap(),
            )
            .unwrap();
        self.builder
            .build_unconditional_branch(pass_condition)
            .unwrap();

        self.builder.position_at_end(done);
        let free = self.declare_libc_fn("free", &[pointer.into()], None);
        self.builder
            .build_call(free, &[scratch.into()], "stable_sort_free_scratch")
            .unwrap();
        if let Some((closure, _)) = callback {
            self.release_synchronous_closure(closure, false)?;
        }
        self.builder
            .build_load(view.llvm_array_type, target, "stable_sort_result")
            .map_err(|error| error.to_string())
    }

    #[allow(dead_code)]
    fn emit_insertion_sort(
        &mut self,
        view: &ArrayView<'ctx>,
        args: &[Expr],
        copy: bool,
        keyed: Option<(usize, Type, bool)>,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let target = if copy {
            let output = self
                .entry_alloca(view.llvm_array_type, "sorted_output")
                .unwrap();
            let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
            let i64_type = self.context.i64_type();
            let i32_type = self.context.i32_type();
            let slice = self.declare_libc_fn(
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
            let size = self.llvm_type(&view.element_type).size_of().unwrap();
            self.builder
                .build_call(
                    slice,
                    &[
                        view.slot.into(),
                        i64_type.const_zero().into(),
                        view.length.into(),
                        size.into(),
                        output.into(),
                    ],
                    "array_to_sorted_copy",
                )
                .unwrap();
            output
        } else {
            view.slot
        };
        let target_value = self
            .builder
            .build_load(view.llvm_array_type, target, "sort_array")
            .unwrap()
            .into_struct_value();
        let data = self
            .builder
            .build_extract_value(target_value, 0, "sort_data")
            .unwrap()
            .into_pointer_value();
        let callback = if let Some(callback) = args.first() {
            Some(self.emit_callback(
                callback,
                &[view.element_type.clone(), view.element_type.clone()],
                &Type::I32,
            )?)
        } else {
            None
        };

        let function = self
            .builder
            .get_insert_block()
            .unwrap()
            .get_parent()
            .unwrap();
        let i64_type = self.context.i64_type();
        let outer_index = self.entry_alloca(i64_type, "sort_outer_index").unwrap();
        let inner_index = self.entry_alloca(i64_type, "sort_inner_index").unwrap();
        self.builder
            .build_store(outer_index, i64_type.const_int(1, false))
            .unwrap();
        let outer_condition = self
            .context
            .append_basic_block(function, "sort.outer.condition");
        let outer_body = self.context.append_basic_block(function, "sort.outer.body");
        let inner_condition = self
            .context
            .append_basic_block(function, "sort.inner.condition");
        let compare_block = self.context.append_basic_block(function, "sort.compare");
        let swap_block = self.context.append_basic_block(function, "sort.swap");
        let next_outer = self.context.append_basic_block(function, "sort.next.outer");
        let done = self.context.append_basic_block(function, "sort.done");
        self.builder
            .build_unconditional_branch(outer_condition)
            .unwrap();

        self.builder.position_at_end(outer_condition);
        let outer = self
            .builder
            .build_load(i64_type, outer_index, "sort_outer")
            .unwrap()
            .into_int_value();
        let has_outer = self
            .builder
            .build_int_compare(IntPredicate::ULT, outer, view.length, "sort_has_outer")
            .unwrap();
        self.builder
            .build_conditional_branch(has_outer, outer_body, done)
            .unwrap();
        self.builder.position_at_end(outer_body);
        self.builder.build_store(inner_index, outer).unwrap();
        self.builder
            .build_unconditional_branch(inner_condition)
            .unwrap();

        self.builder.position_at_end(inner_condition);
        let inner = self
            .builder
            .build_load(i64_type, inner_index, "sort_inner")
            .unwrap()
            .into_int_value();
        let can_compare = self
            .builder
            .build_int_compare(
                IntPredicate::UGT,
                inner,
                i64_type.const_zero(),
                "sort_can_compare",
            )
            .unwrap();
        self.builder
            .build_conditional_branch(can_compare, compare_block, next_outer)
            .unwrap();

        self.builder.position_at_end(compare_block);
        let left_index = self
            .builder
            .build_int_sub(inner, i64_type.const_int(1, false), "sort_left_index")
            .unwrap();
        let left_slot = unsafe {
            self.builder
                .build_gep(
                    self.llvm_type(&view.element_type),
                    data,
                    &[left_index],
                    "sort_left",
                )
                .unwrap()
        };
        let right_slot = unsafe {
            self.builder
                .build_gep(
                    self.llvm_type(&view.element_type),
                    data,
                    &[inner],
                    "sort_right",
                )
                .unwrap()
        };
        let left = self
            .builder
            .build_load(
                self.llvm_type(&view.element_type),
                left_slot,
                "sort_left_value",
            )
            .unwrap();
        let right = self
            .builder
            .build_load(
                self.llvm_type(&view.element_type),
                right_slot,
                "sort_right_value",
            )
            .unwrap();
        let (comparison, descending) = if let Some((closure, params)) = &callback {
            (
                self.emit_closure_call(*closure, params, &Type::I32, &[left, right])?
                    .unwrap()
                    .into_int_value(),
                false,
            )
        } else if let Some((field_index, field_type, descending)) = &keyed {
            let left_key = self
                .builder
                .build_extract_value(
                    left.into_struct_value(),
                    *field_index as u32,
                    "sort_key_left",
                )
                .map_err(|error| error.to_string())?;
            let right_key = self
                .builder
                .build_extract_value(
                    right.into_struct_value(),
                    *field_index as u32,
                    "sort_key_right",
                )
                .map_err(|error| error.to_string())?;
            (
                self.emit_default_sort_comparison(field_type, left_key, right_key)?,
                *descending,
            )
        } else {
            (
                self.emit_default_sort_comparison(&view.element_type, left, right)?,
                false,
            )
        };
        let should_swap = self
            .builder
            .build_int_compare(
                if descending {
                    IntPredicate::SLT
                } else {
                    IntPredicate::SGT
                },
                comparison,
                self.context.i32_type().const_zero(),
                "sort_should_swap",
            )
            .unwrap();
        self.builder
            .build_conditional_branch(should_swap, swap_block, next_outer)
            .unwrap();

        self.builder.position_at_end(swap_block);
        self.builder.build_store(left_slot, right).unwrap();
        self.builder.build_store(right_slot, left).unwrap();
        self.builder.build_store(inner_index, left_index).unwrap();
        self.builder
            .build_unconditional_branch(inner_condition)
            .unwrap();

        self.builder.position_at_end(next_outer);
        let next = self
            .builder
            .build_int_add(outer, i64_type.const_int(1, false), "sort_next_outer")
            .unwrap();
        self.builder.build_store(outer_index, next).unwrap();
        self.builder
            .build_unconditional_branch(outer_condition)
            .unwrap();

        self.builder.position_at_end(done);
        if let Some((closure, _)) = callback {
            self.release_synchronous_closure(closure, false)?;
        }
        self.builder
            .build_load(view.llvm_array_type, target, "sort_result")
            .map_err(|error| error.to_string())
    }

    pub(super) fn emit_keyed_sort(
        &mut self,
        view: &ArrayView<'ctx>,
        args: &[Expr],
        copy: bool,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let key = match args.first().map(|argument| argument.kind()) {
            Some(ExprKind::StrLit(key)) => key,
            _ => {
                return Err(
                    "error: keyed array sorting requires a string literal field name".to_string(),
                );
            }
        };
        let is_object = matches!(
            transparent_codegen_type(&view.element_type),
            Type::Object(_)
        ) || matches!(transparent_codegen_type(&view.element_type), Type::Named(name) if self.interfaces.contains_key(name));
        if !is_object {
            return Err(format!(
                "error: keyed array sorting requires object elements, found `{}`",
                view.element_type
            ));
        }
        let field_index = self
            .struct_field_index(&view.element_type, key)
            .ok_or_else(|| {
                format!(
                    "error: sort key `{key}` is not a field of `{}`",
                    view.element_type
                )
            })?;
        let field_type = self
            .struct_field_type(&view.element_type, key)
            .expect("field index and field type must resolve together");
        let descending = matches!(
            args.get(1).map(|argument| argument.kind()),
            Some(ExprKind::StrLit(value)) if value == "desc"
        );
        self.emit_sort(
            view,
            &[],
            copy,
            Some((field_index as usize, field_type, descending)),
        )
    }

    pub(super) fn emit_keyed_aggregate(
        &mut self,
        view: &ArrayView<'ctx>,
        args: &[Expr],
        average: bool,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let key = match args.first().map(|argument| argument.kind()) {
            Some(ExprKind::StrLit(key)) => key,
            _ => {
                return Err(
                    "error: keyed array aggregation requires a string literal field name"
                        .to_string(),
                );
            }
        };
        let is_object = matches!(
            transparent_codegen_type(&view.element_type),
            Type::Object(_)
        ) || matches!(transparent_codegen_type(&view.element_type), Type::Named(name) if self.interfaces.contains_key(name));
        if !is_object {
            return Err(format!(
                "error: keyed array aggregation requires object elements, found `{}`",
                view.element_type
            ));
        }
        let field_index = self
            .struct_field_index(&view.element_type, key)
            .ok_or_else(|| {
                format!(
                    "error: aggregate key `{key}` is not a field of `{}`",
                    view.element_type
                )
            })?;
        let field_type = self
            .struct_field_type(&view.element_type, key)
            .expect("field index and field type must resolve together");
        let field_llvm = self.llvm_type(&field_type);

        let data = view.data;
        let length = view.length;

        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: keyed aggregate outside function")?;

        let accumulator = self.builder.build_alloca(field_llvm, "agg_acc").unwrap();
        let initial: BasicValueEnum<'ctx> = if field_llvm.is_float_type() {
            field_llvm.into_float_type().const_float(0.0).into()
        } else {
            field_llvm.into_int_type().const_int(0, false).into()
        };
        self.builder.build_store(accumulator, initial).unwrap();

        let index = self
            .builder
            .build_alloca(self.context.i64_type(), "agg_index")
            .unwrap();
        self.builder
            .build_store(index, self.context.i64_type().const_zero())
            .unwrap();

        let cond_block = self.context.append_basic_block(function, "agg_cond");
        let body_block = self.context.append_basic_block(function, "agg_body");
        let done_block = self.context.append_basic_block(function, "agg_done");

        self.builder.build_unconditional_branch(cond_block).unwrap();
        self.builder.position_at_end(cond_block);
        let cur = self
            .builder
            .build_load(self.context.i64_type(), index, "agg_idx")
            .unwrap()
            .into_int_value();
        let more = self
            .builder
            .build_int_compare(IntPredicate::ULT, cur, length, "agg_more")
            .unwrap();
        self.builder
            .build_conditional_branch(more, body_block, done_block)
            .unwrap();

        self.builder.position_at_end(body_block);
        let elem_ptr = unsafe {
            self.builder.build_gep(
                self.llvm_type(&view.element_type),
                data,
                &[cur],
                "agg_elem_ptr",
            )
        }
        .map_err(|e| e.to_string())?;
        let elem = self
            .builder
            .build_load(self.llvm_type(&view.element_type), elem_ptr, "agg_elem")
            .map_err(|e| e.to_string())?;
        let field_val = self
            .builder
            .build_extract_value(elem.into_struct_value(), field_index, "agg_field")
            .map_err(|e| e.to_string())?;

        let cur_acc = self
            .builder
            .build_load(field_llvm, accumulator, "agg_cur_acc")
            .map_err(|e| e.to_string())?;
        let next_acc: BasicValueEnum<'ctx> = if field_llvm.is_float_type() {
            self.builder
                .build_float_add(
                    cur_acc.into_float_value(),
                    field_val.into_float_value(),
                    "agg_next",
                )
                .unwrap()
                .into()
        } else {
            self.builder
                .build_int_add(
                    cur_acc.into_int_value(),
                    field_val.into_int_value(),
                    "agg_next",
                )
                .unwrap()
                .into()
        };
        self.builder.build_store(accumulator, next_acc).unwrap();

        let next_idx = self
            .builder
            .build_int_add(
                cur,
                self.context.i64_type().const_int(1, false),
                "agg_next_idx",
            )
            .unwrap();
        self.builder.build_store(index, next_idx).unwrap();
        self.builder.build_unconditional_branch(cond_block).unwrap();

        self.builder.position_at_end(done_block);
        let final_acc = self
            .builder
            .build_load(field_llvm, accumulator, "agg_final")
            .map_err(|e| e.to_string())?;

        if average {
            let float_acc = if field_llvm.is_float_type() {
                final_acc.into_float_value()
            } else {
                self.builder
                    .build_signed_int_to_float(
                        final_acc.into_int_value(),
                        self.context.f64_type(),
                        "agg_to_float",
                    )
                    .unwrap()
            };
            let len_f64 = self
                .builder
                .build_signed_int_to_float(length, self.context.f64_type(), "agg_len_f64")
                .unwrap();
            let avg = self
                .builder
                .build_float_div(float_acc, len_f64, "agg_avg")
                .unwrap();
            let boxed = self.emit_optional_box(avg.into(), &Type::F64)?;
            return Ok(boxed.into());
        }

        Ok(final_acc)
    }

    fn emit_default_sort_comparison(
        &self,
        element_type: &Type,
        left: BasicValueEnum<'ctx>,
        right: BasicValueEnum<'ctx>,
    ) -> Result<IntValue<'ctx>, String> {
        let greater = match element_type {
            Type::I32 | Type::I64 | Type::I128 | Type::Isize | Type::Bool => self
                .builder
                .build_int_compare(
                    IntPredicate::SGT,
                    left.into_int_value(),
                    right.into_int_value(),
                    "sort_greater",
                )
                .unwrap(),
            Type::U32 | Type::U64 | Type::U128 | Type::Usize => self
                .builder
                .build_int_compare(
                    IntPredicate::UGT,
                    left.into_int_value(),
                    right.into_int_value(),
                    "sort_greater",
                )
                .unwrap(),
            Type::F32 | Type::F64 | Type::F128 => self
                .builder
                .build_float_compare(
                    inkwell::FloatPredicate::OGT,
                    left.into_float_value(),
                    right.into_float_value(),
                    "sort_greater",
                )
                .unwrap(),
            Type::Str => {
                // Ordering, not equality: the default sort needs the sign.
                return self.emit_string_compare(
                    left.into_struct_value(),
                    right.into_struct_value(),
                    "sort_compare",
                );
            }
            _ => {
                return Err(format!(
                    "error: default sort is not available for `{element_type}`; provide a comparator"
                ));
            }
        };
        Ok(self
            .builder
            .build_int_z_extend(greater, self.context.i32_type(), "sort_comparison")
            .unwrap())
    }

    fn emit_flat(
        &mut self,
        view: &ArrayView<'ctx>,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let depth = match args.first() {
            None => 1,
            Some(Expr {
                kind: ExprKind::IntLit(depth),
                ..
            }) if *depth >= 0 => *depth as usize,
            Some(_) => {
                return Err(
                    "error: `flat` depth must be a non-negative integer literal in native tyrus"
                        .to_string(),
                );
            }
        };
        let output_element = flatten_array_element(&view.element_type, depth);
        let (output, output_type) = self.empty_array_slot(&output_element, "flat_output");
        self.emit_forward_loop(view.length, "array.flat", |this, index| {
            let value = this.load_array_element(view, index);
            this.emit_flattened_value(output, &output_element, &view.element_type, value, depth)
        })?;
        self.builder
            .build_load(output_type, output, "flat_result")
            .map_err(|error| error.to_string())
    }

    fn emit_flat_map(
        &mut self,
        view: &ArrayView<'ctx>,
        args: &[Expr],
        expected: Option<&Type>,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let inferred_output;
        let result_type = if let Some(expected) = expected {
            expected
        } else {
            let callback_return = self
                .infer_callback_return_type(
                    &args[0],
                    &[
                        view.element_type.clone(),
                        Type::Usize,
                        view.array_type.clone(),
                    ],
                )
                .ok_or("error: cannot infer `flatMap` callback return type")?;
            let Type::Array(element) = callback_return else {
                return Err("error: `flatMap` callback must return an array".to_string());
            };
            inferred_output = Type::Array(element);
            &inferred_output
        };
        let Type::Array(output_element) = result_type else {
            return Err("error: `flatMap` result must be an array".to_string());
        };
        let callback_return = Type::Array(output_element.clone());
        let available = [
            view.element_type.clone(),
            Type::Usize,
            view.array_type.clone(),
        ];
        let (callback, callback_params) =
            self.emit_callback(&args[0], &available, &callback_return)?;
        let (output, output_type) = self.empty_array_slot(output_element, "flat_map_output");
        self.emit_forward_loop(view.length, "array.flatMap", |this, index| {
            let element = this.load_array_element(view, index);
            let arguments =
                this.callback_arguments(callback_params.len(), element, index, view.value);
            let mapped = this
                .emit_closure_call(callback, &callback_params, &callback_return, &arguments)?
                .ok_or("internal: flatMap callback returned void")?;
            this.emit_flattened_value(output, output_element, &callback_return, mapped, 1)?;
            // `mapped` is a fresh array built once per call by the callback,
            // unlike `.flat()`'s own recursive case, which flattens an
            // element already owned by the *receiver* array (freeing it here
            // would double-free that receiver's own later cleanup), this one
            // has no other owner. Every element was already copied out by
            // value above, so only the buffer, never reachable again after
            // this call returns, needs releasing, mirroring the
            // buffer-only release an array literal's own buffer gets.
            let data = this
                .builder
                .build_extract_value(mapped.into_struct_value(), 0, "flat_map.mapped.data")
                .unwrap();
            let free = this.declare_libc_fn(
                "free",
                &[this
                    .context
                    .ptr_type(inkwell::AddressSpace::default())
                    .into()],
                None,
            );
            this.builder.build_call(free, &[data.into()], "").unwrap();
            Ok(())
        })?;
        self.release_synchronous_closure(callback, false)?;
        self.builder
            .build_load(output_type, output, "flat_map_result")
            .map_err(|error| error.to_string())
    }

    fn emit_flattened_value(
        &mut self,
        output: PointerValue<'ctx>,
        output_element: &Type,
        value_type: &Type,
        value: BasicValueEnum<'ctx>,
        depth: usize,
    ) -> Result<(), String> {
        if depth > 0 {
            if let Type::Array(inner) = value_type {
                let array = value.into_struct_value();
                let data = self
                    .builder
                    .build_extract_value(array, 0, "flat_nested_data")
                    .unwrap()
                    .into_pointer_value();
                let length = self
                    .builder
                    .build_extract_value(array, 1, "flat_nested_length")
                    .unwrap()
                    .into_int_value();
                return self.emit_forward_loop(length, "array.flat.nested", |this, index| {
                    let slot = unsafe {
                        this.builder
                            .build_gep(this.llvm_type(inner), data, &[index], "flat_nested_index")
                            .unwrap()
                    };
                    let nested = this
                        .builder
                        .build_load(this.llvm_type(inner), slot, "flat_nested_value")
                        .unwrap();
                    this.emit_flattened_value(output, output_element, inner, nested, depth - 1)
                });
            }
        }
        if value_type != output_element {
            return Err(format!(
                "error: cannot flatten `{value_type}` into `{output_element}[]`"
            ));
        }
        self.push_array_value(output, output_element, value)
    }
}

/// Builds `(freeName): boolean => body`, mirroring
/// `type_checker::count::implicit_count_condition` exactly, the type
/// checker only ever synthesizes this transiently for its own check, so
/// codegen has to build the identical node again from the same source
/// expression rather than reading it back from the AST.
fn implicit_count_condition(free_name: &str, body: Expr) -> Expr {
    let param = Param {
        decorators: Vec::new(),
        pattern: ParamPattern::Name(free_name.to_string()),
        ty: Type::Infer,
        mutable: false,
        optional: false,
        default_value: None,
        rest: false,
        span: tyrus_core::span::Span::DUMMY,
    };
    Expr::synthetic(ExprKind::ArrowFn {
        is_async: false,
        type_params: Vec::new(),
        params: vec![param],
        ret_type: Type::Infer,
        throws: Vec::new(),
        body: vec![Stmt::synthetic(StmtKind::Return(Some(body)))],
    })
}

fn flatten_array_element(element: &Type, depth: usize) -> Type {
    if depth == 0 {
        return element.clone();
    }
    match element {
        Type::Array(inner) => flatten_array_element(inner, depth - 1),
        other => other.clone(),
    }
}
