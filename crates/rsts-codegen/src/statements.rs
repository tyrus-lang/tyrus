//! Statement, loop, assignment, and conditional emission.

use super::*;

impl<'ctx> Codegen<'ctx> {
    pub(super) fn emit_stmt(
        &mut self,
        stmt: &Stmt,
        fn_val: FunctionValue<'ctx>,
    ) -> Result<(), String> {
        match stmt {
            Stmt::VarDecl {
                name, ty, value, ..
            } => {
                let effective_ty = match value {
                    Expr::ArrowFn {
                        params, ret_type, ..
                    } if matches!(ty, Type::Infer) => Type::Function {
                        params: params.iter().map(|p| p.ty.clone()).collect(),
                        ret: Box::new(ret_type.clone()),
                    },
                    _ => ty.clone(),
                };
                let ty = self.resolve_type(&effective_ty);
                let llvm_ty = self.llvm_type(&ty);
                let alloca = self.builder.build_alloca(llvm_ty, name).unwrap();
                let val = self.emit_expr_as(value, &ty)?;
                self.builder.build_store(alloca, val).unwrap();
                self.store_var(name, alloca, ty);
                Ok(())
            }

            Stmt::Assign { name, op, value } => {
                if matches!(
                    op,
                    AssignOp::AndAssign | AssignOp::OrAssign | AssignOp::NullCoalesceAssign
                ) {
                    return self.emit_logical_assignment(name, op, value, fn_val);
                }
                let (ptr, target_ty) = self
                    .load_var(name)
                    .ok_or_else(|| format!("internal: variable `{name}` not found in codegen"))?;
                let val = match op {
                    AssignOp::Assign => self.emit_expr_as(value, &target_ty)?,
                    AssignOp::AddAssign => {
                        self.emit_binop(&BinOp::Add, &Expr::Ident(name.clone()), value)?
                    }
                    AssignOp::SubAssign => {
                        self.emit_binop(&BinOp::Sub, &Expr::Ident(name.clone()), value)?
                    }
                    AssignOp::MulAssign => {
                        self.emit_binop(&BinOp::Mul, &Expr::Ident(name.clone()), value)?
                    }
                    AssignOp::DivAssign => {
                        self.emit_binop(&BinOp::Div, &Expr::Ident(name.clone()), value)?
                    }
                    AssignOp::ModAssign => {
                        self.emit_binop(&BinOp::Mod, &Expr::Ident(name.clone()), value)?
                    }
                    AssignOp::PowAssign => {
                        self.emit_binop(&BinOp::Pow, &Expr::Ident(name.clone()), value)?
                    }
                    AssignOp::BitAndAssign => {
                        self.emit_binop(&BinOp::BitAnd, &Expr::Ident(name.clone()), value)?
                    }
                    AssignOp::BitOrAssign => {
                        self.emit_binop(&BinOp::BitOr, &Expr::Ident(name.clone()), value)?
                    }
                    AssignOp::BitXorAssign => {
                        self.emit_binop(&BinOp::BitXor, &Expr::Ident(name.clone()), value)?
                    }
                    AssignOp::ShlAssign => {
                        self.emit_binop(&BinOp::Shl, &Expr::Ident(name.clone()), value)?
                    }
                    AssignOp::ShrAssign => {
                        self.emit_binop(&BinOp::Shr, &Expr::Ident(name.clone()), value)?
                    }
                    AssignOp::UShrAssign => {
                        self.emit_binop(&BinOp::UShr, &Expr::Ident(name.clone()), value)?
                    }
                    AssignOp::AndAssign | AssignOp::OrAssign | AssignOp::NullCoalesceAssign => {
                        unreachable!()
                    }
                };
                self.builder.build_store(ptr, val).unwrap();
                Ok(())
            }

            Stmt::IndexAssign { name, index, value } => {
                let (array_slot, array_type) = self
                    .load_var(name)
                    .ok_or_else(|| format!("internal: array `{name}` not found in codegen"))?;
                let Type::Array(element) = transparent_codegen_type(&array_type) else {
                    return Err(format!("error: cannot index into type `{array_type}`"));
                };
                let array = self
                    .builder
                    .build_load(self.llvm_type(&array_type), array_slot, name)
                    .unwrap()
                    .into_struct_value();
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
                let index = self.emit_expr_as(index, &Type::I64)?.into_int_value();
                self.emit_array_bounds_check(index, length)?;
                let target = unsafe {
                    self.builder
                        .build_gep(
                            self.llvm_type(element),
                            data,
                            &[index],
                            "array_index_target",
                        )
                        .unwrap()
                };
                let value = self.emit_expr_as(value, element)?;
                self.builder.build_store(target, value).unwrap();
                Ok(())
            }

            Stmt::Return(expr) => {
                match expr {
                    Some(e) => {
                        let val = if let Some(expected) = self.return_types.last().cloned() {
                            self.emit_expr_as(e, &expected)?
                        } else {
                            self.emit_expr(e)?
                        };
                        self.builder.build_return(Some(&val)).unwrap();
                    }
                    None => {
                        if fn_val.get_name().to_bytes() == b"main" {
                            self.builder
                                .build_return(Some(&self.context.i32_type().const_zero()))
                                .unwrap();
                        } else {
                            self.builder.build_return(None).unwrap();
                        }
                    }
                }
                Ok(())
            }

            Stmt::Break => {
                let (_, break_bb) = self
                    .loop_stack
                    .last()
                    .ok_or("internal: break outside loop")?;
                self.builder.build_unconditional_branch(*break_bb).unwrap();
                Ok(())
            }

            Stmt::Continue => {
                let (continue_bb, _) = self
                    .loop_stack
                    .last()
                    .ok_or("internal: continue outside loop")?;
                self.builder
                    .build_unconditional_branch(*continue_bb)
                    .unwrap();
                Ok(())
            }

            Stmt::While { cond, body } => self.emit_while(cond, body, fn_val),

            Stmt::For {
                init,
                cond,
                update,
                body,
            } => self.emit_for(init, cond, update, body, fn_val),

            Stmt::ArrayDestructure {
                mutable: _,
                bindings,
                value,
            } => {
                let array_type = self
                    .expr_type_hint(value)
                    .ok_or_else(|| "error: cannot infer array type for destructure".to_string())?;
                let Type::Array(element) = transparent_codegen_type(&array_type) else {
                    return Err(format!(
                        "error: cannot destructure non-array type `{array_type}`"
                    ));
                };
                let resolved_element = self.resolve_type(element);
                let element_llvm = self.llvm_type(&resolved_element);
                let array = self.emit_expr(value)?.into_struct_value();
                let data = self
                    .builder
                    .build_extract_value(array, 0, "destr_data")
                    .unwrap()
                    .into_pointer_value();
                let length = self
                    .builder
                    .build_extract_value(array, 1, "destr_length")
                    .unwrap()
                    .into_int_value();
                let i64_type = self.context.i64_type();
                for (i, binding) in bindings.iter().enumerate() {
                    let idx = i64_type.const_int(i as u64, false);
                    self.emit_array_bounds_check(idx, length)?;
                    let slot = unsafe {
                        self.builder
                            .build_gep(element_llvm, data, &[idx], &binding.name)
                            .unwrap()
                    };
                    let val = self
                        .builder
                        .build_load(element_llvm, slot, &binding.name)
                        .map_err(|e| e.to_string())?;
                    let alloca = self
                        .builder
                        .build_alloca(element_llvm, &binding.name)
                        .unwrap();
                    self.builder.build_store(alloca, val).unwrap();
                    self.store_var(&binding.name, alloca, resolved_element.clone());
                }
                Ok(())
            }
            Stmt::ObjectDestructure {
                mutable: _,
                bindings,
                value,
            } => {
                let object_type = self
                    .expr_type_hint(value)
                    .ok_or_else(|| "error: cannot infer object type for destructure".to_string())?;
                let Type::Named(name) = transparent_codegen_type(&object_type) else {
                    return Err(format!(
                        "error: cannot destructure non-object type `{object_type}`"
                    ));
                };
                let val = self.emit_expr(value)?;
                let interface = self
                    .interfaces
                    .get(name.as_str())
                    .cloned()
                    .unwrap_or_default();
                for binding in bindings {
                    let index = interface
                        .iter()
                        .position(|candidate| candidate.name == binding.name)
                        .ok_or_else(|| {
                            format!("error: type `{name}` has no field `{}`", binding.name)
                        })?;
                    let field_val = self
                        .builder
                        .build_extract_value(val.into_struct_value(), index as u32, &binding.name)
                        .map_err(|e| e.to_string())?;
                    let field_ty = interface[index].ty.clone();
                    let resolved_ty = self.resolve_type(&field_ty);
                    let llvm_ty = self.llvm_type(&resolved_ty);
                    let alloca = self.builder.build_alloca(llvm_ty, &binding.name).unwrap();
                    self.builder.build_store(alloca, field_val).unwrap();
                    self.store_var(&binding.name, alloca, resolved_ty);
                }
                Ok(())
            }
            Stmt::Expr(expr) => {
                self.emit_expr_for_side_effects(expr, fn_val)?;
                Ok(())
            }
        }
    }

    pub(super) fn emit_logical_assignment(
        &mut self,
        name: &str,
        op: &AssignOp,
        value: &Expr,
        function: FunctionValue<'ctx>,
    ) -> Result<(), String> {
        let (pointer, target_type) = self
            .load_var(name)
            .ok_or_else(|| format!("internal: variable `{name}` not found in codegen"))?;
        let current = self
            .builder
            .build_load(self.llvm_type(&target_type), pointer, name)
            .unwrap();
        let assign_block = self.context.append_basic_block(function, "logical.assign");
        let continue_block = self
            .context
            .append_basic_block(function, "logical.continue");

        let assign_when_true = match op {
            AssignOp::AndAssign => current.into_int_value(),
            AssignOp::OrAssign => self
                .builder
                .build_not(current.into_int_value(), "logical.not")
                .unwrap(),
            AssignOp::NullCoalesceAssign => self
                .builder
                .build_is_null(current.into_pointer_value(), "is_null")
                .unwrap(),
            _ => unreachable!(),
        };
        self.builder
            .build_conditional_branch(assign_when_true, assign_block, continue_block)
            .unwrap();

        self.builder.position_at_end(assign_block);
        let assigned = self.emit_expr_as(value, &target_type)?;
        self.builder.build_store(pointer, assigned).unwrap();
        self.builder
            .build_unconditional_branch(continue_block)
            .unwrap();

        self.builder.position_at_end(continue_block);
        Ok(())
    }

    pub(super) fn current_block_terminated(&self) -> bool {
        self.builder
            .get_insert_block()
            .and_then(|block| block.get_terminator())
            .is_some()
    }

    pub(super) fn emit_while(
        &mut self,
        cond: &Expr,
        body: &[Stmt],
        fn_val: FunctionValue<'ctx>,
    ) -> Result<(), String> {
        let cond_bb = self.context.append_basic_block(fn_val, "while.cond");
        let body_bb = self.context.append_basic_block(fn_val, "while.body");
        let end_bb = self.context.append_basic_block(fn_val, "while.end");

        self.builder.build_unconditional_branch(cond_bb).unwrap();
        self.builder.position_at_end(cond_bb);
        let cond_val = self.emit_expr(cond)?.into_int_value();
        self.builder
            .build_conditional_branch(cond_val, body_bb, end_bb)
            .unwrap();

        self.builder.position_at_end(body_bb);
        self.push_scope();
        self.loop_stack.push((cond_bb, end_bb));
        for stmt in body {
            if self.current_block_terminated() {
                break;
            }
            self.emit_stmt(stmt, fn_val)?;
        }
        self.loop_stack.pop();
        self.pop_scope();
        if !self.current_block_terminated() {
            self.builder.build_unconditional_branch(cond_bb).unwrap();
        }

        self.builder.position_at_end(end_bb);
        Ok(())
    }

    pub(super) fn emit_for(
        &mut self,
        init: &Stmt,
        cond: &Expr,
        update: &Stmt,
        body: &[Stmt],
        fn_val: FunctionValue<'ctx>,
    ) -> Result<(), String> {
        self.push_scope();
        self.emit_stmt(init, fn_val)?;

        let cond_bb = self.context.append_basic_block(fn_val, "for.cond");
        let body_bb = self.context.append_basic_block(fn_val, "for.body");
        let update_bb = self.context.append_basic_block(fn_val, "for.update");
        let end_bb = self.context.append_basic_block(fn_val, "for.end");

        self.builder.build_unconditional_branch(cond_bb).unwrap();
        self.builder.position_at_end(cond_bb);
        let cond_val = self.emit_expr(cond)?.into_int_value();
        self.builder
            .build_conditional_branch(cond_val, body_bb, end_bb)
            .unwrap();

        self.builder.position_at_end(body_bb);
        self.push_scope();
        self.loop_stack.push((update_bb, end_bb));
        for stmt in body {
            if self.current_block_terminated() {
                break;
            }
            self.emit_stmt(stmt, fn_val)?;
        }
        self.loop_stack.pop();
        self.pop_scope();
        if !self.current_block_terminated() {
            self.builder.build_unconditional_branch(update_bb).unwrap();
        }

        self.builder.position_at_end(update_bb);
        self.emit_stmt(update, fn_val)?;
        if !self.current_block_terminated() {
            self.builder.build_unconditional_branch(cond_bb).unwrap();
        }

        self.builder.position_at_end(end_bb);
        self.pop_scope();
        Ok(())
    }

    pub(super) fn emit_if_stmt(
        &mut self,
        cond: &Expr,
        then_block: &[Stmt],
        else_block: Option<&[Stmt]>,
        fn_val: FunctionValue<'ctx>,
    ) -> Result<(), String> {
        let cond_val = self.emit_expr(cond)?.into_int_value();

        let then_bb = self.context.append_basic_block(fn_val, "then");
        let else_bb = self.context.append_basic_block(fn_val, "else");
        let merge_bb = self.context.append_basic_block(fn_val, "merge");

        self.builder
            .build_conditional_branch(cond_val, then_bb, else_bb)
            .unwrap();

        // then
        self.builder.position_at_end(then_bb);
        self.push_scope();
        for stmt in then_block {
            self.emit_stmt(stmt, fn_val)?;
        }
        self.pop_scope();
        if self
            .builder
            .get_insert_block()
            .and_then(|b| b.get_terminator())
            .is_none()
        {
            self.builder.build_unconditional_branch(merge_bb).unwrap();
        }

        // else
        self.builder.position_at_end(else_bb);
        if let Some(else_stmts) = else_block {
            self.push_scope();
            for stmt in else_stmts {
                self.emit_stmt(stmt, fn_val)?;
            }
            self.pop_scope();
        }
        if self
            .builder
            .get_insert_block()
            .and_then(|b| b.get_terminator())
            .is_none()
        {
            self.builder.build_unconditional_branch(merge_bb).unwrap();
        }

        self.builder.position_at_end(merge_bb);
        Ok(())
    }

    pub(super) fn emit_if_expr(
        &mut self,
        cond: &Expr,
        then_block: &[Stmt],
        else_block: Option<&[Stmt]>,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        // For expression context, we just emit as a statement (no phi nodes in v1)
        let current_fn = self
            .builder
            .get_insert_block()
            .and_then(|b| b.get_parent())
            .ok_or("internal: if expression outside function")?;

        self.emit_if_stmt(cond, then_block, else_block, current_fn)?;
        Ok(self.context.i32_type().const_int(0, false).into())
    }
}
