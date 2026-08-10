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
            Type::BinomialHeap(element) => {
                ("BinomialHeap".to_string(), Some(element.as_ref().clone()))
            }
            Type::UnionFind(element) => ("UnionFind".to_string(), Some(element.as_ref().clone())),
            Type::Counter(element) => ("Counter".to_string(), Some(element.as_ref().clone())),
            Type::Deque(element) => ("Deque".to_string(), Some(element.as_ref().clone())),
            Type::LinkedList(element) => ("LinkedList".to_string(), Some(element.as_ref().clone())),
            Type::DoubleLinkedList(element) => (
                "DoubleLinkedList".to_string(),
                Some(element.as_ref().clone()),
            ),
            Type::AvlTree(element) => ("AvlTree".to_string(), Some(element.as_ref().clone())),
            Type::RedBlackTree(element) => {
                ("RedBlackTree".to_string(), Some(element.as_ref().clone()))
            }
            Type::SplayTree(element) => ("SplayTree".to_string(), Some(element.as_ref().clone())),
            Type::Treap(element) => ("Treap".to_string(), Some(element.as_ref().clone())),
            Type::SortedSet(element) => ("SortedSet".to_string(), Some(element.as_ref().clone())),
            Type::SkipList(element) => ("SkipList".to_string(), Some(element.as_ref().clone())),
            Type::SortedMap(key, _) => ("SortedMap".to_string(), Some(key.as_ref().clone())),
            Type::FenwickTree => ("FenwickTree".to_string(), None),
            Type::SegmentTree => ("SegmentTree".to_string(), None),
            Type::SparseTable => ("SparseTable".to_string(), None),
            Type::SegmentTreeLazy => ("SegmentTreeLazy".to_string(), None),
            Type::BitSet => ("BitSet".to_string(), None),
            Type::Trie => ("Trie".to_string(), None),
            Type::BloomFilter => ("BloomFilter".to_string(), None),
            Type::SuffixTree => ("SuffixTree".to_string(), None),
            Type::Lca => ("Lca".to_string(), None),
            Type::Hld => ("Hld".to_string(), None),
            Type::Centroid => ("Centroid".to_string(), None),
            Type::Named(name)
                if name == "BinaryHeap"
                    || name == "BinomialHeap"
                    || name == "UnionFind"
                    || name == "Counter"
                    || name == "Deque"
                    || name == "LinkedList"
                    || name == "DoubleLinkedList"
                    || name == "AvlTree"
                    || name == "RedBlackTree"
                    || name == "SplayTree"
                    || name == "Treap"
                    || name == "SortedSet"
                    || name == "SkipList"
                    || name == "SortedMap"
                    || name == "FenwickTree"
                    || name == "SegmentTree"
                    || name == "SparseTable"
                    || name == "SegmentTreeLazy"
                    || name == "BitSet"
                    || name == "Trie"
                    || name == "BloomFilter"
                    || name == "SuffixTree"
                    || name == "Lca"
                    || name == "Hld"
                    || name == "Centroid" =>
            {
                (name.clone(), None)
            }
            _ => return None,
        };

        if let Some(target) = tyrus_core::algorithm::algorithm_method_target(&ty_name, method) {
            let mut full_args = vec![object.clone()];
            full_args.extend(args.iter().cloned());
            let map_value_ty = match &obj_ty {
                Type::SortedMap(_, value) => Some(value.as_ref()),
                _ => None,
            };
            let result = self.emit_algorithm_runtime_call(
                target,
                &full_args,
                element_ty.as_ref(),
                map_value_ty,
            );
            // Set operations build a fresh `BitSet`; the caller owns it. The
            // pending entry is what lets `VarDecl` transfer it to the binding
            // (freed at scope exit) or `discard_owned_native_result` release
            // it as a temporary when the result is never bound.
            if matches!(
                target,
                tyrus_core::algorithm::BIT_SET_UNION_TARGET
                    | tyrus_core::algorithm::BIT_SET_INTERSECTION_TARGET
                    | tyrus_core::algorithm::BIT_SET_DIFFERENCE_TARGET
                    | tyrus_core::algorithm::BIT_SET_COMPLEMENT_TARGET
            ) {
                if let Ok(value) = result {
                    self.record_owned_native_result(value, Type::BitSet);
                }
            }
            // `min`/`max` and `SortedMap.get` hand back a freshly `malloc`ed
            // `T?` box (null when absent). The box owns only its own allocation
            // — the payload is a borrowed copy of the stored element bytes — so
            // it is released with `Value`, never recursed into.
            let optional_ty = if matches!(
                target,
                tyrus_core::algorithm::SORTED_SET_MIN_TARGET
                    | tyrus_core::algorithm::SORTED_SET_MAX_TARGET
            ) {
                match &obj_ty {
                    Type::SortedSet(element) => Some(Type::Optional(Box::new((**element).clone()))),
                    _ => None,
                }
            } else if matches!(
                target,
                tyrus_core::algorithm::SKIP_LIST_MIN_TARGET
                    | tyrus_core::algorithm::SKIP_LIST_MAX_TARGET
            ) {
                match &obj_ty {
                    Type::SkipList(element) => Some(Type::Optional(Box::new((**element).clone()))),
                    _ => None,
                }
            } else if matches!(
                target,
                tyrus_core::algorithm::SORTED_MAP_MIN_TARGET
                    | tyrus_core::algorithm::SORTED_MAP_MAX_TARGET
            ) {
                match &obj_ty {
                    Type::SortedMap(key, _) => Some(Type::Optional(Box::new((**key).clone()))),
                    _ => None,
                }
            } else if matches!(target, tyrus_core::algorithm::SORTED_MAP_GET_TARGET) {
                match &obj_ty {
                    Type::SortedMap(_, value) => Some(Type::Optional(Box::new((**value).clone()))),
                    _ => None,
                }
            } else {
                None
            };
            if let Some(optional_ty) = optional_ty {
                if let Ok(value) = result {
                    self.record_owned_native_result_with(
                        value,
                        optional_ty,
                        crate::ReleasePlan::Value,
                    );
                }
            }
            return Some(result);
        }

        None
    }

    pub(super) fn emit_algorithm_runtime_call(
        &mut self,
        target: &str,
        args: &[Expr],
        element_type: Option<&Type>,
        value_type: Option<&Type>,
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
                let compare_fn = self.emit_ordered_comparator(elem_ty)?;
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
            // BinomialHeap.new(element_size, compare) -> *mut TyrusBinomialHeap
            tyrus_core::algorithm::BINOMIAL_HEAP_NEW_TARGET => {
                let elem_ty = element_type.ok_or_else(|| {
                    "error: `BinomialHeap` requires a type argument like `BinomialHeap<i32>()`"
                        .to_string()
                })?;
                let element_size = self.type_size(elem_ty)?;
                let saved_block = self.builder.get_insert_block();
                let compare_fn = self.emit_ordered_comparator(elem_ty)?;
                if let Some(block) = saved_block {
                    self.builder.position_at_end(block);
                }
                let fn_val = self.declare_libc_fn(
                    "tyrus_binomial_heap_new",
                    &[self.context.i64_type().into(), pointer.into()],
                    Some(pointer.into()),
                );
                self.builder
                    .build_call(
                        fn_val,
                        &[element_size.into(), compare_fn.into()],
                        "binh.new",
                    )
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // BinomialHeap.push(item) -> void
            tyrus_core::algorithm::BINOMIAL_HEAP_PUSH_TARGET => {
                if args.len() != 2 {
                    return Err("error: `push` expects 1 argument".into());
                }
                let heap = self.emit_expr(&args[0])?;
                let elem_ty = element_type
                    .ok_or_else(|| "error: cannot infer element type for `push`".to_string())?;
                let item = self.emit_expr_as(&args[1], elem_ty)?;
                let slot = self.emit_value_slot(item, elem_ty);
                let fn_val = self.declare_libc_fn(
                    "tyrus_binomial_heap_push",
                    &[pointer.into(), pointer.into()],
                    None,
                );
                self.builder
                    .build_call(fn_val, &[heap.into(), slot.into()], "binh.push")
                    .map_err(|e| e.to_string())?;
                self.context.i32_type().const_int(0, false).into()
            }
            // BinomialHeap.pop() -> T?
            tyrus_core::algorithm::BINOMIAL_HEAP_POP_TARGET => {
                if args.len() != 1 {
                    return Err("error: `pop` expects 0 arguments".into());
                }
                let heap = self.emit_expr(&args[0])?;
                let elem_ty = element_type
                    .ok_or_else(|| "error: cannot infer element type for `pop`".to_string())?;
                let llvm_elem_ty = self.llvm_type(elem_ty);
                let output = self
                    .builder
                    .build_alloca(llvm_elem_ty, "binh.pop.output")
                    .map_err(|e| e.to_string())?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_binomial_heap_pop",
                    &[pointer.into(), pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                let ok = self
                    .builder
                    .build_call(fn_val, &[heap.into(), output.into()], "binh.pop")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                self.emit_binary_heap_optional(ok, output, elem_ty, "binh.pop")?
            }
            // BinomialHeap.peek() -> T?
            tyrus_core::algorithm::BINOMIAL_HEAP_PEEK_TARGET => {
                if args.len() != 1 {
                    return Err("error: `peek` expects 0 arguments".into());
                }
                let heap = self.emit_expr(&args[0])?;
                let elem_ty = element_type
                    .ok_or_else(|| "error: cannot infer element type for `peek`".to_string())?;
                let llvm_elem_ty = self.llvm_type(elem_ty);
                let output = self
                    .builder
                    .build_alloca(llvm_elem_ty, "binh.peek.output")
                    .map_err(|e| e.to_string())?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_binomial_heap_peek",
                    &[pointer.into(), pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                let ok = self
                    .builder
                    .build_call(fn_val, &[heap.into(), output.into()], "binh.peek")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                self.emit_binary_heap_optional(ok, output, elem_ty, "binh.peek")?
            }
            // BinomialHeap.len() -> usize
            tyrus_core::algorithm::BINOMIAL_HEAP_LEN_TARGET => {
                if args.len() != 1 {
                    return Err("error: `len` expects 0 arguments".into());
                }
                let heap = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_binomial_heap_len",
                    &[pointer.into()],
                    Some(self.usize_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[heap.into()], "binh.len")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // BinomialHeap.isEmpty() -> bool
            tyrus_core::algorithm::BINOMIAL_HEAP_IS_EMPTY_TARGET => {
                if args.len() != 1 {
                    return Err("error: `isEmpty` expects 0 arguments".into());
                }
                let heap = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_binomial_heap_is_empty",
                    &[pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[heap.into()], "binh.is_empty")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // BinomialHeap.clear() -> void
            tyrus_core::algorithm::BINOMIAL_HEAP_CLEAR_TARGET => {
                if args.len() != 1 {
                    return Err("error: `clear` expects 0 arguments".into());
                }
                let heap = self.emit_expr(&args[0])?;
                let fn_val =
                    self.declare_libc_fn("tyrus_binomial_heap_clear", &[pointer.into()], None);
                self.builder
                    .build_call(fn_val, &[heap.into()], "binh.clear")
                    .map_err(|e| e.to_string())?;
                self.context.i32_type().const_int(0, false).into()
            }
            // Counter.new() -> *mut TyrusCounter
            tyrus_core::algorithm::COUNTER_NEW_TARGET => {
                let elem_ty = element_type.ok_or_else(|| {
                    "error: `Counter` requires a type argument like `Counter<string>()`".to_string()
                })?;
                let element_size = self.type_size(elem_ty)?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_counter_new",
                    &[self.usize_type().into()],
                    Some(pointer.into()),
                );
                self.builder
                    .build_call(fn_val, &[element_size.into()], "counter.new")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // Counter.add(item, count) -> void
            tyrus_core::algorithm::COUNTER_ADD_TARGET => {
                if args.len() < 2 || args.len() > 3 {
                    return Err("error: `add` expects 1 or 2 arguments".into());
                }
                let counter = self.emit_expr(&args[0])?;
                let elem_ty = element_type
                    .ok_or_else(|| "error: cannot infer element type for `add`".to_string())?;
                let item = self.emit_expr_as(&args[1], elem_ty)?;
                let slot = self.emit_value_slot(item, elem_ty);
                let count = if args.len() > 2 {
                    self.emit_expr_as(&args[2], &Type::I32)?
                } else {
                    self.context.i32_type().const_int(1, true).into()
                };
                let fn_val = self.declare_libc_fn(
                    "tyrus_counter_add",
                    &[
                        pointer.into(),
                        pointer.into(),
                        self.context.i32_type().into(),
                    ],
                    None,
                );
                self.builder
                    .build_call(
                        fn_val,
                        &[counter.into(), slot.into(), count.into()],
                        "counter.add",
                    )
                    .map_err(|e| e.to_string())?;
                self.context.i32_type().const_int(0, false).into()
            }
            // Counter.remove(item, count) -> void
            tyrus_core::algorithm::COUNTER_REMOVE_TARGET => {
                if args.len() < 2 || args.len() > 3 {
                    return Err("error: `remove` expects 1 or 2 arguments".into());
                }
                let counter = self.emit_expr(&args[0])?;
                let elem_ty = element_type
                    .ok_or_else(|| "error: cannot infer element type for `remove`".to_string())?;
                let item = self.emit_expr_as(&args[1], elem_ty)?;
                let slot = self.emit_value_slot(item, elem_ty);
                let count = if args.len() > 2 {
                    self.emit_expr_as(&args[2], &Type::I32)?
                } else {
                    self.context.i32_type().const_int(1, true).into()
                };
                let fn_val = self.declare_libc_fn(
                    "tyrus_counter_remove",
                    &[
                        pointer.into(),
                        pointer.into(),
                        self.context.i32_type().into(),
                    ],
                    None,
                );
                self.builder
                    .build_call(
                        fn_val,
                        &[counter.into(), slot.into(), count.into()],
                        "counter.remove",
                    )
                    .map_err(|e| e.to_string())?;
                self.context.i32_type().const_int(0, false).into()
            }
            // Counter.count(item) -> i32
            tyrus_core::algorithm::COUNTER_COUNT_TARGET => {
                if args.len() != 2 {
                    return Err("error: `count` expects 1 argument".into());
                }
                let counter = self.emit_expr(&args[0])?;
                let elem_ty = element_type
                    .ok_or_else(|| "error: cannot infer element type for `count`".to_string())?;
                let item = self.emit_expr_as(&args[1], elem_ty)?;
                let slot = self.emit_value_slot(item, elem_ty);
                let fn_val = self.declare_libc_fn(
                    "tyrus_counter_count",
                    &[pointer.into(), pointer.into()],
                    Some(self.context.i32_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[counter.into(), slot.into()], "counter.count")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // Counter.mostCommon(k) -> Array<[T, i32]>
            tyrus_core::algorithm::COUNTER_MOST_COMMON_TARGET => {
                if args.len() != 2 {
                    return Err("error: `mostCommon` expects 1 argument".into());
                }
                let counter = self.emit_expr(&args[0])?;
                let k = self.emit_expr_as(&args[1], &Type::Usize)?;
                let elem_ty = element_type.ok_or_else(|| {
                    "error: cannot infer element type for `mostCommon`".to_string()
                })?;
                let (element_size, element_align) = self.type_layout(elem_ty);
                let count_align = std::mem::align_of::<i32>();
                let count_offset = (element_size + count_align - 1) & !(count_align - 1);
                let pair_align = element_align.max(count_align);
                let pair_stride = (count_offset + std::mem::size_of::<i32>() + pair_align - 1)
                    & !(pair_align - 1);
                let array_type = self.llvm_type(&Type::Array(Box::new(Type::Tuple(vec![
                    elem_ty.clone(),
                    Type::I32,
                ]))));
                let output = self
                    .builder
                    .build_alloca(array_type, "counter.most_common.output")
                    .map_err(|e| e.to_string())?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_counter_most_common",
                    &[
                        pointer.into(),
                        self.usize_type().into(),
                        self.usize_type().into(),
                        self.usize_type().into(),
                        pointer.into(),
                    ],
                    None,
                );
                let pair_stride = self.usize_type().const_int(pair_stride as u64, false);
                let count_offset = self.usize_type().const_int(count_offset as u64, false);
                self.builder
                    .build_call(
                        fn_val,
                        &[
                            counter.into(),
                            k.into(),
                            pair_stride.into(),
                            count_offset.into(),
                            output.into(),
                        ],
                        "counter.most_common",
                    )
                    .map_err(|e| e.to_string())?;
                self.builder
                    .build_load(array_type, output, "counter.most_common.result")
                    .map_err(|e| e.to_string())?
            }
            // Counter.total() -> i32
            tyrus_core::algorithm::COUNTER_TOTAL_TARGET => {
                if args.len() != 1 {
                    return Err("error: `total` expects 0 arguments".into());
                }
                let counter = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_counter_total",
                    &[pointer.into()],
                    Some(self.context.i32_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[counter.into()], "counter.total")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // Counter.unique() -> usize
            tyrus_core::algorithm::COUNTER_UNIQUE_TARGET => {
                if args.len() != 1 {
                    return Err("error: `unique` expects 0 arguments".into());
                }
                let counter = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_counter_unique",
                    &[pointer.into()],
                    Some(self.usize_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[counter.into()], "counter.unique")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // Counter.isEmpty() -> bool
            tyrus_core::algorithm::COUNTER_IS_EMPTY_TARGET => {
                if args.len() != 1 {
                    return Err("error: `isEmpty` expects 0 arguments".into());
                }
                let counter = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_counter_is_empty",
                    &[pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[counter.into()], "counter.is_empty")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // Counter.clear() -> void
            tyrus_core::algorithm::COUNTER_CLEAR_TARGET => {
                if args.len() != 1 {
                    return Err("error: `clear` expects 0 arguments".into());
                }
                let counter = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn("tyrus_counter_clear", &[pointer.into()], None);
                self.builder
                    .build_call(fn_val, &[counter.into()], "counter.clear")
                    .map_err(|e| e.to_string())?;
                self.context.i32_type().const_int(0, false).into()
            }
            tyrus_core::algorithm::DEQUE_NEW_TARGET => {
                let elem_ty = element_type.ok_or_else(|| {
                    "error: `Deque` requires a type argument like `Deque<string>()`".to_string()
                })?;
                let element_size = self.type_size(elem_ty)?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_deque_new",
                    &[self.usize_type().into()],
                    Some(pointer.into()),
                );
                self.builder
                    .build_call(fn_val, &[element_size.into()], "deque.new")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: deque_new did not return a value")?
            }
            tyrus_core::algorithm::DEQUE_PUSH_FRONT_TARGET => {
                if args.len() != 2 {
                    return Err("error: `pushFront` expects 1 argument".into());
                }
                let deque = self.emit_expr(&args[0])?;
                let elem_ty = element_type.ok_or_else(|| {
                    "error: cannot infer element type for `pushFront`".to_string()
                })?;
                let item = self.emit_expr_as(&args[1], elem_ty)?;
                let slot = self.emit_value_slot(item, elem_ty);
                let fn_val = self.declare_libc_fn(
                    "tyrus_deque_push_front",
                    &[pointer.into(), pointer.into()],
                    None,
                );
                self.builder
                    .build_call(fn_val, &[deque.into(), slot.into()], "deque.push_front")
                    .map_err(|e| e.to_string())?;
                self.context.i32_type().const_int(0, false).into()
            }
            tyrus_core::algorithm::DEQUE_PUSH_BACK_TARGET => {
                if args.len() != 2 {
                    return Err("error: `pushBack` expects 1 argument".into());
                }
                let deque = self.emit_expr(&args[0])?;
                let elem_ty = element_type
                    .ok_or_else(|| "error: cannot infer element type for `pushBack`".to_string())?;
                let item = self.emit_expr_as(&args[1], elem_ty)?;
                let slot = self.emit_value_slot(item, elem_ty);
                let fn_val = self.declare_libc_fn(
                    "tyrus_deque_push_back",
                    &[pointer.into(), pointer.into()],
                    None,
                );
                self.builder
                    .build_call(fn_val, &[deque.into(), slot.into()], "deque.push_back")
                    .map_err(|e| e.to_string())?;
                self.context.i32_type().const_int(0, false).into()
            }
            tyrus_core::algorithm::DEQUE_POP_FRONT_TARGET => {
                if args.len() != 1 {
                    return Err("error: `popFront` expects 0 arguments".into());
                }
                let elem_ty = element_type
                    .ok_or_else(|| "error: cannot infer element type for `popFront`".to_string())?;
                let deque = self.emit_expr(&args[0])?;
                let llvm_elem_ty = self.llvm_type(elem_ty);
                let output = self
                    .builder
                    .build_alloca(llvm_elem_ty, "deque.pop_front.output")
                    .map_err(|e| e.to_string())?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_deque_pop_front",
                    &[pointer.into(), pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                let ok = self
                    .builder
                    .build_call(fn_val, &[deque.into(), output.into()], "deque.pop_front")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: deque_pop_front did not return a value")?
                    .into_int_value();
                self.emit_binary_heap_optional(ok, output, elem_ty, "deque.pop_front")?
            }
            tyrus_core::algorithm::DEQUE_POP_BACK_TARGET => {
                if args.len() != 1 {
                    return Err("error: `popBack` expects 0 arguments".into());
                }
                let elem_ty = element_type
                    .ok_or_else(|| "error: cannot infer element type for `popBack`".to_string())?;
                let deque = self.emit_expr(&args[0])?;
                let llvm_elem_ty = self.llvm_type(elem_ty);
                let output = self
                    .builder
                    .build_alloca(llvm_elem_ty, "deque.pop_back.output")
                    .map_err(|e| e.to_string())?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_deque_pop_back",
                    &[pointer.into(), pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                let ok = self
                    .builder
                    .build_call(fn_val, &[deque.into(), output.into()], "deque.pop_back")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: deque_pop_back did not return a value")?
                    .into_int_value();
                self.emit_binary_heap_optional(ok, output, elem_ty, "deque.pop_back")?
            }
            tyrus_core::algorithm::DEQUE_PEEK_FRONT_TARGET => {
                if args.len() != 1 {
                    return Err("error: `peekFront` expects 0 arguments".into());
                }
                let elem_ty = element_type.ok_or_else(|| {
                    "error: cannot infer element type for `peekFront`".to_string()
                })?;
                let deque = self.emit_expr(&args[0])?;
                let llvm_elem_ty = self.llvm_type(elem_ty);
                let output = self
                    .builder
                    .build_alloca(llvm_elem_ty, "deque.peek_front.output")
                    .map_err(|e| e.to_string())?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_deque_peek_front",
                    &[pointer.into(), pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                let ok = self
                    .builder
                    .build_call(fn_val, &[deque.into(), output.into()], "deque.peek_front")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: deque_peek_front did not return a value")?
                    .into_int_value();
                self.emit_binary_heap_optional(ok, output, elem_ty, "deque.peek_front")?
            }
            tyrus_core::algorithm::DEQUE_PEEK_BACK_TARGET => {
                if args.len() != 1 {
                    return Err("error: `peekBack` expects 0 arguments".into());
                }
                let elem_ty = element_type
                    .ok_or_else(|| "error: cannot infer element type for `peekBack`".to_string())?;
                let deque = self.emit_expr(&args[0])?;
                let llvm_elem_ty = self.llvm_type(elem_ty);
                let output = self
                    .builder
                    .build_alloca(llvm_elem_ty, "deque.peek_back.output")
                    .map_err(|e| e.to_string())?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_deque_peek_back",
                    &[pointer.into(), pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                let ok = self
                    .builder
                    .build_call(fn_val, &[deque.into(), output.into()], "deque.peek_back")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: deque_peek_back did not return a value")?
                    .into_int_value();
                self.emit_binary_heap_optional(ok, output, elem_ty, "deque.peek_back")?
            }
            tyrus_core::algorithm::DEQUE_LEN_TARGET => {
                if args.len() != 1 {
                    return Err("error: `len` expects 0 arguments".into());
                }
                let deque = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_deque_len",
                    &[pointer.into()],
                    Some(self.context.i64_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[deque.into()], "deque.len")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: deque_len did not return a value")?
            }
            tyrus_core::algorithm::DEQUE_IS_EMPTY_TARGET => {
                if args.len() != 1 {
                    return Err("error: `isEmpty` expects 0 arguments".into());
                }
                let deque = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_deque_is_empty",
                    &[pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[deque.into()], "deque.is_empty")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: deque_is_empty did not return a value")?
            }
            tyrus_core::algorithm::DEQUE_CLEAR_TARGET => {
                if args.len() != 1 {
                    return Err("error: `clear` expects 0 arguments".into());
                }
                let deque = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn("tyrus_deque_clear", &[pointer.into()], None);
                self.builder
                    .build_call(fn_val, &[deque.into()], "deque.clear")
                    .map_err(|e| e.to_string())?;
                self.context.i32_type().const_int(0, false).into()
            }
            // FenwickTree.new(n) -> *mut TyrusFenwickTree
            tyrus_core::algorithm::FENWICK_TREE_NEW_TARGET => {
                if args.len() != 1 {
                    return Err("error: `FenwickTree` expects 1 argument".into());
                }
                let size = self.emit_expr_as(&args[0], &Type::Usize)?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_fenwick_tree_new",
                    &[self.usize_type().into()],
                    Some(pointer.into()),
                );
                self.builder
                    .build_call(fn_val, &[size.into()], "ft.new")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: fenwick_tree_new did not return a value")?
            }
            // FenwickTree.add(index, delta) -> void
            tyrus_core::algorithm::FENWICK_TREE_ADD_TARGET => {
                if args.len() != 3 {
                    return Err("error: `add` expects 2 arguments".into());
                }
                let ft = self.emit_expr(&args[0])?;
                let index = self.emit_expr_as(&args[1], &Type::Usize)?;
                let delta = self.emit_expr_as(&args[2], &Type::I32)?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_fenwick_tree_add",
                    &[
                        pointer.into(),
                        self.usize_type().into(),
                        self.context.i32_type().into(),
                    ],
                    None,
                );
                self.builder
                    .build_call(fn_val, &[ft.into(), index.into(), delta.into()], "ft.add")
                    .map_err(|e| e.to_string())?;
                self.context.i32_type().const_int(0, false).into()
            }
            // FenwickTree.sum(index) -> i32
            tyrus_core::algorithm::FENWICK_TREE_SUM_TARGET => {
                if args.len() != 2 {
                    return Err("error: `sum` expects 1 argument".into());
                }
                let ft = self.emit_expr(&args[0])?;
                let index = self.emit_expr_as(&args[1], &Type::Usize)?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_fenwick_tree_sum",
                    &[pointer.into(), self.usize_type().into()],
                    Some(self.context.i32_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[ft.into(), index.into()], "ft.sum")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: fenwick_tree_sum did not return a value")?
            }
            // FenwickTree.len() -> usize
            tyrus_core::algorithm::FENWICK_TREE_LEN_TARGET => {
                if args.len() != 1 {
                    return Err("error: `len` expects 0 arguments".into());
                }
                let ft = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_fenwick_tree_len",
                    &[pointer.into()],
                    Some(self.usize_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[ft.into()], "ft.len")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: fenwick_tree_len did not return a value")?
            }
            // FenwickTree.isEmpty() -> bool
            tyrus_core::algorithm::FENWICK_TREE_IS_EMPTY_TARGET => {
                if args.len() != 1 {
                    return Err("error: `isEmpty` expects 0 arguments".into());
                }
                let ft = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_fenwick_tree_is_empty",
                    &[pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[ft.into()], "ft.is_empty")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: fenwick_tree_is_empty did not return a value")?
            }
            // SegmentTree.update(index, value) -> void
            tyrus_core::algorithm::SEGMENT_TREE_UPDATE_TARGET => {
                if args.len() != 3 {
                    return Err("error: `update` expects 2 arguments".into());
                }
                let st = self.emit_expr(&args[0])?;
                let index = self.emit_expr_as(&args[1], &Type::Usize)?;
                let value = self.emit_expr_as(&args[2], &Type::I32)?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_segment_tree_update",
                    &[
                        pointer.into(),
                        self.usize_type().into(),
                        self.context.i32_type().into(),
                    ],
                    None,
                );
                self.builder
                    .build_call(
                        fn_val,
                        &[st.into(), index.into(), value.into()],
                        "st.update",
                    )
                    .map_err(|e| e.to_string())?;
                self.context.i32_type().const_int(0, false).into()
            }
            // SegmentTree.query(from, to) -> i32
            tyrus_core::algorithm::SEGMENT_TREE_QUERY_TARGET => {
                if args.len() != 3 {
                    return Err("error: `query` expects 2 arguments".into());
                }
                let st = self.emit_expr(&args[0])?;
                let from = self.emit_expr_as(&args[1], &Type::Usize)?;
                let to = self.emit_expr_as(&args[2], &Type::Usize)?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_segment_tree_query",
                    &[
                        pointer.into(),
                        self.usize_type().into(),
                        self.usize_type().into(),
                    ],
                    Some(self.context.i32_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[st.into(), from.into(), to.into()], "st.query")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: segment_tree_query did not return a value")?
            }
            // SegmentTree.len() -> usize
            tyrus_core::algorithm::SEGMENT_TREE_LEN_TARGET => {
                if args.len() != 1 {
                    return Err("error: `len` expects 0 arguments".into());
                }
                let st = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_segment_tree_len",
                    &[pointer.into()],
                    Some(self.usize_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[st.into()], "st.len")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: segment_tree_len did not return a value")?
            }
            // SegmentTree.isEmpty() -> bool
            tyrus_core::algorithm::SEGMENT_TREE_IS_EMPTY_TARGET => {
                if args.len() != 1 {
                    return Err("error: `isEmpty` expects 0 arguments".into());
                }
                let st = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_segment_tree_is_empty",
                    &[pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[st.into()], "st.is_empty")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: segment_tree_is_empty did not return a value")?
            }
            // SparseTable.query(from, to) -> i32
            tyrus_core::algorithm::SPARSE_TABLE_QUERY_TARGET => {
                if args.len() != 3 {
                    return Err("error: `query` expects 2 arguments".into());
                }
                let st = self.emit_expr(&args[0])?;
                let from = self.emit_expr_as(&args[1], &Type::Usize)?;
                let to = self.emit_expr_as(&args[2], &Type::Usize)?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_sparse_table_query",
                    &[
                        pointer.into(),
                        self.usize_type().into(),
                        self.usize_type().into(),
                    ],
                    Some(self.context.i32_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[st.into(), from.into(), to.into()], "st.query")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: sparse_table_query did not return a value")?
            }
            // SparseTable.len() -> usize
            tyrus_core::algorithm::SPARSE_TABLE_LEN_TARGET => {
                if args.len() != 1 {
                    return Err("error: `len` expects 0 arguments".into());
                }
                let st = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_sparse_table_len",
                    &[pointer.into()],
                    Some(self.usize_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[st.into()], "st.len")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: sparse_table_len did not return a value")?
            }
            // SparseTable.isEmpty() -> bool
            tyrus_core::algorithm::SPARSE_TABLE_IS_EMPTY_TARGET => {
                if args.len() != 1 {
                    return Err("error: `isEmpty` expects 0 arguments".into());
                }
                let st = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_sparse_table_is_empty",
                    &[pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[st.into()], "st.is_empty")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: sparse_table_is_empty did not return a value")?
            }
            // Ordered tree construction: AvlTree, RedBlackTree, SplayTree, Treap.
            // The element type is erased at the C ABI boundary; the runtime gets
            // the element size and an ordering comparator function.
            tyrus_core::algorithm::AVL_TREE_NEW_TARGET
            | tyrus_core::algorithm::RED_BLACK_TREE_NEW_TARGET
            | tyrus_core::algorithm::SPLAY_TREE_NEW_TARGET
            | tyrus_core::algorithm::TREAP_NEW_TARGET => {
                let elem_ty = element_type.ok_or_else(|| {
                    "error: ordered tree requires a type argument like `AvlTree<i32>()`".to_string()
                })?;
                let element_size = self.type_size(elem_ty)?;
                let saved_block = self.builder.get_insert_block();
                let compare_fn = self.emit_ordered_comparator(elem_ty)?;
                if let Some(block) = saved_block {
                    self.builder.position_at_end(block);
                }
                let (runtime_name, label) = match target {
                    tyrus_core::algorithm::AVL_TREE_NEW_TARGET => ("tyrus_avl_tree_new", "avl.new"),
                    tyrus_core::algorithm::RED_BLACK_TREE_NEW_TARGET => {
                        ("tyrus_red_black_tree_new", "rbtree.new")
                    }
                    tyrus_core::algorithm::SPLAY_TREE_NEW_TARGET => {
                        ("tyrus_splay_tree_new", "splay.new")
                    }
                    _ => ("tyrus_treap_new", "treap.new"),
                };
                let fn_val = self.declare_libc_fn(
                    runtime_name,
                    &[self.context.i64_type().into(), pointer.into()],
                    Some(pointer.into()),
                );
                self.builder
                    .build_call(fn_val, &[element_size.into(), compare_fn.into()], label)
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // SortedSet.new(element_size, compare) -> *mut TyrusSortedSet
            tyrus_core::algorithm::SORTED_SET_NEW_TARGET => {
                let elem_ty = element_type.ok_or_else(|| {
                    "error: `SortedSet` requires a type argument like `SortedSet<i32>()`"
                        .to_string()
                })?;
                let element_size = self.type_size(elem_ty)?;
                let saved_block = self.builder.get_insert_block();
                let compare_fn = self.emit_ordered_comparator(elem_ty)?;
                if let Some(block) = saved_block {
                    self.builder.position_at_end(block);
                }
                let fn_val = self.declare_libc_fn(
                    "tyrus_sorted_set_new",
                    &[self.context.i64_type().into(), pointer.into()],
                    Some(pointer.into()),
                );
                self.builder
                    .build_call(
                        fn_val,
                        &[element_size.into(), compare_fn.into()],
                        "sset.new",
                    )
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // SkipList.new(element_size, compare) -> *mut TyrusSkipList
            tyrus_core::algorithm::SKIP_LIST_NEW_TARGET => {
                let elem_ty = element_type.ok_or_else(|| {
                    "error: `SkipList` requires a type argument like `SkipList<i32>()`".to_string()
                })?;
                let element_size = self.type_size(elem_ty)?;
                let saved_block = self.builder.get_insert_block();
                let compare_fn = self.emit_ordered_comparator(elem_ty)?;
                if let Some(block) = saved_block {
                    self.builder.position_at_end(block);
                }
                let fn_val = self.declare_libc_fn(
                    "tyrus_skip_list_new",
                    &[self.context.i64_type().into(), pointer.into()],
                    Some(pointer.into()),
                );
                self.builder
                    .build_call(
                        fn_val,
                        &[element_size.into(), compare_fn.into()],
                        "skip_list.new",
                    )
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // SortedMap.new(key_size, value_size, compare) -> *mut TyrusSortedMap
            tyrus_core::algorithm::SORTED_MAP_NEW_TARGET => {
                let key_ty = element_type.ok_or_else(|| {
                    "error: `SortedMap` requires type arguments like `SortedMap<i32, string>()`"
                        .to_string()
                })?;
                let key_size = self.type_size(key_ty)?;
                let value_ty = value_type
                    .ok_or_else(|| "error: cannot infer value type for `SortedMap`".to_string())?;
                let value_size = self.type_size(value_ty)?;
                let saved_block = self.builder.get_insert_block();
                let compare_fn = self.emit_ordered_comparator(key_ty)?;
                if let Some(block) = saved_block {
                    self.builder.position_at_end(block);
                }
                let fn_val = self.declare_libc_fn(
                    "tyrus_sorted_map_new",
                    &[
                        self.context.i64_type().into(),
                        self.context.i64_type().into(),
                        pointer.into(),
                    ],
                    Some(pointer.into()),
                );
                self.builder
                    .build_call(
                        fn_val,
                        &[key_size.into(), value_size.into(), compare_fn.into()],
                        "smap.new",
                    )
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // Ordered tree insert(key) -> void
            tyrus_core::algorithm::AVL_TREE_INSERT_TARGET
            | tyrus_core::algorithm::RED_BLACK_TREE_INSERT_TARGET
            | tyrus_core::algorithm::SPLAY_TREE_INSERT_TARGET
            | tyrus_core::algorithm::TREAP_INSERT_TARGET => {
                if args.len() != 2 {
                    return Err("error: `insert` expects 1 argument".into());
                }
                let tree = self.emit_expr(&args[0])?;
                let elem_ty = element_type
                    .ok_or_else(|| "error: cannot infer element type for `insert`".to_string())?;
                let item = self.emit_expr_as(&args[1], elem_ty)?;
                let slot = self.emit_value_slot(item, elem_ty);
                let (runtime_name, label) = match target {
                    tyrus_core::algorithm::AVL_TREE_INSERT_TARGET => {
                        ("tyrus_avl_tree_insert", "avl.insert")
                    }
                    tyrus_core::algorithm::RED_BLACK_TREE_INSERT_TARGET => {
                        ("tyrus_red_black_tree_insert", "rbtree.insert")
                    }
                    tyrus_core::algorithm::SPLAY_TREE_INSERT_TARGET => {
                        ("tyrus_splay_tree_insert", "splay.insert")
                    }
                    _ => ("tyrus_treap_insert", "treap.insert"),
                };
                let fn_val =
                    self.declare_libc_fn(runtime_name, &[pointer.into(), pointer.into()], None);
                self.builder
                    .build_call(fn_val, &[tree.into(), slot.into()], label)
                    .map_err(|e| e.to_string())?;
                self.context.i32_type().const_int(0, false).into()
            }
            // Ordered tree contains(key) -> bool
            tyrus_core::algorithm::AVL_TREE_CONTAINS_TARGET
            | tyrus_core::algorithm::RED_BLACK_TREE_CONTAINS_TARGET
            | tyrus_core::algorithm::SPLAY_TREE_CONTAINS_TARGET
            | tyrus_core::algorithm::TREAP_CONTAINS_TARGET => {
                if args.len() != 2 {
                    return Err("error: `contains` expects 1 argument".into());
                }
                let tree = self.emit_expr(&args[0])?;
                let elem_ty = element_type
                    .ok_or_else(|| "error: cannot infer element type for `contains`".to_string())?;
                let item = self.emit_expr_as(&args[1], elem_ty)?;
                let slot = self.emit_value_slot(item, elem_ty);
                let (runtime_name, label) = match target {
                    tyrus_core::algorithm::AVL_TREE_CONTAINS_TARGET => {
                        ("tyrus_avl_tree_contains", "avl.contains")
                    }
                    tyrus_core::algorithm::RED_BLACK_TREE_CONTAINS_TARGET => {
                        ("tyrus_red_black_tree_contains", "rbtree.contains")
                    }
                    tyrus_core::algorithm::SPLAY_TREE_CONTAINS_TARGET => {
                        ("tyrus_splay_tree_contains", "splay.contains")
                    }
                    _ => ("tyrus_treap_contains", "treap.contains"),
                };
                let fn_val = self.declare_libc_fn(
                    runtime_name,
                    &[pointer.into(), pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[tree.into(), slot.into()], label)
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // Ordered tree len() -> usize
            tyrus_core::algorithm::AVL_TREE_LEN_TARGET
            | tyrus_core::algorithm::RED_BLACK_TREE_LEN_TARGET
            | tyrus_core::algorithm::SPLAY_TREE_LEN_TARGET
            | tyrus_core::algorithm::TREAP_LEN_TARGET => {
                if args.len() != 1 {
                    return Err("error: `len` expects 0 arguments".into());
                }
                let tree = self.emit_expr(&args[0])?;
                let (runtime_name, label) = match target {
                    tyrus_core::algorithm::AVL_TREE_LEN_TARGET => ("tyrus_avl_tree_len", "avl.len"),
                    tyrus_core::algorithm::RED_BLACK_TREE_LEN_TARGET => {
                        ("tyrus_red_black_tree_len", "rbtree.len")
                    }
                    tyrus_core::algorithm::SPLAY_TREE_LEN_TARGET => {
                        ("tyrus_splay_tree_len", "splay.len")
                    }
                    _ => ("tyrus_treap_len", "treap.len"),
                };
                let fn_val = self.declare_libc_fn(
                    runtime_name,
                    &[pointer.into()],
                    Some(self.usize_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[tree.into()], label)
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // Ordered tree isEmpty() -> bool
            tyrus_core::algorithm::AVL_TREE_IS_EMPTY_TARGET
            | tyrus_core::algorithm::RED_BLACK_TREE_IS_EMPTY_TARGET
            | tyrus_core::algorithm::SPLAY_TREE_IS_EMPTY_TARGET
            | tyrus_core::algorithm::TREAP_IS_EMPTY_TARGET => {
                if args.len() != 1 {
                    return Err("error: `isEmpty` expects 0 arguments".into());
                }
                let tree = self.emit_expr(&args[0])?;
                let (runtime_name, label) = match target {
                    tyrus_core::algorithm::AVL_TREE_IS_EMPTY_TARGET => {
                        ("tyrus_avl_tree_is_empty", "avl.is_empty")
                    }
                    tyrus_core::algorithm::RED_BLACK_TREE_IS_EMPTY_TARGET => {
                        ("tyrus_red_black_tree_is_empty", "rbtree.is_empty")
                    }
                    tyrus_core::algorithm::SPLAY_TREE_IS_EMPTY_TARGET => {
                        ("tyrus_splay_tree_is_empty", "splay.is_empty")
                    }
                    _ => ("tyrus_treap_is_empty", "treap.is_empty"),
                };
                let fn_val = self.declare_libc_fn(
                    runtime_name,
                    &[pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[tree.into()], label)
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // SortedSet insert(item) -> bool
            tyrus_core::algorithm::SORTED_SET_INSERT_TARGET
            | tyrus_core::algorithm::SORTED_SET_REMOVE_TARGET
            | tyrus_core::algorithm::SORTED_SET_CONTAINS_TARGET => {
                if args.len() != 2 {
                    return Err("error: `insert`/`remove`/`contains` expect 1 argument".into());
                }
                let set = self.emit_expr(&args[0])?;
                let elem_ty = element_type.ok_or_else(|| {
                    "error: cannot infer element type for `SortedSet` method".to_string()
                })?;
                let item = self.emit_expr_as(&args[1], elem_ty)?;
                let slot = self.emit_value_slot(item, elem_ty);
                let (runtime_name, label) = match target {
                    tyrus_core::algorithm::SORTED_SET_INSERT_TARGET => {
                        ("tyrus_sorted_set_insert", "sset.insert")
                    }
                    tyrus_core::algorithm::SORTED_SET_REMOVE_TARGET => {
                        ("tyrus_sorted_set_remove", "sset.remove")
                    }
                    _ => ("tyrus_sorted_set_contains", "sset.contains"),
                };
                let fn_val = self.declare_libc_fn(
                    runtime_name,
                    &[pointer.into(), pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[set.into(), slot.into()], label)
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // SortedSet min()/max() -> T?
            tyrus_core::algorithm::SORTED_SET_MIN_TARGET
            | tyrus_core::algorithm::SORTED_SET_MAX_TARGET => {
                if args.len() != 1 {
                    return Err("error: `min`/`max` expect 0 arguments".into());
                }
                let set = self.emit_expr(&args[0])?;
                let (runtime_name, label) = match target {
                    tyrus_core::algorithm::SORTED_SET_MIN_TARGET => {
                        ("tyrus_sorted_set_min", "sset.min")
                    }
                    _ => ("tyrus_sorted_set_max", "sset.max"),
                };
                let fn_val =
                    self.declare_libc_fn(runtime_name, &[pointer.into()], Some(pointer.into()));
                self.builder
                    .build_call(fn_val, &[set.into()], label)
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // SortedSet len() -> usize
            tyrus_core::algorithm::SORTED_SET_LEN_TARGET => {
                if args.len() != 1 {
                    return Err("error: `len` expects 0 arguments".into());
                }
                let set = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_sorted_set_len",
                    &[pointer.into()],
                    Some(self.usize_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[set.into()], "sset.len")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // SortedSet isEmpty() -> bool
            tyrus_core::algorithm::SORTED_SET_IS_EMPTY_TARGET => {
                if args.len() != 1 {
                    return Err("error: `isEmpty` expects 0 arguments".into());
                }
                let set = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_sorted_set_is_empty",
                    &[pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[set.into()], "sset.is_empty")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // SortedSet clear() -> void
            tyrus_core::algorithm::SORTED_SET_CLEAR_TARGET => {
                if args.len() != 1 {
                    return Err("error: `clear` expects 0 arguments".into());
                }
                let set = self.emit_expr(&args[0])?;
                let fn_val =
                    self.declare_libc_fn("tyrus_sorted_set_clear", &[pointer.into()], None);
                self.builder
                    .build_call(fn_val, &[set.into()], "sset.clear")
                    .map_err(|e| e.to_string())?;
                self.context.i32_type().const_int(0, false).into()
            }
            // SkipList insert(item) -> bool
            tyrus_core::algorithm::SKIP_LIST_INSERT_TARGET
            | tyrus_core::algorithm::SKIP_LIST_REMOVE_TARGET
            | tyrus_core::algorithm::SKIP_LIST_CONTAINS_TARGET => {
                if args.len() != 2 {
                    return Err("error: `insert`/`remove`/`contains` expect 1 argument".into());
                }
                let list = self.emit_expr(&args[0])?;
                let elem_ty = element_type.ok_or_else(|| {
                    "error: cannot infer element type for `SkipList` method".to_string()
                })?;
                let item = self.emit_expr_as(&args[1], elem_ty)?;
                let slot = self.emit_value_slot(item, elem_ty);
                let (runtime_name, label) = match target {
                    tyrus_core::algorithm::SKIP_LIST_INSERT_TARGET => {
                        ("tyrus_skip_list_insert", "skip_list.insert")
                    }
                    tyrus_core::algorithm::SKIP_LIST_REMOVE_TARGET => {
                        ("tyrus_skip_list_remove", "skip_list.remove")
                    }
                    _ => ("tyrus_skip_list_contains", "skip_list.contains"),
                };
                let fn_val = self.declare_libc_fn(
                    runtime_name,
                    &[pointer.into(), pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[list.into(), slot.into()], label)
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // SkipList min()/max() -> T?
            tyrus_core::algorithm::SKIP_LIST_MIN_TARGET
            | tyrus_core::algorithm::SKIP_LIST_MAX_TARGET => {
                if args.len() != 1 {
                    return Err("error: `min`/`max` expect 0 arguments".into());
                }
                let list = self.emit_expr(&args[0])?;
                let (runtime_name, label) = match target {
                    tyrus_core::algorithm::SKIP_LIST_MIN_TARGET => {
                        ("tyrus_skip_list_min", "skip_list.min")
                    }
                    _ => ("tyrus_skip_list_max", "skip_list.max"),
                };
                let fn_val =
                    self.declare_libc_fn(runtime_name, &[pointer.into()], Some(pointer.into()));
                self.builder
                    .build_call(fn_val, &[list.into()], label)
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // SkipList len() -> usize
            tyrus_core::algorithm::SKIP_LIST_LEN_TARGET => {
                if args.len() != 1 {
                    return Err("error: `len` expects 0 arguments".into());
                }
                let list = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_skip_list_len",
                    &[pointer.into()],
                    Some(self.usize_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[list.into()], "skip_list.len")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // SkipList isEmpty() -> bool
            tyrus_core::algorithm::SKIP_LIST_IS_EMPTY_TARGET => {
                if args.len() != 1 {
                    return Err("error: `isEmpty` expects 0 arguments".into());
                }
                let list = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_skip_list_is_empty",
                    &[pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[list.into()], "skip_list.is_empty")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // SkipList clear() -> void
            tyrus_core::algorithm::SKIP_LIST_CLEAR_TARGET => {
                if args.len() != 1 {
                    return Err("error: `clear` expects 0 arguments".into());
                }
                let list = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn("tyrus_skip_list_clear", &[pointer.into()], None);
                self.builder
                    .build_call(fn_val, &[list.into()], "skip_list.clear")
                    .map_err(|e| e.to_string())?;
                self.context.i32_type().const_int(0, false).into()
            }
            // SortedMap set(key, value) -> void
            tyrus_core::algorithm::SORTED_MAP_SET_TARGET => {
                if args.len() != 3 {
                    return Err("error: `set` expects 2 arguments".into());
                }
                let map = self.emit_expr(&args[0])?;
                let key_ty = element_type.ok_or_else(|| {
                    "error: cannot infer key type for `SortedMap.set`".to_string()
                })?;
                let key = self.emit_expr_as(&args[1], key_ty)?;
                let key_slot = self.emit_value_slot(key, key_ty);
                let value_ty = value_type.ok_or_else(|| {
                    "error: cannot infer value type for `SortedMap.set`".to_string()
                })?;
                let value = self.emit_expr_as(&args[2], value_ty)?;
                let value_slot = self.emit_value_slot(value, value_ty);
                let fn_val = self.declare_libc_fn(
                    "tyrus_sorted_map_set",
                    &[pointer.into(), pointer.into(), pointer.into()],
                    None,
                );
                self.builder
                    .build_call(
                        fn_val,
                        &[map.into(), key_slot.into(), value_slot.into()],
                        "smap.set",
                    )
                    .map_err(|e| e.to_string())?;
                self.context.i32_type().const_int(0, false).into()
            }
            // SortedMap get(key) -> V?
            tyrus_core::algorithm::SORTED_MAP_GET_TARGET => {
                if args.len() != 2 {
                    return Err("error: `get` expects 1 argument".into());
                }
                let map = self.emit_expr(&args[0])?;
                let key_ty = element_type.ok_or_else(|| {
                    "error: cannot infer key type for `SortedMap.get`".to_string()
                })?;
                let key = self.emit_expr_as(&args[1], key_ty)?;
                let key_slot = self.emit_value_slot(key, key_ty);
                let fn_val = self.declare_libc_fn(
                    "tyrus_sorted_map_get",
                    &[pointer.into(), pointer.into()],
                    Some(pointer.into()),
                );
                self.builder
                    .build_call(fn_val, &[map.into(), key_slot.into()], "smap.get")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // SortedMap has(key)/delete(key) -> bool
            tyrus_core::algorithm::SORTED_MAP_HAS_TARGET
            | tyrus_core::algorithm::SORTED_MAP_DELETE_TARGET => {
                if args.len() != 2 {
                    return Err("error: `has`/`delete` expect 1 argument".into());
                }
                let map = self.emit_expr(&args[0])?;
                let key_ty = element_type.ok_or_else(|| {
                    "error: cannot infer key type for `SortedMap.has`/`delete`".to_string()
                })?;
                let key = self.emit_expr_as(&args[1], key_ty)?;
                let key_slot = self.emit_value_slot(key, key_ty);
                let (runtime_name, label) = match target {
                    tyrus_core::algorithm::SORTED_MAP_HAS_TARGET => {
                        ("tyrus_sorted_map_has", "smap.has")
                    }
                    _ => ("tyrus_sorted_map_delete", "smap.delete"),
                };
                let fn_val = self.declare_libc_fn(
                    runtime_name,
                    &[pointer.into(), pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[map.into(), key_slot.into()], label)
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // SortedMap min()/max() -> K?
            tyrus_core::algorithm::SORTED_MAP_MIN_TARGET
            | tyrus_core::algorithm::SORTED_MAP_MAX_TARGET => {
                if args.len() != 1 {
                    return Err("error: `min`/`max` expect 0 arguments".into());
                }
                let map = self.emit_expr(&args[0])?;
                let (runtime_name, label) = match target {
                    tyrus_core::algorithm::SORTED_MAP_MIN_TARGET => {
                        ("tyrus_sorted_map_min", "smap.min")
                    }
                    _ => ("tyrus_sorted_map_max", "smap.max"),
                };
                let fn_val =
                    self.declare_libc_fn(runtime_name, &[pointer.into()], Some(pointer.into()));
                self.builder
                    .build_call(fn_val, &[map.into()], label)
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // SortedMap len() -> usize
            tyrus_core::algorithm::SORTED_MAP_LEN_TARGET => {
                if args.len() != 1 {
                    return Err("error: `len` expects 0 arguments".into());
                }
                let map = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_sorted_map_len",
                    &[pointer.into()],
                    Some(self.usize_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[map.into()], "smap.len")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // SortedMap isEmpty() -> bool
            tyrus_core::algorithm::SORTED_MAP_IS_EMPTY_TARGET => {
                if args.len() != 1 {
                    return Err("error: `isEmpty` expects 0 arguments".into());
                }
                let map = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_sorted_map_is_empty",
                    &[pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[map.into()], "smap.is_empty")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // SortedMap clear() -> void
            tyrus_core::algorithm::SORTED_MAP_CLEAR_TARGET => {
                if args.len() != 1 {
                    return Err("error: `clear` expects 0 arguments".into());
                }
                let map = self.emit_expr(&args[0])?;
                let fn_val =
                    self.declare_libc_fn("tyrus_sorted_map_clear", &[pointer.into()], None);
                self.builder
                    .build_call(fn_val, &[map.into()], "smap.clear")
                    .map_err(|e| e.to_string())?;
                self.context.i32_type().const_int(0, false).into()
            }
            tyrus_core::algorithm::SEGMENT_TREE_LAZY_UPDATE_RANGE_TARGET => {
                if args.len() != 4 {
                    return Err("error: `updateRange` expects 3 arguments".into());
                }
                let st = self.emit_expr(&args[0])?;
                let from = self.emit_expr_as(&args[1], &Type::Usize)?;
                let to = self.emit_expr_as(&args[2], &Type::Usize)?;
                let delta = self.emit_expr_as(&args[3], &Type::I32)?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_segment_tree_lazy_update_range",
                    &[
                        pointer.into(),
                        self.usize_type().into(),
                        self.usize_type().into(),
                        self.context.i32_type().into(),
                    ],
                    None,
                );
                self.builder
                    .build_call(
                        fn_val,
                        &[st.into(), from.into(), to.into(), delta.into()],
                        "segment_tree_lazy.update_range",
                    )
                    .map_err(|e| e.to_string())?;
                self.context.i32_type().const_int(0, false).into()
            }
            // SegmentTreeLazy.query(from, to) -> i32
            tyrus_core::algorithm::SEGMENT_TREE_LAZY_QUERY_TARGET => {
                if args.len() != 3 {
                    return Err("error: `query` expects 2 arguments".into());
                }
                let st = self.emit_expr(&args[0])?;
                let from = self.emit_expr_as(&args[1], &Type::Usize)?;
                let to = self.emit_expr_as(&args[2], &Type::Usize)?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_segment_tree_lazy_query",
                    &[
                        pointer.into(),
                        self.usize_type().into(),
                        self.usize_type().into(),
                    ],
                    Some(self.context.i32_type().into()),
                );
                self.builder
                    .build_call(
                        fn_val,
                        &[st.into(), from.into(), to.into()],
                        "segment_tree_lazy.query",
                    )
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: segment_tree_lazy_query did not return a value")?
            }
            // SegmentTreeLazy.len() -> usize
            tyrus_core::algorithm::SEGMENT_TREE_LAZY_LEN_TARGET => {
                if args.len() != 1 {
                    return Err("error: `len` expects 0 arguments".into());
                }
                let st = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_segment_tree_lazy_len",
                    &[pointer.into()],
                    Some(self.usize_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[st.into()], "segment_tree_lazy.len")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: segment_tree_lazy_len did not return a value")?
            }
            // SegmentTreeLazy.isEmpty() -> bool
            tyrus_core::algorithm::SEGMENT_TREE_LAZY_IS_EMPTY_TARGET => {
                if args.len() != 1 {
                    return Err("error: `isEmpty` expects 0 arguments".into());
                }
                let st = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_segment_tree_lazy_is_empty",
                    &[pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[st.into()], "segment_tree_lazy.is_empty")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: segment_tree_lazy_is_empty did not return a value")?
            }
            // BitSet.new(size) -> *mut TyrusBitSet
            tyrus_core::algorithm::BIT_SET_NEW_TARGET => {
                if args.len() != 1 {
                    return Err("error: `BitSet` expects 1 argument".into());
                }
                let size = self.emit_expr_as(&args[0], &Type::Usize)?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_bit_set_new",
                    &[self.usize_type().into()],
                    Some(pointer.into()),
                );
                self.builder
                    .build_call(fn_val, &[size.into()], "bitset.new")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: bit_set_new did not return a value")?
            }
            // Trie.new() -> *mut TyrusTrie
            tyrus_core::algorithm::TRIE_NEW_TARGET => {
                if !args.is_empty() {
                    return Err("error: `Trie` expects 0 arguments".into());
                }
                let fn_val = self.declare_libc_fn("tyrus_trie_new", &[], Some(pointer.into()));
                self.builder
                    .build_call(fn_val, &[], "trie.new")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: trie_new did not return a value")?
            }
            // SuffixTree.new(text) -> *mut TyrusSuffixTree
            tyrus_core::algorithm::SUFFIX_TREE_NEW_TARGET => {
                if args.len() != 1 {
                    return Err("error: `suffixTreeUkkonen` expects 1 argument".into());
                }
                let text = self
                    .emit_expr_as(&args[0], &Type::Str)?
                    .into_pointer_value();
                let strlen = self.declare_libc_fn(
                    "strlen",
                    &[self
                        .context
                        .ptr_type(inkwell::AddressSpace::default())
                        .into()],
                    Some(self.usize_type().into()),
                );
                let length = self
                    .builder
                    .build_call(strlen, &[text.into()], "suffix_tree.length")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: strlen did not return a value")?
                    .into_int_value();
                let fn_val = self.declare_libc_fn(
                    "tyrus_suffix_tree_new",
                    &[pointer.into(), self.usize_type().into()],
                    Some(pointer.into()),
                );
                self.builder
                    .build_call(fn_val, &[text.into(), length.into()], "suffix_tree.new")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: suffix_tree_new did not return a value")?
            }
            // SuffixTree.getSuffixArray() -> usize[]
            tyrus_core::algorithm::SUFFIX_TREE_GET_SUFFIX_ARRAY_TARGET => {
                if args.len() != 1 {
                    return Err("error: `getSuffixArray` expects 0 arguments".into());
                }
                let tree = self.emit_expr(&args[0])?;
                let array_ty = Type::Array(Box::new(Type::Usize));
                let output = self
                    .builder
                    .build_alloca(self.llvm_type(&array_ty), "suffix_tree.suffix_array.output")
                    .map_err(|e| e.to_string())?;
                self.builder
                    .build_store(output, self.llvm_type(&array_ty).const_zero())
                    .map_err(|e| e.to_string())?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_suffix_tree_get_suffix_array",
                    &[pointer.into(), pointer.into()],
                    None,
                );
                self.builder
                    .build_call(
                        fn_val,
                        &[tree.into(), output.into()],
                        "suffix_tree.get_suffix_array",
                    )
                    .map_err(|e| e.to_string())?;
                let result = self
                    .builder
                    .build_load(
                        self.llvm_type(&array_ty),
                        output,
                        "suffix_tree.suffix_array.result",
                    )
                    .map_err(|e| e.to_string())?;
                self.record_owned_native_result(result, array_ty);
                result
            }
            // Lca.new(adj, root) -> *mut TyrusLca
            tyrus_core::algorithm::LCA_NEW_TARGET => {
                if args.len() != 2 {
                    return Err("error: `lcaBinaryLifting` expects 2 arguments".into());
                }
                let adj_ty = Type::Array(Box::new(Type::Array(Box::new(Type::Usize))));
                let adj = self.emit_expr_as(&args[0], &adj_ty)?.into_struct_value();
                let adj_data = self
                    .builder
                    .build_extract_value(adj, 0, "lca.adj.data")
                    .map_err(|e| e.to_string())?
                    .into_pointer_value();
                let adj_length = self
                    .builder
                    .build_extract_value(adj, 1, "lca.adj.length")
                    .map_err(|e| e.to_string())?
                    .into_int_value();
                let root = self.emit_expr_as(&args[1], &Type::Usize)?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_lca_new",
                    &[
                        pointer.into(),
                        self.usize_type().into(),
                        self.usize_type().into(),
                    ],
                    Some(pointer.into()),
                );
                self.builder
                    .build_call(
                        fn_val,
                        &[adj_data.into(), adj_length.into(), root.into()],
                        "lca.new",
                    )
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: lca_new did not return a value")?
            }
            // Lca.query(u, v) -> usize
            tyrus_core::algorithm::LCA_QUERY_TARGET => {
                if args.len() != 3 {
                    return Err("error: `query` expects 2 arguments".into());
                }
                let lca = self.emit_expr(&args[0])?;
                let u = self.emit_expr_as(&args[1], &Type::Usize)?;
                let v = self.emit_expr_as(&args[2], &Type::Usize)?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_lca_query",
                    &[
                        pointer.into(),
                        self.usize_type().into(),
                        self.usize_type().into(),
                    ],
                    Some(self.usize_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[lca.into(), u.into(), v.into()], "lca.query")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: lca_query did not return a value")?
            }
            // Hld.new(adj, root) -> *mut TyrusHld
            tyrus_core::algorithm::HLD_NEW_TARGET => {
                if args.len() != 2 {
                    return Err("error: `heavyLightDecomposition` expects 2 arguments".into());
                }
                let adj_ty = Type::Array(Box::new(Type::Array(Box::new(Type::Usize))));
                let adj = self.emit_expr_as(&args[0], &adj_ty)?.into_struct_value();
                let adj_data = self
                    .builder
                    .build_extract_value(adj, 0, "hld.adj.data")
                    .map_err(|e| e.to_string())?
                    .into_pointer_value();
                let adj_length = self
                    .builder
                    .build_extract_value(adj, 1, "hld.adj.length")
                    .map_err(|e| e.to_string())?
                    .into_int_value();
                let root = self.emit_expr_as(&args[1], &Type::Usize)?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_hld_new",
                    &[
                        pointer.into(),
                        self.usize_type().into(),
                        self.usize_type().into(),
                    ],
                    Some(pointer.into()),
                );
                self.builder
                    .build_call(
                        fn_val,
                        &[adj_data.into(), adj_length.into(), root.into()],
                        "hld.new",
                    )
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: hld_new did not return a value")?
            }
            // Hld.queryPath(u, v) -> Array<[usize, usize]>
            tyrus_core::algorithm::HLD_QUERY_PATH_TARGET => {
                if args.len() != 3 {
                    return Err("error: `queryPath` expects 2 arguments".into());
                }
                let hld = self.emit_expr(&args[0])?;
                let u = self.emit_expr_as(&args[1], &Type::Usize)?;
                let v = self.emit_expr_as(&args[2], &Type::Usize)?;
                let elem_ty = Type::Tuple(vec![Type::Usize, Type::Usize]);
                let pair_stride = std::mem::size_of::<usize>() * 2;
                let array_type = self.llvm_type(&Type::Array(Box::new(elem_ty)));
                let output = self
                    .builder
                    .build_alloca(array_type, "hld.query_path.output")
                    .map_err(|e| e.to_string())?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_hld_query_path",
                    &[
                        pointer.into(),
                        self.usize_type().into(),
                        self.usize_type().into(),
                        self.usize_type().into(),
                        pointer.into(),
                    ],
                    None,
                );
                let pair_stride = self.usize_type().const_int(pair_stride as u64, false);
                self.builder
                    .build_call(
                        fn_val,
                        &[
                            hld.into(),
                            u.into(),
                            v.into(),
                            pair_stride.into(),
                            output.into(),
                        ],
                        "hld.query_path",
                    )
                    .map_err(|e| e.to_string())?;
                let result = self
                    .builder
                    .build_load(array_type, output, "hld.query_path.result")
                    .map_err(|e| e.to_string())?;
                let array_ty = Type::Array(Box::new(Type::Tuple(vec![Type::Usize, Type::Usize])));
                self.record_owned_native_result(result, array_ty);
                result
            }
            // Hld.position(v) -> usize
            tyrus_core::algorithm::HLD_POSITION_TARGET => {
                if args.len() != 2 {
                    return Err("error: `position` expects 1 argument".into());
                }
                let hld = self.emit_expr(&args[0])?;
                let v = self.emit_expr_as(&args[1], &Type::Usize)?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_hld_position",
                    &[pointer.into(), self.usize_type().into()],
                    Some(self.usize_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[hld.into(), v.into()], "hld.position")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: hld_position did not return a value")?
            }
            // Hld.head(v) -> usize
            tyrus_core::algorithm::HLD_HEAD_TARGET => {
                if args.len() != 2 {
                    return Err("error: `head` expects 1 argument".into());
                }
                let hld = self.emit_expr(&args[0])?;
                let v = self.emit_expr_as(&args[1], &Type::Usize)?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_hld_head",
                    &[pointer.into(), self.usize_type().into()],
                    Some(self.usize_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[hld.into(), v.into()], "hld.head")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: hld_head did not return a value")?
            }
            // Centroid.new(adj) -> *mut TyrusCentroidTree
            tyrus_core::algorithm::CENTROID_NEW_TARGET => {
                if args.len() != 1 {
                    return Err("error: `centroidDecomposition` expects 1 argument".into());
                }
                let adj_ty = Type::Array(Box::new(Type::Array(Box::new(Type::Usize))));
                let adj = self.emit_expr_as(&args[0], &adj_ty)?.into_struct_value();
                let adj_data = self
                    .builder
                    .build_extract_value(adj, 0, "centroid.adj.data")
                    .map_err(|e| e.to_string())?
                    .into_pointer_value();
                let adj_length = self
                    .builder
                    .build_extract_value(adj, 1, "centroid.adj.length")
                    .map_err(|e| e.to_string())?
                    .into_int_value();
                let fn_val = self.declare_libc_fn(
                    "tyrus_centroid_new",
                    &[pointer.into(), self.usize_type().into()],
                    Some(pointer.into()),
                );
                self.builder
                    .build_call(
                        fn_val,
                        &[adj_data.into(), adj_length.into()],
                        "centroid.new",
                    )
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: centroid_new did not return a value")?
            }
            // Centroid.parentOf(v) -> usize?
            tyrus_core::algorithm::CENTROID_PARENT_OF_TARGET => {
                if args.len() != 2 {
                    return Err("error: `parentOf` expects 1 argument".into());
                }
                let centroid = self.emit_expr(&args[0])?;
                let v = self.emit_expr_as(&args[1], &Type::Usize)?;
                let llvm_elem_ty = self.llvm_type(&Type::Usize);
                let output = self
                    .builder
                    .build_alloca(llvm_elem_ty, "centroid.parent.output")
                    .map_err(|e| e.to_string())?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_centroid_parent_of",
                    &[pointer.into(), self.usize_type().into(), pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                let ok = self
                    .builder
                    .build_call(
                        fn_val,
                        &[centroid.into(), v.into(), output.into()],
                        "centroid.parent_of",
                    )
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                self.emit_binary_heap_optional(ok, output, &Type::Usize, "centroid.parent_of")?
            }
            // Centroid.depth(v) -> usize
            tyrus_core::algorithm::CENTROID_DEPTH_TARGET => {
                if args.len() != 2 {
                    return Err("error: `depth` expects 1 argument".into());
                }
                let centroid = self.emit_expr(&args[0])?;
                let v = self.emit_expr_as(&args[1], &Type::Usize)?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_centroid_depth",
                    &[pointer.into(), self.usize_type().into()],
                    Some(self.usize_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[centroid.into(), v.into()], "centroid.depth")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: centroid_depth did not return a value")?
            }
            // BloomFilter.new(k, m) -> *mut TyrusBloomFilter
            tyrus_core::algorithm::BLOOM_FILTER_NEW_TARGET => {
                if args.len() != 2 {
                    return Err("error: `BloomFilter` expects 2 arguments".into());
                }
                let k = self.emit_expr_as(&args[0], &Type::Usize)?;
                let m = self.emit_expr_as(&args[1], &Type::Usize)?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_bloom_filter_new",
                    &[self.usize_type().into(), self.usize_type().into()],
                    Some(pointer.into()),
                );
                self.builder
                    .build_call(fn_val, &[k.into(), m.into()], "bloom_filter.new")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: bloom_filter_new did not return a value")?
            }
            // BloomFilter.insert(key) -> void
            tyrus_core::algorithm::BLOOM_FILTER_INSERT_TARGET => {
                if args.len() != 2 {
                    return Err("error: `insert` expects 1 argument".into());
                }
                let bf = self.emit_expr(&args[0])?;
                let key = self.emit_expr(&args[1])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_bloom_filter_insert",
                    &[pointer.into(), pointer.into()],
                    None,
                );
                self.builder
                    .build_call(fn_val, &[bf.into(), key.into()], "bloom_filter.insert")
                    .map_err(|e| e.to_string())?;
                self.context.i32_type().const_int(0, false).into()
            }
            // BloomFilter.contains(key) -> bool
            tyrus_core::algorithm::BLOOM_FILTER_CONTAINS_TARGET => {
                if args.len() != 2 {
                    return Err("error: `contains` expects 1 argument".into());
                }
                let bf = self.emit_expr(&args[0])?;
                let key = self.emit_expr(&args[1])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_bloom_filter_contains",
                    &[pointer.into(), pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[bf.into(), key.into()], "bloom_filter.contains")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: bloom_filter_contains did not return a value")?
            }
            // BitSet.set(index, value = true) -> void
            tyrus_core::algorithm::BIT_SET_SET_TARGET => {
                if args.len() < 2 || args.len() > 3 {
                    return Err("error: `set` expects 1 or 2 arguments".into());
                }
                let bitset = self.emit_expr(&args[0])?;
                let index = self.emit_expr_as(&args[1], &Type::Usize)?;
                let value = if args.len() > 2 {
                    self.emit_expr_as(&args[2], &Type::Bool)?
                } else {
                    self.context.bool_type().const_int(1, false).into()
                };
                let fn_val = self.declare_libc_fn(
                    "tyrus_bit_set_set",
                    &[
                        pointer.into(),
                        self.usize_type().into(),
                        self.context.bool_type().into(),
                    ],
                    None,
                );
                self.builder
                    .build_call(
                        fn_val,
                        &[bitset.into(), index.into(), value.into()],
                        "bitset.set",
                    )
                    .map_err(|e| e.to_string())?;
                self.context.i32_type().const_int(0, false).into()
            }
            // BitSet.flip(index) -> void
            tyrus_core::algorithm::BIT_SET_FLIP_TARGET => {
                if args.len() != 2 {
                    return Err("error: `flip` expects 1 argument".into());
                }
                let bitset = self.emit_expr(&args[0])?;
                let index = self.emit_expr_as(&args[1], &Type::Usize)?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_bit_set_flip",
                    &[pointer.into(), self.usize_type().into()],
                    None,
                );
                self.builder
                    .build_call(fn_val, &[bitset.into(), index.into()], "bitset.flip")
                    .map_err(|e| e.to_string())?;
                self.context.i32_type().const_int(0, false).into()
            }
            // BitSet.clear() -> void
            tyrus_core::algorithm::BIT_SET_CLEAR_TARGET => {
                if args.len() != 1 {
                    return Err("error: `clear` expects 0 arguments".into());
                }
                let bitset = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn("tyrus_bit_set_clear", &[pointer.into()], None);
                self.builder
                    .build_call(fn_val, &[bitset.into()], "bitset.clear")
                    .map_err(|e| e.to_string())?;
                self.context.i32_type().const_int(0, false).into()
            }
            // BitSet.get(index) -> bool
            tyrus_core::algorithm::BIT_SET_GET_TARGET => {
                if args.len() != 2 {
                    return Err("error: `get` expects 1 argument".into());
                }
                let bitset = self.emit_expr(&args[0])?;
                let index = self.emit_expr_as(&args[1], &Type::Usize)?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_bit_set_get",
                    &[pointer.into(), self.usize_type().into()],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[bitset.into(), index.into()], "bitset.get")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: bit_set_get did not return a value")?
            }
            // BitSet.count() -> usize
            tyrus_core::algorithm::BIT_SET_COUNT_TARGET => {
                if args.len() != 1 {
                    return Err("error: `count` expects 0 arguments".into());
                }
                let bitset = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_bit_set_count",
                    &[pointer.into()],
                    Some(self.usize_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[bitset.into()], "bitset.count")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: bit_set_count did not return a value")?
            }
            // BitSet.isEmpty() -> bool
            tyrus_core::algorithm::BIT_SET_IS_EMPTY_TARGET => {
                if args.len() != 1 {
                    return Err("error: `isEmpty` expects 0 arguments".into());
                }
                let bitset = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_bit_set_is_empty",
                    &[pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[bitset.into()], "bitset.is_empty")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: bit_set_is_empty did not return a value")?
            }
            // BitSet.isSubset(other) -> bool
            tyrus_core::algorithm::BIT_SET_IS_SUBSET_TARGET => {
                if args.len() != 2 {
                    return Err("error: `isSubset` expects 1 argument".into());
                }
                let bitset = self.emit_expr(&args[0])?;
                let other = self.emit_expr(&args[1])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_bit_set_is_subset",
                    &[pointer.into(), pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[bitset.into(), other.into()], "bitset.is_subset")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: bit_set_is_subset did not return a value")?
            }
            // BitSet.isSuperset(other) -> bool
            tyrus_core::algorithm::BIT_SET_IS_SUPERSET_TARGET => {
                if args.len() != 2 {
                    return Err("error: `isSuperset` expects 1 argument".into());
                }
                let bitset = self.emit_expr(&args[0])?;
                let other = self.emit_expr(&args[1])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_bit_set_is_superset",
                    &[pointer.into(), pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[bitset.into(), other.into()], "bitset.is_superset")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: bit_set_is_superset did not return a value")?
            }
            // BitSet.union(other) -> BitSet
            tyrus_core::algorithm::BIT_SET_UNION_TARGET => {
                if args.len() != 2 {
                    return Err("error: `union` expects 1 argument".into());
                }
                let bitset = self.emit_expr(&args[0])?;
                let other = self.emit_expr(&args[1])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_bit_set_union",
                    &[pointer.into(), pointer.into()],
                    Some(pointer.into()),
                );
                self.builder
                    .build_call(fn_val, &[bitset.into(), other.into()], "bitset.union")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: bit_set_union did not return a value")?
            }
            // BitSet.intersection(other) -> BitSet
            tyrus_core::algorithm::BIT_SET_INTERSECTION_TARGET => {
                if args.len() != 2 {
                    return Err("error: `intersection` expects 1 argument".into());
                }
                let bitset = self.emit_expr(&args[0])?;
                let other = self.emit_expr(&args[1])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_bit_set_intersection",
                    &[pointer.into(), pointer.into()],
                    Some(pointer.into()),
                );
                self.builder
                    .build_call(
                        fn_val,
                        &[bitset.into(), other.into()],
                        "bitset.intersection",
                    )
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: bit_set_intersection did not return a value")?
            }
            // BitSet.difference(other) -> BitSet
            tyrus_core::algorithm::BIT_SET_DIFFERENCE_TARGET => {
                if args.len() != 2 {
                    return Err("error: `difference` expects 1 argument".into());
                }
                let bitset = self.emit_expr(&args[0])?;
                let other = self.emit_expr(&args[1])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_bit_set_difference",
                    &[pointer.into(), pointer.into()],
                    Some(pointer.into()),
                );
                self.builder
                    .build_call(fn_val, &[bitset.into(), other.into()], "bitset.difference")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: bit_set_difference did not return a value")?
            }
            // BitSet.complement() -> BitSet
            tyrus_core::algorithm::BIT_SET_COMPLEMENT_TARGET => {
                if args.len() != 1 {
                    return Err("error: `complement` expects 0 arguments".into());
                }
                let bitset = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_bit_set_complement",
                    &[pointer.into()],
                    Some(pointer.into()),
                );
                self.builder
                    .build_call(fn_val, &[bitset.into()], "bitset.complement")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: bit_set_complement did not return a value")?
            }
            // LinkedList.new(element_size) -> *mut TyrusLinkedList
            tyrus_core::algorithm::LINKED_LIST_NEW_TARGET => {
                let elem_ty = element_type.ok_or_else(|| {
                    "error: cannot infer element type for `LinkedList`".to_string()
                })?;
                let element_size = self.type_size(elem_ty)?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_linked_list_new",
                    &[self.usize_type().into()],
                    Some(pointer.into()),
                );
                self.builder
                    .build_call(fn_val, &[element_size.into()], "ll.new")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: linked_list_new did not return a value")?
            }
            // LinkedList.pushFront(item) -> void
            tyrus_core::algorithm::LINKED_LIST_PUSH_FRONT_TARGET => {
                if args.len() != 2 {
                    return Err("error: `pushFront` expects 1 argument".into());
                }
                let elem_ty = element_type.ok_or_else(|| {
                    "error: cannot infer element type for `pushFront`".to_string()
                })?;
                let list = self.emit_expr(&args[0])?;
                let item = self.emit_expr_as(&args[1], elem_ty)?;
                let slot = self.emit_value_slot(item, elem_ty);
                let fn_val = self.declare_libc_fn(
                    "tyrus_linked_list_push_front",
                    &[pointer.into(), pointer.into()],
                    None,
                );
                self.builder
                    .build_call(fn_val, &[list.into(), slot.into()], "ll.push_front")
                    .map_err(|e| e.to_string())?;
                self.context.i32_type().const_int(0, false).into()
            }
            // LinkedList.pushBack(item) -> void
            tyrus_core::algorithm::LINKED_LIST_PUSH_BACK_TARGET => {
                if args.len() != 2 {
                    return Err("error: `pushBack` expects 1 argument".into());
                }
                let elem_ty = element_type
                    .ok_or_else(|| "error: cannot infer element type for `pushBack`".to_string())?;
                let list = self.emit_expr(&args[0])?;
                let item = self.emit_expr_as(&args[1], elem_ty)?;
                let slot = self.emit_value_slot(item, elem_ty);
                let fn_val = self.declare_libc_fn(
                    "tyrus_linked_list_push_back",
                    &[pointer.into(), pointer.into()],
                    None,
                );
                self.builder
                    .build_call(fn_val, &[list.into(), slot.into()], "ll.push_back")
                    .map_err(|e| e.to_string())?;
                self.context.i32_type().const_int(0, false).into()
            }
            // LinkedList.popFront() -> T?
            tyrus_core::algorithm::LINKED_LIST_POP_FRONT_TARGET => {
                if args.len() != 1 {
                    return Err("error: `popFront` expects 0 arguments".into());
                }
                let elem_ty = element_type
                    .ok_or_else(|| "error: cannot infer element type for `popFront`".to_string())?;
                let list = self.emit_expr(&args[0])?;
                let llvm_elem_ty = self.llvm_type(elem_ty);
                let output = self
                    .builder
                    .build_alloca(llvm_elem_ty, "ll.pop_front.output")
                    .map_err(|e| e.to_string())?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_linked_list_pop_front",
                    &[pointer.into(), pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                let ok = self
                    .builder
                    .build_call(fn_val, &[list.into(), output.into()], "ll.pop_front")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: linked_list_pop_front did not return a value")?
                    .into_int_value();
                self.emit_binary_heap_optional(ok, output, elem_ty, "ll.pop_front")?
            }
            // LinkedList.popBack() -> T?
            tyrus_core::algorithm::LINKED_LIST_POP_BACK_TARGET => {
                if args.len() != 1 {
                    return Err("error: `popBack` expects 0 arguments".into());
                }
                let elem_ty = element_type
                    .ok_or_else(|| "error: cannot infer element type for `popBack`".to_string())?;
                let list = self.emit_expr(&args[0])?;
                let llvm_elem_ty = self.llvm_type(elem_ty);
                let output = self
                    .builder
                    .build_alloca(llvm_elem_ty, "ll.pop_back.output")
                    .map_err(|e| e.to_string())?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_linked_list_pop_back",
                    &[pointer.into(), pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                let ok = self
                    .builder
                    .build_call(fn_val, &[list.into(), output.into()], "ll.pop_back")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: linked_list_pop_back did not return a value")?
                    .into_int_value();
                self.emit_binary_heap_optional(ok, output, elem_ty, "ll.pop_back")?
            }
            // LinkedList.front() -> T?
            tyrus_core::algorithm::LINKED_LIST_FRONT_TARGET => {
                if args.len() != 1 {
                    return Err("error: `front` expects 0 arguments".into());
                }
                let elem_ty = element_type
                    .ok_or_else(|| "error: cannot infer element type for `front`".to_string())?;
                let list = self.emit_expr(&args[0])?;
                let llvm_elem_ty = self.llvm_type(elem_ty);
                let output = self
                    .builder
                    .build_alloca(llvm_elem_ty, "ll.front.output")
                    .map_err(|e| e.to_string())?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_linked_list_front",
                    &[pointer.into(), pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                let ok = self
                    .builder
                    .build_call(fn_val, &[list.into(), output.into()], "ll.front")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: linked_list_front did not return a value")?
                    .into_int_value();
                self.emit_binary_heap_optional(ok, output, elem_ty, "ll.front")?
            }
            // LinkedList.back() -> T?
            tyrus_core::algorithm::LINKED_LIST_BACK_TARGET => {
                if args.len() != 1 {
                    return Err("error: `back` expects 0 arguments".into());
                }
                let elem_ty = element_type
                    .ok_or_else(|| "error: cannot infer element type for `back`".to_string())?;
                let list = self.emit_expr(&args[0])?;
                let llvm_elem_ty = self.llvm_type(elem_ty);
                let output = self
                    .builder
                    .build_alloca(llvm_elem_ty, "ll.back.output")
                    .map_err(|e| e.to_string())?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_linked_list_back",
                    &[pointer.into(), pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                let ok = self
                    .builder
                    .build_call(fn_val, &[list.into(), output.into()], "ll.back")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: linked_list_back did not return a value")?
                    .into_int_value();
                self.emit_binary_heap_optional(ok, output, elem_ty, "ll.back")?
            }
            // LinkedList.len() -> usize
            tyrus_core::algorithm::LINKED_LIST_LEN_TARGET => {
                if args.len() != 1 {
                    return Err("error: `len` expects 0 arguments".into());
                }
                let list = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_linked_list_len",
                    &[pointer.into()],
                    Some(self.usize_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[list.into()], "ll.len")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: linked_list_len did not return a value")?
            }
            // LinkedList.isEmpty() -> bool
            tyrus_core::algorithm::LINKED_LIST_IS_EMPTY_TARGET => {
                if args.len() != 1 {
                    return Err("error: `isEmpty` expects 0 arguments".into());
                }
                let list = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_linked_list_is_empty",
                    &[pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[list.into()], "ll.is_empty")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: linked_list_is_empty did not return a value")?
            }
            // LinkedList.clear() -> void
            tyrus_core::algorithm::LINKED_LIST_CLEAR_TARGET => {
                if args.len() != 1 {
                    return Err("error: `clear` expects 0 arguments".into());
                }
                let list = self.emit_expr(&args[0])?;
                let fn_val =
                    self.declare_libc_fn("tyrus_linked_list_clear", &[pointer.into()], None);
                self.builder
                    .build_call(fn_val, &[list.into()], "ll.clear")
                    .map_err(|e| e.to_string())?;
                self.context.i32_type().const_int(0, false).into()
            }
            // DoubleLinkedList.new(element_size) -> *mut TyrusDoubleLinkedList
            tyrus_core::algorithm::DOUBLE_LINKED_LIST_NEW_TARGET => {
                let elem_ty = element_type.ok_or_else(|| {
                    "error: cannot infer element type for `DoubleLinkedList`".to_string()
                })?;
                let element_size = self.type_size(elem_ty)?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_double_linked_list_new",
                    &[self.usize_type().into()],
                    Some(pointer.into()),
                );
                self.builder
                    .build_call(fn_val, &[element_size.into()], "dll.new")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: double_linked_list_new did not return a value")?
            }
            // DoubleLinkedList.pushFront(item) -> void
            tyrus_core::algorithm::DOUBLE_LINKED_LIST_PUSH_FRONT_TARGET => {
                if args.len() != 2 {
                    return Err("error: `pushFront` expects 1 argument".into());
                }
                let elem_ty = element_type.ok_or_else(|| {
                    "error: cannot infer element type for `pushFront`".to_string()
                })?;
                let list = self.emit_expr(&args[0])?;
                let item = self.emit_expr_as(&args[1], elem_ty)?;
                let slot = self.emit_value_slot(item, elem_ty);
                let fn_val = self.declare_libc_fn(
                    "tyrus_double_linked_list_push_front",
                    &[pointer.into(), pointer.into()],
                    None,
                );
                self.builder
                    .build_call(fn_val, &[list.into(), slot.into()], "dll.push_front")
                    .map_err(|e| e.to_string())?;
                self.context.i32_type().const_int(0, false).into()
            }
            // DoubleLinkedList.pushBack(item) -> void
            tyrus_core::algorithm::DOUBLE_LINKED_LIST_PUSH_BACK_TARGET => {
                if args.len() != 2 {
                    return Err("error: `pushBack` expects 1 argument".into());
                }
                let elem_ty = element_type
                    .ok_or_else(|| "error: cannot infer element type for `pushBack`".to_string())?;
                let list = self.emit_expr(&args[0])?;
                let item = self.emit_expr_as(&args[1], elem_ty)?;
                let slot = self.emit_value_slot(item, elem_ty);
                let fn_val = self.declare_libc_fn(
                    "tyrus_double_linked_list_push_back",
                    &[pointer.into(), pointer.into()],
                    None,
                );
                self.builder
                    .build_call(fn_val, &[list.into(), slot.into()], "dll.push_back")
                    .map_err(|e| e.to_string())?;
                self.context.i32_type().const_int(0, false).into()
            }
            // DoubleLinkedList.popFront() -> T?
            tyrus_core::algorithm::DOUBLE_LINKED_LIST_POP_FRONT_TARGET => {
                if args.len() != 1 {
                    return Err("error: `popFront` expects 0 arguments".into());
                }
                let elem_ty = element_type
                    .ok_or_else(|| "error: cannot infer element type for `popFront`".to_string())?;
                let list = self.emit_expr(&args[0])?;
                let llvm_elem_ty = self.llvm_type(elem_ty);
                let output = self
                    .builder
                    .build_alloca(llvm_elem_ty, "dll.pop_front.output")
                    .map_err(|e| e.to_string())?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_double_linked_list_pop_front",
                    &[pointer.into(), pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                let ok = self
                    .builder
                    .build_call(fn_val, &[list.into(), output.into()], "dll.pop_front")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: double_linked_list_pop_front did not return a value")?
                    .into_int_value();
                self.emit_binary_heap_optional(ok, output, elem_ty, "dll.pop_front")?
            }
            // DoubleLinkedList.popBack() -> T?
            tyrus_core::algorithm::DOUBLE_LINKED_LIST_POP_BACK_TARGET => {
                if args.len() != 1 {
                    return Err("error: `popBack` expects 0 arguments".into());
                }
                let elem_ty = element_type
                    .ok_or_else(|| "error: cannot infer element type for `popBack`".to_string())?;
                let list = self.emit_expr(&args[0])?;
                let llvm_elem_ty = self.llvm_type(elem_ty);
                let output = self
                    .builder
                    .build_alloca(llvm_elem_ty, "dll.pop_back.output")
                    .map_err(|e| e.to_string())?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_double_linked_list_pop_back",
                    &[pointer.into(), pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                let ok = self
                    .builder
                    .build_call(fn_val, &[list.into(), output.into()], "dll.pop_back")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: double_linked_list_pop_back did not return a value")?
                    .into_int_value();
                self.emit_binary_heap_optional(ok, output, elem_ty, "dll.pop_back")?
            }
            // DoubleLinkedList.front() -> T?
            tyrus_core::algorithm::DOUBLE_LINKED_LIST_FRONT_TARGET => {
                if args.len() != 1 {
                    return Err("error: `front` expects 0 arguments".into());
                }
                let elem_ty = element_type
                    .ok_or_else(|| "error: cannot infer element type for `front`".to_string())?;
                let list = self.emit_expr(&args[0])?;
                let llvm_elem_ty = self.llvm_type(elem_ty);
                let output = self
                    .builder
                    .build_alloca(llvm_elem_ty, "dll.front.output")
                    .map_err(|e| e.to_string())?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_double_linked_list_front",
                    &[pointer.into(), pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                let ok = self
                    .builder
                    .build_call(fn_val, &[list.into(), output.into()], "dll.front")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: double_linked_list_front did not return a value")?
                    .into_int_value();
                self.emit_binary_heap_optional(ok, output, elem_ty, "dll.front")?
            }
            // DoubleLinkedList.back() -> T?
            tyrus_core::algorithm::DOUBLE_LINKED_LIST_BACK_TARGET => {
                if args.len() != 1 {
                    return Err("error: `back` expects 0 arguments".into());
                }
                let elem_ty = element_type
                    .ok_or_else(|| "error: cannot infer element type for `back`".to_string())?;
                let list = self.emit_expr(&args[0])?;
                let llvm_elem_ty = self.llvm_type(elem_ty);
                let output = self
                    .builder
                    .build_alloca(llvm_elem_ty, "dll.back.output")
                    .map_err(|e| e.to_string())?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_double_linked_list_back",
                    &[pointer.into(), pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                let ok = self
                    .builder
                    .build_call(fn_val, &[list.into(), output.into()], "dll.back")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: double_linked_list_back did not return a value")?
                    .into_int_value();
                self.emit_binary_heap_optional(ok, output, elem_ty, "dll.back")?
            }
            // DoubleLinkedList.len() -> usize
            tyrus_core::algorithm::DOUBLE_LINKED_LIST_LEN_TARGET => {
                if args.len() != 1 {
                    return Err("error: `len` expects 0 arguments".into());
                }
                let list = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_double_linked_list_len",
                    &[pointer.into()],
                    Some(self.usize_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[list.into()], "dll.len")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: double_linked_list_len did not return a value")?
            }
            // DoubleLinkedList.isEmpty() -> bool
            tyrus_core::algorithm::DOUBLE_LINKED_LIST_IS_EMPTY_TARGET => {
                if args.len() != 1 {
                    return Err("error: `isEmpty` expects 0 arguments".into());
                }
                let list = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_double_linked_list_is_empty",
                    &[pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[list.into()], "dll.is_empty")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: double_linked_list_is_empty did not return a value")?
            }
            // DoubleLinkedList.clear() -> void
            tyrus_core::algorithm::DOUBLE_LINKED_LIST_CLEAR_TARGET => {
                if args.len() != 1 {
                    return Err("error: `clear` expects 0 arguments".into());
                }
                let list = self.emit_expr(&args[0])?;
                let fn_val =
                    self.declare_libc_fn("tyrus_double_linked_list_clear", &[pointer.into()], None);
                self.builder
                    .build_call(fn_val, &[list.into()], "dll.clear")
                    .map_err(|e| e.to_string())?;
                self.context.i32_type().const_int(0, false).into()
            }
            // Trie.insert(word) -> void
            tyrus_core::algorithm::TRIE_INSERT_TARGET => {
                if args.len() != 2 {
                    return Err("error: `insert` expects 1 argument".into());
                }
                let trie = self.emit_expr(&args[0])?;
                let word = self.emit_expr(&args[1])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_trie_insert",
                    &[pointer.into(), pointer.into()],
                    None,
                );
                self.builder
                    .build_call(fn_val, &[trie.into(), word.into()], "trie.insert")
                    .map_err(|e| e.to_string())?;
                self.context.i32_type().const_int(0, false).into()
            }
            // Trie.search(word) -> bool
            tyrus_core::algorithm::TRIE_SEARCH_TARGET => {
                if args.len() != 2 {
                    return Err("error: `search` expects 1 argument".into());
                }
                let trie = self.emit_expr(&args[0])?;
                let word = self.emit_expr(&args[1])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_trie_search",
                    &[pointer.into(), pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[trie.into(), word.into()], "trie.search")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: trie_search did not return a value")?
            }
            // Trie.startsWith(prefix) -> bool
            tyrus_core::algorithm::TRIE_STARTS_WITH_TARGET => {
                if args.len() != 2 {
                    return Err("error: `startsWith` expects 1 argument".into());
                }
                let trie = self.emit_expr(&args[0])?;
                let prefix = self.emit_expr(&args[1])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_trie_starts_with",
                    &[pointer.into(), pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[trie.into(), prefix.into()], "trie.starts_with")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: trie_starts_with did not return a value")?
            }
            // Trie.len() -> usize
            tyrus_core::algorithm::TRIE_LEN_TARGET => {
                if args.len() != 1 {
                    return Err("error: `len` expects 0 arguments".into());
                }
                let trie = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_trie_len",
                    &[pointer.into()],
                    Some(self.usize_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[trie.into()], "trie.len")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: trie_len did not return a value")?
            }
            // Trie.isEmpty() -> bool
            tyrus_core::algorithm::TRIE_IS_EMPTY_TARGET => {
                if args.len() != 1 {
                    return Err("error: `isEmpty` expects 0 arguments".into());
                }
                let trie = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_trie_is_empty",
                    &[pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[trie.into()], "trie.is_empty")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: trie_is_empty did not return a value")?
            }
            // Trie.clear() -> void
            tyrus_core::algorithm::TRIE_CLEAR_TARGET => {
                if args.len() != 1 {
                    return Err("error: `clear` expects 0 arguments".into());
                }
                let trie = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn("tyrus_trie_clear", &[pointer.into()], None);
                self.builder
                    .build_call(fn_val, &[trie.into()], "trie.clear")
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
        let result = phi.as_basic_value();
        self.record_owned_native_result_with(
            result,
            Type::Optional(Box::new(element_type.clone())),
            crate::ReleasePlan::Value,
        );
        Ok(result)
    }

    /// Emits an `extern "C"` comparator function for an ordered element type.
    ///
    /// The function signature is `fn(*const u8, *const u8) -> i32`:
    /// - returns > 0 if a > b
    /// - returns < 0 if a < b
    /// - returns 0 if a == b
    ///
    /// The function is cached per element type in the current module so that
    /// BinaryHeap, the balanced trees and other ordered containers share it.
    fn emit_ordered_comparator(
        &mut self,
        element_type: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let i8_ptr = self.context.ptr_type(inkwell::AddressSpace::default());
        let i32_type = self.context.i32_type();

        let fn_name = format!("__tyrus_cmp_{}", element_type);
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
            Type::Str => {
                let strcmp = self.declare_libc_fn(
                    "strcmp",
                    &[i8_ptr.into(), i8_ptr.into()],
                    Some(i32_type.into()),
                );
                self.builder
                    .build_call(strcmp, &[a_val.into(), b_val.into()], "cmp")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value()
            }
            _ => {
                return Err(format!(
                    "error: ordered container does not support element type `{element_type}`"
                ));
            }
        };

        self.builder
            .build_return(Some(&cmp_result))
            .map_err(|e| e.to_string())?;

        Ok(function.as_global_value().as_pointer_value().into())
    }
}
