use inkwell::builder::Builder;
use inkwell::context::Context;
use inkwell::intrinsics::Intrinsic;
use inkwell::module::Module;
use inkwell::targets::TargetMachine;
use inkwell::types::{BasicMetadataTypeEnum, BasicType, BasicTypeEnum, FunctionType, IntType};
use inkwell::values::{
    BasicMetadataValueEnum, BasicValueEnum, FunctionValue, IntValue, PointerValue,
};
use inkwell::IntPredicate;
use rsts_core::ast::*;
/// Code generation: AST → LLVM IR
///
/// This module walks the typed, borrow-checked AST and emits LLVM IR using
/// the `inkwell` safe wrapper around the LLVM C API.
///
/// v1 scope:
///   - i32, i64, f32, f64, bool, string (as i8* via puts/printf)
///   - const / let declarations
///   - arithmetic and comparison operators
///   - console.log / console.error (mapped to puts)
///   - fs.readFileSync / fs.writeFileSync (mapped to libc file operations)
///   - http.serve (mapped to POSIX sockets)
///   - function declarations and calls
///   - if / else
///   - return
///   - null as typed zero/null pointer
///
/// Ownership and borrowing are enforced entirely at the borrow-checker phase;
/// the codegen phase treats borrows as transparent pointers.
use std::collections::{HashMap, HashSet};

fn closure_captures(params: &[Param], body: &[Stmt]) -> HashSet<String> {
    fn expression(expr: &Expr, names: &mut HashSet<String>) {
        match expr {
            Expr::Ident(name) | Expr::Borrow { name, .. } => {
                names.insert(name.clone());
            }
            Expr::FnCall { callee, args, .. } => {
                names.insert(callee.clone());
                for arg in args {
                    expression(arg, names);
                }
            }
            Expr::ObjectLit(fields) => {
                for (_, value) in fields {
                    expression(value, names);
                }
            }
            Expr::ArrayLit(values) => {
                for value in values {
                    expression(value, names);
                }
            }
            Expr::FieldAccess { object, .. } => expression(object, names),
            Expr::IndexAccess { object, index } => {
                expression(object, names);
                expression(index, names);
            }
            Expr::BinOp { left, right, .. } => {
                expression(left, names);
                expression(right, names);
            }
            Expr::Not(value) | Expr::Unwrap(value) => expression(value, names),
            Expr::TemplateLit(parts) => {
                for part in parts {
                    if let TemplatePart::Expr(value) = part {
                        expression(value, names);
                    }
                }
            }
            Expr::MethodCall { object, args, .. }
            | Expr::OptionalMethodCall { object, args, .. } => {
                expression(object, names);
                for arg in args {
                    expression(arg, names);
                }
            }
            Expr::ArrowFn { .. } => {}
            Expr::If {
                cond,
                then_block,
                else_block,
            } => {
                expression(cond, names);
                statements(then_block, names);
                if let Some(block) = else_block {
                    statements(block, names);
                }
            }
            Expr::StrLit(_)
            | Expr::IntLit(_)
            | Expr::FloatLit(_)
            | Expr::BoolLit(_)
            | Expr::Null => {}
        }
    }
    fn statements(body: &[Stmt], names: &mut HashSet<String>) {
        for statement in body {
            match statement {
                Stmt::VarDecl { value, .. }
                | Stmt::Assign { value, .. }
                | Stmt::Return(Some(value))
                | Stmt::Expr(value) => expression(value, names),
                Stmt::IndexAssign { name, index, value } => {
                    names.insert(name.clone());
                    expression(index, names);
                    expression(value, names);
                }
                Stmt::While { cond, body } => {
                    expression(cond, names);
                    statements(body, names);
                }
                Stmt::For {
                    init,
                    cond,
                    update,
                    body,
                } => {
                    statements(std::slice::from_ref(init), names);
                    expression(cond, names);
                    statements(std::slice::from_ref(update), names);
                    statements(body, names);
                }
                Stmt::Return(None) => {}
            }
        }
    }
    let mut names = HashSet::new();
    statements(body, &mut names);
    for parameter in params {
        names.remove(&parameter.name);
    }
    for statement in body {
        if let Stmt::VarDecl { name, .. } = statement {
            names.remove(name);
        }
    }
    names
}
use std::path::Path;

pub struct Codegen<'ctx> {
    context: &'ctx Context,
    module: Module<'ctx>,
    builder: Builder<'ctx>,
    /// Variable name → stack slot (alloca)
    vars: Vec<HashMap<String, (PointerValue<'ctx>, Type)>>,
    /// Declared functions
    fns: HashMap<String, FunctionValue<'ctx>>,
    fn_signatures: HashMap<String, (Vec<Type>, Type)>,
    generic_fns: HashMap<String, GenericFunctionDefinition>,
    generic_specializations: HashMap<String, FunctionValue<'ctx>>,
    type_substitutions: Vec<HashMap<String, Type>>,
    return_types: Vec<Type>,
    interfaces: HashMap<String, Vec<Field>>,
    /// Monotonic suffix for anonymous function symbols.
    arrow_fn_count: usize,
}

#[derive(Clone)]
struct GenericFunctionDefinition {
    type_params: Vec<rsts_core::ast::TypeParam>,
    params: Vec<Param>,
    ret_type: Type,
    body: Vec<Stmt>,
}

impl<'ctx> Codegen<'ctx> {
    pub fn new(context: &'ctx Context, module_name: &str) -> Self {
        let module = context.create_module(module_name);
        module.set_triple(&TargetMachine::get_default_triple());

        let interfaces = HashMap::from([
            (
                "HttpRequest".to_string(),
                vec![
                    Field {
                        name: "method".to_string(),
                        ty: Type::Str,
                    },
                    Field {
                        name: "path".to_string(),
                        ty: Type::Str,
                    },
                    Field {
                        name: "body".to_string(),
                        ty: Type::Str,
                    },
                ],
            ),
            (
                "HttpResponse".to_string(),
                vec![
                    Field {
                        name: "status".to_string(),
                        ty: Type::I32,
                    },
                    Field {
                        name: "body".to_string(),
                        ty: Type::Str,
                    },
                ],
            ),
            (
                "CorsOptions".to_string(),
                vec![
                    Field {
                        name: "origin".to_string(),
                        ty: Type::Array(Box::new(Type::Str)),
                    },
                    Field {
                        name: "methods".to_string(),
                        ty: Type::Array(Box::new(Type::Str)),
                    },
                    Field {
                        name: "allowedHeaders".to_string(),
                        ty: Type::Array(Box::new(Type::Str)),
                    },
                    Field {
                        name: "exposedHeaders".to_string(),
                        ty: Type::Array(Box::new(Type::Str)),
                    },
                    Field {
                        name: "credentials".to_string(),
                        ty: Type::Bool,
                    },
                    Field {
                        name: "maxAge".to_string(),
                        ty: Type::I32,
                    },
                ],
            ),
        ]);
        Self {
            context,
            module,
            builder: context.create_builder(),
            vars: vec![HashMap::new()],
            fns: HashMap::new(),
            fn_signatures: HashMap::new(),
            generic_fns: HashMap::new(),
            generic_specializations: HashMap::new(),
            type_substitutions: Vec::new(),
            return_types: Vec::new(),
            interfaces,
            arrow_fn_count: 0,
        }
    }

    // ── Scope helpers ─────────────────────────────────────────────────────────

    fn push_scope(&mut self) {
        self.vars.push(HashMap::new());
    }
    fn pop_scope(&mut self) {
        self.vars.pop();
    }

    fn store_var(&mut self, name: &str, ptr: PointerValue<'ctx>, ty: Type) {
        if let Some(scope) = self.vars.last_mut() {
            scope.insert(name.to_string(), (ptr, ty));
        }
    }

    fn load_var(&self, name: &str) -> Option<(PointerValue<'ctx>, Type)> {
        for scope in self.vars.iter().rev() {
            if let Some(v) = scope.get(name) {
                return Some(v.clone());
            }
        }
        None
    }

    // ── LLVM type helpers ─────────────────────────────────────────────────────

    fn llvm_type(&self, ty: &Type) -> BasicTypeEnum<'ctx> {
        let resolved = self.resolve_type(ty);
        if &resolved != ty {
            return self.llvm_type(&resolved);
        }
        match ty {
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
                            .map(|field| self.llvm_type(&field.ty))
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
            Type::Void => unreachable!("void has no value representation"),
        }
    }

    fn resolve_type(&self, ty: &Type) -> Type {
        match self.type_substitutions.last() {
            Some(substitutions) => substitute_type(ty, substitutions),
            None => ty.clone(),
        }
    }

    fn llvm_fn_type(&self, params: &[Type], ret_type: &Type) -> FunctionType<'ctx> {
        let param_types: Vec<_> = params.iter().map(|ty| self.llvm_type(ty).into()).collect();

        match ret_type {
            Type::Void => self.context.void_type().fn_type(&param_types, false),
            ty => self.llvm_type(ty).fn_type(&param_types, false),
        }
    }

    fn llvm_closure_fn_type(&self, params: &[Type], ret_type: &Type) -> FunctionType<'ctx> {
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

    fn declare_puts(&self) -> FunctionValue<'ctx> {
        if let Some(f) = self.module.get_function("puts") {
            return f;
        }
        let i8_ptr = self.context.ptr_type(inkwell::AddressSpace::default());
        let puts_ty = self.context.i32_type().fn_type(&[i8_ptr.into()], false);
        self.module.add_function("puts", puts_ty, None)
    }

    fn declare_printf(&self) -> FunctionValue<'ctx> {
        if let Some(f) = self.module.get_function("printf") {
            return f;
        }
        let i8_ptr = self.context.ptr_type(inkwell::AddressSpace::default());
        let printf_ty = self.context.i32_type().fn_type(&[i8_ptr.into()], true);
        self.module.add_function("printf", printf_ty, None)
    }

    fn declare_dprintf(&self) -> FunctionValue<'ctx> {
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

    fn declare_snprintf(&self) -> FunctionValue<'ctx> {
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

    fn declare_libc_fn(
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

    fn forward_declare_fn(&mut self, name: &str, params: &[Param], ret_type: &Type) {
        let params: Vec<_> = params.iter().map(|param| param.ty.clone()).collect();

        let fn_type = if name == "main" && matches!(ret_type, Type::Void) {
            let param_types: Vec<_> = params.iter().map(|ty| self.llvm_type(ty).into()).collect();
            self.context.i32_type().fn_type(&param_types, false)
        } else {
            self.llvm_fn_type(&params, ret_type)
        };

        let fn_val = self.module.add_function(name, fn_type, None);
        self.fns.insert(name.to_string(), fn_val);
        self.fn_signatures
            .insert(name.to_string(), (params, ret_type.clone()));
    }

    fn specialize_generic_function(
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
                let alloca = self
                    .builder
                    .build_alloca(self.llvm_type(concrete_type), &parameter.name)
                    .unwrap();
                let value = function.get_nth_param(index as u32).unwrap();
                self.builder.build_store(alloca, value).unwrap();
                self.store_var(&parameter.name, alloca, concrete_type.clone());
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

    fn codegen_expr_type(&self, expression: &Expr) -> Option<Type> {
        match expression {
            Expr::IntLit(_) => Some(Type::I32),
            Expr::FloatLit(_) => Some(Type::F64),
            _ => self
                .expr_type_hint(expression)
                .map(|ty| self.resolve_type(&ty)),
        }
    }

    // ── Items ─────────────────────────────────────────────────────────────────

    fn emit_item(&mut self, item: &Item) -> Result<(), String> {
        match item {
            Item::InterfaceDecl { .. } => Ok(()),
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

                // Allocate and store each parameter
                for (i, param) in params.iter().enumerate() {
                    let llvm_ty = self.llvm_type(&param.ty);
                    let alloca = self.builder.build_alloca(llvm_ty, &param.name).unwrap();
                    let arg_val = fn_val.get_nth_param(i as u32).unwrap();
                    self.builder.build_store(alloca, arg_val).unwrap();
                    self.store_var(&param.name, alloca, param.ty.clone());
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

    fn ensure_main_and_emit(&mut self, stmt: &Stmt) -> Result<(), String> {
        let main_fn = self.ensure_main_block()?;
        self.emit_stmt(stmt, main_fn)?;
        Ok(())
    }

    fn ensure_main_block(&mut self) -> Result<FunctionValue<'ctx>, String> {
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

    fn ensure_main_and_emit_global_var(&mut self, stmt: &Stmt) -> Result<(), String> {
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

    fn finish_main(&self) {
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

    // ── Statements ────────────────────────────────────────────────────────────

    fn emit_stmt(&mut self, stmt: &Stmt, fn_val: FunctionValue<'ctx>) -> Result<(), String> {
        match stmt {
            Stmt::VarDecl {
                name, ty, value, ..
            } => {
                let ty = self.resolve_type(ty);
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

            Stmt::While { cond, body } => self.emit_while(cond, body, fn_val),

            Stmt::For {
                init,
                cond,
                update,
                body,
            } => self.emit_for(init, cond, update, body, fn_val),

            Stmt::Expr(expr) => {
                self.emit_expr_for_side_effects(expr, fn_val)?;
                Ok(())
            }
        }
    }

    fn emit_logical_assignment(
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

    fn current_block_terminated(&self) -> bool {
        self.builder
            .get_insert_block()
            .and_then(|block| block.get_terminator())
            .is_some()
    }

    fn emit_while(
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
        for stmt in body {
            if self.current_block_terminated() {
                break;
            }
            self.emit_stmt(stmt, fn_val)?;
        }
        self.pop_scope();
        if !self.current_block_terminated() {
            self.builder.build_unconditional_branch(cond_bb).unwrap();
        }

        self.builder.position_at_end(end_bb);
        Ok(())
    }

    fn emit_for(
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
        for stmt in body {
            if self.current_block_terminated() {
                break;
            }
            self.emit_stmt(stmt, fn_val)?;
        }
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

    // ── Expressions ──────────────────────────────────────────────────────────

    fn emit_expr(&mut self, expr: &Expr) -> Result<BasicValueEnum<'ctx>, String> {
        match expr {
            Expr::IntLit(n) => Ok(self.context.i32_type().const_int(*n as u64, true).into()),
            Expr::FloatLit(f) => Ok(self.context.f64_type().const_float(*f).into()),
            Expr::BoolLit(b) => Ok(self.context.bool_type().const_int(*b as u64, false).into()),
            Expr::Null => {
                // Null as a null i8 pointer
                let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
                Ok(ptr_ty.const_null().into())
            }
            Expr::ObjectLit(_) => {
                Err("error: object literal requires an expected interface type".to_string())
            }
            Expr::ArrayLit(values) => {
                let element = self.infer_array_literal_type(values).ok_or_else(|| {
                    "error: empty array requires an explicit element type".to_string()
                })?;
                self.emit_array_literal(values, &element)
            }
            Expr::FieldAccess { object, field } => {
                let object_type = self.expr_type_hint(object).ok_or_else(|| {
                    format!("error: cannot infer object type for field `{field}`")
                })?;
                if let Type::Array(_) = transparent_codegen_type(&object_type) {
                    if matches!(field.as_str(), "length" | "capacity") {
                        let array = self.emit_expr(object)?.into_struct_value();
                        return self
                            .builder
                            .build_extract_value(
                                array,
                                if field == "length" { 1 } else { 2 },
                                if field == "length" {
                                    "array_length"
                                } else {
                                    "array_capacity"
                                },
                            )
                            .map_err(|error| error.to_string());
                    }
                }
                let Type::Named(name) = transparent_codegen_type(&object_type) else {
                    return Err(format!("error: field access requires an interface value"));
                };
                let index = self
                    .interfaces
                    .get(name)
                    .and_then(|fields| fields.iter().position(|candidate| candidate.name == *field))
                    .ok_or_else(|| format!("error: interface `{name}` has no field `{field}`"))?;
                let value = self.emit_expr(object)?.into_struct_value();
                self.builder
                    .build_extract_value(value, index as u32, field)
                    .map_err(|error| error.to_string())
            }
            Expr::IndexAccess { object, index } => self.emit_array_index(object, index),

            Expr::StrLit(s) => {
                let global = self.builder.build_global_string_ptr(s, "str").unwrap();
                Ok(global.as_pointer_value().into())
            }

            Expr::TemplateLit(parts) => self.emit_template_literal(parts),

            Expr::Ident(name) => {
                let (ptr, ty) = self
                    .load_var(name)
                    .ok_or_else(|| format!("internal: `{name}` not in codegen scope"))?;
                let llvm_ty = self.llvm_type(&ty);
                let val = self.builder.build_load(llvm_ty, ptr, name).unwrap();
                Ok(val)
            }

            Expr::BinOp { op, left, right } => self.emit_binop(op, left, right),

            Expr::Not(inner) => {
                let val = self.emit_expr(inner)?;
                let bool_val = val.into_int_value();
                let result = self.builder.build_not(bool_val, "not").unwrap();
                Ok(result.into())
            }

            Expr::Borrow { name, .. } => {
                // A borrow compiles to a pointer load — same as an Ident load
                // The distinction matters only to the borrow checker.
                let (ptr, ty) = self
                    .load_var(name)
                    .ok_or_else(|| format!("internal: `{name}` not in codegen scope"))?;
                let llvm_ty = self.llvm_type(&ty);
                let val = self.builder.build_load(llvm_ty, ptr, name).unwrap();
                Ok(val)
            }

            Expr::Unwrap(inner) => self.emit_expr(inner),

            Expr::FnCall {
                callee,
                type_args,
                args,
            } => {
                match callee.as_str() {
                    "__rsts_fs_readFileSync" => return self.emit_read_file_sync(args),
                    "__rsts_fs_writeFileSync" => return self.emit_write_file_sync(args),
                    "__rsts_http_serve" => return self.emit_http_serve(args),
                    "__rsts_http_createRouter" => return self.emit_http_router_new(args),
                    _ => {}
                }
                let generic_call = if self.generic_fns.contains_key(callee) {
                    Some(self.specialize_generic_function(callee, type_args, args)?)
                } else {
                    None
                };
                let expected_params = generic_call
                    .as_ref()
                    .map(|(_, params, _)| params.clone())
                    .or_else(|| {
                        self.fn_signatures
                            .get(callee)
                            .map(|(params, _)| params.clone())
                            .or_else(|| {
                                self.load_var(callee).and_then(|(_, ty)| match ty {
                                    Type::Function { params, .. } => Some(params),
                                    _ => None,
                                })
                            })
                    });
                let mut compiled_args = Vec::with_capacity(args.len());
                for (index, arg) in args.iter().enumerate() {
                    let value = if let Some(expected) = expected_params
                        .as_ref()
                        .and_then(|params| params.get(index))
                    {
                        self.emit_expr_as(arg, expected)?
                    } else {
                        self.emit_expr(arg)?
                    };
                    compiled_args.push(value.into());
                }

                let call = if let Some((fn_val, _, _)) = generic_call {
                    self.builder
                        .build_call(fn_val, &compiled_args, "generic_call")
                        .unwrap()
                } else if let Some(fn_val) = self.fns.get(callee).copied() {
                    self.builder
                        .build_call(fn_val, &compiled_args, "call")
                        .unwrap()
                } else {
                    let (slot, ty) = self
                        .load_var(callee)
                        .ok_or_else(|| format!("error: call to unknown function `{callee}`"))?;
                    let Type::Function {
                        ref params,
                        ref ret,
                    } = ty
                    else {
                        return Err(format!("error: `{callee}` is not callable"));
                    };
                    if params.len() != args.len() {
                        return Err(format!(
                            "error: `{callee}` expects {} argument(s), found {}",
                            params.len(),
                            args.len()
                        ));
                    }
                    let closure = self
                        .builder
                        .build_load(self.llvm_type(&ty), slot, callee)
                        .unwrap()
                        .into_struct_value();
                    let pointer = self
                        .builder
                        .build_extract_value(closure, 0, "closure_function")
                        .unwrap()
                        .into_pointer_value();
                    let environment = self
                        .builder
                        .build_extract_value(closure, 1, "closure_environment")
                        .unwrap();
                    let mut closure_args = vec![environment.into()];
                    closure_args.extend(compiled_args);
                    self.builder
                        .build_indirect_call(
                            self.llvm_closure_fn_type(params, ret),
                            pointer,
                            &closure_args,
                            "call",
                        )
                        .unwrap()
                };

                Ok(call
                    .try_as_basic_value()
                    .basic()
                    .unwrap_or_else(|| self.context.i32_type().const_int(0, false).into()))
            }

            Expr::MethodCall {
                object,
                method,
                args,
            }
            | Expr::OptionalMethodCall {
                object,
                method,
                args,
            } => self.emit_method_call(object, method, args),

            Expr::If {
                cond,
                then_block,
                else_block,
            } => self.emit_if_expr(cond, then_block, else_block.as_deref()),

            Expr::ArrowFn {
                params,
                ret_type,
                body,
                ..
            } => self.emit_arrow_fn(params, ret_type, body),
        }
    }

    fn emit_expr_as(
        &mut self,
        expr: &Expr,
        expected: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let resolved_expected = self.resolve_type(expected);
        if &resolved_expected != expected {
            return self.emit_expr_as(expr, &resolved_expected);
        }
        match (expr, expected) {
            (Expr::ObjectLit(values), Type::Named(name)) => self.emit_object_literal(name, values),
            (Expr::ArrayLit(values), Type::Array(element)) => {
                self.emit_array_literal(values, element)
            }
            (Expr::IntLit(value), Type::I32) => Ok(self
                .context
                .i32_type()
                .const_int(*value as u64, true)
                .into()),
            (Expr::IntLit(value), Type::I64) => Ok(self
                .context
                .i64_type()
                .const_int(*value as u64, true)
                .into()),
            (Expr::FloatLit(value), Type::F32) => {
                Ok(self.context.f32_type().const_float(*value).into())
            }
            (Expr::FloatLit(value), Type::F64) => {
                Ok(self.context.f64_type().const_float(*value).into())
            }
            (_, Type::Ref(inner) | Type::MutRef(inner)) => self.emit_expr_as(expr, inner),
            (_, Type::Optional(inner)) if !matches!(expr, Expr::Null) => {
                self.emit_expr_as(expr, inner)
            }
            _ => {
                let value = self.emit_expr(expr)?;
                self.coerce_value(value, expected)
            }
        }
    }

    fn emit_object_literal(
        &mut self,
        name: &str,
        values: &[(String, Expr)],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let fields = self
            .interfaces
            .get(name)
            .cloned()
            .ok_or_else(|| format!("error: unknown interface `{name}`"))?;
        let struct_type = self
            .llvm_type(&Type::Named(name.to_string()))
            .into_struct_type();
        let mut result = struct_type.get_undef();
        for (index, field) in fields.iter().enumerate() {
            let (_, expression) = values
                .iter()
                .find(|(candidate, _)| candidate == &field.name)
                .ok_or_else(|| format!("error: missing field `{}` for `{name}`", field.name))?;
            let value = self.emit_expr_as(expression, &field.ty)?;
            result = self
                .builder
                .build_insert_value(result, value, index as u32, &field.name)
                .map_err(|error| error.to_string())?
                .into_struct_value();
        }
        Ok(result.into())
    }

    fn infer_array_literal_type(&self, values: &[Expr]) -> Option<Type> {
        let first = values.first()?;
        let inferred = match first {
            Expr::IntLit(_) => Type::I32,
            Expr::FloatLit(_) => Type::F64,
            _ => self.expr_type_hint(first)?,
        };
        values
            .iter()
            .all(|value| {
                matches!(value, Expr::IntLit(_)) && matches!(inferred, Type::I32)
                    || matches!(value, Expr::FloatLit(_)) && matches!(inferred, Type::F64)
                    || self.expr_type_hint(value).as_ref() == Some(&inferred)
            })
            .then_some(inferred)
    }

    fn emit_array_literal(
        &mut self,
        values: &[Expr],
        element: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let element_type = self.llvm_type(element);
        let i64_type = self.context.i64_type();
        let pointer_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let length = i64_type.const_int(values.len() as u64, false);
        let element_size = element_type
            .size_of()
            .ok_or_else(|| format!("error: array element type `{element}` has no native size"))?;
        let allocation_size = self
            .builder
            .build_int_mul(element_size, length, "array_allocation_size")
            .unwrap();
        let malloc = self.declare_libc_fn("malloc", &[i64_type.into()], Some(pointer_type.into()));
        let data = self
            .builder
            .build_call(malloc, &[allocation_size.into()], "array_data")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        for (index, value) in values.iter().enumerate() {
            let slot = unsafe {
                self.builder
                    .build_gep(
                        element_type,
                        data,
                        &[i64_type.const_int(index as u64, false)],
                        "array_element",
                    )
                    .unwrap()
            };
            let value = self.emit_expr_as(value, element)?;
            self.builder.build_store(slot, value).unwrap();
        }
        let array_type = self.llvm_type(&Type::Array(Box::new(element.clone())));
        let mut array = array_type.into_struct_type().get_undef();
        array = self
            .builder
            .build_insert_value(array, data, 0, "array_data_field")
            .unwrap()
            .into_struct_value();
        array = self
            .builder
            .build_insert_value(array, length, 1, "array_length_field")
            .unwrap()
            .into_struct_value();
        array = self
            .builder
            .build_insert_value(array, length, 2, "array_capacity_field")
            .unwrap()
            .into_struct_value();
        Ok(array.into())
    }

    fn emit_array_index(
        &mut self,
        object: &Expr,
        index: &Expr,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let array_type = self
            .expr_type_hint(object)
            .ok_or_else(|| "error: cannot infer indexed array type".to_string())?;
        let Type::Array(element) = transparent_codegen_type(&array_type) else {
            return Err(format!("error: cannot index into type `{array_type}`"));
        };
        let element = element.as_ref();
        let array = self.emit_expr(object)?.into_struct_value();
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
        let slot = unsafe {
            self.builder
                .build_gep(self.llvm_type(element), data, &[index], "array_index")
                .unwrap()
        };
        self.builder
            .build_load(self.llvm_type(element), slot, "array_value")
            .map_err(|error| error.to_string())
    }

    fn emit_array_bounds_check(
        &self,
        index: IntValue<'ctx>,
        length: IntValue<'ctx>,
    ) -> Result<(), String> {
        let function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: array access outside function")?;
        let error = self
            .context
            .append_basic_block(function, "array.bounds.error");
        let valid = self
            .context
            .append_basic_block(function, "array.bounds.valid");
        let i64_type = self.context.i64_type();
        let negative = self
            .builder
            .build_int_compare(
                IntPredicate::SLT,
                index,
                i64_type.const_zero(),
                "index_negative",
            )
            .unwrap();
        let too_large = self
            .builder
            .build_int_compare(IntPredicate::SGE, index, length, "index_too_large")
            .unwrap();
        let invalid = self
            .builder
            .build_or(negative, too_large, "index_invalid")
            .unwrap();
        self.builder
            .build_conditional_branch(invalid, error, valid)
            .unwrap();

        self.builder.position_at_end(error);
        let message = self
            .builder
            .build_global_string_ptr(
                "error: array index out of bounds: index %lld, length %lld\n",
                "array_bounds_message",
            )
            .unwrap();
        let dprintf = self.declare_dprintf();
        self.builder
            .build_call(
                dprintf,
                &[
                    self.context.i32_type().const_int(2, false).into(),
                    message.as_pointer_value().into(),
                    index.into(),
                    length.into(),
                ],
                "",
            )
            .unwrap();
        self.emit_exit_failure();
        self.builder.position_at_end(valid);
        Ok(())
    }

    fn coerce_value(
        &self,
        value: BasicValueEnum<'ctx>,
        expected: &Type,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        match expected {
            Type::I32 | Type::I64 if value.is_int_value() => {
                let value = value.into_int_value();
                let target = match expected {
                    Type::I32 => self.context.i32_type(),
                    Type::I64 => self.context.i64_type(),
                    _ => unreachable!(),
                };
                let source_bits = value.get_type().get_bit_width();
                let target_bits = target.get_bit_width();
                if source_bits < target_bits {
                    Ok(self
                        .builder
                        .build_int_s_extend(value, target, "int_extend")
                        .unwrap()
                        .into())
                } else if source_bits > target_bits {
                    Ok(self
                        .builder
                        .build_int_truncate(value, target, "int_truncate")
                        .unwrap()
                        .into())
                } else {
                    Ok(value.into())
                }
            }
            Type::F32 | Type::F64 if value.is_float_value() => {
                let value = value.into_float_value();
                let target = match expected {
                    Type::F32 => self.context.f32_type(),
                    Type::F64 => self.context.f64_type(),
                    _ => unreachable!(),
                };
                if value.get_type() == target {
                    Ok(value.into())
                } else if target == self.context.f64_type() {
                    Ok(self
                        .builder
                        .build_float_ext(value, target, "float_extend")
                        .unwrap()
                        .into())
                } else {
                    Ok(self
                        .builder
                        .build_float_trunc(value, target, "float_truncate")
                        .unwrap()
                        .into())
                }
            }
            Type::Optional(inner) | Type::Ref(inner) | Type::MutRef(inner) => {
                self.coerce_value(value, inner)
            }
            _ => Ok(value),
        }
    }

    fn emit_template_literal(
        &mut self,
        parts: &[TemplatePart],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let mut format = String::new();
        let mut values = Vec::new();

        for part in parts {
            match part {
                TemplatePart::Text(text) => format.push_str(&text.replace('%', "%%")),
                TemplatePart::Expr(expr) => {
                    let mut value = self.emit_expr(expr)?;
                    if value.is_pointer_value() {
                        format.push_str("%s");
                    } else if value.is_float_value() {
                        format.push_str("%f");
                        let float = value.into_float_value();
                        if float.get_type() == self.context.f32_type() {
                            value = self
                                .builder
                                .build_float_ext(float, self.context.f64_type(), "template_float")
                                .unwrap()
                                .into();
                        }
                    } else if value.is_int_value() {
                        let integer = value.into_int_value();
                        let bits = integer.get_type().get_bit_width();
                        if bits == 64 {
                            format.push_str("%lld");
                        } else {
                            format.push_str("%d");
                            if bits < 32 {
                                value = self
                                    .builder
                                    .build_int_z_extend(
                                        integer,
                                        self.context.i32_type(),
                                        "template_int",
                                    )
                                    .unwrap()
                                    .into();
                            }
                        }
                    } else {
                        return Err(
                            "error: unsupported value in template interpolation".to_string()
                        );
                    }
                    values.push(value);
                }
            }
        }

        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let i64_type = self.context.i64_type();
        let snprintf = self.declare_snprintf();
        let format_ptr = self
            .builder
            .build_global_string_ptr(&format, "template_format")
            .unwrap();

        let mut size_args: Vec<BasicMetadataValueEnum<'ctx>> = vec![
            ptr_type.const_null().into(),
            i64_type.const_zero().into(),
            format_ptr.as_pointer_value().into(),
        ];
        size_args.extend(values.iter().copied().map(BasicMetadataValueEnum::from));
        let length = self
            .builder
            .build_call(snprintf, &size_args, "template_length")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();
        let allocation_size = self
            .builder
            .build_int_z_extend(length, i64_type, "template_size")
            .unwrap();
        let allocation_size = self
            .builder
            .build_int_add(
                allocation_size,
                i64_type.const_int(1, false),
                "template_size_nul",
            )
            .unwrap();
        let calloc = self.declare_libc_fn(
            "calloc",
            &[i64_type.into(), i64_type.into()],
            Some(ptr_type.into()),
        );
        let buffer = self
            .builder
            .build_call(
                calloc,
                &[allocation_size.into(), i64_type.const_int(1, false).into()],
                "template",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();

        let mut write_args: Vec<BasicMetadataValueEnum<'ctx>> = vec![
            buffer.into(),
            allocation_size.into(),
            format_ptr.as_pointer_value().into(),
        ];
        write_args.extend(values.iter().copied().map(BasicMetadataValueEnum::from));
        self.builder.build_call(snprintf, &write_args, "").unwrap();
        Ok(buffer.into())
    }

    fn emit_arrow_fn(
        &mut self,
        params: &[Param],
        ret_type: &Type,
        body: &[Stmt],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let symbol = format!("__rsts_arrow_{}", self.arrow_fn_count);
        self.arrow_fn_count += 1;

        let param_types: Vec<_> = params.iter().map(|param| param.ty.clone()).collect();
        let capture_names = closure_captures(params, body);
        let captures = capture_names
            .into_iter()
            .filter_map(|name| self.load_var(&name).map(|(slot, ty)| (name, slot, ty)))
            .collect::<Vec<_>>();
        let environment_type = self.context.struct_type(
            &captures
                .iter()
                .map(|(_, _, ty)| self.llvm_type(ty))
                .collect::<Vec<_>>(),
            false,
        );
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let environment = if captures.is_empty() {
            pointer.const_null()
        } else {
            let size = environment_type.size_of().unwrap();
            let malloc = self.declare_libc_fn(
                "malloc",
                &[self.context.i64_type().into()],
                Some(pointer.into()),
            );
            let environment = self
                .builder
                .build_call(malloc, &[size.into()], "closure_environment")
                .unwrap()
                .try_as_basic_value()
                .basic()
                .unwrap()
                .into_pointer_value();
            for (index, (_, slot, ty)) in captures.iter().enumerate() {
                let field = self
                    .builder
                    .build_struct_gep(environment_type, environment, index as u32, "capture")
                    .unwrap();
                let value = self
                    .builder
                    .build_load(self.llvm_type(ty), *slot, "capture_value")
                    .unwrap();
                self.builder.build_store(field, value).unwrap();
            }
            environment
        };
        let fn_type = self.llvm_closure_fn_type(&param_types, ret_type);
        let fn_val = self.module.add_function(&symbol, fn_type, None);
        let entry = self.context.append_basic_block(fn_val, "entry");

        let outer_block = self.builder.get_insert_block();
        let outer_vars = std::mem::replace(&mut self.vars, vec![HashMap::new()]);
        self.return_types.push(ret_type.clone());
        self.builder.position_at_end(entry);

        let result: Result<(), String> = (|| {
            let environment = fn_val.get_nth_param(0).unwrap().into_pointer_value();
            for (index, (name, _, ty)) in captures.iter().enumerate() {
                let field = self
                    .builder
                    .build_struct_gep(environment_type, environment, index as u32, name)
                    .unwrap();
                let slot = self.builder.build_alloca(self.llvm_type(ty), name).unwrap();
                let value = self
                    .builder
                    .build_load(self.llvm_type(ty), field, name)
                    .unwrap();
                self.builder.build_store(slot, value).unwrap();
                self.store_var(name, slot, ty.clone());
            }
            for (index, param) in params.iter().enumerate() {
                let llvm_ty = self.llvm_type(&param.ty);
                let alloca = self.builder.build_alloca(llvm_ty, &param.name).unwrap();
                let value = fn_val.get_nth_param(index as u32 + 1).unwrap();
                self.builder.build_store(alloca, value).unwrap();
                self.store_var(&param.name, alloca, param.ty.clone());
            }

            for stmt in body {
                if self.current_block_terminated() {
                    break;
                }
                self.emit_stmt(stmt, fn_val)?;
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

        self.vars = outer_vars;
        self.return_types.pop();
        if let Some(block) = outer_block {
            self.builder.position_at_end(block);
        }
        result?;

        let closure_type = self
            .llvm_type(&Type::Function {
                params: param_types,
                ret: Box::new(ret_type.clone()),
            })
            .into_struct_type();
        let mut closure = closure_type.get_undef();
        closure = self
            .builder
            .build_insert_value(
                closure,
                fn_val.as_global_value().as_pointer_value(),
                0,
                "closure_function",
            )
            .unwrap()
            .into_struct_value();
        closure = self
            .builder
            .build_insert_value(closure, environment, 1, "closure_environment")
            .unwrap()
            .into_struct_value();
        Ok(closure.into())
    }

    fn emit_expr_for_side_effects(
        &mut self,
        expr: &Expr,
        fn_val: FunctionValue<'ctx>,
    ) -> Result<(), String> {
        match expr {
            Expr::If {
                cond,
                then_block,
                else_block,
            } => self.emit_if_stmt(cond, then_block, else_block.as_deref(), fn_val),
            _ => {
                self.emit_expr(expr)?;
                Ok(())
            }
        }
    }

    // ── Binary operations ─────────────────────────────────────────────────────

    fn emit_binop(
        &mut self,
        op: &BinOp,
        left: &Expr,
        right: &Expr,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let hint = self
            .expr_type_hint(left)
            .or_else(|| self.expr_type_hint(right));
        let lv = if let Some(expected) = &hint {
            self.emit_expr_as(left, expected)?
        } else {
            self.emit_expr(left)?
        };
        let rv = if let Some(expected) = &hint {
            self.emit_expr_as(right, expected)?
        } else {
            self.emit_expr(right)?
        };

        match op {
            BinOp::Add => {
                if lv.is_pointer_value() && rv.is_pointer_value() {
                    self.emit_string_concat(lv.into_pointer_value(), rv.into_pointer_value())
                } else if lv.is_pointer_value() || rv.is_pointer_value() {
                    Err("error: string concatenation requires two string operands".to_string())
                } else if lv.is_int_value() && rv.is_int_value() {
                    Ok(self
                        .builder
                        .build_int_add(lv.into_int_value(), rv.into_int_value(), "add")
                        .unwrap()
                        .into())
                } else if lv.is_float_value() && rv.is_float_value() {
                    Ok(self
                        .builder
                        .build_float_add(lv.into_float_value(), rv.into_float_value(), "fadd")
                        .unwrap()
                        .into())
                } else {
                    Err("error: `+` requires operands of the same type".to_string())
                }
            }
            BinOp::Sub => {
                if lv.is_int_value() {
                    Ok(self
                        .builder
                        .build_int_sub(lv.into_int_value(), rv.into_int_value(), "sub")
                        .unwrap()
                        .into())
                } else {
                    Ok(self
                        .builder
                        .build_float_sub(lv.into_float_value(), rv.into_float_value(), "fsub")
                        .unwrap()
                        .into())
                }
            }
            BinOp::Mul => {
                if lv.is_int_value() {
                    Ok(self
                        .builder
                        .build_int_mul(lv.into_int_value(), rv.into_int_value(), "mul")
                        .unwrap()
                        .into())
                } else {
                    Ok(self
                        .builder
                        .build_float_mul(lv.into_float_value(), rv.into_float_value(), "fmul")
                        .unwrap()
                        .into())
                }
            }
            BinOp::Div => {
                if lv.is_int_value() {
                    Ok(self
                        .builder
                        .build_int_signed_div(lv.into_int_value(), rv.into_int_value(), "div")
                        .unwrap()
                        .into())
                } else {
                    Ok(self
                        .builder
                        .build_float_div(lv.into_float_value(), rv.into_float_value(), "fdiv")
                        .unwrap()
                        .into())
                }
            }
            BinOp::Mod => {
                if lv.is_int_value() && rv.is_int_value() {
                    if lv.into_int_value().get_type() != rv.into_int_value().get_type() {
                        return Err(
                            "error: `%` requires operands of the same numeric type".to_string()
                        );
                    }
                    Ok(self
                        .builder
                        .build_int_signed_rem(lv.into_int_value(), rv.into_int_value(), "remainder")
                        .unwrap()
                        .into())
                } else if lv.is_float_value() && rv.is_float_value() {
                    if lv.into_float_value().get_type() != rv.into_float_value().get_type() {
                        return Err(
                            "error: `%` requires operands of the same numeric type".to_string()
                        );
                    }
                    Ok(self
                        .builder
                        .build_float_rem(lv.into_float_value(), rv.into_float_value(), "fremainder")
                        .unwrap()
                        .into())
                } else {
                    Err("error: `%` requires operands of the same numeric type".to_string())
                }
            }
            BinOp::Pow => {
                if lv.is_int_value() && rv.is_int_value() {
                    let left = lv.into_int_value();
                    let right = rv.into_int_value();
                    if left.get_type() != right.get_type() {
                        return Err(
                            "error: `**` requires operands of the same numeric type".to_string()
                        );
                    }
                    let pow = self.declare_int_pow(left.get_type());
                    Ok(self
                        .builder
                        .build_call(pow, &[left.into(), right.into()], "power")
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap())
                } else if lv.is_float_value() && rv.is_float_value() {
                    let left = lv.into_float_value();
                    let right = rv.into_float_value();
                    if left.get_type() != right.get_type() {
                        return Err(
                            "error: `**` requires operands of the same numeric type".to_string()
                        );
                    }
                    let pow = Intrinsic::find("llvm.pow")
                        .and_then(|intrinsic| {
                            intrinsic.get_declaration(&self.module, &[left.get_type().into()])
                        })
                        .ok_or("internal: LLVM `pow` intrinsic is unavailable")?;
                    Ok(self
                        .builder
                        .build_call(pow, &[left.into(), right.into()], "power")
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap())
                } else {
                    Err("error: `**` requires operands of the same numeric type".to_string())
                }
            }
            BinOp::Eq => {
                if lv.is_int_value() {
                    Ok(self
                        .builder
                        .build_int_compare(
                            IntPredicate::EQ,
                            lv.into_int_value(),
                            rv.into_int_value(),
                            "eq",
                        )
                        .unwrap()
                        .into())
                } else if lv.is_pointer_value() && rv.is_pointer_value() {
                    if matches!(
                        self.expr_type_hint(left)
                            .as_ref()
                            .map(transparent_codegen_type),
                        Some(Type::Str)
                    ) && matches!(
                        self.expr_type_hint(right)
                            .as_ref()
                            .map(transparent_codegen_type),
                        Some(Type::Str)
                    ) {
                        return self.emit_string_equality(
                            lv.into_pointer_value(),
                            rv.into_pointer_value(),
                            true,
                        );
                    }
                    let ptr = if matches!(right, Expr::Null) {
                        lv.into_pointer_value()
                    } else if matches!(left, Expr::Null) {
                        rv.into_pointer_value()
                    } else {
                        return Err(
                            "error: pointer equality is only supported against `null`".to_string()
                        );
                    };
                    Ok(self.builder.build_is_null(ptr, "is_null").unwrap().into())
                } else {
                    Ok(self
                        .builder
                        .build_float_compare(
                            inkwell::FloatPredicate::OEQ,
                            lv.into_float_value(),
                            rv.into_float_value(),
                            "feq",
                        )
                        .unwrap()
                        .into())
                }
            }
            BinOp::Neq => {
                if lv.is_int_value() {
                    Ok(self
                        .builder
                        .build_int_compare(
                            IntPredicate::NE,
                            lv.into_int_value(),
                            rv.into_int_value(),
                            "neq",
                        )
                        .unwrap()
                        .into())
                } else if lv.is_pointer_value() && rv.is_pointer_value() {
                    if matches!(
                        self.expr_type_hint(left)
                            .as_ref()
                            .map(transparent_codegen_type),
                        Some(Type::Str)
                    ) && matches!(
                        self.expr_type_hint(right)
                            .as_ref()
                            .map(transparent_codegen_type),
                        Some(Type::Str)
                    ) {
                        return self.emit_string_equality(
                            lv.into_pointer_value(),
                            rv.into_pointer_value(),
                            false,
                        );
                    }
                    let ptr = if matches!(right, Expr::Null) {
                        lv.into_pointer_value()
                    } else if matches!(left, Expr::Null) {
                        rv.into_pointer_value()
                    } else {
                        return Err("error: pointer inequality is only supported against `null`"
                            .to_string());
                    };
                    Ok(self
                        .builder
                        .build_is_not_null(ptr, "is_not_null")
                        .unwrap()
                        .into())
                } else {
                    Ok(self
                        .builder
                        .build_float_compare(
                            inkwell::FloatPredicate::ONE,
                            lv.into_float_value(),
                            rv.into_float_value(),
                            "fneq",
                        )
                        .unwrap()
                        .into())
                }
            }
            BinOp::Gt => self.emit_comparison(
                lv,
                rv,
                IntPredicate::SGT,
                inkwell::FloatPredicate::OGT,
                "gt",
            ),
            BinOp::Lt => self.emit_comparison(
                lv,
                rv,
                IntPredicate::SLT,
                inkwell::FloatPredicate::OLT,
                "lt",
            ),
            BinOp::Gte => self.emit_comparison(
                lv,
                rv,
                IntPredicate::SGE,
                inkwell::FloatPredicate::OGE,
                "gte",
            ),
            BinOp::Lte => self.emit_comparison(
                lv,
                rv,
                IntPredicate::SLE,
                inkwell::FloatPredicate::OLE,
                "lte",
            ),
            BinOp::And => Ok(self
                .builder
                .build_and(lv.into_int_value(), rv.into_int_value(), "and")
                .unwrap()
                .into()),
            BinOp::Or => Ok(self
                .builder
                .build_or(lv.into_int_value(), rv.into_int_value(), "or")
                .unwrap()
                .into()),
            BinOp::NullCoalesce => {
                // If lv is not null, return lv, else return rv.
                // For v1, both sides are pointers (optional strings).
                let lv_ptr = lv.into_pointer_value();
                let is_null = self.builder.build_is_null(lv_ptr, "is_null").unwrap();
                let result = self
                    .builder
                    .build_select(is_null, rv, lv, "coalesce")
                    .unwrap();
                Ok(result)
            }
        }
    }

    fn emit_comparison(
        &self,
        left: BasicValueEnum<'ctx>,
        right: BasicValueEnum<'ctx>,
        int_predicate: IntPredicate,
        float_predicate: inkwell::FloatPredicate,
        name: &str,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        if left.is_int_value() && right.is_int_value() {
            Ok(self
                .builder
                .build_int_compare(
                    int_predicate,
                    left.into_int_value(),
                    right.into_int_value(),
                    name,
                )
                .unwrap()
                .into())
        } else if left.is_float_value() && right.is_float_value() {
            Ok(self
                .builder
                .build_float_compare(
                    float_predicate,
                    left.into_float_value(),
                    right.into_float_value(),
                    name,
                )
                .unwrap()
                .into())
        } else {
            Err("error: comparison requires matching numeric operands".to_string())
        }
    }

    fn emit_string_equality(
        &self,
        left: PointerValue<'ctx>,
        right: PointerValue<'ctx>,
        equal: bool,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let strcmp = self.declare_libc_fn(
            "strcmp",
            &[pointer.into(), pointer.into()],
            Some(self.context.i32_type().into()),
        );
        let result = self
            .builder
            .build_call(strcmp, &[left.into(), right.into()], "string_compare")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();
        Ok(self
            .builder
            .build_int_compare(
                if equal {
                    IntPredicate::EQ
                } else {
                    IntPredicate::NE
                },
                result,
                self.context.i32_type().const_zero(),
                "string_equal",
            )
            .unwrap()
            .into())
    }

    fn expr_type_hint(&self, expr: &Expr) -> Option<Type> {
        match expr {
            Expr::ObjectLit(_) => None,
            Expr::ArrayLit(values) => self
                .infer_array_literal_type(values)
                .map(|element| Type::Array(Box::new(element))),
            Expr::FieldAccess { object, field } => {
                let object_type = self.expr_type_hint(object)?;
                if matches!(transparent_codegen_type(&object_type), Type::Array(_))
                    && matches!(field.as_str(), "length" | "capacity")
                {
                    return Some(Type::I64);
                }
                let Type::Named(name) = transparent_codegen_type(&object_type) else {
                    return None;
                };
                self.interfaces
                    .get(name)?
                    .iter()
                    .find(|candidate| candidate.name == *field)
                    .map(|field| field.ty.clone())
            }
            Expr::IndexAccess { object, .. } => {
                let object_type = self.expr_type_hint(object)?;
                match transparent_codegen_type(&object_type) {
                    Type::Array(element) => Some((**element).clone()),
                    _ => None,
                }
            }
            Expr::Ident(name) | Expr::Borrow { name, .. } => self.load_var(name).map(|(_, ty)| ty),
            Expr::StrLit(_) | Expr::TemplateLit(_) => Some(Type::Str),
            Expr::BoolLit(_) | Expr::Not(_) => Some(Type::Bool),
            Expr::FnCall { callee, .. } => self
                .fn_signatures
                .get(callee)
                .map(|(_, ret)| ret.clone())
                .or_else(|| {
                    self.load_var(callee).and_then(|(_, ty)| match ty {
                        Type::Function { ret, .. } => Some(*ret),
                        _ => None,
                    })
                }),
            Expr::BinOp { left, right, .. } => self
                .expr_type_hint(left)
                .or_else(|| self.expr_type_hint(right)),
            Expr::Unwrap(inner) => self.expr_type_hint(inner).map(|ty| match ty {
                Type::Optional(inner) => *inner,
                other => other,
            }),
            Expr::IntLit(_)
            | Expr::FloatLit(_)
            | Expr::Null
            | Expr::MethodCall { .. }
            | Expr::OptionalMethodCall { .. }
            | Expr::ArrowFn { .. }
            | Expr::If { .. } => None,
        }
    }

    fn emit_string_concat(
        &self,
        left: PointerValue<'ctx>,
        right: PointerValue<'ctx>,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let i64_type = self.context.i64_type();
        let strlen = self.declare_libc_fn("strlen", &[ptr_type.into()], Some(i64_type.into()));
        let left_length = self
            .builder
            .build_call(strlen, &[left.into()], "left_length")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();
        let right_length = self
            .builder
            .build_call(strlen, &[right.into()], "right_length")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();
        let content_size = self
            .builder
            .build_int_add(left_length, right_length, "concat_length")
            .unwrap();
        let allocation_size = self
            .builder
            .build_int_add(content_size, i64_type.const_int(1, false), "concat_size")
            .unwrap();
        let calloc = self.declare_libc_fn(
            "calloc",
            &[i64_type.into(), i64_type.into()],
            Some(ptr_type.into()),
        );
        let buffer = self
            .builder
            .build_call(
                calloc,
                &[allocation_size.into(), i64_type.const_int(1, false).into()],
                "concat",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        let strcpy = self.declare_libc_fn(
            "strcpy",
            &[ptr_type.into(), ptr_type.into()],
            Some(ptr_type.into()),
        );
        let strcat = self.declare_libc_fn(
            "strcat",
            &[ptr_type.into(), ptr_type.into()],
            Some(ptr_type.into()),
        );
        self.builder
            .build_call(strcpy, &[buffer.into(), left.into()], "")
            .unwrap();
        self.builder
            .build_call(strcat, &[buffer.into(), right.into()], "")
            .unwrap();
        Ok(buffer.into())
    }

    fn declare_int_pow(&mut self, int_type: IntType<'ctx>) -> FunctionValue<'ctx> {
        let name = format!("__rsts_pow_i{}", int_type.get_bit_width());
        if let Some(function) = self.module.get_function(&name) {
            return function;
        }

        let outer_block = self.builder.get_insert_block();
        let function_type = int_type.fn_type(&[int_type.into(), int_type.into()], false);
        let function = self.module.add_function(&name, function_type, None);
        let entry = self.context.append_basic_block(function, "entry");
        let invalid = self
            .context
            .append_basic_block(function, "invalid_exponent");
        let init = self.context.append_basic_block(function, "init");
        let condition = self.context.append_basic_block(function, "condition");
        let body = self.context.append_basic_block(function, "body");
        let done = self.context.append_basic_block(function, "done");
        let zero = int_type.const_zero();
        let one = int_type.const_int(1, false);
        let base = function.get_nth_param(0).unwrap().into_int_value();
        let exponent = function.get_nth_param(1).unwrap().into_int_value();

        self.builder.position_at_end(entry);
        let is_negative = self
            .builder
            .build_int_compare(IntPredicate::SLT, exponent, zero, "is_negative")
            .unwrap();
        self.builder
            .build_conditional_branch(is_negative, invalid, init)
            .unwrap();

        self.builder.position_at_end(invalid);
        let message = self
            .builder
            .build_global_string_ptr("error: integer exponent must be non-negative", "pow_error")
            .unwrap();
        let puts = self.declare_puts();
        self.builder
            .build_call(puts, &[message.as_pointer_value().into()], "")
            .unwrap();
        let exit = self.declare_libc_fn("exit", &[self.context.i32_type().into()], None);
        self.builder
            .build_call(
                exit,
                &[self.context.i32_type().const_int(1, false).into()],
                "",
            )
            .unwrap();
        self.builder.build_unreachable().unwrap();

        self.builder.position_at_end(init);
        let result_slot = self.builder.build_alloca(int_type, "result").unwrap();
        let base_slot = self.builder.build_alloca(int_type, "base").unwrap();
        let exponent_slot = self.builder.build_alloca(int_type, "exponent").unwrap();
        self.builder.build_store(result_slot, one).unwrap();
        self.builder.build_store(base_slot, base).unwrap();
        self.builder.build_store(exponent_slot, exponent).unwrap();
        self.builder.build_unconditional_branch(condition).unwrap();

        self.builder.position_at_end(condition);
        let current_exponent = self
            .builder
            .build_load(int_type, exponent_slot, "current_exponent")
            .unwrap()
            .into_int_value();
        let has_more = self
            .builder
            .build_int_compare(IntPredicate::SGT, current_exponent, zero, "has_more")
            .unwrap();
        self.builder
            .build_conditional_branch(has_more, body, done)
            .unwrap();

        self.builder.position_at_end(body);
        let current_result = self
            .builder
            .build_load(int_type, result_slot, "current_result")
            .unwrap()
            .into_int_value();
        let current_base = self
            .builder
            .build_load(int_type, base_slot, "current_base")
            .unwrap()
            .into_int_value();
        let odd_bit = self
            .builder
            .build_and(current_exponent, one, "odd_bit")
            .unwrap();
        let is_odd = self
            .builder
            .build_int_compare(IntPredicate::NE, odd_bit, zero, "is_odd")
            .unwrap();
        let multiplied = self
            .builder
            .build_int_mul(current_result, current_base, "multiplied")
            .unwrap();
        let next_result = self
            .builder
            .build_select(is_odd, multiplied, current_result, "next_result")
            .unwrap();
        let next_base = self
            .builder
            .build_int_mul(current_base, current_base, "next_base")
            .unwrap();
        let next_exponent = self
            .builder
            .build_right_shift(current_exponent, one, false, "next_exponent")
            .unwrap();
        self.builder.build_store(result_slot, next_result).unwrap();
        self.builder.build_store(base_slot, next_base).unwrap();
        self.builder
            .build_store(exponent_slot, next_exponent)
            .unwrap();
        self.builder.build_unconditional_branch(condition).unwrap();

        self.builder.position_at_end(done);
        let result = self
            .builder
            .build_load(int_type, result_slot, "power_result")
            .unwrap();
        self.builder.build_return(Some(&result)).unwrap();

        if let Some(block) = outer_block {
            self.builder.position_at_end(block);
        }
        function
    }

    // ── Method calls (console.log etc.) ──────────────────────────────────────

    fn emit_method_call(
        &mut self,
        object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        // Resolve the object name for known namespaces
        if let Expr::Ident(obj_name) = object {
            match (obj_name.as_str(), method) {
                ("console", "log") | ("console", "error") | ("console", "warn") => {
                    return self.emit_console_log(args, obj_name, method);
                }
                _ => {}
            }
        }

        if matches!(self.expr_type_hint(object), Some(Type::Array(_))) {
            return self.emit_array_method(object, method, args);
        }

        if matches!(self.expr_type_hint(object), Some(Type::Named(ref name)) if name == "HttpRouter")
        {
            return self.emit_http_router_method(object, method, args);
        }

        Err(format!("error: unknown method call `{object:?}.{method}`"))
    }

    fn emit_array_method(
        &mut self,
        object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let array_type = self
            .expr_type_hint(object)
            .ok_or_else(|| "error: cannot infer array receiver type".to_string())?;
        let Type::Array(element) = transparent_codegen_type(&array_type) else {
            unreachable!()
        };
        let element = element.as_ref();
        let llvm_array_type = self.llvm_type(&array_type);
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let i64_type = self.context.i64_type();
        let i32_type = self.context.i32_type();
        let array_slot = if let Expr::Ident(name) = object {
            self.load_var(name)
                .map(|(slot, _)| slot)
                .ok_or_else(|| format!("internal: array `{name}` was not found"))?
        } else {
            let value = self.emit_expr(object)?;
            let slot = self
                .builder
                .build_alloca(llvm_array_type, "array_receiver")
                .unwrap();
            self.builder.build_store(slot, value).unwrap();
            slot
        };
        let element_size = self
            .llvm_type(element)
            .size_of()
            .ok_or_else(|| format!("error: array element type `{element}` has no native size"))?;

        let value_pointer = |this: &mut Self, value: &Expr| -> Result<PointerValue<'ctx>, String> {
            let slot = this
                .builder
                .build_alloca(this.llvm_type(element), "array_method_value")
                .unwrap();
            let value = this.emit_expr_as(value, element)?;
            this.builder.build_store(slot, value).unwrap();
            Ok(slot)
        };

        match method {
            "push" | "unshift" => {
                let symbol = format!("rsts_array_{method}");
                let function = self.declare_libc_fn(
                    &symbol,
                    &[pointer.into(), pointer.into(), i64_type.into()],
                    Some(i64_type.into()),
                );
                let mut result = self.array_length_from_slot(array_slot, llvm_array_type);
                let values: Box<dyn Iterator<Item = &Expr>> = if method == "unshift" {
                    Box::new(args.iter().rev())
                } else {
                    Box::new(args.iter())
                };
                for value in values {
                    let value = value_pointer(self, value)?;
                    result = self
                        .builder
                        .build_call(
                            function,
                            &[array_slot.into(), value.into(), element_size.into()],
                            "array_length",
                        )
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap()
                        .into_int_value();
                }
                Ok(result.into())
            }
            "includes" | "indexOf" | "lastIndexOf" => {
                let value = value_pointer(self, &args[0])?;
                let function = self.declare_libc_fn(
                    "rsts_array_index_of",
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
                                .const_int(matches!(element, Type::Str) as u64, false)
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
                    "rsts_array_{}",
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
                    let value = value_pointer(self, &args[0])?;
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
                    let function = self.declare_libc_fn(
                        &symbol,
                        &[
                            pointer.into(),
                            pointer.into(),
                            i64_type.into(),
                            i64_type.into(),
                            i64_type.into(),
                        ],
                        Some(i32_type.into()),
                    );
                    self.builder.build_call(
                        function,
                        &[
                            array_slot.into(),
                            value.into(),
                            start.into(),
                            end.into(),
                            element_size.into(),
                        ],
                        "array_mutation",
                    )
                } else {
                    let length = self.array_length_from_slot(array_slot, llvm_array_type);
                    let target = self.emit_expr_as(&args[0], &Type::I64)?.into_int_value();
                    let start = self.emit_expr_as(&args[1], &Type::I64)?.into_int_value();
                    let end = if args.len() > 2 {
                        self.emit_expr_as(&args[2], &Type::I64)?.into_int_value()
                    } else {
                        length
                    };
                    let function = self.declare_libc_fn(
                        &symbol,
                        &[
                            pointer.into(),
                            i64_type.into(),
                            i64_type.into(),
                            i64_type.into(),
                            i64_type.into(),
                        ],
                        Some(i32_type.into()),
                    );
                    self.builder.build_call(
                        function,
                        &[
                            array_slot.into(),
                            target.into(),
                            start.into(),
                            end.into(),
                            element_size.into(),
                        ],
                        "array_mutation",
                    )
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
            "slice" | "concat" | "toReversed" | "with" => {
                let output = self
                    .builder
                    .build_alloca(llvm_array_type, "array_output")
                    .unwrap();
                let result = if method == "concat" {
                    let right_value = self.emit_expr_as(&args[0], &array_type)?;
                    let right = self
                        .builder
                        .build_alloca(llvm_array_type, "array_concat_right")
                        .unwrap();
                    self.builder.build_store(right, right_value).unwrap();
                    let function = self.declare_libc_fn(
                        "rsts_array_concat",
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
                } else if method == "with" {
                    let index = self.emit_expr_as(&args[0], &Type::I64)?.into_int_value();
                    let value = value_pointer(self, &args[1])?;
                    let function = self.declare_libc_fn(
                        "rsts_array_with",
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
                    let function = self.declare_libc_fn(
                        "rsts_array_slice",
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
                };
                let result = result
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                self.emit_abort_if_negative(result, method, "array.method")?;
                if method == "toReversed" {
                    let reverse = self.declare_libc_fn(
                        "rsts_array_reverse",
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
            "join" => {
                let separator = if args.is_empty() {
                    self.builder
                        .build_global_string_ptr(",", "array_join_separator")
                        .unwrap()
                        .as_pointer_value()
                } else {
                    self.emit_expr_as(&args[0], &Type::Str)?
                        .into_pointer_value()
                };
                let function = self.declare_libc_fn(
                    "rsts_array_join",
                    &[pointer.into(), pointer.into()],
                    Some(pointer.into()),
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
            _ => Err(format!("error: unsupported array method `{method}`")),
        }
    }

    fn array_length_from_slot(
        &self,
        slot: PointerValue<'ctx>,
        array_type: BasicTypeEnum<'ctx>,
    ) -> IntValue<'ctx> {
        self.builder
            .build_extract_value(
                self.builder
                    .build_load(array_type, slot, "array")
                    .unwrap()
                    .into_struct_value(),
                1,
                "array_length",
            )
            .unwrap()
            .into_int_value()
    }

    fn emit_http_router_new(&mut self, args: &[Expr]) -> Result<BasicValueEnum<'ctx>, String> {
        if !args.is_empty() {
            return Err("error: `createRouter` does not accept arguments".to_string());
        }
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let function = self.declare_libc_fn("rsts_http_router_new", &[], Some(pointer.into()));
        Ok(self
            .builder
            .build_call(function, &[], "http_router")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap())
    }

    fn emit_http_router_method(
        &mut self,
        object: &Expr,
        method: &str,
        args: &[Expr],
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let i32_type = self.context.i32_type();
        let router = self.emit_expr(object)?.into_pointer_value();
        if method == "cors" {
            let options_type = Type::Named("CorsOptions".to_string());
            let options = self.emit_expr_as(&args[0], &options_type)?;
            let options_slot = self
                .builder
                .build_alloca(self.llvm_type(&options_type), "cors_options")
                .unwrap();
            self.builder.build_store(options_slot, options).unwrap();
            let function = self.declare_libc_fn(
                "rsts_http_router_cors",
                &[pointer.into(), pointer.into()],
                Some(i32_type.into()),
            );
            return Ok(self
                .builder
                .build_call(function, &[router.into(), options_slot.into()], "http_cors")
                .unwrap()
                .try_as_basic_value()
                .basic()
                .unwrap());
        }
        if method == "listen" {
            let port = self.emit_expr_as(&args[0], &Type::I32)?.into_int_value();
            let function = self.declare_libc_fn(
                "rsts_http_router_listen",
                &[pointer.into(), i32_type.into()],
                Some(i32_type.into()),
            );
            return Ok(self
                .builder
                .build_call(function, &[router.into(), port.into()], "http_listen")
                .unwrap()
                .try_as_basic_value()
                .basic()
                .unwrap());
        }

        let (path, handler_index, symbol) = match method {
            "get" | "post" | "put" | "patch" | "delete" | "head" | "options" | "connect"
            | "trace" | "all" => (
                Some(self.emit_expr(&args[0])?.into_pointer_value()),
                1,
                format!("rsts_http_router_{method}"),
            ),
            "fallback" => (None, 0, "rsts_http_router_fallback".to_string()),
            _ => return Err(format!("error: unsupported HttpRouter method `{method}`")),
        };
        let Expr::Ident(handler_name) = &args[handler_index] else {
            return Err(format!(
                "error: `{method}` handler must be a function identifier"
            ));
        };
        let callback = self.emit_http_callback_wrapper(handler_name)?;
        let params = if path.is_some() {
            vec![pointer.into(), pointer.into(), pointer.into()]
        } else {
            vec![pointer.into(), pointer.into()]
        };
        let function = self.declare_libc_fn(&symbol, &params, Some(i32_type.into()));
        let mut values: Vec<BasicMetadataValueEnum<'ctx>> = vec![router.into()];
        if let Some(path) = path {
            values.push(path.into());
        }
        values.push(callback.as_global_value().as_pointer_value().into());
        Ok(self
            .builder
            .build_call(function, &values, "http_route")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap())
    }

    fn emit_http_callback_wrapper(
        &mut self,
        handler_name: &str,
    ) -> Result<FunctionValue<'ctx>, String> {
        let wrapper_name = format!("__rsts_http_callback_{handler_name}");
        if let Some(wrapper) = self.module.get_function(&wrapper_name) {
            return Ok(wrapper);
        }
        let handler = self
            .fns
            .get(handler_name)
            .copied()
            .ok_or_else(|| format!("error: HTTP handler `{handler_name}` was not found"))?;
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let function_type = self
            .context
            .void_type()
            .fn_type(&[pointer.into(), pointer.into()], false);
        let wrapper = self.module.add_function(&wrapper_name, function_type, None);
        let previous_block = self.builder.get_insert_block();
        let entry = self.context.append_basic_block(wrapper, "entry");
        self.builder.position_at_end(entry);
        let request_pointer = wrapper.get_nth_param(0).unwrap().into_pointer_value();
        let response_pointer = wrapper.get_nth_param(1).unwrap().into_pointer_value();
        let request_type = self.llvm_type(&Type::Named("HttpRequest".to_string()));
        let request = self
            .builder
            .build_load(request_type, request_pointer, "request")
            .unwrap();
        let response = self
            .builder
            .build_call(handler, &[request.into()], "response")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .ok_or_else(|| "error: HTTP handler must return HttpResponse".to_string())?;
        self.builder
            .build_store(response_pointer, response)
            .unwrap();
        self.builder.build_return(None).unwrap();
        if let Some(block) = previous_block {
            self.builder.position_at_end(block);
        }
        Ok(wrapper)
    }

    fn emit_console_log(
        &mut self,
        args: &[Expr],
        _obj: &str,
        _method: &str,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let puts = self.declare_puts();
        let printf = self.declare_printf();

        for arg in args {
            match arg {
                Expr::StrLit(s) => {
                    let ptr = self.builder.build_global_string_ptr(s, "str").unwrap();
                    self.builder
                        .build_call(puts, &[ptr.as_pointer_value().into()], "")
                        .unwrap();
                }
                other => {
                    let type_hint = self.expr_type_hint(other);
                    let val = self.emit_expr(other)?;
                    if matches!(type_hint, Some(Type::Bool)) {
                        let true_value = self
                            .builder
                            .build_global_string_ptr("true", "bool.true")
                            .unwrap();
                        let false_value = self
                            .builder
                            .build_global_string_ptr("false", "bool.false")
                            .unwrap();
                        let text = self
                            .builder
                            .build_select(
                                val.into_int_value(),
                                true_value.as_pointer_value(),
                                false_value.as_pointer_value(),
                                "bool.text",
                            )
                            .unwrap();
                        self.builder.build_call(puts, &[text.into()], "").unwrap();
                    } else if val.is_int_value() {
                        let fmt = self.builder.build_global_string_ptr("%d\n", "fmt").unwrap();
                        self.builder
                            .build_call(printf, &[fmt.as_pointer_value().into(), val.into()], "")
                            .unwrap();
                    } else if val.is_float_value() {
                        let fmt = self.builder.build_global_string_ptr("%f\n", "fmt").unwrap();
                        // printf requires f64 for %f
                        let f64_val = self
                            .builder
                            .build_float_ext(val.into_float_value(), self.context.f64_type(), "ext")
                            .unwrap();
                        self.builder
                            .build_call(
                                printf,
                                &[fmt.as_pointer_value().into(), f64_val.into()],
                                "",
                            )
                            .unwrap();
                    } else if val.is_pointer_value() {
                        // Treat as string pointer
                        self.builder.build_call(puts, &[val.into()], "").unwrap();
                    }
                }
            }
        }

        Ok(self.context.i32_type().const_int(0, false).into())
    }

    fn emit_http_serve(&mut self, args: &[Expr]) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 2 {
            return Err(format!(
                "error: `http.serve` expects 2 arguments (port, handler), found {}",
                args.len()
            ));
        }
        let Expr::Ident(handler_name) = &args[1] else {
            return Err("error: `http.serve` handler must be a function identifier".to_string());
        };
        let current_function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: HTTP server outside function")?;
        let i8_type = self.context.i8_type();
        let i16_type = self.context.i16_type();
        let i32_type = self.context.i32_type();
        let i64_type = self.context.i64_type();
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());

        let socket_fn = self.declare_libc_fn(
            "socket",
            &[i32_type.into(), i32_type.into(), i32_type.into()],
            Some(i32_type.into()),
        );
        let socket_fd = self
            .builder
            .build_call(
                socket_fn,
                &[
                    i32_type.const_int(2, false).into(),
                    i32_type.const_int(1, false).into(),
                    i32_type.const_zero().into(),
                ],
                "server_socket",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();
        self.emit_abort_if_negative(socket_fd, "socket", "http.socket")?;

        let reuse = self
            .builder
            .build_alloca(i32_type, "reuse_address")
            .unwrap();
        self.builder
            .build_store(reuse, i32_type.const_int(1, false))
            .unwrap();
        let setsockopt = self.declare_libc_fn(
            "setsockopt",
            &[
                i32_type.into(),
                i32_type.into(),
                i32_type.into(),
                ptr_type.into(),
                i32_type.into(),
            ],
            Some(i32_type.into()),
        );
        self.builder
            .build_call(
                setsockopt,
                &[
                    socket_fd.into(),
                    i32_type.const_int(1, false).into(),
                    i32_type.const_int(2, false).into(),
                    reuse.into(),
                    i32_type.const_int(4, false).into(),
                ],
                "",
            )
            .unwrap();

        let address_type = self.context.struct_type(
            &[
                i16_type.into(),
                i16_type.into(),
                i32_type.into(),
                i8_type.array_type(8).into(),
            ],
            false,
        );
        let address = self.builder.build_alloca(address_type, "address").unwrap();
        let family = self
            .builder
            .build_struct_gep(address_type, address, 0, "address.family")
            .unwrap();
        self.builder
            .build_store(family, i16_type.const_int(2, false))
            .unwrap();
        let port_value = self.emit_expr_as(&args[0], &Type::I32)?.into_int_value();
        let port_i16 = self
            .builder
            .build_int_truncate(port_value, i16_type, "port.i16")
            .unwrap();
        let htons = self.declare_libc_fn("htons", &[i16_type.into()], Some(i16_type.into()));
        let network_port = self
            .builder
            .build_call(htons, &[port_i16.into()], "network_port")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap();
        let port = self
            .builder
            .build_struct_gep(address_type, address, 1, "address.port")
            .unwrap();
        self.builder.build_store(port, network_port).unwrap();
        let host = self
            .builder
            .build_struct_gep(address_type, address, 2, "address.host")
            .unwrap();
        self.builder
            .build_store(host, i32_type.const_zero())
            .unwrap();
        let padding = self
            .builder
            .build_struct_gep(address_type, address, 3, "address.padding")
            .unwrap();
        self.builder
            .build_store(padding, i8_type.array_type(8).const_zero())
            .unwrap();

        let bind = self.declare_libc_fn(
            "bind",
            &[i32_type.into(), ptr_type.into(), i32_type.into()],
            Some(i32_type.into()),
        );
        let bind_result = self
            .builder
            .build_call(
                bind,
                &[
                    socket_fd.into(),
                    address.into(),
                    i32_type.const_int(16, false).into(),
                ],
                "bind_result",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();
        self.emit_http_bind_abort_if_negative(bind_result, port_value)?;

        let listen = self.declare_libc_fn(
            "listen",
            &[i32_type.into(), i32_type.into()],
            Some(i32_type.into()),
        );
        let listen_result = self
            .builder
            .build_call(
                listen,
                &[socket_fd.into(), i32_type.const_int(128, false).into()],
                "listen_result",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();
        self.emit_abort_if_negative(listen_result, "listen", "http.listen")?;

        let started_format = self
            .builder
            .build_global_string_ptr(
                "Server started at http://localhost:%d\n",
                "http_started_format",
            )
            .unwrap();
        let printf = self.declare_printf();
        self.builder
            .build_call(
                printf,
                &[started_format.as_pointer_value().into(), port_value.into()],
                "",
            )
            .unwrap();
        let fflush = self.declare_libc_fn("fflush", &[ptr_type.into()], Some(i32_type.into()));
        self.builder
            .build_call(fflush, &[ptr_type.const_null().into()], "")
            .unwrap();

        let request_buffer = self
            .builder
            .build_alloca(i8_type.array_type(4096), "request_buffer")
            .unwrap();
        let accept_loop = self
            .context
            .append_basic_block(current_function, "http.accept");
        let accepted = self
            .context
            .append_basic_block(current_function, "http.accepted");
        let retry = self
            .context
            .append_basic_block(current_function, "http.retry");
        let after_server = self
            .context
            .append_basic_block(current_function, "http.after");
        self.builder
            .build_unconditional_branch(accept_loop)
            .unwrap();

        self.builder.position_at_end(accept_loop);
        let accept = self.declare_libc_fn(
            "accept",
            &[i32_type.into(), ptr_type.into(), ptr_type.into()],
            Some(i32_type.into()),
        );
        let client_fd = self
            .builder
            .build_call(
                accept,
                &[
                    socket_fd.into(),
                    ptr_type.const_null().into(),
                    ptr_type.const_null().into(),
                ],
                "client_socket",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();
        let accept_failed = self
            .builder
            .build_int_compare(
                IntPredicate::SLT,
                client_fd,
                i32_type.const_zero(),
                "accept_failed",
            )
            .unwrap();
        self.builder
            .build_conditional_branch(accept_failed, retry, accepted)
            .unwrap();

        self.builder.position_at_end(retry);
        self.builder
            .build_unconditional_branch(accept_loop)
            .unwrap();

        self.builder.position_at_end(accepted);
        let read = self.declare_libc_fn(
            "read",
            &[i32_type.into(), ptr_type.into(), i64_type.into()],
            Some(i64_type.into()),
        );
        let request_size = self
            .builder
            .build_call(
                read,
                &[
                    client_fd.into(),
                    request_buffer.into(),
                    i64_type.const_int(4095, false).into(),
                ],
                "request_size",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();
        let terminator = unsafe {
            self.builder
                .build_gep(
                    i8_type,
                    request_buffer,
                    &[request_size],
                    "request_terminator",
                )
                .unwrap()
        };
        self.builder
            .build_store(terminator, i8_type.const_zero())
            .unwrap();

        let header_separator = self
            .builder
            .build_global_string_ptr("\r\n\r\n", "header_separator")
            .unwrap();
        let strstr = self.declare_libc_fn(
            "strstr",
            &[ptr_type.into(), ptr_type.into()],
            Some(ptr_type.into()),
        );
        let header_end = self
            .builder
            .build_call(
                strstr,
                &[
                    request_buffer.into(),
                    header_separator.as_pointer_value().into(),
                ],
                "header_end",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        let empty_body = self
            .builder
            .build_global_string_ptr("", "empty_body")
            .unwrap();
        let body_start = unsafe {
            self.builder
                .build_gep(
                    i8_type,
                    header_end,
                    &[i64_type.const_int(4, false)],
                    "body_start",
                )
                .unwrap()
        };
        let has_body = self
            .builder
            .build_is_not_null(header_end, "has_header_end")
            .unwrap();
        let request_body = self
            .builder
            .build_select(
                has_body,
                body_start,
                empty_body.as_pointer_value(),
                "request_body",
            )
            .unwrap()
            .into_pointer_value();

        let strchr = self.declare_libc_fn(
            "strchr",
            &[ptr_type.into(), i32_type.into()],
            Some(ptr_type.into()),
        );
        let method = request_buffer;
        let method_end = self
            .builder
            .build_call(
                strchr,
                &[method.into(), i32_type.const_int(32, false).into()],
                "method_end",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        self.builder
            .build_store(method_end, i8_type.const_zero())
            .unwrap();
        let path = unsafe {
            self.builder
                .build_gep(
                    i8_type,
                    method_end,
                    &[i64_type.const_int(1, false)],
                    "request_path",
                )
                .unwrap()
        };
        let path_end = self
            .builder
            .build_call(
                strchr,
                &[path.into(), i32_type.const_int(32, false).into()],
                "path_end",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        self.builder
            .build_store(path_end, i8_type.const_zero())
            .unwrap();

        let request_type = Type::Named("HttpRequest".to_string());
        let request_struct_type = self.llvm_type(&request_type).into_struct_type();
        let mut request = request_struct_type.get_undef();
        for (index, value) in [method, path, request_body].into_iter().enumerate() {
            request = self
                .builder
                .build_insert_value(request, value, index as u32, "request_field")
                .unwrap()
                .into_struct_value();
        }

        let response = self.emit_http_handler_call(handler_name, request.into())?;
        let status = self
            .builder
            .build_extract_value(response, 0, "response_status")
            .unwrap()
            .into_int_value();
        let body = self
            .builder
            .build_extract_value(response, 1, "response_body")
            .unwrap()
            .into_pointer_value();
        let strlen = self.declare_libc_fn("strlen", &[ptr_type.into()], Some(i64_type.into()));
        let body_length = self
            .builder
            .build_call(strlen, &[body.into()], "body_length")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap();
        let response_format = self
            .builder
            .build_global_string_ptr(
                "HTTP/1.1 %d\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: %zu\r\nConnection: close\r\n\r\n%s",
                "http_response_format",
            )
            .unwrap();
        let dprintf = self.declare_dprintf();
        self.builder
            .build_call(
                dprintf,
                &[
                    client_fd.into(),
                    response_format.as_pointer_value().into(),
                    status.into(),
                    body_length.into(),
                    body.into(),
                ],
                "",
            )
            .unwrap();
        let close = self.declare_libc_fn("close", &[i32_type.into()], Some(i32_type.into()));
        self.builder
            .build_call(close, &[client_fd.into()], "")
            .unwrap();
        self.builder
            .build_unconditional_branch(accept_loop)
            .unwrap();

        self.builder.position_at_end(after_server);
        Ok(i32_type.const_zero().into())
    }

    fn emit_http_handler_call(
        &self,
        handler_name: &str,
        request: BasicValueEnum<'ctx>,
    ) -> Result<inkwell::values::StructValue<'ctx>, String> {
        let call = if let Some(handler) = self.fns.get(handler_name).copied() {
            self.builder
                .build_call(handler, &[request.into()], "http_response")
                .unwrap()
        } else {
            let (slot, ty) = self
                .load_var(handler_name)
                .ok_or_else(|| format!("error: HTTP handler `{handler_name}` was not found"))?;
            let Type::Function { params, ret } = &ty else {
                return Err(format!(
                    "error: HTTP handler `{handler_name}` is not callable"
                ));
            };
            let pointer = self
                .builder
                .build_load(self.llvm_type(&ty), slot, handler_name)
                .unwrap()
                .into_pointer_value();
            self.builder
                .build_indirect_call(
                    self.llvm_fn_type(params, ret),
                    pointer,
                    &[request.into()],
                    "http_response",
                )
                .unwrap()
        };
        call.try_as_basic_value()
            .basic()
            .ok_or_else(|| "error: HTTP handler must return `HttpResponse`".to_string())
            .map(BasicValueEnum::into_struct_value)
    }

    fn emit_abort_if_negative(
        &self,
        value: IntValue<'ctx>,
        operation: &str,
        block_name: &str,
    ) -> Result<(), String> {
        let current_function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: native operation outside function")?;
        let error_block = self
            .context
            .append_basic_block(current_function, &format!("{block_name}.error"));
        let continue_block = self
            .context
            .append_basic_block(current_function, &format!("{block_name}.ok"));
        let failed = self
            .builder
            .build_int_compare(
                IntPredicate::SLT,
                value,
                value.get_type().const_zero(),
                "native_failed",
            )
            .unwrap();
        self.builder
            .build_conditional_branch(failed, error_block, continue_block)
            .unwrap();

        self.builder.position_at_end(error_block);
        let label = self
            .builder
            .build_global_string_ptr(operation, "native_operation")
            .unwrap();
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let perror = self.declare_libc_fn("perror", &[ptr_type.into()], None);
        self.builder
            .build_call(perror, &[label.as_pointer_value().into()], "")
            .unwrap();
        let exit = self.declare_libc_fn("exit", &[self.context.i32_type().into()], None);
        self.builder
            .build_call(
                exit,
                &[self.context.i32_type().const_int(1, false).into()],
                "",
            )
            .unwrap();
        self.builder.build_unreachable().unwrap();

        self.builder.position_at_end(continue_block);
        Ok(())
    }

    fn emit_http_bind_abort_if_negative(
        &self,
        bind_result: IntValue<'ctx>,
        port: IntValue<'ctx>,
    ) -> Result<(), String> {
        let current_function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: HTTP bind outside function")?;
        let error_block = self
            .context
            .append_basic_block(current_function, "http.bind.error");
        let address_in_use_block = self
            .context
            .append_basic_block(current_function, "http.bind.address_in_use");
        let other_error_block = self
            .context
            .append_basic_block(current_function, "http.bind.other_error");
        let continue_block = self
            .context
            .append_basic_block(current_function, "http.bind.ok");
        let i32_type = self.context.i32_type();
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let failed = self
            .builder
            .build_int_compare(
                IntPredicate::SLT,
                bind_result,
                i32_type.const_zero(),
                "bind_failed",
            )
            .unwrap();
        self.builder
            .build_conditional_branch(failed, error_block, continue_block)
            .unwrap();

        self.builder.position_at_end(error_block);
        let errno_location = self.declare_libc_fn("__errno_location", &[], Some(ptr_type.into()));
        let errno_pointer = self
            .builder
            .build_call(errno_location, &[], "errno_pointer")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        let errno = self
            .builder
            .build_load(i32_type, errno_pointer, "errno")
            .unwrap()
            .into_int_value();
        let address_in_use = self
            .builder
            .build_int_compare(
                IntPredicate::EQ,
                errno,
                i32_type.const_int(98, false),
                "address_in_use",
            )
            .unwrap();
        self.builder
            .build_conditional_branch(address_in_use, address_in_use_block, other_error_block)
            .unwrap();

        self.builder.position_at_end(address_in_use_block);
        let message = self
            .builder
            .build_global_string_ptr(
                "error: http://localhost:%d is already in use\n",
                "http_address_in_use",
            )
            .unwrap();
        let dprintf = self.declare_dprintf();
        self.builder
            .build_call(
                dprintf,
                &[
                    i32_type.const_int(2, false).into(),
                    message.as_pointer_value().into(),
                    port.into(),
                ],
                "",
            )
            .unwrap();
        self.emit_exit_failure();

        self.builder.position_at_end(other_error_block);
        let operation = self
            .builder
            .build_global_string_ptr("bind", "http_bind_operation")
            .unwrap();
        let perror = self.declare_libc_fn("perror", &[ptr_type.into()], None);
        self.builder
            .build_call(perror, &[operation.as_pointer_value().into()], "")
            .unwrap();
        self.emit_exit_failure();

        self.builder.position_at_end(continue_block);
        Ok(())
    }

    fn emit_exit_failure(&self) {
        let i32_type = self.context.i32_type();
        let exit = self.declare_libc_fn("exit", &[i32_type.into()], None);
        self.builder
            .build_call(exit, &[i32_type.const_int(1, false).into()], "")
            .unwrap();
        self.builder.build_unreachable().unwrap();
    }

    fn emit_read_file_sync(&mut self, args: &[Expr]) -> Result<BasicValueEnum<'ctx>, String> {
        if args.len() != 2 {
            return Err(format!(
                "error: `fs.readFileSync` expects 2 arguments (path, encoding), found {}",
                args.len()
            ));
        }
        match &args[1] {
            Expr::StrLit(encoding) if encoding == "utf8" || encoding == "utf-8" => {}
            Expr::StrLit(encoding) => {
                return Err(format!(
                    "error: unsupported encoding `{encoding}`; use `utf8` or `utf-8`"
                ));
            }
            _ => return Err("error: file encoding must be a string literal".to_string()),
        }

        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let i32_type = self.context.i32_type();
        let i64_type = self.context.i64_type();
        let path_value = self.emit_expr(&args[0])?;
        if !path_value.is_pointer_value() {
            return Err("error: `fs.readFileSync` path must be a string".to_string());
        }
        let path = path_value.into_pointer_value();
        let mode = self
            .builder
            .build_global_string_ptr("rb", "file_mode")
            .unwrap();
        let fopen = self.declare_libc_fn(
            "fopen",
            &[ptr_type.into(), ptr_type.into()],
            Some(ptr_type.into()),
        );
        let file = self
            .builder
            .build_call(
                fopen,
                &[path.into(), mode.as_pointer_value().into()],
                "file",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        self.emit_abort_if_null(file, path, "file.open")?;

        let fseek = self.declare_libc_fn(
            "fseek",
            &[ptr_type.into(), i64_type.into(), i32_type.into()],
            Some(i32_type.into()),
        );
        self.builder
            .build_call(
                fseek,
                &[
                    file.into(),
                    i64_type.const_zero().into(),
                    i32_type.const_int(2, false).into(),
                ],
                "",
            )
            .unwrap();

        let ftell = self.declare_libc_fn("ftell", &[ptr_type.into()], Some(i64_type.into()));
        let size = self
            .builder
            .build_call(ftell, &[file.into()], "file_size")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_int_value();

        let rewind = self.declare_libc_fn("rewind", &[ptr_type.into()], None);
        self.builder.build_call(rewind, &[file.into()], "").unwrap();

        let calloc = self.declare_libc_fn(
            "calloc",
            &[i64_type.into(), i64_type.into()],
            Some(ptr_type.into()),
        );
        let allocation_size = self
            .builder
            .build_int_add(size, i64_type.const_int(1, false), "allocation_size")
            .unwrap();
        let buffer = self
            .builder
            .build_call(
                calloc,
                &[allocation_size.into(), i64_type.const_int(1, false).into()],
                "file_content",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        self.emit_abort_if_null(buffer, path, "file.allocate")?;

        let fread = self.declare_libc_fn(
            "fread",
            &[
                ptr_type.into(),
                i64_type.into(),
                i64_type.into(),
                ptr_type.into(),
            ],
            Some(i64_type.into()),
        );
        self.builder
            .build_call(
                fread,
                &[
                    buffer.into(),
                    i64_type.const_int(1, false).into(),
                    size.into(),
                    file.into(),
                ],
                "",
            )
            .unwrap();
        self.emit_close_file(file);

        Ok(buffer.into())
    }

    fn emit_write_file_sync(&mut self, args: &[Expr]) -> Result<BasicValueEnum<'ctx>, String> {
        if !(2..=3).contains(&args.len()) {
            return Err(format!(
                "error: `fs.writeFileSync` expects 2 or 3 arguments (path, data, encoding), found {}",
                args.len()
            ));
        }
        if let Some(encoding) = args.get(2) {
            match encoding {
                Expr::StrLit(encoding) if encoding == "utf8" || encoding == "utf-8" => {}
                Expr::StrLit(encoding) => {
                    return Err(format!(
                        "error: unsupported encoding `{encoding}`; use `utf8` or `utf-8`"
                    ));
                }
                _ => return Err("error: file encoding must be a string literal".to_string()),
            }
        }

        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let i64_type = self.context.i64_type();
        let path_value = self.emit_expr(&args[0])?;
        if !path_value.is_pointer_value() {
            return Err("error: `fs.writeFileSync` path must be a string".to_string());
        }
        let path = path_value.into_pointer_value();
        let data_value = self.emit_expr(&args[1])?;
        if !data_value.is_pointer_value() {
            return Err("error: `fs.writeFileSync` data must be a string".to_string());
        }
        let data = data_value.into_pointer_value();
        let mode = self
            .builder
            .build_global_string_ptr("wb", "file_mode")
            .unwrap();
        let fopen = self.declare_libc_fn(
            "fopen",
            &[ptr_type.into(), ptr_type.into()],
            Some(ptr_type.into()),
        );
        let file = self
            .builder
            .build_call(
                fopen,
                &[path.into(), mode.as_pointer_value().into()],
                "file",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        self.emit_abort_if_null(file, path, "file.open")?;

        let strlen = self.declare_libc_fn("strlen", &[ptr_type.into()], Some(i64_type.into()));
        let size = self
            .builder
            .build_call(strlen, &[data.into()], "data_size")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap();
        let fwrite = self.declare_libc_fn(
            "fwrite",
            &[
                ptr_type.into(),
                i64_type.into(),
                i64_type.into(),
                ptr_type.into(),
            ],
            Some(i64_type.into()),
        );
        self.builder
            .build_call(
                fwrite,
                &[
                    data.into(),
                    i64_type.const_int(1, false).into(),
                    size.into(),
                    file.into(),
                ],
                "",
            )
            .unwrap();
        self.emit_close_file(file);

        Ok(self.context.i32_type().const_zero().into())
    }

    fn emit_close_file(&self, file: PointerValue<'ctx>) {
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let fclose = self.declare_libc_fn(
            "fclose",
            &[ptr_type.into()],
            Some(self.context.i32_type().into()),
        );
        self.builder.build_call(fclose, &[file.into()], "").unwrap();
    }

    fn emit_abort_if_null(
        &self,
        pointer: PointerValue<'ctx>,
        path: PointerValue<'ctx>,
        block_name: &str,
    ) -> Result<(), String> {
        let current_function = self
            .builder
            .get_insert_block()
            .and_then(|block| block.get_parent())
            .ok_or("internal: file operation outside function")?;
        let error_block = self
            .context
            .append_basic_block(current_function, &format!("{block_name}.error"));
        let continue_block = self
            .context
            .append_basic_block(current_function, &format!("{block_name}.ok"));
        let is_null = self.builder.build_is_null(pointer, "is_null").unwrap();
        self.builder
            .build_conditional_branch(is_null, error_block, continue_block)
            .unwrap();

        self.builder.position_at_end(error_block);
        let ptr_type = self.context.ptr_type(inkwell::AddressSpace::default());
        let perror = self.declare_libc_fn("perror", &[ptr_type.into()], None);
        self.builder.build_call(perror, &[path.into()], "").unwrap();
        let exit = self.declare_libc_fn("exit", &[self.context.i32_type().into()], None);
        self.builder
            .build_call(
                exit,
                &[self.context.i32_type().const_int(1, false).into()],
                "",
            )
            .unwrap();
        self.builder.build_unreachable().unwrap();

        self.builder.position_at_end(continue_block);
        Ok(())
    }

    // ── If / else ─────────────────────────────────────────────────────────────

    fn emit_if_stmt(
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
        if then_bb.get_terminator().is_none() {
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
        if else_bb.get_terminator().is_none() {
            self.builder.build_unconditional_branch(merge_bb).unwrap();
        }

        self.builder.position_at_end(merge_bb);
        Ok(())
    }

    fn emit_if_expr(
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

fn transparent_codegen_type(ty: &Type) -> &Type {
    match ty {
        Type::Ref(inner) | Type::MutRef(inner) => transparent_codegen_type(inner),
        _ => ty,
    }
}

/// Public compile function called by main.rs
fn substitute_type(ty: &Type, substitutions: &HashMap<String, Type>) -> Type {
    match ty {
        Type::Generic(name) => substitutions
            .get(name)
            .cloned()
            .unwrap_or_else(|| ty.clone()),
        Type::Array(inner) => Type::Array(Box::new(substitute_type(inner, substitutions))),
        Type::Ref(inner) => Type::Ref(Box::new(substitute_type(inner, substitutions))),
        Type::MutRef(inner) => Type::MutRef(Box::new(substitute_type(inner, substitutions))),
        Type::Optional(inner) => Type::Optional(Box::new(substitute_type(inner, substitutions))),
        Type::Function { params, ret } => Type::Function {
            params: params
                .iter()
                .map(|parameter| substitute_type(parameter, substitutions))
                .collect(),
            ret: Box::new(substitute_type(ret, substitutions)),
        },
        Type::GenericFunction {
            type_params,
            params,
            ret,
        } => Type::GenericFunction {
            type_params: type_params.clone(),
            params: params
                .iter()
                .map(|parameter| substitute_type(parameter, substitutions))
                .collect(),
            ret: Box::new(substitute_type(ret, substitutions)),
        },
        _ => ty.clone(),
    }
}

fn infer_codegen_generics(
    expected: &Type,
    actual: &Type,
    substitutions: &mut HashMap<String, Type>,
) -> Result<(), String> {
    match (expected, actual) {
        (Type::Generic(name), actual) => match substitutions.get(name) {
            Some(existing) if existing != actual => Err(format!(
                "error: conflicting inferred types `{existing}` and `{actual}` for `{name}`"
            )),
            Some(_) => Ok(()),
            None => {
                substitutions.insert(name.clone(), actual.clone());
                Ok(())
            }
        },
        (Type::Array(expected), Type::Array(actual))
        | (Type::Ref(expected), Type::Ref(actual))
        | (Type::MutRef(expected), Type::MutRef(actual))
        | (Type::Optional(expected), Type::Optional(actual)) => {
            infer_codegen_generics(expected, actual, substitutions)
        }
        (
            Type::Function {
                params: expected_params,
                ret: expected_ret,
            },
            Type::Function {
                params: actual_params,
                ret: actual_ret,
            },
        ) => {
            for (expected, actual) in expected_params.iter().zip(actual_params) {
                infer_codegen_generics(expected, actual, substitutions)?;
            }
            infer_codegen_generics(expected_ret, actual_ret, substitutions)
        }
        _ => Ok(()),
    }
}

fn mangle_type(ty: &Type) -> String {
    match ty {
        Type::I32 => "i32".to_string(),
        Type::I64 => "i64".to_string(),
        Type::F32 => "f32".to_string(),
        Type::F64 => "f64".to_string(),
        Type::Bool => "bool".to_string(),
        Type::Str => "string".to_string(),
        Type::Void => "void".to_string(),
        Type::Named(name) | Type::Generic(name) => name
            .chars()
            .map(|character| {
                if character.is_ascii_alphanumeric() {
                    character
                } else {
                    '_'
                }
            })
            .collect(),
        Type::Array(inner) => format!("array_{}", mangle_type(inner)),
        Type::Ref(inner) => format!("ref_{}", mangle_type(inner)),
        Type::MutRef(inner) => format!("mut_ref_{}", mangle_type(inner)),
        Type::Optional(inner) => format!("optional_{}", mangle_type(inner)),
        Type::Function { params, ret } | Type::GenericFunction { params, ret, .. } => format!(
            "fn_{}_to_{}",
            params.iter().map(mangle_type).collect::<Vec<_>>().join("_"),
            mangle_type(ret)
        ),
    }
}

pub fn compile(program: &Program, project_name: &str, output_path: &str) -> Result<(), String> {
    let context = Context::create();
    let codegen = Codegen::new(&context, project_name);
    codegen.compile(program, output_path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use logos::Logos;
    use rsts_core::borrow_checker::BorrowChecker;
    use rsts_core::lexer::Token;
    use rsts_core::parser::Parser;

    #[test]
    fn emits_context_typed_numeric_literals() {
        let source = r#"
            const calculate = (big: i64, small: f32): void => {
                const next: i64 = big + 2;
                const ratio: f32 = small + 2.5;
                console.log(next);
                console.log(ratio);
            };
        "#;
        let tokens = Token::lexer(source).filter_map(Result::ok).collect();
        let program = Parser::new(tokens).parse_program().unwrap();
        let output =
            std::env::temp_dir().join(format!("rsts-typed-numeric-{}", std::process::id()));
        compile(&program, "typed_numeric", output.to_str().unwrap()).unwrap();
        let ir_path = output.with_extension("ll");
        let ir = std::fs::read_to_string(&ir_path).unwrap();
        assert!(ir.contains("add i64"));
        assert!(ir.contains("fadd float"));
        std::fs::remove_file(ir_path).unwrap();
    }

    #[test]
    fn emits_transparent_primitive_borrows() {
        let source = r#"
            const increment = (value: &i32): i32 => value + 1;
            const main = (): void => {
                const value: i32 = 41;
                console.log(increment(&value));
            };
        "#;
        let tokens = Token::lexer(source).filter_map(Result::ok).collect();
        let program = Parser::new(tokens).parse_program().unwrap();
        let output = std::env::temp_dir().join(format!("rsts-borrow-{}", std::process::id()));
        compile(&program, "borrow", output.to_str().unwrap()).unwrap();
        let ir_path = output.with_extension("ll");
        let ir = std::fs::read_to_string(&ir_path).unwrap();
        assert!(ir.contains("define i32 @increment(i32"));
        std::fs::remove_file(ir_path).unwrap();
    }

    #[test]
    fn emits_runtime_string_concatenation() {
        let source = r#"
            export const greetingWithConcatenation = (name: &string): void => {
                console.log("Hello, " + name);
            };
        "#;
        let tokens = Token::lexer(source).filter_map(Result::ok).collect();
        let program = Parser::new(tokens).parse_program().unwrap();
        let mut checker = BorrowChecker::new();
        assert_eq!(checker.check_program(&program), Vec::<String>::new());

        let output = std::env::temp_dir().join(format!("rsts-concat-test-{}", std::process::id()));
        compile(&program, "concat_test", output.to_str().unwrap()).unwrap();
        let ir_path = output.with_extension("ll");
        let ir = std::fs::read_to_string(&ir_path).unwrap();
        assert!(ir.contains("@strlen"));
        assert!(ir.contains("@strcpy"));
        assert!(ir.contains("@strcat"));
        std::fs::remove_file(ir_path).unwrap();
    }

    #[test]
    fn emits_runtime_string_for_template_literal() {
        let source = r#"
            const greet = (name: &string): void => {
                console.log(`Hello, ${name}`);
            };
        "#;
        let tokens = Token::lexer(source).filter_map(Result::ok).collect();
        let program = Parser::new(tokens).parse_program().unwrap();
        let mut checker = BorrowChecker::new();
        assert_eq!(checker.check_program(&program), Vec::<String>::new());

        let output =
            std::env::temp_dir().join(format!("rsts-template-test-{}", std::process::id()));
        compile(&program, "template_test", output.to_str().unwrap()).unwrap();
        let ir_path = output.with_extension("ll");
        let ir = std::fs::read_to_string(&ir_path).unwrap();
        assert!(ir.contains("@snprintf"));
        assert!(ir.contains("@calloc"));
        std::fs::remove_file(ir_path).unwrap();
    }

    #[test]
    fn emits_indirect_call_for_arrow_function_value() {
        let source = r#"
            const main = (): void => {
                const factor: i32 = 2;
                const double: (i32) => i32 = (value: i32): i32 => value * factor;
                const result: i32 = double(21);
                console.log(result);
            };
        "#;
        let tokens = Token::lexer(source).filter_map(Result::ok).collect();
        let program = Parser::new(tokens).parse_program().unwrap();
        let mut checker = BorrowChecker::new();
        assert_eq!(checker.check_program(&program), Vec::<String>::new());

        let output = std::env::temp_dir().join(format!("rsts-arrow-test-{}", std::process::id()));
        compile(&program, "arrow_test", output.to_str().unwrap()).unwrap();
        let ir_path = output.with_extension("ll");
        let ir = std::fs::read_to_string(&ir_path).unwrap();
        assert!(ir.contains("__rsts_arrow_0"));
        assert!(ir.contains("closure_environment"));
        assert!(ir.contains("call i32 %"));
        std::fs::remove_file(ir_path).unwrap();
    }

    #[test]
    fn monomorphizes_explicit_and_inferred_generic_calls() {
        let source = r#"
            const identity = <T>(value: T): T => value;

            const main = (): void => {
                const number: i32 = identity<i32>(42);
                const message: string = identity("rsts");
                console.log(number);
                console.log(message);
            };
        "#;
        let tokens = Token::lexer(source).filter_map(Result::ok).collect();
        let program = Parser::new(tokens).parse_program().unwrap();
        let mut checker = BorrowChecker::new();
        assert_eq!(checker.check_program(&program), Vec::<String>::new());

        let output =
            std::env::temp_dir().join(format!("rsts-generics-test-{}", std::process::id()));
        compile(&program, "generics_test", output.to_str().unwrap()).unwrap();
        let ir_path = output.with_extension("ll");
        let ir = std::fs::read_to_string(&ir_path).unwrap();
        assert!(ir.contains("@identity.__rsts_generic.i32"));
        assert!(ir.contains("@identity.__rsts_generic.string"));
        assert_eq!(
            ir.matches("define i32 @identity.__rsts_generic.i32")
                .count(),
            1
        );
        assert_eq!(
            ir.matches("define ptr @identity.__rsts_generic.string")
                .count(),
            1
        );
        std::fs::remove_file(ir_path).unwrap();
    }

    #[test]
    fn emits_native_file_operations_for_node_compatible_fs_methods() {
        let source = r#"
            __rsts_fs_writeFileSync("message.txt", "hello", "utf8");
            const message: string = __rsts_fs_readFileSync("message.txt", "utf8");
            console.log(message);
        "#;
        let tokens = Token::lexer(source).filter_map(Result::ok).collect();
        let program = Parser::new(tokens).parse_program().unwrap();
        let mut checker = BorrowChecker::new();
        assert_eq!(checker.check_program(&program), Vec::<String>::new());

        let output = std::env::temp_dir().join(format!("rsts-fs-test-{}", std::process::id()));
        compile(&program, "fs_test", output.to_str().unwrap()).unwrap();
        let ir_path = output.with_extension("ll");
        let ir = std::fs::read_to_string(&ir_path).unwrap();
        assert!(ir.contains("@fopen"));
        assert!(ir.contains("@fwrite"));
        assert!(ir.contains("@fread"));
        assert!(ir.contains("@fclose"));
        std::fs::remove_file(ir_path).unwrap();
    }

    #[test]
    fn emits_modulo_and_exponentiation_for_integers_and_floats() {
        let source = r#"
            const integerModulo = (left: i32, right: i32): i32 => left % right;
            const integerPower = (base: i32, exponent: i32): i32 => base ** exponent;
            const floatModulo = (left: f64, right: f64): f64 => left % right;
            const floatPower = (base: f64, exponent: f64): f64 => base ** exponent;
        "#;
        let tokens = Token::lexer(source).filter_map(Result::ok).collect();
        let program = Parser::new(tokens).parse_program().unwrap();
        let mut checker = BorrowChecker::new();
        assert_eq!(checker.check_program(&program), Vec::<String>::new());

        let output =
            std::env::temp_dir().join(format!("rsts-operators-test-{}", std::process::id()));
        compile(&program, "operators_test", output.to_str().unwrap()).unwrap();
        let ir_path = output.with_extension("ll");
        let ir = std::fs::read_to_string(&ir_path).unwrap();
        assert!(ir.contains("srem i32"));
        assert!(ir.contains("frem double"));
        assert!(ir.contains("@__rsts_pow_i32"));
        assert!(ir.contains("@llvm.pow.f64"));
        std::fs::remove_file(ir_path).unwrap();
    }

    #[test]
    fn emits_modulo_and_power_assignments() {
        let source = r#"
            const main = (): void => {
                let value: i32 = 10;
                value %= 4;
                value **= 3;
                console.log(value);
            };
        "#;
        let tokens = Token::lexer(source).filter_map(Result::ok).collect();
        let program = Parser::new(tokens).parse_program().unwrap();
        let mut checker = BorrowChecker::new();
        assert_eq!(checker.check_program(&program), Vec::<String>::new());

        let output = std::env::temp_dir().join(format!(
            "rsts-compound-operators-test-{}",
            std::process::id()
        ));
        compile(
            &program,
            "compound_operators_test",
            output.to_str().unwrap(),
        )
        .unwrap();
        let ir_path = output.with_extension("ll");
        let ir = std::fs::read_to_string(&ir_path).unwrap();
        assert!(ir.contains("@__rsts_pow_i32"));
        std::fs::remove_file(ir_path).unwrap();
    }

    #[test]
    fn emits_short_circuit_logical_assignments() {
        let source = r#"
            const main = (): void => {
                let enabled: bool = true;
                enabled &&= false;
                enabled ||= true;
                let name: string? = null;
                name ??= "guest";
                console.log(enabled);
                console.log(name ?? "missing");
            };
        "#;
        let tokens = Token::lexer(source).filter_map(Result::ok).collect();
        let program = Parser::new(tokens).parse_program().unwrap();
        let mut checker = BorrowChecker::new();
        assert_eq!(checker.check_program(&program), Vec::<String>::new());

        let output = std::env::temp_dir().join(format!(
            "rsts-logical-assignments-test-{}",
            std::process::id()
        ));
        compile(
            &program,
            "logical_assignments_test",
            output.to_str().unwrap(),
        )
        .unwrap();
        let ir_path = output.with_extension("ll");
        let ir = std::fs::read_to_string(&ir_path).unwrap();
        assert!(ir.contains("logical.assign"));
        assert!(ir.contains("logical.continue"));
        assert!(ir.contains("is_null"));
        std::fs::remove_file(ir_path).unwrap();
    }

    #[test]
    fn emits_native_http_router_calls() {
        let source = r#"
            const handler = (request: &HttpRequest): HttpResponse => {
                return { status: 200, body: '{ "status": "ok" }' };
            };
            const app: HttpRouter = __rsts_http_createRouter();
            app.cors({
                origin: ["http://localhost:5173"],
                methods: ["GET", "OPTIONS"],
                allowedHeaders: ["Content-Type"],
                exposedHeaders: [],
                credentials: false,
                maxAge: 3600
            });
            app.get("/health", handler);
            app.options("/health", handler);
            app.listen(3000);
        "#;
        let tokens = Token::lexer(source).filter_map(Result::ok).collect();
        let program = Parser::new(tokens).parse_program().unwrap();
        let mut checker = BorrowChecker::new();
        assert_eq!(checker.check_program(&program), Vec::<String>::new());

        let output = std::env::temp_dir().join(format!("rsts-http-test-{}", std::process::id()));
        compile(&program, "http_test", output.to_str().unwrap()).unwrap();
        let ir_path = output.with_extension("ll");
        let ir = std::fs::read_to_string(&ir_path).unwrap();
        assert!(ir.contains("@rsts_http_router_new"));
        assert!(ir.contains("@rsts_http_router_cors"));
        assert!(ir.contains("@rsts_http_router_get"));
        assert!(ir.contains("@rsts_http_router_options"));
        assert!(ir.contains("@rsts_http_router_listen"));
        assert!(ir.contains("@__rsts_http_callback_handler"));
        std::fs::remove_file(ir_path).unwrap();
    }

    #[test]
    fn emits_native_typescript_array_methods() {
        let source = r#"
            const main = (): void => {
                let values: i32[] = [1, 2, 3];
                values.push(4);
                values.unshift(0);
                console.log(values.includes(2));
                const part: i32[] = values.slice(1, 3);
                const combined: i32[] = values.concat(part);
                values.reverse();
                values.fill(7, 0, 1);
                values.copyWithin(1, 2, 3);
                const reversed: i32[] = values.toReversed();
                const replaced: i32[] = values.with(0, 9);
                const words: string[] = ["rsts", "arrays"];
                console.log(words.join(" "));
            };
        "#;
        let tokens = Token::lexer(source).filter_map(Result::ok).collect();
        let program = Parser::new(tokens).parse_program().unwrap();
        let mut checker = BorrowChecker::new();
        assert_eq!(checker.check_program(&program), Vec::<String>::new());

        let output =
            std::env::temp_dir().join(format!("rsts-array-methods-{}", std::process::id()));
        compile(&program, "array_methods_test", output.to_str().unwrap()).unwrap();
        let ir_path = output.with_extension("ll");
        let ir = std::fs::read_to_string(&ir_path).unwrap();
        for symbol in [
            "rsts_array_push",
            "rsts_array_unshift",
            "rsts_array_index_of",
            "rsts_array_slice",
            "rsts_array_concat",
            "rsts_array_reverse",
            "rsts_array_fill",
            "rsts_array_copy_within",
            "rsts_array_with",
            "rsts_array_join",
        ] {
            assert!(ir.contains(symbol), "missing native call `{symbol}`");
        }
        std::fs::remove_file(ir_path).unwrap();
    }
}
