//! Shared code-generation lifecycle, scopes, LLVM types, and functions.

use super::*;
use rsts_core::ast::ExprKind;
use rsts_core::ast::StmtKind;
use rsts_core::async_types::{
    owned_copy_array_frame_method, owned_string_array_frame_method, owned_string_frame_method,
    static_string_array_frame_literal,
};
use rsts_core::span::Span;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AsyncLocalStorage {
    None,
    OwnedString,
    TrackedString,
    CopyArray,
    StaticStringArray,
    OwnedStringArray,
    TrackedCopyArray,
    TrackedStringArray,
    StaticObject,
}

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
                        decorators: Vec::new(),
                        span: Span::DUMMY,
                    },
                    Field {
                        name: "path".to_string(),
                        ty: Type::Str,
                        readonly: false,
                        optional: false,
                        decorators: Vec::new(),
                        span: Span::DUMMY,
                    },
                    Field {
                        name: "body".to_string(),
                        ty: Type::Str,
                        readonly: false,
                        optional: false,
                        decorators: Vec::new(),
                        span: Span::DUMMY,
                    },
                    Field {
                        name: "params".to_string(),
                        ty: Type::Str,
                        readonly: false,
                        optional: false,
                        decorators: Vec::new(),
                        span: Span::DUMMY,
                    },
                    Field {
                        name: "query".to_string(),
                        ty: Type::Str,
                        readonly: false,
                        optional: false,
                        decorators: Vec::new(),
                        span: Span::DUMMY,
                    },
                    Field {
                        name: "headers".to_string(),
                        ty: Type::Str,
                        readonly: false,
                        optional: false,
                        decorators: Vec::new(),
                        span: Span::DUMMY,
                    },
                    Field {
                        name: "cookies".to_string(),
                        ty: Type::Str,
                        readonly: false,
                        optional: false,
                        decorators: Vec::new(),
                        span: Span::DUMMY,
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
                        decorators: Vec::new(),
                        span: Span::DUMMY,
                    },
                    Field {
                        name: "body".to_string(),
                        ty: Type::Str,
                        readonly: false,
                        optional: false,
                        decorators: Vec::new(),
                        span: Span::DUMMY,
                    },
                    Field {
                        name: "cookies".to_string(),
                        ty: Type::Str,
                        readonly: false,
                        optional: false,
                        decorators: Vec::new(),
                        span: Span::DUMMY,
                    },
                ],
            ),
            (
                "HttpError".to_string(),
                vec![
                    Field {
                        name: "status".to_string(),
                        ty: Type::I32,
                        readonly: true,
                        optional: false,
                        decorators: Vec::new(),
                        span: Span::DUMMY,
                    },
                    Field {
                        name: "error".to_string(),
                        ty: Type::Str,
                        readonly: true,
                        optional: false,
                        decorators: Vec::new(),
                        span: Span::DUMMY,
                    },
                    Field {
                        name: "message".to_string(),
                        ty: Type::Str,
                        readonly: true,
                        optional: false,
                        decorators: Vec::new(),
                        span: Span::DUMMY,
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
                        decorators: Vec::new(),
                        span: Span::DUMMY,
                    },
                    Field {
                        name: "methods".to_string(),
                        ty: Type::Array(Box::new(Type::Str)),
                        readonly: false,
                        optional: false,
                        decorators: Vec::new(),
                        span: Span::DUMMY,
                    },
                    Field {
                        name: "allowedHeaders".to_string(),
                        ty: Type::Array(Box::new(Type::Str)),
                        readonly: false,
                        optional: false,
                        decorators: Vec::new(),
                        span: Span::DUMMY,
                    },
                    Field {
                        name: "exposedHeaders".to_string(),
                        ty: Type::Array(Box::new(Type::Str)),
                        readonly: false,
                        optional: false,
                        decorators: Vec::new(),
                        span: Span::DUMMY,
                    },
                    Field {
                        name: "credentials".to_string(),
                        ty: Type::Bool,
                        readonly: false,
                        optional: false,
                        decorators: Vec::new(),
                        span: Span::DUMMY,
                    },
                    Field {
                        name: "maxAge".to_string(),
                        ty: Type::I32,
                        readonly: false,
                        optional: false,
                        decorators: Vec::new(),
                        span: Span::DUMMY,
                    },
                ],
            ),
        ]);
        let mut interfaces = interfaces;
        interfaces.insert(
            "ValidationIssue".to_string(),
            vec![
                Field {
                    name: "target".to_string(),
                    ty: Type::Str,
                    readonly: true,
                    optional: false,
                    decorators: Vec::new(),
                    span: Span::DUMMY,
                },
                Field {
                    name: "validator".to_string(),
                    ty: Type::Str,
                    readonly: true,
                    optional: false,
                    decorators: Vec::new(),
                    span: Span::DUMMY,
                },
                Field {
                    name: "message".to_string(),
                    ty: Type::Str,
                    readonly: true,
                    optional: false,
                    decorators: Vec::new(),
                    span: Span::DUMMY,
                },
            ],
        );
        interfaces.insert(
            "ValidationError".to_string(),
            vec![
                Field {
                    name: "name".to_string(),
                    ty: Type::Str,
                    readonly: true,
                    optional: false,
                    decorators: Vec::new(),
                    span: Span::DUMMY,
                },
                Field {
                    name: "message".to_string(),
                    ty: Type::Str,
                    readonly: true,
                    optional: false,
                    decorators: Vec::new(),
                    span: Span::DUMMY,
                },
                Field {
                    name: "issues".to_string(),
                    ty: Type::Readonly(Box::new(Type::Array(Box::new(Type::Named(
                        "ValidationIssue".to_string(),
                    ))))),
                    readonly: true,
                    optional: false,
                    decorators: Vec::new(),
                    span: Span::DUMMY,
                },
            ],
        );
        for interface in rsts_core::cli::option_interfaces() {
            interfaces.insert(interface.name.to_string(), interface.fields);
        }
        interfaces.extend(rsts_core::async_types::error_interfaces());
        Self {
            context,
            module,
            builder: context.create_builder(),
            vars: vec![HashMap::new()],
            var_concrete_types: vec![HashMap::new()],
            non_zero_vars: vec![HashSet::new()],
            fns: HashMap::new(),
            fn_signatures: HashMap::new(),
            fn_param_metadata: HashMap::new(),
            generic_fns: HashMap::new(),
            generic_specializations: HashMap::new(),
            type_substitutions: Vec::new(),
            return_types: Vec::new(),
            async_results: Vec::new(),
            async_frame_slots: Vec::new(),
            async_frame_string_ownership: Vec::new(),
            async_frame_tracked_copy_arrays: Vec::new(),
            async_frame_string_array_ownership: Vec::new(),
            type_aliases: HashMap::new(),
            interfaces,
            enums: HashMap::new(),
            arrow_fn_count: 0,
            main_block: None,
            validation_depth: 0,
            loop_stack: Vec::new(),
            finally_scopes: Vec::new(),
            validation_cleanup_scopes: Vec::new(),
            optimized: optimize,
            env_startup: None,
            env_var_types: HashMap::new(),
            env_validation_mode: false,
            validation_target_path: Vec::new(),
            topic_values: Vec::new(),
        }
    }

    pub fn set_env_schema(&mut self, schema: &rsts_core::env::EnvSchema) {
        self.set_env_schema_with_init(
            schema,
            super::EnvInit::File {
                path: schema.env_file.clone(),
            },
        );
    }

    pub fn set_sealed_env_schema(
        &mut self,
        schema: &rsts_core::env::EnvSchema,
        sealed: &super::SealedEnvMetadata,
    ) {
        self.set_env_schema_with_init(
            schema,
            super::EnvInit::Sealed {
                project_name: sealed.project_name.clone(),
                fingerprint: sealed.fingerprint.clone(),
            },
        );
    }

    fn set_env_schema_with_init(
        &mut self,
        schema: &rsts_core::env::EnvSchema,
        init: super::EnvInit,
    ) {
        self.env_var_types = schema
            .vars
            .iter()
            .map(|var| (var.name.clone(), var.declared_type.clone()))
            .collect();
        self.env_startup = Some(super::EnvStartup {
            init,
            vars: schema
                .vars
                .iter()
                .map(|var| super::EnvStartupVar {
                    name: var.name.clone(),
                    ty: var.declared_type.clone(),
                    message: var.type_message.clone(),
                    decorators: var.decorators.clone(),
                })
                .collect(),
        });
    }

    // ── Scope helpers ─────────────────────────────────────────────────────────

    pub(super) fn push_scope(&mut self) {
        self.vars.push(HashMap::new());
        self.var_concrete_types.push(HashMap::new());
        self.non_zero_vars.push(HashSet::new());
    }
    pub(super) fn pop_scope(&mut self) {
        self.vars.pop();
        self.var_concrete_types.pop();
        self.non_zero_vars.pop();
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

    pub(super) fn async_frame_slot(&self, name: &str) -> Option<(PointerValue<'ctx>, Type)> {
        self.async_frame_slots
            .last()
            .and_then(|slots| slots.get(name))
            .cloned()
    }

    pub(super) fn async_frame_string_ownership(&self, name: &str) -> Option<PointerValue<'ctx>> {
        self.async_frame_string_ownership
            .last()
            .and_then(|slots| slots.get(name))
            .copied()
    }

    pub(super) fn async_frame_tracks_copy_array(&self, name: &str) -> bool {
        self.async_frame_tracked_copy_arrays
            .last()
            .is_some_and(|arrays| arrays.contains(name))
    }

    pub(super) fn async_frame_string_array_ownership(
        &self,
        name: &str,
    ) -> Option<PointerValue<'ctx>> {
        self.async_frame_string_array_ownership
            .last()
            .and_then(|slots| slots.get(name))
            .copied()
    }

    pub(super) fn async_owned_string_expression(&self, expression: &Expr) -> bool {
        let ExprKind::MethodCall { object, method, .. } = expression.kind() else {
            return false;
        };
        owned_string_frame_method(method)
            && self
                .expr_type_hint(object)
                .is_some_and(|ty| matches!(transparent_codegen_type(&ty), Type::Str))
    }

    pub(super) fn async_owned_copy_array_expression(&self, expression: &Expr) -> bool {
        matches!(expression.kind(), ExprKind::ArrayLit(_))
            || matches!(
                expression.kind(),
                ExprKind::MethodCall { method, .. } if owned_copy_array_frame_method(method)
            )
    }

    fn async_owned_string_array_expression(&self, expression: &Expr) -> bool {
        matches!(
            expression.kind(),
            ExprKind::MethodCall { object, method, .. }
                if owned_string_array_frame_method(method)
                    && self.expr_type_hint(object).is_some_and(|ty| {
                        matches!(transparent_codegen_type(&ty), Type::Str | Type::Regex)
                    })
        )
    }

    pub(super) fn async_string_array_ownership_mode(&self, expression: &Expr) -> Option<u64> {
        if static_string_array_frame_literal(expression) {
            Some(1)
        } else if self.async_owned_string_array_expression(expression) {
            Some(2)
        } else {
            None
        }
    }

    fn async_static_object_expression(&self, ty: &Type, expression: &Expr) -> bool {
        let ExprKind::ObjectLit(values) = expression.kind() else {
            return false;
        };
        self.async_object_fields(ty).is_some_and(|fields| {
            fields.iter().all(|field| {
                if field.optional {
                    return false;
                }
                let Some((_, value)) = values.iter().find(|(name, _)| name == &field.name) else {
                    return false;
                };
                let field_type = self.resolve_type(&field_storage_type(field));
                field_type.is_copy()
                    || matches!(transparent_codegen_type(&field_type), Type::Str)
                        && matches!(value.kind(), ExprKind::StrLit(_))
                    || async_string_array(&field_type) && static_string_array_frame_literal(value)
            })
        })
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

    pub(super) fn clear_concrete_type(&mut self, name: &str) {
        for scope in self.var_concrete_types.iter_mut().rev() {
            if scope.remove(name).is_some() {
                return;
            }
        }
    }

    pub(super) fn store_non_zero_var(&mut self, name: &str) {
        if let Some(scope) = self.non_zero_vars.last_mut() {
            scope.insert(name.to_string());
        }
    }

    pub(super) fn load_non_zero_var(&self, name: &str) -> bool {
        self.non_zero_vars
            .iter()
            .rev()
            .any(|scope| scope.contains(name))
    }

    pub(super) fn lit_underlying_type(&self, expr: &Box<Expr>) -> Type {
        match expr.as_ref().kind() {
            ExprKind::StrLit(_) => Type::Str,
            ExprKind::RegexLit { .. } => Type::Regex,
            ExprKind::IntLit(_) => Type::I32,
            ExprKind::UIntLit(_) => Type::U128,
            ExprKind::FloatLit(_) => Type::F64,
            ExprKind::BoolLit(_) => Type::Bool,
            ExprKind::Null => Type::Never,
            _ => Type::Never,
        }
    }

    fn type_query_underlying_type(&self, expr: &Box<Expr>) -> Type {
        // typeof expr at the type level (type T = typeof someVar) resolves
        // to the static type of the expression. Fallback to Str for runtime typeof.
        match expr.as_ref().kind() {
            ExprKind::Ident(name) => self.load_var(name).map(|(_, ty)| ty).unwrap_or(Type::Str),
            _ => Type::Str,
        }
    }

    // ── Tagged union helpers ──────────────────────────────────────────────────

    /// Create the LLVM struct type for a tagged union.
    ///
    /// LLVM spells the tag byte as `i8`; it is used as an unsigned internal
    /// tag.  The payload field uses the largest variant type so LLVM inserts
    /// the right padding/alignment for every variant stored in this union.
    pub(super) fn union_llvm_type(&self, variants: &[Type]) -> StructType<'ctx> {
        self.context.struct_type(
            &[
                self.context.i8_type().into(),
                self.union_payload_type(variants).into(),
            ],
            false,
        )
    }

    fn union_payload_type(&self, variants: &[Type]) -> BasicTypeEnum<'ctx> {
        let largest = variants
            .iter()
            .max_by_key(|variant| self.type_layout(variant).0)
            .unwrap_or(&Type::I128);
        self.llvm_type(largest)
    }

    /// Compute the variant tag index for a concrete type inside a union.
    pub(super) fn union_variant_index(variants: &[Type], variant: &Type) -> u8 {
        variants.iter().position(|v| v == variant).unwrap_or(0) as u8
    }

    /// Store a variant value into a tagged union at the given pointer.
    pub(super) fn store_union_variant(
        &self,
        variants: &[Type],
        union_ptr: PointerValue<'ctx>,
        variant_index: u8,
        value: BasicValueEnum<'ctx>,
    ) -> Result<(), String> {
        let union_ty = self.union_llvm_type(variants);

        // Store tag byte
        let tag_ptr = self
            .builder
            .build_struct_gep(union_ty, union_ptr, 0, "union.tag")
            .map_err(|e| format!("union tag gep: {e}"))?;
        self.builder
            .build_store(
                tag_ptr,
                self.context
                    .i8_type()
                    .const_int(variant_index as u64, false),
            )
            .map_err(|e| format!("union tag store: {e}"))?;

        // Store payload: GEP to byte array, pointer-cast to variant type, then store
        let payload_ptr = self
            .builder
            .build_struct_gep(union_ty, union_ptr, 1, "union.payload")
            .map_err(|e| format!("union payload gep: {e}"))?;

        let value_llvm_ty = value.get_type();
        let value_ptr_ty = basic_type_to_ptr_type(value_llvm_ty);
        let cast_payload = self
            .builder
            .build_pointer_cast(payload_ptr, value_ptr_ty, "union.payload.cast")
            .map_err(|e| format!("union payload cast: {e}"))?;
        self.builder
            .build_store(cast_payload, value)
            .map_err(|e| format!("union payload store: {e}"))?;

        Ok(())
    }

    pub(super) fn build_union_value(
        &mut self,
        variants: &[Type],
        expr: &Expr,
        name: &str,
    ) -> Result<(BasicValueEnum<'ctx>, Type), String> {
        let union_ty = self.union_llvm_type(variants);
        let alloca = self.builder.build_alloca(union_ty, name).unwrap();
        let concrete = self.union_variant_for_expr(expr, variants);
        let tag = Self::union_variant_index(variants, &concrete);
        let value = self.emit_expr_as(expr, &concrete)?;
        self.store_union_variant(variants, alloca, tag, value)?;
        let union_value = self
            .builder
            .build_load(union_ty, alloca, name)
            .map_err(|error| error.to_string())?;
        Ok((union_value, concrete))
    }

    /// Extract the payload of a tagged union as the given variant type.
    pub(super) fn load_union_payload(
        &self,
        variants: &[Type],
        union_ptr: PointerValue<'ctx>,
        variant_ty: &Type,
        name: &str,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let union_ty = self.union_llvm_type(variants);
        let variant_llvm_ty = self.llvm_type(variant_ty);

        let payload_ptr = self
            .builder
            .build_struct_gep(union_ty, union_ptr, 1, "union.payload")
            .map_err(|e| format!("union payload gep: {e}"))?;

        let value_ptr_ty = basic_type_to_ptr_type(variant_llvm_ty);
        let cast_payload = self
            .builder
            .build_pointer_cast(payload_ptr, value_ptr_ty, "union.payload.cast")
            .map_err(|e| format!("union payload cast: {e}"))?;

        self.builder
            .build_load(variant_llvm_ty, cast_payload, name)
            .map_err(|e| format!("union payload load: {e}"))
    }

    /// Load only the tag byte from a tagged union.
    pub(super) fn load_union_tag(
        &self,
        variants: &[Type],
        union_ptr: PointerValue<'ctx>,
    ) -> Result<IntValue<'ctx>, String> {
        let union_ty = self.union_llvm_type(variants);
        let tag_ptr = self
            .builder
            .build_struct_gep(union_ty, union_ptr, 0, "union.tag")
            .map_err(|e| format!("union tag gep: {e}"))?;
        self.builder
            .build_load(self.context.i8_type(), tag_ptr, "union.tag.value")
            .map(|v| v.into_int_value())
            .map_err(|e| format!("union tag load: {e}"))
    }

    /// Map a variant index to its type string for `typeof`.
    pub(super) fn type_string_for_variant(variant: &Type) -> &'static str {
        match transparent_codegen_type(variant) {
            Type::Str => "string",
            Type::Regex => "object",
            Type::Bool => "boolean",
            Type::Char => "char",
            Type::I8 => "i8",
            Type::I16 => "i16",
            Type::I32 => "i32",
            Type::I64 => "i64",
            Type::I128 => "i128",
            Type::Isize => "isize",
            Type::U8 => "u8",
            Type::U16 => "u16",
            Type::U32 => "u32",
            Type::U64 => "u64",
            Type::U128 => "u128",
            Type::Usize => "usize",
            Type::F32 => "f32",
            Type::F64 => "f64",
            Type::F128 => "f128",
            Type::Void => "void",
            Type::Unknown => "unknown",
            Type::Never => "never",
            Type::Optional(_) => "object",
            Type::Array(_) => "object",
            Type::Object(_) => "object",
            Type::Function { .. } | Type::GenericFunction { .. } => "function",
            _ => "unknown",
        }
    }

    /// Emit a runtime switch on the union tag to return the type string.
    pub(super) fn emit_union_typeof(
        &self,
        union_ptr: PointerValue<'ctx>,
        variants: &[Type],
        fn_val: FunctionValue<'ctx>,
    ) -> Result<BasicValueEnum<'ctx>, String> {
        let tag = self.load_union_tag(variants, union_ptr)?;
        let ptr_ty = self.context.ptr_type(inkwell::AddressSpace::default());
        let i8_ty = self.context.i8_type();

        // Alloca to hold the result string pointer
        let result_alloca = self.builder.build_alloca(ptr_ty, "typeof.result").unwrap();
        let unknown_str = self
            .builder
            .build_global_string_ptr("unknown", "typeof.default")
            .unwrap();
        self.builder
            .build_store(result_alloca, unknown_str.as_pointer_value())
            .unwrap();

        let merge_bb = self.context.append_basic_block(fn_val, "typeof.merge");
        let mut cmp_prev = self.context.append_basic_block(fn_val, "typeof.cmp.0");
        self.builder.build_unconditional_branch(cmp_prev).unwrap();

        for i in 0..variants.len() {
            let store_bb = self
                .context
                .append_basic_block(fn_val, &format!("typeof.set.{}", i));

            let cmp_next = if i < variants.len() - 1 {
                self.context
                    .append_basic_block(fn_val, &format!("typeof.cmp.{}", i + 1))
            } else {
                merge_bb // last: miss → merge (uses default "unknown")
            };

            // Comparison block: tag == i?
            self.builder.position_at_end(cmp_prev);
            let cmp_val = self
                .builder
                .build_int_compare(
                    IntPredicate::EQ,
                    tag,
                    i8_ty.const_int(i as u64, false),
                    &format!("typeof.eq.{}", i),
                )
                .unwrap();
            self.builder
                .build_conditional_branch(cmp_val, store_bb, cmp_next)
                .unwrap();

            // Store block: put type string into alloca, go to merge
            self.builder.position_at_end(store_bb);
            let str_val = self
                .builder
                .build_global_string_ptr(
                    Self::type_string_for_variant(&variants[i]),
                    &format!("typeof.str.{}", i),
                )
                .unwrap();
            self.builder
                .build_store(result_alloca, str_val.as_pointer_value())
                .unwrap();
            self.builder.build_unconditional_branch(merge_bb).unwrap();

            cmp_prev = cmp_next;
        }

        self.builder.position_at_end(merge_bb);
        self.builder
            .build_load(ptr_ty, result_alloca, "typeof.result.load")
            .map(|v| v.into())
            .map_err(|e| format!("typeof result load: {e}"))
    }

    // ── LLVM type helpers ─────────────────────────────────────────────────────

    pub(super) fn usize_type(&self) -> IntType<'ctx> {
        // The current backend already targets the host process and uses a
        // 64-bit pointer ABI in generated layouts. Keep the pointer-sized
        // integer behind one helper so target-data based sizing can replace it
        // without touching every array/string path.
        self.context.i64_type()
    }

    pub(super) fn heap_alloc(
        &self,
        ty: BasicTypeEnum<'ctx>,
        name: &str,
    ) -> Result<PointerValue<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let size = ty
            .size_of()
            .ok_or_else(|| format!("error: `{name}` has no native allocation size"))?;
        let malloc =
            self.declare_libc_fn("malloc", &[self.usize_type().into()], Some(pointer.into()));
        Ok(self
            .builder
            .build_call(malloc, &[size.into()], name)
            .map_err(|error| error.to_string())?
            .try_as_basic_value()
            .basic()
            .ok_or_else(|| format!("internal: `{name}` allocation returned no value"))?
            .into_pointer_value())
    }

    pub(super) fn llvm_type(&self, ty: &Type) -> BasicTypeEnum<'ctx> {
        let resolved = self.resolve_type(ty);
        if &resolved != ty {
            return self.llvm_type(&resolved);
        }
        match ty {
            Type::Infer => unreachable!("contextual type reached LLVM code generation"),
            Type::I8 => self.context.i8_type().into(),
            Type::I16 => self.context.i16_type().into(),
            Type::I32 => self.context.i32_type().into(),
            Type::I64 => self.context.i64_type().into(),
            Type::I128 => self.context.i128_type().into(),
            Type::Isize => self.usize_type().into(),
            Type::U8 => self.context.i8_type().into(),
            Type::U16 => self.context.i16_type().into(),
            Type::U32 => self.context.i32_type().into(),
            Type::U64 => self.context.i64_type().into(),
            Type::U128 => self.context.i128_type().into(),
            Type::Usize => self.usize_type().into(),
            Type::F32 => self.context.f32_type().into(),
            Type::F64 => self.context.f64_type().into(),
            Type::F128 => self.context.f128_type().into(),
            Type::Bool => self.context.bool_type().into(),
            // A Unicode scalar value fits in 32 bits, like Rust's `char`.
            Type::Char => self.context.i32_type().into(),
            Type::Apply { name, args } if name == "Promise" && args.len() == 1 => self
                .context
                .ptr_type(inkwell::AddressSpace::default())
                .into(),
            Type::Array(_) => self
                .context
                .struct_type(
                    &[
                        self.context
                            .ptr_type(inkwell::AddressSpace::default())
                            .into(),
                        self.usize_type().into(),
                        self.usize_type().into(),
                    ],
                    false,
                )
                .into(),
            Type::Tuple(elements) => self
                .context
                .struct_type(
                    &elements
                        .iter()
                        .map(|element| self.llvm_type(element))
                        .collect::<Vec<_>>(),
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
            Type::Ref(inner) | Type::MutRef(inner) | Type::Readonly(inner) => self.llvm_type(inner),
            Type::Apply { name, .. } if name == "HttpReply" || name == "__HttpReplyStatus" => self
                .context
                .ptr_type(inkwell::AddressSpace::default())
                .into(),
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
            Type::Str | Type::Regex | Type::Optional(_) | Type::Generic(_) => self
                .context
                .ptr_type(inkwell::AddressSpace::default())
                .into(),
            // A dynamic map or set is an opaque runtime handle (a single pointer).
            Type::Map(_, _) | Type::Set(_) => self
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
            Type::Union(variants) => self.union_llvm_type(variants).into(),
            Type::Unknown => self
                .context
                .ptr_type(inkwell::AddressSpace::default())
                .into(),
            Type::Never => unreachable!("never has no runtime value representation"),
            Type::Lit(expr) => self.llvm_type(&self.lit_underlying_type(expr)),
            Type::TypeQuery(expr) => self.llvm_type(&self.type_query_underlying_type(expr)),
            Type::Void => unreachable!("void has no value representation"),
            Type::Apply { .. } | Type::KeyOf(_) | Type::Conditional { .. } | Type::InferVar(_) => {
                unreachable!("unresolved utility type reached LLVM code generation: {ty}")
            }
        }
    }

    pub(super) fn emit_zero(&self, ty: &Type) -> Result<BasicValueEnum<'ctx>, String> {
        Ok(match ty {
            Type::I8
            | Type::I16
            | Type::I32
            | Type::I64
            | Type::I128
            | Type::Isize
            | Type::U8
            | Type::U16
            | Type::U32
            | Type::U64
            | Type::U128
            | Type::Usize
            | Type::Bool
            | Type::Char => {
                let int_ty = self.llvm_type(ty).into_int_type();
                int_ty.const_int(0, false).into()
            }
            Type::F32 => self.context.f32_type().const_float(0.0).into(),
            Type::F64 => self.context.f64_type().const_float(0.0).into(),
            Type::F128 => self.context.f128_type().const_float(0.0).into(),
            Type::Str | Type::Ref(_) | Type::MutRef(_) => self
                .context
                .ptr_type(inkwell::AddressSpace::default())
                .const_null()
                .into(),
            Type::Union(variants) => {
                let struct_ty = self.union_llvm_type(variants);
                struct_ty.const_zero().into()
            }
            _ => {
                let bt: BasicTypeEnum<'ctx> = self.llvm_type(ty);
                bt.const_zero()
            }
        })
    }

    pub(super) fn type_layout(&self, ty: &Type) -> (usize, usize) {
        match transparent_codegen_type(&self.resolve_type(ty)) {
            Type::Bool => (1, 1),
            Type::I8 | Type::U8 => (1, 1),
            Type::I16 | Type::U16 => (2, 2),
            Type::I32 | Type::U32 | Type::F32 | Type::Char => (4, 4),
            Type::I64
            | Type::Isize
            | Type::U64
            | Type::Usize
            | Type::Str
            | Type::Regex
            | Type::Optional(_)
            | Type::Generic(_) => (8, 8),
            Type::I128 | Type::U128 | Type::F128 => (16, 16),
            Type::F64 => (8, 8),
            Type::Map(_, _) | Type::Set(_) => (8, 8),
            Type::Array(_) | Type::Function { .. } | Type::GenericFunction { .. } => (24, 8),
            Type::Ref(_) | Type::MutRef(_) => (8, 8),
            Type::Readonly(inner) => self.type_layout(inner),
            Type::Tuple(elements) => self.aggregate_layout(elements.iter()),
            Type::Object(fields) => self.aggregate_layout(
                fields
                    .iter()
                    .map(field_storage_type)
                    .collect::<Vec<_>>()
                    .iter(),
            ),
            Type::Named(name) => {
                if name == "HttpRouter" {
                    return (8, 8);
                }
                let Some(fields) = self.interfaces.get(name) else {
                    return (8, 8);
                };
                self.aggregate_layout(
                    fields
                        .iter()
                        .map(field_storage_type)
                        .collect::<Vec<_>>()
                        .iter(),
                )
            }
            Type::Union(variants) => {
                let payload = variants
                    .iter()
                    .map(|variant| self.type_layout(variant))
                    .max_by_key(|(size, _)| *size)
                    .unwrap_or((16, 16));
                let offset = align_to(1, payload.1);
                let size = align_to(offset + payload.0, payload.1);
                (size, payload.1)
            }
            Type::Lit(expr) => self.type_layout(&self.lit_underlying_type(expr)),
            Type::TypeQuery(expr) => self.type_layout(&self.type_query_underlying_type(expr)),
            Type::Infer | Type::Void | Type::Unknown | Type::Never => (0, 1),
            Type::Apply { name, .. } if name == "HttpReply" || name == "__HttpReplyStatus" => {
                (8, 8)
            }
            Type::Apply { .. } | Type::KeyOf(_) | Type::Conditional { .. } | Type::InferVar(_) => {
                unreachable!("unresolved utility type reached codegen layout")
            }
        }
    }

    fn aggregate_layout<'a, I>(&self, fields: I) -> (usize, usize)
    where
        I: IntoIterator<Item = &'a Type>,
    {
        let mut size = 0;
        let mut aggregate_align = 1;
        for field in fields {
            let (field_size, field_align) = self.type_layout(field);
            aggregate_align = aggregate_align.max(field_align);
            size = align_to(size, field_align) + field_size;
        }
        (align_to(size, aggregate_align), aggregate_align)
    }

    pub(super) fn resolve_type(&self, ty: &Type) -> Type {
        let substituted = match self.type_substitutions.last() {
            Some(substitutions) => substitute_type(ty, substitutions),
            None => ty.clone(),
        };
        match &substituted {
            // A named enum lowers to its underlying representation.
            Type::Named(name) if self.enums.contains_key(name) => self.enums[name].repr.clone(),
            Type::Named(name) => self.type_aliases.get(name).cloned().unwrap_or(substituted),
            Type::Apply { name, .. } if name == "HttpReply" || name == "__HttpReplyStatus" => {
                substituted
            }
            _ => substituted,
        }
    }

    pub(super) fn llvm_fn_type(&self, params: &[Type], ret_type: &Type) -> FunctionType<'ctx> {
        let param_types: Vec<_> = params.iter().map(|ty| self.llvm_type(ty).into()).collect();

        match ret_type {
            // A `never` function never returns, so it has no return value to
            // represent; its body ends in `unreachable`.
            Type::Void | Type::Never => self.context.void_type().fn_type(&param_types, false),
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
            Type::Void | Type::Never => self.context.void_type().fn_type(&param_types, false),
            ty => self.llvm_type(ty).fn_type(&param_types, false),
        }
    }

    // ── External function declarations ────────────────────────────────────────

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
        // Resolve generic applications and `keyof` in every annotation up front,
        // matching the type checker, so the backend only sees concrete types.
        let mut program = program.clone();
        rsts_core::type_resolve::normalize_program(&mut program);
        rsts_core::validators::resolve_membership_decorator_constants(
            &mut program,
            &std::collections::HashMap::new(),
        );
        let program = &program;
        validate_async_codegen_support(program)?;
        // Generic definitions used to merge interface inheritance consistently
        // with the type checker.
        let generic_defs = rsts_core::type_resolve::GenericDefs::collect(program);
        for item in &program.items {
            if let Item::InterfaceDecl {
                name,
                fields,
                type_params,
                ..
            } = item
            {
                let merged = if type_params.is_empty() {
                    let mut ignored = Vec::new();
                    generic_defs
                        .interface_fields(name, &mut ignored)
                        .unwrap_or_else(|| fields.clone())
                } else {
                    fields.clone()
                };
                self.interfaces.insert(name.clone(), merged);
            }
            if let Item::EnumDecl {
                name,
                repr,
                members,
                ..
            } = item
            {
                let (resolved, _) = resolve_enum(repr, members);
                self.enums.insert(name.clone(), resolved);
            }
            if let Item::TypeAlias {
                name,
                ty,
                merged_fields,
                type_params,
                ..
            } = item
            {
                // Resolve generic applications / `keyof` in non-generic alias
                // bodies to a concrete type (matches the type checker).
                let ty = if type_params.is_empty() {
                    let mut ignored = Vec::new();
                    generic_defs.resolve(ty, &mut ignored)
                } else {
                    ty.clone()
                };
                self.type_aliases.insert(name.clone(), ty.clone());
                let ty = &ty;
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
                    is_async: _,
                    type_params,
                    params,
                    ret_type,
                    body,
                    ..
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
                // Functions with an explicit return type are declared in this
                // pass; the ones that need inference come after, so a call to an
                // annotated function already resolves.
                Item::FnDecl {
                    name,
                    is_async,
                    params,
                    ret_type,
                    ..
                } if !matches!(ret_type, Type::Infer) => {
                    if *is_async && name == "main" {
                        self.forward_declare_async_main(name, params, ret_type)
                    } else {
                        self.forward_declare_fn(name, params, ret_type)
                    }
                }
                Item::Stmt(Stmt {
                    kind:
                        StmtKind::VarDecl {
                            name, ty, value, ..
                        },
                    ..
                }) => {
                    let ty = self.resolve_binding_type(ty, value.as_ref())?;
                    let llvm_type = self.llvm_type(&ty);
                    let global = self.module.add_global(llvm_type, None, name);
                    global.set_initializer(&llvm_type.const_zero());
                    self.store_var(name, global.as_pointer_value(), ty);
                }
                Item::TypeAlias { .. } => {}
                _ => {}
            }
        }

        // Second pass: functions whose return type is inferred from the body.
        // Inferring one can unlock another that calls it, so repeat until a
        // round declares nothing new; whatever is left cannot be inferred and is
        // reported by `resolved_fn_ret_type`.
        let mut pending: Vec<&Item> = program
            .items
            .iter()
            .filter(|item| {
                matches!(
                    item,
                    Item::FnDecl { type_params, ret_type, .. }
                        if type_params.is_empty() && matches!(ret_type, Type::Infer)
                )
            })
            .collect();
        while !pending.is_empty() {
            let round = std::mem::take(&mut pending);
            let before = round.len();
            let mut deferred = Vec::new();
            for item in round {
                let Item::FnDecl {
                    name,
                    params,
                    ret_type,
                    body,
                    ..
                } = item
                else {
                    continue;
                };
                match self.resolved_fn_ret_type(name, params, ret_type, body) {
                    Ok(ret_type) => self.forward_declare_fn(name, params, &ret_type),
                    Err(_) => deferred.push(item),
                }
            }
            if deferred.len() == before {
                // No progress this round, so the first failure is a real one.
                if let Some(Item::FnDecl {
                    name,
                    params,
                    ret_type,
                    body,
                    ..
                }) = deferred.first()
                {
                    self.resolved_fn_ret_type(name, params, ret_type, body)?;
                }
                break;
            }
            pending = deferred;
        }

        for item in &program.items {
            self.emit_item(item)?;
        }

        self.finish_main();

        self.module.verify().map_err(|error| {
            if std::env::var("RSTS_DUMP_IR").is_ok() {
                eprintln!("{}", self.module.print_to_string().to_string());
            }
            format!("invalid LLVM IR: {error}")
        })?;

        // Emit LLVM IR to file
        let ll_path = format!("{output}.ll");
        self.module
            .print_to_file(Path::new(&ll_path))
            .map_err(|e| format!("error writing IR: {e}"))?;

        Ok(())
    }

    /// The concrete return type of a function declaration. An omitted return
    /// annotation reaches codegen as [`Type::Infer`], because the checker infers
    /// it without rewriting the AST, so it is resolved from the body here. The
    /// declaration and the body must agree on this type, so both call sites go
    /// through this function.
    ///
    /// Inference sees the parameters, the annotated locals, and whatever is
    /// already forward-declared. When that is not enough, an explicit annotation
    /// is required rather than a guess, which would desynchronise the signature
    /// from the body and produce invalid IR.
    pub(super) fn resolved_fn_ret_type(
        &self,
        name: &str,
        params: &[Param],
        ret_type: &Type,
        body: &[Stmt],
    ) -> Result<Type, String> {
        if !matches!(ret_type, Type::Infer) {
            return Ok(ret_type.clone());
        }
        let Some(returned) = first_value_return(body) else {
            return Ok(Type::Void);
        };
        let mut bindings = params
            .iter()
            .filter_map(|param| {
                let name = param.pattern.binding_names().first().copied()?;
                Some((name.to_string(), param.ty.clone()))
            })
            .collect::<std::collections::HashMap<_, _>>();
        for stmt in body {
            if let Stmt {
                kind: StmtKind::VarDecl {
                    name, ty, value, ..
                },
                ..
            } = stmt
            {
                let ty = if matches!(ty, Type::Infer) {
                    value
                        .as_ref()
                        .and_then(|value| self.contextual_expr_type_hint(value, &bindings))
                } else {
                    Some(ty.clone())
                };
                if let Some(ty) = ty {
                    bindings.insert(name.clone(), ty);
                }
            }
        }
        self.contextual_expr_type_hint(returned, &bindings)
            .ok_or_else(|| {
                format!(
                    "error: cannot infer the return type of `{name}`; annotate it explicitly, as in `function {name}(...): <type>`"
                )
            })
    }

    pub(super) fn forward_declare_fn(&mut self, name: &str, params: &[Param], ret_type: &Type) {
        let codegen_types: Vec<_> = params
            .iter()
            .map(|param| {
                let ty = if param.optional && param.default_value.is_none() && !param.rest {
                    // Optional params without default use Optional<T> (pointer) in LLVM
                    Type::Optional(Box::new(param.ty.clone()))
                } else {
                    param.ty.clone()
                };
                self.resolve_type(&ty)
            })
            .collect();
        let codegen_ret_type = self.resolve_type(ret_type);

        // A rest parameter is a single array parameter (its `T[]` type is already
        // in `codegen_types`); the call site collects the trailing arguments into
        // that array, so no LLVM varargs are involved.
        let fn_type = if name == "main" && matches!(codegen_ret_type, Type::Void) {
            let types: Vec<_> = codegen_types
                .iter()
                .map(|ty| self.llvm_type(ty).into())
                .collect();
            self.context.i32_type().fn_type(&types, false)
        } else {
            self.llvm_fn_type(&codegen_types, &codegen_ret_type)
        };

        let fn_val = self.module.add_function(name, fn_type, None);
        self.fns.insert(name.to_string(), fn_val);
        self.fn_signatures
            .insert(name.to_string(), (codegen_types, codegen_ret_type));
        self.fn_param_metadata
            .insert(name.to_string(), params.to_vec());
    }

    fn forward_declare_async_main(&mut self, name: &str, params: &[Param], ret_type: &Type) {
        let fn_type = self.context.i32_type().fn_type(&[], false);
        let fn_val = self.module.add_function(name, fn_type, None);
        self.fns.insert(name.to_string(), fn_val);
        self.fn_signatures
            .insert(name.to_string(), (Vec::new(), ret_type.clone()));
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
        let previous_non_zero_vars =
            std::mem::replace(&mut self.non_zero_vars, vec![HashSet::new()]);
        self.type_substitutions.push(substitutions);
        self.return_types.push(ret_type.clone());
        self.push_scope();

        let result = (|| -> Result<(), String> {
            let entry = self.context.append_basic_block(function, "entry");
            self.builder.position_at_end(entry);
            let collects_parameter_issues = definition
                .params
                .iter()
                .any(|parameter| !parameter.decorators.is_empty());
            if collects_parameter_issues {
                self.emit_validation_issues_begin();
            }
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
                        if super::validators::validators_imply_non_zero(&parameter.decorators) {
                            self.store_non_zero_var(name);
                        }
                        let validator_type =
                            super::validators::validator_parameter_type(parameter, concrete_type);
                        self.emit_parameter_validator_call(
                            &symbol,
                            name,
                            value,
                            &validator_type,
                            &parameter.decorators,
                        )?;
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
            if collects_parameter_issues {
                self.emit_validation_issues_finish();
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
        self.non_zero_vars = previous_non_zero_vars;
        if let Some(block) = previous_block {
            self.builder.position_at_end(block);
        }
        result?;
        Ok((function, params, ret_type))
    }

    pub(super) fn codegen_expr_type(&self, expression: &Expr) -> Option<Type> {
        match expression.kind() {
            ExprKind::IntLit(_) => Some(Type::I32),
            ExprKind::UIntLit(_) => Some(Type::U128),
            ExprKind::FloatLit(_) => Some(Type::F64),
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
            // Enums carry no runtime declaration; members lower at use sites.
            Item::EnumDecl { .. } => Ok(()),
            Item::FnDecl {
                name,
                is_async,
                type_params,
                params,
                ret_type,
                body,
                ..
            } => {
                if !type_params.is_empty() {
                    return Ok(());
                }
                if *is_async {
                    return self.emit_async_function(name, params, ret_type, body);
                }
                let ret_type = &self.resolved_fn_ret_type(name, params, ret_type, body)?;
                let fn_val = *self
                    .fns
                    .get(name)
                    .ok_or_else(|| format!("internal: function `{name}` not forward-declared"))?;

                if name == "main" {
                    if let Some(block) = self.main_continuation(fn_val) {
                        if block.get_terminator().is_some() {
                            return Err("error: `main` was terminated before its body".to_string());
                        }
                        self.builder.position_at_end(block);
                    } else {
                        let entry = self.context.append_basic_block(fn_val, "entry");
                        self.builder.position_at_end(entry);
                    }
                    // Env loading and validation run before any user code.
                    self.emit_env_startup()?;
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
                let collects_parameter_issues =
                    params.iter().any(|param| !param.decorators.is_empty());
                if collects_parameter_issues {
                    self.emit_validation_issues_begin();
                }
                let mut fixed_param_count = 0;
                for param in params.iter() {
                    // A rest parameter is received as an ordinary array argument,
                    // so it flows through the `Name` case below like any array
                    // parameter — no special collection is needed.
                    let storage_type = if param.optional && param.default_value.is_none() {
                        Type::Optional(Box::new(param.ty.clone()))
                    } else {
                        param.ty.clone()
                    };
                    let storage_type = self.resolve_type(&storage_type);

                    match &param.pattern {
                        ParamPattern::Name(param_name) => {
                            let llvm_ty = self.llvm_type(&storage_type);
                            let alloca = self.builder.build_alloca(llvm_ty, param_name).unwrap();
                            let arg_val = fn_val.get_nth_param(fixed_param_count as u32).unwrap();
                            self.builder.build_store(alloca, arg_val).unwrap();
                            self.store_var(param_name, alloca, storage_type.clone());
                            if super::validators::validators_imply_non_zero(&param.decorators) {
                                self.store_non_zero_var(param_name);
                            }
                            // The validator must see the storage type: an optional
                            // parameter arrives as a nullable pointer, so validating
                            // it as the bare payload type both mismatched the LLVM
                            // signature and ran the checks on an absent value.
                            self.emit_parameter_validator_call(
                                name,
                                param_name,
                                arg_val,
                                &storage_type,
                                &param.decorators,
                            )?;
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
                if collects_parameter_issues {
                    self.emit_validation_issues_finish();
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

            Item::Stmt(
                stmt @ Stmt {
                    kind: StmtKind::VarDecl { .. },
                    ..
                },
            ) => self.ensure_main_and_emit_global_var(stmt),
            Item::Stmt(stmt) => {
                // Top-level statements are emitted inside a synthetic `main` if
                // one doesn't already exist.
                self.ensure_main_and_emit(stmt)
            }
        }
    }

    pub(super) fn emit_async_function(
        &mut self,
        name: &str,
        params: &[Param],
        ret_type: &Type,
        body: &[Stmt],
    ) -> Result<(), String> {
        let Some(payload_type) = promise_payload_type(ret_type) else {
            return Err("error: async codegen requires a `Promise<T>` return type".to_string());
        };
        let payload_type = self.resolve_type(payload_type);
        if name == "main" && (!params.is_empty() || !matches!(payload_type, Type::Void)) {
            return Err(
                "error: `async main` must have no parameters and return `Promise<void>`"
                    .to_string(),
            );
        }
        if !self.async_payload_supported(&payload_type) {
            return Err(format!(
                "error: async return payload `{payload_type}` does not have an ownership-safe cleanup implementation yet"
            ));
        }
        let mut frame_params = Vec::new();
        for (index, param) in params.iter().enumerate() {
            let declared_type = self.resolve_type(&param.ty);
            let param_type = if param.optional && param.default_value.is_none() {
                Type::Optional(Box::new(declared_type))
            } else {
                declared_type
            };
            let storage_name = match &param.pattern {
                ParamPattern::Name(name) => name.clone(),
                ParamPattern::Array(_) | ParamPattern::Object(_) => {
                    format!("__rsts_async_param_{index}")
                }
            };
            let supported = match &param.pattern {
                ParamPattern::Array(_) => async_frame_array(&param_type),
                ParamPattern::Object(_) => self.async_frame_object(&param_type),
                ParamPattern::Name(_) => {
                    param_type.is_copy()
                        || async_promise_handle(&param_type)
                        || matches!(transparent_codegen_type(&param_type), Type::Str)
                        || async_optional_copy(&param_type)
                        || async_frame_array(&param_type)
                        || self.async_frame_object(&param_type)
                }
            };
            if !supported {
                return Err(format!(
                    "error: async parameter `{storage_name}` requires ownership-safe frame storage"
                ));
            }
            frame_params.push(AsyncFrameParam {
                storage_name,
                ty: param_type,
                pattern: param.pattern.clone(),
                rest: param.rest,
            });
        }

        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let poll_type = self
            .context
            .i32_type()
            .fn_type(&[pointer.into(), pointer.into(), pointer.into()], false);
        let poll = self
            .module
            .add_function(&format!("__rsts_async_poll_{name}"), poll_type, None);
        let poll_entry = self.context.append_basic_block(poll, "entry");
        self.builder.position_at_end(poll_entry);
        self.push_scope();
        self.return_types.push(payload_type.clone());
        let async_result = poll.get_nth_param(1).unwrap().into_pointer_value();
        self.async_results.push(async_result);
        let await_sites: Vec<AsyncAwaitSite> = body
            .iter()
            .enumerate()
            .filter_map(|(outer_index, stmt)| match stmt.kind() {
                StmtKind::Expr(expr) => match expr.kind() {
                    ExprKind::Await(dependency) => Some(AsyncAwaitSite {
                        outer_index,
                        dependency: dependency.as_ref().clone(),
                        kind: AsyncAwaitKind::Direct { returns: false },
                    }),
                    _ => None,
                },
                StmtKind::VarDecl {
                    name,
                    ty,
                    value: Some(value),
                    ..
                } => match value.kind() {
                    ExprKind::Await(dependency) => Some(AsyncAwaitSite {
                        outer_index,
                        dependency: dependency.as_ref().clone(),
                        kind: AsyncAwaitKind::Binding {
                            name: name.clone(),
                            ty: self.resolve_binding_type(ty, Some(value)).ok()?,
                        },
                    }),
                    _ => None,
                },
                StmtKind::Assign {
                    name,
                    op: AssignOp::Assign,
                    value,
                } => match value.kind() {
                    ExprKind::Await(dependency) => Some(AsyncAwaitSite {
                        outer_index,
                        dependency: dependency.as_ref().clone(),
                        kind: AsyncAwaitKind::Assignment { name: name.clone() },
                    }),
                    _ => None,
                },
                StmtKind::Return(Some(expr)) => match expr.kind() {
                    ExprKind::Await(dependency) => Some(AsyncAwaitSite {
                        outer_index,
                        dependency: dependency.as_ref().clone(),
                        kind: AsyncAwaitKind::Direct { returns: true },
                    }),
                    _ => None,
                },
                StmtKind::TryCatch {
                    try_body,
                    catch_binding,
                    catch_type,
                    catch_body,
                    finally_body,
                } => {
                    let sites = try_body
                        .iter()
                        .enumerate()
                        .filter_map(|(index, statement)| match statement.kind() {
                            StmtKind::Expr(expression) => match expression.kind() {
                                ExprKind::Await(dependency) => {
                                    Some((index, dependency.as_ref().clone()))
                                }
                                _ => None,
                            },
                            _ => None,
                        })
                        .collect::<Vec<_>>();
                    if sites.len() != 1 {
                        return None;
                    }
                    let (await_index, dependency) = sites[0].clone();
                    Some(AsyncAwaitSite {
                        outer_index,
                        dependency,
                        kind: AsyncAwaitKind::Try {
                            before: try_body[..await_index].to_vec(),
                            after: try_body[await_index + 1..].to_vec(),
                            catch_binding: catch_binding.clone(),
                            catch_type: catch_type.clone(),
                            catch_body: catch_body.clone(),
                            finally_body: finally_body.clone().unwrap_or_default(),
                        },
                    })
                }
                _ => None,
            })
            .collect();
        let mut frame_locals = Vec::new();
        if let Some(last_await) = await_sites.last() {
            for stmt in &body[..=last_await.outer_index] {
                if let StmtKind::VarDecl {
                    mutable,
                    name,
                    ty,
                    value,
                } = stmt.kind()
                {
                    let resolved = self.resolve_binding_type(ty, value.as_ref())?;
                    let static_string = !*mutable
                        && matches!(resolved, Type::Str)
                        && value
                            .as_ref()
                            .is_some_and(|value| matches!(value.kind(), ExprKind::StrLit(_)));
                    let promise_handle = matches!(
                        transparent_codegen_type(&resolved),
                        Type::Apply { name, args } if name == "Promise" && args.len() == 1
                    );
                    let local_storage = if matches!(transparent_codegen_type(&resolved), Type::Str)
                    {
                        if *mutable {
                            AsyncLocalStorage::TrackedString
                        } else if value
                            .as_ref()
                            .is_some_and(|value| self.async_owned_string_expression(value))
                        {
                            AsyncLocalStorage::OwnedString
                        } else {
                            AsyncLocalStorage::None
                        }
                    } else if async_copy_array(&resolved)
                        && value
                            .as_ref()
                            .is_some_and(|value| self.async_owned_copy_array_expression(value))
                    {
                        if *mutable {
                            AsyncLocalStorage::TrackedCopyArray
                        } else {
                            AsyncLocalStorage::CopyArray
                        }
                    } else if async_string_array(&resolved) {
                        match value
                            .as_ref()
                            .and_then(|value| self.async_string_array_ownership_mode(value))
                        {
                            Some(_) if *mutable => AsyncLocalStorage::TrackedStringArray,
                            Some(1) => AsyncLocalStorage::StaticStringArray,
                            Some(2) => AsyncLocalStorage::OwnedStringArray,
                            _ => AsyncLocalStorage::None,
                        }
                    } else if !*mutable
                        && value.as_ref().is_some_and(|value| {
                            self.async_static_object_expression(&resolved, value)
                        })
                    {
                        AsyncLocalStorage::StaticObject
                    } else {
                        AsyncLocalStorage::None
                    };
                    let supported_string = static_string
                        || matches!(
                            local_storage,
                            AsyncLocalStorage::OwnedString | AsyncLocalStorage::TrackedString
                        );
                    let supported_array = matches!(
                        local_storage,
                        AsyncLocalStorage::CopyArray
                            | AsyncLocalStorage::TrackedCopyArray
                            | AsyncLocalStorage::StaticStringArray
                            | AsyncLocalStorage::OwnedStringArray
                            | AsyncLocalStorage::TrackedStringArray
                    );
                    let supported_object = matches!(local_storage, AsyncLocalStorage::StaticObject);
                    if !resolved.is_copy()
                        && !promise_handle
                        && !supported_string
                        && !supported_array
                        && !supported_object
                    {
                        return Err(format!(
                            "error: async frame storage for non-Copy local `{name}` of type `{}` is not implemented yet",
                            resolved
                        ));
                    }
                    if matches!(local_storage, AsyncLocalStorage::TrackedString)
                        && value.as_ref().is_some_and(|value| {
                            !matches!(value.kind(), ExprKind::StrLit(_))
                                && !self.async_owned_string_expression(value)
                        })
                    {
                        return Err(format!(
                            "error: mutable async string local `{name}` requires an initializer with known ownership"
                        ));
                    }
                    frame_locals.push((name.clone(), resolved, local_storage));
                }
            }
        }
        for await_site in &await_sites {
            let AsyncAwaitKind::Assignment { name } = &await_site.kind else {
                continue;
            };
            if frame_locals.iter().any(|(local_name, ty, storage)| {
                local_name == name
                    && matches!(transparent_codegen_type(ty), Type::Str)
                    && matches!(storage, AsyncLocalStorage::TrackedString)
            }) {
                return Err(format!(
                    "error: awaited assignment to mutable async string local `{name}` does not have ownership-safe lowering yet"
                ));
            }
            if frame_locals.iter().any(|(local_name, _, storage)| {
                local_name == name && matches!(storage, AsyncLocalStorage::TrackedCopyArray)
            }) {
                return Err(format!(
                    "error: awaited assignment to mutable async array local `{name}` does not have ownership-safe lowering yet"
                ));
            }
            if frame_locals.iter().any(|(local_name, _, storage)| {
                local_name == name && matches!(storage, AsyncLocalStorage::TrackedStringArray)
            }) {
                return Err(format!(
                    "error: awaited assignment to mutable async string-array local `{name}` does not have ownership-safe lowering yet"
                ));
            }
        }
        let frame_type = (!await_sites.is_empty() || !frame_params.is_empty()).then(|| {
            let mut fields: Vec<BasicTypeEnum<'ctx>> =
                vec![self.context.i32_type().into(), pointer.into()];
            fields.extend(
                frame_params
                    .iter()
                    .map(|parameter| self.llvm_type(&parameter.ty)),
            );
            fields.extend(frame_locals.iter().map(|(_, ty, _)| self.llvm_type(ty)));
            fields.extend(
                frame_locals
                    .iter()
                    .filter(|(_, _, storage)| matches!(storage, AsyncLocalStorage::TrackedString))
                    .map(|_| BasicTypeEnum::IntType(self.context.bool_type())),
            );
            fields.extend(
                frame_locals
                    .iter()
                    .filter(|(_, _, storage)| {
                        matches!(storage, AsyncLocalStorage::TrackedStringArray)
                    })
                    .map(|_| BasicTypeEnum::IntType(self.context.i8_type())),
            );
            self.context.struct_type(&fields, false)
        });
        if let Some(frame_type) = frame_type {
            let frame = poll.get_nth_param(0).unwrap().into_pointer_value();
            for (index, parameter) in frame_params.iter().enumerate() {
                let slot = self
                    .builder
                    .build_struct_gep(
                        frame_type,
                        frame,
                        (index + 2) as u32,
                        &format!("async.frame.param.{}", parameter.storage_name),
                    )
                    .unwrap();
                self.bind_async_frame_parameter(parameter, slot)?;
            }
            let mut frame_slots = HashMap::new();
            for (index, (local_name, local_type, _)) in frame_locals.iter().enumerate() {
                let slot = self
                    .builder
                    .build_struct_gep(
                        frame_type,
                        frame,
                        (index + frame_params.len() + 2) as u32,
                        &format!("async.frame.local.{local_name}"),
                    )
                    .unwrap();
                frame_slots.insert(local_name.clone(), (slot, local_type.clone()));
            }
            self.async_frame_slots.push(frame_slots);
            let mut string_ownership = HashMap::new();
            let mut ownership_index = frame_params.len() + frame_locals.len() + 2;
            for (local_name, _, storage) in &frame_locals {
                if !matches!(storage, AsyncLocalStorage::TrackedString) {
                    continue;
                }
                let slot = self
                    .builder
                    .build_struct_gep(
                        frame_type,
                        frame,
                        ownership_index as u32,
                        &format!("async.frame.local.{local_name}.owned"),
                    )
                    .unwrap();
                string_ownership.insert(local_name.clone(), slot);
                ownership_index += 1;
            }
            self.async_frame_string_ownership.push(string_ownership);
            let mut string_array_ownership = HashMap::new();
            for (local_name, _, storage) in &frame_locals {
                if !matches!(storage, AsyncLocalStorage::TrackedStringArray) {
                    continue;
                }
                let slot = self
                    .builder
                    .build_struct_gep(
                        frame_type,
                        frame,
                        ownership_index as u32,
                        &format!("async.frame.local.{local_name}.array.ownership"),
                    )
                    .unwrap();
                string_array_ownership.insert(local_name.clone(), slot);
                ownership_index += 1;
            }
            self.async_frame_string_array_ownership
                .push(string_array_ownership);
            self.async_frame_tracked_copy_arrays.push(
                frame_locals
                    .iter()
                    .filter(|(_, _, storage)| {
                        matches!(storage, AsyncLocalStorage::TrackedCopyArray)
                    })
                    .map(|(name, _, _)| name.clone())
                    .collect(),
            );
            let state_pointer = self
                .builder
                .build_struct_gep(frame_type, frame, 0, "async.frame.state")
                .unwrap();
            let state = self
                .builder
                .build_load(
                    self.context.i32_type(),
                    state_pointer,
                    "async.frame.state.load",
                )
                .unwrap()
                .into_int_value();
            let segments: Vec<_> = (0..=await_sites.len())
                .map(|index| {
                    self.context
                        .append_basic_block(poll, &format!("async.state.{index}"))
                })
                .collect();
            if await_sites.is_empty() {
                self.builder
                    .build_unconditional_branch(segments[0])
                    .unwrap();
            }
            for next_state in 1..=await_sites.len() {
                let matches_state = self
                    .builder
                    .build_int_compare(
                        inkwell::IntPredicate::EQ,
                        state,
                        self.context.i32_type().const_int(next_state as u64, false),
                        &format!("async.is_state.{next_state}"),
                    )
                    .unwrap();
                let fallback = if next_state == await_sites.len() {
                    segments[0]
                } else {
                    self.context
                        .append_basic_block(poll, &format!("async.dispatch.{next_state}"))
                };
                self.builder
                    .build_conditional_branch(matches_state, segments[next_state], fallback)
                    .unwrap();
                if next_state != await_sites.len() {
                    self.builder.position_at_end(fallback);
                }
            }

            for segment_index in 0..segments.len() {
                self.builder.position_at_end(segments[segment_index]);
                if segment_index == 0 {
                    let collects_parameter_issues =
                        params.iter().any(|param| !param.decorators.is_empty());
                    if collects_parameter_issues {
                        self.emit_validation_issues_begin();
                    }
                    for param in params {
                        let ParamPattern::Name(param_name) = &param.pattern else {
                            continue;
                        };
                        if param.decorators.is_empty() {
                            continue;
                        }
                        let (slot, storage_type) = self.load_var(param_name).ok_or_else(|| {
                            format!("internal: async parameter `{param_name}` is missing")
                        })?;
                        let value = self
                            .builder
                            .build_load(self.llvm_type(&storage_type), slot, param_name)
                            .unwrap();
                        self.emit_parameter_validator_call(
                            name,
                            param_name,
                            value,
                            &storage_type,
                            &param.decorators,
                        )?;
                    }
                    if collects_parameter_issues {
                        self.emit_validation_issues_finish();
                    }
                }
                if segment_index > 0 {
                    let await_site = &await_sites[segment_index - 1];
                    let dependency_pointer = self
                        .builder
                        .build_struct_gep(frame_type, frame, 1, "async.frame.dependency")
                        .unwrap();
                    let dependency = self
                        .builder
                        .build_load(pointer, dependency_pointer, "async.await.dependency")
                        .unwrap()
                        .into_pointer_value();
                    let promise_state = self.declare_libc_fn(
                        "rsts_promise_state",
                        &[pointer.into()],
                        Some(self.context.i32_type().into()),
                    );
                    let state = self
                        .builder
                        .build_call(promise_state, &[dependency.into()], "async.await.state")
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap()
                        .into_int_value();
                    let fulfilled = self
                        .context
                        .append_basic_block(poll, "async.await.fulfilled");
                    let failed = self.context.append_basic_block(poll, "async.await.failed");
                    let is_fulfilled = self
                        .builder
                        .build_int_compare(
                            inkwell::IntPredicate::EQ,
                            state,
                            self.context.i32_type().const_int(1, false),
                            "async.await.is_fulfilled",
                        )
                        .unwrap();
                    self.builder
                        .build_conditional_branch(is_fulfilled, fulfilled, failed)
                        .unwrap();
                    self.builder.position_at_end(failed);
                    let promise_free =
                        self.declare_libc_fn("rsts_promise_free", &[pointer.into()], None);
                    let recovered = match &await_site.kind {
                        AsyncAwaitKind::Try {
                            catch_binding,
                            catch_type,
                            catch_body,
                            finally_body,
                            ..
                        } => {
                            if !finally_body.is_empty() {
                                self.finally_scopes.push(FinallyScope {
                                    body: finally_body.clone(),
                                    catches_throw: true,
                                    loop_depth: self.loop_stack.len(),
                                });
                            }
                            self.push_scope();
                            let error_cleanup = self.emit_async_error_binding(
                                dependency,
                                catch_binding,
                                catch_type,
                            )?;
                            self.builder
                                .build_call(promise_free, &[dependency.into()], "")
                                .unwrap();
                            self.builder
                                .build_store(dependency_pointer, pointer.const_null())
                                .unwrap();
                            for statement in catch_body {
                                if matches!(statement.kind(), StmtKind::Return(_)) {
                                    self.emit_async_error_cleanup(&error_cleanup);
                                }
                                self.emit_stmt(statement, poll)?;
                            }
                            if !self.current_block_terminated() {
                                self.emit_async_error_cleanup(&error_cleanup);
                            }
                            self.pop_scope();
                            if !finally_body.is_empty() {
                                self.finally_scopes.pop();
                            }
                            if !self.current_block_terminated() {
                                for statement in finally_body {
                                    self.emit_stmt(statement, poll)?;
                                }
                            }
                            if self.current_block_terminated() {
                                None
                            } else {
                                let recovered =
                                    self.context.append_basic_block(poll, "async.try.recovered");
                                self.builder.build_unconditional_branch(recovered).unwrap();
                                Some(recovered)
                            }
                        }
                        AsyncAwaitKind::Direct { .. }
                        | AsyncAwaitKind::Binding { .. }
                        | AsyncAwaitKind::Assignment { .. } => {
                            let propagate = self.declare_libc_fn(
                                "rsts_promise_propagate_failure",
                                &[pointer.into(), pointer.into()],
                                Some(self.context.i32_type().into()),
                            );
                            self.builder
                                .build_call(
                                    propagate,
                                    &[dependency.into(), async_result.into()],
                                    "async.await.propagate",
                                )
                                .unwrap();
                            self.builder
                                .build_call(promise_free, &[dependency.into()], "")
                                .unwrap();
                            self.builder
                                .build_store(dependency_pointer, pointer.const_null())
                                .unwrap();
                            self.builder
                                .build_return(Some(&self.context.i32_type().const_int(1, false)))
                                .unwrap();
                            None
                        }
                    };
                    self.builder.position_at_end(fulfilled);
                    let returns_awaited =
                        matches!(await_site.kind, AsyncAwaitKind::Direct { returns: true });
                    let binding_type = match &await_site.kind {
                        AsyncAwaitKind::Binding { ty, .. } => Some(self.resolve_type(ty)),
                        AsyncAwaitKind::Assignment { name } => self
                            .async_frame_slot(name)
                            .map(|(_, ty)| self.resolve_type(&ty)),
                        _ => None,
                    };
                    let await_ready = self.declare_libc_fn(
                        if (returns_awaited && !matches!(payload_type, Type::Void))
                            || binding_type.is_some()
                        {
                            "rsts_promise_take_value"
                        } else {
                            "rsts_promise_await"
                        },
                        &[pointer.into()],
                        Some(pointer.into()),
                    );
                    let awaited_payload = self
                        .builder
                        .build_call(await_ready, &[dependency.into()], "async.await.ready")
                        .unwrap()
                        .try_as_basic_value()
                        .basic()
                        .unwrap()
                        .into_pointer_value();
                    if let Some(binding_type) = binding_type {
                        let value = self
                            .builder
                            .build_load(
                                self.llvm_type(&binding_type),
                                awaited_payload,
                                "async.await.binding.payload",
                            )
                            .unwrap();
                        self.builder
                            .build_call(promise_free, &[dependency.into()], "")
                            .unwrap();
                        self.builder
                            .build_store(dependency_pointer, pointer.const_null())
                            .unwrap();
                        let free = self.declare_libc_fn("free", &[pointer.into()], None);
                        self.builder
                            .build_call(free, &[awaited_payload.into()], "")
                            .unwrap();
                        let name = match &await_site.kind {
                            AsyncAwaitKind::Binding { name, .. }
                            | AsyncAwaitKind::Assignment { name } => name,
                            _ => unreachable!(),
                        };
                        let (slot, _) = self.async_frame_slot(name).ok_or_else(|| {
                            format!("internal: async binding `{name}` has no frame slot")
                        })?;
                        self.builder.build_store(slot, value).unwrap();
                        self.store_var(name, slot, binding_type);
                    } else if returns_awaited {
                        if matches!(payload_type, Type::Void) {
                            self.builder
                                .build_call(promise_free, &[dependency.into()], "")
                                .unwrap();
                            self.builder
                                .build_store(dependency_pointer, pointer.const_null())
                                .unwrap();
                            self.emit_async_void_ready(async_result);
                        } else {
                            let value = self
                                .builder
                                .build_load(
                                    self.llvm_type(&payload_type),
                                    awaited_payload,
                                    "async.await.payload",
                                )
                                .unwrap();
                            self.builder
                                .build_call(promise_free, &[dependency.into()], "")
                                .unwrap();
                            self.builder
                                .build_store(dependency_pointer, pointer.const_null())
                                .unwrap();
                            let free = self.declare_libc_fn("free", &[pointer.into()], None);
                            self.builder
                                .build_call(free, &[awaited_payload.into()], "")
                                .unwrap();
                            self.emit_async_transferred_value_ready(
                                async_result,
                                value,
                                &payload_type,
                            );
                        }
                        continue;
                    } else {
                        self.builder
                            .build_call(promise_free, &[dependency.into()], "")
                            .unwrap();
                        self.builder
                            .build_store(dependency_pointer, pointer.const_null())
                            .unwrap();
                    }
                    if let AsyncAwaitKind::Try {
                        after,
                        finally_body,
                        ..
                    } = &await_site.kind
                    {
                        if !finally_body.is_empty() {
                            self.finally_scopes.push(FinallyScope {
                                body: finally_body.clone(),
                                catches_throw: true,
                                loop_depth: self.loop_stack.len(),
                            });
                        }
                        for statement in after {
                            self.emit_stmt(statement, poll)?;
                        }
                        if !finally_body.is_empty() {
                            self.finally_scopes.pop();
                        }
                        if !self.current_block_terminated() {
                            for statement in finally_body {
                                self.emit_stmt(statement, poll)?;
                            }
                        }
                        if let Some(recovered) = recovered {
                            if !self.current_block_terminated() {
                                self.builder.build_unconditional_branch(recovered).unwrap();
                            }
                            self.builder.position_at_end(recovered);
                        }
                    }
                }

                let start = if segment_index == 0 {
                    0
                } else {
                    await_sites[segment_index - 1].outer_index + 1
                };
                let end = await_sites
                    .get(segment_index)
                    .map(|site| site.outer_index)
                    .unwrap_or(body.len());
                for stmt in &body[start..end] {
                    self.emit_stmt(stmt, poll)?;
                }
                if self.current_block_terminated() || segment_index == await_sites.len() {
                    continue;
                }

                let await_site = &await_sites[segment_index];
                if let AsyncAwaitKind::Try {
                    before,
                    finally_body,
                    ..
                } = &await_site.kind
                {
                    if !finally_body.is_empty() {
                        self.finally_scopes.push(FinallyScope {
                            body: finally_body.clone(),
                            catches_throw: true,
                            loop_depth: self.loop_stack.len(),
                        });
                    }
                    for statement in before {
                        self.emit_stmt(statement, poll)?;
                    }
                    if !finally_body.is_empty() {
                        self.finally_scopes.pop();
                    }
                    if self.current_block_terminated() {
                        continue;
                    }
                }
                let dependency = self.emit_expr(&await_site.dependency)?.into_pointer_value();
                if matches!(await_site.dependency.kind(), ExprKind::Ident(identifier) if self.load_var(identifier).is_some_and(|(_, ty)| async_promise_handle(&ty)))
                {
                    let retain = self.declare_libc_fn(
                        "rsts_promise_retain",
                        &[pointer.into()],
                        Some(pointer.into()),
                    );
                    self.builder
                        .build_call(retain, &[dependency.into()], "async.await.retain")
                        .unwrap();
                }
                let dependency_pointer = self
                    .builder
                    .build_struct_gep(frame_type, frame, 1, "async.frame.dependency")
                    .unwrap();
                self.builder
                    .build_store(dependency_pointer, dependency)
                    .unwrap();
                self.builder
                    .build_store(
                        state_pointer,
                        self.context
                            .i32_type()
                            .const_int((segment_index + 1) as u64, false),
                    )
                    .unwrap();
                let task = poll.get_nth_param(2).unwrap().into_pointer_value();
                let retain = self.declare_libc_fn(
                    "rsts_async_task_retain",
                    &[pointer.into()],
                    Some(pointer.into()),
                );
                self.builder.build_call(retain, &[task.into()], "").unwrap();
                let wake = self.declare_libc_fn("rsts_async_task_wake", &[pointer.into()], None);
                let on_settle = self.declare_libc_fn(
                    "rsts_promise_on_settle",
                    &[pointer.into(), pointer.into(), pointer.into()],
                    Some(self.context.i32_type().into()),
                );
                self.builder
                    .build_call(
                        on_settle,
                        &[
                            dependency.into(),
                            wake.as_global_value().as_pointer_value().into(),
                            task.into(),
                        ],
                        "async.await.register",
                    )
                    .unwrap();
                self.builder
                    .build_return(Some(&self.context.i32_type().const_zero()))
                    .unwrap();
            }
        } else {
            self.async_frame_slots.push(HashMap::new());
            self.async_frame_string_ownership.push(HashMap::new());
            self.async_frame_tracked_copy_arrays.push(HashSet::new());
            self.async_frame_string_array_ownership.push(HashMap::new());
            for stmt in body {
                self.emit_stmt(stmt, poll)?;
            }
        }
        if !self.current_block_terminated() {
            if matches!(payload_type, Type::Void) {
                self.emit_async_void_ready(async_result);
            } else {
                self.builder.build_unreachable().unwrap();
            }
        }
        self.async_frame_slots.pop();
        self.async_frame_string_ownership.pop();
        self.async_frame_tracked_copy_arrays.pop();
        self.async_frame_string_array_ownership.pop();
        self.async_results.pop();
        self.return_types.pop();
        self.pop_scope();

        let function = *self
            .fns
            .get(name)
            .ok_or_else(|| format!("internal: async function `{name}` was not forward-declared"))?;
        // An `async main` still has the top-level declarations emitted into it
        // before its body. Appending a fresh entry block would orphan them:
        // they would sit in `main` with nothing to carry them into the driver
        // below and no terminator of their own, which is invalid IR. Carry on
        // from where they left off.
        let entry = self
            .main_continuation(function)
            .filter(|_| name == "main")
            .filter(|block| block.get_terminator().is_none())
            .unwrap_or_else(|| self.context.append_basic_block(function, "entry"));
        self.builder.position_at_end(entry);
        if name == "main" {
            self.emit_env_startup()?;
        }
        let pending = self.declare_libc_fn("rsts_promise_pending", &[], Some(pointer.into()));
        let promise = self
            .builder
            .build_call(pending, &[], "async.main.promise")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        let task_new = self.declare_libc_fn(
            "rsts_async_task_new",
            &[
                pointer.into(),
                pointer.into(),
                pointer.into(),
                pointer.into(),
            ],
            Some(pointer.into()),
        );
        let frame = if let Some(frame_type) = frame_type {
            let calloc = self.declare_libc_fn(
                "calloc",
                &[
                    self.context.i64_type().into(),
                    self.context.i64_type().into(),
                ],
                Some(pointer.into()),
            );
            let frame = self
                .builder
                .build_call(
                    calloc,
                    &[
                        self.context.i64_type().const_int(1, false).into(),
                        frame_type.size_of().unwrap().into(),
                    ],
                    "async.frame",
                )
                .unwrap()
                .try_as_basic_value()
                .basic()
                .unwrap()
                .into_pointer_value();
            let state_pointer = self
                .builder
                .build_struct_gep(frame_type, frame, 0, "async.frame.state")
                .unwrap();
            self.builder
                .build_store(state_pointer, self.context.i32_type().const_zero())
                .unwrap();
            for (index, parameter) in frame_params.iter().enumerate() {
                let slot = self
                    .builder
                    .build_struct_gep(
                        frame_type,
                        frame,
                        (index + 2) as u32,
                        "async.frame.param.store",
                    )
                    .unwrap();
                let value = function.get_nth_param(index as u32).unwrap();
                self.store_async_frame_parameter(function, parameter, slot, value)?;
            }
            frame
        } else {
            pointer.const_null()
        };
        let drop_frame = if let Some(frame_type) = frame_type {
            let wrapper_block = self.builder.get_insert_block().unwrap();
            let drop = self.emit_async_frame_drop(name, frame_type, &frame_params, &frame_locals);
            self.builder.position_at_end(wrapper_block);
            drop.as_global_value().as_pointer_value()
        } else {
            pointer.const_null()
        };
        let task = self
            .builder
            .build_call(
                task_new,
                &[
                    poll.as_global_value().as_pointer_value().into(),
                    drop_frame.into(),
                    frame.into(),
                    promise.into(),
                ],
                "async.main.task",
            )
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        let schedule = self.declare_libc_fn("rsts_async_task_schedule", &[pointer.into()], None);
        self.builder
            .build_call(schedule, &[task.into()], "")
            .unwrap();
        let block_on = self.declare_libc_fn(
            "rsts_async_block_on",
            &[pointer.into()],
            Some(self.context.i32_type().into()),
        );
        let task_free = self.declare_libc_fn("rsts_async_task_free", &[pointer.into()], None);
        self.builder
            .build_call(task_free, &[task.into()], "")
            .unwrap();
        if name == "main" {
            let status = self
                .builder
                .build_call(block_on, &[promise.into()], "async.main.status")
                .unwrap()
                .try_as_basic_value()
                .basic()
                .unwrap();
            let promise_free = self.declare_libc_fn("rsts_promise_free", &[pointer.into()], None);
            self.builder
                .build_call(promise_free, &[promise.into()], "")
                .unwrap();
            self.builder.build_return(Some(&status)).unwrap();
        } else {
            self.builder.build_return(Some(&promise)).unwrap();
        }
        Ok(())
    }

    fn store_async_frame_parameter(
        &mut self,
        function: FunctionValue<'ctx>,
        parameter: &AsyncFrameParam,
        slot: PointerValue<'ctx>,
        mut value: BasicValueEnum<'ctx>,
    ) -> Result<(), String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        if let Type::Optional(inner) = transparent_codegen_type(&parameter.ty) {
            if inner.is_copy() {
                let source = value.into_pointer_value();
                let origin = self.builder.get_insert_block().unwrap();
                let clone_block = self
                    .context
                    .append_basic_block(function, "async.param.optional.clone");
                let merge = self
                    .context
                    .append_basic_block(function, "async.param.optional.merge");
                let present = self
                    .builder
                    .build_is_not_null(source, "async.param.optional.present")
                    .unwrap();
                self.builder
                    .build_conditional_branch(present, clone_block, merge)
                    .unwrap();
                self.builder.position_at_end(clone_block);
                let cloned = self
                    .heap_alloc(self.llvm_type(inner), "async.param.optional.value")
                    .unwrap();
                let loaded = self
                    .builder
                    .build_load(self.llvm_type(inner), source, "async.param.optional.load")
                    .unwrap();
                self.builder.build_store(cloned, loaded).unwrap();
                self.builder.build_unconditional_branch(merge).unwrap();
                self.builder.position_at_end(merge);
                let phi = self
                    .builder
                    .build_phi(pointer, "async.param.optional")
                    .unwrap();
                phi.add_incoming(&[(&pointer.const_null(), origin), (&cloned, clone_block)]);
                value = phi.as_basic_value();
            }
        } else if async_promise_handle(&parameter.ty) {
            let retain = self.declare_libc_fn(
                "rsts_promise_retain",
                &[pointer.into()],
                Some(pointer.into()),
            );
            self.builder
                .build_call(
                    retain,
                    &[value.into_pointer_value().into()],
                    "async.frame.param.retain",
                )
                .unwrap();
        } else if matches!(transparent_codegen_type(&parameter.ty), Type::Str) {
            let strdup = self.declare_libc_fn("strdup", &[pointer.into()], Some(pointer.into()));
            value = self
                .builder
                .build_call(
                    strdup,
                    &[value.into_pointer_value().into()],
                    "async.frame.param.string.clone",
                )
                .unwrap()
                .try_as_basic_value()
                .basic()
                .unwrap();
        } else if let Type::Array(element) = transparent_codegen_type(&parameter.ty) {
            let string_elements = matches!(transparent_codegen_type(element), Type::Str);
            if parameter.rest && !string_elements {
                self.builder.build_store(slot, value).unwrap();
                return Ok(());
            }
            let array_type = self.llvm_type(&parameter.ty);
            let source = self
                .builder
                .build_alloca(array_type, "async.param.array.source")
                .unwrap();
            self.builder.build_store(source, value).unwrap();
            let status = if string_elements {
                let clone = self.declare_libc_fn(
                    "rsts_array_clone_strings",
                    &[pointer.into(), pointer.into()],
                    Some(self.context.i32_type().into()),
                );
                self.builder
                    .build_call(
                        clone,
                        &[source.into(), slot.into()],
                        "async.param.string.array.clone",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value()
            } else {
                let array = value.into_struct_value();
                let length = self
                    .builder
                    .build_extract_value(array, 1, "async.param.array.length")
                    .unwrap()
                    .into_int_value();
                let element_size = self.llvm_type(element).size_of().ok_or_else(|| {
                    "error: async array parameter element must be sized".to_string()
                })?;
                let clone = self.declare_libc_fn(
                    "rsts_array_slice",
                    &[
                        pointer.into(),
                        self.context.i64_type().into(),
                        self.context.i64_type().into(),
                        self.context.i64_type().into(),
                        pointer.into(),
                    ],
                    Some(self.context.i32_type().into()),
                );
                self.builder
                    .build_call(
                        clone,
                        &[
                            source.into(),
                            self.context.i64_type().const_zero().into(),
                            length.into(),
                            element_size.into(),
                            slot.into(),
                        ],
                        "async.param.array.clone",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value()
            };
            self.emit_abort_if_negative(status, "async parameter", "async.param.array")?;
            if parameter.rest && string_elements {
                let array = value.into_struct_value();
                let data = self
                    .builder
                    .build_extract_value(array, 0, "async.param.rest.array.data")
                    .unwrap()
                    .into_pointer_value();
                let free = self.declare_libc_fn("free", &[pointer.into()], None);
                self.builder.build_call(free, &[data.into()], "").unwrap();
            }
            return Ok(());
        } else if self.async_object_fields(&parameter.ty).is_some() {
            self.emit_async_clone_value_into(slot, value, &parameter.ty)?;
            return Ok(());
        }
        self.builder.build_store(slot, value).unwrap();
        Ok(())
    }

    fn bind_async_frame_parameter(
        &mut self,
        parameter: &AsyncFrameParam,
        slot: PointerValue<'ctx>,
    ) -> Result<(), String> {
        match &parameter.pattern {
            ParamPattern::Name(name) => {
                self.store_var(name, slot, parameter.ty.clone());
            }
            ParamPattern::Array(names) => {
                let Type::Array(element) = transparent_codegen_type(&parameter.ty) else {
                    return Err(
                        "error: async array destructure parameter must have array type".to_string(),
                    );
                };
                let array_type = self.llvm_type(&parameter.ty);
                let array = self
                    .builder
                    .build_load(array_type, slot, "async.param.array")
                    .map_err(|error| error.to_string())?
                    .into_struct_value();
                let data = self
                    .builder
                    .build_extract_value(array, 0, "async.param.array.data")
                    .unwrap()
                    .into_pointer_value();
                let length = self
                    .builder
                    .build_extract_value(array, 1, "async.param.array.length")
                    .unwrap()
                    .into_int_value();
                let element_type = self.resolve_type(element);
                let llvm_element = self.llvm_type(&element_type);
                for (index, name) in names.iter().enumerate() {
                    let index = self.context.i64_type().const_int(index as u64, false);
                    self.emit_array_bounds_check(index, length)?;
                    let binding = unsafe {
                        self.builder
                            .build_gep(llvm_element, data, &[index], name)
                            .unwrap()
                    };
                    self.store_var(name, binding, element_type.clone());
                }
            }
            ParamPattern::Object(names) => {
                let (fields, type_name) =
                    match transparent_codegen_type(&parameter.ty) {
                        Type::Named(name) => (
                            self.interfaces.get(name).cloned().unwrap_or_default(),
                            name.clone(),
                        ),
                        Type::Object(fields) => (fields.clone(), "{ ... }".to_string()),
                        _ => return Err(
                            "error: async object destructure parameter must have an object type"
                                .to_string(),
                        ),
                    };
                let object_type = self.llvm_type(&parameter.ty).into_struct_type();
                for name in names {
                    let index = fields
                        .iter()
                        .position(|field| field.name == *name)
                        .ok_or_else(|| {
                            format!("error: type `{type_name}` has no field `{name}`")
                        })?;
                    let field_type = self.resolve_type(&field_storage_type(&fields[index]));
                    let binding = self
                        .builder
                        .build_struct_gep(object_type, slot, index as u32, name)
                        .map_err(|error| error.to_string())?;
                    self.store_var(name, binding, field_type);
                }
            }
        }
        Ok(())
    }

    fn async_object_fields(&self, ty: &Type) -> Option<Vec<Field>> {
        match transparent_codegen_type(ty) {
            Type::Named(name) => self.interfaces.get(name).cloned(),
            Type::Object(fields) => Some(fields.clone()),
            _ => None,
        }
    }

    fn async_frame_object(&self, ty: &Type) -> bool {
        self.async_object_fields(ty).is_some_and(|fields| {
            fields.iter().all(|field| {
                let field_type = self.resolve_type(&field_storage_type(field));
                field_type.is_copy()
                    || matches!(transparent_codegen_type(&field_type), Type::Str)
                    || async_string_array(&field_type)
                    || self.async_frame_object(&field_type)
            })
        })
    }

    fn async_payload_supported(&self, ty: &Type) -> bool {
        let ty = self.resolve_type(ty);
        if matches!(transparent_codegen_type(&ty), Type::Void | Type::Str) || ty.is_copy() {
            return true;
        }
        match transparent_codegen_type(&ty) {
            Type::Array(element) => {
                element.is_copy() || matches!(transparent_codegen_type(element), Type::Str)
            }
            Type::Named(_) | Type::Object(_) => self.async_frame_object(&ty),
            _ => false,
        }
    }

    fn emit_async_frame_drop(
        &mut self,
        name: &str,
        frame_type: inkwell::types::StructType<'ctx>,
        frame_params: &[AsyncFrameParam],
        frame_locals: &[(String, Type, AsyncLocalStorage)],
    ) -> FunctionValue<'ctx> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let drop = self.module.add_function(
            &format!("__rsts_async_drop_{name}"),
            self.context.void_type().fn_type(&[pointer.into()], false),
            None,
        );
        let entry = self.context.append_basic_block(drop, "entry");
        self.builder.position_at_end(entry);
        let frame = drop.get_first_param().unwrap().into_pointer_value();
        let mut promise_fields = vec![(1usize, "dependency")];
        promise_fields.extend(
            frame_params
                .iter()
                .enumerate()
                .filter(|(_, parameter)| async_promise_handle(&parameter.ty))
                .map(|(index, parameter)| (index + 2, parameter.storage_name.as_str())),
        );
        promise_fields.extend(
            frame_locals
                .iter()
                .enumerate()
                .filter(|(_, (_, ty, _))| async_promise_handle(ty))
                .map(|(index, (field, _, _))| (index + frame_params.len() + 2, field.as_str())),
        );
        let promise_free = self.declare_libc_fn("rsts_promise_free", &[pointer.into()], None);
        for (index, field_name) in promise_fields {
            let slot = self
                .builder
                .build_struct_gep(
                    frame_type,
                    frame,
                    index as u32,
                    &format!("async.drop.{field_name}.slot"),
                )
                .unwrap();
            let value = self
                .builder
                .build_load(pointer, slot, &format!("async.drop.{field_name}"))
                .unwrap()
                .into_pointer_value();
            let release = self.context.append_basic_block(drop, "release.promise");
            let next = self.context.append_basic_block(drop, "next.promise");
            let present = self
                .builder
                .build_is_not_null(value, &format!("async.drop.{field_name}.present"))
                .unwrap();
            self.builder
                .build_conditional_branch(present, release, next)
                .unwrap();
            self.builder.position_at_end(release);
            self.builder
                .build_call(promise_free, &[value.into()], "")
                .unwrap();
            self.builder.build_unconditional_branch(next).unwrap();
            self.builder.position_at_end(next);
        }
        for (index, parameter) in frame_params
            .iter()
            .enumerate()
            .filter(|(_, parameter)| matches!(transparent_codegen_type(&parameter.ty), Type::Str))
        {
            let field_name = &parameter.storage_name;
            let slot = self
                .builder
                .build_struct_gep(
                    frame_type,
                    frame,
                    (index + 2) as u32,
                    &format!("async.drop.{field_name}.slot"),
                )
                .unwrap();
            let value = self
                .builder
                .build_load(pointer, slot, &format!("async.drop.{field_name}"))
                .unwrap()
                .into_pointer_value();
            let release = self.context.append_basic_block(drop, "release.string");
            let next = self.context.append_basic_block(drop, "next.string");
            let present = self
                .builder
                .build_is_not_null(value, &format!("async.drop.{field_name}.present"))
                .unwrap();
            self.builder
                .build_conditional_branch(present, release, next)
                .unwrap();
            self.builder.position_at_end(release);
            let free = self.declare_libc_fn("free", &[pointer.into()], None);
            self.builder.build_call(free, &[value.into()], "").unwrap();
            self.builder.build_unconditional_branch(next).unwrap();
            self.builder.position_at_end(next);
        }
        for (index, (local_name, _, _storage)) in
            frame_locals
                .iter()
                .enumerate()
                .filter(|(_, (_, ty, storage))| {
                    matches!(storage, AsyncLocalStorage::OwnedString)
                        && matches!(transparent_codegen_type(ty), Type::Str)
                })
        {
            let slot = self
                .builder
                .build_struct_gep(
                    frame_type,
                    frame,
                    (index + frame_params.len() + 2) as u32,
                    &format!("async.drop.{local_name}.slot"),
                )
                .unwrap();
            let value = self
                .builder
                .build_load(pointer, slot, &format!("async.drop.{local_name}"))
                .unwrap()
                .into_pointer_value();
            let release = self
                .context
                .append_basic_block(drop, "release.local.string");
            let next = self.context.append_basic_block(drop, "next.local.string");
            let present = self
                .builder
                .build_is_not_null(value, &format!("async.drop.{local_name}.present"))
                .unwrap();
            self.builder
                .build_conditional_branch(present, release, next)
                .unwrap();
            self.builder.position_at_end(release);
            let free = self.declare_libc_fn("free", &[pointer.into()], None);
            self.builder.build_call(free, &[value.into()], "").unwrap();
            self.builder.build_unconditional_branch(next).unwrap();
            self.builder.position_at_end(next);
        }
        let mut ownership_index = frame_params.len() + frame_locals.len() + 2;
        for (index, (local_name, _, storage)) in frame_locals.iter().enumerate() {
            if !matches!(storage, AsyncLocalStorage::TrackedString) {
                continue;
            }
            let slot = self
                .builder
                .build_struct_gep(
                    frame_type,
                    frame,
                    (index + frame_params.len() + 2) as u32,
                    &format!("async.drop.{local_name}.slot"),
                )
                .unwrap();
            let ownership = self
                .builder
                .build_struct_gep(
                    frame_type,
                    frame,
                    ownership_index as u32,
                    &format!("async.drop.{local_name}.owned.slot"),
                )
                .unwrap();
            ownership_index += 1;
            let owned = self
                .builder
                .build_load(
                    self.context.bool_type(),
                    ownership,
                    &format!("async.drop.{local_name}.owned"),
                )
                .unwrap()
                .into_int_value();
            let release = self
                .context
                .append_basic_block(drop, "release.tracked.local.string");
            let next = self
                .context
                .append_basic_block(drop, "next.tracked.local.string");
            self.builder
                .build_conditional_branch(owned, release, next)
                .unwrap();
            self.builder.position_at_end(release);
            let value = self
                .builder
                .build_load(pointer, slot, &format!("async.drop.{local_name}"))
                .unwrap()
                .into_pointer_value();
            let free = self.declare_libc_fn("free", &[pointer.into()], None);
            self.builder.build_call(free, &[value.into()], "").unwrap();
            self.builder.build_unconditional_branch(next).unwrap();
            self.builder.position_at_end(next);
        }
        for (index, (local_name, local_type, storage)) in frame_locals.iter().enumerate() {
            if !matches!(
                storage,
                AsyncLocalStorage::CopyArray
                    | AsyncLocalStorage::TrackedCopyArray
                    | AsyncLocalStorage::StaticStringArray
            ) {
                continue;
            }
            let slot = self
                .builder
                .build_struct_gep(
                    frame_type,
                    frame,
                    (index + frame_params.len() + 2) as u32,
                    &format!("async.drop.{local_name}.slot"),
                )
                .unwrap();
            let array = self
                .builder
                .build_load(
                    self.llvm_type(local_type),
                    slot,
                    &format!("async.drop.{local_name}"),
                )
                .unwrap()
                .into_struct_value();
            let data = self
                .builder
                .build_extract_value(array, 0, &format!("async.drop.{local_name}.data"))
                .unwrap()
                .into_pointer_value();
            let release = self.context.append_basic_block(drop, "release.local.array");
            let next = self.context.append_basic_block(drop, "next.local.array");
            let present = self
                .builder
                .build_is_not_null(data, &format!("async.drop.{local_name}.present"))
                .unwrap();
            self.builder
                .build_conditional_branch(present, release, next)
                .unwrap();
            self.builder.position_at_end(release);
            let free = self.declare_libc_fn("free", &[pointer.into()], None);
            self.builder.build_call(free, &[data.into()], "").unwrap();
            self.builder.build_unconditional_branch(next).unwrap();
            self.builder.position_at_end(next);
        }
        let drop_owned_string_array =
            self.declare_libc_fn("rsts_array_drop_string_contents", &[pointer.into()], None);
        for (index, (local_name, _, storage)) in frame_locals.iter().enumerate() {
            if !matches!(storage, AsyncLocalStorage::OwnedStringArray) {
                continue;
            }
            let slot = self
                .builder
                .build_struct_gep(
                    frame_type,
                    frame,
                    (index + frame_params.len() + 2) as u32,
                    &format!("async.drop.{local_name}.slot"),
                )
                .unwrap();
            self.builder
                .build_call(drop_owned_string_array, &[slot.into()], "")
                .unwrap();
        }
        for (index, (local_name, local_type, storage)) in frame_locals.iter().enumerate() {
            if !matches!(storage, AsyncLocalStorage::TrackedStringArray) {
                continue;
            }
            let slot = self
                .builder
                .build_struct_gep(
                    frame_type,
                    frame,
                    (index + frame_params.len() + 2) as u32,
                    &format!("async.drop.{local_name}.slot"),
                )
                .unwrap();
            let mode_slot = self
                .builder
                .build_struct_gep(
                    frame_type,
                    frame,
                    ownership_index as u32,
                    &format!("async.drop.{local_name}.array.ownership.slot"),
                )
                .unwrap();
            ownership_index += 1;
            let mode = self
                .builder
                .build_load(
                    self.context.i8_type(),
                    mode_slot,
                    &format!("async.drop.{local_name}.array.ownership"),
                )
                .unwrap()
                .into_int_value();
            let release_deep = self
                .context
                .append_basic_block(drop, "release.tracked.local.string.array.deep");
            let check_shallow = self
                .context
                .append_basic_block(drop, "check.tracked.local.string.array.shallow");
            let release_shallow = self
                .context
                .append_basic_block(drop, "release.tracked.local.string.array.shallow");
            let next = self
                .context
                .append_basic_block(drop, "next.tracked.local.string.array");
            let deep = self
                .builder
                .build_int_compare(
                    inkwell::IntPredicate::EQ,
                    mode,
                    self.context.i8_type().const_int(2, false),
                    &format!("async.drop.{local_name}.array.deep"),
                )
                .unwrap();
            self.builder
                .build_conditional_branch(deep, release_deep, check_shallow)
                .unwrap();
            self.builder.position_at_end(release_deep);
            self.builder
                .build_call(drop_owned_string_array, &[slot.into()], "")
                .unwrap();
            self.builder.build_unconditional_branch(next).unwrap();
            self.builder.position_at_end(check_shallow);
            let shallow = self
                .builder
                .build_int_compare(
                    inkwell::IntPredicate::EQ,
                    mode,
                    self.context.i8_type().const_int(1, false),
                    &format!("async.drop.{local_name}.array.shallow"),
                )
                .unwrap();
            self.builder
                .build_conditional_branch(shallow, release_shallow, next)
                .unwrap();
            self.builder.position_at_end(release_shallow);
            let array = self
                .builder
                .build_load(
                    self.llvm_type(local_type),
                    slot,
                    &format!("async.drop.{local_name}"),
                )
                .unwrap()
                .into_struct_value();
            let data = self
                .builder
                .build_extract_value(array, 0, &format!("async.drop.{local_name}.data"))
                .unwrap()
                .into_pointer_value();
            let free = self.declare_libc_fn("free", &[pointer.into()], None);
            self.builder.build_call(free, &[data.into()], "").unwrap();
            self.builder.build_unconditional_branch(next).unwrap();
            self.builder.position_at_end(next);
        }
        for (index, (local_name, local_type, storage)) in frame_locals.iter().enumerate() {
            if !matches!(storage, AsyncLocalStorage::StaticObject) {
                continue;
            }
            let Some(fields) = self.async_object_fields(local_type) else {
                continue;
            };
            let object_type = self.llvm_type(local_type).into_struct_type();
            let object_slot = self
                .builder
                .build_struct_gep(
                    frame_type,
                    frame,
                    (index + frame_params.len() + 2) as u32,
                    &format!("async.drop.{local_name}.slot"),
                )
                .unwrap();
            for (field_index, field) in fields.iter().enumerate() {
                let field_type = self.resolve_type(&field_storage_type(field));
                if !async_string_array(&field_type) {
                    continue;
                }
                let field_slot = self
                    .builder
                    .build_struct_gep(
                        object_type,
                        object_slot,
                        field_index as u32,
                        &format!("async.drop.{local_name}.{}.slot", field.name),
                    )
                    .unwrap();
                let array = self
                    .builder
                    .build_load(
                        self.llvm_type(&field_type),
                        field_slot,
                        &format!("async.drop.{local_name}.{}", field.name),
                    )
                    .unwrap()
                    .into_struct_value();
                let data = self
                    .builder
                    .build_extract_value(
                        array,
                        0,
                        &format!("async.drop.{local_name}.{}.data", field.name),
                    )
                    .unwrap()
                    .into_pointer_value();
                let release = self
                    .context
                    .append_basic_block(drop, "release.static.object.string.array");
                let next = self
                    .context
                    .append_basic_block(drop, "next.static.object.string.array");
                let present = self
                    .builder
                    .build_is_not_null(
                        data,
                        &format!("async.drop.{local_name}.{}.present", field.name),
                    )
                    .unwrap();
                self.builder
                    .build_conditional_branch(present, release, next)
                    .unwrap();
                self.builder.position_at_end(release);
                let free = self.declare_libc_fn("free", &[pointer.into()], None);
                self.builder.build_call(free, &[data.into()], "").unwrap();
                self.builder.build_unconditional_branch(next).unwrap();
                self.builder.position_at_end(next);
            }
        }
        for (index, parameter) in frame_params
            .iter()
            .enumerate()
            .filter(|(_, parameter)| async_optional_copy(&parameter.ty))
        {
            let field_name = &parameter.storage_name;
            let slot = self
                .builder
                .build_struct_gep(
                    frame_type,
                    frame,
                    (index + 2) as u32,
                    &format!("async.drop.{field_name}.slot"),
                )
                .unwrap();
            let value = self
                .builder
                .build_load(pointer, slot, &format!("async.drop.{field_name}"))
                .unwrap()
                .into_pointer_value();
            let release = self.context.append_basic_block(drop, "release.optional");
            let next = self.context.append_basic_block(drop, "next.optional");
            let present = self
                .builder
                .build_is_not_null(value, &format!("async.drop.{field_name}.present"))
                .unwrap();
            self.builder
                .build_conditional_branch(present, release, next)
                .unwrap();
            self.builder.position_at_end(release);
            let free = self.declare_libc_fn("free", &[pointer.into()], None);
            self.builder.build_call(free, &[value.into()], "").unwrap();
            self.builder.build_unconditional_branch(next).unwrap();
            self.builder.position_at_end(next);
        }
        for (index, parameter) in frame_params
            .iter()
            .enumerate()
            .filter(|(_, parameter)| async_copy_array(&parameter.ty))
        {
            let field_name = &parameter.storage_name;
            let slot = self
                .builder
                .build_struct_gep(
                    frame_type,
                    frame,
                    (index + 2) as u32,
                    &format!("async.drop.{field_name}.slot"),
                )
                .unwrap();
            let array = self
                .builder
                .build_load(
                    self.llvm_type(&parameter.ty),
                    slot,
                    &format!("async.drop.{field_name}"),
                )
                .unwrap()
                .into_struct_value();
            let data = self
                .builder
                .build_extract_value(array, 0, &format!("async.drop.{field_name}.data"))
                .unwrap()
                .into_pointer_value();
            let release = self.context.append_basic_block(drop, "release.array");
            let next = self.context.append_basic_block(drop, "next.array");
            let present = self
                .builder
                .build_is_not_null(data, &format!("async.drop.{field_name}.present"))
                .unwrap();
            self.builder
                .build_conditional_branch(present, release, next)
                .unwrap();
            self.builder.position_at_end(release);
            let free = self.declare_libc_fn("free", &[pointer.into()], None);
            self.builder.build_call(free, &[data.into()], "").unwrap();
            self.builder.build_unconditional_branch(next).unwrap();
            self.builder.position_at_end(next);
        }
        let drop_string_array =
            self.declare_libc_fn("rsts_array_drop_string_contents", &[pointer.into()], None);
        for (index, parameter) in frame_params
            .iter()
            .enumerate()
            .filter(|(_, parameter)| async_string_array(&parameter.ty))
        {
            let slot = self
                .builder
                .build_struct_gep(
                    frame_type,
                    frame,
                    (index + 2) as u32,
                    &format!("async.drop.{}.slot", parameter.storage_name),
                )
                .unwrap();
            self.builder
                .build_call(drop_string_array, &[slot.into()], "")
                .unwrap();
        }
        for (parameter_index, parameter) in frame_params.iter().enumerate() {
            if self.async_object_fields(&parameter.ty).is_none() {
                continue;
            }
            let object_slot = self
                .builder
                .build_struct_gep(
                    frame_type,
                    frame,
                    (parameter_index + 2) as u32,
                    &format!("async.drop.{}.slot", parameter.storage_name),
                )
                .unwrap();
            self.emit_async_drop_value_in_place(drop, object_slot, &parameter.ty)
                .unwrap();
        }
        let free = self.declare_libc_fn("free", &[pointer.into()], None);
        self.builder.build_call(free, &[frame.into()], "").unwrap();
        self.builder.build_return(None).unwrap();
        drop
    }

    pub(super) fn emit_async_void_ready(&mut self, result: PointerValue<'ctx>) {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let fulfill = self.declare_libc_fn(
            "rsts_promise_fulfill",
            &[pointer.into(), pointer.into(), pointer.into()],
            Some(self.context.i32_type().into()),
        );
        self.builder
            .build_call(
                fulfill,
                &[
                    result.into(),
                    pointer.const_null().into(),
                    pointer.const_null().into(),
                ],
                "async.fulfill.void",
            )
            .unwrap();
        self.builder
            .build_return(Some(&self.context.i32_type().const_int(1, false)))
            .unwrap();
    }

    pub(super) fn emit_async_value_ready(
        &mut self,
        result: PointerValue<'ctx>,
        value: BasicValueEnum<'ctx>,
        value_type: &Type,
    ) {
        self.emit_async_value_ready_with_ownership(result, value, value_type, false);
    }

    fn emit_async_transferred_value_ready(
        &mut self,
        result: PointerValue<'ctx>,
        value: BasicValueEnum<'ctx>,
        value_type: &Type,
    ) {
        self.emit_async_value_ready_with_ownership(result, value, value_type, true);
    }

    fn emit_async_error_binding(
        &mut self,
        dependency: PointerValue<'ctx>,
        binding: &str,
        binding_type: &Type,
    ) -> Result<AsyncErrorCleanup<'ctx>, String> {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let resolved = self.resolve_type(binding_type);
        if matches!(&resolved, Type::Named(name) if name == "AggregateError") {
            let clone = self.declare_libc_fn(
                "rsts_promise_clone_aggregate_error",
                &[pointer.into()],
                Some(pointer.into()),
            );
            let aggregate = self
                .builder
                .build_call(clone, &[dependency.into()], "async.aggregate.error.clone")
                .unwrap()
                .try_as_basic_value()
                .basic()
                .unwrap()
                .into_pointer_value();
            let value = self
                .builder
                .build_load(
                    self.llvm_type(&resolved),
                    aggregate,
                    "async.aggregate.error",
                )
                .unwrap();
            let slot = self
                .builder
                .build_alloca(self.llvm_type(&resolved), binding)
                .unwrap();
            self.builder.build_store(slot, value).unwrap();
            self.store_var(binding, slot, resolved);
            return Ok(AsyncErrorCleanup {
                pointer: aggregate,
                aggregate: true,
            });
        }
        let error_message = self.declare_libc_fn(
            "rsts_promise_error_message",
            &[pointer.into()],
            Some(pointer.into()),
        );
        let message = self
            .builder
            .build_call(error_message, &[dependency.into()], "async.error.message")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        let strdup = self.declare_libc_fn("strdup", &[pointer.into()], Some(pointer.into()));
        let owned_message = self
            .builder
            .build_call(strdup, &[message.into()], "async.error.message.clone")
            .unwrap()
            .try_as_basic_value()
            .basic()
            .unwrap()
            .into_pointer_value();
        let value: BasicValueEnum<'ctx> = match &resolved {
            Type::Named(name) if name == "Error" => self
                .builder
                .build_insert_value(
                    self.llvm_type(&resolved).into_struct_type().const_zero(),
                    owned_message,
                    0,
                    "async.error",
                )
                .map_err(|error| {
                    format!("error: failed to construct async `Error` binding: {error}")
                })?
                .into_struct_value()
                .into(),
            Type::Str => owned_message.into(),
            _ => {
                return Err(format!(
                    "error: async catch binding `{binding}` must use `Error` until aggregate materialization is available"
                ));
            }
        };
        let slot = self
            .builder
            .build_alloca(self.llvm_type(&resolved), binding)
            .unwrap();
        self.builder.build_store(slot, value).unwrap();
        self.store_var(binding, slot, resolved);
        Ok(AsyncErrorCleanup {
            pointer: owned_message,
            aggregate: false,
        })
    }

    fn emit_async_error_cleanup(&mut self, cleanup: &AsyncErrorCleanup<'ctx>) {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let free = self.declare_libc_fn(
            if cleanup.aggregate {
                "rsts_drop_async_aggregate_error"
            } else {
                "free"
            },
            &[pointer.into()],
            None,
        );
        self.builder
            .build_call(free, &[cleanup.pointer.into()], "")
            .unwrap();
    }

    fn emit_async_value_ready_with_ownership(
        &mut self,
        result: PointerValue<'ctx>,
        value: BasicValueEnum<'ctx>,
        value_type: &Type,
        transferred: bool,
    ) {
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let payload = self
            .heap_alloc(self.llvm_type(value_type), "async.payload")
            .unwrap();
        if transferred {
            self.builder.build_store(payload, value).unwrap();
        } else {
            self.emit_async_clone_value_into(payload, value, value_type)
                .unwrap();
        }
        let drop_symbol = match transparent_codegen_type(value_type) {
            Type::Str => "rsts_drop_async_string",
            Type::Array(element) if element.is_copy() => "rsts_drop_async_copy_array",
            Type::Array(element) if matches!(transparent_codegen_type(element), Type::Str) => {
                "rsts_drop_async_string_array"
            }
            Type::Named(_) | Type::Object(_) => {
                let drop_payload = self.emit_async_object_payload_drop(value_type).unwrap();
                let fulfill = self.declare_libc_fn(
                    "rsts_promise_fulfill",
                    &[pointer.into(), pointer.into(), pointer.into()],
                    Some(self.context.i32_type().into()),
                );
                self.builder
                    .build_call(
                        fulfill,
                        &[
                            result.into(),
                            payload.into(),
                            drop_payload.as_global_value().as_pointer_value().into(),
                        ],
                        "async.fulfill.value",
                    )
                    .unwrap();
                self.builder
                    .build_return(Some(&self.context.i32_type().const_int(1, false)))
                    .unwrap();
                return;
            }
            _ => "rsts_drop_async_box",
        };
        let drop_payload = self.declare_libc_fn(drop_symbol, &[pointer.into()], None);
        let fulfill = self.declare_libc_fn(
            "rsts_promise_fulfill",
            &[pointer.into(), pointer.into(), pointer.into()],
            Some(self.context.i32_type().into()),
        );
        self.builder
            .build_call(
                fulfill,
                &[
                    result.into(),
                    payload.into(),
                    drop_payload.as_global_value().as_pointer_value().into(),
                ],
                "async.fulfill.value",
            )
            .unwrap();
        self.builder
            .build_return(Some(&self.context.i32_type().const_int(1, false)))
            .unwrap();
    }

    fn emit_async_clone_value_into(
        &mut self,
        destination: PointerValue<'ctx>,
        value: BasicValueEnum<'ctx>,
        ty: &Type,
    ) -> Result<(), String> {
        let ty = self.resolve_type(ty);
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        match transparent_codegen_type(&ty) {
            Type::Str => {
                let strdup =
                    self.declare_libc_fn("strdup", &[pointer.into()], Some(pointer.into()));
                let cloned = self
                    .builder
                    .build_call(
                        strdup,
                        &[value.into_pointer_value().into()],
                        "async.payload.string.clone",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap();
                self.builder.build_store(destination, cloned).unwrap();
            }
            Type::Array(element) if matches!(transparent_codegen_type(element), Type::Str) => {
                let source = self
                    .builder
                    .build_alloca(self.llvm_type(&ty), "async.payload.string.array.source")
                    .unwrap();
                self.builder.build_store(source, value).unwrap();
                let clone = self.declare_libc_fn(
                    "rsts_array_clone_strings",
                    &[pointer.into(), pointer.into()],
                    Some(self.context.i32_type().into()),
                );
                let status = self
                    .builder
                    .build_call(
                        clone,
                        &[source.into(), destination.into()],
                        "async.payload.string.array.clone",
                    )
                    .unwrap()
                    .try_as_basic_value()
                    .basic()
                    .unwrap()
                    .into_int_value();
                self.emit_abort_if_negative(status, "async payload", "async.payload.string.array")?;
            }
            Type::Named(_) | Type::Object(_) => {
                let fields = self.async_object_fields(&ty).ok_or_else(|| {
                    format!("internal: async object payload `{ty}` has no fields")
                })?;
                let object_type = self.llvm_type(&ty).into_struct_type();
                let object = value.into_struct_value();
                for (index, field) in fields.iter().enumerate() {
                    let field_type = self.resolve_type(&field_storage_type(field));
                    let field_value = self
                        .builder
                        .build_extract_value(
                            object,
                            index as u32,
                            &format!("async.payload.{}.value", field.name),
                        )
                        .map_err(|error| error.to_string())?;
                    let field_destination = self
                        .builder
                        .build_struct_gep(
                            object_type,
                            destination,
                            index as u32,
                            &format!("async.payload.{}.slot", field.name),
                        )
                        .map_err(|error| error.to_string())?;
                    self.emit_async_clone_value_into(field_destination, field_value, &field_type)?;
                }
            }
            _ => {
                self.builder.build_store(destination, value).unwrap();
            }
        }
        Ok(())
    }

    fn emit_async_object_payload_drop(&mut self, ty: &Type) -> Result<FunctionValue<'ctx>, String> {
        let symbol = format!(
            "__rsts_drop_async_payload_{}",
            mangle_type(&self.resolve_type(ty))
        );
        if let Some(function) = self.module.get_function(&symbol) {
            return Ok(function);
        }
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        let function = self.module.add_function(
            &symbol,
            self.context.void_type().fn_type(&[pointer.into()], false),
            None,
        );
        let entry = self.context.append_basic_block(function, "entry");
        let outer_block = self.builder.get_insert_block();
        self.builder.position_at_end(entry);
        let payload = function.get_first_param().unwrap().into_pointer_value();
        self.emit_async_drop_value_in_place(function, payload, ty)?;
        let free = self.declare_libc_fn("free", &[pointer.into()], None);
        self.builder
            .build_call(free, &[payload.into()], "")
            .unwrap();
        self.builder.build_return(None).unwrap();
        if let Some(block) = outer_block {
            self.builder.position_at_end(block);
        }
        Ok(function)
    }

    fn emit_async_drop_value_in_place(
        &mut self,
        function: FunctionValue<'ctx>,
        slot: PointerValue<'ctx>,
        ty: &Type,
    ) -> Result<(), String> {
        let ty = self.resolve_type(ty);
        let pointer = self.context.ptr_type(inkwell::AddressSpace::default());
        match transparent_codegen_type(&ty) {
            Type::Str => {
                let value = self
                    .builder
                    .build_load(pointer, slot, "async.payload.drop.string")
                    .map_err(|error| error.to_string())?
                    .into_pointer_value();
                let release = self.context.append_basic_block(function, "drop.string");
                let next = self
                    .context
                    .append_basic_block(function, "drop.string.next");
                let present = self
                    .builder
                    .build_is_not_null(value, "async.payload.drop.string.present")
                    .unwrap();
                self.builder
                    .build_conditional_branch(present, release, next)
                    .unwrap();
                self.builder.position_at_end(release);
                let free = self.declare_libc_fn("free", &[pointer.into()], None);
                self.builder.build_call(free, &[value.into()], "").unwrap();
                self.builder.build_unconditional_branch(next).unwrap();
                self.builder.position_at_end(next);
            }
            Type::Array(element) if matches!(transparent_codegen_type(element), Type::Str) => {
                let drop_array = self.declare_libc_fn(
                    "rsts_array_drop_string_contents",
                    &[pointer.into()],
                    None,
                );
                self.builder
                    .build_call(drop_array, &[slot.into()], "")
                    .unwrap();
            }
            Type::Named(_) | Type::Object(_) => {
                let fields = self.async_object_fields(&ty).ok_or_else(|| {
                    format!("internal: async object payload `{ty}` has no fields")
                })?;
                let object_type = self.llvm_type(&ty).into_struct_type();
                for (index, field) in fields.iter().enumerate() {
                    let field_type = self.resolve_type(&field_storage_type(field));
                    if field_type.is_copy() {
                        continue;
                    }
                    let field_slot = self
                        .builder
                        .build_struct_gep(
                            object_type,
                            slot,
                            index as u32,
                            &format!("async.payload.drop.{}.slot", field.name),
                        )
                        .map_err(|error| error.to_string())?;
                    self.emit_async_drop_value_in_place(function, field_slot, &field_type)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) fn ensure_main_and_emit(&mut self, stmt: &Stmt) -> Result<(), String> {
        let main_fn = self.ensure_main_block()?;
        self.emit_stmt(stmt, main_fn)?;
        self.remember_main_continuation();
        Ok(())
    }

    /// Where emission into `main` left off, so the next thing emitted into it
    /// carries on from there.
    ///
    /// This is *not* the last block appended to `main`. A top-level declaration
    /// with a validator appends its failure block — which ends in a `throw` —
    /// after the block that carries on, so resuming at "the last block" resumes
    /// inside code that has already left the function. That is why a module-level
    /// `const` of a decorated interface used to fail to compile.
    fn remember_main_continuation(&mut self) {
        let main = self.module.get_function("main");
        if let Some(block) = self.builder.get_insert_block() {
            if block.get_parent() == main {
                self.main_block = Some(block);
            }
        }
    }

    fn main_continuation(&self, main: FunctionValue<'ctx>) -> Option<BasicBlock<'ctx>> {
        self.main_block
            .filter(|block| block.get_parent() == Some(main))
            .or_else(|| main.get_last_basic_block())
    }

    pub(super) fn ensure_main_block(&mut self) -> Result<FunctionValue<'ctx>, String> {
        let main_fn = if let Some(f) = self.module.get_function("main") {
            let current_function = self
                .builder
                .get_insert_block()
                .and_then(|block| block.get_parent());
            if current_function == Some(f) {
                // Already emitting into `main`. If its current block is already
                // terminated, the user wrote an explicit `main` function whose
                // body has returned; trailing top-level statements would land
                // after that `ret`, so reject them with a clear diagnostic
                // instead of producing invalid IR.
                if self.current_block_terminated() {
                    return Err(
                        "error: an explicit `main` function runs automatically as the entry point; remove the trailing top-level statement (e.g. the `main()` call)"
                            .to_string(),
                    );
                }
            } else {
                let block = self
                    .main_continuation(f)
                    .unwrap_or_else(|| self.context.append_basic_block(f, "entry"));
                if block.get_terminator().is_some() {
                    return Err(
                        "error: an explicit `main` function runs automatically as the entry point; remove the trailing top-level statement (e.g. the `main()` call)"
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
        // Env loading and validation run before any user code. The emission
        // consumes the pending startup work, so it happens exactly once, on
        // the first block of `main`.
        self.emit_env_startup()?;
        Ok(main_fn)
    }

    pub(super) fn ensure_main_and_emit_global_var(&mut self, stmt: &Stmt) -> Result<(), String> {
        let Stmt {
            kind: StmtKind::VarDecl {
                name, ty, value, ..
            },
            ..
        } = stmt
        else {
            unreachable!()
        };
        self.ensure_main_block()?;
        let global = self
            .module
            .get_global(name)
            .ok_or_else(|| format!("internal: global `{name}` was not forward-declared"))?;
        // Deferred initialization keeps the global's zero initializer until the
        // first assignment (guaranteed before any read by the checker).
        if let Some(value) = value {
            let resolved_ty = self.resolve_binding_type(ty, Some(value))?;
            let value = self.emit_expr_as(value, &resolved_ty)?;
            self.builder
                .build_store(global.as_pointer_value(), value)
                .unwrap();
        }
        self.remember_main_continuation();
        Ok(())
    }

    pub(super) fn finish_main(&self) {
        let Some(main) = self.module.get_function("main") else {
            return;
        };
        // Close the block the builder is emitting into, which is not always the
        // last block appended to `main`: a nested `else if` appends the inner
        // branch blocks after the outer merge block, leaving that merge block
        // last in the builder but not last in the function.
        let block = self
            .builder
            .get_insert_block()
            .filter(|block| block.get_parent() == Some(main))
            .or_else(|| self.main_continuation(main));
        let Some(block) = block else {
            return;
        };
        if block.get_terminator().is_none() {
            self.builder.position_at_end(block);
            self.builder
                .build_return(Some(&self.context.i32_type().const_zero()))
                .unwrap();
        }
    }
}

/// The expression of the first `return` that carries a value, looking through
/// nested blocks. A function whose returns are all bare (or absent) is `void`.
fn first_value_return(body: &[Stmt]) -> Option<&Expr> {
    fn in_expr(expr: &Expr) -> Option<&Expr> {
        match expr.kind() {
            ExprKind::If {
                then_block,
                else_block,
                ..
            } => first_value_return(then_block)
                .or_else(|| else_block.as_deref().and_then(first_value_return)),
            _ => None,
        }
    }

    body.iter().find_map(|stmt| match stmt {
        Stmt {
            kind: StmtKind::Return(value),
            ..
        } => value.as_ref(),
        Stmt {
            kind: StmtKind::Expr(expr),
            ..
        } => in_expr(expr),
        Stmt {
            kind: StmtKind::While { body, .. },
            ..
        }
        | Stmt {
            kind: StmtKind::DoWhile { body, .. },
            ..
        } => first_value_return(body),
        Stmt {
            kind: StmtKind::For { body, .. },
            ..
        }
        | Stmt {
            kind: StmtKind::ForOf { body, .. },
            ..
        }
        | Stmt {
            kind: StmtKind::ForIn { body, .. },
            ..
        } => first_value_return(body),
        Stmt {
            kind:
                StmtKind::TryCatch {
                    try_body,
                    catch_body,
                    finally_body,
                    ..
                },
            ..
        } => first_value_return(try_body)
            .or_else(|| first_value_return(catch_body))
            .or_else(|| finally_body.as_deref().and_then(first_value_return)),
        Stmt {
            kind: StmtKind::Switch { cases, default, .. },
            ..
        } => cases
            .iter()
            .find_map(|case| first_value_return(&case.body))
            .or_else(|| default.as_deref().and_then(first_value_return)),
        Stmt {
            kind: StmtKind::Match { arms, default, .. },
            ..
        } => arms
            .iter()
            .find_map(|arm| first_value_return(&arm.body))
            .or_else(|| default.as_deref().and_then(first_value_return)),
        _ => None,
    })
}

/// With opaque pointers (LLVM 15+), all address-space-0 pointer types are
/// interchangeable.  Return a suitable pointer type for a `build_pointer_cast`.
#[allow(deprecated)]
fn basic_type_to_ptr_type<'ctx>(ty: BasicTypeEnum<'ctx>) -> PointerType<'ctx> {
    use inkwell::AddressSpace;
    // LLVM 15 deprecated the per-type ptr_type() methods, but there is no
    // equivalent on BasicTypeEnum yet, so we match each variant individually.
    match ty {
        BasicTypeEnum::PointerType(t) => t,
        BasicTypeEnum::IntType(t) => t.ptr_type(AddressSpace::default()),
        BasicTypeEnum::FloatType(t) => t.ptr_type(AddressSpace::default()),
        BasicTypeEnum::StructType(t) => t.ptr_type(AddressSpace::default()),
        BasicTypeEnum::ArrayType(t) => t.ptr_type(AddressSpace::default()),
        BasicTypeEnum::VectorType(t) => t.ptr_type(AddressSpace::default()),
        BasicTypeEnum::ScalableVectorType(t) => t.ptr_type(AddressSpace::default()),
    }
}

fn align_to(value: usize, alignment: usize) -> usize {
    if alignment <= 1 {
        value
    } else {
        value.div_ceil(alignment) * alignment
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

fn validate_async_codegen_support(program: &Program) -> Result<(), String> {
    for item in &program.items {
        validate_codegen_item(item)?;
    }
    Ok(())
}

fn validate_codegen_item(item: &Item) -> Result<(), String> {
    match item {
        Item::InterfaceDecl { fields, .. } => {
            for field in fields {
                validate_codegen_type(&field.ty)?;
            }
        }
        Item::TypeAlias { ty, .. } => validate_codegen_type(ty)?,
        Item::EnumDecl { .. } => {}
        Item::FnDecl {
            name,
            is_async,
            params,
            ret_type,
            body,
            ..
        } => {
            if *is_async {
                let Some(payload) = promise_payload_type(ret_type) else {
                    return Err(
                        "error: async codegen requires a `Promise<T>` return type".to_string()
                    );
                };
                if name == "main" && (!params.is_empty() || !matches!(payload, Type::Void)) {
                    return Err(
                        "error: `async main` must have no parameters and return `Promise<void>`"
                            .to_string(),
                    );
                }
            }
            for param in params {
                validate_codegen_type(&param.ty)?;
                if let Some(default_value) = &param.default_value {
                    validate_codegen_expr(default_value)?;
                }
            }
            if !*is_async {
                validate_codegen_type(ret_type)?;
            }
            if *is_async {
                validate_async_codegen_stmts(body)?;
            } else {
                validate_codegen_stmts(body)?;
            }
        }
        Item::Stmt(stmt) => validate_codegen_stmt(stmt)?,
    }
    Ok(())
}

fn validate_codegen_stmts(stmts: &[Stmt]) -> Result<(), String> {
    for stmt in stmts {
        validate_codegen_stmt(stmt)?;
    }
    Ok(())
}

fn validate_async_codegen_stmts(stmts: &[Stmt]) -> Result<(), String> {
    for stmt in stmts {
        match stmt.kind() {
            StmtKind::VarDecl {
                value: Some(value), ..
            }
            | StmtKind::Assign { value, .. }
                if matches!(value.kind(), ExprKind::Await(_)) =>
            {
                let ExprKind::Await(inner) = value.kind() else {
                    unreachable!();
                };
                validate_codegen_expr(inner)?;
            }
            _ => validate_codegen_stmt(stmt)?,
        }
    }
    Ok(())
}

fn validate_codegen_stmt(stmt: &Stmt) -> Result<(), String> {
    match stmt.kind() {
        StmtKind::VarDecl { ty, value, .. } => {
            validate_codegen_type(ty)?;
            if let Some(value) = value {
                validate_codegen_expr(value)?;
            }
        }
        StmtKind::Assign { value, .. } => {
            if let ExprKind::Await(inner) = value.kind() {
                validate_codegen_expr(inner)?;
            } else {
                validate_codegen_expr(value)?;
            }
        }
        StmtKind::Throw(value) => validate_codegen_expr(value)?,
        StmtKind::Return(Some(value)) => {
            if let ExprKind::Await(inner) = value.kind() {
                validate_codegen_expr(inner)?;
            } else {
                validate_codegen_expr(value)?;
            }
        }
        StmtKind::IndexAssign { index, value, .. } => {
            validate_codegen_expr(index)?;
            validate_codegen_expr(value)?;
        }
        StmtKind::Return(None) | StmtKind::Break | StmtKind::Continue => {}
        StmtKind::While { cond, body } => {
            validate_codegen_expr(cond)?;
            validate_codegen_stmts(body)?;
        }
        StmtKind::DoWhile { body, cond } => {
            validate_codegen_stmts(body)?;
            validate_codegen_expr(cond)?;
        }
        StmtKind::For {
            init,
            cond,
            update,
            body,
        } => {
            validate_codegen_stmt(init)?;
            validate_codegen_expr(cond)?;
            validate_codegen_stmt(update)?;
            validate_codegen_stmts(body)?;
        }
        StmtKind::ForOf { iterable, body, .. } => {
            validate_codegen_expr(iterable)?;
            validate_codegen_stmts(body)?;
        }
        StmtKind::ForIn { object, body, .. } => {
            validate_codegen_expr(object)?;
            validate_codegen_stmts(body)?;
        }
        StmtKind::ArrayDestructure {
            bindings, value, ..
        }
        | StmtKind::ObjectDestructure {
            bindings, value, ..
        } => {
            for binding in bindings {
                validate_codegen_type(&binding.ty)?;
            }
            validate_codegen_expr(value)?;
        }
        StmtKind::Expr(expr) => {
            if let ExprKind::Await(inner) = expr.kind() {
                validate_codegen_expr(inner)?;
            } else {
                validate_codegen_expr(expr)?;
            }
        }
        StmtKind::Switch {
            expr,
            cases,
            default,
        } => {
            validate_codegen_expr(expr)?;
            for case in cases {
                validate_codegen_expr(&case.value)?;
                validate_codegen_stmts(&case.body)?;
            }
            if let Some(default) = default {
                validate_codegen_stmts(default)?;
            }
        }
        StmtKind::Match {
            expr,
            arms,
            default,
        } => {
            validate_codegen_expr(expr)?;
            for arm in arms {
                if let Some(guard) = &arm.guard {
                    validate_codegen_expr(guard)?;
                }
                validate_codegen_stmts(&arm.body)?;
            }
            if let Some(default) = default {
                validate_codegen_stmts(default)?;
            }
        }
        StmtKind::TryCatch {
            try_body,
            catch_type,
            catch_body,
            finally_body,
            ..
        } => {
            validate_codegen_stmts(try_body)?;
            validate_codegen_type(catch_type)?;
            validate_codegen_stmts(catch_body)?;
            if let Some(finally_body) = finally_body {
                validate_codegen_stmts(finally_body)?;
            }
        }
    }
    Ok(())
}

fn validate_codegen_expr(expr: &Expr) -> Result<(), String> {
    match expr.kind() {
        ExprKind::Await(_) => return Err("error: await codegen is not implemented yet".to_string()),
        ExprKind::ArrowFn {
            is_async,
            params,
            ret_type,
            body,
            ..
        } => {
            for param in params {
                validate_codegen_type(&param.ty)?;
                if let Some(default_value) = &param.default_value {
                    validate_codegen_expr(default_value)?;
                }
            }
            if !*is_async {
                validate_codegen_type(ret_type)?;
            }
            validate_codegen_stmts(body)?;
        }
        ExprKind::ObjectLit(fields) => {
            for (_, value) in fields {
                validate_codegen_expr(value)?;
            }
        }
        ExprKind::ArrayLit(values) => {
            for value in values {
                validate_codegen_expr(value)?;
            }
        }
        ExprKind::ObjectUpdate { base, fields } => {
            validate_codegen_expr(base)?;
            for (_, value) in fields {
                validate_codegen_expr(value)?;
            }
        }
        ExprKind::FieldAccess { object, .. } | ExprKind::OptionalFieldAccess { object, .. } => {
            validate_codegen_expr(object)?
        }
        ExprKind::IndexAccess { object, index } => {
            validate_codegen_expr(object)?;
            validate_codegen_expr(index)?;
        }
        ExprKind::Unwrap(inner)
        | ExprKind::Not(inner)
        | ExprKind::Neg(inner)
        | ExprKind::BitNot(inner)
        | ExprKind::Typeof(inner)
        | ExprKind::Spread(inner)
        | ExprKind::ConstAssert(inner)
        | ExprKind::PrefixIncr(inner)
        | ExprKind::PrefixDecr(inner)
        | ExprKind::PostfixIncr(inner)
        | ExprKind::PostfixDecr(inner) => validate_codegen_expr(inner)?,
        ExprKind::TypeAssert { value, ty } => {
            validate_codegen_expr(value)?;
            validate_codegen_type(ty)?;
        }
        ExprKind::BinOp { left, right, .. } | ExprKind::Pipeline { left, right } => {
            validate_codegen_expr(left)?;
            validate_codegen_expr(right)?;
        }
        ExprKind::TemplateLit(parts) => {
            for part in parts {
                if let TemplatePart::Expr(expr) = part {
                    validate_codegen_expr(expr)?;
                }
            }
        }
        ExprKind::FnCall {
            args, type_args, ..
        } => {
            for ty in type_args {
                validate_codegen_type(ty)?;
            }
            for arg in args {
                validate_codegen_expr(arg)?;
            }
        }
        ExprKind::NewRegex { pattern, flags } => {
            validate_codegen_expr(pattern)?;
            if let Some(flags) = flags {
                validate_codegen_expr(flags)?;
            }
        }
        ExprKind::NewSet { ty, initial } => {
            if let Some(ty) = ty {
                validate_codegen_type(ty)?;
            }
            if let Some(initial) = initial {
                validate_codegen_expr(initial)?;
            }
        }
        ExprKind::NewMap {
            key,
            value,
            initial,
        } => {
            if let Some(key) = key {
                validate_codegen_type(key)?;
            }
            if let Some(value) = value {
                validate_codegen_type(value)?;
            }
            if let Some(initial) = initial {
                validate_codegen_expr(initial)?;
            }
        }
        ExprKind::MethodCall { object, args, .. }
        | ExprKind::OptionalMethodCall { object, args, .. } => {
            validate_codegen_expr(object)?;
            for arg in args {
                validate_codegen_expr(arg)?;
            }
        }
        ExprKind::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            validate_codegen_expr(cond)?;
            validate_codegen_expr(then_expr)?;
            validate_codegen_expr(else_expr)?;
        }
        ExprKind::If {
            cond,
            then_block,
            else_block,
        } => {
            validate_codegen_expr(cond)?;
            validate_codegen_stmts(then_block)?;
            if let Some(else_block) = else_block {
                validate_codegen_stmts(else_block)?;
            }
        }
        ExprKind::In { key, object } => {
            validate_codegen_expr(key)?;
            validate_codegen_expr(object)?;
        }
        ExprKind::Ident(_)
        | ExprKind::IntLit(_)
        | ExprKind::UIntLit(_)
        | ExprKind::FloatLit(_)
        | ExprKind::StrLit(_)
        | ExprKind::RegexLit { .. }
        | ExprKind::BoolLit(_)
        | ExprKind::Null
        | ExprKind::Borrow { .. }
        | ExprKind::Topic => {}
    }
    Ok(())
}

fn validate_codegen_type(ty: &Type) -> Result<(), String> {
    match ty {
        Type::Apply { name, args } if name == "Promise" => {
            if args.len() == 1 {
                validate_codegen_type(&args[0])
            } else {
                Err(format!(
                    "error: `Promise` received {} type argument(s), but exactly 1 is required",
                    args.len()
                ))
            }
        }
        Type::Array(inner)
        | Type::Optional(inner)
        | Type::Ref(inner)
        | Type::MutRef(inner)
        | Type::Readonly(inner)
        | Type::KeyOf(inner) => validate_codegen_type(inner),
        Type::Tuple(elements) | Type::Union(elements) => {
            for element in elements {
                validate_codegen_type(element)?;
            }
            Ok(())
        }
        Type::Object(fields) => {
            for field in fields {
                validate_codegen_type(&field.ty)?;
            }
            Ok(())
        }
        Type::Function { params, ret } | Type::GenericFunction { params, ret, .. } => {
            for param in params {
                validate_codegen_type(param)?;
            }
            validate_codegen_type(ret)
        }
        Type::Apply { args, .. } => {
            for arg in args {
                validate_codegen_type(arg)?;
            }
            Ok(())
        }
        Type::Conditional {
            check,
            bound,
            then,
            otherwise,
        } => {
            validate_codegen_type(check)?;
            validate_codegen_type(bound)?;
            validate_codegen_type(then)?;
            validate_codegen_type(otherwise)
        }
        Type::Lit(expr) | Type::TypeQuery(expr) => validate_codegen_expr(expr),
        Type::Map(key, value) => {
            validate_codegen_type(key)?;
            validate_codegen_type(value)
        }
        Type::Set(value) => validate_codegen_type(value),
        Type::Infer
        | Type::Char
        | Type::I8
        | Type::I16
        | Type::I32
        | Type::I64
        | Type::I128
        | Type::Isize
        | Type::U8
        | Type::U16
        | Type::U32
        | Type::U64
        | Type::U128
        | Type::Usize
        | Type::F32
        | Type::F64
        | Type::F128
        | Type::Bool
        | Type::Str
        | Type::Regex
        | Type::Named(_)
        | Type::Generic(_)
        | Type::Unknown
        | Type::Never
        | Type::Void
        | Type::InferVar(_) => Ok(()),
    }
}

fn promise_payload_type(ty: &Type) -> Option<&Type> {
    match ty {
        Type::Apply { name, args } if name == "Promise" && args.len() == 1 => args.first(),
        _ => None,
    }
}

#[derive(Clone)]
enum AsyncAwaitKind {
    Direct {
        returns: bool,
    },
    Binding {
        name: String,
        ty: Type,
    },
    Assignment {
        name: String,
    },
    Try {
        before: Vec<Stmt>,
        after: Vec<Stmt>,
        catch_binding: String,
        catch_type: Type,
        catch_body: Vec<Stmt>,
        finally_body: Vec<Stmt>,
    },
}

#[derive(Clone)]
struct AsyncFrameParam {
    storage_name: String,
    ty: Type,
    pattern: ParamPattern,
    rest: bool,
}

struct AsyncErrorCleanup<'ctx> {
    pointer: PointerValue<'ctx>,
    aggregate: bool,
}

#[derive(Clone)]
struct AsyncAwaitSite {
    outer_index: usize,
    dependency: Expr,
    kind: AsyncAwaitKind,
}

fn async_promise_handle(ty: &Type) -> bool {
    matches!(transparent_codegen_type(ty), Type::Apply { name, args } if name == "Promise" && args.len() == 1)
}

fn async_optional_copy(ty: &Type) -> bool {
    matches!(transparent_codegen_type(ty), Type::Optional(inner) if inner.is_copy())
}

fn async_copy_array(ty: &Type) -> bool {
    matches!(transparent_codegen_type(ty), Type::Array(element) if element.is_copy())
}

fn async_string_array(ty: &Type) -> bool {
    matches!(transparent_codegen_type(ty), Type::Array(element) if matches!(transparent_codegen_type(element), Type::Str))
}

fn async_frame_array(ty: &Type) -> bool {
    async_copy_array(ty) || async_string_array(ty)
}
