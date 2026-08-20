//! Codegen helpers for `tyrus:algorithm` native type method calls.

use super::*;

impl<'ctx> Codegen<'ctx> {
    fn emit_path_array_argument(
        &mut self,
        expr: &Expr,
        ty: &Type,
        name: &str,
    ) -> Result<(BasicValueEnum<'ctx>, BasicValueEnum<'ctx>), String> {
        let array = self.emit_expr_as(expr, ty)?.into_struct_value();
        let data = self
            .builder
            .build_extract_value(array, 0, &format!("{name}.data"))
            .map_err(|e| e.to_string())?;
        let length = self
            .builder
            .build_extract_value(array, 1, &format!("{name}.length"))
            .map_err(|e| e.to_string())?;
        Ok((data, length))
    }

    fn emit_path_result_optional(
        &mut self,
        result: PointerValue<'ctx>,
        name: &str,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let path_ty = Type::Tuple(vec![Type::Array(Box::new(Type::Usize)), Type::I32]);
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or_else(|| "error: path result is not inside a function".to_string())?;
        let present = self
            .context
            .append_basic_block(function, &format!("{name}.present"));
        let absent = self
            .context
            .append_basic_block(function, &format!("{name}.absent"));
        let merge = self
            .context
            .append_basic_block(function, &format!("{name}.merge"));
        let is_present = self
            .builder
            .build_is_not_null(result, &format!("{name}.present"))
            .map_err(|e| e.to_string())?;
        self.builder
            .build_conditional_branch(is_present, present, absent)
            .map_err(|e| e.to_string())?;

        self.builder.position_at_end(absent);
        let null = pointer.const_null();
        self.builder
            .build_unconditional_branch(merge)
            .map_err(|e| e.to_string())?;
        let absent_end = self.builder.get_insert_block().unwrap();

        self.builder.position_at_end(present);
        let loaded = self
            .builder
            .build_load(self.llvm_type(&path_ty), result, &format!("{name}.value"))
            .map_err(|e| e.to_string())?;
        let boxed = self.emit_optional_box(loaded, &path_ty)?;
        let free = self.declare_libc_fn("free", &[pointer.into()], None);
        self.builder
            .build_call(free, &[result.into()], &format!("{name}.free"))
            .map_err(|e| e.to_string())?;
        self.builder
            .build_unconditional_branch(merge)
            .map_err(|e| e.to_string())?;
        let present_end = self.builder.get_insert_block().unwrap();

        self.builder.position_at_end(merge);
        let phi = self
            .builder
            .build_phi(pointer, &format!("{name}.optional"))
            .map_err(|e| e.to_string())?;
        phi.add_incoming(&[(&null, absent_end), (&boxed, present_end)]);
        let value = phi.as_basic_value();
        self.record_owned_native_result_with(
            value,
            Type::Optional(Box::new(path_ty)),
            crate::ReleasePlan::Box(Box::new(crate::ReleasePlan::Deep)),
        );
        Ok(value)
    }

    fn emit_optional_array_result(
        &mut self,
        result: PointerValue<'ctx>,
        element: Type,
        name: &str,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let array_ty = Type::Array(Box::new(element));
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("error: optional graph result is not inside a function")?;
        let present = self
            .context
            .append_basic_block(function, &format!("{name}.present"));
        let absent = self
            .context
            .append_basic_block(function, &format!("{name}.absent"));
        let merge = self
            .context
            .append_basic_block(function, &format!("{name}.merge"));
        let is_present = self
            .builder
            .build_is_not_null(result, &format!("{name}.present"))
            .map_err(|e| e.to_string())?;
        self.builder
            .build_conditional_branch(is_present, present, absent)
            .map_err(|e| e.to_string())?;
        self.builder.position_at_end(absent);
        let null = pointer.const_null();
        self.builder
            .build_unconditional_branch(merge)
            .map_err(|e| e.to_string())?;
        let absent_end = self.builder.get_insert_block().unwrap();
        self.builder.position_at_end(present);
        let loaded = self
            .builder
            .build_load(self.llvm_type(&array_ty), result, &format!("{name}.value"))
            .map_err(|e| e.to_string())?;
        let boxed = self.emit_optional_box(loaded, &array_ty)?;
        let free = self.declare_libc_fn("free", &[pointer.into()], None);
        self.builder
            .build_call(free, &[result.into()], &format!("{name}.free"))
            .map_err(|e| e.to_string())?;
        self.builder
            .build_unconditional_branch(merge)
            .map_err(|e| e.to_string())?;
        let present_end = self.builder.get_insert_block().unwrap();
        self.builder.position_at_end(merge);
        let phi = self
            .builder
            .build_phi(pointer, &format!("{name}.optional"))
            .map_err(|e| e.to_string())?;
        phi.add_incoming(&[(&null, absent_end), (&boxed, present_end)]);
        let value = phi.as_basic_value();
        self.record_owned_native_result_with(
            value,
            Type::Optional(Box::new(array_ty)),
            crate::ReleasePlan::Box(Box::new(crate::ReleasePlan::Deep)),
        );
        Ok(value)
    }

    fn emit_topological_kahn_info_call(
        &mut self,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let result_ty = Type::Named("TopologicalSortKahnInfo".to_string());
        let output = self
            .builder
            .build_alloca(self.llvm_type(&result_ty), "topological.kahn.info.output")
            .map_err(|e| e.to_string())?;
        self.builder
            .build_store(output, self.llvm_type(&result_ty).const_zero())
            .map_err(|e| e.to_string())?;
        let input_ty = self
            .expr_type_hint(&args[0])
            .ok_or("error: cannot infer topological input type")?;
        let graph_input = matches!(transparent_codegen_type(&input_ty), Type::Graph(_, _));
        let (name, params, call_args) = if graph_input {
            (
                "tyrus_algorithm_topological_sort_kahn_info_graph",
                vec![pointer.into(), pointer.into()],
                vec![self.emit_expr_as(&args[0], &input_ty)?, output.into()],
            )
        } else {
            let (data, length) =
                self.emit_path_array_argument(&args[0], &input_ty, "topological.kahn.info.input")?;
            (
                "tyrus_algorithm_topological_sort_kahn_info",
                vec![pointer.into(), self.usize_type().into(), pointer.into()],
                vec![data, length, output.into()],
            )
        };
        let function = self.declare_libc_fn(name, &params, None);
        let metadata: Vec<BasicMetadataValueEnum<'ctx>> =
            call_args.into_iter().map(Into::into).collect();
        self.builder
            .build_call(function, &metadata, "topological.kahn.info.call")
            .map_err(|e| e.to_string())?;
        let result = self
            .builder
            .build_load(
                self.llvm_type(&result_ty),
                output,
                "topological.kahn.info.result",
            )
            .map_err(|e| e.to_string())?;
        self.record_owned_native_result(result, result_ty);
        Ok(result)
    }

    fn emit_topological_dfs_info_call(
        &mut self,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let result_ty = Type::Named("TopologicalSortDfsInfo".to_string());
        let output = self
            .builder
            .build_alloca(self.llvm_type(&result_ty), "topological.dfs.info.output")
            .map_err(|e| e.to_string())?;
        self.builder
            .build_store(output, self.llvm_type(&result_ty).const_zero())
            .map_err(|e| e.to_string())?;
        let input_ty = self
            .expr_type_hint(&args[0])
            .ok_or("error: cannot infer topological input type")?;
        if matches!(transparent_codegen_type(&input_ty), Type::Graph(_, _)) {
            return Err("error: topologicalSortDfsInfo Graph input is not implemented yet".into());
        }
        let (data, length) =
            self.emit_path_array_argument(&args[0], &input_ty, "topological.dfs.info.input")?;
        let function = self.declare_libc_fn(
            "tyrus_algorithm_topological_sort_dfs_info",
            &[pointer.into(), self.usize_type().into(), pointer.into()],
            None,
        );
        self.builder
            .build_call(
                function,
                &[data.into(), length.into(), output.into()],
                "topological.dfs.info.call",
            )
            .map_err(|e| e.to_string())?;
        let result = self
            .builder
            .build_load(
                self.llvm_type(&result_ty),
                output,
                "topological.dfs.info.result",
            )
            .map_err(|e| e.to_string())?;
        self.record_owned_native_result(result, result_ty);
        Ok(result)
    }

    fn emit_scc_info_call(
        &mut self,
        target: &str,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let (name, result_ty) = match target {
            tyrus_core::algorithm::TARJAN_SCC_INFO_TARGET => (
                "tyrus_algorithm_tarjan_scc_info",
                Type::Named("TarjanSccInfo".to_string()),
            ),
            tyrus_core::algorithm::KOSARAJU_SCC_INFO_TARGET => (
                "tyrus_algorithm_kosaraju_scc_info",
                Type::Named("KosarajuSccInfo".to_string()),
            ),
            _ => return Err("error: unknown SCC info algorithm".into()),
        };
        let output = self
            .builder
            .build_alloca(self.llvm_type(&result_ty), "scc.info.output")
            .map_err(|e| e.to_string())?;
        self.builder
            .build_store(output, self.llvm_type(&result_ty).const_zero())
            .map_err(|e| e.to_string())?;
        let input_ty = self
            .expr_type_hint(&args[0])
            .ok_or("error: cannot infer SCC input type")?;
        if matches!(transparent_codegen_type(&input_ty), Type::Graph(_, _)) {
            return Err("error: SCC info Graph input is not implemented yet".into());
        }
        let (data, length) =
            self.emit_path_array_argument(&args[0], &input_ty, "scc.info.input")?;
        let function = self.declare_libc_fn(
            name,
            &[pointer.into(), self.usize_type().into(), pointer.into()],
            None,
        );
        self.builder
            .build_call(
                function,
                &[data.into(), length.into(), output.into()],
                "scc.info.call",
            )
            .map_err(|e| e.to_string())?;
        let result = self
            .builder
            .build_load(self.llvm_type(&result_ty), output, "scc.info.result")
            .map_err(|e| e.to_string())?;
        self.record_owned_native_result(result, result_ty);
        Ok(result)
    }

    fn emit_euler_info_call(
        &mut self,
        target: &str,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let (name, result_ty) = match target {
            tyrus_core::algorithm::FLEURY_EULERIAN_INFO_TARGET => (
                "tyrus_algorithm_fleury_eulerian_info",
                Type::Named("FleuryEulerianInfo".to_string()),
            ),
            tyrus_core::algorithm::HIERHOLZER_EULERIAN_INFO_TARGET => (
                "tyrus_algorithm_hierholzer_eulerian_info",
                Type::Named("HierholzerEulerianInfo".to_string()),
            ),
            _ => return Err("error: unknown Eulerian info algorithm".into()),
        };
        let output = self
            .builder
            .build_alloca(self.llvm_type(&result_ty), "euler.info.output")
            .map_err(|e| e.to_string())?;
        self.builder
            .build_store(output, self.llvm_type(&result_ty).const_zero())
            .map_err(|e| e.to_string())?;
        let input_ty = self
            .expr_type_hint(&args[0])
            .ok_or("error: cannot infer Eulerian input type")?;
        let graph_input = matches!(transparent_codegen_type(&input_ty), Type::Graph(_, _));
        let (name, params, call_args) = if graph_input {
            (
                format!("{name}_graph"),
                vec![pointer.into(), pointer.into()],
                vec![self.emit_expr(&args[0])?, output.into()],
            )
        } else {
            let (data, length) =
                self.emit_path_array_argument(&args[0], &input_ty, "euler.info.input")?;
            (
                name.to_string(),
                vec![pointer.into(), self.usize_type().into(), pointer.into()],
                vec![data, length, output.into()],
            )
        };
        let function = self.declare_libc_fn(&name, &params, None);
        let metadata: Vec<BasicMetadataValueEnum<'ctx>> =
            call_args.into_iter().map(Into::into).collect();
        self.builder
            .build_call(function, &metadata, "euler.info.call")
            .map_err(|e| e.to_string())?;
        let result = self
            .builder
            .build_load(self.llvm_type(&result_ty), output, "euler.info.result")
            .map_err(|e| e.to_string())?;
        self.record_owned_native_result(result, result_ty);
        Ok(result)
    }

    fn emit_connectivity_info_call(
        &mut self,
        target: &str,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let (name, result_ty) = match target {
            tyrus_core::algorithm::FIND_BRIDGES_INFO_TARGET => (
                "tyrus_algorithm_find_bridges_info",
                Type::Named("FindBridgesInfo".to_string()),
            ),
            tyrus_core::algorithm::FIND_CUT_VERTICES_INFO_TARGET => (
                "tyrus_algorithm_find_cut_vertices_info",
                Type::Named("FindCutVerticesInfo".to_string()),
            ),
            tyrus_core::algorithm::BICONNECTED_COMPONENTS_INFO_TARGET => (
                "tyrus_algorithm_biconnected_components_info",
                Type::Named("BiconnectedComponentsInfo".to_string()),
            ),
            _ => return Err("error: unknown connectivity info algorithm".into()),
        };
        let output = self
            .builder
            .build_alloca(self.llvm_type(&result_ty), "connectivity.info.output")
            .map_err(|e| e.to_string())?;
        self.builder
            .build_store(output, self.llvm_type(&result_ty).const_zero())
            .map_err(|e| e.to_string())?;
        let input_ty = self
            .expr_type_hint(&args[0])
            .ok_or("error: cannot infer connectivity input type")?;
        let graph_input = matches!(transparent_codegen_type(&input_ty), Type::Graph(_, _));
        let (name, params, call_args) = if graph_input {
            (
                format!("{name}_graph"),
                vec![pointer.into(), pointer.into()],
                vec![self.emit_expr(&args[0])?, output.into()],
            )
        } else {
            let (data, length) =
                self.emit_path_array_argument(&args[0], &input_ty, "connectivity.info.input")?;
            (
                name.to_string(),
                vec![pointer.into(), self.usize_type().into(), pointer.into()],
                vec![data, length, output.into()],
            )
        };
        let function = self.declare_libc_fn(&name, &params, None);
        let metadata: Vec<BasicMetadataValueEnum<'ctx>> =
            call_args.into_iter().map(Into::into).collect();
        self.builder
            .build_call(function, &metadata, "connectivity.info.call")
            .map_err(|e| e.to_string())?;
        let result = self
            .builder
            .build_load(
                self.llvm_type(&result_ty),
                output,
                "connectivity.info.result",
            )
            .map_err(|e| e.to_string())?;
        self.record_owned_native_result(result, result_ty);
        Ok(result)
    }

    fn emit_structure_algorithm_call(
        &mut self,
        target: &str,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let input_ty = self
            .expr_type_hint(&args[0])
            .ok_or("error: cannot infer graph structure input type")?;
        let graph_input = matches!(transparent_codegen_type(&input_ty), Type::Graph(_, _));
        let usize_array = Type::Array(Box::new(Type::Usize));
        let pair_array = Type::Array(Box::new(Type::Tuple(vec![Type::Usize, Type::Usize])));
        let nested_usize = Type::Array(Box::new(usize_array.clone()));
        let nested_pairs = Type::Array(Box::new(pair_array.clone()));
        let optional = matches!(
            target,
            tyrus_core::algorithm::TOPOLOGICAL_KAHN_TARGET
                | tyrus_core::algorithm::TOPOLOGICAL_DFS_TARGET
                | tyrus_core::algorithm::FLEURY_EULERIAN_TARGET
                | tyrus_core::algorithm::HIERHOLZER_EULERIAN_TARGET
        );
        let (element, result_ty) = match target {
            tyrus_core::algorithm::TARJAN_SCC_TARGET
            | tyrus_core::algorithm::KOSARAJU_SCC_TARGET => (usize_array.clone(), nested_usize),
            tyrus_core::algorithm::BICONNECTED_COMPONENTS_TARGET => {
                (pair_array.clone(), nested_pairs)
            }
            tyrus_core::algorithm::FIND_BRIDGES_TARGET
            | tyrus_core::algorithm::EDMONDS_BLOSSOM_TARGET => {
                (Type::Tuple(vec![Type::Usize, Type::Usize]), pair_array)
            }
            tyrus_core::algorithm::FIND_CUT_VERTICES_TARGET => (Type::Usize, usize_array),
            _ => (Type::Usize, usize_array),
        };
        let graph = if graph_input {
            Some(self.emit_expr(&args[0])?)
        } else {
            None
        };
        let mut output = None;
        let (name, params, call_args) = if optional {
            let name = match target {
                tyrus_core::algorithm::TOPOLOGICAL_KAHN_TARGET => {
                    "tyrus_algorithm_topological_sort_kahn"
                }
                tyrus_core::algorithm::TOPOLOGICAL_DFS_TARGET => {
                    "tyrus_algorithm_topological_sort_dfs"
                }
                tyrus_core::algorithm::FLEURY_EULERIAN_TARGET => "tyrus_algorithm_fleury_eulerian",
                _ => "tyrus_algorithm_hierholzer_eulerian",
            };
            if graph_input {
                (
                    format!("{name}_graph"),
                    vec![pointer.into()],
                    vec![graph.unwrap()],
                )
            } else {
                let (data, length) =
                    self.emit_path_array_argument(&args[0], &input_ty, "structure.input")?;
                (
                    name.to_string(),
                    vec![pointer.into(), self.usize_type().into()],
                    vec![data, length],
                )
            }
        } else {
            let output_ptr = self
                .builder
                .build_alloca(self.llvm_type(&result_ty), "structure.output")
                .map_err(|e| e.to_string())?;
            output = Some(output_ptr);
            let name = match target {
                tyrus_core::algorithm::TARJAN_SCC_TARGET => "tyrus_algorithm_tarjan_scc",
                tyrus_core::algorithm::KOSARAJU_SCC_TARGET => "tyrus_algorithm_kosaraju_scc",
                tyrus_core::algorithm::FIND_BRIDGES_TARGET => "tyrus_algorithm_find_bridges",
                tyrus_core::algorithm::FIND_CUT_VERTICES_TARGET => {
                    "tyrus_algorithm_find_cut_vertices"
                }
                tyrus_core::algorithm::BICONNECTED_COMPONENTS_TARGET => {
                    "tyrus_algorithm_biconnected_components"
                }
                _ => "tyrus_algorithm_edmonds_blossom",
            };
            if graph_input {
                (
                    format!("{name}_graph"),
                    vec![pointer.into(), pointer.into()],
                    vec![graph.unwrap(), output_ptr.into()],
                )
            } else {
                let (data, length) =
                    self.emit_path_array_argument(&args[0], &input_ty, "structure.input")?;
                (
                    name.to_string(),
                    vec![pointer.into(), self.usize_type().into(), pointer.into()],
                    vec![data, length, output_ptr.into()],
                )
            }
        };
        let function = self.declare_libc_fn(
            &name,
            &params,
            if optional { Some(pointer.into()) } else { None },
        );
        let metadata: Vec<BasicMetadataValueEnum<'ctx>> =
            call_args.into_iter().map(Into::into).collect();
        let call = self
            .builder
            .build_call(function, &metadata, "structure.call")
            .map_err(|e| e.to_string())?;
        if optional {
            return self.emit_optional_array_result(
                call.try_as_basic_value()
                    .basic()
                    .ok_or("error: optional structure algorithm returned no value")?
                    .into_pointer_value(),
                element,
                "structure.optional",
            );
        }
        let value = self
            .builder
            .build_load(
                self.llvm_type(&result_ty),
                output.unwrap(),
                "structure.result",
            )
            .map_err(|e| e.to_string())?;
        self.record_owned_native_result(value, result_ty);
        Ok(value)
    }

    fn emit_matching_info_call(
        &mut self,
        target: &str,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let (base, result_ty, graph_supported) = match target {
            tyrus_core::algorithm::EDMONDS_BLOSSOM_INFO_TARGET => (
                "tyrus_algorithm_edmonds_blossom_info",
                Type::Named("EdmondsBlossomInfo".to_string()),
                true,
            ),
            tyrus_core::algorithm::HUNGARIAN_INFO_TARGET => (
                "tyrus_algorithm_hungarian_info",
                Type::Named("HungarianInfo".to_string()),
                false,
            ),
            _ => return Err("error: unknown matching info algorithm".into()),
        };
        let output = self
            .builder
            .build_alloca(self.llvm_type(&result_ty), "matching.info.output")
            .map_err(|e| e.to_string())?;
        self.builder
            .build_store(output, self.llvm_type(&result_ty).const_zero())
            .map_err(|e| e.to_string())?;
        let input_ty = self
            .expr_type_hint(&args[0])
            .ok_or("error: cannot infer matching input type")?;
        let graph = matches!(transparent_codegen_type(&input_ty), Type::Graph(_, _));
        if graph && !graph_supported {
            return Err("error: hungarianInfo Graph input is not supported".into());
        }
        let (name, params, call_args) = if graph {
            (
                format!("{base}_graph"),
                vec![pointer.into(), pointer.into()],
                vec![self.emit_expr(&args[0])?, output.into()],
            )
        } else {
            let (data, length) =
                self.emit_path_array_argument(&args[0], &input_ty, "matching.info.input")?;
            (
                base.to_string(),
                vec![pointer.into(), self.usize_type().into(), pointer.into()],
                vec![data, length, output.into()],
            )
        };
        let function = self.declare_libc_fn(&name, &params, None);
        let values: Vec<BasicMetadataValueEnum<'ctx>> =
            call_args.into_iter().map(Into::into).collect();
        self.builder
            .build_call(function, &values, "matching.info.call")
            .map_err(|e| e.to_string())?;
        let result = self
            .builder
            .build_load(self.llvm_type(&result_ty), output, "matching.info.result")
            .map_err(|e| e.to_string())?;
        self.record_owned_native_result(result, result_ty);
        Ok(result)
    }

    fn emit_hungarian_algorithm_call(
        &mut self,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let matrix_ty = Type::Array(Box::new(Type::Array(Box::new(Type::I32))));
        let pair_ty = Type::Array(Box::new(Type::Tuple(vec![Type::Usize, Type::Usize])));
        let result_ty = Type::Tuple(vec![Type::I32, pair_ty.clone()]);
        let (data, length) =
            self.emit_path_array_argument(&args[0], &matrix_ty, "hungarian.input")?;
        let cost = self
            .builder
            .build_alloca(self.llvm_type(&Type::I32), "hungarian.cost")
            .map_err(|e| e.to_string())?;
        let pairs = self
            .builder
            .build_alloca(self.llvm_type(&pair_ty), "hungarian.pairs")
            .map_err(|e| e.to_string())?;
        let function = self.declare_libc_fn(
            "tyrus_algorithm_hungarian",
            &[
                pointer.into(),
                self.usize_type().into(),
                pointer.into(),
                pointer.into(),
            ],
            None,
        );
        let metadata: Vec<BasicMetadataValueEnum<'ctx>> =
            vec![data, length, cost.into(), pairs.into()]
                .into_iter()
                .map(Into::into)
                .collect();
        self.builder
            .build_call(function, &metadata, "hungarian.call")
            .map_err(|e| e.to_string())?;
        let value = self
            .builder
            .build_load(self.llvm_type(&Type::I32), cost, "hungarian.cost.result")
            .map_err(|e| e.to_string())?;
        let matching = self
            .builder
            .build_load(self.llvm_type(&pair_ty), pairs, "hungarian.pairs.result")
            .map_err(|e| e.to_string())?;
        let tuple = self.llvm_type(&result_ty).into_struct_type().const_zero();
        let tuple = self
            .builder
            .build_insert_value(tuple, value, 0, "hungarian.result.cost")
            .map_err(|e| e.to_string())?;
        let result = self
            .builder
            .build_insert_value(tuple, matching, 1, "hungarian.result.pairs")
            .map_err(|e| e.to_string())?
            .into_struct_value()
            .into();
        self.record_owned_native_result(result, result_ty);
        Ok(result)
    }

    fn emit_algorithm_error_guard(&mut self) -> Result<(), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let taken_ty = self
            .context
            .struct_type(&[pointer.into(), pointer.into()], false);
        let slot = self
            .builder
            .build_alloca(taken_ty, "algorithm.error.taken")
            .map_err(|e| e.to_string())?;
        self.builder
            .build_store(slot, taken_ty.const_zero())
            .map_err(|e| e.to_string())?;
        let take = self.declare_libc_fn("tyrus_algorithm_take_error", &[pointer.into()], None);
        self.builder
            .build_call(take, &[slot.into()], "algorithm.error.take")
            .map_err(|e| e.to_string())?;
        let code_field = self
            .builder
            .build_struct_gep(taken_ty, slot, 0, "algorithm.error.code.field")
            .map_err(|e| e.to_string())?;
        let code = self
            .builder
            .build_load(pointer, code_field, "algorithm.error.code")
            .map_err(|e| e.to_string())?
            .into_pointer_value();
        let failed = self
            .builder
            .build_is_not_null(code, "algorithm.error.present")
            .map_err(|e| e.to_string())?;
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or_else(|| "error: algorithm call is not inside a function".to_string())?;
        let failure = self.context.append_basic_block(function, "algorithm.error");
        let success = self.context.append_basic_block(function, "algorithm.ok");
        self.builder
            .build_conditional_branch(failed, failure, success)
            .map_err(|e| e.to_string())?;
        self.builder.position_at_end(failure);
        let message_field = self
            .builder
            .build_struct_gep(taken_ty, slot, 1, "algorithm.error.message.field")
            .map_err(|e| e.to_string())?;
        let message = self
            .builder
            .build_load(pointer, message_field, "algorithm.error.message")
            .map_err(|e| e.to_string())?;
        let error_ty = Type::Named("AlgorithmError".to_string());
        let error = self
            .builder
            .build_insert_value(
                self.llvm_type(&error_ty).into_struct_type().const_zero(),
                code,
                0,
                "algorithm.error.value.code",
            )
            .map_err(|e| e.to_string())?;
        let error = self
            .builder
            .build_insert_value(error, message, 1, "algorithm.error.value.message")
            .map_err(|e| e.to_string())?;
        let async_throw = self
            .async_results
            .last()
            .copied()
            .map(|promise| (promise, message));
        self.emit_recoverable_runtime_error_cleanups()?;
        self.emit_throw_value_in_async(
            error.into_struct_value().into(),
            super::statements::ThrownValue::Other,
            function,
            async_throw,
            self.context.bool_type().const_zero(),
        )?;
        self.builder.position_at_end(success);
        Ok(())
    }

    fn emit_mst_algorithm_call(
        &mut self,
        target: &str,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let edge_ty = Type::Array(Box::new(Type::Tuple(vec![
            Type::Usize,
            Type::Usize,
            Type::I32,
        ])));
        let input_ty = self
            .expr_type_hint(&args[0])
            .ok_or("error: cannot infer MST input type")?;
        let graph_input = matches!(transparent_codegen_type(&input_ty), Type::Graph(_, _));
        let result_ty = match target {
            tyrus_core::algorithm::KRUSKAL_INFO_TARGET => Type::Named("KruskalInfo".to_string()),
            tyrus_core::algorithm::PRIM_INFO_TARGET => Type::Named("PrimInfo".to_string()),
            tyrus_core::algorithm::BORUVKA_INFO_TARGET => Type::Named("BoruvkaInfo".to_string()),
            tyrus_core::algorithm::STEINER_TREE_INFO_TARGET => {
                Type::Named("SteinerTreeInfo".to_string())
            }
            _ => edge_ty.clone(),
        };
        let output = self
            .builder
            .build_alloca(self.llvm_type(&result_ty), "mst.output")
            .map_err(|e| e.to_string())?;
        self.builder
            .build_store(output, self.llvm_type(&result_ty).const_zero())
            .map_err(|e| e.to_string())?;
        let edge_stride =
            self.type_size(&Type::Tuple(vec![Type::Usize, Type::Usize, Type::I32]))?;
        let (runtime_name, params, call_args) = match target {
            tyrus_core::algorithm::KRUSKAL_TARGET
            | tyrus_core::algorithm::KRUSKAL_INFO_TARGET
            | tyrus_core::algorithm::BORUVKA_TARGET
            | tyrus_core::algorithm::BORUVKA_INFO_TARGET => {
                if args.len() != 2 {
                    return Err("error: MST edge algorithm expects 2 arguments".into());
                }
                let vertices = self.emit_expr_as(&args[1], &Type::Usize)?;
                let name = match target {
                    tyrus_core::algorithm::KRUSKAL_TARGET => "tyrus_algorithm_kruskal",
                    tyrus_core::algorithm::KRUSKAL_INFO_TARGET => "tyrus_algorithm_kruskal_info",
                    tyrus_core::algorithm::BORUVKA_TARGET => "tyrus_algorithm_boruvka",
                    _ => "tyrus_algorithm_boruvka_info",
                };
                if graph_input {
                    let graph = self.emit_expr_as(&args[0], &input_ty)?;
                    (
                        format!("{name}_graph"),
                        vec![pointer.into(), self.usize_type().into(), pointer.into()],
                        vec![graph, vertices.into(), output.into()],
                    )
                } else {
                    let (data, length) =
                        self.emit_path_array_argument(&args[0], &edge_ty, "mst.edges")?;
                    (
                        name.to_string(),
                        vec![
                            pointer.into(),
                            self.usize_type().into(),
                            self.usize_type().into(),
                            self.usize_type().into(),
                            pointer.into(),
                        ],
                        vec![
                            data,
                            length,
                            edge_stride.into(),
                            vertices.into(),
                            output.into(),
                        ],
                    )
                }
            }
            tyrus_core::algorithm::PRIM_TARGET | tyrus_core::algorithm::PRIM_INFO_TARGET => {
                if args.len() != 2 {
                    return Err("error: `prim` expects 2 arguments".into());
                }
                let weighted_ty = Type::Array(Box::new(Type::Array(Box::new(Type::Tuple(vec![
                    Type::Usize,
                    Type::I32,
                ])))));
                let origin = self.emit_expr_as(&args[1], &Type::Usize)?;
                let name = if target == tyrus_core::algorithm::PRIM_TARGET {
                    "tyrus_algorithm_prim"
                } else {
                    "tyrus_algorithm_prim_info"
                };
                if graph_input {
                    let graph = self.emit_expr_as(&args[0], &input_ty)?;
                    (
                        format!("{name}_graph"),
                        vec![pointer.into(), self.usize_type().into(), pointer.into()],
                        vec![graph, origin.into(), output.into()],
                    )
                } else {
                    let (data, length) =
                        self.emit_path_array_argument(&args[0], &weighted_ty, "mst.adjacency")?;
                    (
                        name.to_string(),
                        vec![
                            pointer.into(),
                            self.usize_type().into(),
                            self.usize_type().into(),
                            self.usize_type().into(),
                            pointer.into(),
                        ],
                        vec![
                            data,
                            length,
                            self.type_size(&Type::Tuple(vec![Type::Usize, Type::I32]))?
                                .into(),
                            origin.into(),
                            output.into(),
                        ],
                    )
                }
            }
            tyrus_core::algorithm::STEINER_TREE_TARGET
            | tyrus_core::algorithm::STEINER_TREE_INFO_TARGET => {
                if args.len() != 3 {
                    return Err("error: `steinerTree` expects 3 arguments".into());
                }
                let vertices = self.emit_expr_as(&args[1], &Type::Usize)?;
                let terminal_ty = Type::Array(Box::new(Type::Usize));
                let (terminals, terminal_count) =
                    self.emit_path_array_argument(&args[2], &terminal_ty, "mst.terminals")?;
                let name = if target == tyrus_core::algorithm::STEINER_TREE_TARGET {
                    "tyrus_algorithm_steiner_tree"
                } else {
                    "tyrus_algorithm_steiner_tree_info"
                };
                if graph_input {
                    let graph = self.emit_expr_as(&args[0], &input_ty)?;
                    (
                        format!("{name}_graph"),
                        vec![
                            pointer.into(),
                            self.usize_type().into(),
                            pointer.into(),
                            self.usize_type().into(),
                            pointer.into(),
                        ],
                        vec![
                            graph,
                            vertices.into(),
                            terminals,
                            terminal_count,
                            output.into(),
                        ],
                    )
                } else {
                    let (data, length) =
                        self.emit_path_array_argument(&args[0], &edge_ty, "mst.edges")?;
                    (
                        name.to_string(),
                        vec![
                            pointer.into(),
                            self.usize_type().into(),
                            self.usize_type().into(),
                            self.usize_type().into(),
                            pointer.into(),
                            self.usize_type().into(),
                            pointer.into(),
                        ],
                        vec![
                            data,
                            length,
                            edge_stride.into(),
                            vertices.into(),
                            terminals,
                            terminal_count,
                            output.into(),
                        ],
                    )
                }
            }
            _ => return Err("error: unknown MST algorithm".into()),
        };
        let function = self.declare_libc_fn(&runtime_name, &params, None);
        let metadata_args: Vec<BasicMetadataValueEnum<'ctx>> =
            call_args.into_iter().map(Into::into).collect();
        self.builder
            .build_call(function, &metadata_args, "mst.call")
            .map_err(|e| e.to_string())?;
        let value = self
            .builder
            .build_load(self.llvm_type(&result_ty), output, "mst.result")
            .map_err(|e| e.to_string())?;
        self.record_owned_native_result(value, result_ty);
        Ok(value)
    }

    fn emit_flow_algorithm_call(
        &mut self,
        target: &str,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let matrix_ty = Type::Array(Box::new(Type::Array(Box::new(Type::I32))));
        let pair_ty = Type::Array(Box::new(Type::Tuple(vec![Type::Usize, Type::Usize])));
        let triple_ty = Type::Array(Box::new(Type::Tuple(vec![
            Type::Usize,
            Type::Usize,
            Type::I32,
        ])));
        let is_cost = target == tyrus_core::algorithm::MIN_COST_MAX_FLOW_TARGET;
        let is_cut = target == tyrus_core::algorithm::MIN_CUT_TARGET;
        let result_ty = if is_cost {
            Type::Tuple(vec![Type::I32, Type::I32])
        } else if is_cut {
            Type::Tuple(vec![Type::I32, pair_ty.clone()])
        } else {
            Type::Tuple(vec![Type::I32, triple_ty.clone()])
        };
        let value = self
            .builder
            .build_alloca(self.llvm_type(&Type::I32), "flow.value")
            .map_err(|e| e.to_string())?;
        let cost = if is_cost {
            Some(
                self.builder
                    .build_alloca(self.llvm_type(&Type::I32), "flow.cost")
                    .map_err(|e| e.to_string())?,
            )
        } else {
            None
        };
        let output = if is_cost {
            None
        } else {
            Some(
                self.builder
                    .build_alloca(
                        self.llvm_type(if is_cut { &pair_ty } else { &triple_ty }),
                        "flow.edges",
                    )
                    .map_err(|e| e.to_string())?,
            )
        };
        let (name, params, call_args) = if is_cost {
            let edge_input = Type::Array(Box::new(Type::Tuple(vec![
                Type::Usize,
                Type::Usize,
                Type::I32,
                Type::I32,
            ])));
            let (data, length) =
                self.emit_path_array_argument(&args[0], &edge_input, "flow.edges.input")?;
            (
                "tyrus_algorithm_min_cost_max_flow",
                vec![
                    pointer.into(),
                    self.usize_type().into(),
                    self.usize_type().into(),
                    self.usize_type().into(),
                    self.usize_type().into(),
                    self.usize_type().into(),
                    pointer.into(),
                    pointer.into(),
                ],
                vec![
                    data,
                    length,
                    self.type_size(&Type::Tuple(vec![
                        Type::Usize,
                        Type::Usize,
                        Type::I32,
                        Type::I32,
                    ]))?
                    .into(),
                    self.emit_expr_as(&args[1], &Type::Usize)?,
                    self.emit_expr_as(&args[2], &Type::Usize)?,
                    self.emit_expr_as(&args[3], &Type::Usize)?,
                    value.into(),
                    cost.unwrap().into(),
                ],
            )
        } else {
            let (data, length) =
                self.emit_path_array_argument(&args[0], &matrix_ty, "flow.matrix")?;
            let runtime = match target {
                tyrus_core::algorithm::EDMONDS_KARP_TARGET => "tyrus_algorithm_edmonds_karp",
                tyrus_core::algorithm::DINIC_TARGET => "tyrus_algorithm_dinic",
                tyrus_core::algorithm::PUSH_RELABEL_TARGET => "tyrus_algorithm_push_relabel",
                _ => "tyrus_algorithm_min_cut",
            };
            (
                runtime,
                vec![
                    pointer.into(),
                    self.usize_type().into(),
                    self.usize_type().into(),
                    self.usize_type().into(),
                    pointer.into(),
                    pointer.into(),
                ],
                vec![
                    data,
                    length,
                    self.emit_expr_as(&args[1], &Type::Usize)?,
                    self.emit_expr_as(&args[2], &Type::Usize)?,
                    value.into(),
                    output.unwrap().into(),
                ],
            )
        };
        let function = self.declare_libc_fn(name, &params, None);
        let metadata: Vec<BasicMetadataValueEnum<'ctx>> =
            call_args.into_iter().map(Into::into).collect();
        self.builder
            .build_call(function, &metadata, "flow.call")
            .map_err(|e| e.to_string())?;
        let first = self
            .builder
            .build_load(self.llvm_type(&Type::I32), value, "flow.value.result")
            .map_err(|e| e.to_string())?;
        let tuple = self.llvm_type(&result_ty).into_struct_type().const_zero();
        let tuple = self
            .builder
            .build_insert_value(tuple, first, 0, "flow.result.value")
            .map_err(|e| e.to_string())?;
        let result = if is_cost {
            let second = self
                .builder
                .build_load(
                    self.llvm_type(&Type::I32),
                    cost.unwrap(),
                    "flow.cost.result",
                )
                .map_err(|e| e.to_string())?;
            self.builder
                .build_insert_value(tuple, second, 1, "flow.result.cost")
                .map_err(|e| e.to_string())?
                .into_struct_value()
        } else {
            let edge_value = self
                .builder
                .build_load(
                    self.llvm_type(if is_cut { &pair_ty } else { &triple_ty }),
                    output.unwrap(),
                    "flow.edges.result",
                )
                .map_err(|e| e.to_string())?;
            self.builder
                .build_insert_value(tuple, edge_value, 1, "flow.result.edges")
                .map_err(|e| e.to_string())?
                .into_struct_value()
        };
        let result = result.into();
        self.record_owned_native_result(result, result_ty);
        Ok(result)
    }

    fn emit_flow_info_algorithm_call(
        &mut self,
        target: &str,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let (runtime_name, result_ty) = match target {
            tyrus_core::algorithm::EDMONDS_KARP_INFO_TARGET => (
                "tyrus_algorithm_edmonds_karp_info",
                Type::Named("EdmondsKarpInfo".to_string()),
            ),
            tyrus_core::algorithm::DINIC_INFO_TARGET => (
                "tyrus_algorithm_dinic_info",
                Type::Named("DinicInfo".to_string()),
            ),
            tyrus_core::algorithm::PUSH_RELABEL_INFO_TARGET => (
                "tyrus_algorithm_push_relabel_info",
                Type::Named("PushRelabelInfo".to_string()),
            ),
            tyrus_core::algorithm::MIN_CUT_INFO_TARGET => (
                "tyrus_algorithm_min_cut_info",
                Type::Named("MinCutInfo".to_string()),
            ),
            tyrus_core::algorithm::MIN_COST_MAX_FLOW_INFO_TARGET => (
                "tyrus_algorithm_min_cost_max_flow_info",
                Type::Named("MinCostMaxFlowInfo".to_string()),
            ),
            _ => return Err("error: unknown flow info algorithm".into()),
        };
        let output = self
            .builder
            .build_alloca(self.llvm_type(&result_ty), "flow.info.output")
            .map_err(|e| e.to_string())?;
        self.builder
            .build_store(output, self.llvm_type(&result_ty).const_zero())
            .map_err(|e| e.to_string())?;
        let (params, call_args) = if target == tyrus_core::algorithm::MIN_COST_MAX_FLOW_INFO_TARGET
        {
            let edge_input = Type::Array(Box::new(Type::Tuple(vec![
                Type::Usize,
                Type::Usize,
                Type::I32,
                Type::I32,
            ])));
            let (data, length) =
                self.emit_path_array_argument(&args[0], &edge_input, "flow.info.edges")?;
            (
                vec![
                    pointer.into(),
                    self.usize_type().into(),
                    self.usize_type().into(),
                    self.usize_type().into(),
                    self.usize_type().into(),
                    self.usize_type().into(),
                    pointer.into(),
                ],
                vec![
                    data,
                    length,
                    self.type_size(&Type::Tuple(vec![
                        Type::Usize,
                        Type::Usize,
                        Type::I32,
                        Type::I32,
                    ]))?
                    .into(),
                    self.emit_expr_as(&args[1], &Type::Usize)?,
                    self.emit_expr_as(&args[2], &Type::Usize)?,
                    self.emit_expr_as(&args[3], &Type::Usize)?,
                    output.into(),
                ],
            )
        } else {
            let matrix_ty = Type::Array(Box::new(Type::Array(Box::new(Type::I32))));
            let (data, length) =
                self.emit_path_array_argument(&args[0], &matrix_ty, "flow.info.matrix")?;
            (
                vec![
                    pointer.into(),
                    self.usize_type().into(),
                    self.usize_type().into(),
                    self.usize_type().into(),
                    pointer.into(),
                ],
                vec![
                    data,
                    length,
                    self.emit_expr_as(&args[1], &Type::Usize)?,
                    self.emit_expr_as(&args[2], &Type::Usize)?,
                    output.into(),
                ],
            )
        };
        let function = self.declare_libc_fn(runtime_name, &params, None);
        let metadata: Vec<BasicMetadataValueEnum<'ctx>> =
            call_args.into_iter().map(Into::into).collect();
        self.builder
            .build_call(function, &metadata, "flow.info.call")
            .map_err(|e| e.to_string())?;
        let result = self
            .builder
            .build_load(self.llvm_type(&result_ty), output, "flow.info.result")
            .map_err(|e| e.to_string())?;
        self.record_owned_native_result(result, result_ty);
        Ok(result)
    }

    fn emit_path_algorithm_call(
        &mut self,
        target: &str,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let input_ty = self
            .expr_type_hint(&args[0])
            .ok_or("error: cannot infer graph path input type")?;
        let graph_input = matches!(transparent_codegen_type(&input_ty), Type::Graph(_, _));
        let start = if args.len() > 1 {
            Some(self.emit_expr_as(&args[1], &Type::Usize)?)
        } else {
            None
        };
        let end = if args.len() > 2 {
            Some(self.emit_expr_as(&args[2], &Type::Usize)?)
        } else {
            None
        };
        let (runtime_name, result_ty) = match target {
            tyrus_core::algorithm::IDDFS_TARGET => {
                ("tyrus_algorithm_iddfs", Type::Array(Box::new(Type::Usize)))
            }
            tyrus_core::algorithm::IDDFS_INFO_TARGET => (
                "tyrus_algorithm_iddfs_info",
                Type::Named("IddfsInfo".to_string()),
            ),
            tyrus_core::algorithm::DIJKSTRA_TARGET | tyrus_core::algorithm::A_STAR_TARGET => (
                if target == tyrus_core::algorithm::DIJKSTRA_TARGET {
                    "tyrus_algorithm_dijkstra"
                } else {
                    "tyrus_algorithm_a_star"
                },
                Type::Optional(Box::new(Type::Tuple(vec![
                    Type::Array(Box::new(Type::Usize)),
                    Type::I32,
                ]))),
            ),
            tyrus_core::algorithm::DIJKSTRA_INFO_TARGET => (
                "tyrus_algorithm_dijkstra_info",
                Type::Named("DijkstraInfo".to_string()),
            ),
            tyrus_core::algorithm::A_STAR_INFO_TARGET => (
                "tyrus_algorithm_a_star_info",
                Type::Named("AStarInfo".to_string()),
            ),
            tyrus_core::algorithm::BELLMAN_FORD_TARGET | tyrus_core::algorithm::SPFA_TARGET => (
                if target == tyrus_core::algorithm::BELLMAN_FORD_TARGET {
                    "tyrus_algorithm_bellman_ford"
                } else {
                    "tyrus_algorithm_spfa"
                },
                Type::Tuple(vec![
                    Type::Array(Box::new(Type::I32)),
                    Type::Array(Box::new(Type::Optional(Box::new(Type::Usize)))),
                ]),
            ),
            tyrus_core::algorithm::BELLMAN_FORD_INFO_TARGET => (
                "tyrus_algorithm_bellman_ford_info",
                Type::Named("BellmanFordInfo".to_string()),
            ),
            tyrus_core::algorithm::SPFA_INFO_TARGET => (
                "tyrus_algorithm_spfa_info",
                Type::Named("SpfaInfo".to_string()),
            ),
            tyrus_core::algorithm::FLOYD_WARSHALL_TARGET
            | tyrus_core::algorithm::JOHNSON_TARGET => (
                if target == tyrus_core::algorithm::FLOYD_WARSHALL_TARGET {
                    "tyrus_algorithm_floyd_warshall"
                } else {
                    "tyrus_algorithm_johnson"
                },
                Type::Array(Box::new(Type::Array(Box::new(Type::Optional(Box::new(
                    Type::I32,
                )))))),
            ),
            tyrus_core::algorithm::JOHNSON_INFO_TARGET => (
                "tyrus_algorithm_johnson_info",
                Type::Named("JohnsonInfo".to_string()),
            ),
            tyrus_core::algorithm::FLOYD_WARSHALL_INFO_TARGET => (
                "tyrus_algorithm_floyd_warshall_info",
                Type::Named("FloydWarshallInfo".to_string()),
            ),
            _ => return Err("error: unknown graph path algorithm".into()),
        };

        if matches!(
            target,
            tyrus_core::algorithm::DIJKSTRA_INFO_TARGET
                | tyrus_core::algorithm::A_STAR_INFO_TARGET
                | tyrus_core::algorithm::BELLMAN_FORD_INFO_TARGET
                | tyrus_core::algorithm::SPFA_INFO_TARGET
                | tyrus_core::algorithm::JOHNSON_INFO_TARGET
                | tyrus_core::algorithm::FLOYD_WARSHALL_INFO_TARGET
        ) {
            let output = self
                .builder
                .build_alloca(self.llvm_type(&result_ty), "path.study.output")
                .map_err(|error| error.to_string())?;
            self.builder
                .build_store(output, self.llvm_type(&result_ty).const_zero())
                .map_err(|error| error.to_string())?;
            let is_a_star = target == tyrus_core::algorithm::A_STAR_INFO_TARGET;
            let is_point_to_point = matches!(
                target,
                tyrus_core::algorithm::DIJKSTRA_INFO_TARGET
                    | tyrus_core::algorithm::A_STAR_INFO_TARGET
            );
            let has_start = matches!(
                target,
                tyrus_core::algorithm::DIJKSTRA_INFO_TARGET
                    | tyrus_core::algorithm::A_STAR_INFO_TARGET
                    | tyrus_core::algorithm::BELLMAN_FORD_INFO_TARGET
                    | tyrus_core::algorithm::SPFA_INFO_TARGET
            );
            let is_matrix = target == tyrus_core::algorithm::FLOYD_WARSHALL_INFO_TARGET;
            let mut call_args: Vec<BasicValueEnum<'ctx>> = Vec::new();
            let mut params: Vec<inkwell::types::BasicTypeEnum<'ctx>> = Vec::new();
            if graph_input {
                call_args.push(self.emit_expr(&args[0])?);
                params.push(pointer.into());
            } else {
                let (data, length) =
                    self.emit_path_array_argument(&args[0], &input_ty, "path.study.input")?;
                call_args.extend([data, length]);
                params.push(pointer.into());
                params.push(self.usize_type().into());
                if !is_matrix {
                    call_args.push(
                        self.type_size(&Type::Tuple(vec![Type::Usize, Type::I32]))?
                            .into(),
                    );
                    params.push(self.usize_type().into());
                }
            }
            if has_start {
                call_args.push(start.ok_or("error: missing source vertex")?);
                params.push(self.usize_type().into());
            }
            if is_point_to_point {
                call_args.push(end.ok_or("error: missing destination vertex")?);
                params.push(self.usize_type().into());
            }
            if is_a_star {
                let heuristic_ty = Type::Array(Box::new(Type::I32));
                let (data, length) =
                    self.emit_path_array_argument(&args[3], &heuristic_ty, "path.study.heuristic")?;
                call_args.extend([data, length]);
                params.push(pointer.into());
                params.push(self.usize_type().into());
            }
            call_args.push(output.into());
            params.push(pointer.into());
            let function_name = if graph_input {
                format!("{runtime_name}_graph")
            } else {
                runtime_name.to_string()
            };
            let function = self.declare_libc_fn(&function_name, &params, None);
            let metadata_args: Vec<BasicMetadataValueEnum<'ctx>> =
                call_args.into_iter().map(Into::into).collect();
            self.builder
                .build_call(function, &metadata_args, "path.study")
                .map_err(|error| error.to_string())?;
            if matches!(
                target,
                tyrus_core::algorithm::SPFA_INFO_TARGET
                    | tyrus_core::algorithm::JOHNSON_INFO_TARGET
            ) {
                self.emit_algorithm_error_guard()?;
            }
            let value = self
                .builder
                .build_load(self.llvm_type(&result_ty), output, "path.study.result")
                .map_err(|error| error.to_string())?;
            self.record_owned_native_result(value, result_ty);
            return Ok(value);
        }

        if matches!(
            target,
            tyrus_core::algorithm::IDDFS_TARGET | tyrus_core::algorithm::IDDFS_INFO_TARGET
        ) {
            let output = self
                .builder
                .build_alloca(self.llvm_type(&result_ty), "path.iddfs.output")
                .map_err(|e| e.to_string())?;
            self.builder
                .build_store(output, self.llvm_type(&result_ty).const_zero())
                .map_err(|e| e.to_string())?;
            let call_args = if graph_input {
                let graph = self.emit_expr(&args[0])?;
                vec![
                    graph.into(),
                    start.unwrap().into(),
                    self.emit_expr_as(&args[2], &Type::Usize)?.into(),
                    output.into(),
                ]
            } else {
                let (data, length) =
                    self.emit_path_array_argument(&args[0], &input_ty, "path.adj")?;
                vec![
                    data,
                    length,
                    start.unwrap().into(),
                    self.emit_expr_as(&args[2], &Type::Usize)?.into(),
                    output.into(),
                ]
            };
            let fn_name = if graph_input {
                format!("{runtime_name}_graph")
            } else {
                runtime_name.to_string()
            };
            let params = if graph_input {
                vec![
                    pointer.into(),
                    self.usize_type().into(),
                    self.usize_type().into(),
                    pointer.into(),
                ]
            } else {
                vec![
                    pointer.into(),
                    self.usize_type().into(),
                    self.usize_type().into(),
                    self.usize_type().into(),
                    pointer.into(),
                ]
            };
            let fn_val = self.declare_libc_fn(&fn_name, &params, None);
            let metadata_args: Vec<BasicMetadataValueEnum<'ctx>> =
                call_args.into_iter().map(Into::into).collect();
            self.builder
                .build_call(fn_val, &metadata_args, "path.iddfs")
                .map_err(|e| e.to_string())?;
            let value = self
                .builder
                .build_load(self.llvm_type(&result_ty), output, "path.iddfs.result")
                .map_err(|e| e.to_string())?;
            self.record_owned_native_result(value, result_ty);
            return Ok(value);
        }

        if matches!(
            target,
            tyrus_core::algorithm::DIJKSTRA_TARGET | tyrus_core::algorithm::A_STAR_TARGET
        ) {
            let call_result = if graph_input {
                let graph = self.emit_expr(&args[0])?;
                let mut call_args = vec![graph.into(), start.unwrap().into(), end.unwrap().into()];
                let params = if target == tyrus_core::algorithm::A_STAR_TARGET {
                    let h_ty = Type::Array(Box::new(Type::I32));
                    let (h_data, h_len) =
                        self.emit_path_array_argument(&args[3], &h_ty, "path.heuristic")?;
                    call_args.push(h_data);
                    call_args.push(h_len);
                    vec![
                        pointer.into(),
                        self.usize_type().into(),
                        self.usize_type().into(),
                        pointer.into(),
                        self.usize_type().into(),
                    ]
                } else {
                    vec![
                        pointer.into(),
                        self.usize_type().into(),
                        self.usize_type().into(),
                    ]
                };
                let name = if target == tyrus_core::algorithm::A_STAR_TARGET {
                    "tyrus_algorithm_a_star_graph"
                } else {
                    "tyrus_algorithm_dijkstra_graph"
                };
                let fn_val = self.declare_libc_fn(name, &params, Some(pointer.into()));
                let metadata_args: Vec<BasicMetadataValueEnum<'ctx>> =
                    call_args.into_iter().map(Into::into).collect();
                self.builder
                    .build_call(fn_val, &metadata_args, "path.shortest")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: shortest path did not return a value")?
                    .into_pointer_value()
            } else {
                let (data, length) =
                    self.emit_path_array_argument(&args[0], &input_ty, "path.adj")?;
                let mut call_args = vec![data, length, start.unwrap().into(), end.unwrap().into()];
                let params = if target == tyrus_core::algorithm::A_STAR_TARGET {
                    let h_ty = Type::Array(Box::new(Type::I32));
                    let (h_data, h_len) =
                        self.emit_path_array_argument(&args[3], &h_ty, "path.heuristic")?;
                    call_args.insert(
                        2,
                        self.type_size(&Type::Tuple(vec![Type::Usize, Type::I32]))?
                            .into(),
                    );
                    call_args.push(h_data);
                    call_args.push(h_len);
                    vec![
                        pointer.into(),
                        self.usize_type().into(),
                        self.usize_type().into(),
                        self.usize_type().into(),
                        self.usize_type().into(),
                        pointer.into(),
                        self.usize_type().into(),
                    ]
                } else {
                    call_args.insert(
                        2,
                        self.type_size(&Type::Tuple(vec![Type::Usize, Type::I32]))?
                            .into(),
                    );
                    vec![
                        pointer.into(),
                        self.usize_type().into(),
                        self.usize_type().into(),
                        self.usize_type().into(),
                        self.usize_type().into(),
                    ]
                };
                let name = if target == tyrus_core::algorithm::A_STAR_TARGET {
                    "tyrus_algorithm_a_star"
                } else {
                    "tyrus_algorithm_dijkstra"
                };
                let fn_val = self.declare_libc_fn(name, &params, Some(pointer.into()));
                let metadata_args: Vec<BasicMetadataValueEnum<'ctx>> =
                    call_args.into_iter().map(Into::into).collect();
                self.builder
                    .build_call(fn_val, &metadata_args, "path.shortest")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: shortest path did not return a value")?
                    .into_pointer_value()
            };
            return self.emit_path_result_optional(call_result, "path.shortest.result");
        }

        if matches!(
            target,
            tyrus_core::algorithm::BELLMAN_FORD_TARGET | tyrus_core::algorithm::SPFA_TARGET
        ) {
            let distances_ty = Type::Array(Box::new(Type::I32));
            let previous_ty = Type::Array(Box::new(Type::Optional(Box::new(Type::Usize))));
            let distances = self
                .builder
                .build_alloca(self.llvm_type(&distances_ty), "path.distances.output")
                .map_err(|e| e.to_string())?;
            let previous = self
                .builder
                .build_alloca(self.llvm_type(&previous_ty), "path.previous.output")
                .map_err(|e| e.to_string())?;
            self.builder
                .build_store(distances, self.llvm_type(&distances_ty).const_zero())
                .map_err(|e| e.to_string())?;
            self.builder
                .build_store(previous, self.llvm_type(&previous_ty).const_zero())
                .map_err(|e| e.to_string())?;
            let mut call_args = Vec::new();
            let params;
            let fn_name;
            if graph_input {
                call_args.extend([
                    self.emit_expr(&args[0])?,
                    start.clone().ok_or("error: missing graph source vertex")?,
                    distances.into(),
                    previous.into(),
                ]);
                params = vec![
                    pointer.into(),
                    self.usize_type().into(),
                    pointer.into(),
                    pointer.into(),
                ];
                fn_name = format!("{runtime_name}_graph");
            } else {
                let (data, length) =
                    self.emit_path_array_argument(&args[0], &input_ty, "path.adj")?;
                call_args.extend([
                    data,
                    length,
                    self.type_size(&Type::Tuple(vec![Type::Usize, Type::I32]))?
                        .into(),
                    start.clone().ok_or("error: missing source vertex")?,
                    distances.into(),
                    previous.into(),
                ]);
                params = vec![
                    pointer.into(),
                    self.usize_type().into(),
                    self.usize_type().into(),
                    self.usize_type().into(),
                    pointer.into(),
                    pointer.into(),
                ];
                fn_name = runtime_name.to_string();
            }
            let metadata_args: Vec<BasicMetadataValueEnum<'ctx>> =
                call_args.into_iter().map(Into::into).collect();
            let fn_val = self.declare_libc_fn(&fn_name, &params, None);
            self.builder
                .build_call(fn_val, &metadata_args, "path.single_source")
                .map_err(|e| e.to_string())?;
            self.emit_algorithm_error_guard()?;
            let distance_value = self
                .builder
                .build_load(
                    self.llvm_type(&distances_ty),
                    distances,
                    "path.distances.result",
                )
                .map_err(|e| e.to_string())?;
            let previous_value = self
                .builder
                .build_load(
                    self.llvm_type(&previous_ty),
                    previous,
                    "path.previous.result",
                )
                .map_err(|e| e.to_string())?;
            let tuple = self
                .builder
                .build_insert_value(
                    self.llvm_type(&result_ty).into_struct_type().const_zero(),
                    distance_value,
                    0,
                    "path.single_source.distances",
                )
                .map_err(|e| e.to_string())?;
            let tuple = self
                .builder
                .build_insert_value(tuple, previous_value, 1, "path.single_source.previous")
                .map_err(|e| e.to_string())?
                .into_struct_value();
            self.record_owned_native_result(tuple.into(), result_ty);
            return Ok(tuple.into());
        }

        let output = self
            .builder
            .build_alloca(self.llvm_type(&result_ty), "path.output")
            .map_err(|e| e.to_string())?;
        self.builder
            .build_store(output, self.llvm_type(&result_ty).const_zero())
            .map_err(|e| e.to_string())?;
        let is_matrix = matches!(target, tyrus_core::algorithm::FLOYD_WARSHALL_TARGET)
            || (graph_input && matches!(target, tyrus_core::algorithm::JOHNSON_TARGET));
        let graph = if graph_input {
            Some(self.emit_expr(&args[0])?)
        } else {
            None
        };
        let mut call_args = Vec::new();
        let params;
        let fn_name;
        if graph_input {
            call_args.push(graph.unwrap());
            params = vec![pointer.into(), pointer.into()];
            fn_name = format!("{runtime_name}_graph");
        } else if is_matrix {
            let matrix_ty = Type::Array(Box::new(Type::Array(Box::new(Type::Optional(Box::new(
                Type::I32,
            ))))));
            let (data, length) =
                self.emit_path_array_argument(&args[0], &matrix_ty, "path.matrix")?;
            call_args.extend([data, length, output.into()]);
            params = vec![pointer.into(), self.usize_type().into(), pointer.into()];
            fn_name = runtime_name.to_string();
        } else {
            let (data, length) = self.emit_path_array_argument(&args[0], &input_ty, "path.adj")?;
            call_args.extend([
                data,
                length,
                self.type_size(&Type::Tuple(vec![Type::Usize, Type::I32]))?
                    .into(),
                output.into(),
            ]);
            params = vec![
                pointer.into(),
                self.usize_type().into(),
                self.usize_type().into(),
                pointer.into(),
            ];
            fn_name = runtime_name.to_string();
        }
        if graph_input {
            if is_matrix {
                call_args.push(output.into());
            }
        }
        let fn_val = self.declare_libc_fn(&fn_name, &params, None);
        let metadata_args: Vec<BasicMetadataValueEnum<'ctx>> =
            call_args.into_iter().map(Into::into).collect();
        self.builder
            .build_call(fn_val, &metadata_args, "path.algorithm")
            .map_err(|e| e.to_string())?;
        if matches!(
            target,
            tyrus_core::algorithm::BELLMAN_FORD_TARGET
                | tyrus_core::algorithm::SPFA_TARGET
                | tyrus_core::algorithm::JOHNSON_TARGET
        ) {
            self.emit_algorithm_error_guard()?;
        }
        let value = self
            .builder
            .build_load(self.llvm_type(&result_ty), output, "path.result")
            .map_err(|e| e.to_string())?;
        self.record_owned_native_result(value, result_ty);
        Ok(value)
    }

    fn emit_sorting_algorithm_call(
        &mut self,
        target: &str,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if args.is_empty()
            || (target == tyrus_core::algorithm::COUNTING_SORT_TARGET && args.len() != 2)
            || (target != tyrus_core::algorithm::COUNTING_SORT_TARGET && args.len() != 1)
        {
            return Err("error: sorting algorithm received an invalid number of arguments".into());
        }
        let array_ty = Type::Array(Box::new(Type::I32));
        let input = self.emit_expr_as(&args[0], &array_ty)?;
        let input_ptr = self
            .builder
            .build_alloca(self.llvm_type(&array_ty), "sort.input")
            .map_err(|e| e.to_string())?;
        self.builder
            .build_store(input_ptr, input)
            .map_err(|e| e.to_string())?;
        let output = self
            .builder
            .build_alloca(self.llvm_type(&array_ty), "sort.output")
            .map_err(|e| e.to_string())?;
        self.builder
            .build_store(output, self.llvm_type(&array_ty).const_zero())
            .map_err(|e| e.to_string())?;
        let runtime_name = match target {
            tyrus_core::algorithm::MERGE_SORT_TARGET => "tyrus_algorithm_merge_sort",
            tyrus_core::algorithm::QUICK_SORT_TARGET => "tyrus_algorithm_quick_sort",
            tyrus_core::algorithm::HEAP_SORT_TARGET => "tyrus_algorithm_heap_sort",
            tyrus_core::algorithm::COUNTING_SORT_TARGET => "tyrus_algorithm_counting_sort",
            tyrus_core::algorithm::RADIX_SORT_TARGET => "tyrus_algorithm_radix_sort",
            tyrus_core::algorithm::BUCKET_SORT_TARGET => "tyrus_algorithm_bucket_sort",
            tyrus_core::algorithm::TIM_SORT_TARGET => "tyrus_algorithm_tim_sort",
            tyrus_core::algorithm::INSERTION_SORT_TARGET => "tyrus_algorithm_insertion_sort",
            tyrus_core::algorithm::SHELL_SORT_TARGET => "tyrus_algorithm_shell_sort",
            tyrus_core::algorithm::SELECTION_SORT_TARGET => "tyrus_algorithm_selection_sort",
            tyrus_core::algorithm::BUBBLE_SORT_TARGET => "tyrus_algorithm_bubble_sort",
            tyrus_core::algorithm::SHAKER_SORT_TARGET => "tyrus_algorithm_shaker_sort",
            _ => return Err("error: unknown sorting algorithm".into()),
        };
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let mut values: Vec<BasicMetadataValueEnum<'ctx>> = vec![input_ptr.into()];
        let params = if target == tyrus_core::algorithm::COUNTING_SORT_TARGET {
            values.push(self.emit_expr_as(&args[1], &Type::I32)?.into());
            vec![
                pointer.into(),
                self.context.i32_type().into(),
                pointer.into(),
            ]
        } else {
            vec![pointer.into(), pointer.into()]
        };
        values.push(output.into());
        let function =
            self.declare_libc_fn(runtime_name, &params, Some(self.context.i32_type().into()));
        self.builder
            .build_call(function, &values, "sort.call")
            .map_err(|e| e.to_string())?;
        let result = self
            .builder
            .build_load(self.llvm_type(&array_ty), output, "sort.result")
            .map_err(|e| e.to_string())?;
        self.record_owned_native_result(result, array_ty);
        Ok(result)
    }

    #[allow(dead_code)]
    fn emit_search_algorithm_call_legacy(
        &mut self,
        target: &str,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 2 {
            return Err("error: search algorithm expects 2 arguments".into());
        }
        let array_ty = Type::Array(Box::new(Type::I32));
        let input = self.emit_expr_as(&args[0], &array_ty)?;
        let input_ptr = self
            .builder
            .build_alloca(self.llvm_type(&array_ty), "search.input")
            .map_err(|e| e.to_string())?;
        self.builder
            .build_store(input_ptr, input)
            .map_err(|e| e.to_string())?;
        let index_result = target != tyrus_core::algorithm::QUICKSELECT_TARGET;
        let element_ty = if index_result { Type::Usize } else { Type::I32 };
        let query = if index_result {
            self.emit_expr_as(&args[1], &Type::I32)?
        } else {
            self.emit_expr_as(&args[1], &Type::Usize)?
        };
        let runtime_name = match target {
            tyrus_core::algorithm::QUICKSELECT_TARGET => "tyrus_algorithm_quickselect",
            tyrus_core::algorithm::BINARY_SEARCH_TARGET => "tyrus_algorithm_binary_search",
            tyrus_core::algorithm::INTERPOLATION_SEARCH_TARGET => {
                "tyrus_algorithm_interpolation_search"
            }
            tyrus_core::algorithm::EXPONENTIAL_SEARCH_TARGET => {
                "tyrus_algorithm_exponential_search"
            }
            _ => return Err("error: unknown search algorithm".into()),
        };
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let function = self.declare_libc_fn(
            runtime_name,
            &[pointer.into(), query.get_type().into()],
            Some(pointer.into()),
        );
        let result = self
            .builder
            .build_call(function, &[input_ptr.into(), query.into()], "search.call")
            .map_err(|e| e.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("error: search algorithm returned no value")?
            .into_pointer_value();
        let function_block = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("error: search result is not inside a function")?;
        let present = self
            .context
            .append_basic_block(function_block, "search.present");
        let absent = self
            .context
            .append_basic_block(function_block, "search.absent");
        let merge = self
            .context
            .append_basic_block(function_block, "search.merge");
        let is_present = self
            .builder
            .build_is_not_null(result, "search.present")
            .map_err(|e| e.to_string())?;
        self.builder
            .build_conditional_branch(is_present, present, absent)
            .map_err(|e| e.to_string())?;
        self.builder.position_at_end(absent);
        let null = pointer.const_null();
        self.builder
            .build_unconditional_branch(merge)
            .map_err(|e| e.to_string())?;
        let absent_end = self.builder.get_insert_block().unwrap();
        self.builder.position_at_end(present);
        let value = self
            .builder
            .build_load(self.llvm_type(&element_ty), result, "search.value")
            .map_err(|e| e.to_string())?;
        let boxed = self.emit_optional_box(value, &element_ty)?;
        let free = self.declare_libc_fn("free", &[pointer.into()], None);
        self.builder
            .build_call(free, &[result.into()], "search.free")
            .map_err(|e| e.to_string())?;
        self.builder
            .build_unconditional_branch(merge)
            .map_err(|e| e.to_string())?;
        let present_end = self.builder.get_insert_block().unwrap();
        self.builder.position_at_end(merge);
        let phi = self
            .builder
            .build_phi(pointer, "search.optional")
            .map_err(|e| e.to_string())?;
        phi.add_incoming(&[(&null, absent_end), (&boxed, present_end)]);
        let result = phi.as_basic_value();
        self.record_owned_native_result_with(
            result,
            Type::Optional(Box::new(element_ty)),
            crate::ReleasePlan::Box(Box::new(crate::ReleasePlan::Deep)),
        );
        Ok(result)
    }
    fn emit_search_algorithm_call(
        &mut self,
        target: &str,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 2 {
            return Err("error: search algorithm expects 2 arguments".into());
        }
        let array_ty = Type::Array(Box::new(Type::I32));
        let input = self.emit_expr_as(&args[0], &array_ty)?;
        let input_ptr = self
            .builder
            .build_alloca(self.llvm_type(&array_ty), "search.input")
            .map_err(|e| e.to_string())?;
        self.builder
            .build_store(input_ptr, input)
            .map_err(|e| e.to_string())?;
        let index_result = target != tyrus_core::algorithm::QUICKSELECT_TARGET;
        let element_ty = if index_result { Type::Usize } else { Type::I32 };
        let query = if index_result {
            self.emit_expr_as(&args[1], &Type::I32)?
        } else {
            self.emit_expr_as(&args[1], &Type::Usize)?
        };
        let runtime_name = match target {
            tyrus_core::algorithm::QUICKSELECT_TARGET => "tyrus_algorithm_quickselect",
            tyrus_core::algorithm::BINARY_SEARCH_TARGET => "tyrus_algorithm_binary_search",
            tyrus_core::algorithm::INTERPOLATION_SEARCH_TARGET => {
                "tyrus_algorithm_interpolation_search"
            }
            tyrus_core::algorithm::EXPONENTIAL_SEARCH_TARGET => {
                "tyrus_algorithm_exponential_search"
            }
            _ => return Err("error: unknown search algorithm".into()),
        };
        let output = self
            .builder
            .build_alloca(self.llvm_type(&element_ty), "search.output")
            .map_err(|e| e.to_string())?;
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let function = self.declare_libc_fn(
            runtime_name,
            &[pointer.into(), query.get_type().into(), pointer.into()],
            Some(self.context.i32_type().into()),
        );
        let status = self
            .builder
            .build_call(
                function,
                &[input_ptr.into(), query.into(), output.into()],
                "search.call",
            )
            .map_err(|e| e.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("error: search algorithm returned no status")?
            .into_int_value();
        let present = self
            .builder
            .build_int_compare(
                inkwell::IntPredicate::NE,
                status,
                self.context.i32_type().const_zero(),
                "search.present",
            )
            .map_err(|e| e.to_string())?;
        self.emit_binary_heap_optional(present, output, &element_ty, "search")
    }

    pub(super) fn emit_string_search_call(
        &mut self,
        target: &str,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let expected = if target == tyrus_core::algorithm::Z_ALGORITHM_TARGET {
            1
        } else {
            2
        };
        if args.len() != expected {
            return Err("error: string algorithm expects 2 arguments".into());
        }
        let string_pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let strlen = self.declare_libc_fn(
            "strlen",
            &[string_pointer.into()],
            Some(self.usize_type().into()),
        );
        let text = self
            .emit_expr_as(&args[0], &Type::Str)?
            .into_pointer_value();
        let text_length = self
            .builder
            .build_call(strlen, &[text.into()], "string_search.text_length")
            .map_err(|e| e.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("error: string length returned no value")?
            .into_int_value();
        let output_ty = if target == tyrus_core::algorithm::AHO_CORASICK_TARGET {
            Type::Array(Box::new(Type::Tuple(vec![Type::Usize, Type::Usize])))
        } else {
            Type::Array(Box::new(Type::Usize))
        };
        let output = self
            .builder
            .build_alloca(self.llvm_type(&output_ty), "string_search.output")
            .map_err(|e| e.to_string())?;
        self.builder
            .build_store(output, self.llvm_type(&output_ty).const_zero())
            .map_err(|e| e.to_string())?;
        let (runtime_name, values): (&str, Vec<inkwell::values::BasicMetadataValueEnum<'ctx>>) =
            match target {
                tyrus_core::algorithm::KMP_SEARCH_TARGET
                | tyrus_core::algorithm::RABIN_KARP_TARGET
                | tyrus_core::algorithm::BOYER_MOORE_TARGET => {
                    let pattern = self
                        .emit_expr_as(&args[1], &Type::Str)?
                        .into_pointer_value();
                    let pattern_length = self
                        .builder
                        .build_call(strlen, &[pattern.into()], "string_search.pattern_length")
                        .map_err(|e| e.to_string())?
                        .try_as_basic_value()
                        .basic()
                        .ok_or("error: pattern length returned no value")?
                        .into_int_value();
                    let name = match target {
                        tyrus_core::algorithm::KMP_SEARCH_TARGET => "tyrus_algorithm_kmp_search",
                        tyrus_core::algorithm::RABIN_KARP_TARGET => "tyrus_algorithm_rabin_karp",
                        _ => "tyrus_algorithm_boyer_moore",
                    };
                    (
                        name,
                        vec![
                            text.into(),
                            text_length.into(),
                            pattern.into(),
                            pattern_length.into(),
                            output.into(),
                        ],
                    )
                }
                tyrus_core::algorithm::Z_ALGORITHM_TARGET => (
                    "tyrus_algorithm_z_algorithm",
                    vec![text.into(), text_length.into(), output.into()],
                ),
                tyrus_core::algorithm::AHO_CORASICK_TARGET => {
                    let patterns_ty = Type::Array(Box::new(Type::Str));
                    let patterns = self.emit_expr_as(&args[1], &patterns_ty)?;
                    let patterns_ptr = self
                        .builder
                        .build_alloca(self.llvm_type(&patterns_ty), "string_search.patterns")
                        .map_err(|e| e.to_string())?;
                    self.builder
                        .build_store(patterns_ptr, patterns)
                        .map_err(|e| e.to_string())?;
                    (
                        "tyrus_algorithm_aho_corasick",
                        vec![
                            text.into(),
                            text_length.into(),
                            patterns_ptr.into(),
                            output.into(),
                        ],
                    )
                }
                tyrus_core::algorithm::LEVENSHTEIN_TARGET => {
                    let other = self
                        .emit_expr_as(&args[1], &Type::Str)?
                        .into_pointer_value();
                    let other_length = self
                        .builder
                        .build_call(strlen, &[other.into()], "string_search.other_length")
                        .map_err(|e| e.to_string())?
                        .try_as_basic_value()
                        .basic()
                        .ok_or("error: string length returned no value")?
                        .into_int_value();
                    let value_output = self
                        .builder
                        .build_alloca(self.usize_type(), "levenshtein.output")
                        .map_err(|e| e.to_string())?;
                    let function = self.declare_libc_fn(
                        "tyrus_algorithm_levenshtein",
                        &[
                            string_pointer.into(),
                            self.usize_type().into(),
                            string_pointer.into(),
                            self.usize_type().into(),
                            string_pointer.into(),
                        ],
                        Some(self.context.i32_type().into()),
                    );
                    self.builder
                        .build_call(
                            function,
                            &[
                                text.into(),
                                text_length.into(),
                                other.into(),
                                other_length.into(),
                                value_output.into(),
                            ],
                            "levenshtein.call",
                        )
                        .map_err(|e| e.to_string())?;
                    return self
                        .builder
                        .build_load(self.usize_type(), value_output, "levenshtein.result")
                        .map_err(|e| e.to_string())
                        .map(Into::into);
                }
                _ => return Err("error: unknown string algorithm".into()),
            };
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let params = if target == tyrus_core::algorithm::Z_ALGORITHM_TARGET {
            vec![pointer.into(), self.usize_type().into(), pointer.into()]
        } else if target == tyrus_core::algorithm::AHO_CORASICK_TARGET {
            vec![
                pointer.into(),
                self.usize_type().into(),
                pointer.into(),
                pointer.into(),
            ]
        } else {
            vec![
                pointer.into(),
                self.usize_type().into(),
                pointer.into(),
                if target == tyrus_core::algorithm::AHO_CORASICK_TARGET {
                    pointer.into()
                } else {
                    self.usize_type().into()
                },
                pointer.into(),
            ]
        };
        let function = self.declare_libc_fn(runtime_name, &params, None);
        self.builder
            .build_call(function, &values, "string_search.call")
            .map_err(|e| e.to_string())?;
        let result = self
            .builder
            .build_load(self.llvm_type(&output_ty), output, "string_search.result")
            .map_err(|e| e.to_string())?;
        self.record_owned_native_result(result, output_ty);
        Ok(result)
    }

    pub(super) fn emit_kmp_search_info_call(
        &mut self,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let strlen =
            self.declare_libc_fn("strlen", &[pointer.into()], Some(self.usize_type().into()));
        let text = self
            .emit_expr_as(&args[0], &Type::Str)?
            .into_pointer_value();
        let pattern = self
            .emit_expr_as(&args[1], &Type::Str)?
            .into_pointer_value();
        let text_len = self
            .builder
            .build_call(strlen, &[text.into()], "kmp.info.text.len")
            .map_err(|e| e.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("error: string length returned no value")?
            .into_int_value();
        let pattern_len = self
            .builder
            .build_call(strlen, &[pattern.into()], "kmp.info.pattern.len")
            .map_err(|e| e.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("error: string length returned no value")?
            .into_int_value();
        let result_ty = Type::Named("KmpSearchInfo".to_string());
        let output = self
            .builder
            .build_alloca(self.llvm_type(&result_ty), "kmp.info.output")
            .map_err(|e| e.to_string())?;
        self.builder
            .build_store(output, self.llvm_type(&result_ty).const_zero())
            .map_err(|e| e.to_string())?;
        let function = self.declare_libc_fn(
            "tyrus_algorithm_kmp_search_info",
            &[
                pointer.into(),
                self.usize_type().into(),
                pointer.into(),
                self.usize_type().into(),
                pointer.into(),
            ],
            None,
        );
        self.builder
            .build_call(
                function,
                &[
                    text.into(),
                    text_len.into(),
                    pattern.into(),
                    pattern_len.into(),
                    output.into(),
                ],
                "kmp.info.call",
            )
            .map_err(|e| e.to_string())?;
        let result = self
            .builder
            .build_load(self.llvm_type(&result_ty), output, "kmp.info.result")
            .map_err(|e| e.to_string())?;
        self.record_owned_native_result(result, result_ty);
        Ok(result)
    }

    pub(super) fn emit_z_algorithm_info_call(
        &mut self,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let strlen =
            self.declare_libc_fn("strlen", &[pointer.into()], Some(self.usize_type().into()));
        let text = self
            .emit_expr_as(&args[0], &Type::Str)?
            .into_pointer_value();
        let text_len = self
            .builder
            .build_call(strlen, &[text.into()], "z.info.text.len")
            .map_err(|e| e.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("error: string length returned no value")?
            .into_int_value();
        let result_ty = Type::Named("ZAlgorithmInfo".to_string());
        let output = self
            .builder
            .build_alloca(self.llvm_type(&result_ty), "z.info.output")
            .map_err(|e| e.to_string())?;
        self.builder
            .build_store(output, self.llvm_type(&result_ty).const_zero())
            .map_err(|e| e.to_string())?;
        let function = self.declare_libc_fn(
            "tyrus_algorithm_z_algorithm_info",
            &[pointer.into(), self.usize_type().into(), pointer.into()],
            None,
        );
        self.builder
            .build_call(
                function,
                &[text.into(), text_len.into(), output.into()],
                "z.info.call",
            )
            .map_err(|e| e.to_string())?;
        let result = self
            .builder
            .build_load(self.llvm_type(&result_ty), output, "z.info.result")
            .map_err(|e| e.to_string())?;
        self.record_owned_native_result(result, result_ty);
        Ok(result)
    }
    pub(super) fn emit_rabin_karp_info_call(
        &mut self,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let strlen =
            self.declare_libc_fn("strlen", &[pointer.into()], Some(self.usize_type().into()));
        let text = self
            .emit_expr_as(&args[0], &Type::Str)?
            .into_pointer_value();
        let pattern = self
            .emit_expr_as(&args[1], &Type::Str)?
            .into_pointer_value();
        let text_len = self
            .builder
            .build_call(strlen, &[text.into()], "rabin.info.text.len")
            .map_err(|e| e.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("error: string length returned no value")?
            .into_int_value();
        let pattern_len = self
            .builder
            .build_call(strlen, &[pattern.into()], "rabin.info.pattern.len")
            .map_err(|e| e.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("error: string length returned no value")?
            .into_int_value();
        let result_ty = Type::Named("RabinKarpInfo".to_string());
        let output = self
            .builder
            .build_alloca(self.llvm_type(&result_ty), "rabin.info.output")
            .map_err(|e| e.to_string())?;
        self.builder
            .build_store(output, self.llvm_type(&result_ty).const_zero())
            .map_err(|e| e.to_string())?;
        let function = self.declare_libc_fn(
            "tyrus_algorithm_rabin_karp_info",
            &[
                pointer.into(),
                self.usize_type().into(),
                pointer.into(),
                self.usize_type().into(),
                pointer.into(),
            ],
            None,
        );
        self.builder
            .build_call(
                function,
                &[
                    text.into(),
                    text_len.into(),
                    pattern.into(),
                    pattern_len.into(),
                    output.into(),
                ],
                "rabin.info.call",
            )
            .map_err(|e| e.to_string())?;
        let result = self
            .builder
            .build_load(self.llvm_type(&result_ty), output, "rabin.info.result")
            .map_err(|e| e.to_string())?;
        self.record_owned_native_result(result, result_ty);
        Ok(result)
    }

    pub(super) fn emit_boyer_moore_info_call(
        &mut self,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let strlen =
            self.declare_libc_fn("strlen", &[pointer.into()], Some(self.usize_type().into()));
        let text = self
            .emit_expr_as(&args[0], &Type::Str)?
            .into_pointer_value();
        let pattern = self
            .emit_expr_as(&args[1], &Type::Str)?
            .into_pointer_value();
        let text_len = self
            .builder
            .build_call(strlen, &[text.into()], "boyer.info.text.len")
            .map_err(|e| e.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("error: string length returned no value")?
            .into_int_value();
        let pattern_len = self
            .builder
            .build_call(strlen, &[pattern.into()], "boyer.info.pattern.len")
            .map_err(|e| e.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("error: string length returned no value")?
            .into_int_value();
        let result_ty = Type::Named("BoyerMooreInfo".to_string());
        let output = self
            .builder
            .build_alloca(self.llvm_type(&result_ty), "boyer.info.output")
            .map_err(|e| e.to_string())?;
        self.builder
            .build_store(output, self.llvm_type(&result_ty).const_zero())
            .map_err(|e| e.to_string())?;
        let function = self.declare_libc_fn(
            "tyrus_algorithm_boyer_moore_info",
            &[
                pointer.into(),
                self.usize_type().into(),
                pointer.into(),
                self.usize_type().into(),
                pointer.into(),
            ],
            None,
        );
        self.builder
            .build_call(
                function,
                &[
                    text.into(),
                    text_len.into(),
                    pattern.into(),
                    pattern_len.into(),
                    output.into(),
                ],
                "boyer.info.call",
            )
            .map_err(|e| e.to_string())?;
        let result = self
            .builder
            .build_load(self.llvm_type(&result_ty), output, "boyer.info.result")
            .map_err(|e| e.to_string())?;
        self.record_owned_native_result(result, result_ty);
        Ok(result)
    }

    pub(super) fn emit_aho_corasick_info_call(
        &mut self,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let strlen =
            self.declare_libc_fn("strlen", &[pointer.into()], Some(self.usize_type().into()));
        let text = self
            .emit_expr_as(&args[0], &Type::Str)?
            .into_pointer_value();
        let text_len = self
            .builder
            .build_call(strlen, &[text.into()], "aho.info.text.len")
            .map_err(|e| e.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("error: string length returned no value")?
            .into_int_value();
        let patterns_ty = Type::Array(Box::new(Type::Str));
        let patterns = self.emit_expr_as(&args[1], &patterns_ty)?;
        let patterns_ptr = self
            .builder
            .build_alloca(self.llvm_type(&patterns_ty), "aho.info.patterns")
            .map_err(|e| e.to_string())?;
        self.builder
            .build_store(patterns_ptr, patterns)
            .map_err(|e| e.to_string())?;
        let result_ty = Type::Named("AhoCorasickInfo".to_string());
        let output = self
            .builder
            .build_alloca(self.llvm_type(&result_ty), "aho.info.output")
            .map_err(|e| e.to_string())?;
        self.builder
            .build_store(output, self.llvm_type(&result_ty).const_zero())
            .map_err(|e| e.to_string())?;
        let function = self.declare_libc_fn(
            "tyrus_algorithm_aho_corasick_info",
            &[
                pointer.into(),
                self.usize_type().into(),
                pointer.into(),
                pointer.into(),
            ],
            None,
        );
        self.builder
            .build_call(
                function,
                &[
                    text.into(),
                    text_len.into(),
                    patterns_ptr.into(),
                    output.into(),
                ],
                "aho.info.call",
            )
            .map_err(|e| e.to_string())?;
        let result = self
            .builder
            .build_load(self.llvm_type(&result_ty), output, "aho.info.result")
            .map_err(|e| e.to_string())?;
        self.record_owned_native_result(result, result_ty);
        Ok(result)
    }

    pub(super) fn emit_levenshtein_info_call(
        &mut self,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let strlen =
            self.declare_libc_fn("strlen", &[pointer.into()], Some(self.usize_type().into()));
        let left = self
            .emit_expr_as(&args[0], &Type::Str)?
            .into_pointer_value();
        let right = self
            .emit_expr_as(&args[1], &Type::Str)?
            .into_pointer_value();
        let left_len = self
            .builder
            .build_call(strlen, &[left.into()], "levenshtein.info.left.len")
            .map_err(|e| e.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("error: string length returned no value")?
            .into_int_value();
        let right_len = self
            .builder
            .build_call(strlen, &[right.into()], "levenshtein.info.right.len")
            .map_err(|e| e.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or("error: string length returned no value")?
            .into_int_value();
        let result_ty = Type::Named("EditDistanceInfo".to_string());
        let output = self
            .builder
            .build_alloca(self.llvm_type(&result_ty), "levenshtein.info.output")
            .map_err(|e| e.to_string())?;
        self.builder
            .build_store(output, self.llvm_type(&result_ty).const_zero())
            .map_err(|e| e.to_string())?;
        let function = self.declare_libc_fn(
            "tyrus_algorithm_levenshtein_info",
            &[
                pointer.into(),
                self.usize_type().into(),
                pointer.into(),
                self.usize_type().into(),
                pointer.into(),
            ],
            None,
        );
        self.builder
            .build_call(
                function,
                &[
                    left.into(),
                    left_len.into(),
                    right.into(),
                    right_len.into(),
                    output.into(),
                ],
                "levenshtein.info.call",
            )
            .map_err(|e| e.to_string())?;
        let result = self
            .builder
            .build_load(
                self.llvm_type(&result_ty),
                output,
                "levenshtein.info.result",
            )
            .map_err(|e| e.to_string())?;
        self.record_owned_native_result(result, result_ty);
        Ok(result)
    }

    pub(super) fn emit_algorithm_static_method(
        &mut self,
        object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> Option<Result<BasicValueEnum<'ctx>, String>> {
        let ExprKind::Ident(type_name) = object.kind() else {
            return None;
        };
        let type_name = match type_name.as_str() {
            "BitSet" | tyrus_core::algorithm::BIT_SET_NEW_TARGET => "BitSet",
            "LinkedList" | tyrus_core::algorithm::LINKED_LIST_NEW_TARGET => "LinkedList",
            "DoubleLinkedList" | tyrus_core::algorithm::DOUBLE_LINKED_LIST_NEW_TARGET => {
                "DoubleLinkedList"
            }
            _ => return None,
        };
        if method != "fromArray" {
            return Some(Err(format!(
                "error: unknown static method `{type_name}.{method}`"
            )));
        }
        let Some(source) = args.first() else {
            return Some(Err(format!(
                "error: `{type_name}.fromArray` expects 1 argument"
            )));
        };
        Some((|| {
            let array_ty = self
                .expr_type_hint(source)
                .ok_or_else(|| format!("error: cannot infer `{type_name}.fromArray` argument"))?;
            let Type::Array(element) = transparent_codegen_type(&array_ty) else {
                return Err(format!(
                    "error: `{type_name}.fromArray` requires an array argument"
                ));
            };
            let element = element.as_ref().clone();
            let array = self.emit_expr_as(source, &array_ty)?.into_struct_value();
            let data = self
                .builder
                .build_extract_value(array, 0, "algorithm.from_array.data")
                .map_err(|error| error.to_string())?
                .into_pointer_value();
            let length = self
                .builder
                .build_extract_value(array, 1, "algorithm.from_array.length")
                .map_err(|error| error.to_string())?
                .into_int_value();
            let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
            let (function, arguments, parameter_types, result_ty): (
                &str,
                Vec<BasicMetadataValueEnum<'ctx>>,
                Vec<BasicTypeEnum<'ctx>>,
                Type,
            ) = match type_name {
                "BitSet" => (
                    "tyrus_bit_set_from_array",
                    vec![data.into(), length.into()],
                    vec![pointer.into(), self.usize_type().into()],
                    Type::BitSet,
                ),
                "LinkedList" => (
                    "tyrus_linked_list_from_array",
                    vec![self.type_size(&element)?.into(), data.into(), length.into()],
                    vec![
                        self.usize_type().into(),
                        pointer.into(),
                        self.usize_type().into(),
                    ],
                    Type::LinkedList(Box::new(element)),
                ),
                "DoubleLinkedList" => (
                    "tyrus_double_linked_list_from_array",
                    vec![self.type_size(&element)?.into(), data.into(), length.into()],
                    vec![
                        self.usize_type().into(),
                        pointer.into(),
                        self.usize_type().into(),
                    ],
                    Type::DoubleLinkedList(Box::new(element)),
                ),
                _ => unreachable!(),
            };
            let function = self.declare_libc_fn(function, &parameter_types, Some(pointer.into()));
            let result = self
                .builder
                .build_call(function, &arguments, "algorithm.from_array")
                .map_err(|error| error.to_string())?
                .try_as_basic_value()
                .basic()
                .ok_or_else(|| format!("error: `{type_name}.fromArray` returned no value"))?;
            self.record_owned_native_result(result, result_ty);
            Ok(result)
        })())
    }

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
            Type::Graph(node, _) => ("Graph".to_string(), Some(node.as_ref().clone())),
            Type::FenwickTree => ("FenwickTree".to_string(), None),
            Type::BubbleSort => ("BubbleSort".to_string(), None),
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
                    || name == "BubbleSort"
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

        // `edges`, `mapEdges`, and `mapNodes` have no single runtime entry
        // point: `edges` zips three fillers and the two `map*` methods walk the
        // graph from codegen so the closure can be called per element. This is
        // dispatched before the target lookup because these three names have no
        // `algorithm_method_target` entry (only `edgesSources`/`edgesTargets`/
        // `edgesWeights` are table entries).
        if let Type::Graph(node, weight) = &obj_ty {
            if method == "edges" {
                return Some((|| {
                    let handle = self.emit_expr(object)?.into_pointer_value();
                    self.emit_graph_edges(handle, node, weight)
                })());
            }
            if method == "mapEdges" {
                if let Some(callback) = args.first() {
                    return Some((|| {
                        let handle = self.emit_expr(object)?.into_pointer_value();
                        let new_weight = self
                            .infer_callback_return_type(callback, &[(**weight).clone()])
                            .ok_or_else(|| {
                                "error: cannot infer `mapEdges` callback return type".to_string()
                            })?;
                        self.emit_graph_map_edges(handle, node, weight, &new_weight, callback)
                    })());
                }
            }
            if method == "mapNodes" {
                if let Some(callback) = args.first() {
                    return Some((|| {
                        let handle = self.emit_expr(object)?.into_pointer_value();
                        let new_node = self
                            .infer_callback_return_type(callback, &[(**node).clone()])
                            .ok_or_else(|| {
                                "error: cannot infer `mapNodes` callback return type".to_string()
                            })?;
                        self.emit_graph_map_nodes(handle, node, weight, &new_node, callback)
                    })());
                }
            }
        }
        if let Some(target) = tyrus_core::algorithm::algorithm_method_target(&ty_name, method) {
            let mut full_args = vec![object.clone()];
            full_args.extend(args.iter().cloned());
            let map_value_ty = match &obj_ty {
                Type::SortedMap(_, value) => Some(value.as_ref()),
                Type::Graph(_, weight) => Some(weight.as_ref()),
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
            } else if matches!(target, tyrus_core::algorithm::GRAPH_EDGE_TARGET) {
                match &obj_ty {
                    Type::Graph(_, weight) => Some(Type::Optional(Box::new((**weight).clone()))),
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

        if matches!(
            target,
            tyrus_core::algorithm::BUBBLE_SORT_INFO_TARGET
                | tyrus_core::algorithm::BINARY_SEARCH_INFO_TARGET
                | tyrus_core::algorithm::INTERPOLATION_SEARCH_INFO_TARGET
                | tyrus_core::algorithm::EXPONENTIAL_SEARCH_INFO_TARGET
                | tyrus_core::algorithm::QUICKSELECT_INFO_TARGET
        ) {
            let bubble = target == tyrus_core::algorithm::BUBBLE_SORT_INFO_TARGET;
            if args.len() != if bubble { 1 } else { 2 } {
                return Err("error: study algorithm received an invalid argument count".into());
            }
            let array_ty = Type::Array(Box::new(Type::I32));
            let input = self.emit_expr_as(&args[0], &array_ty)?;
            let input_slot = self
                .builder
                .build_alloca(self.llvm_type(&array_ty), "bubble_sort_info.input")
                .map_err(|error| error.to_string())?;
            self.builder
                .build_store(input_slot, input)
                .map_err(|error| error.to_string())?;
            let (result_name, runtime_name) = match target {
                tyrus_core::algorithm::BUBBLE_SORT_INFO_TARGET => {
                    ("BubbleSortInfo", "tyrus_algorithm_bubble_sort_info")
                }
                tyrus_core::algorithm::BINARY_SEARCH_INFO_TARGET => {
                    ("SearchInfo", "tyrus_algorithm_binary_search_info")
                }
                tyrus_core::algorithm::INTERPOLATION_SEARCH_INFO_TARGET => (
                    "InterpolationSearchInfo",
                    "tyrus_algorithm_interpolation_search_info",
                ),
                tyrus_core::algorithm::EXPONENTIAL_SEARCH_INFO_TARGET => (
                    "ExponentialSearchInfo",
                    "tyrus_algorithm_exponential_search_info",
                ),
                tyrus_core::algorithm::QUICKSELECT_INFO_TARGET => {
                    ("SelectionInfo", "tyrus_algorithm_quickselect_info")
                }
                _ => unreachable!(),
            };
            let result_ty = Type::Named(result_name.to_string());
            let llvm_result_ty = self.llvm_type(&result_ty);
            let output = self
                .builder
                .build_alloca(llvm_result_ty, "study_info.output")
                .map_err(|error| error.to_string())?;
            self.builder
                .build_store(output, llvm_result_ty.const_zero())
                .map_err(|error| error.to_string())?;
            let query = if bubble {
                None
            } else if target == tyrus_core::algorithm::QUICKSELECT_INFO_TARGET {
                Some(self.emit_expr_as(&args[1], &Type::Usize)?)
            } else {
                Some(self.emit_expr_as(&args[1], &Type::I32)?)
            };
            let mut parameter_types = vec![pointer.into()];
            if let Some(query) = query {
                parameter_types.push(query.get_type().into());
            }
            parameter_types.push(pointer.into());
            let function = self.declare_libc_fn(
                runtime_name,
                &parameter_types,
                Some(self.context.i32_type().into()),
            );
            let mut call_args = vec![input_slot.into()];
            if let Some(query) = query {
                call_args.push(query.into());
            }
            call_args.push(output.into());
            self.builder
                .build_call(function, &call_args, "study_info.call")
                .map_err(|error| error.to_string())?;
            let result = self
                .builder
                .build_load(llvm_result_ty, output, "study_info.result")
                .map_err(|error| error.to_string())?;
            self.record_owned_native_result(result, result_ty);
            return Ok(result);
        }

        if matches!(
            target,
            tyrus_core::algorithm::MERGE_SORT_TARGET
                | tyrus_core::algorithm::QUICK_SORT_TARGET
                | tyrus_core::algorithm::HEAP_SORT_TARGET
                | tyrus_core::algorithm::COUNTING_SORT_TARGET
                | tyrus_core::algorithm::RADIX_SORT_TARGET
                | tyrus_core::algorithm::BUCKET_SORT_TARGET
                | tyrus_core::algorithm::TIM_SORT_TARGET
                | tyrus_core::algorithm::INSERTION_SORT_TARGET
                | tyrus_core::algorithm::SHELL_SORT_TARGET
                | tyrus_core::algorithm::SELECTION_SORT_TARGET
                | tyrus_core::algorithm::BUBBLE_SORT_TARGET
                | tyrus_core::algorithm::SHAKER_SORT_TARGET
        ) {
            return self.emit_sorting_algorithm_call(target, args);
        }
        if matches!(
            target,
            tyrus_core::algorithm::QUICKSELECT_TARGET
                | tyrus_core::algorithm::BINARY_SEARCH_TARGET
                | tyrus_core::algorithm::INTERPOLATION_SEARCH_TARGET
                | tyrus_core::algorithm::EXPONENTIAL_SEARCH_TARGET
                | tyrus_core::algorithm::QUICKSELECT_INFO_TARGET
                | tyrus_core::algorithm::BINARY_SEARCH_INFO_TARGET
                | tyrus_core::algorithm::INTERPOLATION_SEARCH_INFO_TARGET
                | tyrus_core::algorithm::EXPONENTIAL_SEARCH_INFO_TARGET
        ) {
            return self.emit_search_algorithm_call(target, args);
        }

        if matches!(
            target,
            tyrus_core::algorithm::IDDFS_TARGET
                | tyrus_core::algorithm::IDDFS_INFO_TARGET
                | tyrus_core::algorithm::DIJKSTRA_TARGET
                | tyrus_core::algorithm::DIJKSTRA_INFO_TARGET
                | tyrus_core::algorithm::A_STAR_TARGET
                | tyrus_core::algorithm::A_STAR_INFO_TARGET
                | tyrus_core::algorithm::BELLMAN_FORD_TARGET
                | tyrus_core::algorithm::BELLMAN_FORD_INFO_TARGET
                | tyrus_core::algorithm::FLOYD_WARSHALL_TARGET
                | tyrus_core::algorithm::FLOYD_WARSHALL_INFO_TARGET
                | tyrus_core::algorithm::SPFA_TARGET
                | tyrus_core::algorithm::SPFA_INFO_TARGET
                | tyrus_core::algorithm::JOHNSON_TARGET
                | tyrus_core::algorithm::JOHNSON_INFO_TARGET
                | tyrus_core::algorithm::KRUSKAL_TARGET
                | tyrus_core::algorithm::KRUSKAL_INFO_TARGET
                | tyrus_core::algorithm::PRIM_TARGET
                | tyrus_core::algorithm::PRIM_INFO_TARGET
                | tyrus_core::algorithm::BORUVKA_TARGET
                | tyrus_core::algorithm::BORUVKA_INFO_TARGET
                | tyrus_core::algorithm::STEINER_TREE_TARGET
                | tyrus_core::algorithm::STEINER_TREE_INFO_TARGET
                | tyrus_core::algorithm::EDMONDS_KARP_TARGET
                | tyrus_core::algorithm::DINIC_TARGET
                | tyrus_core::algorithm::PUSH_RELABEL_TARGET
                | tyrus_core::algorithm::MIN_CUT_TARGET
                | tyrus_core::algorithm::MIN_COST_MAX_FLOW_TARGET
                | tyrus_core::algorithm::EDMONDS_KARP_INFO_TARGET
                | tyrus_core::algorithm::DINIC_INFO_TARGET
                | tyrus_core::algorithm::PUSH_RELABEL_INFO_TARGET
                | tyrus_core::algorithm::MIN_CUT_INFO_TARGET
                | tyrus_core::algorithm::MIN_COST_MAX_FLOW_INFO_TARGET
                | tyrus_core::algorithm::TOPOLOGICAL_KAHN_TARGET
                | tyrus_core::algorithm::TOPOLOGICAL_DFS_TARGET
                | tyrus_core::algorithm::TOPOLOGICAL_KAHN_INFO_TARGET
                | tyrus_core::algorithm::TOPOLOGICAL_DFS_INFO_TARGET
                | tyrus_core::algorithm::TARJAN_SCC_INFO_TARGET
                | tyrus_core::algorithm::KOSARAJU_SCC_INFO_TARGET
                | tyrus_core::algorithm::FLEURY_EULERIAN_INFO_TARGET
                | tyrus_core::algorithm::HIERHOLZER_EULERIAN_INFO_TARGET
                | tyrus_core::algorithm::FIND_BRIDGES_INFO_TARGET
                | tyrus_core::algorithm::FIND_CUT_VERTICES_INFO_TARGET
                | tyrus_core::algorithm::BICONNECTED_COMPONENTS_INFO_TARGET
                | tyrus_core::algorithm::EDMONDS_BLOSSOM_INFO_TARGET
                | tyrus_core::algorithm::HUNGARIAN_INFO_TARGET
                | tyrus_core::algorithm::TARJAN_SCC_TARGET
                | tyrus_core::algorithm::KOSARAJU_SCC_TARGET
                | tyrus_core::algorithm::FLEURY_EULERIAN_TARGET
                | tyrus_core::algorithm::HIERHOLZER_EULERIAN_TARGET
                | tyrus_core::algorithm::FIND_BRIDGES_TARGET
                | tyrus_core::algorithm::FIND_CUT_VERTICES_TARGET
                | tyrus_core::algorithm::BICONNECTED_COMPONENTS_TARGET
                | tyrus_core::algorithm::EDMONDS_BLOSSOM_TARGET
                | tyrus_core::algorithm::HUNGARIAN_TARGET
        ) {
            return if target == tyrus_core::algorithm::HUNGARIAN_TARGET {
                self.emit_hungarian_algorithm_call(args)
            } else if target == tyrus_core::algorithm::TOPOLOGICAL_KAHN_INFO_TARGET {
                self.emit_topological_kahn_info_call(args)
            } else if target == tyrus_core::algorithm::TOPOLOGICAL_DFS_INFO_TARGET {
                self.emit_topological_dfs_info_call(args)
            } else if matches!(
                target,
                tyrus_core::algorithm::TARJAN_SCC_INFO_TARGET
                    | tyrus_core::algorithm::KOSARAJU_SCC_INFO_TARGET
            ) {
                self.emit_scc_info_call(target, args)
            } else if matches!(
                target,
                tyrus_core::algorithm::FLEURY_EULERIAN_INFO_TARGET
                    | tyrus_core::algorithm::HIERHOLZER_EULERIAN_INFO_TARGET
            ) {
                self.emit_euler_info_call(target, args)
            } else if matches!(
                target,
                tyrus_core::algorithm::FIND_BRIDGES_INFO_TARGET
                    | tyrus_core::algorithm::FIND_CUT_VERTICES_INFO_TARGET
                    | tyrus_core::algorithm::BICONNECTED_COMPONENTS_INFO_TARGET
            ) {
                self.emit_connectivity_info_call(target, args)
            } else if matches!(
                target,
                tyrus_core::algorithm::EDMONDS_BLOSSOM_INFO_TARGET
                    | tyrus_core::algorithm::HUNGARIAN_INFO_TARGET
            ) {
                self.emit_matching_info_call(target, args)
            } else if matches!(
                target,
                tyrus_core::algorithm::TOPOLOGICAL_KAHN_TARGET
                    | tyrus_core::algorithm::TOPOLOGICAL_DFS_TARGET
                    | tyrus_core::algorithm::TARJAN_SCC_TARGET
                    | tyrus_core::algorithm::KOSARAJU_SCC_TARGET
                    | tyrus_core::algorithm::FLEURY_EULERIAN_TARGET
                    | tyrus_core::algorithm::HIERHOLZER_EULERIAN_TARGET
                    | tyrus_core::algorithm::FIND_BRIDGES_TARGET
                    | tyrus_core::algorithm::FIND_CUT_VERTICES_TARGET
                    | tyrus_core::algorithm::BICONNECTED_COMPONENTS_TARGET
                    | tyrus_core::algorithm::EDMONDS_BLOSSOM_TARGET
            ) {
                self.emit_structure_algorithm_call(target, args)
            } else if matches!(
                target,
                tyrus_core::algorithm::EDMONDS_KARP_TARGET
                    | tyrus_core::algorithm::DINIC_TARGET
                    | tyrus_core::algorithm::PUSH_RELABEL_TARGET
                    | tyrus_core::algorithm::MIN_CUT_TARGET
                    | tyrus_core::algorithm::MIN_COST_MAX_FLOW_TARGET
            ) {
                self.emit_flow_algorithm_call(target, args)
            } else if matches!(
                target,
                tyrus_core::algorithm::EDMONDS_KARP_INFO_TARGET
                    | tyrus_core::algorithm::DINIC_INFO_TARGET
                    | tyrus_core::algorithm::PUSH_RELABEL_INFO_TARGET
                    | tyrus_core::algorithm::MIN_CUT_INFO_TARGET
                    | tyrus_core::algorithm::MIN_COST_MAX_FLOW_INFO_TARGET
            ) {
                self.emit_flow_info_algorithm_call(target, args)
            } else if matches!(
                target,
                tyrus_core::algorithm::KRUSKAL_TARGET
                    | tyrus_core::algorithm::KRUSKAL_INFO_TARGET
                    | tyrus_core::algorithm::PRIM_TARGET
                    | tyrus_core::algorithm::PRIM_INFO_TARGET
                    | tyrus_core::algorithm::BORUVKA_TARGET
                    | tyrus_core::algorithm::BORUVKA_INFO_TARGET
                    | tyrus_core::algorithm::STEINER_TREE_TARGET
                    | tyrus_core::algorithm::STEINER_TREE_INFO_TARGET
            ) {
                self.emit_mst_algorithm_call(target, args)
            } else {
                self.emit_path_algorithm_call(target, args)
            };
        }

        let result = match target {
            // bfs/dfs(adj, start) -> usize[]
            tyrus_core::algorithm::BFS_TARGET
            | tyrus_core::algorithm::DFS_TARGET
            | tyrus_core::algorithm::BFS_INFO_TARGET
            | tyrus_core::algorithm::DFS_INFO_TARGET => {
                if args.len() != 2 {
                    return Err("error: graph traversal expects 2 arguments".into());
                }
                let input_ty = self
                    .expr_type_hint(&args[0])
                    .ok_or("error: cannot infer graph traversal input type")?;
                let output_ty = match target {
                    tyrus_core::algorithm::BFS_INFO_TARGET
                    | tyrus_core::algorithm::DFS_INFO_TARGET => {
                        Type::Named("TraversalInfo".to_string())
                    }
                    _ => Type::Array(Box::new(Type::Usize)),
                };
                let output = self
                    .builder
                    .build_alloca(self.llvm_type(&output_ty), "path.traversal.output")
                    .map_err(|e| e.to_string())?;
                self.builder
                    .build_store(output, self.llvm_type(&output_ty).const_zero())
                    .map_err(|e| e.to_string())?;
                let start = self.emit_expr_as(&args[1], &Type::Usize)?;
                let runtime_name = match target {
                    tyrus_core::algorithm::BFS_TARGET => "tyrus_algorithm_bfs",
                    tyrus_core::algorithm::DFS_TARGET => "tyrus_algorithm_dfs",
                    tyrus_core::algorithm::BFS_INFO_TARGET => "tyrus_algorithm_bfs_info",
                    _ => "tyrus_algorithm_dfs_info",
                };
                let result = match transparent_codegen_type(&input_ty) {
                    Type::Graph(_, _) => {
                        let graph = self.emit_expr(&args[0])?;
                        let fn_val = self.declare_libc_fn(
                            &format!("{runtime_name}_graph"),
                            &[pointer.into(), self.usize_type().into(), pointer.into()],
                            None,
                        );
                        self.builder
                            .build_call(
                                fn_val,
                                &[graph.into(), start.into(), output.into()],
                                "path.traversal",
                            )
                            .map_err(|e| e.to_string())?;
                        self.builder
                            .build_load(self.llvm_type(&output_ty), output, "path.traversal.result")
                            .map_err(|e| e.to_string())?
                    }
                    Type::Array(_) => {
                        let adjacency = self.emit_expr_as(&args[0], &input_ty)?.into_struct_value();
                        let data = self
                            .builder
                            .build_extract_value(adjacency, 0, "path.adj.data")
                            .map_err(|e| e.to_string())?;
                        let length = self
                            .builder
                            .build_extract_value(adjacency, 1, "path.adj.length")
                            .map_err(|e| e.to_string())?;
                        let fn_val = self.declare_libc_fn(
                            runtime_name,
                            &[
                                pointer.into(),
                                self.usize_type().into(),
                                self.usize_type().into(),
                                pointer.into(),
                            ],
                            None,
                        );
                        self.builder
                            .build_call(
                                fn_val,
                                &[data.into(), length.into(), start.into(), output.into()],
                                "path.traversal",
                            )
                            .map_err(|e| e.to_string())?;
                        self.builder
                            .build_load(self.llvm_type(&output_ty), output, "path.traversal.result")
                            .map_err(|e| e.to_string())?
                    }
                    _ => {
                        return Err(
                            "error: graph traversal requires an adjacency array or Graph".into(),
                        )
                    }
                };
                self.record_owned_native_result(result, output_ty);
                result
            }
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
            tyrus_core::algorithm::BUBBLE_SORT_NEW_TARGET => {
                if args.len() != 1 {
                    return Err("error: `BubbleSort` expects 1 argument".into());
                }
                let array_ty = Type::Array(Box::new(Type::I32));
                let values = self.emit_expr_as(&args[0], &array_ty)?;
                let input = self
                    .builder
                    .build_alloca(self.llvm_type(&array_ty), "bubble_sort.input")
                    .map_err(|error| error.to_string())?;
                self.builder
                    .build_store(input, values)
                    .map_err(|error| error.to_string())?;
                let function = self.declare_libc_fn(
                    "tyrus_bubble_sort_new",
                    &[pointer.into()],
                    Some(pointer.into()),
                );
                self.builder
                    .build_call(function, &[input.into()], "bubble_sort.new")
                    .map_err(|error| error.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: BubbleSort constructor returned no value")?
            }
            tyrus_core::algorithm::BUBBLE_SORT_STEP_TARGET
            | tyrus_core::algorithm::BUBBLE_SORT_DONE_TARGET
            | tyrus_core::algorithm::BUBBLE_SORT_SWAPPED_TARGET => {
                if args.len() != 1 {
                    return Err("error: BubbleSort method expects 0 arguments".into());
                }
                let handle = self.emit_expr(&args[0])?;
                let runtime = match target {
                    tyrus_core::algorithm::BUBBLE_SORT_STEP_TARGET => "tyrus_bubble_sort_step",
                    tyrus_core::algorithm::BUBBLE_SORT_DONE_TARGET => "tyrus_bubble_sort_done",
                    _ => "tyrus_bubble_sort_swapped",
                };
                let function = self.declare_libc_fn(
                    runtime,
                    &[pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(function, &[handle.into()], "bubble_sort.bool")
                    .map_err(|error| error.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: BubbleSort method returned no value")?
            }
            tyrus_core::algorithm::BUBBLE_SORT_LEFT_TARGET
            | tyrus_core::algorithm::BUBBLE_SORT_RIGHT_TARGET
            | tyrus_core::algorithm::BUBBLE_SORT_PASS_TARGET
            | tyrus_core::algorithm::BUBBLE_SORT_COMPARISONS_TARGET
            | tyrus_core::algorithm::BUBBLE_SORT_SWAPS_TARGET => {
                if args.len() != 1 {
                    return Err("error: BubbleSort method expects 0 arguments".into());
                }
                let handle = self.emit_expr(&args[0])?;
                let runtime = match target {
                    tyrus_core::algorithm::BUBBLE_SORT_LEFT_TARGET => "tyrus_bubble_sort_left",
                    tyrus_core::algorithm::BUBBLE_SORT_RIGHT_TARGET => "tyrus_bubble_sort_right",
                    tyrus_core::algorithm::BUBBLE_SORT_PASS_TARGET => "tyrus_bubble_sort_pass",
                    tyrus_core::algorithm::BUBBLE_SORT_COMPARISONS_TARGET => {
                        "tyrus_bubble_sort_comparisons"
                    }
                    _ => "tyrus_bubble_sort_swaps",
                };
                let function = self.declare_libc_fn(
                    runtime,
                    &[pointer.into()],
                    Some(self.usize_type().into()),
                );
                self.builder
                    .build_call(function, &[handle.into()], "bubble_sort.metric")
                    .map_err(|error| error.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .ok_or("error: BubbleSort metric returned no value")?
            }
            tyrus_core::algorithm::BUBBLE_SORT_RUN_TARGET
            | tyrus_core::algorithm::BUBBLE_SORT_VALUES_TARGET => {
                if args.len() != 1 {
                    return Err("error: BubbleSort method expects 0 arguments".into());
                }
                let handle = self.emit_expr(&args[0])?;
                let array_ty = Type::Array(Box::new(Type::I32));
                let output = self
                    .builder
                    .build_alloca(self.llvm_type(&array_ty), "bubble_sort.output")
                    .map_err(|error| error.to_string())?;
                self.builder
                    .build_store(output, self.llvm_type(&array_ty).const_zero())
                    .map_err(|error| error.to_string())?;
                let runtime = if target == tyrus_core::algorithm::BUBBLE_SORT_RUN_TARGET {
                    "tyrus_bubble_sort_run"
                } else {
                    "tyrus_bubble_sort_values"
                };
                let function = self.declare_libc_fn(
                    runtime,
                    &[pointer.into(), pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(
                        function,
                        &[handle.into(), output.into()],
                        "bubble_sort.array",
                    )
                    .map_err(|error| error.to_string())?;
                let result = self
                    .builder
                    .build_load(
                        self.llvm_type(&array_ty),
                        output,
                        "bubble_sort.array.result",
                    )
                    .map_err(|error| error.to_string())?;
                self.record_owned_native_result(result, array_ty);
                result
            }
            tyrus_core::algorithm::BUBBLE_SORT_RESET_TARGET => {
                if args.len() != 1 {
                    return Err("error: `reset` expects 0 arguments".into());
                }
                let handle = self.emit_expr(&args[0])?;
                let function =
                    self.declare_libc_fn("tyrus_bubble_sort_reset", &[pointer.into()], None);
                self.builder
                    .build_call(function, &[handle.into()], "bubble_sort.reset")
                    .map_err(|error| error.to_string())?;
                self.context.i32_type().const_zero().into()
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
            // Graph.new() -> *mut TyrusGraph
            tyrus_core::algorithm::GRAPH_NEW_TARGET => {
                if !args.is_empty() {
                    return Err("error: `Graph` expects 0 arguments".into());
                }
                let node_ty = element_type.ok_or_else(|| {
                    "error: `Graph` requires type arguments like `Graph<string, number>()`"
                        .to_string()
                })?;
                let weight_ty = value_type.ok_or_else(|| {
                    "error: `Graph` requires a weight type argument like `Graph<string, number>()`"
                        .to_string()
                })?;
                let node_size = self.type_size(node_ty)?;
                let weight_size = self.type_size(weight_ty)?;
                let node_tag = self
                    .context
                    .i8_type()
                    .const_int(graph_type_tag(node_ty), false);
                let weight_tag = self
                    .context
                    .i8_type()
                    .const_int(graph_type_tag(weight_ty), false);
                let fn_val = self.declare_libc_fn(
                    "tyrus_graph_new",
                    &[
                        self.context.i64_type().into(),
                        self.context.i64_type().into(),
                        self.context.i8_type().into(),
                        self.context.i8_type().into(),
                    ],
                    Some(pointer.into()),
                );
                self.builder
                    .build_call(
                        fn_val,
                        &[
                            node_size.into(),
                            weight_size.into(),
                            node_tag.into(),
                            weight_tag.into(),
                        ],
                        "graph.new",
                    )
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // Graph.addNode(node) -> void
            tyrus_core::algorithm::GRAPH_ADD_NODE_TARGET => {
                if args.len() != 2 {
                    return Err("error: `addNode` expects 1 argument".into());
                }
                let graph = self.emit_expr(&args[0])?;
                let node_ty = element_type
                    .ok_or_else(|| "error: cannot infer node type for `addNode`".to_string())?;
                let node = self.emit_expr_as(&args[1], node_ty)?;
                let slot = self.emit_value_slot(node, node_ty);
                let fn_val = self.declare_libc_fn(
                    "tyrus_graph_add_node",
                    &[pointer.into(), pointer.into()],
                    None,
                );
                self.builder
                    .build_call(fn_val, &[graph.into(), slot.into()], "graph.add_node")
                    .map_err(|e| e.to_string())?;
                self.context.i32_type().const_int(0, false).into()
            }
            // Graph.addEdge(source, target, weight) -> void
            tyrus_core::algorithm::GRAPH_ADD_EDGE_TARGET => {
                if args.len() != 4 {
                    return Err("error: `addEdge` expects 3 arguments".into());
                }
                let graph = self.emit_expr(&args[0])?;
                let node_ty = element_type
                    .ok_or_else(|| "error: cannot infer node type for `addEdge`".to_string())?;
                let weight_ty = value_type
                    .ok_or_else(|| "error: cannot infer weight type for `addEdge`".to_string())?;
                let source = self.emit_expr_as(&args[1], node_ty)?;
                let source_slot = self.emit_value_slot(source, node_ty);
                let target = self.emit_expr_as(&args[2], node_ty)?;
                let target_slot = self.emit_value_slot(target, node_ty);
                let weight = self.emit_expr_as(&args[3], weight_ty)?;
                let weight_slot = self.emit_value_slot(weight, weight_ty);
                let fn_val = self.declare_libc_fn(
                    "tyrus_graph_add_edge",
                    &[
                        pointer.into(),
                        pointer.into(),
                        pointer.into(),
                        pointer.into(),
                    ],
                    None,
                );
                self.builder
                    .build_call(
                        fn_val,
                        &[
                            graph.into(),
                            source_slot.into(),
                            target_slot.into(),
                            weight_slot.into(),
                        ],
                        "graph.add_edge",
                    )
                    .map_err(|e| e.to_string())?;
                self.context.i32_type().const_int(0, false).into()
            }
            // Graph.removeNode(node) -> bool
            tyrus_core::algorithm::GRAPH_REMOVE_NODE_TARGET => {
                if args.len() != 2 {
                    return Err("error: `removeNode` expects 1 argument".into());
                }
                let graph = self.emit_expr(&args[0])?;
                let node_ty = element_type
                    .ok_or_else(|| "error: cannot infer node type for `removeNode`".to_string())?;
                let node = self.emit_expr_as(&args[1], node_ty)?;
                let slot = self.emit_value_slot(node, node_ty);
                let fn_val = self.declare_libc_fn(
                    "tyrus_graph_remove_node",
                    &[pointer.into(), pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[graph.into(), slot.into()], "graph.remove_node")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // Graph.removeEdge(source, target) -> bool
            tyrus_core::algorithm::GRAPH_REMOVE_EDGE_TARGET => {
                if args.len() != 3 {
                    return Err("error: `removeEdge` expects 2 arguments".into());
                }
                let graph = self.emit_expr(&args[0])?;
                let node_ty = element_type
                    .ok_or_else(|| "error: cannot infer node type for `removeEdge`".to_string())?;
                let source = self.emit_expr_as(&args[1], node_ty)?;
                let source_slot = self.emit_value_slot(source, node_ty);
                let target = self.emit_expr_as(&args[2], node_ty)?;
                let target_slot = self.emit_value_slot(target, node_ty);
                let fn_val = self.declare_libc_fn(
                    "tyrus_graph_remove_edge",
                    &[pointer.into(), pointer.into(), pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(
                        fn_val,
                        &[graph.into(), source_slot.into(), target_slot.into()],
                        "graph.remove_edge",
                    )
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // Graph.hasNode(node) -> bool
            tyrus_core::algorithm::GRAPH_HAS_NODE_TARGET => {
                if args.len() != 2 {
                    return Err("error: `hasNode` expects 1 argument".into());
                }
                let graph = self.emit_expr(&args[0])?;
                let node_ty = element_type
                    .ok_or_else(|| "error: cannot infer node type for `hasNode`".to_string())?;
                let node = self.emit_expr_as(&args[1], node_ty)?;
                let slot = self.emit_value_slot(node, node_ty);
                let fn_val = self.declare_libc_fn(
                    "tyrus_graph_has_node",
                    &[pointer.into(), pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[graph.into(), slot.into()], "graph.has_node")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // Graph.hasEdge(source, target) -> bool
            tyrus_core::algorithm::GRAPH_HAS_EDGE_TARGET => {
                if args.len() != 3 {
                    return Err("error: `hasEdge` expects 2 arguments".into());
                }
                let graph = self.emit_expr(&args[0])?;
                let node_ty = element_type
                    .ok_or_else(|| "error: cannot infer node type for `hasEdge`".to_string())?;
                let source = self.emit_expr_as(&args[1], node_ty)?;
                let source_slot = self.emit_value_slot(source, node_ty);
                let target = self.emit_expr_as(&args[2], node_ty)?;
                let target_slot = self.emit_value_slot(target, node_ty);
                let fn_val = self.declare_libc_fn(
                    "tyrus_graph_has_edge",
                    &[pointer.into(), pointer.into(), pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(
                        fn_val,
                        &[graph.into(), source_slot.into(), target_slot.into()],
                        "graph.has_edge",
                    )
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // Graph.edge(source, target) -> W? (freshly allocated box)
            tyrus_core::algorithm::GRAPH_EDGE_TARGET => {
                if args.len() != 3 {
                    return Err("error: `edge` expects 2 arguments".into());
                }
                let graph = self.emit_expr(&args[0])?;
                let node_ty = element_type
                    .ok_or_else(|| "error: cannot infer node type for `edge`".to_string())?;
                let source = self.emit_expr_as(&args[1], node_ty)?;
                let source_slot = self.emit_value_slot(source, node_ty);
                let target = self.emit_expr_as(&args[2], node_ty)?;
                let target_slot = self.emit_value_slot(target, node_ty);
                let fn_val = self.declare_libc_fn(
                    "tyrus_graph_edge",
                    &[pointer.into(), pointer.into(), pointer.into()],
                    Some(pointer.into()),
                );
                self.builder
                    .build_call(
                        fn_val,
                        &[graph.into(), source_slot.into(), target_slot.into()],
                        "graph.edge",
                    )
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // Graph.neighbors(node) -> N[] (freshly allocated, including strings)
            tyrus_core::algorithm::GRAPH_NEIGHBORS_TARGET => {
                if args.len() != 2 {
                    return Err("error: `neighbors` expects 1 argument".into());
                }
                let graph = self.emit_expr(&args[0])?;
                let node_ty = element_type
                    .ok_or_else(|| "error: cannot infer node type for `neighbors`".to_string())?;
                let node = self.emit_expr_as(&args[1], node_ty)?;
                let slot = self.emit_value_slot(node, node_ty);
                let array_ty = Type::Array(Box::new(node_ty.clone()));
                let output = self
                    .builder
                    .build_alloca(self.llvm_type(&array_ty), "graph.neighbors.output")
                    .map_err(|e| e.to_string())?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_graph_neighbors",
                    &[pointer.into(), pointer.into(), pointer.into()],
                    None,
                );
                self.builder
                    .build_call(
                        fn_val,
                        &[graph.into(), slot.into(), output.into()],
                        "graph.neighbors",
                    )
                    .map_err(|e| e.to_string())?;
                let result = self
                    .builder
                    .build_load(self.llvm_type(&array_ty), output, "graph.neighbors.result")
                    .map_err(|e| e.to_string())?;
                self.record_owned_native_result(result, array_ty);
                result
            }
            // Graph.degree(node) -> usize
            tyrus_core::algorithm::GRAPH_DEGREE_TARGET => {
                if args.len() != 2 {
                    return Err("error: `degree` expects 1 argument".into());
                }
                let graph = self.emit_expr(&args[0])?;
                let node_ty = element_type
                    .ok_or_else(|| "error: cannot infer node type for `degree`".to_string())?;
                let node = self.emit_expr_as(&args[1], node_ty)?;
                let slot = self.emit_value_slot(node, node_ty);
                let fn_val = self.declare_libc_fn(
                    "tyrus_graph_degree",
                    &[pointer.into(), pointer.into()],
                    Some(self.usize_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[graph.into(), slot.into()], "graph.degree")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // Graph.nodeCount()/edgeCount() -> usize
            tyrus_core::algorithm::GRAPH_NODE_COUNT_TARGET
            | tyrus_core::algorithm::GRAPH_EDGE_COUNT_TARGET => {
                if args.len() != 1 {
                    return Err("error: `nodeCount`/`edgeCount` expect 0 arguments".into());
                }
                let graph = self.emit_expr(&args[0])?;
                let (runtime_name, label) = match target {
                    tyrus_core::algorithm::GRAPH_NODE_COUNT_TARGET => {
                        ("tyrus_graph_node_count", "graph.node_count")
                    }
                    _ => ("tyrus_graph_edge_count", "graph.edge_count"),
                };
                let fn_val = self.declare_libc_fn(
                    runtime_name,
                    &[pointer.into()],
                    Some(self.usize_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[graph.into()], label)
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // Graph.isEmpty() -> bool
            tyrus_core::algorithm::GRAPH_IS_EMPTY_TARGET => {
                if args.len() != 1 {
                    return Err("error: `isEmpty` expects 0 arguments".into());
                }
                let graph = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_graph_is_empty",
                    &[pointer.into()],
                    Some(self.context.bool_type().into()),
                );
                self.builder
                    .build_call(fn_val, &[graph.into()], "graph.is_empty")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
            }
            // Graph.nodes() -> N[] (freshly allocated, including strings)
            tyrus_core::algorithm::GRAPH_NODES_TARGET => {
                if args.len() != 1 {
                    return Err("error: `nodes` expects 0 arguments".into());
                }
                let graph = self.emit_expr(&args[0])?;
                let node_ty = element_type
                    .ok_or_else(|| "error: cannot infer node type for `nodes`".to_string())?;
                let result =
                    self.emit_graph_fill_nodes(graph, node_ty, "tyrus_graph_nodes", "graph.nodes")?;
                self.record_owned_native_result(result, Type::Array(Box::new(node_ty.clone())));
                result
            }
            // Graph edgesSources()/edgesTargets() -> N[] (internal: `edges()`).
            // These deliberately do *not* register ownership: `edges()` frees
            // the buffers itself and moves the elements into its tuples.
            tyrus_core::algorithm::GRAPH_EDGES_SOURCES_TARGET
            | tyrus_core::algorithm::GRAPH_EDGES_TARGETS_TARGET => {
                if args.len() != 1 {
                    return Err(
                        "error: internal `edgesSources`/`edgesTargets` take the graph".into(),
                    );
                }
                let graph = self.emit_expr(&args[0])?;
                let node_ty = element_type
                    .ok_or_else(|| "error: cannot infer node type for `edges`".to_string())?;
                let (runtime_name, label) = match target {
                    tyrus_core::algorithm::GRAPH_EDGES_SOURCES_TARGET => {
                        ("tyrus_graph_edges_sources", "graph.edges.sources")
                    }
                    _ => ("tyrus_graph_edges_targets", "graph.edges.targets"),
                };
                self.emit_graph_fill_nodes(graph, node_ty, runtime_name, label)?
            }
            // Graph edgesWeights() -> W[] (internal: `edges()`).
            tyrus_core::algorithm::GRAPH_EDGES_WEIGHTS_TARGET => {
                if args.len() != 1 {
                    return Err("error: internal `edgesWeights` takes the graph".into());
                }
                let graph = self.emit_expr(&args[0])?;
                let weight_ty = value_type
                    .ok_or_else(|| "error: cannot infer weight type for `edges`".to_string())?;
                let array_ty = Type::Array(Box::new(weight_ty.clone()));
                let output = self
                    .builder
                    .build_alloca(self.llvm_type(&array_ty), "graph.edges.weights.output")
                    .map_err(|e| e.to_string())?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_graph_edges_weights",
                    &[pointer.into(), pointer.into()],
                    None,
                );
                self.builder
                    .build_call(
                        fn_val,
                        &[graph.into(), output.into()],
                        "graph.edges.weights",
                    )
                    .map_err(|e| e.to_string())?;
                self.builder
                    .build_load(
                        self.llvm_type(&array_ty),
                        output,
                        "graph.edges.weights.result",
                    )
                    .map_err(|e| e.to_string())?
            }
            // Graph.reverse() -> Graph<N, W> (fresh handle the caller owns)
            tyrus_core::algorithm::GRAPH_REVERSE_TARGET => {
                if args.len() != 1 {
                    return Err("error: `reverse` expects 0 arguments".into());
                }
                let graph = self.emit_expr(&args[0])?;
                let fn_val = self.declare_libc_fn(
                    "tyrus_graph_reverse",
                    &[pointer.into()],
                    Some(pointer.into()),
                );
                let result = self
                    .builder
                    .build_call(fn_val, &[graph.into()], "graph.reverse")
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                self.record_owned_native_result(
                    result,
                    Type::Graph(
                        Box::new(element_type.cloned().unwrap_or(Type::Unknown)),
                        Box::new(value_type.cloned().unwrap_or(Type::Unknown)),
                    ),
                );
                result
            }
            // Graph.toDot()/toString() -> string (freshly allocated C string)
            tyrus_core::algorithm::GRAPH_TO_DOT_TARGET
            | tyrus_core::algorithm::GRAPH_TO_STRING_TARGET => {
                if args.len() != 1 {
                    return Err("error: `toDot`/`toString` expect 0 arguments".into());
                }
                let graph = self.emit_expr(&args[0])?;
                let (runtime_name, label) = match target {
                    tyrus_core::algorithm::GRAPH_TO_DOT_TARGET => {
                        ("tyrus_graph_to_dot", "graph.to_dot")
                    }
                    _ => ("tyrus_graph_to_string", "graph.to_string"),
                };
                let fn_val =
                    self.declare_libc_fn(runtime_name, &[pointer.into()], Some(pointer.into()));
                let result = self
                    .builder
                    .build_call(fn_val, &[graph.into()], label)
                    .map_err(|e| e.to_string())?
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                self.record_owned_native_result(result, Type::Str);
                result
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

    /// Fills a freshly allocated array buffer from a graph filler and returns
    /// the array struct value. The array owns the buffer (and, for string
    /// elements, its own copies of the strings).
    fn emit_graph_fill_nodes(
        &mut self,
        graph: BasicValueEnum<'ctx>,
        node_ty: &Type,
        runtime_name: &str,
        label: &str,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let array_ty = Type::Array(Box::new(node_ty.clone()));
        let output = self
            .builder
            .build_alloca(self.llvm_type(&array_ty), "graph.fill.output")
            .map_err(|e| e.to_string())?;
        let fn_val = self.declare_libc_fn(runtime_name, &[pointer.into(), pointer.into()], None);
        self.builder
            .build_call(fn_val, &[graph.into(), output.into()], label)
            .map_err(|e| e.to_string())?;
        self.builder
            .build_load(self.llvm_type(&array_ty), output, "graph.fill.result")
            .map_err(|e| e.to_string())
    }

    fn emit_graph_fill_weights(
        &mut self,
        handle: PointerValue<'ctx>,
        weight_ty: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let array_ty = Type::Array(Box::new(weight_ty.clone()));
        let output = self
            .builder
            .build_alloca(self.llvm_type(&array_ty), "graph.edges.weights.output")
            .map_err(|e| e.to_string())?;
        let fn_val = self.declare_libc_fn(
            "tyrus_graph_edges_weights",
            &[pointer.into(), pointer.into()],
            None,
        );
        self.builder
            .build_call(
                fn_val,
                &[handle.into(), output.into()],
                "graph.edges.weights",
            )
            .map_err(|e| e.to_string())?;
        self.builder
            .build_load(
                self.llvm_type(&array_ty),
                output,
                "graph.edges.weights.result",
            )
            .map_err(|e| e.to_string())
    }

    fn emit_graph_new_handle(
        &mut self,
        node_ty: &Type,
        weight_ty: &Type,
    ) -> Result<PointerValue<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let node_size = self.type_size(node_ty)?;
        let weight_size = self.type_size(weight_ty)?;
        let node_tag = self
            .context
            .i8_type()
            .const_int(graph_type_tag(node_ty), false);
        let weight_tag = self
            .context
            .i8_type()
            .const_int(graph_type_tag(weight_ty), false);
        let fn_val = self.declare_libc_fn(
            "tyrus_graph_new",
            &[
                self.context.i64_type().into(),
                self.context.i64_type().into(),
                self.context.i8_type().into(),
                self.context.i8_type().into(),
            ],
            Some(pointer.into()),
        );
        let result = self
            .builder
            .build_call(
                fn_val,
                &[
                    node_size.into(),
                    weight_size.into(),
                    node_tag.into(),
                    weight_tag.into(),
                ],
                "graph.map.new",
            )
            .map_err(|e| e.to_string())?
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        Ok(result)
    }

    fn emit_graph_array_element(
        &self,
        data: PointerValue<'ctx>,
        element_ty: &Type,
        index: IntValue<'ctx>,
        name: &str,
    ) -> BasicValueEnum<'ctx> {
        let llvm_element = self.llvm_type(element_ty);
        let slot = unsafe {
            self.builder
                .build_gep(llvm_element, data, &[index], name)
                .unwrap()
        };
        self.builder.build_load(llvm_element, slot, name).unwrap()
    }

    /// Frees an intermediate array produced by a graph filler. String elements
    /// are released through the runtime drop; anything else is a raw buffer
    /// whose elements were already copied (never moved) out of it.
    fn emit_graph_free_collection_array(&mut self, value: BasicValueEnum<'ctx>, element_ty: &Type) {
        if matches!(transparent_codegen_type(element_ty), Type::Str) {
            let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
            let array_ty = Type::Array(Box::new(element_ty.clone()));
            let slot = self
                .builder
                .build_alloca(self.llvm_type(&array_ty), "graph.intermediate.array")
                .unwrap();
            self.builder.build_store(slot, value).unwrap();
            let drop_contents =
                self.declare_libc_fn("tyrus_array_drop_string_contents", &[pointer.into()], None);
            self.builder
                .build_call(drop_contents, &[slot.into()], "")
                .unwrap();
        } else {
            self.emit_owned_native_buffer_free(value);
        }
    }

    /// `Graph.edges()` — returns `(source, target, weight)[]` by zipping the
    /// three graph fillers into tuples. The element strings (if any) move from
    /// the intermediate arrays into the tuples, so only the buffers are freed.
    fn emit_graph_edges(
        &mut self,
        handle: PointerValue<'ctx>,
        node_ty: &Type,
        weight_ty: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let sources = self.emit_graph_fill_nodes(
            handle.into(),
            node_ty,
            "tyrus_graph_edges_sources",
            "graph.edges.sources",
        )?;
        let targets = self.emit_graph_fill_nodes(
            handle.into(),
            node_ty,
            "tyrus_graph_edges_targets",
            "graph.edges.targets",
        )?;
        let weights = self.emit_graph_fill_weights(handle, weight_ty)?;
        let sources_struct = sources.into_struct_value();
        let length = self
            .builder
            .build_extract_value(sources_struct, 1, "graph.edges.length")
            .unwrap()
            .into_int_value();
        let source_data = self
            .builder
            .build_extract_value(sources_struct, 0, "graph.edges.source_data")
            .unwrap()
            .into_pointer_value();
        let target_data = self
            .builder
            .build_extract_value(targets.into_struct_value(), 0, "graph.edges.target_data")
            .unwrap()
            .into_pointer_value();
        let weight_data = self
            .builder
            .build_extract_value(weights.into_struct_value(), 0, "graph.edges.weight_data")
            .unwrap()
            .into_pointer_value();
        let tuple_ty = Type::Tuple(vec![node_ty.clone(), node_ty.clone(), weight_ty.clone()]);
        let tuple_llvm = self.llvm_type(&tuple_ty);
        let entry_size = tuple_llvm
            .size_of()
            .ok_or_else(|| "error: graph edge tuple type has no native size".to_string())?;
        let bytes = self
            .builder
            .build_int_mul(entry_size, length, "graph.edges.bytes")
            .unwrap();
        let malloc =
            self.declare_libc_fn("malloc", &[self.usize_type().into()], Some(pointer.into()));
        let data = self
            .builder
            .build_call(malloc, &[bytes.into()], "graph.edges.data")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        self.emit_forward_loop(length, "graph.edges", |this, index| {
            let source =
                this.emit_graph_array_element(source_data, node_ty, index, "graph.edges.source");
            let target =
                this.emit_graph_array_element(target_data, node_ty, index, "graph.edges.target");
            let weight =
                this.emit_graph_array_element(weight_data, weight_ty, index, "graph.edges.weight");
            let mut tuple = tuple_llvm.into_struct_type().get_undef();
            tuple = this
                .builder
                .build_insert_value(tuple, source, 0, "graph.edges.tuple.s")
                .unwrap()
                .into_struct_value();
            tuple = this
                .builder
                .build_insert_value(tuple, target, 1, "graph.edges.tuple.t")
                .unwrap()
                .into_struct_value();
            tuple = this
                .builder
                .build_insert_value(tuple, weight, 2, "graph.edges.tuple.w")
                .unwrap()
                .into_struct_value();
            let dest = unsafe {
                this.builder
                    .build_gep(tuple_llvm, data, &[index], "graph.edges.dest")
                    .unwrap()
            };
            this.builder.build_store(dest, tuple).unwrap();
            Ok(())
        })?;
        self.emit_owned_native_buffer_free(sources);
        self.emit_owned_native_buffer_free(targets);
        self.emit_owned_native_buffer_free(weights);
        let array_ty = self.llvm_type(&Type::Array(Box::new(tuple_ty.clone())));
        let mut result = array_ty.into_struct_type().get_undef();
        result = self
            .builder
            .build_insert_value(result, data, 0, "graph.edges.arr_data")
            .unwrap()
            .into_struct_value();
        result = self
            .builder
            .build_insert_value(result, length, 1, "graph.edges.arr_len")
            .unwrap()
            .into_struct_value();
        result = self
            .builder
            .build_insert_value(result, length, 2, "graph.edges.arr_cap")
            .unwrap()
            .into_struct_value();
        let result = result.into();
        self.record_owned_native_result(result, Type::Array(Box::new(tuple_ty)));
        Ok(result)
    }

    /// `Graph.mapEdges(callback)` — copies the nodes, then maps each edge weight
    /// through the callback and adds the mapped edges to a new graph.
    fn emit_graph_map_edges(
        &mut self,
        handle: PointerValue<'ctx>,
        node_ty: &Type,
        weight_ty: &Type,
        new_weight_ty: &Type,
        callback: &Expr,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let new_graph = self.emit_graph_new_handle(node_ty, new_weight_ty)?;
        let new_graph_ty = Type::Graph(Box::new(node_ty.clone()), Box::new(new_weight_ty.clone()));
        self.record_owned_native_result(new_graph.into(), new_graph_ty);
        let nodes = self.emit_graph_fill_nodes(
            handle.into(),
            node_ty,
            "tyrus_graph_nodes",
            "graph.map_edges.nodes",
        )?;
        let nodes_struct = nodes.into_struct_value();
        let node_count = self
            .builder
            .build_extract_value(nodes_struct, 1, "graph.map_edges.node_count")
            .unwrap()
            .into_int_value();
        let node_data = self
            .builder
            .build_extract_value(nodes_struct, 0, "graph.map_edges.node_data")
            .unwrap()
            .into_pointer_value();
        self.emit_forward_loop(node_count, "graph.map_edges.copy_nodes", |this, index| {
            let node =
                this.emit_graph_array_element(node_data, node_ty, index, "graph.map_edges.node");
            let slot = this.emit_value_slot(node, node_ty);
            let add_node = this.declare_libc_fn(
                "tyrus_graph_add_node",
                &[pointer.into(), pointer.into()],
                None,
            );
            this.builder
                .build_call(
                    add_node,
                    &[new_graph.into(), slot.into()],
                    "graph.map_edges.copy_node",
                )
                .unwrap();
            Ok(())
        })?;
        let sources = self.emit_graph_fill_nodes(
            handle.into(),
            node_ty,
            "tyrus_graph_edges_sources",
            "graph.map_edges.sources",
        )?;
        let targets = self.emit_graph_fill_nodes(
            handle.into(),
            node_ty,
            "tyrus_graph_edges_targets",
            "graph.map_edges.targets",
        )?;
        let weights = self.emit_graph_fill_weights(handle, weight_ty)?;
        let sources_struct = sources.into_struct_value();
        let edge_count = self
            .builder
            .build_extract_value(sources_struct, 1, "graph.map_edges.edge_count")
            .unwrap()
            .into_int_value();
        let source_data = self
            .builder
            .build_extract_value(sources_struct, 0, "graph.map_edges.source_data")
            .unwrap()
            .into_pointer_value();
        let target_data = self
            .builder
            .build_extract_value(
                targets.into_struct_value(),
                0,
                "graph.map_edges.target_data",
            )
            .unwrap()
            .into_pointer_value();
        let weight_data = self
            .builder
            .build_extract_value(
                weights.into_struct_value(),
                0,
                "graph.map_edges.weight_data",
            )
            .unwrap()
            .into_pointer_value();
        let (closure, closure_params) =
            self.emit_callback(callback, &[weight_ty.clone()], new_weight_ty)?;
        self.emit_forward_loop(edge_count, "graph.map_edges", |this, index| {
            let source = this.emit_graph_array_element(
                source_data,
                node_ty,
                index,
                "graph.map_edges.source",
            );
            let target = this.emit_graph_array_element(
                target_data,
                node_ty,
                index,
                "graph.map_edges.target",
            );
            let weight = this.emit_graph_array_element(
                weight_data,
                weight_ty,
                index,
                "graph.map_edges.weight",
            );
            let mapped = this
                .emit_closure_call(closure, &closure_params, new_weight_ty, &[weight])?
                .ok_or("internal: mapEdges callback returned void")?;
            let source_slot = this.emit_value_slot(source, node_ty);
            let target_slot = this.emit_value_slot(target, node_ty);
            let mapped_slot = this.emit_value_slot(mapped, new_weight_ty);
            let add_edge = this.declare_libc_fn(
                "tyrus_graph_add_edge",
                &[
                    pointer.into(),
                    pointer.into(),
                    pointer.into(),
                    pointer.into(),
                ],
                None,
            );
            this.builder
                .build_call(
                    add_edge,
                    &[
                        new_graph.into(),
                        source_slot.into(),
                        target_slot.into(),
                        mapped_slot.into(),
                    ],
                    "graph.map_edges.add_edge",
                )
                .unwrap();
            Ok(())
        })?;
        self.release_synchronous_closure(closure, false)?;
        self.emit_graph_free_collection_array(nodes, node_ty);
        self.emit_graph_free_collection_array(sources, node_ty);
        self.emit_graph_free_collection_array(targets, node_ty);
        self.emit_graph_free_collection_array(weights, weight_ty);
        Ok(new_graph.into())
    }

    /// `Graph.mapNodes(callback)` — maps every node through the callback, adds
    /// the mapped nodes, then re-adds each edge between the mapped endpoints
    /// with its original weight.
    fn emit_graph_map_nodes(
        &mut self,
        handle: PointerValue<'ctx>,
        node_ty: &Type,
        weight_ty: &Type,
        new_node_ty: &Type,
        callback: &Expr,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let new_graph = self.emit_graph_new_handle(new_node_ty, weight_ty)?;
        let new_graph_ty = Type::Graph(Box::new(new_node_ty.clone()), Box::new(weight_ty.clone()));
        self.record_owned_native_result(new_graph.into(), new_graph_ty);
        let nodes = self.emit_graph_fill_nodes(
            handle.into(),
            node_ty,
            "tyrus_graph_nodes",
            "graph.map_nodes.nodes",
        )?;
        let nodes_struct = nodes.into_struct_value();
        let node_count = self
            .builder
            .build_extract_value(nodes_struct, 1, "graph.map_nodes.node_count")
            .unwrap()
            .into_int_value();
        let node_data = self
            .builder
            .build_extract_value(nodes_struct, 0, "graph.map_nodes.node_data")
            .unwrap()
            .into_pointer_value();
        let (closure, closure_params) =
            self.emit_callback(callback, &[node_ty.clone()], new_node_ty)?;
        self.emit_forward_loop(node_count, "graph.map_nodes.add", |this, index| {
            let node =
                this.emit_graph_array_element(node_data, node_ty, index, "graph.map_nodes.node");
            let mapped = this
                .emit_closure_call(closure, &closure_params, new_node_ty, &[node])?
                .ok_or("internal: mapNodes callback returned void")?;
            let slot = this.emit_value_slot(mapped, new_node_ty);
            let add_node = this.declare_libc_fn(
                "tyrus_graph_add_node",
                &[pointer.into(), pointer.into()],
                None,
            );
            this.builder
                .build_call(
                    add_node,
                    &[new_graph.into(), slot.into()],
                    "graph.map_nodes.add_node",
                )
                .unwrap();
            if matches!(transparent_codegen_type(new_node_ty), Type::Str) {
                this.emit_pointer_free(mapped.into_pointer_value());
            }
            Ok(())
        })?;
        let sources = self.emit_graph_fill_nodes(
            handle.into(),
            node_ty,
            "tyrus_graph_edges_sources",
            "graph.map_nodes.sources",
        )?;
        let targets = self.emit_graph_fill_nodes(
            handle.into(),
            node_ty,
            "tyrus_graph_edges_targets",
            "graph.map_nodes.targets",
        )?;
        let weights = self.emit_graph_fill_weights(handle, weight_ty)?;
        let sources_struct = sources.into_struct_value();
        let edge_count = self
            .builder
            .build_extract_value(sources_struct, 1, "graph.map_nodes.edge_count")
            .unwrap()
            .into_int_value();
        let source_data = self
            .builder
            .build_extract_value(sources_struct, 0, "graph.map_nodes.source_data")
            .unwrap()
            .into_pointer_value();
        let target_data = self
            .builder
            .build_extract_value(
                targets.into_struct_value(),
                0,
                "graph.map_nodes.target_data",
            )
            .unwrap()
            .into_pointer_value();
        let weight_data = self
            .builder
            .build_extract_value(
                weights.into_struct_value(),
                0,
                "graph.map_nodes.weight_data",
            )
            .unwrap()
            .into_pointer_value();
        self.emit_forward_loop(edge_count, "graph.map_nodes.edges", |this, index| {
            let source = this.emit_graph_array_element(
                source_data,
                node_ty,
                index,
                "graph.map_nodes.source",
            );
            let target = this.emit_graph_array_element(
                target_data,
                node_ty,
                index,
                "graph.map_nodes.target",
            );
            let weight = this.emit_graph_array_element(
                weight_data,
                weight_ty,
                index,
                "graph.map_nodes.weight",
            );
            let mapped_source = this
                .emit_closure_call(closure, &closure_params, new_node_ty, &[source])?
                .ok_or("internal: mapNodes callback returned void")?;
            let mapped_target = this
                .emit_closure_call(closure, &closure_params, new_node_ty, &[target])?
                .ok_or("internal: mapNodes callback returned void")?;
            let source_slot = this.emit_value_slot(mapped_source, new_node_ty);
            let target_slot = this.emit_value_slot(mapped_target, new_node_ty);
            let weight_slot = this.emit_value_slot(weight, weight_ty);
            let add_edge = this.declare_libc_fn(
                "tyrus_graph_add_edge",
                &[
                    pointer.into(),
                    pointer.into(),
                    pointer.into(),
                    pointer.into(),
                ],
                None,
            );
            this.builder
                .build_call(
                    add_edge,
                    &[
                        new_graph.into(),
                        source_slot.into(),
                        target_slot.into(),
                        weight_slot.into(),
                    ],
                    "graph.map_nodes.add_edge",
                )
                .unwrap();
            if matches!(transparent_codegen_type(new_node_ty), Type::Str) {
                this.emit_pointer_free(mapped_source.into_pointer_value());
                this.emit_pointer_free(mapped_target.into_pointer_value());
            }
            Ok(())
        })?;
        self.release_synchronous_closure(closure, false)?;
        self.emit_graph_free_collection_array(nodes, node_ty);
        self.emit_graph_free_collection_array(sources, node_ty);
        self.emit_graph_free_collection_array(targets, node_ty);
        self.emit_graph_free_collection_array(weights, weight_ty);
        Ok(new_graph.into())
    }
}

/// Runtime graph element tag: what the byte representation of an element is.
/// Strings hash and compare by content, everything else by raw bytes.
fn graph_type_tag(ty: &Type) -> u64 {
    let ty = transparent_codegen_type(ty);
    if matches!(ty, Type::Str) {
        tyrus_core::algorithm::GRAPH_TAG_STRING
    } else if matches!(ty, Type::Bool) {
        tyrus_core::algorithm::GRAPH_TAG_BOOL
    } else if is_unsigned_int_type(ty) {
        tyrus_core::algorithm::GRAPH_TAG_UNSIGNED
    } else if is_float_type(ty) {
        tyrus_core::algorithm::GRAPH_TAG_FLOAT
    } else {
        tyrus_core::algorithm::GRAPH_TAG_SIGNED
    }
}
