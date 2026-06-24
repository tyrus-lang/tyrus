//! Shared code-generation lifecycle, scopes, LLVM types, and functions.

use super::*;

impl<'ctx> Codegen<'ctx> {
    pub fn new(context: &'ctx Context, module_name: &str, optimize: bool) -> Self {
        let module = context.create_module(module_name);
        module.set_triple(&TargetMachine::get_default_triple());

        let interfaces = HashMap::from([
            (
                "HttpRequest".to_string(),
                vec![
                    Field {
                        name: "method".to_string(),
                        ty: Type::Str,
                        readonly: false,
                        optional: false,
                    },
                    Field {
                        name: "path".to_string(),
                        ty: Type::Str,
                        readonly: false,
                        optional: false,
                    },
                    Field {
                        name: "body".to_string(),
                        ty: Type::Str,
                        readonly: false,
                        optional: false,
                    },
                ],
            ),
            (
                "HttpResponse".to_string(),
                vec![
                    Field {
                        name: "status".to_string(),
                        ty: Type::I32,
                        readonly: false,
                        optional: false,
                    },
                    Field {
                        name: "body".to_string(),
                        ty: Type::Str,
                        readonly: false,
                        optional: false,
                    },
                ],
            ),
            (
                "CorsOptions".to_string(),
                vec![
                    Field {
                        name: "origin".to_string(),
                        ty: Type::Array(Box::new(Type::Str)),
                        readonly: false,
                        optional: false,
                    },
                    Field {
                        name: "methods".to_string(),
                        ty: Type::Array(Box::new(Type::Str)),
                        readonly: false,
                        optional: false,
                    },
                    Field {
                        name: "allowedHeaders".to_string(),
                        ty: Type::Array(Box::new(Type::Str)),
                        readonly: false,
                        optional: false,
                    },
                    Field {
                        name: "exposedHeaders".to_string(),
                        ty: Type::Array(Box::new(Type::Str)),
                        readonly: false,
                        optional: false,
                    },
                    Field {
                        name: "credentials".to_string(),
                        ty: Type::Bool,
                        readonly: false,
                        optional: false,
                    },
                    Field {
                        name: "maxAge".to_string(),
                        ty: Type::I32,
                        readonly: false,
                        optional: false,
                    },
                ],
            ),
        ]);
        Self {
            context,
            module,
            builder: context.create_builder(),
            vars: vec![HashMap::new()],
            var_concrete_types: vec![HashMap::new()],
            fns: HashMap::new(),
            fn_signatures: HashMap::new(),
            fn_param_metadata: HashMap::new(),
            generic_fns: HashMap::new(),
            generic_specializations: HashMap::new(),
            type_substitutions: Vec::new(),
            return_types: Vec::new(),
            interfaces,
            arrow_fn_count: 0,
            loop_stack: Vec::new(),
            optimized: optimize,
        }
    }

    // ── Scope helpers ─────────────────────────────────────────────────────────

    pub(super) fn push_scope(&mut self) {
        self.vars.push(HashMap::new());
        self.var_concrete_types.push(HashMap::new());
    }
    pub(super) fn pop_scope(&mut self) {
        self.vars.pop();
        self.var_concrete_types.pop();
    }

    pub(super) fn store_var(&mut self, name: &str, ptr: PointerValue<'ctx>, ty: Type) {
        if let Some(scope) = self.vars.last_mut() {
            scope.insert(name.to_string(), (ptr, ty));
        }
    }

    pub(super) fn load_var(&self, name: &str) -> Option<(PointerValue<'ctx>, Type)> {
        for scope in self.vars.iter().rev() {
            if let Some(v) = scope.get(name) {
                return Some(v.clone());
            }
        }
        None
    }

    pub(super) fn store_concrete_type(&mut self, name: &str, concrete: Type) {
        if let Some(scope) = self.var_concrete_types.last_mut() {
            scope.insert(name.to_string(), concrete);
        }
    }

    pub(super) fn load_concrete_type(&self, name: &str) -> Option<Type> {
        for scope in self.var_concrete_types.iter().rev() {
            if let Some(ty) = scope.get(name) {
                return Some(ty.clone());
            }
        }
        None
    }

    fn lit_underlying_type(&self, expr: &Box<Expr>) -> Type {
        match expr.as_ref() {
            Expr::StrLit(_) => Type::Str,
            Expr::IntLit(_) => Type::I32,
            Expr::FloatLit(_) => Type::F64,
            Expr::BoolLit(_) => Type::Bool,
            Expr::Null => Type::Never,
            _ => Type::Never,
        }
    }

    fn type_query_underlying_type(&self, expr: &Box<Expr>) -> Type {
        // typeof expr at the type level (type T = typeof someVar) resolves
        // to the static type of the expression. Fallback to Str for runtime typeof.
        match expr.as_ref() {
            Expr::Ident(name) => self.load_var(name).map(|(_, ty)| ty).unwrap_or(Type::Str),
            _ => Type::Str,
        }
    }

    // ── LLVM type helpers ─────────────────────────────────────────────────────

    pub(super) fn llvm_type(&self, ty: &Type) -> BasicTypeEnum<'ctx> {
        let resolved = self.resolve_type(ty);
        if &resolved != ty {
            return self.llvm_type(&resolved);
        }
        match ty {
            Type::Infer => unreachable!("contextual type reached LLVM code generation"),
            Type::I32 => self.context.i32_type().into(),
            Type::I64 => self.context.i64_type().into(),
            Type::F32 => self.context.f32_type().into(),
            Type::F64 => self.context.f64_type().into(),
            Type::Bool => self.context.bool_type().into(),
            Type::Array(_) => self
                .context
                .struct_type(
                    &[
                        self.context
                            .ptr_type(inkwell::AddressSpace::default())
                            .into(),
                        self.context.i64_type().into(),
                        self.context.i64_type().into(),
                    ],
                    false,
                )
                .into(),
            Type::Named(name) => {
                if name == "HttpRouter" {
                    return self
                        .context
                        .ptr_type(inkwell::AddressSpace::default())
                        .into();
                }
                let fields = self
                    .interfaces
                    .get(name)
                    .unwrap_or_else(|| panic!("unknown interface `{name}`"));
                self.context
                    .struct_type(
                        &fields
                            .iter()
                            .map(|field| self.llvm_type(&field_storage_type(field)))
                            .collect::<Vec<_>>(),
                        false,
                    )
                    .into()
            }
            Type::Ref(inner) | Type::MutRef(inner) => self.llvm_type(inner),
            Type::Function { .. } | Type::GenericFunction { .. } => self
                .context
                .struct_type(
                    &[
                        self.context
                            .ptr_type(inkwell::AddressSpace::default())
                            .into(),
                        self.context
                            .ptr_type(inkwell::AddressSpace::default())
                            .into(),
                    ],
                    false,
                )
                .into(),
            Type::Str | Type::Optional(_) | Type::Generic(_) => self
                .context
                .ptr_type(inkwell::AddressSpace::default())
                .into(),
            Type::Object(fields) => self
                .context
                .struct_type(
                    &fields
                        .iter()
                        .map(|field| self.llvm_type(&field_storage_type(field)))
                        .collect::<Vec<_>>(),
                    false,
                )
                .into(),
            Type::Union(_) => self
                .context
                .ptr_type(inkwell::AddressSpace::default())
                .into(),
            Type::Unknown => self
                .context
                .ptr_type(inkwell::AddressSpace::default())
                .into(),
            Type::Never => unreachable!("never has no runtime value representation"),
            Type::Lit(expr) => self.llvm_type(&self.lit_underlying_type(expr)),
            Type::TypeQuery(expr) => self.llvm_type(&self.type_query_underlying_type(expr)),
            Type::Void => unreachable!("void has no value representation"),
        }
    }

    pub(super) fn emit_zero(&self, ty: &Type) -> Result<BasicValueEnum<'ctx>, String> {
        Ok(match ty {
            Type::I32 | Type::I64 | Type::Bool => {
                let int_ty = self.llvm_type(ty).into_int_type();
                int_ty.const_int(0, false).into()
            }
            Type::F32 => self.context.f32_type().const_float(0.0).into(),
            Type::F64 => self.context.f64_type().const_float(0.0).into(),
            Type::Str | Type::Union(_) | Type::Ref(_) | Type::MutRef(_) => self
                .context
                .ptr_type(inkwell::AddressSpace::default())
                .const_null()
                .into(),
            _ => {
                let bt: BasicTypeEnum<'ctx> = self.llvm_type(ty);
                bt.const_zero()
            }
        })
    }

    pub(super) fn resolve_type(&self, ty: &Type) -> Type {
        match self.type_substitutions.last() {
            Some(substitutions) => substitute_type(ty, substitutions),
            None => ty.clone(),
        }
    }

    pub(super) fn llvm_fn_type(&self, params: &[Type], ret_type: &Type) -> FunctionType<'ctx> {
        let param_types: Vec<_> = params.iter().map(|ty| self.llvm_type(ty).into()).collect();

        match ret_type {
            Type::Void => self.context.void_type().fn_type(&param_types, false),
            ty => self.llvm_type(ty).fn_type(&param_types, false),
        }
    }

    pub(super) fn llvm_closure_fn_type(
        &self,
        params: &[Type],
        ret_type: &Type,
    ) -> FunctionType<'ctx> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let mut param_types: Vec<BasicMetadataTypeEnum<'ctx>> = vec![pointer.into()];
        param_types.extend(
            params
                .iter()
                .map(|ty| BasicMetadataTypeEnum::from(self.llvm_type(ty))),
        );
        match ret_type {
            Type::Void => self.context.void_type().fn_type(&param_types, false),
            ty => self.llvm_type(ty).fn_type(&param_types, false),
        }
    }

    // ── External function declarations ────────────────────────────────────────

    pub(super) fn declare_puts(&self) -> FunctionValue<'ctx> {
        if let Some(f) = self.module.get_function("puts") {
            return f;
        }
        let i8_ptr = self.context.ptr_type(inkwell::AddressSpace::default());
        let puts_ty = self.context.i32_type().fn_type(&[i8_ptr.into()], false);
        self.module.add_function("puts", puts_ty, None)
    }

    pub(super) fn declare_printf(&self) -> FunctionValue<'ctx> {
        if let Some(f) = self.module.get_function("printf") {
            return f;
        }
        let i8_ptr = self.context.ptr_type(inkwell::AddressSpace::default());
        let printf_ty = self.context.i32_type().fn_type(&[i8_ptr.into()], true);
        self.module.add_function("printf", printf_ty, None)
    }

    pub(super) fn declare_dprintf(&self) -> FunctionValue<'ctx> {
        if let Some(function) = self.module.get_function("dprintf") {
            return function;
        }
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let function_type = self
            .context
            .i32_type()
            .fn_type(&[self.context.i32_type().into(), pointer.into()], true);
        self.module.add_function("dprintf", function_type, None)
    }

    pub(super) fn declare_snprintf(&self) -> FunctionValue<'ctx> {
        if let Some(f) = self.module.get_function("snprintf") {
            return f;
        }
        let ptr = self.context.ptr_type(inkwell::AddressSpace::default());
        let ty = self.context.i32_type().fn_type(
            &[ptr.into(), self.context.i64_type().into(), ptr.into()],
            true,
        );
        self.module.add_function("snprintf", ty, None)
    }

    pub(super) fn declare_libc_fn(
        &self,
        name: &str,
        params: &[BasicTypeEnum<'ctx>],
        return_type: Option<BasicTypeEnum<'ctx>>,
    ) -> FunctionValue<'ctx> {
        if let Some(function) = self.module.get_function(name) {
            return function;
        }

        let params: Vec<_> = params.iter().map(|ty| (*ty).into()).collect();
        let function_type = match return_type {
            Some(ty) => ty.fn_type(&params, false),
            None => self.context.void_type().fn_type(&params, false),
        };
        self.module.add_function(name, function_type, None)
    }

    // ── Entry point ───────────────────────────────────────────────────────────

    pub fn compile(mut self, program: &Program, output: &str) -> Result<(), String> {
        for item in &program.items {
            if let Item::InterfaceDecl { name, fields } = item {
                self.interfaces.insert(name.clone(), fields.clone());
            }
            if let Item::TypeAlias {
                name,
                ty,
                merged_fields,
            } = item
            {
                if !merged_fields.is_empty() {
                    self.interfaces.insert(name.clone(), merged_fields.clone());
                } else if let Type::Union(variants) = ty {
                    let fields = merged_union_fields(variants);
                    if !fields.is_empty() {
                        self.interfaces.insert(name.clone(), fields);
                    }
                }
            }
        }
        // Forward-declare functions and module-level storage so references do
        // not depend on declaration order.
        for item in &program.items {
            match item {
                Item::FnDecl {
                    name,
                    type_params,
                    params,
                    ret_type,
                    body,
                } if !type_params.is_empty() => {
                    self.generic_fns.insert(
                        name.clone(),
                        GenericFunctionDefinition {
                            type_params: type_params.clone(),
                            params: params.clone(),
                            ret_type: ret_type.clone(),
                            body: body.clone(),
                        },
                    );
                }
                Item::FnDecl {
                    name,
                    params,
                    ret_type,
                    ..
                } => self.forward_declare_fn(name, params, ret_type),
                Item::Stmt(Stmt::VarDecl { name, ty, .. }) => {
                    let llvm_type = self.llvm_type(ty);
                    let global = self.module.add_global(llvm_type, None, name);
                    global.set_initializer(&llvm_type.const_zero());
                    self.store_var(name, global.as_pointer_value(), ty.clone());
                }
                Item::TypeAlias { .. } => {}
                _ => {}
            }
        }

        for item in &program.items {
            self.emit_item(item)?;
        }

        self.finish_main();

        self.module
            .verify()
            .map_err(|error| format!("invalid LLVM IR: {error}"))?;

        // Emit LLVM IR to file
        let ll_path = format!("{output}.ll");
        self.module
            .print_to_file(Path::new(&ll_path))
            .map_err(|e| format!("error writing IR: {e}"))?;

        Ok(())
    }

    pub(super) fn forward_declare_fn(&mut self, name: &str, params: &[Param], ret_type: &Type) {
        let codegen_types: Vec<_> = params
            .iter()
            .map(|param| {
                if param.optional && param.default_value.is_none() && !param.rest {
                    // Optional params without default use Optional<T> (pointer) in LLVM
                    Type::Optional(Box::new(param.ty.clone()))
                } else {
                    param.ty.clone()
                }
            })
            .collect();

        let is_varargs = params.last().is_some_and(|p| p.rest);
        let fn_type = if is_varargs {
            let types: Vec<_> = codegen_types
                .iter()
                .map(|ty| self.llvm_type(ty).into())
                .collect();
            match ret_type {
                Type::Void => self.context.void_type().fn_type(&types, true),
                ty => self.llvm_type(ty).fn_type(&types, true),
            }
        } else if name == "main" && matches!(ret_type, Type::Void) {
            let types: Vec<_> = codegen_types
                .iter()
                .map(|ty| self.llvm_type(ty).into())
                .collect();
            self.context.i32_type().fn_type(&types, false)
        } else {
            self.llvm_fn_type(&codegen_types, ret_type)
        };

        let fn_val = self.module.add_function(name, fn_type, None);
        self.fns.insert(name.to_string(), fn_val);
        self.fn_signatures
            .insert(name.to_string(), (codegen_types, ret_type.clone()));
        self.fn_param_metadata
            .insert(name.to_string(), params.to_vec());
    }

    pub(super) fn specialize_generic_function(
        &mut self,
        name: &str,
        type_args: &[Type],
        args: &[Expr],
    ) -> Result<(FunctionValue<'ctx>, Vec<Type>, Type), String> {
        let definition = self
            .generic_fns
            .get(name)
            .cloned()
            .ok_or_else(|| format!("internal: generic function `{name}` was not registered"))?;
        if !type_args.is_empty() && type_args.len() != definition.type_params.len() {
            return Err(format!(
                "error: generic function `{name}` expects {} type argument(s), found {}",
                definition.type_params.len(),
                type_args.len()
            ));
        }

        let mut substitutions = HashMap::new();
        for (parameter, concrete) in definition.type_params.iter().zip(type_args) {
            substitutions.insert(parameter.name.clone(), self.resolve_type(concrete));
        }
        for (parameter, argument) in definition.params.iter().zip(args) {
            if let Some(actual) = self.codegen_expr_type(argument) {
                infer_codegen_generics(&parameter.ty, &actual, &mut substitutions)?;
            }
        }
        for parameter in &definition.type_params {
            if !substitutions.contains_key(&parameter.name) {
                return Err(format!(
                    "error: cannot infer type parameter `{}` for `{name}`",
                    parameter.name
                ));
            }
        }

        let params = definition
            .params
            .iter()
            .map(|parameter| substitute_type(&parameter.ty, &substitutions))
            .collect::<Vec<_>>();
        let ret_type = substitute_type(&definition.ret_type, &substitutions);
        let symbol = format!(
            "{name}.__rsts_generic.{}",
            definition
                .type_params
                .iter()
                .map(|parameter| mangle_type(&substitutions[&parameter.name]))
                .collect::<Vec<_>>()
                .join(".")
        );
        if let Some(function) = self.generic_specializations.get(&symbol).copied() {
            return Ok((function, params, ret_type));
        }

        let function =
            self.module
                .add_function(&symbol, self.llvm_fn_type(&params, &ret_type), None);
        // Register before emitting the body so recursive generic calls reuse it.
        self.generic_specializations
            .insert(symbol.clone(), function);

        let previous_block = self.builder.get_insert_block();
        let global_scope = self.vars.first().cloned().unwrap_or_default();
        let previous_vars = std::mem::replace(&mut self.vars, vec![global_scope]);
        self.type_substitutions.push(substitutions);
        self.return_types.push(ret_type.clone());
        self.push_scope();

        let result = (|| -> Result<(), String> {
            let entry = self.context.append_basic_block(function, "entry");
            self.builder.position_at_end(entry);
            for (index, (parameter, concrete_type)) in
                definition.params.iter().zip(&params).enumerate()
            {
                match &parameter.pattern {
                    ParamPattern::Name(name) => {
                        let alloca = self
                            .builder
                            .build_alloca(self.llvm_type(concrete_type), name)
                            .unwrap();
                        let value = function.get_nth_param(index as u32).unwrap();
                        self.builder.build_store(alloca, value).unwrap();
                        self.store_var(name, alloca, concrete_type.clone());
                    }
                    ParamPattern::Array(names) => {
                        let llvm_ty = self.llvm_type(concrete_type);
                        let alloca = self
                            .builder
                            .build_alloca(llvm_ty, "generic_param_array")
                            .unwrap();
                        let value = function.get_nth_param(index as u32).unwrap();
                        self.builder.build_store(alloca, value).unwrap();
                        let array_val = self
                            .builder
                            .build_load(llvm_ty, alloca, "generic_param_array_loaded")
                            .map_err(|e| e.to_string())?
                            .into_struct_value();
                        let data = self
                            .builder
                            .build_extract_value(array_val, 0, "generic_param_data")
                            .unwrap()
                            .into_pointer_value();
                        let length = self
                            .builder
                            .build_extract_value(array_val, 1, "generic_param_len")
                            .unwrap()
                            .into_int_value();
                        let Type::Array(element) = &concrete_type else {
                            return Err(
                                "error: generic array destructure param must have array type"
                                    .to_string(),
                            );
                        };
                        let resolved_element = self.resolve_type(element);
                        let element_llvm = self.llvm_type(&resolved_element);
                        let i64_type = self.context.i64_type();
                        for (j, binding_name) in names.iter().enumerate() {
                            let idx = i64_type.const_int(j as u64, false);
                            self.emit_array_bounds_check(idx, length)?;
                            let slot = unsafe {
                                self.builder
                                    .build_gep(element_llvm, data, &[idx], binding_name)
                                    .unwrap()
                            };
                            let val = self
                                .builder
                                .build_load(element_llvm, slot, binding_name)
                                .map_err(|e| e.to_string())?;
                            let binding_alloca = self
                                .builder
                                .build_alloca(element_llvm, binding_name)
                                .unwrap();
                            self.builder.build_store(binding_alloca, val).unwrap();
                            self.store_var(binding_name, binding_alloca, resolved_element.clone());
                        }
                    }
                    ParamPattern::Object(names) => {
                        let llvm_ty = self.llvm_type(concrete_type);
                        let alloca = self
                            .builder
                            .build_alloca(llvm_ty, "generic_param_obj")
                            .unwrap();
                        let value = function.get_nth_param(index as u32).unwrap();
                        self.builder.build_store(alloca, value).unwrap();
                        let struct_val = self
                            .builder
                            .build_load(llvm_ty, alloca, "generic_param_obj_loaded")
                            .map_err(|e| e.to_string())?
                            .into_struct_value();
                        let Type::Named(name) = &concrete_type else {
                            return Err(
                                "error: generic object destructure param must have a named type"
                                    .to_string(),
                            );
                        };
                        let interface = self
                            .interfaces
                            .get(name.as_str())
                            .cloned()
                            .unwrap_or_default();
                        for binding_name in names {
                            let index = interface
                                .iter()
                                .position(|c| c.name == *binding_name)
                                .ok_or_else(|| {
                                    format!("error: type `{name}` has no field `{binding_name}`")
                                })?;
                            let field_val = self
                                .builder
                                .build_extract_value(struct_val, index as u32, binding_name)
                                .map_err(|e| e.to_string())?;
                            let field_ty = field_storage_type(&interface[index]);
                            let resolved_ty = self.resolve_type(&field_ty);
                            let llvm_field = self.llvm_type(&resolved_ty);
                            let binding_alloca =
                                self.builder.build_alloca(llvm_field, binding_name).unwrap();
                            self.builder.build_store(binding_alloca, field_val).unwrap();
                            self.store_var(binding_name, binding_alloca, resolved_ty);
                        }
                    }
                }
            }
            for statement in &definition.body {
                self.emit_stmt(statement, function)?;
            }
            if !self.current_block_terminated() {
                if matches!(ret_type, Type::Void) {
                    self.builder.build_return(None).unwrap();
                } else {
                    self.builder.build_unreachable().unwrap();
                }
            }
            Ok(())
        })();

        self.pop_scope();
        self.return_types.pop();
        self.type_substitutions.pop();
        self.vars = previous_vars;
        if let Some(block) = previous_block {
            self.builder.position_at_end(block);
        }
        result?;
        Ok((function, params, ret_type))
    }

    pub(super) fn codegen_expr_type(&self, expression: &Expr) -> Option<Type> {
        match expression {
            Expr::IntLit(_) => Some(Type::I32),
            Expr::FloatLit(_) => Some(Type::F64),
            _ => self
                .expr_type_hint(expression)
                .map(|ty| self.resolve_type(&ty)),
        }
    }

    // ── Items ─────────────────────────────────────────────────────────────────

    pub(super) fn emit_item(&mut self, item: &Item) -> Result<(), String> {
        match item {
            Item::InterfaceDecl { .. } => Ok(()),
            Item::TypeAlias { .. } => Ok(()),
            Item::FnDecl {
                name,
                type_params,
                params,
                ret_type,
                body,
            } => {
                if !type_params.is_empty() {
                    return Ok(());
                }
                let fn_val = *self
                    .fns
                    .get(name)
                    .ok_or_else(|| format!("internal: function `{name}` not forward-declared"))?;

                if name == "main" {
                    if let Some(block) = fn_val.get_last_basic_block() {
                        if block.get_terminator().is_some() {
                            return Err("error: `main` was terminated before its body".to_string());
                        }
                        self.builder.position_at_end(block);
                    } else {
                        let entry = self.context.append_basic_block(fn_val, "entry");
                        self.builder.position_at_end(entry);
                    }
                } else {
                    let entry = self.context.append_basic_block(fn_val, "entry");
                    self.builder.position_at_end(entry);
                }

                self.push_scope();
                self.return_types.push(ret_type.clone());

                // Allocate and store each parameter.
                // Default values are resolved at the call site, so the function
                // body always receives a concrete value or a null pointer (for
                // optional params without a default).
                let mut fixed_param_count = 0;
                for (i, param) in params.iter().enumerate() {
                    if param.rest {
                        // Rest parameter is handled separately below.
                        fixed_param_count = i;
                        break;
                    }
                    let storage_type = if param.optional && param.default_value.is_none() {
                        Type::Optional(Box::new(param.ty.clone()))
                    } else {
                        param.ty.clone()
                    };

                    match &param.pattern {
                        ParamPattern::Name(name) => {
                            let llvm_ty = self.llvm_type(&storage_type);
                            let alloca = self.builder.build_alloca(llvm_ty, name).unwrap();
                            let arg_val = fn_val.get_nth_param(fixed_param_count as u32).unwrap();
                            self.builder.build_store(alloca, arg_val).unwrap();
                            self.store_var(name, alloca, storage_type);
                            fixed_param_count += 1;
                        }
                        ParamPattern::Array(names) => {
                            let llvm_ty = self.llvm_type(&storage_type);
                            let alloca = self.builder.build_alloca(llvm_ty, "param_array").unwrap();
                            let arg_val = fn_val.get_nth_param(fixed_param_count as u32).unwrap();
                            self.builder.build_store(alloca, arg_val).unwrap();

                            let array_val = self
                                .builder
                                .build_load(llvm_ty, alloca, "param_array_loaded")
                                .map_err(|e| e.to_string())?
                                .into_struct_value();

                            let data = self
                                .builder
                                .build_extract_value(array_val, 0, "param_data")
                                .unwrap()
                                .into_pointer_value();
                            let length = self
                                .builder
                                .build_extract_value(array_val, 1, "param_len")
                                .unwrap()
                                .into_int_value();

                            let Type::Array(element) = &storage_type else {
                                return Err("error: array destructure param must have array type"
                                    .to_string());
                            };
                            let resolved_element = self.resolve_type(element);
                            let element_llvm = self.llvm_type(&resolved_element);
                            let i64_type = self.context.i64_type();
                            for (j, binding_name) in names.iter().enumerate() {
                                let idx = i64_type.const_int(j as u64, false);
                                self.emit_array_bounds_check(idx, length)?;
                                let slot = unsafe {
                                    self.builder
                                        .build_gep(element_llvm, data, &[idx], binding_name)
                                        .unwrap()
                                };
                                let val = self
                                    .builder
                                    .build_load(element_llvm, slot, binding_name)
                                    .map_err(|e| e.to_string())?;
                                let binding_alloca = self
                                    .builder
                                    .build_alloca(element_llvm, binding_name)
                                    .unwrap();
                                self.builder.build_store(binding_alloca, val).unwrap();
                                self.store_var(
                                    binding_name,
                                    binding_alloca,
                                    resolved_element.clone(),
                                );
                            }
                            fixed_param_count += 1;
                        }
                        ParamPattern::Object(names) => {
                            let llvm_ty = self.llvm_type(&storage_type);
                            let alloca = self.builder.build_alloca(llvm_ty, "param_obj").unwrap();
                            let arg_val = fn_val.get_nth_param(fixed_param_count as u32).unwrap();
                            self.builder.build_store(alloca, arg_val).unwrap();

                            let struct_val = self
                                .builder
                                .build_load(llvm_ty, alloca, "param_obj_loaded")
                                .map_err(|e| e.to_string())?
                                .into_struct_value();

                            let (interface, type_name) = match &storage_type {
                                Type::Named(name) => (
                                    self.interfaces
                                        .get(name.as_str())
                                        .cloned()
                                        .unwrap_or_default(),
                                    name.clone(),
                                ),
                                Type::Object(fields) => (fields.clone(), "{ ... }".to_string()),
                                _ => {
                                    return Err(
                                        "error: object destructure param must have a named or inline object type"
                                            .to_string(),
                                    );
                                }
                            };
                            for binding_name in names {
                                let index = interface
                                    .iter()
                                    .position(|c| c.name == *binding_name)
                                    .ok_or_else(|| {
                                        format!("error: type `{type_name}` has no field `{binding_name}`")
                                    })?;
                                let field_val = self
                                    .builder
                                    .build_extract_value(struct_val, index as u32, binding_name)
                                    .map_err(|e| e.to_string())?;
                                let field_ty = field_storage_type(&interface[index]);
                                let resolved_ty = self.resolve_type(&field_ty);
                                let llvm_field = self.llvm_type(&resolved_ty);
                                let binding_alloca =
                                    self.builder.build_alloca(llvm_field, binding_name).unwrap();
                                self.builder.build_store(binding_alloca, field_val).unwrap();
                                self.store_var(binding_name, binding_alloca, resolved_ty);
                            }
                            fixed_param_count += 1;
                        }
                    }
                }

                // Handle rest param: collect remaining varargs into array
                if let Some(rest_param) = params.last().filter(|p| p.rest) {
                    let ParamPattern::Name(rest_name) = &rest_param.pattern else {
                        return Err("error: rest parameter must be a simple name".to_string());
                    };
                    let Type::Array(element) = &rest_param.ty else {
                        return Err("error: rest parameter must have an array type".to_string());
                    };
                    let rest_count = fn_val.count_params() - fixed_param_count as u32;
                    let i64_type = self.context.i64_type();
                    let element_llvm = self.llvm_type(element);
                    let array_struct = self.llvm_type(&rest_param.ty).into_struct_type();
                    let data_ptr = if rest_count > 0 {
                        let size = element_llvm.size_of().ok_or_else(|| {
                            "error: rest element type has no native size".to_string()
                        })?;
                        let total_size = self
                            .builder
                            .build_int_mul(
                                i64_type.const_int(rest_count as u64, false),
                                size,
                                "rest_size",
                            )
                            .unwrap();
                        let malloc = self.declare_libc_fn(
                            "malloc",
                            &[self.context.i64_type().into()],
                            Some(
                                self.context
                                    .ptr_type(inkwell::AddressSpace::default())
                                    .into(),
                            ),
                        );
                        self.builder
                            .build_call(malloc, &[total_size.into()], "rest_data")
                            .unwrap()
                            .try_as_basic_value()
                            .basic()
                            .unwrap()
                            .into_pointer_value()
                    } else {
                        self.context
                            .ptr_type(inkwell::AddressSpace::default())
                            .const_null()
                    };
                    for j in 0..rest_count {
                        let arg_val = fn_val.get_nth_param(fixed_param_count as u32 + j).unwrap();
                        let slot = unsafe {
                            self.builder
                                .build_gep(
                                    element_llvm,
                                    data_ptr,
                                    &[i64_type.const_int(j as u64, false)],
                                    "rest_elem",
                                )
                                .unwrap()
                        };
                        self.builder.build_store(slot, arg_val).unwrap();
                    }
                    let rest_alloca = self.builder.build_alloca(array_struct, rest_name).unwrap();
                    let rest_undef = array_struct.get_undef();
                    let with_data = self
                        .builder
                        .build_insert_value(rest_undef, data_ptr, 0, "rest_data")
                        .unwrap()
                        .into_struct_value();
                    let with_len = self
                        .builder
                        .build_insert_value(
                            with_data,
                            i64_type.const_int(rest_count as u64, false),
                            1,
                            "rest_len",
                        )
                        .unwrap()
                        .into_struct_value();
                    let with_cap = self
                        .builder
                        .build_insert_value(
                            with_len,
                            i64_type.const_int(rest_count as u64, false),
                            2,
                            "rest_cap",
                        )
                        .unwrap()
                        .into_struct_value();
                    self.builder.build_store(rest_alloca, with_cap).unwrap();
                    self.store_var(rest_name, rest_alloca, rest_param.ty.clone());
                }

                for stmt in body {
                    self.emit_stmt(stmt, fn_val)?;
                }

                // LLVM requires every basic block to have a terminator. An
                // `if/else` whose branches both return still leaves an
                // unreachable merge block behind.
                if !self.current_block_terminated() {
                    if name == "main" && matches!(ret_type, Type::Void) {
                        self.builder
                            .build_return(Some(&self.context.i32_type().const_zero()))
                            .unwrap();
                    } else if matches!(ret_type, Type::Void) {
                        self.builder.build_return(None).unwrap();
                    } else {
                        self.builder.build_unreachable().unwrap();
                    }
                }

                self.pop_scope();
                self.return_types.pop();
                Ok(())
            }

            Item::Stmt(stmt @ Stmt::VarDecl { .. }) => self.ensure_main_and_emit_global_var(stmt),
            Item::Stmt(stmt) => {
                // Top-level statements are emitted inside a synthetic `main` if
                // one doesn't already exist.
                self.ensure_main_and_emit(stmt)
            }
        }
    }

    pub(super) fn ensure_main_and_emit(&mut self, stmt: &Stmt) -> Result<(), String> {
        let main_fn = self.ensure_main_block()?;
        self.emit_stmt(stmt, main_fn)?;
        Ok(())
    }

    pub(super) fn ensure_main_block(&mut self) -> Result<FunctionValue<'ctx>, String> {
        let main_fn = if let Some(f) = self.module.get_function("main") {
            let current_function = self
                .builder
                .get_insert_block()
                .and_then(|block| block.get_parent());
            if current_function != Some(f) {
                let block = f
                    .get_last_basic_block()
                    .unwrap_or_else(|| self.context.append_basic_block(f, "entry"));
                if block.get_terminator().is_some() {
                    return Err(
                        "error: top-level statements cannot appear after an explicit `main`"
                            .to_string(),
                    );
                }
                self.builder.position_at_end(block);
            }
            f
        } else {
            let main_type = self.context.i32_type().fn_type(&[], false);
            let f = self.module.add_function("main", main_type, None);
            let entry = self.context.append_basic_block(f, "entry");
            self.builder.position_at_end(entry);
            f
        };
        Ok(main_fn)
    }

    pub(super) fn ensure_main_and_emit_global_var(&mut self, stmt: &Stmt) -> Result<(), String> {
        let Stmt::VarDecl {
            name, ty, value, ..
        } = stmt
        else {
            unreachable!()
        };
        self.ensure_main_block()?;
        let global = self
            .module
            .get_global(name)
            .ok_or_else(|| format!("internal: global `{name}` was not forward-declared"))?;
        let value = self.emit_expr_as(value, ty)?;
        self.builder
            .build_store(global.as_pointer_value(), value)
            .unwrap();
        Ok(())
    }

    pub(super) fn finish_main(&self) {
        let Some(main) = self.module.get_function("main") else {
            return;
        };
        let Some(last_block) = main.get_last_basic_block() else {
            return;
        };
        if last_block.get_terminator().is_none() {
            self.builder.position_at_end(last_block);
            self.builder
                .build_return(Some(&self.context.i32_type().const_zero()))
                .unwrap();
        }
    }
}

fn merged_union_fields(variants: &[Type]) -> Vec<Field> {
    let mut fields = Vec::new();
    for variant in variants {
        let Type::Object(variant_fields) = variant else {
            continue;
        };
        for field in variant_fields {
            if !fields
                .iter()
                .any(|candidate: &Field| candidate.name == field.name)
            {
                fields.push(field.clone());
            }
        }
    }
    fields
}
