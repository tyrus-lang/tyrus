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
        // borrowed view has no spare room to grow into.
        let fields: [BasicValueEnum<'ctx>; 3] =
            [slice.data.into(), slice.length.into(), slice.length.into()];
        for (index, field) in fields.into_iter().enumerate() {
            value = self
                .builder
                .build_insert_value(value, field, index as u32, name)
                .map_err(|error| error.to_string())?
                .into_struct_value();
        }
        let slot = self.builder.build_alloca(llvm_array_type, name).unwrap();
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
                .builder
                .build_alloca(llvm_array_type, "functional_array_receiver")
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

    fn emit_callback(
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
        let slot = self.builder.build_alloca(array_type, name).unwrap();
        self.builder
            .build_store(slot, array_type.const_zero())
            .unwrap();
        (slot, array_type)
    }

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
                &[pointer.into(), pointer.into()],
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
        let value_slot = self
            .builder
            .build_alloca(
                self.llvm_type(element_type),
                "functional_array_output_value",
            )
            .unwrap();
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

    fn emit_forward_loop<F>(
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
        let index_slot = self
            .builder
            .build_alloca(self.context.i64_type(), &format!("{label}_index"))
            .unwrap();
        self.builder
            .build_store(index_slot, self.context.i64_type().const_zero())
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
            .build_load(self.context.i64_type(), index_slot, "index")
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
                .build_int_add(
                    index,
                    self.context.i64_type().const_int(1, false),
                    "next_index",
                )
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
            this.push_array_value(output, output_element, mapped)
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
        let (callback, callback_params) = self.emit_callback(&args[0], &available, &Type::Bool)?;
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
        let available = [
            view.element_type.clone(),
            Type::Usize,
            view.array_type.clone(),
        ];
        let predicate = self
            .count_free_variable(&args[0])
            .map(|name| implicit_count_condition(&name, args[0].clone()))
            .unwrap_or_else(|| args[0].clone());
        let (callback, callback_params) =
            self.emit_callback(&predicate, &available, &Type::Bool)?;
        let (accepted, accepted_type) = self.empty_array_slot(&view.element_type, "partition_true");
        let (rejected, rejected_type) =
            self.empty_array_slot(&view.element_type, "partition_false");
        self.emit_forward_loop(view.length, "array.partition", |this, index| {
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
        self.release_synchronous_closure(callback, false)?;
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
        let (callback, callback_params) = self.emit_callback(&args[0], &available, &Type::Bool)?;
        let result = self
            .builder
            .build_alloca(self.context.bool_type(), "predicate_result")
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
    /// already extracted — zero allocation, zero loop, same value `.length`
    /// itself reads); one argument is either a plain value to compare every
    /// element against (`tyrus_array_count_equal`, the same comparison
    /// `.includes()`/`.indexOf()` already use, adapted to visit every
    /// element instead of stopping at the first) or — when it references
    /// exactly one name not already bound in scope — an implicit per-element
    /// condition, sugar for `count((implicitParam: T): boolean => condition)`.
    ///
    /// The type checker (`type_checker/count.rs`) already decided which
    /// shape this is and rejected anything invalid (more than one free
    /// name, a value of the wrong type); this only ever runs on an
    /// already-valid program, so it re-derives the same "is there a free
    /// name" answer independently rather than needing a channel from that
    /// earlier pass — the same pattern `expr_type_hint` already uses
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
                    .builder
                    .build_alloca(self.llvm_type(&view.element_type), "count_value")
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
                let counter = self.builder.build_alloca(i64_type, "count_result").unwrap();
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
        let (callback, callback_params) = self.emit_callback(&args[0], &available, &Type::Bool)?;
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let i64_type = self.context.i64_type();
        let result_type: BasicTypeEnum<'ctx> = if return_index {
            i64_type.into()
        } else {
            pointer.into()
        };
        let result = self
            .builder
            .build_alloca(result_type, "find_result")
            .unwrap();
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
        let index_slot = self.builder.build_alloca(i64_type, "find_index").unwrap();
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
            let malloc = self.declare_libc_fn("malloc", &[i64_type.into()], Some(pointer.into()));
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
    /// them) — that is the same general rule a plain function's owned return
    /// already relies on, not something specific to `reduce`. A first
    /// attempt here tried to prove freshness from the callback's AST shape
    /// instead (matching `acc.concat(w)`, rejecting a bare `acc`) and got it
    /// backwards: a bare `(acc, w) => acc` clones just as much as a `concat`
    /// call does, so restricting to a handful of provable shapes only
    /// under-counted which calls actually needed freeing — narrowed to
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
        // is currently owned cannot be tracked as a plain Rust `bool` — that
        // would bake a single yes/no decision into the loop body for every
        // pass through it. It has to be a runtime bit, read and rewritten on
        // each iteration, the same fix `mutable-string-reassignment-in-loop`
        // already needed for the identical reason.
        let owned_slot = self
            .builder
            .build_alloca(self.context.bool_type(), "reduce_accumulator_owned")
            .unwrap();
        let accumulator = self
            .builder
            .build_alloca(self.llvm_type(&accumulator_type), "reduce_accumulator")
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
            .builder
            .build_alloca(self.context.i64_type(), "reduce_index")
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
            // proved — never the same pointer as `current` — so freeing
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
            // unchanged) — exactly the "known only at runtime" shape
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
                .builder
                .build_alloca(view.llvm_array_type, "sorted_output")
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
        let malloc = self.declare_libc_fn(
            "malloc",
            &[self.context.i64_type().into()],
            Some(pointer.into()),
        );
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
        let width_slot = self
            .builder
            .build_alloca(i64_type, "stable_sort_width")
            .unwrap();
        let left_slot = self
            .builder
            .build_alloca(i64_type, "stable_sort_left")
            .unwrap();
        let left_cursor = self
            .builder
            .build_alloca(i64_type, "stable_sort_i")
            .unwrap();
        let right_cursor = self
            .builder
            .build_alloca(i64_type, "stable_sort_j")
            .unwrap();
        let output_cursor = self
            .builder
            .build_alloca(i64_type, "stable_sort_k")
            .unwrap();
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
                .builder
                .build_alloca(view.llvm_array_type, "sorted_output")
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
        let outer_index = self
            .builder
            .build_alloca(i64_type, "sort_outer_index")
            .unwrap();
        let inner_index = self
            .builder
            .build_alloca(i64_type, "sort_inner_index")
            .unwrap();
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
                )
            }
        };
        let fields = match transparent_codegen_type(&view.element_type) {
            Type::Named(name) => self.interfaces.get(name),
            Type::Object(fields) => Some(fields),
            _ => None,
        }
        .ok_or_else(|| {
            format!(
                "error: keyed array sorting requires object elements, found `{}`",
                view.element_type
            )
        })?;
        let field_index = fields
            .iter()
            .position(|field| field.name == *key)
            .ok_or_else(|| {
                format!(
                    "error: sort key `{key}` is not a field of `{}`",
                    view.element_type
                )
            })?;
        let field = &fields[field_index];
        let field_type = self.resolve_type(&field_storage_type(field));
        let descending = matches!(
            args.get(1).map(|argument| argument.kind()),
            Some(ExprKind::StrLit(value)) if value == "desc"
        );
        self.emit_sort(view, &[], copy, Some((field_index, field_type, descending)))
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
                let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
                let strcmp = self.declare_libc_fn(
                    "strcmp",
                    &[pointer.into(), pointer.into()],
                    Some(self.context.i32_type().into()),
                );
                let comparison = self
                    .builder
                    .build_call(strcmp, &[left.into(), right.into()], "sort_strcmp")
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                return Ok(comparison);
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
            // `mapped` is a fresh array built once per call by the callback —
            // unlike `.flat()`'s own recursive case, which flattens an
            // element already owned by the *receiver* array (freeing it here
            // would double-free that receiver's own later cleanup), this one
            // has no other owner. Every element was already copied out by
            // value above, so only the buffer — never reachable again after
            // this call returns — needs releasing, mirroring the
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
/// `type_checker::count::implicit_count_condition` exactly — the type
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
