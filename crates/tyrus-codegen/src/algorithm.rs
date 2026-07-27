//! Codegen helpers for `tyrus:algorithm` native type method calls.

use super::*;

impl<'ctx> Codegen<'ctx> {
    pub(super) fn emit_algorithm_method_call(
        &mut self,
        object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> Option<Result<BasicValueEnum<'ctx>, String>> {
        let obj_ty = self.expr_type_hint(object)?;
        let (ty_name, element_ty) = match &obj_ty {
            Type::BinaryHeap(element) => ("BinaryHeap".to_string(), Some(element.as_ref().clone())),
            Type::UnionFind(element) => ("UnionFind".to_string(), Some(element.as_ref().clone())),
            Type::Named(name) if name == "BinaryHeap" || name == "UnionFind" => {
                (name.clone(), None)
            }
            _ => return None,
        };

        if let Some(target) = tyrus_core::algorithm::algorithm_method_target(&ty_name, method) {
            let mut full_args = vec![object.clone()];
            full_args.extend(args.iter().cloned());
            return Some(self.emit_algorithm_runtime_call(target, &full_args, element_ty.as_ref()));
        }

        None
    }

    pub(super) fn emit_algorithm_runtime_call(
        &mut self,
        target: &str,
        args: &[Expr],
        element_type: Option<&Type>,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());

        let result = match target {
            // UnionFind.new(size) -> *mut TyrusUnionFind
            tyrus_core::algorithm::UNION_FIND_NEW_TARGET => {
                if args.len() != 1 {
                    return Err("error: `UnionFind` expects 1 argument".into());
                }
                // Runtime always receives usize; the type checker already validated T.
                let size = self.emit_expr_as(&args[0], &Type::Usize)?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_union_find_new",
                    &[self.usize_type().into()],
                    Some(pointer.into()),
                );
                self.builder
                    .build_call(fn_val, &[size.into()], "uf.new")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // UnionFind.find(x) -> T
            tyrus_core::algorithm::UNION_FIND_FIND_TARGET => {
                if args.len() != 2 {
                    return Err("error: `find` expects 1 argument".into());
                }
                let uf = self.emit_expr(&args[0])?;
                // Cast element to usize for the runtime call.
                let x = self.emit_expr_as(&args[1], &Type::Usize)?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_union_find_find",
                    &[pointer.into(), self.usize_type().into()],
                    Some(self.usize_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[uf.into(), x.into()], "uf.find")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // UnionFind.union(x, y) -> bool
            tyrus_core::algorithm::UNION_FIND_UNION_TARGET => {
                if args.len() != 3 {
                    return Err("error: `union` expects 2 arguments".into());
                }
                let uf = self.emit_expr(&args[0])?;
                let x = self.emit_expr_as(&args[1], &Type::Usize)?;
                let y = self.emit_expr_as(&args[2], &Type::Usize)?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_union_find_union",
                    &[
                        pointer.into(),
                        self.usize_type().into(),
                        self.usize_type().into(),
                    ],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[uf.into(), x.into(), y.into()], "uf.union")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // UnionFind.connected(x, y) -> bool
            tyrus_core::algorithm::UNION_FIND_CONNECTED_TARGET => {
                if args.len() != 3 {
                    return Err("error: `connected` expects 2 arguments".into());
                }
                let uf = self.emit_expr(&args[0])?;
                let x = self.emit_expr_as(&args[1], &Type::Usize)?;
                let y = self.emit_expr_as(&args[2], &Type::Usize)?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_union_find_connected",
                    &[
                        pointer.into(),
                        self.usize_type().into(),
                        self.usize_type().into(),
                    ],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[uf.into(), x.into(), y.into()], "uf.connected")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // UnionFind.setCount() -> T
            tyrus_core::algorithm::UNION_FIND_SET_COUNT_TARGET => {
                if args.len() != 1 {
                    return Err("error: `setCount` expects 0 arguments".into());
                }
                let uf = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_union_find_set_count",
                    &[pointer.into()],
                    Some(self.usize_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[uf.into()], "uf.set_count")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // BinaryHeap.new(element_size, compare) -> *mut TyrusBinaryHeap
            tyrus_core::algorithm::BINARY_HEAP_NEW_TARGET => {
                let elem_ty = element_type.ok_or_else(|| {
                    "error: `BinaryHeap` requires a type argument like `BinaryHeap<i32>()`"
                        .to_string()
                })?;
                let element_size = self.type_size(elem_ty)?;
                let saved_block = self.builder.get_insert_block();
                let compare_fn = self.emit_binary_heap_comparator(elem_ty)?;
                if let Some(block) = saved_block {
                    self.builder.position_at_end(block);
                }
                let fn_val = self.declare_libc_fn(
                    "tyrus_binary_heap_new",
                    &[self.context.i64_type().into(), pointer.into()],
                    Some(pointer.into()),
                );
                self.builder
                    .build_call(fn_val, &[element_size.into(), compare_fn.into()], "bh.new")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // BinaryHeap.push(item) -> void
            tyrus_core::algorithm::BINARY_HEAP_PUSH_TARGET => {
                if args.len() != 2 {
                    return Err("error: `push` expects 1 argument".into());
                }
                let heap = self.emit_expr(&args[0])?;
                let elem_ty = element_type
                    .ok_or_else(|| "error: cannot infer element type for `push`".to_string())?;
                let item = self.emit_expr_as(&args[1], elem_ty)?;
                let slot = self.emit_value_slot(item, elem_ty);
                let fn_val = self.declare_libc_fn(
                    "tyrus_binary_heap_push",
                    &[pointer.into(), pointer.into()],
                    None,
                );
                self.builder
                    .build_call(fn_val, &[heap.into(), slot.into()], "bh.push")
                    .map_err(|e| e.to_string())?;
                self.context.i32_type().const_int(0, false).into()
            }
            // BinaryHeap.pop() -> T?
            tyrus_core::algorithm::BINARY_HEAP_POP_TARGET => {
                if args.len() != 1 {
                    return Err("error: `pop` expects 0 arguments".into());
                }
                let heap = self.emit_expr(&args[0])?;
                let elem_ty = element_type
                    .ok_or_else(|| "error: cannot infer element type for `pop`".to_string())?;
                let llvm_elem_ty = self.llvm_type(elem_ty);
                let output = self
                    .builder
                    .build_alloca(llvm_elem_ty, "bh.pop.output")
                    .map_err(|e| e.to_string())?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_binary_heap_pop",
                    &[pointer.into(), pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                let ok = self
                    .builder
                    .build_call(fn_val, &[heap.into(), output.into()], "bh.pop")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                self.emit_binary_heap_optional(ok, output, elem_ty, "bh.pop")?
            }
            // BinaryHeap.peek() -> T?
            tyrus_core::algorithm::BINARY_HEAP_PEEK_TARGET => {
                if args.len() != 1 {
                    return Err("error: `peek` expects 0 arguments".into());
                }
                let heap = self.emit_expr(&args[0])?;
                let elem_ty = element_type
                    .ok_or_else(|| "error: cannot infer element type for `peek`".to_string())?;
                let llvm_elem_ty = self.llvm_type(elem_ty);
                let output = self
                    .builder
                    .build_alloca(llvm_elem_ty, "bh.peek.output")
                    .map_err(|e| e.to_string())?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_binary_heap_peek",
                    &[pointer.into(), pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                let ok = self
                    .builder
                    .build_call(fn_val, &[heap.into(), output.into()], "bh.peek")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                self.emit_binary_heap_optional(ok, output, elem_ty, "bh.peek")?
            }
            // BinaryHeap.len() -> usize
            tyrus_core::algorithm::BINARY_HEAP_LEN_TARGET => {
                if args.len() != 1 {
                    return Err("error: `len` expects 0 arguments".into());
                }
                let heap = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_binary_heap_len",
                    &[pointer.into()],
                    Some(self.usize_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[heap.into()], "bh.len")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // BinaryHeap.isEmpty() -> bool
            tyrus_core::algorithm::BINARY_HEAP_IS_EMPTY_TARGET => {
                if args.len() != 1 {
                    return Err("error: `isEmpty` expects 0 arguments".into());
                }
                let heap = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_binary_heap_is_empty",
                    &[pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[heap.into()], "bh.is_empty")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // BinaryHeap.clear() -> void
            tyrus_core::algorithm::BINARY_HEAP_CLEAR_TARGET => {
                if args.len() != 1 {
                    return Err("error: `clear` expects 0 arguments".into());
                }
                let heap = self.emit_expr(&args[0])?;
                let fn_val =
                    self.declare_libc_fn("tyrus_binary_heap_clear", &[pointer.into()], None);
                self.builder
                    .build_call(fn_val, &[heap.into()], "bh.clear")
                    .map_err(|e| e.to_string())?;
                self.context.i32_type().const_int(0, false).into()
            }
            _ => {
                return Err(format!(
                    "error: unknown algorithm runtime target `{target}`"
                ));
            }
        };

        Ok(result)
    }

    fn emit_binary_heap_optional(
        &mut self,
        present: inkwell::values::IntValue<'ctx>,
        output: inkwell::values::PointerValue<'ctx>,
        element_type: &Type,
        name: &str,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: heap optional outside function")?;
        let yes = self
            .context
            .append_basic_block(function, &format!("{name}.present"));
        let no = self
            .context
            .append_basic_block(function, &format!("{name}.absent"));
        let merge = self
            .context
            .append_basic_block(function, &format!("{name}.merge"));
        self.builder
            .build_conditional_branch(present, yes, no)
            .map_err(|e| e.to_string())?;
        self.builder.position_at_end(no);
        let null = self
            .context
            .ptr_type(inkwell::AddressSpace::default())
            .const_null();
        self.builder
            .build_unconditional_branch(merge)
            .map_err(|e| e.to_string())?;
        let no_end = self.builder.get_insert_block().unwrap();
        self.builder.position_at_end(yes);
        let value = self
            .builder
            .build_load(
                self.llvm_type(element_type),
                output,
                &format!("{name}.value"),
            )
            .map_err(|e| e.to_string())?;
        let boxed = self.emit_optional_box(value, element_type)?;
        self.builder
            .build_unconditional_branch(merge)
            .map_err(|e| e.to_string())?;
        let yes_end = self.builder.get_insert_block().unwrap();
        self.builder.position_at_end(merge);
        let phi = self
            .builder
            .build_phi(
                self.context.ptr_type(inkwell::AddressSpace::default()),
                &format!("{name}.optional"),
            )
            .map_err(|e| e.to_string())?;
        phi.add_incoming(&[(&null, no_end), (&boxed, yes_end)]);
        Ok(phi.as_basic_value())
    }

    /// Emits an `extern "C"` comparator function for a BinaryHeap element type.
    ///
    /// The function signature is `fn(*const u8, *const u8) -> i32`:
    /// - returns > 0 if a > b
    /// - returns < 0 if a < b
    /// - returns 0 if a == b
    fn emit_binary_heap_comparator(
        &mut self,
        element_type: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let i8_ptr = self.context.ptr_type(inkwell::AddressSpace::default());
        let i32_type = self.context.i32_type();

        let fn_name = format!("__tyrus_bh_cmp_{}", element_type);
        if let Some(existing) = self.module.get_function(&fn_name) {
            return Ok(existing.as_global_value().as_pointer_value().into());
        }

        let function_type = i32_type.fn_type(&[i8_ptr.into(), i8_ptr.into()], false);
        let function = self.module.add_function(&fn_name, function_type, None);

        let entry = self.context.append_basic_block(function, "entry");
        self.builder.position_at_end(entry);

        let a_ptr = function.get_nth_param(0).unwrap().into_pointer_value();
        let b_ptr = function.get_nth_param(1).unwrap().into_pointer_value();

        let llvm_ty = self.llvm_type(element_type);
        let typed_ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
        let a_typed = self
            .builder
            .build_pointer_cast(a_ptr, typed_ptr_ty, "a.typed")
            .map_err(|e| e.to_string())?;
        let b_typed = self
            .builder
            .build_pointer_cast(b_ptr, typed_ptr_ty, "b.typed")
            .map_err(|e| e.to_string())?;

        let a_val = self
            .builder
            .build_load(llvm_ty, a_typed, "a.val")
            .map_err(|e| e.to_string())?;
        let b_val = self
            .builder
            .build_load(llvm_ty, b_typed, "b.val")
            .map_err(|e| e.to_string())?;

        let one = i32_type.const_int(1, false);
        let neg_one = i32_type.const_int(u64::MAX, false); // -1 as signed i32
        let zero = i32_type.const_zero();

        let cmp_result = match element_type {
            Type::I8 | Type::I16 | Type::I32 | Type::I64 | Type::I128 | Type::Isize => {
                let a_int = a_val.into_int_value();
                let b_int = b_val.into_int_value();
                let gt = self
                    .builder
                    .build_int_compare(inkwell::IntPredicate::SGT, a_int, b_int, "gt")
                    .map_err(|e| e.to_string())?;
                let eq = self
                    .builder
                    .build_int_compare(inkwell::IntPredicate::EQ, a_int, b_int, "eq")
                    .map_err(|e| e.to_string())?;
                let select_gt = self
                    .builder
                    .build_select(gt, one, neg_one, "sel")
                    .map_err(|e| e.to_string())?
                    .into_int_value();
                self.builder
                    .build_select(eq, zero, select_gt, "cmp")
                    .map_err(|e| e.to_string())?
                    .into_int_value()
            }
            Type::U8 | Type::U16 | Type::U32 | Type::U64 | Type::U128 | Type::Usize => {
                let a_int = a_val.into_int_value();
                let b_int = b_val.into_int_value();
                let gt = self
                    .builder
                    .build_int_compare(inkwell::IntPredicate::UGT, a_int, b_int, "gt")
                    .map_err(|e| e.to_string())?;
                let eq = self
                    .builder
                    .build_int_compare(inkwell::IntPredicate::EQ, a_int, b_int, "eq")
                    .map_err(|e| e.to_string())?;
                let select_gt = self
                    .builder
                    .build_select(gt, one, neg_one, "sel")
                    .map_err(|e| e.to_string())?
                    .into_int_value();
                self.builder
                    .build_select(eq, zero, select_gt, "cmp")
                    .map_err(|e| e.to_string())?
                    .into_int_value()
            }
            Type::F32 | Type::F64 | Type::F128 => {
                let a_float = a_val.into_float_value();
                let b_float = b_val.into_float_value();
                let gt = self
                    .builder
                    .build_float_compare(inkwell::FloatPredicate::OGT, a_float, b_float, "gt")
                    .map_err(|e| e.to_string())?;
                let eq = self
                    .builder
                    .build_float_compare(inkwell::FloatPredicate::OEQ, a_float, b_float, "eq")
                    .map_err(|e| e.to_string())?;
                let select_gt = self
                    .builder
                    .build_select(gt, one, neg_one, "sel")
                    .map_err(|e| e.to_string())?
                    .into_int_value();
                self.builder
                    .build_select(eq, zero, select_gt, "cmp")
                    .map_err(|e| e.to_string())?
                    .into_int_value()
            }
            Type::Bool => {
                let a_int = self
                    .builder
                    .build_int_z_extend(a_val.into_int_value(), i32_type, "a.ext")
                    .map_err(|e| e.to_string())?;
                let b_int = self
                    .builder
                    .build_int_z_extend(b_val.into_int_value(), i32_type, "b.ext")
                    .map_err(|e| e.to_string())?;
                self.builder
                    .build_int_sub(a_int, b_int, "cmp")
                    .map_err(|e| e.to_string())?
            }
            _ => {
                return Err(format!(
                    "error: `BinaryHeap` does not support element type `{element_type}`"
                ));
            }
        };

        self.builder
            .build_return(Some(&cmp_result))
            .map_err(|e| e.to_string())?;

        Ok(function.as_global_value().as_pointer_value().into())
    }
}
