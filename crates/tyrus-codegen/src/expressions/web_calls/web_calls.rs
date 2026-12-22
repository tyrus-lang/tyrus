use super::*;

impl<'ctx> Codegen<'ctx> {
    /// Evaluates an argument of a browser-only function whose native build is
    /// a stub. A parameter typed `unknown`, such as a `postJson` body, gives
    /// an object literal no interface to be laid out as, so only the values it
    /// is built from are evaluated.
    fn emit_web_stub_argument(&mut self, arg: &Expr) -> Result<(), String> {
        match arg.kind() {
            ExprKind::ObjectLit(fields) => {
                for (_, value) in fields {
                    self.emit_web_stub_argument(value)?;
                }
            }
            ExprKind::ArrayLit(values) => {
                for value in values {
                    self.emit_web_stub_argument(value)?;
                }
            }
            ExprKind::Spread(inner) => self.emit_web_stub_argument(inner)?,
            _ => {
                self.emit_expr(arg)?;
            }
        }
        Ok(())
    }

    /// Whether a call by this name reaches a function or a variable of the
    /// project, which may share its name with an export of the web module.
    pub(crate) fn is_project_callee(&self, callee: &str) -> bool {
        self.fn_signatures.contains_key(callee)
            || self.generic_fns.contains_key(callee)
            || self.load_var(callee).is_some()
    }

    pub(super) fn emit_web_fn_call(
        &mut self,
        callee: &str,
        type_args: &[Type],
        args: &[Expr],
    ) -> Result<Option<BasicValueEnum<'ctx>>, String> {
        if self.is_project_callee(callee) {
            return Ok(None);
        }
        let is_signal = callee == "signal"
            || callee == "createSignal"
            || callee == "createStore"
            || callee == tyrus_core::web::SIGNAL_NEW_TARGET
            || callee == tyrus_core::web::CREATE_STORE_TARGET
            || tyrus_core::module_loader::original_global_name(callee) == "signal"
            || tyrus_core::module_loader::original_global_name(callee) == "createSignal"
            || tyrus_core::module_loader::original_global_name(callee) == "createStore";
        if is_signal {
            let elem_ty = type_args
                .first()
                .cloned()
                .or_else(|| args.first().and_then(|a| self.expr_type_hint(a)))
                .unwrap_or(Type::I32);
            let initial_val = if let Some(arg) = args.first() {
                self.emit_expr_as(arg, &elem_ty)?
            } else {
                self.llvm_type(&elem_ty).const_zero()
            };

            let setter_fn_name = "__tyrus_web_noop_setter";
            let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
            let fn_val = match self.module.get_function(setter_fn_name) {
                Some(f) => f,
                None => {
                    let fn_type = self
                        .context
                        .void_type()
                        .fn_type(&[ptr_ty.into(), self.llvm_type(&elem_ty).into()], false);
                    let f = self.module.add_function(setter_fn_name, fn_type, None);
                    let entry = self.context.append_basic_block(f, "entry");
                    let current_bb = self.builder.get_insert_block();
                    self.builder.position_at_end(entry);
                    self.builder.build_return(None).unwrap();
                    if let Some(bb) = current_bb {
                        self.builder.position_at_end(bb);
                    }
                    f
                }
            };
            let closure_struct_ty = self
                .context
                .struct_type(&[ptr_ty.into(), ptr_ty.into()], false);
            let mut closure = closure_struct_ty.get_undef();
            closure = self
                .builder
                .build_insert_value(
                    closure,
                    fn_val.as_global_value().as_pointer_value(),
                    0,
                    "fn_ptr",
                )
                .map_err(|e| e.to_string())?
                .into_struct_value();
            closure = self
                .builder
                .build_insert_value(closure, ptr_ty.const_null(), 1, "env_ptr")
                .map_err(|e| e.to_string())?
                .into_struct_value();

            let tuple_ty = Type::Tuple(vec![
                elem_ty.clone(),
                Type::Function {
                    params: vec![elem_ty],
                    ret: Box::new(Type::Void),
                },
            ]);
            let mut tuple = self.llvm_type(&tuple_ty).into_struct_type().get_undef();
            tuple = self
                .builder
                .build_insert_value(tuple, initial_val, 0, "signal_val")
                .map_err(|e| e.to_string())?
                .into_struct_value();
            tuple = self
                .builder
                .build_insert_value(tuple, closure, 1, "signal_setter")
                .map_err(|e| e.to_string())?
                .into_struct_value();
            return Ok(Some(tuple.into()));
        }

        let is_spring_or_tween = matches!(callee, "createSpring" | "createTween")
            || matches!(
                callee,
                tyrus_core::web::CREATE_SPRING_TARGET | tyrus_core::web::CREATE_TWEEN_TARGET
            )
            || matches!(
                tyrus_core::module_loader::original_global_name(callee),
                "createSpring" | "createTween"
            );
        if is_spring_or_tween {
            let initial_val = if let Some(first_arg) = args.first() {
                self.emit_expr(first_arg)?
            } else {
                self.context.f64_type().const_zero().into()
            };
            for arg in args.iter().skip(1) {
                self.emit_web_stub_argument(arg)?;
            }
            let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
            let noop_fn_name = "__tyrus_web_noop_spring_setter";
            let fn_val = match self.module.get_function(noop_fn_name) {
                Some(f) => f,
                None => {
                    let fn_type = self
                        .context
                        .void_type()
                        .fn_type(&[ptr_ty.into(), self.context.f64_type().into()], false);
                    let f = self.module.add_function(noop_fn_name, fn_type, None);
                    let entry = self.context.append_basic_block(f, "entry");
                    let current_bb = self.builder.get_insert_block();
                    self.builder.position_at_end(entry);
                    self.builder.build_return(None).unwrap();
                    if let Some(bb) = current_bb {
                        self.builder.position_at_end(bb);
                    }
                    f
                }
            };
            let closure_struct_ty = self
                .context
                .struct_type(&[ptr_ty.into(), ptr_ty.into()], false);
            let mut closure = closure_struct_ty.get_undef();
            closure = self
                .builder
                .build_insert_value(
                    closure,
                    fn_val.as_global_value().as_pointer_value(),
                    0,
                    "fn_ptr",
                )
                .map_err(|e| e.to_string())?
                .into_struct_value();
            closure = self
                .builder
                .build_insert_value(closure, ptr_ty.const_null(), 1, "env_ptr")
                .map_err(|e| e.to_string())?
                .into_struct_value();

            let tuple_ty = Type::Tuple(vec![
                Type::F64,
                Type::Function {
                    params: vec![Type::F64],
                    ret: Box::new(Type::Void),
                },
            ]);
            let mut tuple = self.llvm_type(&tuple_ty).into_struct_type().get_undef();
            tuple = self
                .builder
                .build_insert_value(tuple, initial_val, 0, "spring_val")
                .map_err(|e| e.to_string())?
                .into_struct_value();
            tuple = self
                .builder
                .build_insert_value(tuple, closure, 1, "spring_setter")
                .map_err(|e| e.to_string())?
                .into_struct_value();
            return Ok(Some(tuple.into()));
        }

        let is_signal_history = callee == "createSignalHistory"
            || callee == tyrus_core::web::CREATE_SIGNAL_HISTORY_TARGET
            || tyrus_core::module_loader::original_global_name(callee) == "createSignalHistory";
        if is_signal_history {
            let elem_ty = type_args
                .first()
                .cloned()
                .or_else(|| args.first().and_then(|a| self.expr_type_hint(a)))
                .unwrap_or(Type::I32);
            let initial_val = if let Some(arg) = args.first() {
                self.emit_expr_as(arg, &elem_ty)?
            } else {
                self.llvm_type(&elem_ty).const_zero()
            };
            for arg in args.iter().skip(1) {
                self.emit_web_stub_argument(arg)?;
            }
            let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
            let closure_struct_ty = self
                .context
                .struct_type(&[ptr_ty.into(), ptr_ty.into()], false);
            let noop_closure = closure_struct_ty.const_zero();

            let tuple_ty = Type::Tuple(vec![
                elem_ty.clone(),
                Type::Function {
                    params: vec![elem_ty],
                    ret: Box::new(Type::Void),
                },
                Type::Function {
                    params: Vec::new(),
                    ret: Box::new(Type::Void),
                },
                Type::Function {
                    params: Vec::new(),
                    ret: Box::new(Type::Void),
                },
                Type::Function {
                    params: Vec::new(),
                    ret: Box::new(Type::Bool),
                },
                Type::Function {
                    params: Vec::new(),
                    ret: Box::new(Type::Bool),
                },
            ]);
            let mut tuple = self.llvm_type(&tuple_ty).into_struct_type().get_undef();
            tuple = self
                .builder
                .build_insert_value(tuple, initial_val, 0, "hist_val")
                .map_err(|e| e.to_string())?
                .into_struct_value();
            tuple = self
                .builder
                .build_insert_value(tuple, noop_closure, 1, "hist_setter")
                .map_err(|e| e.to_string())?
                .into_struct_value();
            tuple = self
                .builder
                .build_insert_value(tuple, noop_closure, 2, "hist_undo")
                .map_err(|e| e.to_string())?
                .into_struct_value();
            tuple = self
                .builder
                .build_insert_value(tuple, noop_closure, 3, "hist_redo")
                .map_err(|e| e.to_string())?
                .into_struct_value();
            tuple = self
                .builder
                .build_insert_value(tuple, noop_closure, 4, "hist_can_undo")
                .map_err(|e| e.to_string())?
                .into_struct_value();
            tuple = self
                .builder
                .build_insert_value(tuple, noop_closure, 5, "hist_can_redo")
                .map_err(|e| e.to_string())?
                .into_struct_value();
            return Ok(Some(tuple.into()));
        }

        let is_context = callee == "createContext"
            || callee == tyrus_core::web::CREATE_CONTEXT_TARGET
            || tyrus_core::module_loader::original_global_name(callee) == "createContext";
        if is_context {
            let elem_ty = type_args
                .first()
                .cloned()
                .or_else(|| args.first().and_then(|a| self.expr_type_hint(a)))
                .unwrap_or(Type::I32);
            let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
            let closure_struct_ty = self
                .context
                .struct_type(&[ptr_ty.into(), ptr_ty.into()], false);
            let noop_closure = closure_struct_ty.const_zero();
            let tuple_ty = Type::Tuple(vec![
                Type::Function {
                    params: Vec::new(),
                    ret: Box::new(elem_ty.clone()),
                },
                Type::Function {
                    params: vec![elem_ty],
                    ret: Box::new(Type::Void),
                },
            ]);
            let mut tuple = self.llvm_type(&tuple_ty).into_struct_type().get_undef();
            tuple = self
                .builder
                .build_insert_value(tuple, noop_closure, 0, "ctx_getter")
                .map_err(|e| e.to_string())?
                .into_struct_value();
            tuple = self
                .builder
                .build_insert_value(tuple, noop_closure, 1, "ctx_setter")
                .map_err(|e| e.to_string())?
                .into_struct_value();
            return Ok(Some(tuple.into()));
        }

        let is_resource = callee == "resource"
            || callee == tyrus_core::web::RESOURCE_TARGET
            || tyrus_core::module_loader::original_global_name(callee) == "resource";
        if is_resource {
            let elem_ty = type_args
                .first()
                .cloned()
                .or_else(|| {
                    args.first()
                        .and_then(|a| self.expr_type_hint(a))
                        .and_then(|t| match t {
                            Type::Function { ret, .. } => match *ret {
                                Type::Apply { ref name, ref args } if name == "Promise" => {
                                    args.first().cloned()
                                }
                                other => Some(other),
                            },
                            _ => None,
                        })
                })
                .unwrap_or(Type::I32);
            let initial_val = self.llvm_type(&elem_ty).const_zero();

            let refetch_fn_name = "__tyrus_web_noop_refetch";
            let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
            let fn_val = match self.module.get_function(refetch_fn_name) {
                Some(f) => f,
                None => {
                    let fn_type = self.context.void_type().fn_type(&[ptr_ty.into()], false);
                    let f = self.module.add_function(refetch_fn_name, fn_type, None);
                    let entry = self.context.append_basic_block(f, "entry");
                    let current_bb = self.builder.get_insert_block();
                    self.builder.position_at_end(entry);
                    self.builder.build_return(None).unwrap();
                    if let Some(bb) = current_bb {
                        self.builder.position_at_end(bb);
                    }
                    f
                }
            };
            let closure_struct_ty = self
                .context
                .struct_type(&[ptr_ty.into(), ptr_ty.into()], false);
            let mut closure = closure_struct_ty.get_undef();
            closure = self
                .builder
                .build_insert_value(
                    closure,
                    fn_val.as_global_value().as_pointer_value(),
                    0,
                    "fn_ptr",
                )
                .map_err(|e| e.to_string())?
                .into_struct_value();
            closure = self
                .builder
                .build_insert_value(closure, ptr_ty.const_null(), 1, "env_ptr")
                .map_err(|e| e.to_string())?
                .into_struct_value();

            let tuple_ty = Type::Tuple(vec![
                elem_ty.clone(),
                Type::Function {
                    params: Vec::new(),
                    ret: Box::new(Type::Void),
                },
            ]);
            let mut tuple = self.llvm_type(&tuple_ty).into_struct_type().get_undef();
            tuple = self
                .builder
                .build_insert_value(tuple, initial_val, 0, "resource_val")
                .map_err(|e| e.to_string())?
                .into_struct_value();
            tuple = self
                .builder
                .build_insert_value(tuple, closure, 1, "resource_refetch")
                .map_err(|e| e.to_string())?
                .into_struct_value();
            return Ok(Some(tuple.into()));
        }

        let is_task = callee == "createTask"
            || callee == tyrus_core::web::CREATE_TASK_TARGET
            || tyrus_core::module_loader::original_global_name(callee) == "createTask";
        if is_task {
            let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
            return Ok(Some(ptr_ty.const_null().into()));
        }

        let is_transition = callee == "transition"
            || callee == tyrus_core::web::TRANSITION_TARGET
            || tyrus_core::module_loader::original_global_name(callee) == "transition";
        if is_transition {
            let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
            let closure_struct_ty = self
                .context
                .struct_type(&[ptr_ty.into(), ptr_ty.into()], false);
            let mut closure = closure_struct_ty.get_undef();
            closure = self
                .builder
                .build_insert_value(closure, ptr_ty.const_null(), 0, "fn_ptr")
                .map_err(|e| e.to_string())?
                .into_struct_value();
            closure = self
                .builder
                .build_insert_value(closure, ptr_ty.const_null(), 1, "env_ptr")
                .map_err(|e| e.to_string())?
                .into_struct_value();

            let tuple_ty = Type::Tuple(vec![
                Type::Function {
                    params: Vec::new(),
                    ret: Box::new(Type::Bool),
                },
                Type::Function {
                    params: vec![Type::Function {
                        params: Vec::new(),
                        ret: Box::new(Type::Unknown),
                    }],
                    ret: Box::new(Type::Apply {
                        name: "Promise".to_string(),
                        args: vec![Type::Void],
                    }),
                },
            ]);
            let mut tuple = self.llvm_type(&tuple_ty).into_struct_type().get_undef();
            tuple = self
                .builder
                .build_insert_value(tuple, closure, 0, "pending_fn")
                .map_err(|e| e.to_string())?
                .into_struct_value();
            tuple = self
                .builder
                .build_insert_value(tuple, closure, 1, "run_fn")
                .map_err(|e| e.to_string())?
                .into_struct_value();
            return Ok(Some(tuple.into()));
        }

        let is_start_transition = callee == "startTransition"
            || callee == tyrus_core::web::START_TRANSITION_TARGET
            || tyrus_core::module_loader::original_global_name(callee) == "startTransition";
        if is_start_transition {
            for arg in args {
                self.emit_web_stub_argument(arg)?;
            }
            let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
            return Ok(Some(pointer.const_null().into()));
        }

        let is_window_pair = callee == "windowSize"
            || callee == "windowScroll"
            || callee == tyrus_core::web::WINDOW_SIZE_TARGET
            || callee == tyrus_core::web::WINDOW_SCROLL_TARGET
            || tyrus_core::module_loader::original_global_name(callee) == "windowSize"
            || tyrus_core::module_loader::original_global_name(callee) == "windowScroll";
        if is_window_pair {
            let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
            let closure_struct_ty = self
                .context
                .struct_type(&[ptr_ty.into(), ptr_ty.into()], false);
            let mut closure = closure_struct_ty.get_undef();
            closure = self
                .builder
                .build_insert_value(closure, ptr_ty.const_null(), 0, "fn_ptr")
                .map_err(|e| e.to_string())?
                .into_struct_value();
            closure = self
                .builder
                .build_insert_value(closure, ptr_ty.const_null(), 1, "env_ptr")
                .map_err(|e| e.to_string())?
                .into_struct_value();

            let tuple_ty = Type::Tuple(vec![
                Type::Function {
                    params: Vec::new(),
                    ret: Box::new(Type::I32),
                },
                Type::Function {
                    params: Vec::new(),
                    ret: Box::new(Type::I32),
                },
            ]);
            let mut tuple = self.llvm_type(&tuple_ty).into_struct_type().get_undef();
            tuple = self
                .builder
                .build_insert_value(tuple, closure, 0, "dim_a")
                .map_err(|e| e.to_string())?
                .into_struct_value();
            tuple = self
                .builder
                .build_insert_value(tuple, closure, 1, "dim_b")
                .map_err(|e| e.to_string())?
                .into_struct_value();
            return Ok(Some(tuple.into()));
        }

        let is_render_to_string = callee == "renderToString"
            || callee == tyrus_core::web::RENDER_TO_STRING_TARGET
            || tyrus_core::module_loader::original_global_name(callee) == "renderToString";
        if is_render_to_string {
            for arg in args {
                self.emit_web_stub_argument(arg)?;
            }
            let empty_str = self.const_string_abi("", "empty_str");
            return Ok(Some(empty_str));
        }

        let is_mount = callee == "mount"
            || callee == tyrus_core::web::MOUNT_TARGET
            || tyrus_core::module_loader::original_global_name(callee) == "mount";
        if is_mount {
            for arg in args {
                self.emit_web_stub_argument(arg)?;
            }
            return Ok(Some(self.context.i8_type().const_zero().into()));
        }

        let is_effect = callee == "effect"
            || callee == "createEffect"
            || callee == tyrus_core::web::EFFECT_TARGET
            || tyrus_core::module_loader::original_global_name(callee) == "effect"
            || tyrus_core::module_loader::original_global_name(callee) == "createEffect";
        if is_effect {
            for arg in args {
                self.emit_web_stub_argument(arg)?;
            }
            return Ok(Some(self.context.i8_type().const_zero().into()));
        }

        let is_set_signal_value = callee == "setSignalValue"
            || callee == tyrus_core::web::SET_SIGNAL_VALUE_TARGET
            || tyrus_core::module_loader::original_global_name(callee) == "setSignalValue";
        if is_set_signal_value {
            for arg in args {
                self.emit_web_stub_argument(arg)?;
            }
            return Ok(Some(self.context.i8_type().const_zero().into()));
        }

        let is_computed = callee == "computed"
            || callee == "createMemo"
            || callee == tyrus_core::web::COMPUTED_TARGET
            || tyrus_core::module_loader::original_global_name(callee) == "computed"
            || tyrus_core::module_loader::original_global_name(callee) == "createMemo";
        if is_computed {
            if let Some(arg) = args.first()
                && let ExprKind::ArrowFn { body, .. } = &arg.kind
                && let Some(last_stmt) = body.last()
            {
                match &last_stmt.kind {
                    StmtKind::Return(Some(e)) | StmtKind::Expr(e) => {
                        let val = self.emit_expr(e)?;
                        return Ok(Some(val));
                    }
                    _ => {}
                }
            }
            return Ok(Some(self.context.i32_type().const_zero().into()));
        }

        let is_raw_html = callee == "unsafeRawHtml"
            || callee == tyrus_core::web::UNSAFE_RAW_HTML_TARGET
            || tyrus_core::module_loader::original_global_name(callee) == "unsafeRawHtml";
        if is_raw_html {
            let html_arg = args
                .first()
                .cloned()
                .unwrap_or_else(|| ExprKind::StrLit(String::new()).spanned(Span::DUMMY));
            let vnode = self.emit_object_literal("VNode", &[("tag".to_string(), html_arg)])?;
            return Ok(Some(vnode));
        }

        let is_sanitize_html = callee == "sanitizeHtml"
            || callee == tyrus_core::web::SANITIZE_HTML_TARGET
            || tyrus_core::module_loader::original_global_name(callee) == "sanitizeHtml";
        if is_sanitize_html {
            if let Some(arg) = args.first() {
                return self.emit_expr(arg).map(Some);
            }
            return Ok(Some(
                self.context
                    .ptr_type(inkwell::AddressSpace::default())
                    .const_null()
                    .into(),
            ));
        }

        let is_router_component = matches!(
            callee,
            "Router"
                | "Routes"
                | "Route"
                | "Link"
                | "NavLink"
                | "Outlet"
                | "Show"
                | "For"
                | "Switch"
                | "Match"
                | "ErrorBoundary"
                | "Suspense"
                | "Portal"
                | "Dynamic"
        ) || matches!(
            tyrus_core::module_loader::original_global_name(callee),
            "Router"
                | "Routes"
                | "Route"
                | "Link"
                | "NavLink"
                | "Outlet"
                | "Show"
                | "For"
                | "Switch"
                | "Match"
                | "ErrorBoundary"
                | "Suspense"
                | "Portal"
                | "Dynamic"
        );
        if is_router_component {
            let orig = tyrus_core::module_loader::original_global_name(callee);
            let tag_name = if !orig.is_empty() { orig } else { callee };
            let tag_expr = ExprKind::StrLit(tag_name.to_string()).spanned(Span::DUMMY);
            let vnode = self.emit_object_literal("VNode", &[("tag".to_string(), tag_expr)])?;
            return Ok(Some(vnode));
        }

        let is_navigate = callee == "navigate"
            || tyrus_core::module_loader::original_global_name(callee) == "navigate";
        if is_navigate {
            for arg in args {
                self.emit_web_stub_argument(arg)?;
            }
            return Ok(Some(self.context.i8_type().const_zero().into()));
        }

        let is_router_hook = matches!(callee, "params" | "location" | "useParams" | "useLocation")
            || matches!(
                tyrus_core::module_loader::original_global_name(callee),
                "params" | "location" | "useParams" | "useLocation"
            );
        if is_router_hook {
            let hook = if matches!(callee, "params" | "useParams")
                || matches!(
                    tyrus_core::module_loader::original_global_name(callee),
                    "params" | "useParams"
                ) {
                tyrus_core::web::route_params_type()
            } else {
                Type::Named("LocationInfo".to_string())
            };
            return Ok(Some(self.llvm_type(&hook).const_zero()));
        }

        let is_load_wasm = callee == "loadWasm"
            || callee == tyrus_core::web::LOAD_WASM_TARGET
            || tyrus_core::module_loader::original_global_name(callee) == "loadWasm";
        if is_load_wasm {
            for arg in args {
                self.emit_web_stub_argument(arg)?;
            }
            let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
            return Ok(Some(ptr_ty.const_null().into()));
        }

        let is_lifecycle = callee == "onMount"
            || callee == tyrus_core::web::ON_MOUNT_TARGET
            || callee == "onCleanup"
            || callee == tyrus_core::web::ON_CLEANUP_TARGET
            || matches!(
                tyrus_core::module_loader::original_global_name(callee),
                "onMount" | "onCleanup"
            );
        if is_lifecycle {
            for arg in args {
                self.emit_web_stub_argument(arg)?;
            }
            return Ok(Some(self.context.i8_type().const_zero().into()));
        }

        let is_timer = callee == "setInterval"
            || callee == tyrus_core::web::SET_INTERVAL_TARGET
            || callee == "clearInterval"
            || callee == tyrus_core::web::CLEAR_INTERVAL_TARGET
            || callee == "setTimeout"
            || callee == tyrus_core::web::SET_TIMEOUT_TARGET
            || callee == "clearTimeout"
            || callee == tyrus_core::web::CLEAR_TIMEOUT_TARGET
            || callee == "requestAnimationFrame"
            || callee == tyrus_core::web::REQUEST_ANIMATION_FRAME_TARGET
            || callee == "cancelAnimationFrame"
            || callee == tyrus_core::web::CANCEL_ANIMATION_FRAME_TARGET
            || matches!(
                tyrus_core::module_loader::original_global_name(callee),
                "setInterval"
                    | "clearInterval"
                    | "setTimeout"
                    | "clearTimeout"
                    | "requestAnimationFrame"
                    | "cancelAnimationFrame"
            );
        if is_timer {
            for arg in args {
                self.emit_web_stub_argument(arg)?;
            }
            return Ok(Some(self.context.i32_type().const_zero().into()));
        }

        let is_set_title = callee == "setTitle"
            || callee == tyrus_core::web::SET_TITLE_TARGET
            || tyrus_core::module_loader::original_global_name(callee) == "setTitle";
        if is_set_title {
            for arg in args {
                self.emit_web_stub_argument(arg)?;
            }
            return Ok(Some(self.context.i8_type().const_zero().into()));
        }

        let is_create_root = callee == "createRoot"
            || callee == tyrus_core::web::CREATE_ROOT_TARGET
            || tyrus_core::module_loader::original_global_name(callee) == "createRoot";
        if is_create_root {
            let ret_ty = type_args.first().cloned().unwrap_or(Type::Void);
            if matches!(ret_ty, Type::Function { .. }) {
                let noop_fn_name = "__tyrus_web_noop_disposer";
                let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
                let fn_val = match self.module.get_function(noop_fn_name) {
                    Some(f) => f,
                    None => {
                        let fn_type = self.context.void_type().fn_type(&[ptr_ty.into()], false);
                        let f = self.module.add_function(noop_fn_name, fn_type, None);
                        let entry = self.context.append_basic_block(f, "entry");
                        let current_bb = self.builder.get_insert_block();
                        self.builder.position_at_end(entry);
                        self.builder.build_return(None).unwrap();
                        if let Some(bb) = current_bb {
                            self.builder.position_at_end(bb);
                        }
                        f
                    }
                };
                let closure_struct_ty = self
                    .context
                    .struct_type(&[ptr_ty.into(), ptr_ty.into()], false);
                let mut closure = closure_struct_ty.get_undef();
                closure = self
                    .builder
                    .build_insert_value(
                        closure,
                        fn_val.as_global_value().as_pointer_value(),
                        0,
                        "fn_ptr",
                    )
                    .map_err(|e| e.to_string())?
                    .into_struct_value();
                closure = self
                    .builder
                    .build_insert_value(closure, ptr_ty.const_null(), 1, "env_ptr")
                    .map_err(|e| e.to_string())?
                    .into_struct_value();
                return Ok(Some(closure.into()));
            }
            return Ok(Some(self.context.i8_type().const_zero().into()));
        }

        let is_batch = callee == "batch"
            || callee == "untrack"
            || callee == tyrus_core::web::BATCH_TARGET
            || callee == tyrus_core::web::UNTRACK_TARGET
            || matches!(
                tyrus_core::module_loader::original_global_name(callee),
                "batch" | "untrack"
            );
        if is_batch {
            if let Some(arg) = args.first()
                && let ExprKind::ArrowFn { body, .. } = &arg.kind
                && let Some(last_stmt) = body.last()
            {
                match &last_stmt.kind {
                    StmtKind::Return(Some(e)) | StmtKind::Expr(e) => {
                        let val = self.emit_expr(e)?;
                        return Ok(Some(val));
                    }
                    _ => {}
                }
            }
            return Ok(Some(self.context.i8_type().const_zero().into()));
        }

        let is_storage = matches!(
            callee,
            "getStorageItem"
                | "setStorageItem"
                | "removeStorageItem"
                | "clearStorage"
                | "getSessionItem"
                | "setSessionItem"
                | "removeSessionItem"
                | "clearSession"
                | "getCookie"
                | "setCookie"
                | "removeCookie"
                | "setMeta"
                | "getSearchParam"
        ) || matches!(
            callee,
            tyrus_core::web::GET_STORAGE_ITEM_TARGET
                | tyrus_core::web::SET_STORAGE_ITEM_TARGET
                | tyrus_core::web::REMOVE_STORAGE_ITEM_TARGET
                | tyrus_core::web::CLEAR_STORAGE_TARGET
                | tyrus_core::web::GET_SESSION_ITEM_TARGET
                | tyrus_core::web::SET_SESSION_ITEM_TARGET
                | tyrus_core::web::REMOVE_SESSION_ITEM_TARGET
                | tyrus_core::web::CLEAR_SESSION_TARGET
                | tyrus_core::web::GET_COOKIE_TARGET
                | tyrus_core::web::SET_COOKIE_TARGET
                | tyrus_core::web::REMOVE_COOKIE_TARGET
                | tyrus_core::web::SET_META_TARGET
                | tyrus_core::web::GET_ELEMENT_ATTRIBUTE_TARGET
                | tyrus_core::web::MATCH_ROUTE_TARGET
                | tyrus_core::web::GET_SEARCH_PARAM_TARGET
        ) || matches!(
            tyrus_core::module_loader::original_global_name(callee),
            "getStorageItem"
                | "setStorageItem"
                | "removeStorageItem"
                | "clearStorage"
                | "getSessionItem"
                | "setSessionItem"
                | "removeSessionItem"
                | "clearSession"
                | "getCookie"
                | "setCookie"
                | "removeCookie"
                | "setMeta"
                | "getElementAttribute"
                | "matchRoute"
                | "getSearchParam"
        );
        if is_storage {
            for arg in args {
                self.emit_web_stub_argument(arg)?;
            }
            let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
            return Ok(Some(ptr_ty.const_null().into()));
        }

        let is_fetch_json = matches!(callee, "fetchJson" | "postJson")
            || matches!(
                callee,
                tyrus_core::web::FETCH_JSON_TARGET | tyrus_core::web::POST_JSON_TARGET
            )
            || matches!(
                tyrus_core::module_loader::original_global_name(callee),
                "fetchJson" | "postJson"
            );
        if is_fetch_json {
            for arg in args {
                self.emit_web_stub_argument(arg)?;
            }
            let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
            return Ok(Some(ptr_ty.const_null().into()));
        }

        let is_clipboard = matches!(callee, "clipboardWriteText" | "clipboardReadText")
            || matches!(
                callee,
                tyrus_core::web::CLIPBOARD_WRITE_TEXT_TARGET
                    | tyrus_core::web::CLIPBOARD_READ_TEXT_TARGET
            )
            || matches!(
                tyrus_core::module_loader::original_global_name(callee),
                "clipboardWriteText" | "clipboardReadText"
            );
        if is_clipboard {
            for arg in args {
                self.emit_web_stub_argument(arg)?;
            }
            let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
            return Ok(Some(ptr_ty.const_null().into()));
        }

        let is_perf_now = matches!(
            callee,
            "performanceNow"
                | "measureText"
                | "getDeviceMemory"
                | "performanceMeasure"
                | "getDevicePixelRatio"
                | "getDeviceHeading"
                | "calculateGeoDistance"
                | "getAudioInputVolume"
                | "getVisualViewportHeight"
                | "getEffectiveBandwidth"
                | "getScrollbarWidth"
        ) || matches!(
            callee,
            tyrus_core::web::PERFORMANCE_NOW_TARGET
                | tyrus_core::web::MEASURE_TEXT_TARGET
                | tyrus_core::web::GET_DEVICE_MEMORY_TARGET
                | tyrus_core::web::PERFORMANCE_MEASURE_TARGET
                | tyrus_core::web::GET_DEVICE_PIXEL_RATIO_TARGET
                | tyrus_core::web::GET_DEVICE_HEADING_TARGET
                | tyrus_core::web::CALCULATE_GEO_DISTANCE_TARGET
                | tyrus_core::web::GET_AUDIO_INPUT_VOLUME_TARGET
                | tyrus_core::web::GET_VISUAL_VIEWPORT_HEIGHT_TARGET
                | tyrus_core::web::GET_EFFECTIVE_BANDWIDTH_TARGET
                | tyrus_core::web::GET_SCROLLBAR_WIDTH_TARGET
        ) || matches!(
            tyrus_core::module_loader::original_global_name(callee),
            "performanceNow"
                | "measureText"
                | "getDeviceMemory"
                | "performanceMeasure"
                | "getDevicePixelRatio"
                | "getDeviceHeading"
                | "calculateGeoDistance"
                | "getAudioInputVolume"
                | "getVisualViewportHeight"
                | "getEffectiveBandwidth"
                | "getScrollbarWidth"
        );
        if is_perf_now {
            for arg in args {
                self.emit_web_stub_argument(arg)?;
            }
            return Ok(Some(self.context.f64_type().const_zero().into()));
        }

        let is_scroll = matches!(callee, "scrollTo" | "scrollBy")
            || matches!(
                callee,
                tyrus_core::web::SCROLL_TO_TARGET | tyrus_core::web::SCROLL_BY_TARGET
            )
            || matches!(
                tyrus_core::module_loader::original_global_name(callee),
                "scrollTo" | "scrollBy"
            );
        if is_scroll {
            for arg in args {
                self.emit_web_stub_argument(arg)?;
            }
            return Ok(Some(self.context.i8_type().const_zero().into()));
        }

        let is_online_or_vibrate = matches!(callee, "isOnline" | "vibrate")
            || matches!(
                callee,
                tyrus_core::web::IS_ONLINE_TARGET | tyrus_core::web::VIBRATE_TARGET
            )
            || matches!(
                tyrus_core::module_loader::original_global_name(callee),
                "isOnline" | "vibrate"
            );
        if is_online_or_vibrate {
            for arg in args {
                self.emit_web_stub_argument(arg)?;
            }
            return Ok(Some(self.context.bool_type().const_int(1, false).into()));
        }

        let is_browser_string = matches!(
            callee,
            "prefersColorScheme"
                | "getCssVariable"
                | "getUserAgent"
                | "getLanguage"
                | "cryptoRandomUUID"
                | "getHash"
                | "base64Encode"
                | "base64Decode"
                | "encodeUri"
                | "decodeUri"
                | "createBlobUrl"
                | "canvasToDataUrl"
                | "getSelectionText"
                | "getScreenOrientation"
                | "getElementText"
                | "getElementValue"
                | "getFormData"
                | "serializeForm"
                | "buildUrl"
                | "getElementStyle"
                | "cryptoRandomBytes"
                | "formatNumber"
                | "formatDateTime"
                | "formatRelativeTime"
                | "encodeUriComponent"
                | "decodeUriComponent"
                | "getReferrer"
                | "getConnectionEffectiveType"
                | "escapeHtml"
                | "unescapeHtml"
                | "stripHtml"
                | "truncate"
                | "slugify"
                | "hexToRgb"
                | "rgbToHex"
                | "adjustBrightness"
                | "getElementScroll"
                | "measureElement"
                | "getAudioFrequencyData"
                | "getNetworkType"
                | "computeMetrics"
                | "serializeSignalSnapshot"
                | "takePhoto"
                | "getMemoryUsageInfo"
                | "createVirtualScrollWindow"
        ) || matches!(
            callee,
            tyrus_core::web::PREFERS_COLOR_SCHEME_TARGET
                | tyrus_core::web::GET_CSS_VARIABLE_TARGET
                | tyrus_core::web::GET_USER_AGENT_TARGET
                | tyrus_core::web::GET_LANGUAGE_TARGET
                | tyrus_core::web::CRYPTO_RANDOM_UUID_TARGET
                | tyrus_core::web::GET_HASH_TARGET
                | tyrus_core::web::BASE64_ENCODE_TARGET
                | tyrus_core::web::BASE64_DECODE_TARGET
                | tyrus_core::web::ENCODE_URI_TARGET
                | tyrus_core::web::DECODE_URI_TARGET
                | tyrus_core::web::CREATE_BLOB_URL_TARGET
                | tyrus_core::web::CANVAS_TO_DATA_URL_TARGET
                | tyrus_core::web::GET_SELECTION_TEXT_TARGET
                | tyrus_core::web::GET_SCREEN_ORIENTATION_TARGET
                | tyrus_core::web::GET_ELEMENT_TEXT_TARGET
                | tyrus_core::web::GET_ELEMENT_VALUE_TARGET
                | tyrus_core::web::GET_FORM_DATA_TARGET
                | tyrus_core::web::SERIALIZE_FORM_TARGET
                | tyrus_core::web::BUILD_URL_TARGET
                | tyrus_core::web::GET_ELEMENT_STYLE_TARGET
                | tyrus_core::web::CRYPTO_RANDOM_BYTES_TARGET
                | tyrus_core::web::FORMAT_NUMBER_TARGET
                | tyrus_core::web::FORMAT_DATE_TIME_TARGET
                | tyrus_core::web::FORMAT_RELATIVE_TIME_TARGET
                | tyrus_core::web::ENCODE_URI_COMPONENT_TARGET
                | tyrus_core::web::DECODE_URI_COMPONENT_TARGET
                | tyrus_core::web::GET_REFERRER_TARGET
                | tyrus_core::web::GET_CONNECTION_EFFECTIVE_TYPE_TARGET
                | tyrus_core::web::ESCAPE_HTML_TARGET
                | tyrus_core::web::UNESCAPE_HTML_TARGET
                | tyrus_core::web::STRIP_HTML_TARGET
                | tyrus_core::web::TRUNCATE_TARGET
                | tyrus_core::web::SLUGIFY_TARGET
                | tyrus_core::web::HEX_TO_RGB_TARGET
                | tyrus_core::web::RGB_TO_HEX_TARGET
                | tyrus_core::web::ADJUST_BRIGHTNESS_TARGET
                | tyrus_core::web::GET_ELEMENT_SCROLL_TARGET
                | tyrus_core::web::MEASURE_ELEMENT_TARGET
                | tyrus_core::web::GET_AUDIO_FREQUENCY_DATA_TARGET
                | tyrus_core::web::GET_NETWORK_TYPE_TARGET
                | tyrus_core::web::COMPUTE_METRICS_TARGET
                | tyrus_core::web::SERIALIZE_SIGNAL_SNAPSHOT_TARGET
                | tyrus_core::web::TAKE_PHOTO_TARGET
                | tyrus_core::web::GET_MEMORY_USAGE_INFO_TARGET
                | tyrus_core::web::CREATE_VIRTUAL_SCROLL_WINDOW_TARGET
        ) || matches!(
            tyrus_core::module_loader::original_global_name(callee),
            "prefersColorScheme"
                | "getCssVariable"
                | "getUserAgent"
                | "getLanguage"
                | "cryptoRandomUUID"
                | "getHash"
                | "base64Encode"
                | "base64Decode"
                | "encodeUri"
                | "decodeUri"
                | "createBlobUrl"
                | "canvasToDataUrl"
                | "getSelectionText"
                | "getScreenOrientation"
                | "getElementText"
                | "getElementValue"
                | "getFormData"
                | "serializeForm"
                | "buildUrl"
                | "getElementStyle"
                | "cryptoRandomBytes"
                | "formatNumber"
                | "formatDateTime"
                | "formatRelativeTime"
                | "encodeUriComponent"
                | "decodeUriComponent"
                | "getReferrer"
                | "getConnectionEffectiveType"
                | "escapeHtml"
                | "unescapeHtml"
                | "stripHtml"
                | "truncate"
                | "slugify"
                | "hexToRgb"
                | "rgbToHex"
                | "adjustBrightness"
                | "getElementScroll"
                | "measureElement"
                | "getAudioFrequencyData"
                | "getNetworkType"
                | "computeMetrics"
                | "serializeSignalSnapshot"
                | "takePhoto"
                | "getMemoryUsageInfo"
                | "createVirtualScrollWindow"
        );
        if is_browser_string {
            for arg in args {
                self.emit_web_stub_argument(arg)?;
            }
            return Ok(Some(self.const_string_abi("", "web_str")));
        }

        let is_browser_bool = matches!(
            callee,
            "prefersReducedMotion"
                | "isFullscreen"
                | "canShare"
                | "isDocumentVisible"
                | "isDocumentFocused"
                | "supportsCss"
                | "toggleClass"
                | "hasClass"
                | "hasElementAttribute"
                | "isTouchDevice"
                | "isPointerLocked"
                | "getConnectionSaveData"
                | "isWebGlSupported"
                | "isWebGpuSupported"
                | "isWasmSupported"
                | "isServiceWorkerSupported"
                | "isWebAudioSupported"
                | "isIndexedDbSupported"
                | "isLocalStorageSupported"
                | "isSessionStorageSupported"
                | "isNotificationsSupported"
                | "isGeolocationSupported"
                | "isDarkColor"
                | "isPictureInPictureSupported"
                | "isPictureInPictureActive"
                | "isPrerender"
                | "isLowPowerMode"
                | "isFoldableDevice"
                | "isHdrSupported"
                | "isVirtualKeyboardOpen"
                | "isModalDialogOpen"
                | "vibrateDevicePattern"
                | "supportsCssSelector"
                | "isEyeDropperAvailable"
                | "isScreenWakeLockSupported"
                | "sendBeaconData"
                | "isWebShareSupported"
                | "isTouchScreenDevice"
                | "isPointerLockActive"
                | "isOnlineConnection"
                | "isFontAvailable"
        ) || matches!(
            callee,
            tyrus_core::web::PREFERS_REDUCED_MOTION_TARGET
                | tyrus_core::web::IS_FULLSCREEN_TARGET
                | tyrus_core::web::CAN_SHARE_TARGET
                | tyrus_core::web::IS_DOCUMENT_VISIBLE_TARGET
                | tyrus_core::web::IS_DOCUMENT_FOCUSED_TARGET
                | tyrus_core::web::SUPPORTS_CSS_TARGET
                | tyrus_core::web::TOGGLE_CLASS_TARGET
                | tyrus_core::web::HAS_CLASS_TARGET
                | tyrus_core::web::HAS_ELEMENT_ATTRIBUTE_TARGET
                | tyrus_core::web::IS_TOUCH_DEVICE_TARGET
                | tyrus_core::web::IS_POINTER_LOCKED_TARGET
                | tyrus_core::web::GET_CONNECTION_SAVE_DATA_TARGET
                | tyrus_core::web::IS_WEBGL_SUPPORTED_TARGET
                | tyrus_core::web::IS_WEBGPU_SUPPORTED_TARGET
                | tyrus_core::web::IS_WASM_SUPPORTED_TARGET
                | tyrus_core::web::IS_SERVICE_WORKER_SUPPORTED_TARGET
                | tyrus_core::web::IS_WEB_AUDIO_SUPPORTED_TARGET
                | tyrus_core::web::IS_INDEXED_DB_SUPPORTED_TARGET
                | tyrus_core::web::IS_LOCAL_STORAGE_SUPPORTED_TARGET
                | tyrus_core::web::IS_SESSION_STORAGE_SUPPORTED_TARGET
                | tyrus_core::web::IS_NOTIFICATIONS_SUPPORTED_TARGET
                | tyrus_core::web::IS_GEOLOCATION_SUPPORTED_TARGET
                | tyrus_core::web::IS_DARK_COLOR_TARGET
                | tyrus_core::web::IS_PICTURE_IN_PICTURE_SUPPORTED_TARGET
                | tyrus_core::web::IS_PICTURE_IN_PICTURE_ACTIVE_TARGET
                | tyrus_core::web::IS_PRERENDER_TARGET
                | tyrus_core::web::IS_LOW_POWER_MODE_TARGET
                | tyrus_core::web::IS_FOLDABLE_DEVICE_TARGET
                | tyrus_core::web::IS_HDR_SUPPORTED_TARGET
                | tyrus_core::web::IS_VIRTUAL_KEYBOARD_OPEN_TARGET
                | tyrus_core::web::IS_MODAL_DIALOG_OPEN_TARGET
                | tyrus_core::web::VIBRATE_DEVICE_PATTERN_TARGET
                | tyrus_core::web::SUPPORTS_CSS_SELECTOR_TARGET
                | tyrus_core::web::IS_EYE_DROPPER_AVAILABLE_TARGET
                | tyrus_core::web::IS_SCREEN_WAKE_LOCK_SUPPORTED_TARGET
                | tyrus_core::web::SEND_BEACON_DATA_TARGET
                | tyrus_core::web::IS_WEB_SHARE_SUPPORTED_TARGET
                | tyrus_core::web::IS_TOUCH_SCREEN_DEVICE_TARGET
                | tyrus_core::web::IS_POINTER_LOCK_ACTIVE_TARGET
                | tyrus_core::web::IS_ONLINE_CONNECTION_TARGET
                | tyrus_core::web::IS_FONT_AVAILABLE_TARGET
        ) || matches!(
            tyrus_core::module_loader::original_global_name(callee),
            "prefersReducedMotion"
                | "isFullscreen"
                | "canShare"
                | "isDocumentVisible"
                | "isDocumentFocused"
                | "supportsCss"
                | "toggleClass"
                | "hasClass"
                | "hasElementAttribute"
                | "isTouchDevice"
                | "isPointerLocked"
                | "getConnectionSaveData"
                | "isWebGlSupported"
                | "isWebGpuSupported"
                | "isWasmSupported"
                | "isServiceWorkerSupported"
                | "isWebAudioSupported"
                | "isIndexedDbSupported"
                | "isLocalStorageSupported"
                | "isSessionStorageSupported"
                | "isNotificationsSupported"
                | "isGeolocationSupported"
                | "isDarkColor"
                | "isPictureInPictureSupported"
                | "isPictureInPictureActive"
                | "isPrerender"
                | "isLowPowerMode"
                | "isFoldableDevice"
                | "isHdrSupported"
                | "isVirtualKeyboardOpen"
                | "isModalDialogOpen"
                | "vibrateDevicePattern"
                | "supportsCssSelector"
                | "isEyeDropperAvailable"
                | "isScreenWakeLockSupported"
                | "sendBeaconData"
                | "isWebShareSupported"
                | "isTouchScreenDevice"
                | "isPointerLockActive"
                | "isOnlineConnection"
                | "isFontAvailable"
        );
        if is_browser_bool {
            for arg in args {
                self.emit_web_stub_argument(arg)?;
            }
            return Ok(Some(self.context.bool_type().const_int(0, false).into()));
        }

        let is_browser_void = matches!(
            callee,
            "setCssVariable"
                | "cancelIdleCallback"
                | "speak"
                | "cancelSpeech"
                | "showNotification"
                | "broadcastPost"
                | "announce"
                | "historyBack"
                | "historyForward"
                | "historyGo"
                | "reloadPage"
                | "focus"
                | "blur"
                | "downloadFile"
                | "printPage"
                | "beep"
                | "clearWatch"
                | "scrollIntoView"
                | "setSearchParam"
                | "setHash"
                | "revokeBlobUrl"
                | "resetForm"
                | "clearSelection"
                | "unlockScreenOrientation"
                | "addClass"
                | "removeClass"
                | "setElementText"
                | "setElementValue"
                | "setElementAttribute"
                | "removeElementAttribute"
                | "playTone"
                | "performanceMark"
                | "clearPerformanceMarks"
                | "clearPerformanceMeasures"
                | "setElementStyle"
                | "insertHtml"
                | "removeElement"
                | "stopAudioInputMeter"
                | "exitPointerLock"
                | "scrollToElement"
                | "scrollToTop"
                | "scrollToBottom"
                | "setDocumentFavicon"
                | "downloadBlob"
                | "setElementStyles"
                | "setElementScroll"
                | "stopAllAudio"
                | "createFloating"
                | "lockScroll"
                | "unlockScroll"
                | "createHistoryState"
                | "createSound"
                | "secureErase"
                | "restoreSignalSnapshot"
                | "showModalDialog"
                | "closeModalDialog"
                | "speakText"
                | "scrollIntoViewSmooth"
                | "setDocumentCssVariable"
                | "createScrollToOffset"
                | "unlockScreenOrientationLock"
                | "createCssClassToggle"
                | "createSmoothScrollTop"
                | "createSmoothScrollBottom"
                | "createDynamicFavicon"
        ) || matches!(
            callee,
            tyrus_core::web::SET_CSS_VARIABLE_TARGET
                | tyrus_core::web::CANCEL_IDLE_CALLBACK_TARGET
                | tyrus_core::web::SPEAK_TARGET
                | tyrus_core::web::CANCEL_SPEECH_TARGET
                | tyrus_core::web::SHOW_NOTIFICATION_TARGET
                | tyrus_core::web::BROADCAST_POST_TARGET
                | tyrus_core::web::ANNOUNCE_TARGET
                | tyrus_core::web::HISTORY_BACK_TARGET
                | tyrus_core::web::HISTORY_FORWARD_TARGET
                | tyrus_core::web::HISTORY_GO_TARGET
                | tyrus_core::web::RELOAD_PAGE_TARGET
                | tyrus_core::web::FOCUS_TARGET
                | tyrus_core::web::BLUR_TARGET
                | tyrus_core::web::DOWNLOAD_FILE_TARGET
                | tyrus_core::web::PRINT_PAGE_TARGET
                | tyrus_core::web::BEEP_TARGET
                | tyrus_core::web::CLEAR_WATCH_TARGET
                | tyrus_core::web::SCROLL_INTO_VIEW_TARGET
                | tyrus_core::web::SET_SEARCH_PARAM_TARGET
                | tyrus_core::web::SET_HASH_TARGET
                | tyrus_core::web::REVOKE_BLOB_URL_TARGET
                | tyrus_core::web::RESET_FORM_TARGET
                | tyrus_core::web::CLEAR_SELECTION_TARGET
                | tyrus_core::web::UNLOCK_SCREEN_ORIENTATION_TARGET
                | tyrus_core::web::ADD_CLASS_TARGET
                | tyrus_core::web::REMOVE_CLASS_TARGET
                | tyrus_core::web::SET_ELEMENT_TEXT_TARGET
                | tyrus_core::web::SET_ELEMENT_VALUE_TARGET
                | tyrus_core::web::SET_ELEMENT_ATTRIBUTE_TARGET
                | tyrus_core::web::REMOVE_ELEMENT_ATTRIBUTE_TARGET
                | tyrus_core::web::PLAY_TONE_TARGET
                | tyrus_core::web::PERFORMANCE_MARK_TARGET
                | tyrus_core::web::CLEAR_PERFORMANCE_MARKS_TARGET
                | tyrus_core::web::CLEAR_PERFORMANCE_MEASURES_TARGET
                | tyrus_core::web::SET_ELEMENT_STYLE_TARGET
                | tyrus_core::web::INSERT_HTML_TARGET
                | tyrus_core::web::REMOVE_ELEMENT_TARGET
                | tyrus_core::web::STOP_AUDIO_INPUT_METER_TARGET
                | tyrus_core::web::EXIT_POINTER_LOCK_TARGET
                | tyrus_core::web::SCROLL_TO_ELEMENT_TARGET
                | tyrus_core::web::SCROLL_TO_TOP_TARGET
                | tyrus_core::web::SCROLL_TO_BOTTOM_TARGET
                | tyrus_core::web::SET_DOCUMENT_FAVICON_TARGET
                | tyrus_core::web::DOWNLOAD_BLOB_TARGET
                | tyrus_core::web::SET_ELEMENT_STYLES_TARGET
                | tyrus_core::web::SET_ELEMENT_SCROLL_TARGET
                | tyrus_core::web::STOP_ALL_AUDIO_TARGET
                | tyrus_core::web::CREATE_FLOATING_TARGET
                | tyrus_core::web::LOCK_SCROLL_TARGET
                | tyrus_core::web::UNLOCK_SCROLL_TARGET
                | tyrus_core::web::CREATE_HISTORY_STATE_TARGET
                | tyrus_core::web::CREATE_SOUND_TARGET
                | tyrus_core::web::SECURE_ERASE_TARGET
                | tyrus_core::web::RESTORE_SIGNAL_SNAPSHOT_TARGET
                | tyrus_core::web::SHOW_MODAL_DIALOG_TARGET
                | tyrus_core::web::CLOSE_MODAL_DIALOG_TARGET
                | tyrus_core::web::SPEAK_TEXT_TARGET
                | tyrus_core::web::SCROLL_INTO_VIEW_SMOOTH_TARGET
                | tyrus_core::web::SET_DOCUMENT_CSS_VARIABLE_TARGET
                | tyrus_core::web::CREATE_SCROLL_TO_OFFSET_TARGET
                | tyrus_core::web::UNLOCK_SCREEN_ORIENTATION_LOCK_TARGET
                | tyrus_core::web::CREATE_CSS_CLASS_TOGGLE_TARGET
                | tyrus_core::web::CREATE_SMOOTH_SCROLL_TOP_TARGET
                | tyrus_core::web::CREATE_SMOOTH_SCROLL_BOTTOM_TARGET
                | tyrus_core::web::CREATE_DYNAMIC_FAVICON_TARGET
        ) || matches!(
            tyrus_core::module_loader::original_global_name(callee),
            "setCssVariable"
                | "cancelIdleCallback"
                | "speak"
                | "cancelSpeech"
                | "showNotification"
                | "broadcastPost"
                | "announce"
                | "historyBack"
                | "historyForward"
                | "historyGo"
                | "reloadPage"
                | "focus"
                | "blur"
                | "downloadFile"
                | "printPage"
                | "beep"
                | "clearWatch"
                | "scrollIntoView"
                | "setSearchParam"
                | "setHash"
                | "revokeBlobUrl"
                | "resetForm"
                | "clearSelection"
                | "unlockScreenOrientation"
                | "addClass"
                | "removeClass"
                | "setElementText"
                | "setElementValue"
                | "setElementAttribute"
                | "removeElementAttribute"
                | "playTone"
                | "performanceMark"
                | "clearPerformanceMarks"
                | "clearPerformanceMeasures"
                | "setElementStyle"
                | "insertHtml"
                | "removeElement"
                | "stopAudioInputMeter"
                | "exitPointerLock"
                | "scrollToElement"
                | "scrollToTop"
                | "scrollToBottom"
                | "setDocumentFavicon"
                | "downloadBlob"
                | "setElementStyles"
                | "setElementScroll"
                | "stopAllAudio"
                | "createFloating"
                | "lockScroll"
                | "unlockScroll"
                | "createHistoryState"
                | "createSound"
                | "secureErase"
                | "restoreSignalSnapshot"
                | "showModalDialog"
                | "closeModalDialog"
                | "speakText"
                | "scrollIntoViewSmooth"
                | "setDocumentCssVariable"
                | "createScrollToOffset"
                | "unlockScreenOrientationLock"
                | "createCssClassToggle"
                | "createSmoothScrollTop"
                | "createSmoothScrollBottom"
                | "createDynamicFavicon"
        );
        if is_browser_void {
            for arg in args {
                self.emit_web_stub_argument(arg)?;
            }
            return Ok(Some(self.context.i8_type().const_zero().into()));
        }

        let is_browser_async = matches!(
            callee,
            "requestFullscreen"
                | "exitFullscreen"
                | "share"
                | "requestNotificationPermission"
                | "setAppBadge"
                | "clearAppBadge"
                | "getCurrentPosition"
                | "getBattery"
                | "requestWakeLock"
                | "releaseWakeLock"
                | "registerServiceWorker"
                | "unregisterServiceWorker"
                | "idbSet"
                | "idbGet"
                | "idbDelete"
                | "idbClear"
                | "getUserMedia"
                | "getDisplayMedia"
                | "cachePut"
                | "cacheMatch"
                | "cacheDelete"
                | "queryPermission"
                | "fetchText"
                | "putJson"
                | "patchJson"
                | "deleteJson"
                | "getStorageEstimate"
                | "isStoragePersisted"
                | "requestStoragePersistence"
                | "lockScreenOrientation"
                | "copyToClipboard"
                | "readFromClipboard"
                | "cryptoDigest"
                | "idbGetAllKeys"
                | "idbCount"
                | "compressString"
                | "decompressString"
                | "requestPointerLock"
                | "sleep"
                | "playAudio"
                | "copyElementText"
                | "cryptoHmacSha256"
                | "clipboardWriteBlob"
                | "getDisplayRefreshRate"
                | "resizeImage"
                | "cropImage"
                | "runWorkerTask"
                | "extractDominantColor"
                | "getBatteryStatus"
                | "createEyeDropperPicker"
                | "captureElementScreenshot"
                | "keepScreenAwake"
                | "createSystemNotification"
                | "createWebShareTarget"
                | "createFontLoader"
                | "createScreenOrientationLock"
        ) || matches!(
            callee,
            tyrus_core::web::REQUEST_FULLSCREEN_TARGET
                | tyrus_core::web::EXIT_FULLSCREEN_TARGET
                | tyrus_core::web::SHARE_TARGET
                | tyrus_core::web::REQUEST_NOTIFICATION_PERMISSION_TARGET
                | tyrus_core::web::SET_APP_BADGE_TARGET
                | tyrus_core::web::CLEAR_APP_BADGE_TARGET
                | tyrus_core::web::GET_CURRENT_POSITION_TARGET
                | tyrus_core::web::GET_BATTERY_TARGET
                | tyrus_core::web::REQUEST_WAKE_LOCK_TARGET
                | tyrus_core::web::RELEASE_WAKE_LOCK_TARGET
                | tyrus_core::web::REGISTER_SERVICE_WORKER_TARGET
                | tyrus_core::web::UNREGISTER_SERVICE_WORKER_TARGET
                | tyrus_core::web::IDB_SET_TARGET
                | tyrus_core::web::IDB_GET_TARGET
                | tyrus_core::web::IDB_DELETE_TARGET
                | tyrus_core::web::IDB_CLEAR_TARGET
                | tyrus_core::web::GET_USER_MEDIA_TARGET
                | tyrus_core::web::GET_DISPLAY_MEDIA_TARGET
                | tyrus_core::web::CACHE_PUT_TARGET
                | tyrus_core::web::CACHE_MATCH_TARGET
                | tyrus_core::web::CACHE_DELETE_TARGET
                | tyrus_core::web::QUERY_PERMISSION_TARGET
                | tyrus_core::web::FETCH_TEXT_TARGET
                | tyrus_core::web::PUT_JSON_TARGET
                | tyrus_core::web::PATCH_JSON_TARGET
                | tyrus_core::web::DELETE_JSON_TARGET
                | tyrus_core::web::GET_STORAGE_ESTIMATE_TARGET
                | tyrus_core::web::IS_STORAGE_PERSISTED_TARGET
                | tyrus_core::web::REQUEST_STORAGE_PERSISTENCE_TARGET
                | tyrus_core::web::LOCK_SCREEN_ORIENTATION_TARGET
                | tyrus_core::web::COPY_TO_CLIPBOARD_TARGET
                | tyrus_core::web::READ_FROM_CLIPBOARD_TARGET
                | tyrus_core::web::CRYPTO_DIGEST_TARGET
                | tyrus_core::web::IDB_GET_ALL_KEYS_TARGET
                | tyrus_core::web::IDB_COUNT_TARGET
                | tyrus_core::web::COMPRESS_STRING_TARGET
                | tyrus_core::web::DECOMPRESS_STRING_TARGET
                | tyrus_core::web::REQUEST_POINTER_LOCK_TARGET
                | tyrus_core::web::SLEEP_TARGET
                | tyrus_core::web::PLAY_AUDIO_TARGET
                | tyrus_core::web::COPY_ELEMENT_TEXT_TARGET
                | tyrus_core::web::CRYPTO_HMAC_SHA256_TARGET
                | tyrus_core::web::CLIPBOARD_WRITE_BLOB_TARGET
                | tyrus_core::web::GET_DISPLAY_REFRESH_RATE_TARGET
                | tyrus_core::web::RESIZE_IMAGE_TARGET
                | tyrus_core::web::CROP_IMAGE_TARGET
                | tyrus_core::web::RUN_WORKER_TASK_TARGET
                | tyrus_core::web::EXTRACT_DOMINANT_COLOR_TARGET
                | tyrus_core::web::GET_BATTERY_STATUS_TARGET
                | tyrus_core::web::CREATE_EYE_DROPPER_PICKER_TARGET
                | tyrus_core::web::CAPTURE_ELEMENT_SCREENSHOT_TARGET
                | tyrus_core::web::KEEP_SCREEN_AWAKE_TARGET
                | tyrus_core::web::CREATE_SYSTEM_NOTIFICATION_TARGET
                | tyrus_core::web::CREATE_WEB_SHARE_TARGET_TARGET
                | tyrus_core::web::CREATE_FONT_LOADER_TARGET
                | tyrus_core::web::CREATE_SCREEN_ORIENTATION_LOCK_TARGET
        ) || matches!(
            tyrus_core::module_loader::original_global_name(callee),
            "requestFullscreen"
                | "exitFullscreen"
                | "share"
                | "requestNotificationPermission"
                | "setAppBadge"
                | "clearAppBadge"
                | "getCurrentPosition"
                | "getBattery"
                | "requestWakeLock"
                | "releaseWakeLock"
                | "registerServiceWorker"
                | "unregisterServiceWorker"
                | "idbSet"
                | "idbGet"
                | "idbDelete"
                | "idbClear"
                | "getUserMedia"
                | "getDisplayMedia"
                | "cachePut"
                | "cacheMatch"
                | "cacheDelete"
                | "queryPermission"
                | "fetchText"
                | "putJson"
                | "patchJson"
                | "deleteJson"
                | "getStorageEstimate"
                | "isStoragePersisted"
                | "requestStoragePersistence"
                | "lockScreenOrientation"
                | "copyToClipboard"
                | "readFromClipboard"
                | "cryptoDigest"
                | "idbGetAllKeys"
                | "idbCount"
                | "compressString"
                | "decompressString"
                | "requestPointerLock"
                | "sleep"
                | "playAudio"
                | "copyElementText"
                | "cryptoHmacSha256"
                | "clipboardWriteBlob"
                | "getDisplayRefreshRate"
                | "resizeImage"
                | "cropImage"
                | "runWorkerTask"
                | "extractDominantColor"
                | "getBatteryStatus"
                | "createEyeDropperPicker"
                | "captureElementScreenshot"
                | "keepScreenAwake"
                | "createSystemNotification"
                | "createWebShareTarget"
                | "createFontLoader"
                | "createScreenOrientationLock"
        );
        if is_browser_async {
            for arg in args {
                self.emit_web_stub_argument(arg)?;
            }
            let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
            return Ok(Some(ptr_ty.const_null().into()));
        }

        let is_browser_closure = matches!(
            callee,
            "broadcastSubscribe"
                | "createIntersectionObserver"
                | "createResizeObserver"
                | "onShortcut"
                | "createWebSocket"
                | "createEventSource"
                | "createWorker"
                | "createMutationObserver"
                | "inViewport"
                | "deviceOrientation"
                | "deviceMotion"
                | "onVisibilityChange"
                | "onOnlineChange"
                | "animateElement"
                | "watch"
                | "createPrevious"
                | "onClickOutside"
                | "onHover"
                | "createInfiniteScroll"
                | "createDraggable"
                | "createSwipe"
                | "createFocusTrap"
                | "createPinchZoom"
                | "createHotkeys"
                | "createFps"
                | "createIdleTimer"
                | "createLongPress"
                | "createPageLeave"
                | "createTilt"
                | "createRipple"
                | "createAudioOscillator"
                | "prefetchOnHover"
                | "createInteractionTelemetry"
                | "createCanvasRecorder"
                | "createAdaptiveRate"
                | "createSyncedStore"
                | "createScrollProgress"
                | "createMachine"
                | "createForm"
                | "createFieldValidator"
                | "createSortableList"
                | "createKeyframeAnimation"
                | "createPanZoom"
                | "createPeerConnection"
                | "createFileDropZone"
                | "observeElementSize"
                | "observeElementVisibility"
                | "createVirtualList"
                | "createLazyImage"
                | "createSkeleton"
                | "createWorkerPool"
                | "createSpeechRecognizer"
                | "createSpatialAudio"
                | "createBarcodeScanner"
                | "createGamepad"
                | "createWheelZoom"
                | "createBroadcastChannel"
                | "createSharedWorker"
                | "createA11yAnnouncer"
                | "trapFocusWithin"
                | "createClickRipple"
                | "createScrollSpy"
                | "createMediaQueryList"
                | "createAudioInputMeter"
                | "createAudioVisualizer"
                | "createDebounceDispatcher"
                | "createThrottleDispatcher"
                | "createWebSocketClient"
                | "createIndexedDbClient"
                | "createPointerLock"
                | "createIdleCallback"
                | "createNetworkBandwidthSampler"
                | "createUrlSearchParams"
                | "createHighlightSearch"
                | "createIntersectionObserverRatio"
                | "createClipboardListener"
                | "createFileDropReader"
                | "createBeforeUnloadPrompt"
                | "createCookieStore"
                | "createDomMutationWatcher"
                | "createWorkerTaskQueue"
                | "createPageVisibilityTracker"
                | "createHoverCard"
                | "createLongPressListener"
                | "createClickAwayListener"
                | "createSessionStorageStore"
                | "createLocalStorageStore"
                | "createFpsMeter"
                | "createFocusTrapContainer"
        ) || matches!(
            callee,
            tyrus_core::web::BROADCAST_SUBSCRIBE_TARGET
                | tyrus_core::web::CREATE_INTERSECTION_OBSERVER_TARGET
                | tyrus_core::web::CREATE_RESIZE_OBSERVER_TARGET
                | tyrus_core::web::ON_SHORTCUT_TARGET
                | tyrus_core::web::CREATE_WEBSOCKET_TARGET
                | tyrus_core::web::CREATE_EVENT_SOURCE_TARGET
                | tyrus_core::web::CREATE_WORKER_TARGET
                | tyrus_core::web::CREATE_MUTATION_OBSERVER_TARGET
                | tyrus_core::web::IN_VIEWPORT_TARGET
                | tyrus_core::web::DEVICE_ORIENTATION_TARGET
                | tyrus_core::web::DEVICE_MOTION_TARGET
                | tyrus_core::web::ON_VISIBILITY_CHANGE_TARGET
                | tyrus_core::web::ON_ONLINE_CHANGE_TARGET
                | tyrus_core::web::ANIMATE_ELEMENT_TARGET
                | tyrus_core::web::WATCH_TARGET
                | tyrus_core::web::CREATE_PREVIOUS_TARGET
                | tyrus_core::web::ON_CLICK_OUTSIDE_TARGET
                | tyrus_core::web::ON_HOVER_TARGET
                | tyrus_core::web::CREATE_INFINITE_SCROLL_TARGET
                | tyrus_core::web::CREATE_DRAGGABLE_TARGET
                | tyrus_core::web::CREATE_SWIPE_TARGET
                | tyrus_core::web::CREATE_FOCUS_TRAP_TARGET
                | tyrus_core::web::CREATE_PINCH_ZOOM_TARGET
                | tyrus_core::web::CREATE_HOTKEYS_TARGET
                | tyrus_core::web::CREATE_FPS_TARGET
                | tyrus_core::web::CREATE_IDLE_TIMER_TARGET
                | tyrus_core::web::CREATE_LONG_PRESS_TARGET
                | tyrus_core::web::CREATE_PAGE_LEAVE_TARGET
                | tyrus_core::web::CREATE_TILT_TARGET
                | tyrus_core::web::CREATE_RIPPLE_TARGET
                | tyrus_core::web::CREATE_AUDIO_OSCILLATOR_TARGET
                | tyrus_core::web::PREFETCH_ON_HOVER_TARGET
                | tyrus_core::web::CREATE_INTERACTION_TELEMETRY_TARGET
                | tyrus_core::web::CREATE_CANVAS_RECORDER_TARGET
                | tyrus_core::web::CREATE_ADAPTIVE_RATE_TARGET
                | tyrus_core::web::CREATE_SYNCED_STORE_TARGET
                | tyrus_core::web::CREATE_SCROLL_PROGRESS_TARGET
                | tyrus_core::web::CREATE_MACHINE_TARGET
                | tyrus_core::web::CREATE_FORM_TARGET
                | tyrus_core::web::CREATE_FIELD_VALIDATOR_TARGET
                | tyrus_core::web::CREATE_SORTABLE_LIST_TARGET
                | tyrus_core::web::CREATE_KEYFRAME_ANIMATION_TARGET
                | tyrus_core::web::CREATE_PAN_ZOOM_TARGET
                | tyrus_core::web::CREATE_PEER_CONNECTION_TARGET
                | tyrus_core::web::CREATE_FILE_DROP_ZONE_TARGET
                | tyrus_core::web::OBSERVE_ELEMENT_SIZE_TARGET
                | tyrus_core::web::OBSERVE_ELEMENT_VISIBILITY_TARGET
                | tyrus_core::web::CREATE_VIRTUAL_LIST_TARGET
                | tyrus_core::web::CREATE_LAZY_IMAGE_TARGET
                | tyrus_core::web::CREATE_SKELETON_TARGET
                | tyrus_core::web::CREATE_WORKER_POOL_TARGET
                | tyrus_core::web::CREATE_SPEECH_RECOGNIZER_TARGET
                | tyrus_core::web::CREATE_SPATIAL_AUDIO_TARGET
                | tyrus_core::web::CREATE_BARCODE_SCANNER_TARGET
                | tyrus_core::web::CREATE_GAMEPAD_TARGET
                | tyrus_core::web::CREATE_WHEEL_ZOOM_TARGET
                | tyrus_core::web::CREATE_BROADCAST_CHANNEL_TARGET
                | tyrus_core::web::CREATE_SHARED_WORKER_TARGET
                | tyrus_core::web::CREATE_A11Y_ANNOUNCER_TARGET
                | tyrus_core::web::TRAP_FOCUS_WITHIN_TARGET
                | tyrus_core::web::CREATE_CLICK_RIPPLE_TARGET
                | tyrus_core::web::CREATE_SCROLL_SPY_TARGET
                | tyrus_core::web::CREATE_MEDIA_QUERY_LIST_TARGET
                | tyrus_core::web::CREATE_AUDIO_INPUT_METER_TARGET
                | tyrus_core::web::CREATE_AUDIO_VISUALIZER_TARGET
                | tyrus_core::web::CREATE_DEBOUNCE_DISPATCHER_TARGET
                | tyrus_core::web::CREATE_THROTTLE_DISPATCHER_TARGET
                | tyrus_core::web::CREATE_WEB_SOCKET_CLIENT_TARGET
                | tyrus_core::web::CREATE_INDEXED_DB_CLIENT_TARGET
                | tyrus_core::web::CREATE_POINTER_LOCK_TARGET
                | tyrus_core::web::CREATE_IDLE_CALLBACK_TARGET
                | tyrus_core::web::CREATE_NETWORK_BANDWIDTH_SAMPLER_TARGET
                | tyrus_core::web::CREATE_URL_SEARCH_PARAMS_TARGET
                | tyrus_core::web::CREATE_HIGHLIGHT_SEARCH_TARGET
                | tyrus_core::web::CREATE_INTERSECTION_OBSERVER_RATIO_TARGET
                | tyrus_core::web::CREATE_CLIPBOARD_LISTENER_TARGET
                | tyrus_core::web::CREATE_FILE_DROP_READER_TARGET
                | tyrus_core::web::CREATE_BEFORE_UNLOAD_PROMPT_TARGET
                | tyrus_core::web::CREATE_COOKIE_STORE_TARGET
                | tyrus_core::web::CREATE_DOM_MUTATION_WATCHER_TARGET
                | tyrus_core::web::CREATE_WORKER_TASK_QUEUE_TARGET
                | tyrus_core::web::CREATE_PAGE_VISIBILITY_TRACKER_TARGET
                | tyrus_core::web::CREATE_HOVER_CARD_TARGET
                | tyrus_core::web::CREATE_LONG_PRESS_LISTENER_TARGET
                | tyrus_core::web::CREATE_CLICK_AWAY_LISTENER_TARGET
                | tyrus_core::web::CREATE_SESSION_STORAGE_STORE_TARGET
                | tyrus_core::web::CREATE_LOCAL_STORAGE_STORE_TARGET
                | tyrus_core::web::CREATE_FPS_METER_TARGET
                | tyrus_core::web::CREATE_FOCUS_TRAP_CONTAINER_TARGET
        ) || matches!(
            tyrus_core::module_loader::original_global_name(callee),
            "broadcastSubscribe"
                | "createIntersectionObserver"
                | "createResizeObserver"
                | "onShortcut"
                | "createWebSocket"
                | "createEventSource"
                | "createWorker"
                | "createMutationObserver"
                | "inViewport"
                | "deviceOrientation"
                | "deviceMotion"
                | "onVisibilityChange"
                | "onOnlineChange"
                | "animateElement"
                | "watch"
                | "createPrevious"
                | "onClickOutside"
                | "onHover"
                | "createInfiniteScroll"
                | "createDraggable"
                | "createSwipe"
                | "createFocusTrap"
                | "createPinchZoom"
                | "createHotkeys"
                | "createFps"
                | "createIdleTimer"
                | "createLongPress"
                | "createPageLeave"
                | "createTilt"
                | "createRipple"
                | "createAudioOscillator"
                | "prefetchOnHover"
                | "createInteractionTelemetry"
                | "createCanvasRecorder"
                | "createAdaptiveRate"
                | "createSyncedStore"
                | "createScrollProgress"
                | "createMachine"
                | "createForm"
                | "createFieldValidator"
                | "createSortableList"
                | "createKeyframeAnimation"
                | "createPanZoom"
                | "createPeerConnection"
                | "createFileDropZone"
                | "observeElementSize"
                | "observeElementVisibility"
                | "createVirtualList"
                | "createLazyImage"
                | "createSkeleton"
                | "createWorkerPool"
                | "createSpeechRecognizer"
                | "createSpatialAudio"
                | "createBarcodeScanner"
                | "createGamepad"
                | "createWheelZoom"
                | "createBroadcastChannel"
                | "createSharedWorker"
                | "createA11yAnnouncer"
                | "trapFocusWithin"
                | "createClickRipple"
                | "createScrollSpy"
                | "createMediaQueryList"
                | "createAudioInputMeter"
                | "createAudioVisualizer"
                | "createDebounceDispatcher"
                | "createThrottleDispatcher"
                | "createWebSocketClient"
                | "createIndexedDbClient"
                | "createPointerLock"
                | "createIdleCallback"
                | "createNetworkBandwidthSampler"
                | "createUrlSearchParams"
                | "createHighlightSearch"
                | "createIntersectionObserverRatio"
                | "createClipboardListener"
                | "createFileDropReader"
                | "createBeforeUnloadPrompt"
                | "createCookieStore"
                | "createDomMutationWatcher"
                | "createWorkerTaskQueue"
                | "createPageVisibilityTracker"
                | "createHoverCard"
                | "createLongPressListener"
                | "createClickAwayListener"
                | "createSessionStorageStore"
                | "createLocalStorageStore"
                | "createFpsMeter"
                | "createFocusTrapContainer"
        );
        if is_browser_closure {
            for arg in args {
                self.emit_web_stub_argument(arg)?;
            }
            let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
            let noop_fn_name = "__tyrus_web_noop_disposer";
            let fn_val = match self.module.get_function(noop_fn_name) {
                Some(f) => f,
                None => {
                    let fn_type = self.context.void_type().fn_type(&[ptr_ty.into()], false);
                    let f = self.module.add_function(noop_fn_name, fn_type, None);
                    let entry = self.context.append_basic_block(f, "entry");
                    let current_bb = self.builder.get_insert_block();
                    self.builder.position_at_end(entry);
                    self.builder.build_return(None).unwrap();
                    if let Some(bb) = current_bb {
                        self.builder.position_at_end(bb);
                    }
                    f
                }
            };
            let closure_struct_ty = self
                .context
                .struct_type(&[ptr_ty.into(), ptr_ty.into()], false);
            let mut closure = closure_struct_ty.get_undef();
            closure = self
                .builder
                .build_insert_value(
                    closure,
                    fn_val.as_global_value().as_pointer_value(),
                    0,
                    "fn_ptr",
                )
                .map_err(|e| e.to_string())?
                .into_struct_value();
            closure = self
                .builder
                .build_insert_value(closure, ptr_ty.const_null(), 1, "env_ptr")
                .map_err(|e| e.to_string())?
                .into_struct_value();
            return Ok(Some(closure.into()));
        }

        let is_browser_i32 = matches!(
            callee,
            "requestIdleCallback"
                | "windowWidth"
                | "windowHeight"
                | "windowScrollX"
                | "windowScrollY"
                | "watchPosition"
                | "getHardwareConcurrency"
                | "getGamepadCount"
                | "getRoundTripTime"
                | "getDeviceCpuCores"
        ) || matches!(
            callee,
            tyrus_core::web::REQUEST_IDLE_CALLBACK_TARGET
                | tyrus_core::web::WINDOW_WIDTH_TARGET
                | tyrus_core::web::WINDOW_HEIGHT_TARGET
                | tyrus_core::web::WINDOW_SCROLL_X_TARGET
                | tyrus_core::web::WINDOW_SCROLL_Y_TARGET
                | tyrus_core::web::WATCH_POSITION_TARGET
                | tyrus_core::web::GET_HARDWARE_CONCURRENCY_TARGET
                | tyrus_core::web::GET_GAMEPAD_COUNT_TARGET
                | tyrus_core::web::GET_ROUND_TRIP_TIME_TARGET
                | tyrus_core::web::GET_DEVICE_CPU_CORES_TARGET
        ) || matches!(
            tyrus_core::module_loader::original_global_name(callee),
            "requestIdleCallback"
                | "windowWidth"
                | "windowHeight"
                | "windowScrollX"
                | "windowScrollY"
                | "watchPosition"
                | "getHardwareConcurrency"
                | "getGamepadCount"
                | "getRoundTripTime"
                | "getDeviceCpuCores"
        );
        if is_browser_i32 {
            for arg in args {
                self.emit_web_stub_argument(arg)?;
            }
            return Ok(Some(self.context.i32_type().const_zero().into()));
        }

        let is_browser_struct = matches!(
            callee,
            "getScreenInfo" | "getNetworkInfo" | "getElementRect" | "calculateVirtualWindow"
        ) || matches!(
            callee,
            tyrus_core::web::GET_SCREEN_INFO_TARGET
                | tyrus_core::web::GET_NETWORK_INFO_TARGET
                | tyrus_core::web::GET_ELEMENT_RECT_TARGET
                | tyrus_core::web::CALCULATE_VIRTUAL_WINDOW_TARGET
        ) || matches!(
            tyrus_core::module_loader::original_global_name(callee),
            "getScreenInfo" | "getNetworkInfo" | "getElementRect" | "calculateVirtualWindow"
        );
        if is_browser_struct {
            for arg in args {
                self.emit_web_stub_argument(arg)?;
            }
            let ret_name = if callee.contains("Screen") || callee.contains("screen") {
                "ScreenInfo"
            } else if callee.contains("Rect") || callee.contains("rect") {
                "DomRect"
            } else if callee.contains("Virtual") || callee.contains("virtual") {
                "VirtualWindow"
            } else {
                "NetworkInfo"
            };
            let struct_ty = self.llvm_type(&Type::Named(ret_name.to_string()));
            return Ok(Some(struct_ty.const_zero()));
        }

        let is_browser_string_array = matches!(callee, "getSpeechVoices" | "getPreferredLanguages")
            || matches!(
                callee,
                tyrus_core::web::GET_SPEECH_VOICES_TARGET
                    | tyrus_core::web::GET_PREFERRED_LANGUAGES_TARGET
            )
            || matches!(
                tyrus_core::module_loader::original_global_name(callee),
                "getSpeechVoices" | "getPreferredLanguages"
            );
        if is_browser_string_array {
            for arg in args {
                self.emit_web_stub_argument(arg)?;
            }
            let arr_ty = self.llvm_type(&Type::Array(Box::new(Type::Str)));
            return Ok(Some(arr_ty.const_zero()));
        }

        self.emit_web_stub(callee, args)
    }

    /// Any other function of the web module: nothing to do without a browser,
    /// so the arguments are evaluated and the result is the empty value of the
    /// type it declares.
    fn emit_web_stub(
        &mut self,
        callee: &str,
        args: &[Expr],
    ) -> Result<Option<BasicValueEnum<'ctx>>, String> {
        let Some(returned) = tyrus_core::web::function_result(callee) else {
            return Ok(None);
        };
        for arg in args {
            self.emit_web_stub_argument(arg)?;
        }
        Ok(Some(match returned {
            Type::Void => self.context.i8_type().const_zero().into(),
            Type::Str => self.const_string_abi("", "web_str"),
            returned => self.llvm_type(&returned).const_zero(),
        }))
    }
}
